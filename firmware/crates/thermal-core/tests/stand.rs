//! Run from the repository root with cargo test --manifest-path firmware/Cargo.toml -p thermal-core.
use thermal_core::protocol::{Command, LineReader, parse};
use thermal_core::supervisor::{CmdError, Fault, Inputs, Outputs, State, Supervisor};

fn sample(ms: u32, pulses: u32, outlet: i32) -> Inputs {
    Inputs {
        now_ms: ms,
        flow_pulses: pulses,
        t_out_mc: Some(outlet),
        t_in_mc: Some(24_000),
    }
}

fn send(s: &mut Supervisor, line: &str, inp: &Inputs) -> Result<(), CmdError> {
    s.tick(inp);
    let r = s.apply(parse(line.as_bytes()), inp);
    s.tick(inp);
    r
}

fn configured() -> Supervisor {
    let mut s = Supervisor::new();
    for cmd in ["SET PUMP 55", "SET FAN 30", "SET TEMP 35", "SET HEAT 20"] {
        send(&mut s, cmd, &sample(0, 0, 25_000)).unwrap();
        assert_eq!(s.outputs(), Outputs::default());
    }
    s
}

fn started() -> Supervisor {
    let mut s = configured();
    send(&mut s, "START", &sample(0, 0, 25_000)).unwrap();
    s
}

fn running() -> Supervisor {
    let mut s = started();
    s.tick(&sample(250, 1, 25_000));
    assert_eq!(s.state(), State::Running);
    assert_eq!(
        s.outputs(),
        Outputs {
            heat_pct: 20,
            pump_pct: 55,
            fan_pct: 30
        }
    );
    s
}

#[test]
fn pc_lines_fixed_point_and_invalid_input() {
    let mut lines = LineReader::new();
    let mut commands = Vec::new();
    for &b in b"set temp 35\r\nSET TEMP 35.5\nSET TEMP 36,7\rSET TEMP OFF\n" {
        if let Some(line) = lines.push(b) {
            commands.push(parse(line));
        }
    }
    assert_eq!(
        commands,
        [
            Command::SetTemp(Some(35_000)),
            Command::SetTemp(Some(35_500)),
            Command::SetTemp(Some(36_700)),
            Command::SetTemp(None)
        ]
    );
    for input in [
        "SET TEMP",
        "SET TEMP -10",
        "SET TEMP 1.",
        "SET TEMP 1.25",
        "SET TEMP 12.3.4",
        "SET TEMP 999999999",
        "SET TEMP 25 C",
        "SET TEMP NaN",
        "SET HEAT 101",
        "SET HEAT 10 0",
        "START junk",
        "CLEAR junk",
    ] {
        assert_eq!(parse(input.as_bytes()), Command::ParseError, "{input}");
    }
    for _ in 0..60 {
        assert!(lines.push(b'a').is_none());
    }
    assert!(lines.push(b'\n').is_none());
}

#[test]
fn invalid_target_does_not_change_live_control() {
    let mut s = running();
    for cmd in [
        "SET TEMP 49.1",
        "SET TEMP 50",
        "SET TEMP 0",
        "SET TEMP 0,9",
        "SET TEMP 99",
    ] {
        assert_eq!(
            send(&mut s, cmd, &sample(250, 1, 25_000)),
            Err(CmdError::TargetRange)
        );
        assert_eq!(s.target_mc(), Some(35_000));
        assert_eq!(s.outputs().heat_pct, 20);
    }
    for cmd in ["SET TEMP 1", "SET TEMP 49"] {
        send(&mut s, cmd, &sample(250, 1, 25_000)).unwrap();
    }
}

#[test]
fn idle_and_zero_pump_do_not_start() {
    let mut s = Supervisor::new();
    assert_eq!(s.target_mc(), None);
    assert_eq!(
        send(&mut s, "START", &sample(0, 0, 25_000)),
        Err(CmdError::PumpOff)
    );
    assert_eq!(s.outputs(), Outputs::default());
    assert_eq!(s.state(), State::Idle);
}

