//! The mouse highlighter's drawing model: the stored options become validated values, and the highlights of the
//! moment become drawing commands an overlay window paints. Positions are screen pixels, times are milliseconds.
//!
//! Original: `MouseHighlighterOptions`, `MouseHighlighterService`, `MouseHighlighterOverlayWindow`.
//! Ported from: `$TS packages/core/src/features/tools/mouse-highlighter/model.ts`.

use sx_color::{ColorFormat, Rgba, hex_to_color};

/// A mouse button that can be highlighted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HighlightButton {
    /// Left button.
    Primary,
    /// Right button.
    Secondary,
    /// Middle button.
    Middle,
}

/// All buttons.
pub const HIGHLIGHT_BUTTONS: [HighlightButton; 3] = [
    HighlightButton::Primary,
    HighlightButton::Secondary,
    HighlightButton::Middle,
];

/// One value per button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PerButton<T> {
    /// Left button.
    pub primary: T,
    /// Right button.
    pub secondary: T,
    /// Middle button.
    pub middle: T,
}

impl<T: Copy> PerButton<T> {
    /// The value of one button.
    pub fn get(&self, button: HighlightButton) -> T {
        match button {
            HighlightButton::Primary => self.primary,
            HighlightButton::Secondary => self.secondary,
            HighlightButton::Middle => self.middle,
        }
    }
}

/// How a highlight looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HighlightMode {
    /// A filled circle.
    Circle,
    /// A growing ring.
    Ripple,
}

/// A .NET colour as it is stored in the settings file.
#[derive(Clone, Debug, PartialEq)]
pub enum StoredColor {
    /// Not stored (or of an unknown type).
    Missing,
    /// `#AARRGGBB`, `#RRGGBB` or `Transparent`.
    Text(String),
    /// `{A, R, G, B}`; every channel is needed.
    Channels {
        /// Alpha.
        a: Option<f64>,
        /// Red.
        r: Option<f64>,
        /// Green.
        g: Option<f64>,
        /// Blue.
        b: Option<f64>,
    },
}

/// A stored colour, or the fallback when it is missing or unreadable.
pub fn parse_stored_color(value: &StoredColor, fallback: Rgba) -> Rgba {
    // Each stored shape is read its own way
    match value {
        StoredColor::Missing => fallback,
        StoredColor::Text(raw) => {
            let text = raw.trim();
            // The named transparent colour
            if text.eq_ignore_ascii_case("transparent") {
                return Rgba {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 0,
                };
            }
            let hex = text.strip_prefix('#').unwrap_or(text);
            // Eight digits are alpha first (ARGB), six are opaque RGB, anything else is unreadable
            match hex.len() {
                8 => hex_to_color(hex, ColorFormat::Argb),
                6 => hex_to_color(hex, ColorFormat::Rgb),
                _ => None,
            }
            .unwrap_or(fallback)
        }
        StoredColor::Channels { a, r, g, b } => {
            // A channel is rounded and clamped into a byte
            let byte = |v: &Option<f64>| {
                v.filter(|n| n.is_finite())
                    .map(|n| n.round().clamp(0.0, 255.0) as u8)
            };
            // All four channels are needed
            match (byte(a), byte(r), byte(g), byte(b)) {
                (Some(a), Some(r), Some(g), Some(b)) => Rgba { r, g, b, a },
                // Any missing channel makes the whole colour unreadable
                _ => fallback,
            }
        }
    }
}

/// The stored options (`MouseHighlighterOptions`).
#[derive(Clone, Debug, PartialEq)]
pub struct HighlighterOptions {
    /// Start with the app.
    pub auto_activate: bool,
    /// `"Circle"` or `"Ripple"`; anything else is Ripple.
    pub mode: String,
    /// Highlight left clicks.
    pub highlight_primary_clicks: bool,
    /// Show a crosshair on left release.
    pub show_primary_release_crosshairs: bool,
    /// Highlight right clicks.
    pub highlight_secondary_clicks: bool,
    /// Show a crosshair on right release.
    pub show_secondary_release_crosshairs: bool,
    /// Highlight middle clicks.
    pub highlight_middle_clicks: bool,
    /// Show a crosshair on middle release.
    pub show_middle_release_crosshairs: bool,
    /// Left click colour.
    pub primary_color: StoredColor,
    /// Right click colour.
    pub secondary_color: StoredColor,
    /// Middle click colour.
    pub middle_color: StoredColor,
    /// The always-on circle colour (Circle mode).
    pub always_color: StoredColor,
    /// Circle radius.
    pub radius: f64,
    /// Wait before a released circle fades, ms.
    pub fade_delay: f64,
    /// Fade length, ms.
    pub fade_duration: f64,
    /// Ripple diameter.
    pub ripple_size: f64,
    /// Ripple opacity factor.
    pub ripple_intensity: f64,
    /// Ripple length, ms.
    pub ripple_duration: f64,
    /// Whether held highlights follow the cursor.
    pub follow_cursor_while_held: bool,
}

