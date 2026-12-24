//! Drawing of one frame.

use crate::layout::SceneLayout;
use sx_beautify::{BackgroundSources, BackgroundType, BeautifyOptions, draw_background};
use sx_color::Rgba;
use sx_geometry::{Image as ImageSpace, Rect};
use sx_raster::{Image, ImageFilter, Paint, Path, RasterError, RgbaImage, Sampling, Surface, TileMode};
use sx_studio_model::{Crop, FrameLook};

/// Canvas width at which the effect sizes below are pixels; other widths scale them.
const REFERENCE_WIDTH: f64 = 640.0;

/// One of the shadows under the recording, at full strength 1.
struct Shadow {
    /// How far down.
    offset: f64,
    /// How dark, 0 to 1.
    alpha: f64,
    /// Standard deviation of the blur.
    blur: f64,
}

/// A wide soft shadow that lifts the recording, and a tight one that draws its edge.
const SHADOWS: [Shadow; 2] = [
    Shadow {
        offset: 12.0,
        alpha: 0.24,
        blur: 28.0,
    },
    Shadow {
        offset: 2.0,
        alpha: 0.38,
        blur: 3.0,
    },
];

/// Something drawn over the recording: the cursor, the camera, a caption.
pub trait Layer {
    /// Draws the layer as it is at `time_ms` of the recording.
    ///
    /// # Errors
    /// Any error of the drawing engine.
    fn draw(&self, surface: &mut Surface, layout: &SceneLayout, time_ms: f64) -> Result<(), RasterError>;
}

/// Draws the frames of one look at one size.
pub struct SceneRenderer {
    layout: SceneLayout,
    crop: Crop,
    /// The background with the shadows: the same in every frame, and the slowest part.
    backdrop: Image,
}

impl SceneRenderer {
    /// Prepares the frames of a recording of `source` pixels. `sources` has the picture of the background, if it is one.
    ///
    /// # Errors
    /// [`RasterError::TooLarge`] for a canvas that cannot be allocated, or any error of the drawing engine.
    pub fn new(
        look: &FrameLook,
        sources: &BackgroundSources,
        source: (u32, u32),
        canvas: (u32, u32),
    ) -> Result<Self, RasterError> {
        let layout = SceneLayout::new(look, source, canvas);
        let mut surface = Surface::new(canvas.0, canvas.1)?;
        let scale = f64::from(canvas.0) / REFERENCE_WIDTH;
        // From back to front, without the recording
        draw_background(&mut surface, &background(look, sources, scale), sources)?;
        draw_shadows(&mut surface, &layout, look.shadow_intensity, scale)?;
        Ok(Self {
            layout,
            crop: look.crop_region,
            backdrop: surface.snapshot(),
        })
    }

    /// Where the recording is.
    pub fn layout(&self) -> &SceneLayout {
        &self.layout
    }

    /// Draws the frame at `time_ms`. `frame` is the whole picture of the recording in any size; the layers follow in order.
    ///
    /// # Errors
    /// Any error of the drawing engine.
    pub fn render(
        &self,
        frame: &RgbaImage,
        time_ms: f64,
        layers: &[&dyn Layer],
    ) -> Result<RgbaImage, RasterError> {
        let (width, height) = self.layout.canvas;
        let mut surface = Surface::new(width, height)?;
        surface.draw_image(&self.backdrop, 0.0, 0.0, None)?;
        self.draw_recording(&mut surface, frame)?;
        // Later layers cover earlier ones
        for layer in layers {
            layer.draw(&mut surface, &self.layout, time_ms)?;
        }
        surface.read_rgba()
    }

    /// The visible part of the recording inside its round corners.
    fn draw_recording(&self, surface: &mut Surface, frame: &RgbaImage) -> Result<(), RasterError> {
        let (width, height) = (f64::from(frame.width()), f64::from(frame.height()));
        let shown = Rect::new(
            self.crop.x * width,
            self.crop.y * height,
            self.crop.width * width,
            self.crop.height * height,
        );
        let mut shape = Path::new();
        shape.add_round_rect(self.layout.content, self.layout.radius, self.layout.radius);
        surface.save();
        let drawn = surface.clip_path(&shape, true).and_then(|()| {
            let picture = Image::from_rgba(frame)?;
            surface.draw_image_rect(&picture, shown, self.layout.content, Sampling::Linear, None)
        });
        // The clip must not outlive a failure
        surface.restore();
        drawn
    }
}

/// The beautify options of the background. A wallpaper is a colour, a gradient of two colours, or else a picture the caller
/// has loaded.
fn background(look: &FrameLook, sources: &BackgroundSources, scale: f64) -> BeautifyOptions {
    let mut options = BeautifyOptions {
        background_blur: look.background_blur * scale,
        ..BeautifyOptions::default()
    };
    let mut colors = look
        .wallpaper
        .split(['(', ',', ')', ' '])
        .filter(|part| part.starts_with('#'))
        .map(str::to_owned);
    // Two colours are a gradient, one is a plain colour
    match (colors.next(), colors.next()) {
        (Some(first), Some(second)) => {
            options.kind = BackgroundType::Gradient;
            options.gradient_color1_hex = first;
            options.gradient_color2_hex = second;
        }
        (Some(color), None) => {
            options.kind = BackgroundType::Color;
            options.color_hex = color;
        }
        (None, _) if sources.image.is_some() => options.kind = BackgroundType::Image,
        // Transparent pixels would become black in a video, so it is black in the preview too
        (None, _) => {
            options.kind = BackgroundType::Color;
            options.color_hex = "#000000".into();
        }
    }
    options
}

/// The shadows under the recording. An intensity of 0.5 is the full strength of the table, 1 is twice as far and as dark.
fn draw_shadows(
    surface: &mut Surface,
    layout: &SceneLayout,
    intensity: f64,
    scale: f64,
) -> Result<(), RasterError> {
    let strength = intensity.clamp(0.0, 1.0) * 2.0;
    // No shadow at all
    if strength == 0.0 {
        return Ok(());
    }
    // The soft one first, the tight one over it
    for shadow in &SHADOWS {
        let sigma = shadow.blur * scale * strength;
        let paint = Paint {
            color: Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: (shadow.alpha * strength * 255.0).round() as u8,
            },
            anti_alias: true,
            image_filter: Some(ImageFilter::blur(sigma, sigma, TileMode::Decal)?),
            ..Paint::default()
        };
        let content = layout.content;
        let place = Rect::<ImageSpace>::new(
            content.x,
            content.y + shadow.offset * scale * strength,
            content.width,
            content.height,
        );
        surface.draw_round_rect(place, layout.radius, layout.radius, &paint)?;
    }
    Ok(())
}
