//! Local copy of the pressure calibration constants (this test crate has
//! no local dependencies by design; keep in sync with
//! `crates/thermal-core/src/config.rs`).

use crate::pressure::PressureCal;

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
