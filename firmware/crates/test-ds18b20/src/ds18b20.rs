//! DS18B20 temperature reads on top of the 1-Wire master.
//!
//! Conversion is broadcast (SKIP ROM + CONVERT T) so both probes convert
//! together; the caller waits >= 750 ms (12-bit) and then reads each
//! scratchpad individually by ROM id. That keeps the supervisor loop
//! non-blocking: start a conversion, poll later, read.

use crate::onewire::{OneWire, RomId, crc8};
// NOTE: local copy for this standalone test crate (no local deps).
// Originally from crates/thermal-core/src/ds18b20.rs, minus assign_probes.
use arduino_hal::port::PinOps;

const CMD_CONVERT_T: u8 = 0x44;
const CMD_READ_SCRATCHPAD: u8 = 0xBE;

/// Minimum time a 12-bit conversion needs before the scratchpad is valid.
pub const CONVERSION_TIME_MS: u32 = 750;
/// Power-on reset scratchpad temperature register value (85.0 C). Seeing
/// this after a completed conversion means the device did not convert;
/// treated as a read failure (fail-safe: the demo trips on it, and any
/// genuine 85 C reading trips the 50 C limit anyway).
const POWER_ON_RAW: i16 = 0x0550;

/// Start a temperature conversion on every device on the bus.
/// Returns false if no device answered the reset/presence.
pub fn convert_all<PIN: PinOps>(bus: &mut OneWire<PIN>) -> bool {
    if !bus.reset() {
        return false;
    }
    bus.skip_rom();
    bus.write_byte(CMD_CONVERT_T);
    true
}

/// Read and CRC-check the 9-byte scratchpad of one addressed device.
pub fn read_scratchpad<PIN: PinOps>(bus: &mut OneWire<PIN>, rom: &RomId) -> Option<[u8; 9]> {
    if !bus.reset() {
        return None;
    }
    bus.match_rom(rom);
    bus.write_byte(CMD_READ_SCRATCHPAD);
    let mut scratch = [0u8; 9];
    for b in scratch.iter_mut() {
        *b = bus.read_byte();
    }
    if crc8(&scratch[..8]) != scratch[8] {
        return None;
    }
    Some(scratch)
}

/// Temperature from a scratchpad, in milli-degrees C (raw LSB = 1/16 C).
/// Returns None for the power-on-reset sentinel value.
pub fn temp_millic(scratch: &[u8; 9]) -> Option<i32> {
    let raw = i16::from_le_bytes([scratch[0], scratch[1]]);
    if raw == POWER_ON_RAW {
        return None;
    }
    // 1 LSB = 62.5 milli-C, so milliC = raw * 125 / 2.
    Some(raw as i32 * 125 / 2)
}

/// Raw temperature register (1/16 C units) from a scratchpad.
pub fn temp_raw(scratch: &[u8; 9]) -> i16 {
    i16::from_le_bytes([scratch[0], scratch[1]])
}
