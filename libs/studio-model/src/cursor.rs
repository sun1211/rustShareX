//! How the rendered cursor looks and moves (`Recordly-analysis.md` §5.3, defaults and limits cited from `$RL`
//! `types.ts` and `cursorIdleVisibility.ts`).

use crate::read::overlay;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Limits of the spring multipliers.
const SPRING: (f64, f64) = (0.25, 3.0);
/// Colour of the click effects.
const CLICK_COLOR: &str = "#9CA3AF";

/// The cursor art: an own vector set (plan v8 D8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CursorStyle {
    /// Dark with a light edge.
    Default,
    /// Light with a dark edge.
    Inverted,
    /// A round dot for every shape.
    Dot,
    /// Dark with a wide light edge.
    BoldOutline,
}

/// What is drawn at a click.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClickEffect {
    /// Nothing.
    None,
    /// A soft disc.
    Spotlight,
    /// A growing ring.
    Ripple,
    /// Several rings.
    Echo,
    /// Short rays.
    Burst,
}

/// Hiding the cursor during long pauses.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdleHide {
    /// On or off.
    pub enabled: bool,
    /// Shortest pause that hides it.
    pub idle_threshold_ms: f64,
    /// Time into the pause before the fade.
    pub fade_delay_ms: f64,
    /// Length of the fade.
    pub fade_duration_ms: f64,
    /// Movement that still counts as still, in pixels of a 1920 x 1080 picture.
    pub movement_tolerance_px: f64,
}

impl Default for IdleHide {
    fn default() -> Self {
        Self {
            enabled: true,
            idle_threshold_ms: 2000.0,
            fade_delay_ms: 500.0,
            fade_duration_ms: 300.0,
            movement_tolerance_px: 2.0,
        }
    }
}

impl IdleHide {
    /// Every value inside its limits.
    #[must_use]
    pub fn normalized(self) -> Self {
        Self {
            enabled: self.enabled,
            idle_threshold_ms: self.idle_threshold_ms.clamp(500.0, 10_000.0),
            fade_delay_ms: self.fade_delay_ms.clamp(0.0, 2000.0),
            fade_duration_ms: self.fade_duration_ms.clamp(100.0, 1000.0),
            movement_tolerance_px: self.movement_tolerance_px.clamp(0.0, 10.0),
        }
    }
}

/// Everything about the rendered cursor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorLook {
    /// Draw it at all.
    pub show_cursor: bool,
    /// Lead the end of the path back to its start.
    pub loop_cursor: bool,
    /// Draw the arrow for every shape.
    pub always_use_pointer_cursor: bool,
    /// The art.
    pub cursor_style: CursorStyle,
    /// Size, 0.5 to 10.
    pub cursor_size: f64,
    /// Smoothing of the path, 0 (off) to 2.
    pub cursor_smoothing: f64,
    /// Blur along the path.
    pub cursor_motion_blur: f64,
    /// Lean into the movement, 0 to 2.
    pub cursor_sway: f64,
    /// Shrink at a click, 0 to 5.
    pub cursor_click_bounce: f64,
    /// Length of that bounce.
    pub cursor_click_bounce_duration: f64,
    /// Multiplier of the spring's stiffness.
    pub cursor_spring_stiffness_multiplier: f64,
    /// Multiplier of the spring's damping.
    pub cursor_spring_damping_multiplier: f64,
    /// Multiplier of the spring's mass.
    pub cursor_spring_mass_multiplier: f64,
    /// What is drawn at a click.
    pub cursor_click_effect: ClickEffect,
    /// Its colour, `#RRGGBB`.
    pub cursor_click_effect_color: String,
    /// Its size, 0.5 to 2.
    pub cursor_click_effect_scale: f64,
    /// Its opacity, 0 to 1.
    pub cursor_click_effect_opacity: f64,
    /// Its length, 120 to 1200.
    pub cursor_click_effect_duration_ms: f64,
    /// Hiding during pauses.
    pub cursor_idle_hide: IdleHide,
}

impl Default for CursorLook {
    fn default() -> Self {
        Self {
            show_cursor: true,
            loop_cursor: false,
            always_use_pointer_cursor: false,
            cursor_style: CursorStyle::Default,
            cursor_size: 3.0,
            cursor_smoothing: 0.67,
            cursor_motion_blur: 0.6,
            cursor_sway: 0.4,
            cursor_click_bounce: 2.5,
            cursor_click_bounce_duration: 230.0,
            cursor_spring_stiffness_multiplier: 1.0,
            cursor_spring_damping_multiplier: 1.0,
            cursor_spring_mass_multiplier: 1.0,
            cursor_click_effect: ClickEffect::None,
            cursor_click_effect_color: CLICK_COLOR.into(),
            cursor_click_effect_scale: 1.0,
            cursor_click_effect_opacity: 1.0,
            cursor_click_effect_duration_ms: 600.0,
            cursor_idle_hide: IdleHide::default(),
        }
    }
}

impl CursorLook {
    /// Reads the group from the editor object.
    pub(crate) fn read(editor: &Value) -> Self {
        let raw: Self = overlay(editor);
        let idle: IdleHide = overlay(editor.get("cursorIdleHide").unwrap_or(&Value::Null));
        let spring = |value: f64| value.clamp(SPRING.0, SPRING.1);
        Self {
            cursor_size: raw.cursor_size.clamp(0.5, 10.0),
            cursor_smoothing: raw.cursor_smoothing.clamp(0.0, 2.0),
            cursor_motion_blur: raw.cursor_motion_blur.clamp(0.0, 2.0),
            cursor_sway: raw.cursor_sway.clamp(0.0, 2.0),
            cursor_click_bounce: raw.cursor_click_bounce.clamp(0.0, 5.0),
            cursor_click_bounce_duration: raw.cursor_click_bounce_duration.clamp(60.0, 500.0),
            cursor_spring_stiffness_multiplier: spring(raw.cursor_spring_stiffness_multiplier),
            cursor_spring_damping_multiplier: spring(raw.cursor_spring_damping_multiplier),
            cursor_spring_mass_multiplier: spring(raw.cursor_spring_mass_multiplier),
            cursor_click_effect_color: click_color(&raw.cursor_click_effect_color),
            cursor_click_effect_scale: raw.cursor_click_effect_scale.clamp(0.5, 2.0),
            cursor_click_effect_opacity: raw.cursor_click_effect_opacity.clamp(0.0, 1.0),
            cursor_click_effect_duration_ms: raw.cursor_click_effect_duration_ms.clamp(120.0, 1200.0),
            cursor_idle_hide: idle.normalized(),
            ..raw
        }
    }
}

/// A 3- or 6-digit hex colour as upper-case `#RRGGBB`; anything else is the default.
fn click_color(text: &str) -> String {
    let digits = text.trim().strip_prefix('#').unwrap_or_default();
    // Only hex digits make a colour
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return CLICK_COLOR.into();
    }
    // Three digits stand for six, each doubled
    let full: String = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 => digits.into(),
        // Any other length is not a colour
        _ => return CLICK_COLOR.into(),
    };
    format!("#{}", full.to_ascii_uppercase())
}
