//! `uno-demo` - the thermal-stand demo firmware.
//!
//! A PC over USB (57600 baud) sets heater/pump/fan percentages and issues
//! START/STOP; the firmware reports temperatures, pressures, flow and
//! state at 1 Hz. All safety decisions live in
//! `thermal_core::supervisor::Supervisor`, which is the single owner of
//! RUN_EN (D8):
//!
//! - Either probe >= 50 C, any probe failure, loss of K1 feedback while
//!   running, or unproven/lost flow -> RUN_EN dropped and the fault
//!   latched. Restart needs healthy probes < 50 C, CLEAR, then START.
//! - Start order: RUN_EN -> K1 feedback proven -> pump on -> flow proven
//!   -> heat allowed (and heat is cut whenever flow reads zero again).
//! - The tank thermostat S1 in the K1 coil circuit is the independent
//!   hardware backstop for the same 50 C limit.
//!
//! Commands: PING STATUS START STOP CLEAR HELP SET HEAT|PUMP|FAN <0..=100>

#![no_std]
#![no_main]
#![feature(abi_avr_interrupt)]

use arduino_hal::prelude::*;
use arduino_hal::simple_pwm::*;
use panic_halt as _;

type Console = arduino_hal::hal::usart::Usart0<arduino_hal::DefaultClock>;

use thermal_core::config::{HEAT_BURST_FRAME_MS, P1_CAL, P2_CAL};
use thermal_core::ds18b20::{self, CONVERSION_TIME_MS};
use thermal_core::flow;
use thermal_core::onewire::{OneWire, RomId};
use thermal_core::pressure;
use thermal_core::protocol::{self, Command, LineReader};
use thermal_core::supervisor::{CmdError, Inputs, Supervisor};
use thermal_core::time;

#[avr_device::interrupt(atmega328p)]
fn TIMER0_COMPA() {
    time::on_tick();
}

#[avr_device::interrupt(atmega328p)]
fn INT0() {
    flow::inc();
}

fn print_rom(s: &mut Console, rom: &RomId) {
    for b in rom.0.iter() {
        let _ = ufmt::uwrite!(s, "{:02X}", *b);
    }
}

fn print_temp(s: &mut Console, v: Option<i32>) {
    match v {
        Some(mc) => {
            let _ = ufmt::uwrite!(s, "{}", mc);
        }
        None => {
            let _ = ufmt::uwrite!(s, "ERR");
        }
    }
}

fn print_help(serial: &mut Console) {
    let _ = ufmt::uwriteln!(serial, "uno-demo commands:");
    let _ = ufmt::uwriteln!(serial, "  PING");
    let _ = ufmt::uwriteln!(serial, "  STATUS");
    let _ = ufmt::uwriteln!(serial, "  START            (needs healthy probes < 50 C)");
    let _ = ufmt::uwriteln!(serial, "  STOP");
    let _ = ufmt::uwriteln!(serial, "  CLEAR            unlatch fault when healthy");
    let _ = ufmt::uwriteln!(serial, "  SET HEAT <0..100>");
    let _ = ufmt::uwriteln!(serial, "  SET PUMP <0..100>");
    let _ = ufmt::uwriteln!(serial, "  SET FAN <0..100>");
    let _ = ufmt::uwriteln!(
        serial,
        "Telemetry TLM ... every 1 s; temps in milli-C (ERR = probe fault)"
    );
}

fn pct_to_duty(pct: u8) -> u8 {
    (pct as u16 * 255 / 100) as u8
}

