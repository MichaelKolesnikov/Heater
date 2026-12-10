//! A duty output that switches itself off after a duration. Used by the
//! bench/test firmwares so an unattended actuator test can never run
//! forever: `start` arms it, `expired`/`current_duty` are polled each loop
//! iteration against the `millis()` tick.

use crate::time;

#[derive(Copy, Clone)]
pub struct TimedDuty {
    duty: u8,
    started_ms: u32,
    dur_ms: u32,
    active: bool,
}

impl TimedDuty {
    pub const OFF: Self = Self {
        duty: 0,
        started_ms: 0,
        dur_ms: 0,
        active: false,
    };

    pub fn start(&mut self, duty: u8, dur_ms: u32, now: u32) {
        self.duty = duty;
        self.started_ms = now;
        self.dur_ms = dur_ms;
        self.active = true;
    }

    pub fn stop(&mut self) {
        self.active = false;
        self.duty = 0;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Returns true exactly on the tick it expires (caller then stops it
    /// and reports the expiry).
    pub fn expired(&self, now: u32) -> bool {
        self.active && time::elapsed_ms(now, self.started_ms) >= self.dur_ms
    }

    /// Duty to apply right now (0 once expired or stopped).
    pub fn current_duty(&self, now: u32) -> u8 {
        if self.active && time::elapsed_ms(now, self.started_ms) < self.dur_ms {
            self.duty
        } else {
            0
        }
    }

    /// Milliseconds left before auto-off (0 if inactive/expired).
    pub fn remaining_ms(&self, now: u32) -> u32 {
        if !self.active {
            return 0;
        }
        let elapsed = time::elapsed_ms(now, self.started_ms);
        self.dur_ms.saturating_sub(elapsed)
    }
}

impl Default for TimedDuty {
    fn default() -> Self {
        Self::OFF
    }
}
