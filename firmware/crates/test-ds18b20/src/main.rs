//! `test-ds18b20` - bench test for the shared 1-Wire bus on D4 with the
//! two DS18B20 probes (R1 pull-up in hardware). Enumerates ROM ids at
//! boot and prints each device's temperature (milli-C + raw/16) every
//! second. Use SCAN output to fill OUTLET_ROM/INLET_ROM in
//! thermal-core config.rs. Commands: PING HELP READ SCAN.

#![no_std]
#![no_main]
#![feature(abi_avr_interrupt)]

use arduino_hal::prelude::*;
use panic_halt as _;

use crate::ds18b20::CONVERSION_TIME_MS;
use crate::onewire::{OneWire, RomId};
use crate::protocol::{Command, LineReader};

mod ds18b20;
mod onewire;
mod protocol;
mod time;

type Console = arduino_hal::hal::usart::Usart0<arduino_hal::DefaultClock>;

#[avr_device::interrupt(atmega328p)]
fn TIMER0_COMPA() {
    time::on_tick();
}

fn print_rom(serial: &mut Console, rom: &RomId) {
    for b in rom.0.iter() {
        let _ = ufmt::uwrite!(serial, "{:02X}", *b);
    }
}

fn print_scan(serial: &mut Console, found: &[RomId]) {
    let _ = ufmt::uwriteln!(serial, "SCAN found={}", found.len());
    for (i, rom) in found.iter().enumerate() {
        let _ = ufmt::uwrite!(serial, "  [{}] ROM ", i);
        print_rom(serial, rom);
        let _ = ufmt::uwriteln!(
            serial,
            " fam={:02X} crc_ok={}",
            rom.family(),
            rom.crc_ok() as u8
        );
    }
}

fn print_temps(serial: &mut Console, found: &[RomId], scratch: &[Option<[u8; 9]>]) {
    if found.is_empty() {
        let _ = ufmt::uwriteln!(serial, "DS18B20 found=0 - check DQ/pull-up/+5V/GND wiring");
        return;
    }
    for (i, rom) in found.iter().enumerate() {
        let _ = ufmt::uwrite!(serial, "DS18B20 [{}] ROM ", i);
        print_rom(serial, rom);
        match scratch.get(i) {
            Some(Some(s)) => {
                let _ = ufmt::uwrite!(serial, " temp_mc=");
                match ds18b20::temp_millic(s) {
                    Some(mc) => {
                        let _ = ufmt::uwrite!(serial, "{} raw16={}", mc, ds18b20::temp_raw(s));
                    }
                    None => {
                        let _ = ufmt::uwrite!(serial, "ERR raw16={}", ds18b20::temp_raw(s));
                    }
                }
            }
            _ => {
                let _ = ufmt::uwrite!(serial, " temp_mc=ERR");
            }
        }
        let _ = ufmt::uwriteln!(serial, "");
    }
}

#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().unwrap();
    let pins = arduino_hal::pins!(dp);
    let mut serial = arduino_hal::default_serial!(dp, pins, 57600);

    let mut bus = OneWire::new(pins.d4.into_opendrain_high());
    let mut led = pins.d13.into_output();
    led.set_low();

    time::init(dp.TC0);
    unsafe { avr_device::interrupt::enable() };

    let mut lines = LineReader::new();
    let mut found_buf = [RomId::ZERO; 4];
    let mut nfound = bus.search_all(&mut found_buf);
    let mut scratch: [Option<[u8; 9]>; 4] = [None; 4];

    let mut converting = false;
    let mut convert_started = 0u32;
    let mut next_convert = 0u32;
    let mut next_print = 0u32;

    let _ = ufmt::uwriteln!(serial, "test-ds18b20 ready. D4 DQ. PING/HELP/READ/SCAN.\r");
    print_scan(&mut serial, &found_buf[..nfound]);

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
                    let _ = ufmt::uwriteln!(serial, "PING | READ | SCAN (re-enumerate ROM ids)");
                }
                Command::Read => print_temps(&mut serial, &found_buf[..nfound], &scratch),
                Command::Scan => {
                    nfound = bus.search_all(&mut found_buf);
                    scratch = [None; 4];
                    print_scan(&mut serial, &found_buf[..nfound]);
                }
                _ => {
                    let _ = ufmt::uwriteln!(serial, "ERR UNKNOWN (HELP)");
                }
            }
        }

        if !converting && time::reached(now, next_convert) {
            if ds18b20::convert_all(&mut bus) {
                converting = true;
                convert_started = now;
            } else {
                scratch = [None; 4];
                next_convert = now + 1000;
            }
        }
        if converting && time::elapsed_ms(now, convert_started) >= CONVERSION_TIME_MS {
            for i in 0..nfound {
                let rom = found_buf[i];
                scratch[i] = ds18b20::read_scratchpad(&mut bus, &rom);
            }
            converting = false;
            next_convert = now + 250;
        }

        if time::reached(now, next_print) {
            led.toggle();
            print_temps(&mut serial, &found_buf[..nfound], &scratch);
            next_print = now + 1000;
        }
    }
}