#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().unwrap();
    let pins = arduino_hal::pins!(dp);
    let mut serial = arduino_hal::default_serial!(dp, pins, 57600);

    // --- pins -----------------------------------------------------------
    let mut adc = arduino_hal::Adc::new(dp.ADC, Default::default());
    let a0 = pins.a0.into_analog_input(&mut adc);
    let a1 = pins.a1.into_analog_input(&mut adc);
    let _flow_pin = pins.d2.into_floating_input(); // INT0 input
    let mut bus = OneWire::new(pins.d4.into_opendrain_high());
    let k1_fb = pins.d7.into_pull_up_input();
    let mut run_en = pins.d8.into_output();
    run_en.set_low();
    let mut heat = pins.d5.into_output();
    heat.set_low();
    let mut led = pins.d13.into_output();
    led.set_low();

    let timer1 = Timer1Pwm::new(dp.TC1, Prescaler::Prescale64);
    let mut pump = pins.d9.into_output().into_pwm(&timer1);
    let mut fan = pins.d10.into_output().into_pwm(&timer1);
    pump.set_duty(0);
    fan.set_duty(0);
    pump.enable();
    fan.enable();

    // --- interrupts: millis tick + flow pulses -------------------------
    time::init(dp.TC0);
    dp.EXINT.eicra().modify(|_, w| w.isc0().set(0x02)); // INT0 falling edge
    dp.EXINT.eimsk().modify(|_, w| w.int0().set_bit());
    unsafe { avr_device::interrupt::enable() };

    // --- state ----------------------------------------------------------
    let mut lines = LineReader::new();
    let mut sup = Supervisor::new();
    let mut found = [RomId::ZERO; 4];
    let nfound = bus.search_all(&mut found);
    let (outlet_rom, inlet_rom) = ds18b20::assign_probes(&found[..nfound]);

    let mut t_out_mc: Option<i32> = None;
    let mut t_in_mc: Option<i32> = None;
    let mut converting = false;
    let mut convert_started = 0u32;
    let mut next_convert = 0u32;

    let mut flow_last_ms = 0u32;
    let mut flow_last_count = 0u32;
    let mut flow_hz_x10 = 0u32;

    let mut next_telemetry = 0u32;

    let _ = ufmt::uwriteln!(serial, "uno-demo ready. Outputs OFF. HELP for commands.\r");
    let _ = ufmt::uwriteln!(serial, "DS18B20 found: {}\r", nfound);
    for rom in found[..nfound].iter() {
        let _ = ufmt::uwrite!(serial, "  ROM ");
        print_rom(&mut serial, rom);
        let _ = ufmt::uwriteln!(
            serial,
            " fam={:02X} crc_ok={}",
            rom.family(),
            rom.crc_ok() as u8
        );
    }

    loop {
        let now = time::millis();

        // Latest pressure snapshot (cheap; refreshed every iteration so
        // STATUS replies are current even between telemetry lines).
        let p1_counts = adc.read_blocking(&a0);
        let p2_counts = adc.read_blocking(&a1);
        let p1_mv = pressure::counts_to_mv(p1_counts);
        let p2_mv = pressure::counts_to_mv(p2_counts);
        let k1_feedback = k1_fb.is_low(); // LOW = contactor on

        let inputs = Inputs {
            now_ms: now,
            t_out_mc,
            t_in_mc,
            k1_feedback,
            flow_hz_x10,
        };

        // --- serial input (non-blocking) --------------------------------
        if let Ok(byte) = serial.read()
            && let Some(line) = lines.push(byte)
        {
            let cmd = protocol::parse(line);
            match cmd {
                Command::Ping => {
                    let _ = ufmt::uwriteln!(serial, "PONG");
                }
                Command::Help => print_help(&mut serial),
                Command::Status => {
                    print_tlm(
                        &mut serial,
                        &sup,
                        t_out_mc,
                        t_in_mc,
                        p1_counts,
                        p1_mv,
                        p2_counts,
                        p2_mv,
                        flow_hz_x10,
                        k1_feedback,
                    );
                }
                Command::Start => match sup.command_start(&inputs) {
                    Ok(()) => {
                        let _ = ufmt::uwriteln!(serial, "OK START");
                    }
                    Err(e) => print_cmd_err(&mut serial, e),
                },
                Command::Stop => {
                    sup.command_stop();
                    let _ = ufmt::uwriteln!(serial, "OK STOP");
                }
                Command::ClearFault => match sup.command_clear(&inputs) {
                    Ok(()) => {
                        let _ = ufmt::uwriteln!(serial, "OK CLEAR");
                    }
                    Err(e) => print_cmd_err(&mut serial, e),
                },
                Command::SetHeat(v) => {
                    sup.set_heat_pct(v);
                    let _ = ufmt::uwriteln!(serial, "OK SET HEAT {}", v);
                }
                Command::SetPump(v) => {
                    sup.set_pump_pct(v);
                    let _ = ufmt::uwriteln!(serial, "OK SET PUMP {}", v);
                }
                Command::SetFan(v) => {
                    sup.set_fan_pct(v);
                    let _ = ufmt::uwriteln!(serial, "OK SET FAN {}", v);
                }
                Command::ParseError => {
                    let _ = ufmt::uwriteln!(serial, "ERR PARSE");
                }
                Command::Unknown => {
                    let _ = ufmt::uwriteln!(serial, "ERR UNKNOWN (HELP)");
                }
                _ => {
                    let _ = ufmt::uwriteln!(serial, "ERR NOT_IN_DEMO_FW (HELP)");
                }
            }
        }

        // --- DS18B20 conversion scheduler --------------------------------
        if !converting && time::reached(now, next_convert) {
            if ds18b20::convert_all(&mut bus) {
                converting = true;
                convert_started = now;
            } else {
                t_out_mc = None;
                t_in_mc = None;
                next_convert = now + 1000;
            }
        }
        if converting && time::elapsed_ms(now, convert_started) >= CONVERSION_TIME_MS {
            t_out_mc = outlet_rom.and_then(|r| ds18b20::read_temp_millic(&mut bus, &r));
            t_in_mc = inlet_rom.and_then(|r| ds18b20::read_temp_millic(&mut bus, &r));
            converting = false;
            next_convert = now + 250;
        }

        // --- flow frequency window (250 ms) ------------------------------
        if time::elapsed_ms(now, flow_last_ms) >= 250 {
            let c = flow::count();
            let delta = c.wrapping_sub(flow_last_count);
            flow_hz_x10 = flow::hz_x10(delta, time::elapsed_ms(now, flow_last_ms));
            flow_last_count = c;
            flow_last_ms = now;
        }

        // --- supervisor tick + apply outputs ------------------------------
        let tick_inputs = Inputs {
            flow_hz_x10,
            ..inputs
        };
        let prev_state = sup.state();
        sup.tick(&tick_inputs);
        if sup.state() != prev_state {
            let _ = ufmt::uwriteln!(
                serial,
                "STATE {} fault={}",
                sup.state().name(),
                sup.fault().name()
            );
        }
        let out = sup.outputs();

        if out.run_en {
            run_en.set_high();
        } else {
            run_en.set_low();
        }
        pump.set_duty(pct_to_duty(out.pump_pct));
        fan.set_duty(pct_to_duty(out.fan_pct));
        // Heater: time-proportioned burst over HEAT_BURST_FRAME_MS
        // (whole mains cycles for a zero-cross SSR; see config.rs).
        if out.heat_pct > 0 && (now % HEAT_BURST_FRAME_MS) < out.heat_pct as u32 {
            heat.set_high();
        } else {
            heat.set_low();
        }

        // --- periodic telemetry -------------------------------------------
        if time::reached(now, next_telemetry) {
            led.toggle();
            print_tlm(
                &mut serial,
                &sup,
                t_out_mc,
                t_in_mc,
                p1_counts,
                p1_mv,
                p2_counts,
                p2_mv,
                flow_hz_x10,
                k1_feedback,
            );
            next_telemetry = now + 1000;
        }
    }
}

