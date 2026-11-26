//! Polling helpers for tests that wait on other threads (R1-09). The kernel's own `settle()` builds on the same idea.
//!
//! Original: none.

use std::time::{Duration, Instant};

/// `settle_until` ran out of time before the step reported idle.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("did not settle in time")]
pub struct SettleTimeout;

/// Calls `condition` until it is true or `timeout` passes; returns whether it became true.
pub fn wait_until(timeout: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    // Check first so an already-true condition never sleeps.
    loop {
        // Done as soon as the condition holds.
        if condition() {
            // Report success.
            return true;
        }
        // Out of time: report the failure instead of looping forever.
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Runs `step` until it returns false (nothing left to do); returns how many times it ran.
pub fn settle_until(timeout: Duration, mut step: impl FnMut() -> bool) -> Result<usize, SettleTimeout> {
    let deadline = Instant::now() + timeout;
    let mut steps = 0;
    // Each pass does one unit of work; false means idle.
    loop {
        steps += 1;
        // False means the step found nothing to do.
        if !step() {
            // Idle: report how many passes it took.
            return Ok(steps);
        }
        // A step that always finds work would spin forever.
        if Instant::now() >= deadline {
            // Give up with a typed error.
            return Err(SettleTimeout);
        }
    }
}
