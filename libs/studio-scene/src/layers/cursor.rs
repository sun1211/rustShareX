//! The cursor drawn from the telemetry, with the effect of a click under it.
//!
//! Original: none (deviation X19, plan v8 U-21).

use crate::camera::Shot;
use crate::cursors::{dot, outline};
use crate::layers::click_effects;
use crate::render::Layer;
use crate::{REFERENCE_WIDTH, SceneLayout};
use sx_color::Rgba;
use sx_geometry::{Image as ImageSpace, Rect};
use sx_raster::{
    BlendMode, ImageFilter, Paint, PaintStyle, Path, RasterError, Sampling, StrokeJoin, Surface, TileMode,
};
use sx_studio_model::{Crop, CursorLook, CursorStyle};
use sx_studio_motion::{CursorPath, CursorPose, CursorShape};

/// Height of the arrow at a size of 1, on a recording 1920 wide (`$RL` `cursorRenderConfig.ts:149`).
const HEIGHT: f64 = 28.0;
/// Width of the light edge, in heights of the cursor.
const EDGE: f64 = 0.045;
/// Width of the edge of the bold style.
const BOLD_EDGE: f64 = 0.1;
/// The dark colour of the pictures.
const DARK: Rgba = Rgba {
    r: 17,
    g: 17,
    b: 17,
    a: 255,
};
/// The light colour of the pictures.
const LIGHT: Rgba = Rgba {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};
/// Shadow: down, blur and opacity (`:137-143`), at a recording 1920 wide.
const SHADOW: (f64, f64, f64) = (2.0, 3.0, 0.35);
/// Blur of a cursor that fades away, in heights of the cursor.
const FADE_BLUR: f64 = 0.18;
/// Pictures in the average of the motion blur.
const TAPS: u32 = 13;
/// The motion blur is as long as the way of one frame at this rate.
const FRAMES_PER_SECOND: f64 = 60.0;
/// Shorter blur is not visible, in pixels.
const LEAST_BLUR: f64 = 0.5;
/// Room around the cursor for its shadow and its turned corners, in heights.
const ROOM: f64 = 1.6;

/// The cursor of a recording.
pub struct CursorLayer {
    path: CursorPath,
    look: CursorLook,
    crop: Crop,
}

/// How the cursor is drawn at one moment, in canvas pixels.
struct Sprite {
    shape: Path,
    /// Fill, edge and width of the edge.
    colors: (Rgba, Rgba, f64),
    height: f64,
    /// One pixel of the reference picture.
    unit: f64,
    degrees: f64,
}

impl Sprite {
    /// Draws the cursor with its hot point at (0, 0).
    fn draw(&self, surface: &mut Surface) -> Result<(), RasterError> {
        let (fill, edge, width) = self.colors;
        surface.rotate(self.degrees)?;
        surface.scale(self.height, self.height)?;
        let (down, blur, alpha) = SHADOW;
        // The filter works in the units of the outline
        let unit = self.unit / self.height;
        let shadow = Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: (alpha * 255.0) as u8,
        };
        let outline = Paint {
            color: edge,
            style: PaintStyle::StrokeAndFill,
            // The line is centred on the outline, so only half of it is outside
            stroke_width: width * 2.0,
            join: StrokeJoin::Round,
            image_filter: ImageFilter::drop_shadow(0.0, down * unit, blur * unit, blur * unit, shadow),
            ..Paint::default()
        };
        surface.draw_path(&self.shape, &outline)?;
        surface.draw_path(
            &self.shape,
            &Paint {
                color: fill,
                ..Paint::default()
            },
        )
    }
}

impl CursorLayer {
    /// The cursor on `path` over the part `crop` of the recording.
    pub fn new(path: CursorPath, look: &CursorLook, crop: Crop) -> Self {
        Self {
            path,
            look: look.clone(),
            crop,
        }
    }

    /// A place of the recording on the canvas; `None` outside of the visible part.
    fn place(&self, layout: &SceneLayout, x: f64, y: f64) -> Option<(f64, f64)> {
        let across = (x - self.crop.x) / self.crop.width;
        let down = (y - self.crop.y) / self.crop.height;
        let content = layout.content;
        // Cut away
        let seen = (0.0..=1.0).contains(&across) && (0.0..=1.0).contains(&down);
        seen.then_some((
            content.x + across * content.width,
            content.y + down * content.height,
        ))
    }

    /// The picture for `pose`.
    fn sprite(&self, pose: &CursorPose, unit: f64) -> Result<Sprite, RasterError> {
        // The user can ask for one shape everywhere
        let shape = if self.look.always_use_pointer_cursor {
            CursorShape::Arrow
        } else {
            pose.shape
        };
        let style = self.look.cursor_style;
        Ok(Sprite {
            // The dot has no other shapes
            shape: if style == CursorStyle::Dot {
                dot()
            } else {
                outline(shape)?
            },
            // Fill and edge
            colors: match style {
                CursorStyle::Default | CursorStyle::Dot => (DARK, LIGHT, EDGE),
                CursorStyle::Inverted => (LIGHT, DARK, EDGE),
                CursorStyle::BoldOutline => (DARK, LIGHT, BOLD_EDGE),
            },
            height: HEIGHT * self.look.cursor_size * unit * pose.bounce,
            unit,
            degrees: pose.lean.to_degrees(),
        })
    }

