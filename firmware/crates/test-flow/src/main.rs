//! `test-flow` - bench test for the YF-S201 flow sensor on D2/INT0
//! (open-collector out, R2 pull-up in hardware). Counts pulses in the
//! INT0 interrupt and prints total + windowed frequency + litres/minute
//! (nominal calibration) every second. Commands: PING HELP READ RESET.

#![no_std]
#![no_main]
#![feature(abi_avr_interrupt)]

use arduino_hal::prelude::*;
use panic_halt as _;

use crate::flow::FLOW_PULSES_PER_LITRE;
use crate::protocol::{Command, LineReader};

mod flow;
mod protocol;
mod time;

type Console = arduino_hal::hal::usart::Usart0<arduino_hal::DefaultClock>;

#[avr_device::interrupt(atmega328p)]
fn TIMER0_COMPA() {
    time::on_tick();
}

#[avr_device::interrupt(atmega328p)]
fn INT0() {
    flow::inc();
}

fn print_flow(serial: &mut Console, flow_hz_x10: u32) {
    let _ = ufmt::uwriteln!(
        serial,
        "FLOW pulses={} hz_x10={} lmin_x100={} pulses_per_litre={}",
        flow::count(),
        flow_hz_x10,
        flow::lmin_x100(flow_hz_x10),
        FLOW_PULSES_PER_LITRE
    );
}

#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().unwrap();
    let pins = arduino_hal::pins!(dp);
    let mut serial = arduino_hal::default_serial!(dp, pins, 57600);

    let _flow_pin = pins.d2.into_floating_input(); // INT0 input
    let mut led = pins.d13.into_output();
    led.set_low();

    time::init(dp.TC0);
    dp.EXINT.eicra().modify(|_, w| w.isc0().set(0x02)); // INT0 falling edge
    dp.EXINT.eimsk().modify(|_, w| w.int0().set_bit());
    unsafe { avr_device::interrupt::enable() };

    let mut lines = LineReader::new();
    let mut flow_last_ms = 0u32;
    let mut flow_last_count = 0u32;
    let mut flow_hz_x10 = 0u32;
    let mut next_print = 0u32;

    let _ = ufmt::uwriteln!(
        serial,
        "test-flow ready. D2 pulses. PING/HELP/READ/RESET.\r"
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
                    let _ = ufmt::uwriteln!(serial, "PING | READ | RESET (zero pulse counter)");
                }
                Command::Read => print_flow(&mut serial, flow_hz_x10),
                Command::Reset => {
                    flow::reset();
                    flow_last_count = 0;
                    flow_last_ms = now;
                    flow_hz_x10 = 0;
                    let _ = ufmt::uwriteln!(serial, "OK RESET");
                }
                _ => {
                    let _ = ufmt::uwriteln!(serial, "ERR UNKNOWN (HELP)");
                }
            }
        }

        if time::elapsed_ms(now, flow_last_ms) >= 250 {
            let c = flow::count();
            let delta = c.wrapping_sub(flow_last_count);
            flow_hz_x10 = flow::hz_x10(delta, time::elapsed_ms(now, flow_last_ms));
            flow_last_count = c;
            flow_last_ms = now;
        }

        if time::reached(now, next_print) {
            led.toggle();
            print_flow(&mut serial, flow_hz_x10);
            next_print = now + 1000;
        }
    }
}
