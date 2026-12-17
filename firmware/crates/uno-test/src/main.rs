//! Sensor checks and timed MOS tests. Every active output can power a load.
//! Heat is available only during a pump test with confirmed circulation.
#![no_std]
#![no_main]
#![feature(abi_avr_interrupt)]

use arduino_hal::hal::wdt::{Timeout, Wdt};
use arduino_hal::simple_pwm::*;
use panic_halt as _;
use thermal_core::config::{P1_CAL, P2_CAL};
use thermal_core::ds18b20::{self, Temperatures};
use thermal_core::onewire::{OneWire, RomId};
use thermal_core::protocol::{self, Command, LineReader};
use thermal_core::supervisor::{Inputs, State, Supervisor};
use thermal_core::timed::TimedDuty;
use thermal_core::{flow, mos, pressure, rx, time};

type Console = arduino_hal::hal::usart::Usart0<arduino_hal::DefaultClock>;

#[avr_device::interrupt(atmega328p)]
fn TIMER2_COMPA() {
    time::on_tick();
}

#[avr_device::interrupt(atmega328p)]
fn INT0() {
    flow::inc();
}

#[avr_device::interrupt(atmega328p)]
fn USART_RX() {
    rx::on_byte();
}

#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().unwrap();
    let pins = arduino_hal::pins!(dp);
    // Keep the low port latches behind all three PWM outputs. Do not
    // connect a timer until the corresponding command is nonzero.
    let timer0 = Timer0Pwm::new(dp.TC0, Prescaler::Prescale64);
    let timer1 = Timer1Pwm::new(dp.TC1, Prescaler::Prescale64);
    let mut heat = pins.d5.into_output().into_pwm(&timer0);
    let mut pump = pins.d9.into_output().into_pwm(&timer1);
    let mut fan = pins.d10.into_output().into_pwm(&timer1);
    mos::drive(&mut heat, 0);
    mos::drive(&mut pump, 0);
    mos::drive(&mut fan, 0);

    let mut serial = arduino_hal::default_serial!(dp, pins, 57600);
    serial.listen(arduino_hal::hal::usart::Event::RxComplete);
    let mut led = pins.d13.into_output();
    let mut adc = arduino_hal::Adc::new(dp.ADC, Default::default());
    let a0 = pins.a0.into_analog_input(&mut adc);
    let a1 = pins.a1.into_analog_input(&mut adc);
    let _flow_pin = pins.d2.into_floating_input();
    let mut bus = OneWire::new(pins.d4.into_opendrain_high());

    // Hardware PWM continues autonomously. Reset to IDLE if the main
    // loop stops servicing the outputs, or the millisecond clock stalls.
    let mut watchdog = Wdt::new(dp.WDT, dp.CPU.mcusr());
    watchdog.start(Timeout::Ms1000).unwrap();
    let mut last_feed = 0;
    time::init(dp.TC2);
    dp.EXINT.eicra().modify(|_, w| w.isc0().set(0x02));
    dp.EXINT.eimsk().modify(|_, w| w.int0().set_bit());
    unsafe { avr_device::interrupt::enable() };

    let mut lines = LineReader::new();
    let mut sup = Supervisor::new();
    let mut found = [RomId::ZERO; 4];
    let nfound = bus.search_all(&mut found);
    let (outlet, inlet) = ds18b20::assign_probes(&found[..nfound]);
    let mut temperatures = Temperatures::new(outlet, inlet);
    let mut pump_test = TimedDuty::OFF;
    let mut fan_test = TimedDuty::OFF;
    let mut heat_test = TimedDuty::OFF;
    let mut next_telemetry = 0;
    let mut telemetry = true;
    let _ = ufmt::uwriteln!(
        &mut serial,
        "uno-test MOS. Outputs directly power loads. HELP"
    );

    loop {
        temperatures.poll(&mut bus);
        let now = time::millis();
        let inp = Inputs {
            now_ms: now,
            t_out_mc: temperatures.outlet_mc,
            t_in_mc: temperatures.inlet_mc,
            flow_pulses: flow::count(),
        };
        let previous = sup.state();
        sup.tick(&inp);
        let received = rx::pop();
        let cmd = match received {
            Ok(Some(b)) => lines.push(b).map(protocol::parse),
            Ok(None) => None,
            Err(()) => {
                lines = LineReader::new();
                Some(Command::Stop)
            }
        };
        if pump_test.expired(now) {
            pump_test.stop();
            heat_test.stop();
            sup.command_stop();
        }
        if fan_test.expired(now) {
            fan_test.stop();
        }
        if heat_test.expired(now) {
            heat_test.stop();
        }

        let mut scan = false;
        let mut reply = "";
        let healthy = inp.checked_outlet().is_ok() && sup.state() != State::FaultLatched;
        if let Some(c) = cmd {
            reply = match c {
                Command::Ping => "PONG",
                Command::Help => {
                    "PING READ SCAN TELEMETRY ON|OFF STOP CLEAR\nTEST PUMP|FAN 0..255 1..30s\nTEST HEAT 0..128 1..5s (pump + flow required)\nTEST OFF / STOPALL"
                }
                Command::Telemetry(on) => {
                    telemetry = on;
                    "OK TELEMETRY"
                }
                Command::Read => "",
                Command::Scan
                    if pump_test.is_active() || fan_test.is_active() || heat_test.is_active() =>
                {
                    "ERR STOP FIRST"
                }
                Command::Scan => {
                    scan = true;
                    ""
                }
                Command::ClearFault => {
                    if sup.command_clear(&inp).is_ok() {
                        "OK CLEAR"
                    } else {
                        "ERR TEMP"
                    }
                }
                Command::TestOff | Command::StopAll | Command::Stop => {
                    pump_test.stop();
                    fan_test.stop();
                    heat_test.stop();
                    sup.command_stop();
                    if received.is_err() {
                        "ERR RX STOP"
                    } else {
                        "OK OFF"
                    }
                }
                Command::TestPump(0, _) => {
                    pump_test.stop();
                    heat_test.stop();
                    sup.command_stop();
                    "OK PUMP OFF"
                }
                Command::TestHeat(0, _) => {
                    heat_test.stop();
                    "OK HEAT OFF"
                }
                Command::TestFan(0, _) => {
                    fan_test.stop();
                    "OK FAN OFF"
                }
                Command::TestPump(..) | Command::TestHeat(..) | Command::TestFan(..)
                    if !healthy =>
                {
                    "ERR TEMP OR FAULT"
                }
                Command::TestPump(v, secs @ 1..=30) => {
                    sup.set_pump_pct(100);
                    if sup.state() == State::Idle && sup.command_start(&inp).is_err() {
                        "ERR START"
                    } else {
                        pump_test.start(v, secs * 1000, now);
                        "OK TEST PUMP"
                    }
                }
                Command::TestFan(v, secs @ 1..=30) => {
                    fan_test.start(v, secs * 1000, now);
                    "OK TEST FAN"
                }
                Command::TestHeat(v @ 1..=128, secs @ 1..=5) => {
                    if sup.state() != State::Running
                        || sup.flow_hz_x10() == 0
                        || !pump_test.is_active()
                    {
                        "ERR NEED FLOW"
                    } else {
                        heat_test.start(v, secs * 1000, now);
                        "OK TEST HEAT"
                    }
                }
                _ => "ERR COMMAND OR RANGE",
            };
        }

        if !healthy || sup.state() == State::FaultLatched {
            pump_test.stop();
            fan_test.stop();
            heat_test.stop();
        }
        if sup.state() != State::Running || sup.flow_hz_x10() == 0 || !pump_test.is_active() {
            heat_test.stop();
        }
        mos::drive(&mut heat, heat_test.current_duty(now));
        mos::drive(&mut pump, pump_test.current_duty(now));
        mos::drive(&mut fan, fan_test.current_duty(now));
        if inp.now_ms != last_feed {
            watchdog.feed();
            last_feed = inp.now_ms;
        }

        if scan {
            let n = bus.search_all(&mut found);
            let _ = ufmt::uwriteln!(&mut serial, "SCAN found {}", n);
            for rom in &found[..n] {
                let _ = ufmt::uwrite!(&mut serial, "ROM ");
                print_rom(&mut serial, Some(*rom));
                let _ = ufmt::uwriteln!(&mut serial, "");
            }
        }
        if !reply.is_empty() {
            let _ = ufmt::uwriteln!(&mut serial, "{}", reply);
        }
        if previous != sup.state() {
            let _ = ufmt::uwriteln!(
                &mut serial,
                "STATE {} fault={}",
                sup.state().name(),
                sup.fault().name()
            );
        }
        if cmd == Some(Command::Read) || (telemetry && time::reached(now, next_telemetry)) {
            led.toggle();
            print_sens(
                &mut serial,
                adc.read_blocking(&a0),
                adc.read_blocking(&a1),
                inp.t_out_mc,
                inp.t_in_mc,
                sup.flow_hz_x10(),
            );
            next_telemetry = now.wrapping_add(1000);
        }
    }
}