#[test]
fn fresh_pump_pulses_are_required_after_every_start() {
    let mut s = running();
    let inp = sample(500, 10, 25_000);
    send(&mut s, "STOP", &inp).unwrap();
    assert_eq!(s.setpoints(), (20, 55, 30));
    assert_eq!(s.target_mc(), Some(35_000));
    send(&mut s, "START", &inp).unwrap();
    assert_eq!(s.state(), State::StartingPump);
    assert_eq!(
        s.outputs(),
        Outputs {
            pump_pct: 55,
            ..Outputs::default()
        }
    );
    s.tick(&sample(750, 10, 25_000));
    assert_eq!(s.outputs().heat_pct, 0);
    s.tick(&sample(1000, 11, 25_000));
    assert_eq!(s.outputs().heat_pct, 20);
}

#[test]
fn no_circulation_at_three_seconds_latches_all_off() {
    let mut s = started();
    s.tick(&sample(2999, 0, 25_000));
    assert_eq!(s.state(), State::StartingPump);
    s.tick(&sample(3000, 0, 25_000));
    assert_eq!(s.fault(), Fault::FlowNotProven);
    assert_eq!(s.outputs(), Outputs::default());
    let mut late = started();
    late.tick(&sample(3001, 1, 25_000));
    assert_eq!(late.fault(), Fault::FlowNotProven);
}

#[test]
fn thermostat_holds_state_between_both_inclusive_edges() {
    let mut s = started();
    for (n, (temp, power)) in [
        (35_000, 0),
        (34_501, 0),
        (34_500, 20),
        (35_000, 20),
        (35_499, 20),
        (35_500, 0),
        (35_000, 0),
        (34_500, 20),
    ]
    .into_iter()
    .enumerate()
    {
        let i = n as u32 + 1;
        s.tick(&sample(250 * i, i, temp));
        assert_eq!(s.outputs().heat_pct, power, "at {temp}");
        assert_eq!(s.outputs().pump_pct, 55);
        assert_eq!(s.outputs().fan_pct, 30);
    }
}

#[test]
fn setpoint_changes_move_both_thresholds_and_off_is_safe() {
    let mut s = running();
    let i = sample(500, 2, 34_000);
    send(&mut s, "SET TEMP 32", &i).unwrap();
    assert_eq!(s.outputs().heat_pct, 0);
    send(&mut s, "SET TEMP 37", &i).unwrap();
    assert_eq!(s.outputs().heat_pct, 20);
    s.tick(&sample(750, 3, 37_500));
    assert_eq!(s.outputs().heat_pct, 0);
    let low = sample(1000, 4, 36_500);
    s.tick(&low);
    assert_eq!(s.outputs().heat_pct, 20);
    send(&mut s, "SET TEMP OFF", &low).unwrap();
    assert_eq!(s.target_mc(), None);
    assert_eq!(s.setpoints(), (0, 55, 30));
    assert_eq!(s.outputs().heat_pct, 0);
    send(&mut s, "SET HEAT 15", &low).unwrap();
    assert_eq!(s.outputs().heat_pct, 15);
}

#[test]
fn zero_heat_inhibits_auto_and_pump_off_stops_the_run() {
    let mut s = running();
    let inp = sample(250, 1, 1_000);
    send(&mut s, "SET HEAT 0", &inp).unwrap();
    assert_eq!(s.outputs().heat_pct, 0);
    send(&mut s, "SET HEAT 40", &inp).unwrap();
    assert_eq!(s.outputs().heat_pct, 40);
    send(&mut s, "SET PUMP 0", &inp).unwrap();
    assert_eq!(s.state(), State::Idle);
    assert_eq!(s.outputs(), Outputs::default());
    send(&mut s, "SET PUMP 55", &inp).unwrap();
    assert_eq!(s.outputs(), Outputs::default());
}

#[test]
fn missing_flow_kills_heat_first_then_latches_all_off() {
    let mut s = running();
    s.tick(&sample(500, 1, 24_000));
    assert_eq!(
        s.outputs(),
        Outputs {
            heat_pct: 0,
            pump_pct: 55,
            fan_pct: 30
        }
    );
    s.tick(&sample(2499, 1, 24_000));
    assert_eq!(s.state(), State::Running);
    s.tick(&sample(2500, 1, 24_000));
    assert_eq!(s.fault(), Fault::FlowLost);
    assert_eq!(s.outputs(), Outputs::default());
}

