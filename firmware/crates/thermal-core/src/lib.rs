//! Shared logic for the thermal-stand firmware (`uno-test` and `uno-demo`).
//!
//! Everything here is integer-only `no_std`: the ATmega328P has 32 KB flash
//! and 2 KB RAM, so no `alloc` and no floating point anywhere.
//!
//! Pin map (Arduino Uno headers, see hardware README):
//! - A0/A1  pressure sensors p1 (suction) / p2 (discharge), 0.5-4.5 V on 5 V supply
//! - D2     YF-S201 flow pulses (INT0, open-collector with 4.7 kOhm pull-up R2)
//! - D4     shared 1-Wire DQ for two DS18B20 probes (4.7 kOhm pull-up R1)
//! - D5 / D9 / D10 active-high MOS inputs for heater / pump / fan.
//! - Timer0 and Timer1 provide PWM, Timer2 supplies the millisecond clock.

#![no_std]

pub mod config;
pub mod flow;
pub mod pressure;
pub mod protocol;
pub mod supervisor;
pub mod time;
pub mod timed;

#[cfg(target_arch = "avr")]
pub mod ds18b20;
#[cfg(target_arch = "avr")]
pub mod mos;
#[cfg(target_arch = "avr")]
pub mod onewire;
#[cfg(target_arch = "avr")]
pub mod rx;
