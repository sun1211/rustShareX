//! Drawing helpers shared by every tool.
//!
//! Original: `draw.ts` (`renderSurface`, `withRasterImage`, `drawImageRect`). Ported from: `$TS packages/core/src/features/tools/image/draw.ts`.

use crate::error::ToolError;
use crate::geometry::Rect;
use sx_geometry::{Image as ImageSpace, Rect as SpaceRect};
use sx_raster::{Image, RgbaImage, Sampling, Surface};

/// A transparent surface of the given size, handed to `draw`, then read back as straight RGBA.
pub fn render_surface(
    width: u32,
    height: u32,
    draw: impl FnOnce(&mut Surface) -> Result<(), ToolError>,
) -> Result<RgbaImage, ToolError> {
    // Zero and oversized surfaces are refused here as typed errors
    let mut surface = Surface::new(width, height)?;
    draw(&mut surface)?;
    Ok(surface.read_rgba()?)
}

/// Converts the picture to an engine image for the duration of `use_image`.
pub fn with_raster_image<T>(
    image: &RgbaImage,
    use_image: impl FnOnce(&Image) -> Result<T, ToolError>,
) -> Result<T, ToolError> {
    let raster = Image::from_rgba(image)?;
    use_image(&raster)
}

/// Draws the `src` part of the picture scaled into `dst`.
pub fn draw_image_rect(
    surface: &mut Surface,
    image: &RgbaImage,
    src: Rect<f64>,
    dst: Rect<f64>,
    sampling: Sampling,
) -> Result<(), ToolError> {
    with_raster_image(image, |raster| {
        // Typed rectangles of the engine's image space
        let to_space = |r: Rect<f64>| SpaceRect::<ImageSpace>::new(r.x, r.y, r.width, r.height);
        surface.draw_image_rect(raster, to_space(src), to_space(dst), sampling, None)?;
        Ok(())
    })
}
