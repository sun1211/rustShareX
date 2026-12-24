//! Hiding the cursor during long pauses. The pauses are found once for the whole recording, so any moment has its answer.

use sx_cursor_telemetry::{CursorShape, Interaction, Sample};
use sx_studio_model::IdleHide;

/// Time the cursor needs to come back.
const RETURN_MS: f64 = 150.0;
/// Width of the picture the tolerance is measured in.
const REFERENCE_WIDTH: f64 = 1920.0;

/// The pauses of a recording that hide the cursor.
pub struct IdleTimes {
    settings: IdleHide,
    /// Start and end of each pause; the last one can be endless.
    pauses: Vec<(f64, f64)>,
}

/// Slow at both ends: 3 t^2 - 2 t^3.
fn soft(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl IdleTimes {
    /// Finds the pauses in `samples`; `aspect` is the height of the recording for a width of 1.
    pub fn new(samples: &[Sample], settings: &IdleHide, aspect: f64) -> Self {
        let settings = settings.normalized();
        let mut pauses = Vec::new();
        let first = samples.first();
        let mut anchor = first.map_or((0.0, 0.0), |sample| (sample.cx, sample.cy));
        let mut since = first.map_or(0.0, |sample| sample.time_ms);
        let mut held = false;
        let mut shape = CursorShape::Arrow;
        let mut visible = true;
        // Anything the user does ends a pause; a drift inside the tolerance is measured from where the pause began
        for sample in samples {
            let moved = (sample.cx - anchor.0).hypot((sample.cy - anchor.1) * aspect) * REFERENCE_WIDTH;
            let changed = sample.cursor_shape.is_some_and(|new| new != shape)
                || sample.cursor_visible.is_some_and(|new| new != visible);
            let button = sample
                .interaction
                .is_some_and(|what| what.is_press() || what == Interaction::MouseUp);
            // Still the same pause
            if moved <= settings.movement_tolerance_px && !changed && !button && !held {
                continue;
            }
            // The pause that ends here; time with a held button is none
            if !held && sample.time_ms - since >= settings.idle_threshold_ms {
                pauses.push((since, sample.time_ms));
            }
            anchor = (sample.cx, sample.cy);
            since = sample.time_ms;
            shape = sample.cursor_shape.unwrap_or(shape);
            visible = sample.cursor_visible.unwrap_or(visible);
            // A held button keeps the cursor there; without a named button no release follows
            if button {
                held = sample.interaction != Some(Interaction::MouseUp) && sample.mouse_button.is_some();
            }
        }
        // After the last activity nothing ends the pause
        if !samples.is_empty() && !held {
            pauses.push((since, f64::INFINITY));
        }
        Self { settings, pauses }
    }

    /// How visible the cursor is at `time`, 0 to 1.
    pub fn opacity(&self, time: f64) -> f64 {
        // Switched off
        if !self.settings.enabled {
            return 1.0;
        }
        let count = self.pauses.partition_point(|pause| pause.0 <= time);
        let begun = self.pauses.get(..count).unwrap_or_default();
        // The pause it is in, and the one before, from which the cursor can still be coming back
        begun
            .iter()
            .rev()
            .take(2)
            .fold(1.0, |least, pause| self.after(*pause, time).min(least))
    }

    /// The opacity a pause leaves at `time`: it goes during the pause, and comes back after it from where it was.
    fn after(&self, (start, end): (f64, f64), time: f64) -> f64 {
        let hides_at = start + self.settings.idle_threshold_ms + self.settings.fade_delay_ms;
        // 1 before the fade begins, 0 when it is over
        let faded = |time: f64| 1.0 - soft((time - hides_at) / self.settings.fade_duration_ms);
        // Still in the pause
        if time < end {
            return faded(time);
        }
        let left = faded(end);
        left + (1.0 - left) * soft((time - end) / RETURN_MS)
    }
}
