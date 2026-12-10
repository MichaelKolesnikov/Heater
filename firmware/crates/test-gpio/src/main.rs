//! `test-gpio` - bench test for the contactor GPIO pair: D7 `K1_FB`
//! input (INPUT_PULLUP; LOW = K1 aux contact closed) and D8 `RUN_EN`
//! output (K1 coil driver enable, via R3/Q1 in hardware; R4 pulls the
//! gate down when the pin is not driven).
//!
//! `RUNEN ON` energises the K1 coil, which powers all three load
//! branches - treat it like the real thing. It auto-offs after 30 s.
//! Commands: PING HELP READ RUNEN ON|OFF. Prints state every second.

#![no_std]
#![no_main]
#![feature(abi_avr_interrupt)]

use arduino_hal::prelude::*;
use panic_halt as _;

use crate::protocol::{Command, LineReader};

mod protocol;
mod time;

const RUNEN_AUTO_OFF_MS: u32 = 30_000;

#[avr_device::interrupt(atmega328p)]
fn TIMER0_COMPA() {
    time::on_tick();
}

#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().unwrap();
    let pins = arduino_hal::pins!(dp);
    let mut serial = arduino_hal::default_serial!(dp, pins, 57600);

    let k1_fb = pins.d7.into_pull_up_input();
    let mut run_en = pins.d8.into_output();
    run_en.set_low();
    let mut led = pins.d13.into_output();
    led.set_low();

    time::init(dp.TC0);
    unsafe { avr_device::interrupt::enable() };

    let mut lines = LineReader::new();
    let mut runen_until: Option<(u32, u32)> = None;
    let mut next_print = 0u32;

    let _ = ufmt::uwriteln!(
        serial,
        "test-gpio ready. D7=K1_FB in, D8=RUN_EN out. PING/HELP/READ/RUNEN ON|OFF.\r"
    );
    let _ = ufmt::uwriteln!(
        serial,
        "WARNING: RUNEN ON energises K1 coil (all load branches powered), auto-off 30 s.\r"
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
                    let _ = ufmt::uwriteln!(serial, "PING | READ | RUNEN ON (30 s) | RUNEN OFF");
                }
                Command::Read => {
                    let _ = ufmt::uwriteln!(
                        serial,
                        "GPIO k1fb_low={} runen={}",
                        k1_fb.is_low() as u8,
                        run_en.is_set_high() as u8
                    );
                }
                Command::RunEn(true) => {
                    run_en.set_high();
                    runen_until = Some((now, RUNEN_AUTO_OFF_MS));
                    let _ = ufmt::uwriteln!(serial, "OK RUNEN ON (auto-off 30 s)");
                }
                Command::RunEn(false) => {
                    run_en.set_low();
                    runen_until = None;
                    let _ = ufmt::uwriteln!(serial, "OK RUNEN OFF");
                }
                _ => {
                    let _ = ufmt::uwriteln!(serial, "ERR UNKNOWN (HELP)");
                }
            }
        }

        if let Some((started, dur)) = runen_until
            && time::elapsed_ms(now, started) >= dur
        {
            run_en.set_low();
            runen_until = None;
            let _ = ufmt::uwriteln!(serial, "RUNEN_AUTO_OFF");
        }

        if time::reached(now, next_print) {
            led.toggle();
            let _ = ufmt::uwriteln!(
                serial,
                "GPIO k1fb_low={} runen={}",
                k1_fb.is_low() as u8,
                run_en.is_set_high() as u8
            );
            next_print = now + 1000;
        }
    }
}
