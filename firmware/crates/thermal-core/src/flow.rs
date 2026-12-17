//! YF-S201 pulse counting on D2/INT0.
//!
//! The INT0 handler in each binary calls [`inc`]. The counter lives in an
//! interrupt `Mutex<Cell<u32>>` (the same pattern as the millis counter),
//! so reads/snapshots are safe from main-line code without atomics games.

use crate::config::FLOW_PULSES_PER_LITRE;
#[cfg(target_arch = "avr")]
pub use counter::*;

#[cfg(target_arch = "avr")]
mod counter {
    use arduino_hal::avr_device::interrupt;
    use core::cell::Cell;

    static PULSES: interrupt::Mutex<Cell<u32>> = interrupt::Mutex::new(Cell::new(0));

    /// Called from the INT0 interrupt handler (falling edge from the sensor).
    pub fn inc() {
        interrupt::free(|cs| {
            let cell = PULSES.borrow(cs);
            cell.set(cell.get().wrapping_add(1));
        });
    }

    /// Total pulses since boot (wraps at 2^32).
    pub fn count() -> u32 {
        interrupt::free(|cs| PULSES.borrow(cs).get())
    }

    /// Reset the pulse counter to zero (bench convenience).
    pub fn reset() {
        interrupt::free(|cs| {
            PULSES.borrow(cs).set(0);
        });
    }
}

/// Frequency in Hz x10 from a pulse delta over an elapsed window.
pub fn hz_x10(delta_pulses: u32, elapsed_ms: u32) -> u32 {
    if elapsed_ms == 0 {
        return 0;
    }
    // pulses / elapsed_ms = pulses per ms; x10 Hz = x10000 / ms.
    (delta_pulses as u64 * 10_000 / elapsed_ms as u64) as u32
}

/// Flow in litres/minute x100 from a frequency in Hz x10.
/// L/min = Hz x 60 / pulses_per_litre.
pub fn lmin_x100(flow_hz_x10: u32) -> u32 {
    if FLOW_PULSES_PER_LITRE == 0 {
        return 0;
    }
    flow_hz_x10 * 600 / FLOW_PULSES_PER_LITRE
}
