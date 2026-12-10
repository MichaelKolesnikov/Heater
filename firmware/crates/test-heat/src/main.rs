//! `test-heat` - bench test for the heater command output on D5 only.
//! The level is time-proportioned over a 100 ms burst frame (whole mains
//! cycles, for a zero-cross SSR; see HEAT_BURST_FRAME_MS in thermal-core
//! config.rs). Tests are hard-limited (duty <= 128/255, <= 5 s) until the
//! real heater/regulator hardware is confirmed.
//!
//! This firmware does not drive RUN_EN/D8, so the K1-powered heater
//! branch stays unpowered - the D5 *signal* is what is being tested.
//! For a powered heater test use `uno-test` (RUNEN + TEST HEAT together).

#![no_std]
#![no_main]
#![feature(abi_avr_interrupt)]

use arduino_hal::prelude::*;
use panic_halt as _;

use crate::protocol::{Command, LineReader};
use crate::timed::TimedDuty;

mod protocol;
/// Local copy (keep in sync with thermal-core config.rs): burst frame.
mod time;
mod timed;

const HEAT_BURST_FRAME_MS: u32 = 100;

const HEAT_TEST_MAX_DUTY: u8 = 128;
const HEAT_TEST_MAX_SECS: u32 = 5;

#[avr_device::interrupt(atmega328p)]
fn TIMER0_COMPA() {
    time::on_tick();
}

#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().unwrap();
    let pins = arduino_hal::pins!(dp);
    let mut serial = arduino_hal::default_serial!(dp, pins, 57600);

    let mut heat = pins.d5.into_output();
    heat.set_low();
    let mut led = pins.d13.into_output();
    led.set_low();

    time::init(dp.TC0);
    unsafe { avr_device::interrupt::enable() };

    let mut lines = LineReader::new();
    let mut test = TimedDuty::OFF;
    let mut next_blink = 0u32;

    let _ = ufmt::uwriteln!(
        serial,
        "test-heat ready. D5 burst signal only (RUN_EN not driven).\r"
    );
    let _ = ufmt::uwriteln!(
        serial,
        "TEST HEAT <0..128> <1..5 s> | TEST OFF | STATUS - hard limits until heater hw confirmed.\r"
    );

    loop {
        let now = time::millis();

        if let Ok(byte) = serial.read()
            && let Some(line) = lines.push(byte)
        {
            match protocol::parse(line) {
                Command::Ping => {
                    let _ = ufmt::uwriteln!(serial, "PONG");
                }
                Command::Help => {
                    let _ = ufmt::uwriteln!(
                        serial,
                        "PING | STATUS | TEST HEAT <0..128> <1..5 s> | TEST OFF"
                    );
                }
                Command::Status => {
                    let duty = test.current_duty(now);
                    let _ = ufmt::uwriteln!(
                        serial,
                        "HEAT duty={} pct={} left_ms={} pin_high={}",
                        duty,
                        duty as u32 * 100 / 255,
                        test.remaining_ms(now),
                        heat.is_set_high() as u8
                    );
                }
                Command::TestHeat(duty, secs) => {
                    if duty > HEAT_TEST_MAX_DUTY || secs == 0 || secs > HEAT_TEST_MAX_SECS {
                        let _ = ufmt::uwriteln!(serial, "ERR HEAT_LIMIT duty<=128 secs<=5");
                    } else {
                        test.start(duty, secs * 1000, now);
                        let _ = ufmt::uwriteln!(serial, "OK TEST HEAT {} {}", duty, secs);
                    }
                }
                Command::TestOff => {
                    test.stop();
                    heat.set_low();
                    let _ = ufmt::uwriteln!(serial, "OK TEST OFF");
                }
                _ => {
                    let _ = ufmt::uwriteln!(serial, "ERR UNKNOWN (HELP)");
                }
            }
        }

        if test.expired(now) {
            test.stop();
            heat.set_low();
            let _ = ufmt::uwriteln!(serial, "TEST_EXPIRED HEAT");
        }

        let heat_pct = test.current_duty(now) as u32 * 100 / 255;
        if heat_pct > 0 && (now % HEAT_BURST_FRAME_MS) < heat_pct {
            heat.set_high();
        } else {
            heat.set_low();
        }

        if time::reached(now, next_blink) {
            led.toggle();
            next_blink = now + 1000;
        }
    }
}
