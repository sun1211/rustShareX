//! Drawing of one frame.

use crate::camera::{Shot, look_through};
use crate::layers::motion_blur::taps;
use crate::layout::SceneLayout;
use sx_beautify::{
    BackgroundSources, BackgroundType, BeautifyOptions, draw_background, parse_background_color,
};
use sx_color::Rgba;
use sx_geometry::{Point, Rect};
use sx_raster::{
    Image, ImageFilter, Paint, Path, RasterError, RgbaImage, Sampling, Shader, Surface, TileMode,
};
use sx_studio_model::{BlurTuning, Crop, FrameLook, Gradient, Wallpaper, ZoomMotion};
use sx_studio_motion::Camera;

/// Canvas width at which the effect sizes below are pixels; other widths scale them.
const SHADOW_WIDTH: f64 = 640.0;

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

/// Something drawn over the recording: the cursor, the camera, a caption. The export draws several frames at once.
pub trait Layer: Send + Sync {
    /// Draws the layer as it is in `shot`.
    ///
    /// # Errors
    /// Any error of the drawing engine.
    fn draw(&self, surface: &mut Surface, layout: &SceneLayout, shot: &Shot<'_>) -> Result<(), RasterError>;

    /// Whether the camera moves and enlarges it with the recording.
    fn in_scene(&self) -> bool {
        true
    }
}

/// Draws the frames of one look at one size.
pub struct SceneRenderer {
    layout: SceneLayout,
    crop: Crop,
    /// The background; the camera does not move it.
    background: Image,
    /// How strong the pictures of a video behind the recording are blurred.
    backdrop_blur: f64,
    /// The shadows of the recording. They and the background are the same in every frame, and the slowest part.
    shadows: Image,
    /// Strength and tuning of the blur while the camera moves.
    blur: (f64, BlurTuning),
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
        let scale = f64::from(canvas.0) / SHADOW_WIDTH;
        // Whatever never moves is drawn once
        let mut below = Surface::new(canvas.0, canvas.1)?;
        draw_behind(&mut below, look, sources, scale)?;
        let mut shadows = Surface::new(canvas.0, canvas.1)?;
        draw_shadows(&mut shadows, &shape_of(&layout), look.shadow_intensity, scale)?;
        Ok(Self {
            layout,
            crop: look.crop_region,
            background: below.snapshot(),
            backdrop_blur: look.background_blur * scale,
            shadows: shadows.snapshot(),
            blur: (0.0, BlurTuning::default()),
        })
    }

    /// Blurs the recording while the camera moves, as `motion` says.
    #[must_use]
    pub fn with_motion_blur(mut self, motion: &ZoomMotion) -> Self {
        self.blur = (motion.zoom_motion_blur, motion.zoom_motion_blur_tuning);
        self
    }

    /// Where the recording is.
    pub fn layout(&self) -> &SceneLayout {
        &self.layout
    }

    /// Draws the frame of `shot`. `frame` is the whole picture of the recording in any size; the layers follow in order.
    ///
    /// # Errors
    /// Any error of the drawing engine.
    pub fn render(
        &self,
        frame: &RgbaImage,
        shot: &Shot<'_>,
        layers: &[&dyn Layer],
    ) -> Result<RgbaImage, RasterError> {
        let canvas = self.layout.canvas;
        let mut surface = Surface::new(canvas.0, canvas.1)?;
        let cameras = taps(&shot.camera, self.blur.0, &self.blur.1, canvas);
        // A video has another picture in every frame
        let moving = shot
            .backdrop
            .map(|picture| self.draw_backdrop(picture))
            .transpose()?;
        let behind = moving.as_ref().unwrap_or(&self.background);
        // Once, because the average draws it many times
        let picture = Image::from_rgba(frame)?;
        // One picture, or the average of several while the camera moves
        if let [camera] = cameras.as_slice() {
            self.draw_scene(&mut surface, (behind, &picture), camera)?;
        } else {
            self.draw_average(&mut surface, (behind, &picture), &cameras)?;
        }
        // Later layers cover earlier ones
        for layer in layers {
            surface.save();
            // Annotations do not follow the camera
            let placed = if layer.in_scene() {
                look_through(&mut surface, &shot.camera, canvas)
            } else {
                Ok(())
            };
            let drawn = placed.and_then(|()| layer.draw(&mut surface, &self.layout, shot));
            // The camera must not outlive a failure
            surface.restore();
            drawn?;
        }
        surface.read_rgba()
    }

    /// The background of one frame of a video: it covers the canvas.
    fn draw_backdrop(&self, picture: &RgbaImage) -> Result<Image, RasterError> {
        let options = BeautifyOptions {
            kind: BackgroundType::Image,
            background_blur: self.backdrop_blur,
            ..BeautifyOptions::default()
        };
        let sources = BackgroundSources {
            image: Some(picture.clone()),
            ..BackgroundSources::default()
        };
        // As large as the canvas, so that the blur has the same strength as on a picture
        let mut below = Surface::new(self.layout.canvas.0, self.layout.canvas.1)?;
        draw_background(&mut below, &options, &sources)?;
        Ok(below.snapshot())
    }

