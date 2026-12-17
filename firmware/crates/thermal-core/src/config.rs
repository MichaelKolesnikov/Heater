//! Calibration constants and fixed timing/threshold choices.
//!
//! Items marked UNVERIFIED are placeholders that must be replaced with the
//! real values measured on the bench (see firmware README). Telemetry always
//! also reports raw counts/millivolts so the PC side can recalibrate without
//! reflashing.

#[cfg(target_arch = "avr")]
use crate::onewire::RomId;
use crate::pressure::PressureCal;

/// DS18B20 ROM address of the outlet ("Tвых") probe. `None` = auto-assign:
/// the first device found by a bus scan is treated as the outlet.
///
/// Run `uno-test`, read the SCAN output, then fill this in.
#[cfg(target_arch = "avr")]
pub const OUTLET_ROM: Option<RomId> = None;
/// DS18B20 ROM address of the inlet ("Tвх") probe. `None` = auto-assign:
/// the second device found by a bus scan is treated as the inlet.
#[cfg(target_arch = "avr")]
pub const INLET_ROM: Option<RomId> = None;

/// UNVERIFIED placeholder: sensor assumed -100..+1000 kPa over 0.5..4.5 V
/// (must cover suction vacuum). Replace with the real B1 datasheet range.
pub const P1_CAL: PressureCal = PressureCal {
    mv_lo: 500,
    mv_hi: 4500,
    kpa_lo_x10: -1000,
    kpa_hi_x10: 10_000,
};
/// UNVERIFIED placeholder: sensor assumed 0..1200 kPa over 0.5..4.5 V.
/// Replace with the real B2 datasheet range.
pub const P2_CAL: PressureCal = PressureCal {
    mv_lo: 500,
    mv_hi: 4500,
    kpa_lo_x10: 0,
    kpa_hi_x10: 12_000,
};

/// UNVERIFIED nominal YF-S201 factor (commonly quoted ~450 pulses/litre,
/// i.e. 7.5 Hz per litre/minute). Calibrate per sensor and update.
pub const FLOW_PULSES_PER_LITRE: u32 = 450;

/// Safety trip threshold: either probe at or above this latches a stop.
pub const TRIP_MILLIC: i32 = 50_000;

/// Outlet thermostat. With a 49 C target the upper switch point is
/// 49.5 C, below the independent software trip on either probe.
pub const MIN_TARGET_MC: i32 = 1_000;
pub const MAX_TARGET_MC: i32 = 49_000;
pub const HYSTERESIS_MC: i32 = 500;
