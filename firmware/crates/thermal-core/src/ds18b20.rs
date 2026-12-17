//! DS18B20 temperature reads on top of the 1-Wire master.
//!
//! Conversion is broadcast (SKIP ROM + CONVERT T) so both probes convert
//! together; the caller waits >= 750 ms (12-bit) and then reads each
//! scratchpad individually by ROM id. That keeps the supervisor loop
//! non-blocking: start a conversion, poll later, read.

use crate::onewire::{OneWire, RomId, crc8};
use crate::{config, time};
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
    // A bus held low produces a valid CRC for nine zero bytes.
    if scratch == [0; 9] || crc8(&scratch[..8]) != scratch[8] {
        return None;
    }
    Some(scratch)
}

/// Temperature from a scratchpad, in milli-degrees C (raw LSB = 1/16 C).
/// Returns None for the power-on-reset sentinel value.
pub fn temp_millic(scratch: &[u8; 9]) -> Option<i32> {
    let raw = i16::from_le_bytes([scratch[0], scratch[1]]);
    if raw == POWER_ON_RAW || !(-880..=2000).contains(&raw) {
        return None;
    }
    // 1 LSB = 62.5 milli-C, so milliC = raw * 125 / 2.
    Some(raw as i32 * 125 / 2)
}

/// Raw temperature register (1/16 C units) from a scratchpad.
pub fn temp_raw(scratch: &[u8; 9]) -> i16 {
    i16::from_le_bytes([scratch[0], scratch[1]])
}

/// Assign outlet/inlet probes from a scan result. Honours the fixed ROM
/// constants in `config.rs`; unset ones fall back to scan order (first
/// device = outlet, next distinct device = inlet). Verify on the bench
/// with `uno-test` SCAN and then pin the ROMs in `config.rs`.
pub fn assign_probes(found: &[RomId]) -> (Option<RomId>, Option<RomId>) {
    let mut probes = found
        .iter()
        .copied()
        .filter(|r| r.family() == 0x28 && r.crc_ok());
    let outlet =
        config::OUTLET_ROM.or_else(|| probes.clone().find(|r| Some(*r) != config::INLET_ROM));
    let inlet = config::INLET_ROM.or_else(|| probes.find(|r| Some(*r) != outlet));
    if outlet == inlet {
        return (None, None);
    }
    (outlet, inlet)
}

/// Convenience: read one probe's temperature in milli-C, or None on any
/// bus/CRC/conversion failure.
pub fn read_temp_millic<PIN: PinOps>(bus: &mut OneWire<PIN>, rom: &RomId) -> Option<i32> {
    let scratch = read_scratchpad(bus, rom)?;
    temp_millic(&scratch)
}

/// Keep the latest pair together and time conversions from the end of
/// the convert command. Failed reads invalidate the affected sample.
pub struct Temperatures {
    outlet: Option<RomId>,
    inlet: Option<RomId>,
    converting: Option<u32>,
    next_convert: u32,
    pub outlet_mc: Option<i32>,
    pub inlet_mc: Option<i32>,
}

impl Temperatures {
    pub fn new(outlet: Option<RomId>, inlet: Option<RomId>) -> Self {
        Self {
            outlet,
            inlet,
            converting: None,
            next_convert: 0,
            outlet_mc: None,
            inlet_mc: None,
        }
    }

    pub fn poll<PIN: PinOps>(&mut self, bus: &mut OneWire<PIN>) {
        let now = time::millis();
        if let Some(started) = self.converting {
            if time::elapsed_ms(now, started) >= CONVERSION_TIME_MS {
                self.outlet_mc = self.outlet.and_then(|r| read_temp_millic(bus, &r));
                self.inlet_mc = self.inlet.and_then(|r| read_temp_millic(bus, &r));
                self.converting = None;
                self.next_convert = now.wrapping_add(250);
            }
        } else if time::reached(now, self.next_convert) {
            if convert_all(bus) {
                self.converting = Some(time::millis());
            } else {
                self.outlet_mc = None;
                self.inlet_mc = None;
                self.next_convert = now.wrapping_add(1000);
            }
        }
    }
}
