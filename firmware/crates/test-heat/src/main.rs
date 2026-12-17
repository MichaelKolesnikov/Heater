//! D5 signal check with the heating element physically disconnected.
//! A powered MOS module switches on immediately. No probe or flow checks here.
#![no_std]
#![no_main]
#![feature(abi_avr_interrupt)]

use arduino_hal::prelude::*;
use arduino_hal::simple_pwm::*;
use panic_halt as _;

use crate::protocol::{Command, LineReader};
use crate::timed::TimedDuty;

mod protocol;
mod time;
mod timed;

const HEAT_TEST_MAX_DUTY: u8 = 128;
const HEAT_TEST_MAX_SECS: u32 = 5;

#[avr_device::interrupt(atmega328p)]
fn TIMER2_COMPA() {
    time::on_tick();
}

#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().unwrap();
    let pins = arduino_hal::pins!(dp);
    let mut serial = arduino_hal::default_serial!(dp, pins, 57600);

    let _pump = pins.d9.into_output();
    let _fan = pins.d10.into_output();
    let timer0 = Timer0Pwm::new(dp.TC0, Prescaler::Prescale64);
    let mut heat = pins.d5.into_output().into_pwm(&timer0);
    heat.disable();
    let mut led = pins.d13.into_output();
    led.set_low();

    time::init(dp.TC2);
    unsafe { avr_device::interrupt::enable() };

    let mut lines = LineReader::new();
    let mut test = TimedDuty::OFF;
    let mut next_blink = 0u32;

    let _ = ufmt::uwriteln!(
        serial,
        "test-heat ready. D5 PWM. DISCONNECT HEATER. No flow or temperature protection.\r"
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
                        "HEAT duty={} pct={} left_ms={}",
                        duty,
                        duty as u32 * 100 / 255,
                        test.remaining_ms(now)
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
                    heat.disable();
                    let _ = ufmt::uwriteln!(serial, "OK TEST OFF");
                }
                _ => {
                    let _ = ufmt::uwriteln!(serial, "ERR UNKNOWN (HELP)");
                }
            }
        }

        if test.expired(now) {
            test.stop();
            heat.disable();
            let _ = ufmt::uwriteln!(serial, "TEST_EXPIRED HEAT");
        }

        let duty = test.current_duty(now);
        if duty == 0 {
            heat.disable();
        } else {
            heat.set_duty(duty);
            heat.enable();
        }

        if time::reached(now, next_blink) {
            led.toggle();
            next_blink = now.wrapping_add(1000);
        }
    }
}
