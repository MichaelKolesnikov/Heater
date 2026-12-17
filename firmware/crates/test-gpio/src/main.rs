//! Passive startup check. Drive all three MOS inputs LOW for a meter check.
//! READ reports MCU output latches only. It cannot verify current in a load.
#![no_std]
#![no_main]
#![feature(abi_avr_interrupt)]

use arduino_hal::prelude::*;
use panic_halt as _;

use crate::protocol::{Command, LineReader};

mod protocol;
mod time;

#[avr_device::interrupt(atmega328p)]
fn TIMER0_COMPA() {
    time::on_tick();
}

#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().unwrap();
    let pins = arduino_hal::pins!(dp);
    let mut serial = arduino_hal::default_serial!(dp, pins, 57600);

    let mut heater = pins.d5.into_output();
    let mut pump = pins.d9.into_output();
    let mut fan = pins.d10.into_output();
    heater.set_low();
    pump.set_low();
    fan.set_low();
    let mut led = pins.d13.into_output();
    led.set_low();

    time::init(dp.TC0);
    unsafe { avr_device::interrupt::enable() };

    let mut lines = LineReader::new();
    let mut next_print = 0;
    let _ = ufmt::uwriteln!(
        &mut serial,
        "test-gpio MOS: D5 D9 D10 held LOW. PING HELP READ"
    );
    loop {
        let now = time::millis();
        let mut read = time::reached(now, next_print);
        if let Ok(byte) = serial.read()
            && let Some(line) = lines.push(byte)
        {
            match protocol::parse(line) {
                Command::Ping => {
                    let _ = ufmt::uwriteln!(&mut serial, "PONG");
                }
                Command::Help => {
                    let _ = ufmt::uwriteln!(&mut serial, "PING HELP READ");
                }
                Command::Read => read = true,
                _ => {
                    let _ = ufmt::uwriteln!(&mut serial, "ERR UNKNOWN");
                }
            }
        }
        if read {
            led.toggle();
            let _ = ufmt::uwriteln!(
                &mut serial,
                "GPIO D5={} D9={} D10={}",
                heater.is_set_high() as u8,
                pump.is_set_high() as u8,
                fan.is_set_high() as u8
            );
            next_print = now.wrapping_add(1000);
        }
    }
}
