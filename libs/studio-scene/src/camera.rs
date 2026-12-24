//! The camera over the scene: what one frame is made of, and how the picture is enlarged and moved.

use crate::layout::SceneLayout;
use sx_raster::{RasterError, RgbaImage, Surface};
use sx_studio_model::Moment;
use sx_studio_motion::{Camera, Place};

/// Everything that is different from frame to frame.
#[derive(Clone, Copy, Default)]
pub struct Shot<'a> {
    /// When.
    pub at: Moment,
    /// Which part of the scene is in the picture.
    pub camera: Camera,
    /// The picture of the webcam.
    pub webcam: Option<&'a RgbaImage>,
    /// The picture of the video behind the recording.
    pub backdrop: Option<&'a RgbaImage>,
}

impl SceneLayout {
    /// Where the recording is, in shares of the canvas.
    pub fn place(&self) -> Place {
        let (width, height) = (f64::from(self.canvas.0), f64::from(self.canvas.1));
        Place {
            x: self.content.x / width,
            y: self.content.y / height,
            width: self.content.width / width,
            height: self.content.height / height,
        }
    }
}

/// Lets later drawing pass through the camera, until the surface is restored.
pub(crate) fn look_through(
    surface: &mut Surface,
    camera: &Camera,
    canvas: (u32, u32),
) -> Result<(), RasterError> {
    surface.translate(camera.x * f64::from(canvas.0), camera.y * f64::from(canvas.1))?;
    surface.scale(camera.scale, camera.scale)
}

/// Undoes [`look_through`] for what is already in pixels of the picture.
pub(crate) fn look_past(
    surface: &mut Surface,
    camera: &Camera,
    canvas: (u32, u32),
) -> Result<(), RasterError> {
    surface.scale(1.0 / camera.scale, 1.0 / camera.scale)?;
    surface.translate(-camera.x * f64::from(canvas.0), -camera.y * f64::from(canvas.1))
}