    /// The way of the cursor during one frame in canvas pixels, times the strength of the blur.
    fn smear(&self, layout: &SceneLayout, pose: &CursorPose) -> (f64, f64) {
        // Both directions are measured in widths of the whole recording
        let width = layout.content.width / self.crop.width;
        let scale = width / FRAMES_PER_SECOND * self.look.cursor_motion_blur;
        (pose.velocity.0 * scale, pose.velocity.1 * scale)
    }
}

/// Draws a cursor that is blurred by its movement or fading away: first alone, then onto the frame at `(x, y)`. `zoom` is the
/// enlargement of the camera, so the picture keeps its sharpness.
fn draw_soft(
    surface: &mut Surface,
    sprite: &Sprite,
    (x, y): (f64, f64),
    smear: (f64, f64),
    opacity: f64,
    zoom: f64,
) -> Result<(), RasterError> {
    let half = sprite.height * ROOM + smear.0.hypot(smear.1) / 2.0;
    let side = (half * 2.0 * zoom).ceil().max(1.0);
    let mut one = Surface::new(side as u32, side as u32)?;
    one.scale(zoom, zoom)?;
    one.translate(half, half)?;
    sprite.draw(&mut one)?;
    let one = one.snapshot();
    let mut sum = Surface::new(side as u32, side as u32)?;
    let add = Paint {
        // Each picture has the same share
        color: Rgba {
            a: (255.0 / f64::from(TAPS)).round() as u8,
            ..DARK
        },
        blend_mode: BlendMode::Plus,
        ..Paint::default()
    };
    let whole = Rect::<ImageSpace>::new(0.0, 0.0, side, side);
    // Along the way, half of it before and half after
    for number in 0..TAPS {
        let part = (f64::from(number) / f64::from(TAPS - 1) - 0.5) * zoom;
        let place = Rect::new(smear.0 * part, smear.1 * part, side, side);
        sum.draw_image_rect(&one, whole, place, Sampling::Linear, Some(&add))?;
    }
    let blur = (1.0 - opacity) * sprite.height * FADE_BLUR;
    let paint = Paint {
        color: Rgba {
            a: (opacity * 255.0).round() as u8,
            ..DARK
        },
        image_filter: (blur > 0.0)
            .then(|| ImageFilter::blur(blur, blur, TileMode::Decal))
            .transpose()?,
        ..Paint::default()
    };
    let place = Rect::new(x - half, y - half, side / zoom, side / zoom);
    surface.draw_image_rect(&sum.snapshot(), whole, place, Sampling::Linear, Some(&paint))
}

impl Layer for CursorLayer {
    fn draw(&self, surface: &mut Surface, layout: &SceneLayout, shot: &Shot<'_>) -> Result<(), RasterError> {
        // Switched off, hidden by the system, or nothing recorded
        let Some(pose) = self.path.at(&shot.at).filter(|_| self.look.show_cursor) else {
            return Ok(());
        };
        let unit = layout.content.width / REFERENCE_WIDTH;
        let place = self.place(layout, pose.x, pose.y);
        // The effect is where the button went down, and with the cursor while it is held
        if let Some(click) = self.path.click_at(&shot.at) {
            let pressed = self.place(layout, click.x, click.y);
            // A held button moves with the cursor
            let spot = if click.released_ms.is_none() {
                place
            } else {
                pressed
            };
            // Not in the cropped part
            if let Some(spot) = spot {
                let size = HEIGHT * self.look.cursor_size * unit;
                let left = click_effects::left(&click, &self.look);
                click_effects::draw(surface, &self.look, left, spot, (size, unit), pose.opacity)?;
            }
        }
        // Outside of the visible part, or hidden during a pause
        let Some((x, y)) = place.filter(|_| pose.opacity > 0.0) else {
            return Ok(());
        };
        let sprite = self.sprite(&pose, unit)?;
        let smear = self.smear(layout, &pose);
        // A sharp cursor is drawn directly
        if pose.opacity >= 1.0 && smear.0.hypot(smear.1) < LEAST_BLUR {
            surface.save();
            let drawn = surface.translate(x, y).and_then(|()| sprite.draw(surface));
            // The place of the cursor must not outlive a failure
            surface.restore();
            // The loop has drawn both of them
            return drawn;
        }
        draw_soft(surface, &sprite, (x, y), smear, pose.opacity, shot.camera.scale)
    }
}
