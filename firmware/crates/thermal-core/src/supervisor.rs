//! Safety supervisor: the state machine that owns RUN_EN (D8) in the demo
//! firmware. Pure logic over plain input structs - no hardware access - so
//! the rules are auditable in one place. The binary applies `Outputs` to
//! the pins every loop iteration; on any fault the outputs go to all-off
//! in the same tick the fault is detected.
//!
//! Rules implemented here (from the schematic "Логика прошивки Arduino"):
//! - Tвых >= 50 C OR Tвх >= 50 C while starting/running -> latched fault,
//!   RUN_EN dropped. Same for any DS18B20 failure (None input) and for loss
//!   of K1 feedback confirmation while running.
//! - Start sequence: RUN_EN high -> wait for K1 feedback -> pump on ->
//!   wait for proven flow -> Running (heat allowed only with flow).
//! - Restart only from Idle/FaultLatched-with-healthy-sensors: a latched
//!   fault needs an explicit CLEAR (sensors healthy and < 50 C) followed
//!   by a fresh START. No auto-restart.

use crate::config::TRIP_MILLIC;
use crate::time::elapsed_ms;

/// Time to wait for K1 aux-contact feedback after RUN_EN is asserted.
pub const K1_TIMEOUT_MS: u32 = 500;
/// Debounce for K1 feedback loss while running (contact bounce on pull-in
/// must not false-trip, but a real dropout trips quickly).
pub const K1_FEEDBACK_LOSS_MS: u32 = 150;
/// Time from pump-on to proven flow pulses, else FlowNotProven latch.
pub const FLOW_PROVE_TIMEOUT_MS: u32 = 3_000;
/// Continuous zero-flow time with pump/heat demanded, else FlowLost latch.
pub const FLOW_LOST_MS: u32 = 2_000;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum State {
    Idle,
    StartingK1,
    StartingPump,
    Running,
    FaultLatched,
}

impl State {
    pub fn name(&self) -> &'static str {
        match self {
            State::Idle => "IDLE",
            State::StartingK1 => "STARTING_K1",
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
    K1Timeout,
    K1FeedbackLost,
    FlowNotProven,
    FlowLost,
}

impl Fault {
    pub fn name(&self) -> &'static str {
        match self {
            Fault::None => "NONE",
            Fault::OverTemp => "OVER_TEMP",
            Fault::SensorFault => "SENSOR_FAULT",
            Fault::K1Timeout => "K1_TIMEOUT",
            Fault::K1FeedbackLost => "K1_FEEDBACK_LOST",
            Fault::FlowNotProven => "FLOW_NOT_PROVEN",
            Fault::FlowLost => "FLOW_LOST",
        }
    }
}

/// Why a START/CLEAR command was refused.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum CmdError {
    NotIdle,
    FaultLatched,
    SensorFault,
    OverTemp,
}

/// One sensor/actuator-feedback snapshot fed to `tick` and to commands.
#[derive(Copy, Clone, Debug)]
pub struct Inputs {
    pub now_ms: u32,
    /// Outlet temperature, milli-C; None = probe missing/failed/CRC error.
    pub t_out_mc: Option<i32>,
    /// Inlet temperature, milli-C; None = probe missing/failed/CRC error.
    pub t_in_mc: Option<i32>,
    /// True when D7 reads LOW (K1 aux contact closed = contactor on).
    pub k1_feedback: bool,
    /// Flow frequency, Hz x10 (0 = no pulses in the measurement window).
    pub flow_hz_x10: u32,
}

/// Actuator demands derived by the supervisor; the binary applies these
/// to the pins verbatim.
#[derive(Copy, Clone, Debug)]
pub struct Outputs {
    pub run_en: bool,
    pub heat_pct: u8,
    pub pump_pct: u8,
    pub fan_pct: u8,
}

pub struct Supervisor {
    state: State,
    fault: Fault,
    // Setpoints commanded from the PC (percent 0..=100).
    heat_pct: u8,
    pump_pct: u8,
    fan_pct: u8,
    started_at_ms: u32,
    pump_on_at_ms: u32,
    flow_lost_since_ms: Option<u32>,
    fb_lost_since_ms: Option<u32>,
    last_flow_hz_x10: u32,
}

