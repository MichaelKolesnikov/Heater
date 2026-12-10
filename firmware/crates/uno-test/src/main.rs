//! `uno-test` - bench firmware that exercises each piece of the thermal
//! stand individually over the USB serial console (57600 baud).
//!
//! Safety posture: at boot every output is OFF (RUN_EN low, all commands
//! zero). Nothing energises a load except an explicit serial command, and
//! every actuator test switches itself off after its duration. The heater
//! test is additionally hard-limited (duty <= 128/255, <= 5 s) until the
//! real heater/driver hardware is confirmed on the bench.
//!
//! Note: the load power branches are fed through contactor K1, so an
//! actuator signal test only moves the real load after `RUNEN ON` - this
//! firmware deliberately does not raise RUN_EN by itself.
//!
//! Commands (see HELP): PING READ SCAN TELEMETRY ON|OFF RUNEN ON|OFF
//! TEST PUMP|FAN <0..=255> <secs> TEST HEAT <0..=128> <secs<=5> TEST OFF
//! STOPALL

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
use thermal_core::time;

const HEAT_TEST_MAX_DUTY: u8 = 128;
const HEAT_TEST_MAX_SECS: u32 = 5;
const ACT_TEST_MAX_SECS: u32 = 30;
const RUNEN_AUTO_OFF_MS: u32 = 30_000;

#[avr_device::interrupt(atmega328p)]
fn TIMER0_COMPA() {
    time::on_tick();
}

#[avr_device::interrupt(atmega328p)]
fn INT0() {
    flow::inc();
}