fn print_cmd_err(serial: &mut Console, e: CmdError) {
    let _ = ufmt::uwriteln!(
        serial,
        "ERR {}",
        match e {
            CmdError::NotIdle => "NOT_IDLE",
            CmdError::FaultLatched => "FAULT_LATCHED CLEAR first",
            CmdError::SensorFault => "SENSOR_FAULT",
            CmdError::OverTemp => "OVER_TEMP",
        }
    );
}

#[allow(clippy::too_many_arguments)]
fn print_tlm(
    serial: &mut Console,
    sup: &Supervisor,
    t_out_mc: Option<i32>,
    t_in_mc: Option<i32>,
    p1_counts: u16,
    p1_mv: u16,
    p2_counts: u16,
    p2_mv: u16,
    flow_hz_x10: u32,
    k1_feedback: bool,
) {
    let out = sup.outputs();
    let (sp_heat, sp_pump, sp_fan) = sup.setpoints();
    let _ = ufmt::uwrite!(
        serial,
        "TLM state={} fault={} tout_mc=",
        sup.state().name(),
        sup.fault().name()
    );
    print_temp(serial, t_out_mc);
    let _ = ufmt::uwrite!(serial, " tin_mc=");
    print_temp(serial, t_in_mc);
    let _ = ufmt::uwriteln!(
        serial,
        " p1_counts={} p1_mv={} p1_kpa_x10={} p2_counts={} p2_mv={} p2_kpa_x10={} dp_mv={} flow_hz_x10={} flow_lmin_x100={} flow_pulses={} k1fb={} runen={} heat_sp={} heat_out={} pump_sp={} pump_out={} fan_sp={} fan_out={}",
        p1_counts,
        p1_mv,
        pressure::mv_to_kpa_x10(&P1_CAL, p1_mv),
        p2_counts,
        p2_mv,
        pressure::mv_to_kpa_x10(&P2_CAL, p2_mv),
        p2_mv as i32 - p1_mv as i32,
        flow_hz_x10,
        flow::lmin_x100(flow_hz_x10),
        flow::count(),
        k1_feedback as u8,
        out.run_en as u8,
        sp_heat,
        out.heat_pct,
        sp_pump,
        out.pump_pct,
        sp_fan,
        out.fan_pct
    );
}
