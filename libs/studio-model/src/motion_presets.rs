//! The motion presets: how fast the camera zooms and how the cursor springs. A project stores the values, never the name of the
//! preset (values cited from `$RL` `cursorMotionPresets.ts`).
//!
//! Original: none (deviation X19, plan v8 U-29).

use crate::project::Editor;

/// Time to zoom in or out in the base of both presets.
const ZOOM_MS: f64 = 200.0;
/// Cinematic takes 1/0.7 as long, twice when it leaves.
const SLOWER: f64 = 0.7;
/// The bounce that older projects store for the same presets.
const OLD_BOUNCE: f64 = 2.0;
/// Two values that differ by less are the same setting; the sliders have steps of 0.01.
const SAME: f64 = 1e-3;

/// A named set of motion values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MotionPreset {
    /// Quick.
    Focused,
    /// Slow and soft.
    Cinematic,
}

/// The values a preset sets.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Motion {
    zoom_in: f64,
    zoom_out: f64,
    size: f64,
    smoothing: f64,
    stiffness: f64,
    damping: f64,
    mass: f64,
    bounce: f64,
    bounce_ms: f64,
}

/// What both presets begin with.
const BASE: Motion = Motion {
    zoom_in: ZOOM_MS,
    zoom_out: ZOOM_MS,
    size: 2.5,
    smoothing: 0.67,
    stiffness: 1.35,
    damping: 0.79,
    mass: 1.29,
    bounce: 2.5,
    bounce_ms: 230.0,
};

/// The values of the preset "Smooth" of older projects; it is called Cinematic now.
const SMOOTH: Motion = Motion {
    zoom_in: 1522.575,
    zoom_out: 1015.05,
    stiffness: 0.92,
    damping: 1.36,
    bounce: OLD_BOUNCE,
    bounce_ms: 350.0,
    ..BASE
};

impl Motion {
    /// The values of `preset`.
    fn of(preset: MotionPreset) -> Self {
        // Both change the base
        match preset {
            MotionPreset::Focused => Self {
                zoom_out: ZOOM_MS / SLOWER,
                ..BASE
            },
            MotionPreset::Cinematic => Self {
                zoom_in: ZOOM_MS / SLOWER,
                zoom_out: ZOOM_MS / (SLOWER * SLOWER),
                stiffness: BASE.stiffness * 0.49,
                damping: BASE.damping * 0.7,
                ..BASE
            },
        }
    }

    /// The values in the project.
    fn read(editor: &Editor) -> Self {
        let (zoom, cursor) = (&editor.zoom_motion, &editor.cursor);
        Self {
            zoom_in: zoom.zoom_in_duration_ms,
            zoom_out: zoom.zoom_out_duration_ms,
            size: cursor.cursor_size,
            smoothing: cursor.cursor_smoothing,
            stiffness: cursor.cursor_spring_stiffness_multiplier,
            damping: cursor.cursor_spring_damping_multiplier,
            mass: cursor.cursor_spring_mass_multiplier,
            bounce: cursor.cursor_click_bounce,
            bounce_ms: cursor.cursor_click_bounce_duration,
        }
    }

    /// All values are the same settings.
    fn is(&self, other: &Self) -> bool {
        let pairs = [
            (self.zoom_in, other.zoom_in),
            (self.zoom_out, other.zoom_out),
            (self.size, other.size),
            (self.smoothing, other.smoothing),
            (self.stiffness, other.stiffness),
            (self.damping, other.damping),
            (self.mass, other.mass),
            (self.bounce, other.bounce),
            (self.bounce_ms, other.bounce_ms),
        ];
        pairs.iter().all(|(one, two)| (one - two).abs() < SAME)
    }
}

impl Editor {
    /// Sets the values of `preset`.
    pub fn apply_motion(&mut self, preset: MotionPreset) {
        let motion = Motion::of(preset);
        let (zoom, cursor) = (&mut self.zoom_motion, &mut self.cursor);
        zoom.zoom_in_duration_ms = motion.zoom_in;
        zoom.zoom_out_duration_ms = motion.zoom_out;
        // And the cursor that goes with it
        cursor.cursor_size = motion.size;
        cursor.cursor_smoothing = motion.smoothing;
        cursor.cursor_spring_stiffness_multiplier = motion.stiffness;
        cursor.cursor_spring_damping_multiplier = motion.damping;
        cursor.cursor_spring_mass_multiplier = motion.mass;
        cursor.cursor_click_bounce = motion.bounce;
        cursor.cursor_click_bounce_duration = motion.bounce_ms;
    }

    /// The preset whose values the project has; `None` after any of them was changed.
    pub fn motion_preset(&self) -> Option<MotionPreset> {
        let now = Motion::read(self);
        // Older projects know the slow preset by other values
        if now.is(&SMOOTH) {
            return Some(MotionPreset::Cinematic);
        }
        [MotionPreset::Focused, MotionPreset::Cinematic]
            .into_iter()
            .find(|preset| {
                let wanted = Motion::of(*preset);
                let old = Motion {
                    bounce: OLD_BOUNCE,
                    ..wanted
                };
                now.is(&wanted) || now.is(&old)
            })
    }
}
