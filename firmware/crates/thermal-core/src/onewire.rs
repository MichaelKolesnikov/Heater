//! Bit-banged 1-Wire master for the shared DQ line (D4).
//!
//! The pin is used as open-drain: driving low is the only way the master
//! pulls the bus; "release" lets the external 4.7 kOhm pull-up (R1) take
//! it high. Both DS18B20 probes are 3-pin powered from +5 V, so no parasite
//! power timing is needed. All timing is in microseconds from the 16 MHz
//! clock. Only the time-critical part of each slot masks interrupts.

use arduino_hal::avr_device::interrupt;
use arduino_hal::port::{Pin, PinOps, mode};

/// Dallas/Maxim CRC-8 (reflected polynomial 0x8C) over `data`.
pub fn crc8(data: &[u8]) -> u8 {
    let mut crc: u8 = 0;
    for &byte in data {
        let mut b = byte;
        for _ in 0..8 {
            let mix = (crc ^ b) & 1;
            crc >>= 1;
            if mix != 0 {
                crc ^= 0x8C;
            }
            b >>= 1;
        }
    }
    crc
}

/// A 1-Wire ROM id: [family_code, serial bytes..., crc8]. DS18B20 family
/// code is 0x28.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct RomId(pub [u8; 8]);

impl RomId {
    pub const ZERO: RomId = RomId([0; 8]);
    pub fn is_zero(&self) -> bool {
        self.0 == [0; 8]
    }
    pub fn crc_ok(&self) -> bool {
        crc8(&self.0[..7]) == self.0[7]
    }
    pub fn family(&self) -> u8 {
        self.0[0]
    }
}

const CMD_READ_ROM: u8 = 0x33;
const CMD_MATCH_ROM: u8 = 0x55;
const CMD_SKIP_ROM: u8 = 0xCC;
const CMD_SEARCH_ROM: u8 = 0xF0;

pub struct OneWire<PIN: PinOps> {
    pin: Pin<mode::OpenDrain, PIN>,
}

impl<PIN: PinOps> OneWire<PIN> {
    pub fn new(pin: Pin<mode::OpenDrain, PIN>) -> Self {
        Self { pin }
    }

    fn drive_low(&mut self) {
        self.pin.set_low();
    }

    fn release(&mut self) {
        self.pin.set_high();
    }

    fn read_line(&self) -> bool {
        self.pin.is_high()
    }

    /// Reset pulse + presence detect. Returns true if a device answered.
    pub fn reset(&mut self) -> bool {
        self.drive_low();
        arduino_hal::delay_us(480);
        let present = interrupt::free(|_| {
            self.release();
            arduino_hal::delay_us(70);
            !self.read_line()
        });
        arduino_hal::delay_us(410);
        present
    }

    pub fn write_bit(&mut self, bit: bool) {
        interrupt::free(|_| {
            self.drive_low();
            if bit {
                arduino_hal::delay_us(6);
            } else {
                arduino_hal::delay_us(60);
            }
            self.release();
        });
        arduino_hal::delay_us(64);
    }

    pub fn read_bit(&mut self) -> bool {
        let bit = interrupt::free(|_| {
            self.drive_low();
            arduino_hal::delay_us(6);
            self.release();
            arduino_hal::delay_us(9);
            self.read_line()
        });
        arduino_hal::delay_us(55);
        bit
    }

    pub fn write_byte(&mut self, mut byte: u8) {
        for _ in 0..8 {
            self.write_bit(byte & 1 != 0);
            byte >>= 1;
        }
    }

    pub fn read_byte(&mut self) -> u8 {
        let mut byte: u8 = 0;
        for i in 0..8 {
            if self.read_bit() {
                byte |= 1 << i;
            }
        }
        byte
    }

    pub fn skip_rom(&mut self) {
        self.write_byte(CMD_SKIP_ROM);
    }

    pub fn match_rom(&mut self, rom: &RomId) {
        self.write_byte(CMD_MATCH_ROM);
        for &b in rom.0.iter() {
            self.write_byte(b);
        }
    }

    /// Read the single device ROM (only valid with exactly one device).
    pub fn read_rom(&mut self) -> Option<RomId> {
        if !self.reset() {
            return None;
        }
        self.write_byte(CMD_READ_ROM);
        let mut id = [0u8; 8];
        for b in id.iter_mut() {
            *b = self.read_byte();
        }
        let rom = RomId(id);
        if rom.crc_ok() { Some(rom) } else { None }
    }

    /// Enumerate all devices on the bus with SEARCH_ROM.
    /// Returns the devices found (CRC-valid only), up to `out.len()`.
    pub fn search_all(&mut self, out: &mut [RomId]) -> usize {
        let mut found = 0usize;
        let mut prev = RomId::ZERO;
        // Position (1..=64) of the last discrepancy to revisit; 0 = start.
        let mut last_discrepancy: i32 = 0;

        loop {
            if !self.reset() {
                break;
            }
            self.write_byte(CMD_SEARCH_ROM);

            let mut id = [0u8; 8];
            let mut last_zero: i32 = 0;
            let mut completed = true;

            for bit_num in 1..=64i32 {
                let marker = (bit_num - 1) as usize;
                let id_bit = self.read_bit();
                let cmp_bit = self.read_bit();

                if id_bit && cmp_bit {
                    // No devices responded.
                    completed = false;
                    break;
                }

                let search_dir = if id_bit != cmp_bit {
                    // All responding devices agree; take their bit.
                    id_bit
                } else if bit_num == last_discrepancy {
                    true
                } else if bit_num > last_discrepancy {
                    false
                } else {
                    // Follow the previous device's bit here.
                    (prev.0[marker / 8] >> (marker % 8)) & 1 != 0
                };

                if !id_bit && !cmp_bit && !search_dir {
                    // Discrepancy resolved towards 0: revisit this level.
                    last_zero = bit_num;
                }

                if search_dir {
                    id[marker / 8] |= 1 << (marker % 8);
                }
                self.write_bit(search_dir);
            }

            if !completed {
                break;
            }

            let rom = RomId(id);
            if !rom.crc_ok() || rom.is_zero() {
                // An all-zero id is a floating/absent bus artifact (its
                // CRC trivially "matches"), never a real device.
                break;
            }
            prev = rom;
            if found < out.len() {
                out[found] = rom;
                found += 1;
            }

            if last_zero == 0 {
                break;
            }
            last_discrepancy = last_zero;
            if found >= out.len() {
                break;
            }
        }
        found
    }
}
