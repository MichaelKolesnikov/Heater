//! Pressure ADC scaling. Integer-only.
//!
//! The sensors are powered from the Uno's +5 V rail and the ADC reference
//! is AVcc, so counts -> millivolts is a plain 5000/1023 scale. Millivolts
//! are the trustworthy quantity; kilopascal conversion uses the (still to
//! be bench-verified) calibration constants in `config.rs`.

/// Linear calibration: `mv_lo`..`mv_hi` maps to `kpa_lo_x10`..`kpa_hi_x10`.
#[derive(Copy, Clone, Debug)]
pub struct PressureCal {
    pub mv_lo: u16,
    pub mv_hi: u16,
    pub kpa_lo_x10: i32,
    pub kpa_hi_x10: i32,
}

/// ADC counts (0..=1023, AVcc = 5.0 V reference) to millivolts.
pub fn counts_to_mv(counts: u16) -> u16 {
    (counts as u32 * 5000 / 1023) as u16
}

/// Millivolts to pressure in deci-kilopascals (kPa x10), linearly
/// extrapolated and clamped to the calibrated range.
pub fn mv_to_kpa_x10(cal: &PressureCal, mv: u16) -> i32 {
    let span_mv = cal.mv_hi as i32 - cal.mv_lo as i32;
    let span_kpa = cal.kpa_hi_x10 - cal.kpa_lo_x10;
    if span_mv <= 0 {
        return cal.kpa_lo_x10;
    }
    let v = cal.kpa_lo_x10 + (mv as i32 - cal.mv_lo as i32) * span_kpa / span_mv;
    let (lo, hi) = if cal.kpa_lo_x10 <= cal.kpa_hi_x10 {
        (cal.kpa_lo_x10, cal.kpa_hi_x10)
    } else {
        (cal.kpa_hi_x10, cal.kpa_lo_x10)
    };
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}