impl Default for HighlighterOptions {
    /// `createMouseHighlighterOptions`.
    fn default() -> Self {
        Self {
            auto_activate: false,
            mode: "Ripple".into(),
            highlight_primary_clicks: true,
            show_primary_release_crosshairs: false,
            highlight_secondary_clicks: true,
            show_secondary_release_crosshairs: false,
            highlight_middle_clicks: true,
            show_middle_release_crosshairs: false,
            primary_color: StoredColor::Missing,
            secondary_color: StoredColor::Missing,
            middle_color: StoredColor::Missing,
            always_color: StoredColor::Missing,
            radius: 20.0,
            fade_delay: 500.0,
            fade_duration: 250.0,
            ripple_size: 60.0,
            ripple_intensity: 0.7,
            ripple_duration: 500.0,
            follow_cursor_while_held: true,
        }
    }
}

/// The options after validation.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedHighlighterOptions {
    /// Circle or Ripple.
    pub mode: HighlightMode,
    /// Which buttons are highlighted.
    pub enabled: PerButton<bool>,
    /// The colour per button.
    pub colors: PerButton<Rgba>,
    /// Which buttons show a release crosshair.
    pub crosshairs: PerButton<bool>,
    /// The always-on circle colour.
    pub always: Rgba,
    /// Circle radius, 5..500.
    pub radius: f64,
    /// Fade delay, 0..10000 ms.
    pub fade_delay: f64,
    /// Fade duration, 0..10000 ms.
    pub fade_duration: f64,
    /// Ripple size, 10..300.
    pub ripple_size: f64,
    /// Ripple intensity, 0.15..1.35.
    pub ripple_intensity: f64,
    /// Ripple duration, 60..2000 ms.
    pub ripple_duration: f64,
    /// Whether held highlights follow the cursor.
    pub follow_cursor_while_held: bool,
}

/// Clamps to `min..=max`; a NaN becomes `min`.
fn clamp(value: f64, min: f64, max: f64) -> f64 {
    // A non-number is the lower bound
    if value.is_nan() {
        min
    } else {
        value.clamp(min, max)
    }
}

/// Original: `Validate()`: the loaded values are brought into the ranges the UI allows.
pub fn resolve_highlighter_options(o: &HighlighterOptions) -> ResolvedHighlighterOptions {
    ResolvedHighlighterOptions {
        // Anything but "Circle" is Ripple
        mode: if o.mode == "Circle" {
            HighlightMode::Circle
        } else {
            HighlightMode::Ripple
        },
        enabled: PerButton {
            primary: o.highlight_primary_clicks,
            secondary: o.highlight_secondary_clicks,
            middle: o.highlight_middle_clicks,
        },
        colors: PerButton {
            primary: parse_stored_color(
                &o.primary_color,
                Rgba {
                    r: 54,
                    g: 169,
                    b: 225,
                    a: 166,
                },
            ),
            secondary: parse_stored_color(
                &o.secondary_color,
                Rgba {
                    r: 89,
                    g: 184,
                    b: 106,
                    a: 166,
                },
            ),
            middle: parse_stored_color(
                &o.middle_color,
                Rgba {
                    r: 242,
                    g: 193,
                    b: 78,
                    a: 166,
                },
            ),
        },
        // A crosshair needs its button to be highlighted at all
        crosshairs: PerButton {
            primary: o.highlight_primary_clicks && o.show_primary_release_crosshairs,
            secondary: o.highlight_secondary_clicks && o.show_secondary_release_crosshairs,
            middle: o.highlight_middle_clicks && o.show_middle_release_crosshairs,
        },
        always: parse_stored_color(
            &o.always_color,
            Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            },
        ),
        radius: clamp(o.radius, 5.0, 500.0),
        fade_delay: clamp(o.fade_delay, 0.0, 10_000.0),
        fade_duration: clamp(o.fade_duration, 0.0, 10_000.0),
        ripple_size: clamp(o.ripple_size, 10.0, 300.0),
        // A broken intensity falls back to the default
        ripple_intensity: if o.ripple_intensity.is_finite() {
            clamp(o.ripple_intensity, 0.15, 1.35)
        } else {
            0.7
        },
        ripple_duration: clamp(o.ripple_duration, 60.0, 2000.0),
        follow_cursor_while_held: o.follow_cursor_while_held,
    }
}

/// One effect on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct MouseHighlight {
    /// The button that made it.
    pub button: HighlightButton,
    /// Screen x.
    pub x: f64,
    /// Screen y.
    pub y: f64,
    /// When it started, ms.
    pub started: f64,
    /// When the button was released, ms.
    pub released: Option<f64>,
    /// A release crosshair effect (Ripple mode) rather than a press highlight.
    pub crosshairs: bool,
}

