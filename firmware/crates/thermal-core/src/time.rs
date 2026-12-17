//! 1 ms from Timer2 in CTC mode: 16 MHz / 64 / 250.
//! Timer0 drives the D5 MOS input even while serial output is blocking.

#[cfg(target_arch = "avr")]
pub use clock::*;

#[cfg(target_arch = "avr")]
mod clock {
    use arduino_hal::avr_device::interrupt;
    use arduino_hal::pac::TC2;
    use core::cell::Cell;

    static MILLIS: interrupt::Mutex<Cell<u32>> = interrupt::Mutex::new(Cell::new(0));

    pub fn init(tc2: TC2) {
        tc2.tccr2a().write(|w| w.wgm2().ctc());
        tc2.ocr2a().write(|w| w.set(249));
        tc2.tccr2b().write(|w| w.cs2().prescale_64());
        tc2.timsk2().write(|w| w.ocie2a().set_bit());
        interrupt::free(|cs| {
            MILLIS.borrow(cs).set(0);
        });
    }

    /// Called from the TIMER2_COMPA interrupt handler.
    pub fn on_tick() {
        interrupt::free(|cs| {
            let cell = MILLIS.borrow(cs);
            cell.set(cell.get().wrapping_add(1));
        });
    }

    pub fn millis() -> u32 {
        interrupt::free(|cs| MILLIS.borrow(cs).get())
    }
}

/// Elapsed milliseconds between two `millis()` readings (wrap-safe).
pub fn elapsed_ms(now: u32, since: u32) -> u32 {
    now.wrapping_sub(since)
}

/// True once `now` has reached or passed the deadline `at` (all values
/// from `millis()`; wrap-safe for intervals < 2^31 ms).
pub fn reached(now: u32, at: u32) -> bool {
    now.wrapping_sub(at) as i32 >= 0
}