use thermal_core::timed::TimedDuty as TimedOutput;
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
    let _ = ufmt::uwriteln!(serial, "uno-test commands:");
    let _ = ufmt::uwriteln!(serial, "  PING");
    let _ = ufmt::uwriteln!(serial, "  READ            print one sensor snapshot");
    let _ = ufmt::uwriteln!(serial, "  SCAN            enumerate DS18B20 ROM ids");
    let _ = ufmt::uwriteln!(
        serial,
        "  TELEMETRY ON|OFF  periodic sensor line (default ON)"
    );
    let _ = ufmt::uwriteln!(
        serial,
        "  RUNEN ON|OFF    drive D8/K1 (ON auto-offs after 30 s)"
    );
    let _ = ufmt::uwriteln!(serial, "  TEST PUMP <0..255> <1..30 s>");
    let _ = ufmt::uwriteln!(serial, "  TEST FAN <0..255> <1..30 s>");
    let _ = ufmt::uwriteln!(serial, "  TEST HEAT <0..128> <1..5 s>   (hard limits)");
    let _ = ufmt::uwriteln!(serial, "  TEST OFF / STOPALL");
    let _ = ufmt::uwriteln!(
        serial,
        "NOTE: loads are powered via K1 - RUNEN ON first if needed."
    );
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

    let mut telemetry_on = true;
    let mut next_telemetry = 0u32;

    let mut test_pump = TimedOutput::OFF;
    let mut test_fan = TimedOutput::OFF;
    let mut test_heat = TimedOutput::OFF;
    let mut runen_until: Option<(u32, u32)> = None; // (started_ms, dur_ms)

    let _ = ufmt::uwriteln!(serial, "uno-test ready. Outputs OFF. HELP for commands.\r");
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
                Command::Read => {
                    let _ = ufmt::uwrite!(serial, "READ ");
                    // printed by the telemetry block with READ prefix
                    // handled by immediate call:
                    print_sens(
                        &mut serial,
                        adc.read_blocking(&a0),
                        adc.read_blocking(&a1),
                        k1_fb.is_low(),
                        t_out_mc,
                        t_in_mc,
                        flow_hz_x10,
                        run_en.is_set_high(),
                    );
                }
                Command::Scan => {
                    let n = bus.search_all(&mut found);
                    let _ = ufmt::uwriteln!(serial, "SCAN found {}", n);
                    for rom in found[..n].iter() {
                        let _ = ufmt::uwrite!(serial, "  ROM ");
                        print_rom(&mut serial, rom);
                        let _ = ufmt::uwriteln!(
                            serial,
                            " fam={:02X} crc_ok={}",
                            rom.family(),
                            rom.crc_ok() as u8
                        );
                    }
                }
                Command::Telemetry(on) => {
                    telemetry_on = on;
                    let _ = ufmt::uwriteln!(serial, "OK TELEMETRY {}", on as u8);
                }
                Command::RunEn(on) => {
                    if on {
                        run_en.set_high();
                        runen_until = Some((now, RUNEN_AUTO_OFF_MS));
                        let _ = ufmt::uwriteln!(
                            serial,
                            "OK RUNEN ON (auto-off 30 s) - K1 branch power live"
                        );
                    } else {
                        run_en.set_low();
                        runen_until = None;
                        let _ = ufmt::uwriteln!(serial, "OK RUNEN OFF");
                    }
                }
                Command::TestPump(duty, secs) => {
                    if secs == 0 || secs > ACT_TEST_MAX_SECS {
                        let _ = ufmt::uwriteln!(serial, "ERR RANGE secs 1..=30");
                    } else {
                        test_pump.start(duty, secs * 1000, now);
                        let _ = ufmt::uwriteln!(serial, "OK TEST PUMP {} {}", duty, secs);
                    }
                }
                Command::TestFan(duty, secs) => {
                    if secs == 0 || secs > ACT_TEST_MAX_SECS {
                        let _ = ufmt::uwriteln!(serial, "ERR RANGE secs 1..=30");
                    } else {
                        test_fan.start(duty, secs * 1000, now);
                        let _ = ufmt::uwriteln!(serial, "OK TEST FAN {} {}", duty, secs);
                    }
                }
                Command::TestHeat(duty, secs) => {
                    if duty > HEAT_TEST_MAX_DUTY || secs == 0 || secs > HEAT_TEST_MAX_SECS {
                        let _ = ufmt::uwriteln!(
                            serial,
                            "ERR HEAT_LIMIT duty<=128 secs<=5 (confirm heater hardware first)"
                        );
                    } else {
                        test_heat.start(duty, secs * 1000, now);
                        let _ = ufmt::uwriteln!(serial, "OK TEST HEAT {} {}", duty, secs);
                    }
                }
                Command::TestOff | Command::StopAll => {
                    test_pump.stop();
                    test_fan.stop();
                    test_heat.stop();
                    pump.set_duty(0);
                    fan.set_duty(0);
                    heat.set_low();
                    if matches!(cmd, Command::StopAll) {
                        run_en.set_low();
                        runen_until = None;
                    }
                    let _ = ufmt::uwriteln!(serial, "OK ALL_TEST_OUTPUTS_OFF");
                }
                Command::ParseError => {
                    let _ = ufmt::uwriteln!(serial, "ERR PARSE");
                }
                Command::Unknown => {
                    let _ = ufmt::uwriteln!(serial, "ERR UNKNOWN (HELP)");
                }
                _ => {
                    let _ = ufmt::uwriteln!(serial, "ERR NOT_IN_TEST_FW (HELP)");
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

        // --- timed actuator tests: expiry + apply -------------------------
        if test_pump.expired(now) {
            test_pump.stop();
            pump.set_duty(0);
            let _ = ufmt::uwriteln!(serial, "TEST_EXPIRED PUMP");
        }
        if test_fan.expired(now) {
            test_fan.stop();
            fan.set_duty(0);
            let _ = ufmt::uwriteln!(serial, "TEST_EXPIRED FAN");
        }
        if test_heat.expired(now) {
            test_heat.stop();
            heat.set_low();
            let _ = ufmt::uwriteln!(serial, "TEST_EXPIRED HEAT");
        }
        if let Some((started, dur)) = runen_until
            && time::elapsed_ms(now, started) >= dur
        {
            run_en.set_low();
            runen_until = None;
            let _ = ufmt::uwriteln!(serial, "RUNEN_AUTO_OFF");
        }

        pump.set_duty(test_pump.current_duty(now));
        fan.set_duty(test_fan.current_duty(now));
        // Heater: time-proportioned burst over HEAT_BURST_FRAME_MS.
        let heat_duty = test_heat.current_duty(now);
        let heat_pct = heat_duty as u32 * 100 / 255;
        if heat_pct > 0 && (now % HEAT_BURST_FRAME_MS) < heat_pct {
            heat.set_high();
        } else {
            heat.set_low();
        }

        // --- periodic telemetry -------------------------------------------
        if telemetry_on && time::reached(now, next_telemetry) {
            led.toggle();
            print_sens(
                &mut serial,
                adc.read_blocking(&a0),
                adc.read_blocking(&a1),
                k1_fb.is_low(),
                t_out_mc,
                t_in_mc,
                flow_hz_x10,
                run_en.is_set_high(),
            );
            next_telemetry = now + 1000;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn print_sens(
    serial: &mut Console,
    c0: u16,
    c1: u16,
    k1fb_low: bool,
    t_out_mc: Option<i32>,
    t_in_mc: Option<i32>,
    flow_hz_x10: u32,
    run_en_high: bool,
) {
    let mv0 = pressure::counts_to_mv(c0);
    let mv1 = pressure::counts_to_mv(c1);
    let _ = ufmt::uwrite!(serial, "SENS tout_mc=");
    print_temp(serial, t_out_mc);
    let _ = ufmt::uwrite!(serial, " tin_mc=");
    print_temp(serial, t_in_mc);
    let _ = ufmt::uwriteln!(
        serial,
        " p1_counts={} p1_mv={} p1_kpa_x10={} p2_counts={} p2_mv={} p2_kpa_x10={} flow_pulses={} flow_hz_x10={} flow_lmin_x100={} k1fb_low={} runen={}",
        c0,
        mv0,
        pressure::mv_to_kpa_x10(&P1_CAL, mv0),
        c1,
        mv1,
        pressure::mv_to_kpa_x10(&P2_CAL, mv1),
        flow::count(),
        flow_hz_x10,
        flow::lmin_x100(flow_hz_x10),
        k1fb_low as u8,
        run_en_high as u8
    );
}
