//! Shared logic for the thermal-stand firmware (`uno-test` and `uno-demo`).
//!
//! Everything here is integer-only `no_std`: the ATmega328P has 32 KB flash
//! and 2 KB RAM, so no `alloc` and no floating point anywhere.
//!
//! Pin map (Arduino Uno headers, see hardware README):
//! - A0/A1  pressure sensors p1 (suction) / p2 (discharge), 0.5-4.5 V on 5 V supply
//! - D2     YF-S201 flow pulses (INT0, open-collector with 4.7 kOhm pull-up R2)
//! - D4     shared 1-Wire DQ for two DS18B20 probes (4.7 kOhm pull-up R1)
//! - D5     heater regulator command (time-proportioned burst, see supervisor)
//! - D9/D10 pump / fan PWM commands
//! - D8     RUN_EN: enables the K1 contactor coil driver (Q1)
//! - D7     K1 aux contact feedback, INPUT_PULLUP: LOW == contactor confirmed

#![no_std]

pub mod config;
pub mod ds18b20;
pub mod flow;
pub mod onewire;
pub mod pressure;
pub mod protocol;
pub mod supervisor;
pub mod time;
pub mod timed;
