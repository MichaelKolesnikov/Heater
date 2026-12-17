//! Active-high low-side modules. into_output() sets the pin latch LOW.
//! Disconnect the timer at zero: fast PWM with compare=0 can still pulse.
use arduino_hal::port::{Pin, mode};
use arduino_hal::simple_pwm::PwmPinOps;

pub fn drive<T, P: PwmPinOps<T>>(pin: &mut Pin<mode::PwmOutput<T>, P>, duty: u8) {
    if duty == 0 {
        pin.disable();
        pin.set_duty(0);
    } else {
        pin.set_duty(duty);
        pin.enable();
    }
}

pub fn duty(pct: u8) -> u8 {
    (u16::from(pct) * 255 / 100) as u8
}
