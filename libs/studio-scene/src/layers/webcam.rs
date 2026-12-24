//! The webcam in its bubble: place, outline, soft edge, shadow and mirror (`$RL` `webcamOverlay.ts`, `webcamEdgeFeather.ts`).
//!
//! Original: none (deviation X19, plan v8 U-28).

use crate::camera::Shot;
use crate::render::{Layer, draw_shadows};
use crate::{REFERENCE_WIDTH, SceneLayout};
use sx_geometry::{Image as ImageSpace, Rect};
use sx_raster::{
    BlendMode, Image, ImageFilter, Paint, Path, RasterError, RgbaImage, Sampling, Surface, TileMode,
};
use sx_studio_model::{Webcam, WebcamFrame, WebcamPosition, WebcamShape};

/// Roundness of the corners of a squircle; 2 would be a circle (`webcamOverlay.ts:11`).
const SQUIRCLE_EXPONENT: f64 = 2.4;
/// Lines in one corner.
const CORNER_STEPS: u32 = 24;
/// How much of the camera's enlargement the bubble gives way to (`:116`).
const ZOOM_REACTION: f64 = 0.7;
/// Width of the soft edge on a canvas 1920 wide (`webcamEdgeFeather.ts:10`).
const SOFT_EDGE: f64 = 16.0;
/// Size of the bubble for which the shadow's numbers hold.
const SHADOW_SIZE: f64 = 200.0;

/// The webcam bubble.
pub struct WebcamLayer {
    webcam: Webcam,
}

/// The outline of the bubble at `place`, `inset` pixels smaller on every side.
fn outline(webcam: &Webcam, place: Rect<ImageSpace>, inset: f64) -> Path {
    let shorter = place.width.min(place.height);
    // 100 is half the shorter side; a circle has always that
    let radius = match webcam.shape {
        WebcamShape::Circle => shorter / 2.0,
        WebcamShape::Squircle | WebcamShape::Rectangle => shorter / 2.0 * webcam.roundness / 100.0,
    };
    let radius = (radius - inset).max(0.0);
    let place = Rect::new(
        place.x + inset,
        place.y + inset,
        place.width - inset * 2.0,
        place.height - inset * 2.0,
    );
    let mut path = Path::new();
    // Only the squircle needs corners of its own
    if webcam.shape == WebcamShape::Squircle && radius > 0.0 {
        add_squircle(&mut path, place, radius);
    } else {
        path.add_round_rect(place, radius, radius);
    }
    path
}

/// A box whose corners are parts of the curve |x|^n + |y|^n = r^n.
fn add_squircle(path: &mut Path, place: Rect<ImageSpace>, radius: f64) {
    let (right, bottom) = (place.x + place.width, place.y + place.height);
    // The middle of each corner's curve, clockwise from the lower right one
    let corners = [
        (right - radius, bottom - radius),
        (place.x + radius, bottom - radius),
        (place.x + radius, place.y + radius),
        (right - radius, place.y + radius),
    ];
    let mut begun = false;
    // Corner by corner, each a quarter turn on
    for (quarter, (x, y)) in corners.into_iter().enumerate() {
        for step in 0..=CORNER_STEPS {
            let angle =
                std::f64::consts::FRAC_PI_2 * (quarter as f64 + f64::from(step) / f64::from(CORNER_STEPS));
            // x = r |cos|^(2/n) with the sign of the cosine, the same for y
            let along = |part: f64| part.abs().powf(2.0 / SQUIRCLE_EXPONENT).copysign(part) * radius;
            let point = (x + along(angle.cos()), y + along(angle.sin()));
            // The first point begins the outline
            if begun {
                path.line_to(point.0, point.1);
            } else {
                path.move_to(point.0, point.1);
                begun = true;
            }
        }
    }
    path.close();
}