impl Supervisor {
    pub fn new() -> Self {
        Self {
            state: State::Idle,
            fault: Fault::None,
            heat_pct: 0,
            pump_pct: 0,
            fan_pct: 0,
            started_at_ms: 0,
            pump_on_at_ms: 0,
            flow_lost_since_ms: None,
            fb_lost_since_ms: None,
            last_flow_hz_x10: 0,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn fault(&self) -> Fault {
        self.fault
    }

    pub fn setpoints(&self) -> (u8, u8, u8) {
        (self.heat_pct, self.pump_pct, self.fan_pct)
    }

    pub fn set_heat_pct(&mut self, v: u8) {
        self.heat_pct = v.min(100);
    }
    pub fn set_pump_pct(&mut self, v: u8) {
        self.pump_pct = v.min(100);
    }
    pub fn set_fan_pct(&mut self, v: u8) {
        self.fan_pct = v.min(100);
    }

    fn sensors_block_start(inp: &Inputs) -> Result<(), CmdError> {
        match (inp.t_out_mc, inp.t_in_mc) {
            (Some(t), Some(u)) => {
                if t >= TRIP_MILLIC || u >= TRIP_MILLIC {
                    Err(CmdError::OverTemp)
                } else {
                    Ok(())
                }
            }
            _ => Err(CmdError::SensorFault),
        }
    }

    /// PC START command. Only from Idle with both probes healthy and below
    /// the trip threshold.
    pub fn command_start(&mut self, inp: &Inputs) -> Result<(), CmdError> {
        match self.state {
            State::FaultLatched => Err(CmdError::FaultLatched),
            State::Idle => {
                Self::sensors_block_start(inp)?;
                self.state = State::StartingK1;
                self.started_at_ms = inp.now_ms;
                self.fb_lost_since_ms = None;
                self.flow_lost_since_ms = None;
                Ok(())
            }
            _ => Err(CmdError::NotIdle),
        }
    }

    /// PC STOP command: outputs off, back to Idle. Does not clear a latched
    /// fault (use CLEAR); a stop during a normal run is not itself a fault.
    pub fn command_stop(&mut self) {
        if self.state != State::FaultLatched {
            self.state = State::Idle;
        }
        self.flow_lost_since_ms = None;
        self.fb_lost_since_ms = None;
    }

    /// PC CLEAR command: unlatch a fault, but only once both probes are
    /// healthy and below the trip threshold (the physical S1 thermostat
    /// in the coil circuit must also have been reset by hand).
    pub fn command_clear(&mut self, inp: &Inputs) -> Result<(), CmdError> {
        if self.state != State::FaultLatched {
            return Ok(());
        }
        Self::sensors_block_start(inp)?;
        self.fault = Fault::None;
        self.state = State::Idle;
        self.flow_lost_since_ms = None;
        self.fb_lost_since_ms = None;
        Ok(())
    }

    fn trip(&mut self, fault: Fault) {
        self.fault = fault;
        self.state = State::FaultLatched;
        self.flow_lost_since_ms = None;
        self.fb_lost_since_ms = None;
    }

    /// Flow is required whenever heat is demanded, or once the pump has
    /// been switched on during the start sequence / run.
    fn flow_required(&self) -> bool {
        match self.state {
            State::StartingPump => true,
            State::Running => self.pump_pct > 0 || self.heat_pct > 0,
            _ => false,
        }
    }

    pub fn outputs(&self) -> Outputs {
        let run_en = matches!(
            self.state,
            State::StartingK1 | State::StartingPump | State::Running
        );
        let pump_on = matches!(self.state, State::StartingPump | State::Running);
        // Heat only in Running *and* with flow currently proven. The flow
        // value is the one from the last `tick` snapshot.
        let heat_on = self.state == State::Running && self.last_flow_hz_x10 > 0;
        Outputs {
            run_en,
            heat_pct: if heat_on { self.heat_pct } else { 0 },
            pump_pct: if pump_on { self.pump_pct } else { 0 },
            fan_pct: if pump_on { self.fan_pct } else { 0 },
        }
    }

    /// Advance the state machine. Call every loop iteration with a fresh
    /// snapshot. `outputs()` gates heat on the flow value seen here.
    pub fn tick(&mut self, inp: &Inputs) {
        self.last_flow_hz_x10 = inp.flow_hz_x10;
        // Global safety checks first, in every non-idle/non-latched state.
        if matches!(
            self.state,
            State::StartingK1 | State::StartingPump | State::Running
        ) {
            match (inp.t_out_mc, inp.t_in_mc) {
                (Some(t), Some(u)) => {
                    if t >= TRIP_MILLIC || u >= TRIP_MILLIC {
                        self.trip(Fault::OverTemp);
                        return;
                    }
                }
                _ => {
                    self.trip(Fault::SensorFault);
                    return;
                }
            }
        }

        match self.state {
            State::StartingK1 => {
                if inp.k1_feedback {
                    self.state = State::StartingPump;
                    self.pump_on_at_ms = inp.now_ms;
                    self.fb_lost_since_ms = None;
                } else if elapsed_ms(inp.now_ms, self.started_at_ms) >= K1_TIMEOUT_MS {
                    self.trip(Fault::K1Timeout);
                }
            }
            State::StartingPump | State::Running => {
                // K1 feedback must stay proven (debounced).
                if inp.k1_feedback {
                    self.fb_lost_since_ms = None;
                } else {
                    let since = *self.fb_lost_since_ms.get_or_insert(inp.now_ms);
                    if elapsed_ms(inp.now_ms, since) >= K1_FEEDBACK_LOSS_MS {
                        self.trip(Fault::K1FeedbackLost);
                        return;
                    }
                }

                if self.flow_required() {
                    if inp.flow_hz_x10 > 0 {
                        self.flow_lost_since_ms = None;
                        if self.state == State::StartingPump {
                            self.state = State::Running;
                        }
                    } else {
                        let since = *self.flow_lost_since_ms.get_or_insert(inp.now_ms);
                        let limit = if self.state == State::StartingPump {
                            FLOW_PROVE_TIMEOUT_MS
                        } else {
                            FLOW_LOST_MS
                        };
                        let origin = if self.state == State::StartingPump {
                            self.pump_on_at_ms
                        } else {
                            since
                        };
                        if elapsed_ms(inp.now_ms, origin) >= limit {
                            self.trip(if self.state == State::StartingPump {
                                Fault::FlowNotProven
                            } else {
                                Fault::FlowLost
                            });
                        }
                    }
                } else {
                    self.flow_lost_since_ms = None;
                    if self.state == State::StartingPump {
                        // Pump setpoint zeroed mid-start: nothing to prove,
                        // but heating stays off until flow is seen.
                        self.state = State::Running;
                    }
                }
            }
            State::Idle | State::FaultLatched => {}
        }
    }
}

impl Default for Supervisor {
    fn default() -> Self {
        Self::new()
    }
}
