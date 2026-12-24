//! The scene of a project: how a frame of its recording looks with everything the user put over it. The preview and the export
//! draw with it, so a moment looks the same in both.
//!
//! Original: none (deviation X19, plan v8 U-16).

use crate::decode::Frame;
use crate::hub::decode_size;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use sx_annotations::TypefaceResolver;
use sx_beautify::BackgroundSources;
use sx_cursor_telemetry::Sample;
use sx_platform::fs::FileSystem;
use sx_raster::{RasterError, RgbaImage, Typeface};
use sx_studio_model::{Annotation, AnnotationKind, Editor, Moment};
use sx_studio_motion::{CameraPath, CursorPath};
use sx_studio_scene::{
    AnnotationLayer, CaptionLayer, CursorLayer, Layer, SceneRenderer, Shot, WebcamLayer, canvas_size,
};

/// The installed fonts; an unknown one is replaced by the usual one of the system.
struct SystemFaces;

impl TypefaceResolver for SystemFaces {
    fn resolve(&self, family: &str, bold: bool, italic: bool) -> Option<Typeface> {
        Typeface::from_system(family, bold, italic).or_else(|| Typeface::from_system("", bold, italic))
    }
}

/// The files a project shows besides its recording, read once.
#[derive(Clone, Default)]
pub struct Assets {
    /// The pictures of the annotations and of the background by path.
    pictures: HashMap<String, RgbaImage>,
}

/// The path of a background that is a picture; colours have no file.
fn background_file(wallpaper: &str) -> Option<&str> {
    (!wallpaper.is_empty() && !wallpaper.contains('#')).then_some(wallpaper)
}

impl Assets {
    /// Reads what `editor` needs and `self` does not have yet. A file that cannot be read is left out.
    #[must_use]
    pub fn completed(&self, fs: &dyn FileSystem, editor: &Editor) -> Self {
        let mut next = self.clone();
        let is_picture = |item: &&Annotation| item.kind == AnnotationKind::Image;
        let items = editor.annotations.iter().filter(is_picture);
        let paths = items.map(|item| item.content.as_str());
        // Each picture once
        for path in paths.chain(background_file(&editor.frame.wallpaper)) {
            // Known from before
            if next.pictures.contains_key(path) {
                continue;
            }
            let bytes = fs.read(Path::new(path)).ok();
            let picture = bytes.and_then(|bytes| sx_codecs::decode_image(&bytes, true).ok());
            // A missing file leaves its place empty
            if let Some(picture) = picture {
                next.pictures.insert(path.to_owned(), picture);
            }
        }
        next
    }
}

/// What a scene has to know about the files it shows.
pub struct Footage<'a> {
    /// Width and height of the recording.
    pub size: (u32, u32),
    /// Length of the recording.
    pub duration_ms: u64,
    /// The cursor in it.
    pub samples: &'a Arc<[Sample]>,
    /// Width and height of the webcam recording, if there is one.
    pub webcam: Option<(u32, u32)>,
}

/// Draws the frames of one state of a project in one size.
pub struct ProjectScene {
    renderer: SceneRenderer,
    camera: CameraPath,
    layers: Vec<Box<dyn Layer>>,
    /// The size to decode the recording in.
    pub decoded: (u32, u32),
    /// The size to decode the webcam in.
    pub webcam: Option<(u32, u32)>,
}

/// A picture for the drawing engine.
fn picture_of(frame: &Frame) -> Result<RgbaImage, RasterError> {
    RgbaImage::new(frame.width, frame.height, frame.rgba.clone())
}

impl ProjectScene {
    /// The scene of `footage` with `longest` as the longer side; `None` keeps the size of the recording.
    ///
    /// # Errors
    /// Any error of the drawing engine.
    pub fn new(
        editor: &Editor,
        assets: &Assets,
        footage: &Footage<'_>,
        longest: Option<u32>,
    ) -> Result<Self, RasterError> {
        let (look, source) = (&editor.frame, footage.size);
        let canvas = canvas_size(look, source, longest);
        let file = background_file(&look.wallpaper);
        let behind = BackgroundSources {
            image: file.and_then(|path| assets.pictures.get(path).cloned()),
            ..BackgroundSources::default()
        };
        let renderer =
            SceneRenderer::new(look, &behind, source, canvas)?.with_motion_blur(&editor.zoom_motion);
        let layout = renderer.layout();
        let decoded = decode_size(look, source, layout);
        // Everything that moves is worked out once from the whole recording
        let camera = CameraPath::new(
            &editor.zooms,
            &editor.zoom_motion,
            Arc::clone(footage.samples),
            &editor.clips,
            look.crop_region,
            layout.place(),
        );
        let bubble = WebcamLayer::new(&editor.webcam);
        let webcam = footage.webcam.map(|size| bubble.decode_size(layout, size));
        let mut layers: Vec<Box<dyn Layer>> = Vec::new();
        // A hidden cursor needs no path
        if editor.cursor.show_cursor {
            let total = footage.duration_ms as f64;
            let samples = Arc::clone(footage.samples);
            let path = CursorPath::new(samples, &editor.cursor, source, &editor.clips, total);
            layers.push(Box::new(CursorLayer::new(path, &editor.cursor, look.crop_region)));
        }
        layers.push(Box::new(AnnotationLayer::new(
            &editor.annotations,
            assets.pictures.clone(),
            Box::new(SystemFaces),
        )));
        layers.push(Box::new(bubble));
        // Over everything, also over the webcam
        let captions = editor.shown_captions();
        layers.push(Box::new(CaptionLayer::new(
            &captions,
            &editor.caption_settings,
            canvas,
            &SystemFaces,
        )));
        Ok(Self {
            renderer,
            camera,
            layers,
            decoded,
            webcam,
        })
    }

    /// Width and height of the pictures.
    pub fn canvas(&self) -> (u32, u32) {
        self.renderer.layout().canvas
    }

    /// The picture at the moment `at`; `frame` is the frame of the recording there and `webcam` the one of the webcam.
    ///
    /// # Errors
    /// Any error of the drawing engine.
    pub fn render(
        &self,
        frame: &Frame,
        webcam: Option<&Frame>,
        at: &Moment,
    ) -> Result<RgbaImage, RasterError> {
        // The recording, the camera and what lies above them
        let picture = picture_of(frame)?;
        let webcam = webcam.map(picture_of).transpose()?;
        let shot = Shot {
            at: *at,
            camera: self.camera.at(at.timeline_ms),
            webcam: webcam.as_ref(),
        };
        let layers: Vec<&dyn Layer> = self.layers.iter().map(|layer| &**layer).collect();
        self.renderer.render(&picture, &shot, &layers)
    }
}
