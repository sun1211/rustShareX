//! What is drawn at a click: a disc, rings or rays under the cursor (`$RL` `cursorClickEffects.ts:8-126`).
//!
//! Original: none (deviation X19, plan v8 U-23).

use sx_color::{Rgba, parse_color};
use sx_geometry::{Image as ImageSpace, Point, Rect};
use sx_raster::{Paint, PaintStyle, RasterError, StrokeCap, Surface};
use sx_studio_model::{ClickEffect, CursorLook};
use sx_studio_motion::Click;

/// Rays of a burst.
const RAYS: u32 = 10;
/// Strength of a ring while the button is held.
const HELD: f64 = 0.75;

/// Colour and size of the effect.
struct Brush {
    x: f64,
    y: f64,
    /// Height of the cursor.
    size: f64,
    /// The size setting.
    scale: f64,
    color: Rgba,
    opacity: f64,
}

/// How much of the effect is left at `click`: 1 at its start, 0 at its end.
pub(crate) fn left(click: &Click, look: &CursorLook) -> f64 {
    let duration = look.cursor_click_effect_duration_ms.max(1.0);
    // Ripple and burst are quick, the rings stay while the button is held
    let left = match (look.cursor_click_effect, click.released_ms) {
        (ClickEffect::Ripple | ClickEffect::Burst, _) => 1.0 - click.age_ms / (duration * 0.5),
        (_, None) => HELD,
        (_, Some(age)) if click.age_ms - age > look.cursor_click_bounce_duration => {
            HELD * (1.0 - age / duration)
        }
        _ => 1.0 - click.age_ms / duration,
    };
    left.clamp(0.0, 1.0)
}

impl Brush {
    /// The colour with the share `alpha` of the opacity.
    fn paint(&self, alpha: f64, line: Option<f64>) -> Paint {
        let alpha = (alpha * self.opacity).clamp(0.0, 1.0);
        Paint {
            color: Rgba {
                a: (alpha * 255.0).round() as u8,
                ..self.color
            },
            // A ring or a dot
            style: if line.is_some() {
                PaintStyle::Stroke
            } else {
                PaintStyle::Fill
            },
            stroke_width: line.unwrap_or_default(),
            cap: StrokeCap::Round,
            ..Paint::default()
        }
    }

    /// A disc, or a ring with a line of the given width.
    fn circle(
        &self,
        surface: &mut Surface,
        radius: f64,
        line: Option<f64>,
        alpha: f64,
    ) -> Result<(), RasterError> {
        let place = Rect::<ImageSpace>::new(self.x - radius, self.y - radius, radius * 2.0, radius * 2.0);
        surface.draw_oval(place, &self.paint(alpha, line))
    }

    /// Smallest radius of the rings and width of their line. `unit` is one pixel of the reference picture.
    fn rings(&self, unit: f64) -> (f64, f64) {
        (
            (0.55 * self.size * self.scale).max(12.0 * unit),
            (0.08 * self.size).max(2.0 * unit),
        )
    }

    /// Two soft rings around the cursor.
    fn spotlight(&self, surface: &mut Surface, left: f64, unit: f64) -> Result<(), RasterError> {
        // A wide faint ring around a narrow clear one
        let (base, line) = self.rings(unit);
        let outer = base + (1.0 - left) * self.size * self.scale;
        self.circle(surface, outer, Some((0.68 * line).max(1.25 * unit)), left * 0.28)?;
        let inner = (0.72 * base).max(0.76 * outer);
        self.circle(surface, inner, Some((0.75 * line).max(1.5 * unit)), left * 0.5)
    }

    /// A disc that grows and fades.
    fn ripple(&self, surface: &mut Surface, left: f64) -> Result<(), RasterError> {
        let radius = (1.0 - left.powi(3)) * self.size * 1.95 * self.scale;
        self.circle(surface, radius, None, left * 0.35)
    }

    /// Two growing rings and a dot.
    fn echo(&self, surface: &mut Surface, left: f64, unit: f64) -> Result<(), RasterError> {
        // Two rings and a dot in the middle
        let (base, line) = self.rings(unit);
        let outer = base + (1.0 - left) * self.size * 1.22 * self.scale;
        self.circle(surface, outer, Some(line), left * 0.72)?;
        let inner = (0.58 * base).max(0.62 * outer);
        self.circle(surface, inner, Some((0.72 * line).max(1.4 * unit)), left * 0.42)?;
        self.circle(surface, (0.18 * base).max(3.0 * unit), None, left * 0.14)
    }

    /// Short rays that fly outwards.
    fn burst(&self, surface: &mut Surface, left: f64, unit: f64) -> Result<(), RasterError> {
        let phase = 1.0 - left;
        // Fast at first: 1 - (1 - t)^3
        let ease = |t: f64| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
        let radius = (self.size * self.scale).max(12.0 * unit);
        let start = (0.2 * radius).max(6.0 * unit);
        // The inner end of a ray follows the outer one
        let tail = start + 1.7 * radius * ease((phase - 0.18) / 0.82);
        let head = start + radius * (0.12 + 1.7 * ease(phase));
        let (_, line) = self.rings(unit);
        let paint = self.paint(left, Some(line));
        // All around, the first ray straight up
        for number in 0..RAYS {
            let angle =
                std::f64::consts::TAU * f64::from(number) / f64::from(RAYS) - std::f64::consts::FRAC_PI_2;
            let end = |far: f64| Point::new(self.x + far * angle.cos(), self.y + far * angle.sin());
            surface.draw_line(end(tail), end(head), &paint)?;
        }
        Ok(())
    }
}

/// Draws the effect at `(x, y)`. `size` is the height of the cursor, `unit` one pixel of the reference picture, `opacity` the
/// one of the cursor.
pub(crate) fn draw(
    surface: &mut Surface,
    look: &CursorLook,
    left: f64,
    (x, y): (f64, f64),
    (size, unit): (f64, f64),
    opacity: f64,
) -> Result<(), RasterError> {
    // It is over
    if left <= 0.0 {
        return Ok(());
    }
    let brush = Brush {
        x,
        y,
        size,
        scale: look.cursor_click_effect_scale,
        color: parse_color(&look.cursor_click_effect_color).unwrap_or(Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        }),
        opacity: look.cursor_click_effect_opacity * opacity,
    };
    // One drawer per effect
    match look.cursor_click_effect {
        ClickEffect::None => Ok(()),
        ClickEffect::Spotlight => brush.spotlight(surface, left, unit),
        ClickEffect::Ripple => brush.ripple(surface, left),
        ClickEffect::Echo => brush.echo(surface, left, unit),
        ClickEffect::Burst => brush.burst(surface, left, unit),
    }
}
