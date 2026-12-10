//! `test-pressure` - smallest possible bench test for the two pressure
//! sensors: A0 = p1 (suction), A1 = p2 (discharge). Prints raw ADC counts
//! plus millivolts and placeholder-calibrated kPa x10 every second.
//! Commands: PING HELP READ (print now). Outputs: none (no actuator pins
//! are driven by this firmware).

#![no_std]
#![no_main]
#![feature(abi_avr_interrupt)]

use arduino_hal::prelude::*;
use panic_halt as _;

use crate::config::{P1_CAL, P2_CAL};
use crate::protocol::{Command, LineReader};

mod config;
mod pressure;
mod protocol;
mod time;

type Console = arduino_hal::hal::usart::Usart0<arduino_hal::DefaultClock>;

#[avr_device::interrupt(atmega328p)]
fn TIMER0_COMPA() {
    time::on_tick();
}

fn print_pressures(
    serial: &mut Console,
    adc: &mut arduino_hal::Adc,
    a0: &arduino_hal::port::Pin<arduino_hal::port::mode::Analog, arduino_hal::hal::port::PC0>,
    a1: &arduino_hal::port::Pin<arduino_hal::port::mode::Analog, arduino_hal::hal::port::PC1>,
) {
    let c0 = adc.read_blocking(a0);
    let c1 = adc.read_blocking(a1);
    let mv0 = pressure::counts_to_mv(c0);
    let mv1 = pressure::counts_to_mv(c1);
    let _ = ufmt::uwriteln!(
        serial,
        "PRESS p1_counts={} p1_mv={} p1_kpa_x10={} p2_counts={} p2_mv={} p2_kpa_x10={} dp_mv={}",
        c0,
        mv0,
        pressure::mv_to_kpa_x10(&P1_CAL, mv0),
        c1,
        mv1,
        pressure::mv_to_kpa_x10(&P2_CAL, mv1),
        mv1 as i32 - mv0 as i32
    );
}

#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().unwrap();
    let pins = arduino_hal::pins!(dp);
    let mut serial = arduino_hal::default_serial!(dp, pins, 57600);

    let mut adc = arduino_hal::Adc::new(dp.ADC, Default::default());
    let a0 = pins.a0.into_analog_input(&mut adc);
    let a1 = pins.a1.into_analog_input(&mut adc);
    let mut led = pins.d13.into_output();
    led.set_low();

    time::init(dp.TC0);
    unsafe { avr_device::interrupt::enable() };

    let mut lines = LineReader::new();
    let mut next_print = 0u32;

    let _ = ufmt::uwriteln!(
        serial,
        "test-pressure ready. A0=p1 A1=p2. PING/HELP/READ.\r"
    );
    let _ = ufmt::uwriteln!(
        serial,
        "kPa uses UNVERIFIED placeholder ranges in thermal-core config.rs; trust counts/mV.\r"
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
                    let _ = ufmt::uwriteln!(serial, "PING | READ (print now) | 1 Hz automatic");
                }
                Command::Read => print_pressures(&mut serial, &mut adc, &a0, &a1),
                _ => {
                    let _ = ufmt::uwriteln!(serial, "ERR UNKNOWN (HELP)");
                }
            }
        }

        if time::reached(now, next_print) {
            led.toggle();
            print_pressures(&mut serial, &mut adc, &a0, &a1);
            next_print = now + 1000;
        }
    }
}
