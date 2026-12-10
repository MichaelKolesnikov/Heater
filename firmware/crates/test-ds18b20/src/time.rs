//! Millisecond tick from Timer0 in CTC mode (prescaler 64, OCR0A = 249,
//! i.e. exactly 1 ms at 16 MHz).
//!
//! Each binary owns the `TIMER0_COMPA` interrupt vector and forwards to
//! [`on_tick`]. Timer0 is therefore *not* available for PWM; that is fine:
//! D5 (heat) uses time-proportioned burst gating driven from `millis()`,
//! and pump/fan PWM runs on Timer1.
//!
//! `millis()` wraps at 2^32 ms (~49 days). All elapsed-time math in this
//! crate uses `wrapping_sub`, which is wrap-safe for intervals < 2^31 ms.

use arduino_hal::avr_device::interrupt;
use arduino_hal::pac::TC0;
use core::cell::Cell;

static MILLIS: interrupt::Mutex<Cell<u32>> = interrupt::Mutex::new(Cell::new(0));

pub fn init(tc0: TC0) {
    tc0.tccr0a().write(|w| w.wgm0().ctc());
    tc0.ocr0a().write(|w| w.set(249));
    tc0.tccr0b().write(|w| w.cs0().prescale_64());
    tc0.timsk0().write(|w| w.ocie0a().set_bit());
    interrupt::free(|cs| {
        MILLIS.borrow(cs).set(0);
    });
}

/// Called from the TIMER0_COMPA interrupt handler.
pub fn on_tick() {
    interrupt::free(|cs| {
        let cell = MILLIS.borrow(cs);
        cell.set(cell.get().wrapping_add(1));
    });
}

pub fn millis() -> u32 {
    interrupt::free(|cs| MILLIS.borrow(cs).get())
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