/// The share of the free space left of and above the bubble.
fn corner_of(webcam: &Webcam) -> (f64, f64) {
    // Nine places, or the own one
    match webcam.position_preset {
        WebcamPosition::TopLeft => (0.0, 0.0),
        WebcamPosition::TopCenter => (0.5, 0.0),
        WebcamPosition::TopRight => (1.0, 0.0),
        WebcamPosition::CenterLeft => (0.0, 0.5),
        WebcamPosition::Center => (0.5, 0.5),
        WebcamPosition::CenterRight => (1.0, 0.5),
        WebcamPosition::BottomLeft => (0.0, 1.0),
        WebcamPosition::BottomCenter => (0.5, 1.0),
        WebcamPosition::BottomRight => (1.0, 1.0),
        WebcamPosition::Custom => (webcam.position_x, webcam.position_y),
    }
}

/// The part of the webcam picture that fills the bubble: the cropped part, cut to the bubble's proportions around its middle.
fn shown_part(webcam: &Webcam, picture: &RgbaImage, place: Rect<ImageSpace>) -> Rect<ImageSpace> {
    let (width, height) = (f64::from(picture.width()), f64::from(picture.height()));
    let crop = &webcam.crop_region;
    let (across, down) = (crop.width * width, crop.height * height);
    // The larger of the two enlargements fills the bubble
    let scale = (place.width / across).max(place.height / down);
    let (part_width, part_height) = (place.width / scale, place.height / scale);
    Rect::new(
        crop.x * width + (across - part_width) / 2.0,
        crop.y * height + (down - part_height) / 2.0,
        part_width,
        part_height,
    )
}

impl WebcamLayer {
    /// The bubble of `webcam`.
    pub fn new(webcam: &Webcam) -> Self {
        Self {
            webcam: webcam.clone(),
        }
    }

    /// Whether the bubble is there at `source_ms` of the recording.
    fn is_visible(&self, source_ms: f64) -> bool {
        // No ranges mean always
        let Some(ranges) = &self.webcam.visible_ranges else {
            return true;
        };
        ranges
            .iter()
            .any(|range| range.start_ms as f64 <= source_ms && source_ms < range.end_ms as f64)
    }

    /// Where the bubble is on the canvas while the camera enlarges by `zoom`.
    pub fn place(&self, layout: &SceneLayout, zoom: f64) -> Rect<ImageSpace> {
        let webcam = &self.webcam;
        let (width, height) = (f64::from(layout.canvas.0), f64::from(layout.canvas.1));
        let shorter = width.min(height);
        let margin = webcam.margin * width / REFERENCE_WIDTH;
        // 1 without a zoom, down to 1 - 0.7 for an endless one
        let shrink = if webcam.react_to_zoom {
            1.0 - (1.0 - 1.0 / zoom.max(1.0)) * ZOOM_REACTION
        } else {
            1.0
        };
        let most = (shorter - margin * 2.0).max(0.0);
        let side = |percent: f64| (shorter * percent / 100.0 * shrink).min(most);
        let across = side(webcam.width);
        // A circle is as high as it is wide
        let down = if webcam.shape == WebcamShape::Circle {
            across
        } else {
            side(webcam.height)
        };
        let corner = corner_of(webcam);
        Rect::new(
            margin + (width - across - margin * 2.0).max(0.0) * corner.0,
            margin + (height - down - margin * 2.0).max(0.0) * corner.1,
            across,
            down,
        )
    }

    /// The even size in which a webcam recording of `source` pixels is decoded: as large as it is shown, never larger than it is.
    pub fn decode_size(&self, layout: &SceneLayout, source: (u32, u32)) -> (u32, u32) {
        let place = self.place(layout, 1.0);
        let crop = &self.webcam.crop_region;
        let across = place.width / (f64::from(source.0) * crop.width).max(1.0);
        let down = place.height / (f64::from(source.1) * crop.height).max(1.0);
        // The bubble is filled in both directions
        let scale = across.max(down).min(1.0);
        let side = |full: u32| ((f64::from(full) * scale / 2.0).round() as u32).max(1) * 2;
        (side(source.0), side(source.1))
    }

