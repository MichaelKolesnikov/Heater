//! Calibration constants and fixed timing/threshold choices.
//!
//! Items marked UNVERIFIED are placeholders that must be replaced with the
//! real values measured on the bench (see firmware README). Telemetry always
//! also reports raw counts/millivolts so the PC side can recalibrate without
//! reflashing.

use crate::onewire::RomId;
use crate::pressure::PressureCal;

/// DS18B20 ROM address of the outlet ("Tвых") probe. `None` = auto-assign:
/// the first device found by a bus scan is treated as the outlet.
///
/// Run `uno-test`, read the SCAN output, then fill this in.
pub const OUTLET_ROM: Option<RomId> = None;
/// DS18B20 ROM address of the inlet ("Tвх") probe. `None` = auto-assign:
/// the second device found by a bus scan is treated as the inlet.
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

/// Heat command is time-proportioned ("burst") over a 100 ms frame
/// (5 mains cycles at 50 Hz) rather than high-frequency PWM. That is the
/// correct way to drive a zero-cross SSR / whole-cycle heater regulator,
/// and harmless for a slow thermal load behind a DC MOSFET too. If a DC
/// MOSFET heater is fitted and smooth PWM is wanted, switch D5 to a PWM
/// timer pin instead and drop the burst gating in the binaries.
pub const HEAT_BURST_FRAME_MS: u32 = 100;