/// One drawing step.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawCommand {
    /// A filled circle.
    Circle {
        /// Centre x.
        x: f64,
        /// Centre y.
        y: f64,
        /// Radius.
        radius: f64,
        /// CSS colour.
        fill: String,
    },
    /// A blurred filled circle.
    Glow {
        /// Centre x.
        x: f64,
        /// Centre y.
        y: f64,
        /// Radius.
        radius: f64,
        /// CSS colour.
        fill: String,
        /// Blur radius.
        blur: f64,
    },
    /// A ring.
    Ring {
        /// Centre x.
        x: f64,
        /// Centre y.
        y: f64,
        /// Radius.
        radius: f64,
        /// CSS colour.
        stroke: String,
        /// Line width.
        width: f64,
    },
    /// A line.
    Line {
        /// Start x.
        x1: f64,
        /// Start y.
        y1: f64,
        /// End x.
        x2: f64,
        /// End y.
        y2: f64,
        /// CSS colour.
        stroke: String,
        /// Line width.
        width: f64,
    },
}

/// The colour with its alpha scaled by an opacity, as a CSS string.
pub fn css_color(c: &Rgba, opacity: f64) -> String {
    let alpha = (f64::from(c.a) * opacity).round().clamp(0.0, 255.0) / 255.0;
    format!("rgba({}, {}, {}, {alpha})", c.r, c.g, c.b)
}

/// Original: `FadeOpacity`: a held highlight is opaque; after release it waits `FadeDelay`, then fades over `FadeDuration`.
pub fn fade_opacity(h: &MouseHighlight, o: &ResolvedHighlighterOptions, time: f64) -> f64 {
    // Still held
    let Some(released) = h.released else {
        return 1.0;
    };
    let age = time - released - o.fade_delay;
    // Inside the delay the highlight stays fully visible
    if age < 0.0 {
        return 1.0;
    }
    // No fade time means gone at once
    if o.fade_duration == 0.0 {
        0.0
    } else {
        (1.0 - age / o.fade_duration).clamp(0.0, 1.0)
    }
}

/// Original: `Draw`: the always-on cursor circle, then each highlight as a filled circle (Circle) or a ring with glow /
/// crosshairs (Ripple).
pub fn highlight_commands(
    o: &ResolvedHighlighterOptions,
    cursor: (f64, f64),
    highlights: &[MouseHighlight],
    time: f64,
) -> Vec<DrawCommand> {
    let mut commands = Vec::new();
    // The "always" circle follows the cursor in Circle mode when it is visible
    if o.mode == HighlightMode::Circle && o.always.a > 0 {
        commands.push(DrawCommand::Circle {
            x: cursor.0,
            y: cursor.1,
            radius: o.radius,
            fill: css_color(&o.always, 1.0),
        });
    }
    // Each highlight draws according to the mode
    for h in highlights {
        let color = o.colors.get(h.button);
        // Fully transparent colours draw nothing
        if color.a == 0 {
            continue;
        }
        // Circle: one filled circle that fades after release
        if o.mode == HighlightMode::Circle {
            commands.push(DrawCommand::Circle {
                x: h.x,
                y: h.y,
                radius: o.radius,
                fill: css_color(&color, fade_opacity(h, o, time)),
            });
            continue;
        }
        // Ripple: the ring grows from 35 % to 100 % of the size over the duration and fades after release
        let progress = ((time - h.started) / o.ripple_duration).clamp(0.0, 1.0);
        let fade = h
            .released
            .map_or(1.0, |r| 1.0 - ((time - r) / o.ripple_duration).clamp(0.0, 1.0));
        let radius = (o.ripple_size / 2.0) * (0.35 + 0.65 * progress);
        let stroke = css_color(&color, fade * o.ripple_intensity);
        let width = 3.0 * o.ripple_intensity;
        // A release crosshair or a ring
        if h.crosshairs {
            // Four arms with a gap around the centre
            let gap = radius * 0.4;
            let line = |x1, y1, x2, y2| DrawCommand::Line {
                x1,
                y1,
                x2,
                y2,
                stroke: stroke.clone(),
                width,
            };
            commands.push(line(h.x - radius, h.y, h.x - gap, h.y));
            commands.push(line(h.x + gap, h.y, h.x + radius, h.y));
            commands.push(line(h.x, h.y - radius, h.x, h.y - gap));
            commands.push(line(h.x, h.y + gap, h.x, h.y + radius));
        } else {
            commands.push(DrawCommand::Glow {
                x: h.x,
                y: h.y,
                radius,
                fill: css_color(&color, fade * o.ripple_intensity * 0.3),
                blur: 3.0,
            });
            commands.push(DrawCommand::Ring {
                x: h.x,
                y: h.y,
                radius,
                stroke,
                width,
            });
        }
    }
    commands
}
