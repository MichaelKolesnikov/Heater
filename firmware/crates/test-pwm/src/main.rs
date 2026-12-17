//! `test-pwm` - bench test for the pump (D9) and fan (D10) PWM command
//! outputs (Timer1, prescaler 64, ~977 Hz). Each test is timed and
//! switches itself off at expiry. Commands: PING HELP STATUS,
//! TEST PUMP|FAN <0..255> <1..30 s>, TEST OFF.
//!
//! Disconnect the loads before measuring signals. The modules act directly.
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

type Console = arduino_hal::hal::usart::Usart0<arduino_hal::DefaultClock>;

const ACT_TEST_MAX_SECS: u32 = 30;

#[avr_device::interrupt(atmega328p)]
fn TIMER0_COMPA() {
    time::on_tick();
}

fn print_status(serial: &mut Console, pump: &TimedDuty, fan: &TimedDuty, now: u32) {
    let _ = ufmt::uwriteln!(
        serial,
        "PWM pump_duty={} pump_left_ms={} fan_duty={} fan_left_ms={}",
        pump.current_duty(now),
        pump.remaining_ms(now),
        fan.current_duty(now),
        fan.remaining_ms(now)
    );
}

#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().unwrap();
    let pins = arduino_hal::pins!(dp);
    let mut serial = arduino_hal::default_serial!(dp, pins, 57600);

    let _heat = pins.d5.into_output();
    let timer1 = Timer1Pwm::new(dp.TC1, Prescaler::Prescale64);
    let mut pump_pin = pins.d9.into_output().into_pwm(&timer1);
    let mut fan_pin = pins.d10.into_output().into_pwm(&timer1);
    pump_pin.disable();
    fan_pin.disable();
    let mut led = pins.d13.into_output();
    led.set_low();

    time::init(dp.TC0);
    unsafe { avr_device::interrupt::enable() };

    let mut lines = LineReader::new();
    let mut pump = TimedDuty::OFF;
    let mut fan = TimedDuty::OFF;
    let mut next_blink = 0u32;

    let _ = ufmt::uwriteln!(
        serial,
        "test-pwm ready. D9=PUMP D10=FAN DISCONNECT LOADS before testing.\r"
    );
    let _ = ufmt::uwriteln!(
        serial,
        "TEST PUMP|FAN <0..255> <1..30 s> | TEST OFF | STATUS\r"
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
                        "PING | STATUS | TEST PUMP|FAN <0..255> <1..30 s> | TEST OFF"
                    );
                }
                Command::Status => print_status(&mut serial, &pump, &fan, now),
                Command::TestPump(duty, secs) => {
                    if secs == 0 || secs > ACT_TEST_MAX_SECS {
                        let _ = ufmt::uwriteln!(serial, "ERR RANGE secs 1..=30");
                    } else {
                        pump.start(duty, secs * 1000, now);
                        let _ = ufmt::uwriteln!(serial, "OK TEST PUMP {} {}", duty, secs);
                    }
                }
                Command::TestFan(duty, secs) => {
                    if secs == 0 || secs > ACT_TEST_MAX_SECS {
                        let _ = ufmt::uwriteln!(serial, "ERR RANGE secs 1..=30");
                    } else {
                        fan.start(duty, secs * 1000, now);
                        let _ = ufmt::uwriteln!(serial, "OK TEST FAN {} {}", duty, secs);
                    }
                }
                Command::TestOff => {
                    pump.stop();
                    fan.stop();
                    pump_pin.disable();
                    fan_pin.disable();
                    let _ = ufmt::uwriteln!(serial, "OK TEST OFF");
                }
                _ => {
                    let _ = ufmt::uwriteln!(serial, "ERR UNKNOWN (HELP)");
                }
            }
        }

        if pump.expired(now) {
            pump.stop();
            pump_pin.disable();
            let _ = ufmt::uwriteln!(serial, "TEST_EXPIRED PUMP");
        }
        if fan.expired(now) {
            fan.stop();
            fan_pin.disable();
            let _ = ufmt::uwriteln!(serial, "TEST_EXPIRED FAN");
        }
        let duty = pump.current_duty(now);
        if duty == 0 {
            pump_pin.disable();
        } else {
            pump_pin.set_duty(duty);
            pump_pin.enable();
        }
        let duty = fan.current_duty(now);
        if duty == 0 {
            fan_pin.disable();
        } else {
            fan_pin.set_duty(duty);
            fan_pin.enable();
        }

        if time::reached(now, next_blink) {
            led.toggle();
            next_blink = now.wrapping_add(1000);
        }
    }
}