    /// The average of what `cameras` see.
    fn draw_average(
        &self,
        surface: &mut Surface,
        pictures: (&Image, &Image),
        cameras: &[Camera],
    ) -> Result<(), RasterError> {
        let (width, height) = self.layout.canvas;
        let mut one = Surface::new(width, height)?;
        // The picture number n goes over the average of the ones before with the share 1 / n
        for (number, camera) in cameras.iter().enumerate() {
            self.draw_scene(&mut one, pictures, camera)?;
            let share = Paint {
                color: Rgba {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: (255.0 / (number as f64 + 1.0)).round() as u8,
                },
                ..Paint::default()
            };
            surface.draw_image(&one.snapshot(), 0.0, 0.0, Some(&share))?;
        }
        Ok(())
    }

    /// The background, and over it the recording with its shadows as `camera` sees them.
    fn draw_scene(
        &self,
        surface: &mut Surface,
        (behind, frame): (&Image, &Image),
        camera: &Camera,
    ) -> Result<(), RasterError> {
        surface.draw_image(behind, 0.0, 0.0, None)?;
        surface.save();
        let whole = Rect::new(
            0.0,
            0.0,
            f64::from(self.layout.canvas.0),
            f64::from(self.layout.canvas.1),
        );
        let drawn = look_through(surface, camera, self.layout.canvas)
            .and_then(|()| surface.draw_image_rect(&self.shadows, whole, whole, Sampling::Linear, None))
            .and_then(|()| self.draw_recording(surface, frame));
        // The camera must not outlive a failure
        surface.restore();
        drawn
    }

    /// The visible part of the recording inside its round corners.
    fn draw_recording(&self, surface: &mut Surface, picture: &Image) -> Result<(), RasterError> {
        let (width, height) = (f64::from(picture.width()), f64::from(picture.height()));
        let shown = Rect::new(
            self.crop.x * width,
            self.crop.y * height,
            self.crop.width * width,
            self.crop.height * height,
        );
        let shape = shape_of(&self.layout);
        surface.save();
        let drawn = surface.clip_path(&shape, true).and_then(|()| {
            surface.draw_image_rect(picture, shown, self.layout.content, Sampling::Linear, None)
        });
        // The clip must not outlive a failure
        surface.restore();
        drawn
    }
}

/// The background that is the same in every frame. The caller has loaded the picture, if it is one.
fn draw_behind(
    surface: &mut Surface,
    look: &FrameLook,
    sources: &BackgroundSources,
    scale: f64,
) -> Result<(), RasterError> {
    let mut options = BeautifyOptions {
        background_blur: look.background_blur * scale,
        kind: BackgroundType::Color,
        // Transparent pixels would become black in a video, so the missing background is black in the preview too
        color_hex: "#000000".into(),
        ..BeautifyOptions::default()
    };
    // By kind; a video brings its picture with every frame
    match Wallpaper::read(&look.wallpaper) {
        // Blurring a gradient would change nothing that can be seen
        Some(Wallpaper::Gradient(gradient)) => return draw_gradient(surface, &gradient),
        Some(Wallpaper::Color(color)) => options.color_hex = color,
        Some(Wallpaper::Picture(_)) if sources.image.is_some() => options.kind = BackgroundType::Image,
        _ => {}
    }
    draw_background(surface, &options, sources)
}

/// Fills the canvas with a gradient.
fn draw_gradient(surface: &mut Surface, gradient: &Gradient) -> Result<(), RasterError> {
    let black = Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    let colors: Vec<Rgba> = gradient
        .colors
        .iter()
        .map(|color| parse_background_color(color, black))
        .collect();
    let (width, height) = (f64::from(surface.width()), f64::from(surface.height()));
    // The direction of the gradient crosses the middle
    let [from, to] = gradient.line(width, height).map(|(x, y)| Point::new(x, y));
    let paint = Paint {
        shader: Some(Shader::linear_gradient(from, to, &colors)?),
        ..Paint::default()
    };
    surface.draw_rect(Rect::new(0.0, 0.0, width, height), &paint)
}

/// The outline of the recording.
fn shape_of(layout: &SceneLayout) -> Path {
    let mut shape = Path::new();
    shape.add_round_rect(layout.content, layout.radius, layout.radius);
    shape
}

/// The shadows under `shape`. An intensity of 0.5 is the full strength of the table, 1 is twice as far and as dark.
pub(crate) fn draw_shadows(
    surface: &mut Surface,
    shape: &Path,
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
        surface.save();
        let drawn = surface
            .translate(0.0, shadow.offset * scale * strength)
            .and_then(|()| surface.draw_path(shape, &paint));
        // The shift must not outlive a failure
        surface.restore();
        drawn?;
    }
    Ok(())
}