fn print_rom(s: &mut Console, rom: Option<RomId>) {
    if let Some(id) = rom {
        for b in id.0 {
            let _ = ufmt::uwrite!(s, "{:02X}", b);
        }
    } else {
        let _ = ufmt::uwrite!(s, "ERR");
    }
}

fn print_temp(s: &mut Console, v: Option<i32>) {
    if let Some(mc) = v {
        let _ = ufmt::uwrite!(s, "{}", mc);
    } else {
        let _ = ufmt::uwrite!(s, "ERR");
    }
}

fn print_sens(
    serial: &mut Console,
    c0: u16,
    c1: u16,
    t_out_mc: Option<i32>,
    t_in_mc: Option<i32>,
    flow_hz_x10: u32,
) {
    let mv0 = pressure::counts_to_mv(c0);
    let mv1 = pressure::counts_to_mv(c1);
    let _ = ufmt::uwrite!(serial, "SENS tout_mc=");
    print_temp(serial, t_out_mc);
    let _ = ufmt::uwrite!(serial, " tin_mc=");
    print_temp(serial, t_in_mc);
    let _ = ufmt::uwriteln!(
        serial,
        " p1_counts={} p1_mv={} p1_kpa_x10={} p2_counts={} p2_mv={} p2_kpa_x10={} flow_pulses={} flow_hz_x10={} flow_lmin_x100={}",
        c0,
        mv0,
        pressure::mv_to_kpa_x10(&P1_CAL, mv0),
        c1,
        mv1,
        pressure::mv_to_kpa_x10(&P2_CAL, mv1),
        flow::count(),
        flow_hz_x10,
        flow::lmin_x100(flow_hz_x10)
    );
}
