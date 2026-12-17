//! Single owner of the three active-high MOS commands. No load feedback:
//! outputs describe signals requested from the board, not measured power.
use crate::config::{HYSTERESIS_MC, MAX_TARGET_MC, MIN_TARGET_MC, TRIP_MILLIC};
use crate::{flow, protocol::Command, time::elapsed_ms};

pub const FLOW_PROVE_TIMEOUT_MS: u32 = 3_000;
pub const FLOW_LOST_MS: u32 = 2_000;
const FLOW_WINDOW_MS: u32 = 250;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum State {
    Idle,
    StartingPump,
    Running,
    FaultLatched,
}

impl State {
    pub fn name(&self) -> &'static str {
        match self {
            State::Idle => "IDLE",
            State::StartingPump => "STARTING_PUMP",
            State::Running => "RUNNING",
            State::FaultLatched => "FAULT",
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Fault {
    None,
    OverTemp,
    SensorFault,
    FlowNotProven,
    FlowLost,
}

impl Fault {
    pub fn name(&self) -> &'static str {
        match self {
            Fault::None => "NONE",
            Fault::OverTemp => "OVER_TEMP",
            Fault::SensorFault => "SENSOR_FAULT",
            Fault::FlowNotProven => "FLOW_NOT_PROVEN",
            Fault::FlowLost => "FLOW_LOST",
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum CmdError {
    NotIdle,
    FaultLatched,
    SensorFault,
    OverTemp,
    PumpOff,
    TargetRange,
}

#[derive(Copy, Clone, Debug)]
pub struct Inputs {
    pub now_ms: u32,
    pub t_out_mc: Option<i32>,
    pub t_in_mc: Option<i32>,
    /// Free-running pulse counter. A START discards any pre-start pulses.
    pub flow_pulses: u32,
}

impl Inputs {
    pub fn checked_outlet(&self) -> Result<i32, CmdError> {
        match (self.t_out_mc, self.t_in_mc) {
            (Some(out), Some(inlet)) if out < TRIP_MILLIC && inlet < TRIP_MILLIC => Ok(out),
            (Some(_), Some(_)) => Err(CmdError::OverTemp),
            _ => Err(CmdError::SensorFault),
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Outputs {
    pub heat_pct: u8,
    pub pump_pct: u8,
    pub fan_pct: u8,
}

pub struct Supervisor {
    state: State,
    fault: Fault,
    heat_pct: u8,
    pump_pct: u8,
    fan_pct: u8,
    target_mc: Option<i32>,
    heat_requested: bool,
    pump_on_at_ms: u32,
    flow_lost_since_ms: Option<u32>,
    sample_ms: u32,
    sample_count: u32,
    flow_hz_x10: u32,
}

impl Supervisor {
    pub fn new() -> Self {
        Self {
            state: State::Idle,
            fault: Fault::None,
            heat_pct: 0,
            pump_pct: 0,
            fan_pct: 0,
            target_mc: None,
            heat_requested: false,
            pump_on_at_ms: 0,
            flow_lost_since_ms: None,
            sample_ms: 0,
            sample_count: 0,
            flow_hz_x10: 0,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }
    pub fn fault(&self) -> Fault {
        self.fault
    }
    pub fn target_mc(&self) -> Option<i32> {
        self.target_mc
    }
    pub fn flow_hz_x10(&self) -> u32 {
        self.flow_hz_x10
    }

    pub fn setpoints(&self) -> (u8, u8, u8) {
        (self.heat_pct, self.pump_pct, self.fan_pct)
    }

    /// The same setpoint is manual duty or the ON duty of the thermostat.
    /// Zero always inhibits heating, even with a very cold outlet.
    pub fn set_heat_pct(&mut self, v: u8) {
        self.heat_pct = v.min(100);
        if v == 0 {
            self.heat_requested = false;
        }
    }

    pub fn set_pump_pct(&mut self, v: u8) {
        self.pump_pct = v.min(100);
        if v == 0 {
            // Residual flow after pump shutdown must never authorize heat.
            self.command_stop();
        }
    }

    pub fn set_fan_pct(&mut self, v: u8) {
        self.fan_pct = v.min(100);
    }

    pub fn set_target(&mut self, target: Option<i32>) -> Result<(), CmdError> {
        if let Some(mc) = target {
            if !(MIN_TARGET_MC..=MAX_TARGET_MC).contains(&mc) {
                return Err(CmdError::TargetRange);
            }
        } else {
            // Exiting AUTO must not turn its power ceiling into manual heating.
            self.set_heat_pct(0);
        }
        if target != self.target_mc {
            self.heat_requested = false;
            self.target_mc = target;
        }
        Ok(())
    }

    /// Apply a parsed PC command. Parse errors and queries never change settings.
    pub fn apply(&mut self, cmd: Command, inp: &Inputs) -> Result<(), CmdError> {
        match cmd {
            Command::Start => return self.command_start(inp),
            Command::ClearFault => return self.command_clear(inp),
            Command::Stop | Command::StopAll => self.command_stop(),
            Command::SetHeat(pct) => self.set_heat_pct(pct),
            Command::SetPump(pct) => self.set_pump_pct(pct),
            Command::SetFan(pct) => self.set_fan_pct(pct),
            Command::SetTemp(mc) => return self.set_target(mc),
            _ => {}
        }
        Ok(())
    }

    pub fn command_start(&mut self, inp: &Inputs) -> Result<(), CmdError> {
        match self.state {
            State::Idle => {}
            State::FaultLatched => return Err(CmdError::FaultLatched),
            _ => return Err(CmdError::NotIdle),
        }
        inp.checked_outlet()?;
        if self.pump_pct == 0 {
            return Err(CmdError::PumpOff);
        }
        self.state = State::StartingPump;
        self.pump_on_at_ms = inp.now_ms;
        self.sample_ms = inp.now_ms;
        self.sample_count = inp.flow_pulses;
        self.flow_hz_x10 = 0;
        self.flow_lost_since_ms = None;
        self.heat_requested = false;
        Ok(())
    }

    pub fn command_stop(&mut self) {
        if self.state != State::FaultLatched {
            self.state = State::Idle;
        }
        self.heat_requested = false;
        self.flow_lost_since_ms = None;
    }

    pub fn command_clear(&mut self, inp: &Inputs) -> Result<(), CmdError> {
        if self.state == State::FaultLatched {
            inp.checked_outlet()?;
            self.fault = Fault::None;
            self.state = State::Idle;
        }
        Ok(())
    }

    fn trip(&mut self, fault: Fault) {
        self.fault = fault;
        self.state = State::FaultLatched;
        self.heat_requested = false;
    }

    pub fn outputs(&self) -> Outputs {
        match self.state {
            State::Idle | State::FaultLatched => Outputs::default(),
            State::StartingPump => Outputs {
                pump_pct: self.pump_pct,
                ..Outputs::default()
            },
            State::Running => Outputs {
                heat_pct: if self.heat_requested && self.flow_hz_x10 > 0 && self.pump_pct > 0 {
                    self.heat_pct
                } else {
                    0
                },
                pump_pct: self.pump_pct,
                fan_pct: self.fan_pct,
            },
        }
    }

    pub fn tick(&mut self, inp: &Inputs) {
        let dt = elapsed_ms(inp.now_ms, self.sample_ms);
        let pulses = inp.flow_pulses.wrapping_sub(self.sample_count);
        // Accept a fresh first pulse even if the last 250 ms window
        // would otherwise end after the three-second start deadline.
        let first_pulse = self.state == State::StartingPump && pulses != 0 && dt > 0;
        if dt >= FLOW_WINDOW_MS || first_pulse {
            self.flow_hz_x10 = flow::hz_x10(pulses, dt);
            self.sample_ms = inp.now_ms;
            self.sample_count = inp.flow_pulses;
        }

        if matches!(self.state, State::Idle | State::FaultLatched) {
            return;
        }
        let outlet = match inp.checked_outlet() {
            Ok(t) => t,
            Err(CmdError::OverTemp) => return self.trip(Fault::OverTemp),
            Err(_) => return self.trip(Fault::SensorFault),
        };

        if self.state == State::StartingPump {
            let elapsed = elapsed_ms(inp.now_ms, self.pump_on_at_ms);
            if elapsed > FLOW_PROVE_TIMEOUT_MS
                || (elapsed == FLOW_PROVE_TIMEOUT_MS && self.flow_hz_x10 == 0)
            {
                return self.trip(Fault::FlowNotProven);
            }
            if self.flow_hz_x10 == 0 {
                return;
            }
            self.state = State::Running;
        }

        if self.flow_hz_x10 == 0 {
            self.heat_requested = false;
            let since = *self.flow_lost_since_ms.get_or_insert(inp.now_ms);
            if elapsed_ms(inp.now_ms, since) >= FLOW_LOST_MS {
                self.trip(Fault::FlowLost);
            }
            return;
        }
        self.flow_lost_since_ms = None;

        // A new run or target starts OFF inside the band. Only retain an
        // earlier decision while the same run still has proven circulation.
        self.heat_requested = self.heat_pct != 0
            && match self.target_mc {
                None => true,
                Some(t) if outlet <= t - HYSTERESIS_MC => true,
                Some(t) if outlet >= t + HYSTERESIS_MC => false,
                Some(_) => self.heat_requested,
            };
    }
}

impl Default for Supervisor {
    fn default() -> Self {
        Self::new()
    }
}