#[test]
fn brief_flow_loss_resets_thermostat_memory_and_timeout() {
    let mut s = running();
    s.tick(&sample(500, 1, 35_000));
    s.tick(&sample(750, 2, 35_000));
    assert_eq!(s.outputs().heat_pct, 0);
    s.tick(&sample(1000, 3, 34_000));
    assert_eq!(s.outputs().heat_pct, 20);
    s.tick(&sample(1250, 3, 34_000));
    s.tick(&sample(2500, 3, 34_000));
    assert_eq!(s.state(), State::Running);
}

#[test]
fn either_probe_blocks_start_and_trips_manual_or_auto() {
    for v in [None, Some(50_000), Some(55_000)] {
        let good = sample(500, 2, 25_000);
        for bad in [
            Inputs { t_in_mc: v, ..good },
            Inputs {
                t_out_mc: v,
                ..good
            },
        ] {
            let mut idle = configured();
            assert!(idle.command_start(&bad).is_err());
            assert_eq!(idle.outputs(), Outputs::default());
            for manual in [false, true] {
                for mut s in [started(), running()] {
                    if manual {
                        s.set_target(None).unwrap();
                        s.set_heat_pct(35);
                    }
                    s.tick(&bad);
                    assert_eq!(
                        s.fault(),
                        if v.is_some() {
                            Fault::OverTemp
                        } else {
                            Fault::SensorFault
                        }
                    );
                    assert_eq!(s.outputs(), Outputs::default());
                    s.command_stop();
                    assert!(s.command_clear(&bad).is_err());
                    assert_eq!(s.command_start(&good), Err(CmdError::FaultLatched));
                    s.command_clear(&good).unwrap();
                    assert_eq!(s.state(), State::Idle);
                    assert_eq!(s.outputs(), Outputs::default());
                    s.command_start(&good).unwrap();
                    assert_eq!(s.state(), State::StartingPump);
                }
            }
        }
    }
}

#[test]
fn stop_and_cooling_cannot_restart_a_run() {
    for mut s in [started(), running()] {
        s.command_stop();
        s.tick(&sample(10_000, 55, 20_000));
        assert_eq!(s.outputs(), Outputs::default());
        assert_eq!(s.state(), State::Idle);
    }
}

#[test]
fn uptime_and_flow_counter_rollovers() {
    let mut s = configured();
    s.command_start(&sample(u32::MAX - 150, u32::MAX, 25_000))
        .unwrap();
    s.tick(&sample(99, 0, 25_000));
    assert_eq!(s.state(), State::Running);
    assert_eq!(s.outputs().heat_pct, 20);
}

#[test]
fn pulse_just_before_start_deadline_is_not_lost() {
    let mut s = started();
    s.tick(&sample(2890, 0, 20_000));
    s.tick(&sample(2990, 1, 20_000));
    assert_eq!(s.state(), State::Running);
    assert_eq!(s.outputs().heat_pct, 20);
}

#[test]
fn repeating_target_in_band_preserves_hysteresis_but_new_target_starts_off() {
    let mut s = running();
    let inp = sample(500, 2, 35_000);
    send(&mut s, "SET TEMP 35.0", &inp).unwrap();
    assert_eq!(s.outputs().heat_pct, 20);
    send(&mut s, "SET TEMP 34,8", &inp).unwrap();
    assert_eq!(s.outputs().heat_pct, 0);
    send(&mut s, "SET TEMP 38.5 extra", &inp).unwrap();
    assert_eq!(s.target_mc(), Some(34_800));
}

#[test]
fn selecting_temperature_does_not_invent_a_heat_duty() {
    let mut s = Supervisor::new();
    for cmd in ["SET TEMP 35", "SET PUMP 50", "START"] {
        send(&mut s, cmd, &sample(0, 0, 20_000)).unwrap();
    }
    let i = sample(250, 1, 20_000);
    s.tick(&i);
    assert_eq!(s.outputs().heat_pct, 0);
    send(&mut s, "SET HEAT 25", &i).unwrap();
    assert_eq!(s.outputs().heat_pct, 25);
}