    /// Draws the picture into the box `place`, turned over for a mirror.
    fn draw_picture(
        &self,
        surface: &mut Surface,
        picture: &Image,
        part: Rect<ImageSpace>,
        place: Rect<ImageSpace>,
        paint: Option<&Paint>,
    ) -> Result<(), RasterError> {
        surface.save();
        // A mirror turns the picture around the middle of the box: x becomes 2 x middle - x
        let turned = if self.webcam.mirror {
            surface
                .translate(place.x * 2.0 + place.width, 0.0)
                .and_then(|()| surface.scale(-1.0, 1.0))
        } else {
            Ok(())
        };
        let drawn =
            turned.and_then(|()| surface.draw_image_rect(picture, part, place, Sampling::Linear, paint));
        // The mirror must not outlive a failure
        surface.restore();
        drawn
    }

    /// The bubble with a soft edge, alone on a surface of the size of `place`: blurred towards the edge, and fading out there.
    fn soft(
        &self,
        picture: &Image,
        part: Rect<ImageSpace>,
        place: Rect<ImageSpace>,
        inset: f64,
    ) -> Result<Image, RasterError> {
        let (width, height) = (
            place.width.ceil().max(1.0) as u32,
            place.height.ceil().max(1.0) as u32,
        );
        let whole = Rect::new(0.0, 0.0, place.width, place.height);
        let blur = inset * 3.0 / 8.0;
        let filter = |tile| ImageFilter::blur(blur, blur, tile).map(Some);
        // Keeps of `surface` what is inside the outline that is `distance` smaller
        let keep = |surface: &mut Surface, distance: f64| {
            let mut mask = Surface::new(width, height)?;
            let paint = Paint {
                image_filter: filter(TileMode::Decal)?,
                ..Paint::default()
            };
            mask.draw_path(&outline(&self.webcam, whole, distance), &paint)?;
            let inside = Paint {
                blend_mode: BlendMode::DstIn,
                ..Paint::default()
            };
            surface.draw_image(&mask.snapshot(), 0.0, 0.0, Some(&inside))
        };
        let mut sharp = Surface::new(width, height)?;
        self.draw_picture(&mut sharp, picture, part, whole, None)?;
        let mut bubble = Surface::new(width, height)?;
        let blurred = Paint {
            image_filter: filter(TileMode::Clamp)?,
            ..Paint::default()
        };
        bubble.draw_image(&sharp.snapshot(), 0.0, 0.0, Some(&blurred))?;
        // The middle stays sharp
        keep(&mut sharp, inset * 2.0)?;
        bubble.draw_image(&sharp.snapshot(), 0.0, 0.0, None)?;
        keep(&mut bubble, inset)?;
        Ok(bubble.snapshot())
    }
}

impl Layer for WebcamLayer {
    fn draw(&self, surface: &mut Surface, layout: &SceneLayout, shot: &Shot<'_>) -> Result<(), RasterError> {
        let shown = self.webcam.enabled && self.is_visible(shot.at.source_ms);
        // Switched off, hidden here, or no picture for this moment
        let Some(frame) = shot.webcam.filter(|_| shown) else {
            return Ok(());
        };
        let place = self.place(layout, shot.camera.scale);
        // No room for a bubble
        if place.width < 1.0 || place.height < 1.0 {
            return Ok(());
        }
        let shape = outline(&self.webcam, place, 0.0);
        let unit = place.width.min(place.height) / SHADOW_SIZE;
        draw_shadows(surface, &shape, self.webcam.shadow, unit)?;
        let picture = Image::from_rgba(frame)?;
        let part = shown_part(&self.webcam, frame, place);
        // A soft edge needs steps of its own
        if self.webcam.preview_frame == WebcamFrame::SoftBlur {
            let edge = SOFT_EDGE * f64::from(layout.canvas.0) / REFERENCE_WIDTH;
            let inset = edge.min(place.width / 8.0).min(place.height / 8.0);
            let bubble = self.soft(&picture, part, place, inset)?;
            // The soft bubble is a picture already
            return surface.draw_image(&bubble, place.x, place.y, None);
        }
        surface.save();
        let drawn = surface
            .clip_path(&shape, true)
            .and_then(|()| self.draw_picture(surface, &picture, part, place, None));
        // The clip must not outlive a failure
        surface.restore();
        drawn
    }

    /// The bubble is over the picture, the camera does not move it.
    fn in_scene(&self) -> bool {
        false
    }
}
