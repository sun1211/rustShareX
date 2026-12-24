//! Leading the cursor back to its first place at the end, so a video that starts again does not jump.

/// Time of the way back (`$RL` `cursorLoopTelemetry.ts:4`).
const RETURN_MS: f64 = 670.0;
/// The end of it in which the cursor already stands at its first place (`:6`).
const SETTLED_MS: f64 = 120.0;

/// How far the cursor is on its way back at `time` of a video of `length`: 0 before the last part, 1 at the end. A video too
/// short for the way back has none.
#[must_use]
pub fn way_back(time: f64, length: f64) -> f64 {
    // Nothing would be left of the recorded path
    if length <= RETURN_MS {
        return 0.0;
    }
    let passed = (time - (length - RETURN_MS)) / (RETURN_MS - SETTLED_MS);
    // Fast at first, then slower: 1 - (1 - t)^5
    1.0 - (1.0 - passed.clamp(0.0, 1.0)).powi(5)
}
