//! Row copies on raw RGBA frames: joining displays and cutting a rectangle out.
//!
//! Original: `Screenshot.CaptureRectangle` (the stitching of per-screen bitmaps). Ported from: `$TS`
//! `features/imaging/{stitch,crop}.ts` as `capture-service.ts` calls them.

use sx_contracts::image::RgbaImage;
use sx_geometry::{Physical, Rect};
use sx_platform::capture::CapturedFrame;

/// Most bytes one joined picture may take (guards against a hostile or broken layout).
pub const MAX_BYTES: u64 = 1 << 30;

/// Frames joined into one picture covering their union; gaps stay transparent black. A single frame is returned as
/// it is. `None` for no frames, a buffer that does not match its size or an oversized result.
pub fn stitch(frames: &[CapturedFrame]) -> Option<(RgbaImage, Rect<Physical>)> {
    // One frame needs no joining.
    if let [only] = frames {
        return Some((only.image.clone(), only.bounds));
    }
    // The frame positions in whole pixels and the outer edges of all frames.
    let placed: Vec<(i64, i64, &RgbaImage)> = frames
        .iter()
        .map(|f| (f.bounds.x.round() as i64, f.bounds.y.round() as i64, &f.image))
        .collect();
    let left = placed.iter().map(|p| p.0).min()?;
    let top = placed.iter().map(|p| p.1).min()?;
    let right = placed
        .iter()
        .map(|p| p.0.saturating_add(i64::from(p.2.width)))
        .max()?;
    let bottom = placed
        .iter()
        .map(|p| p.1.saturating_add(i64::from(p.2.height)))
        .max()?;
    let width = u32::try_from(right.checked_sub(left)?).ok()?;
    let height = u32::try_from(bottom.checked_sub(top)?).ok()?;
    // The byte size, checked before anything is allocated.
    let bytes = u64::from(width).checked_mul(u64::from(height))?.checked_mul(4)?;
    // An empty or oversized result is refused instead of allocating it.
    if bytes == 0 || bytes > MAX_BYTES {
        // Nothing to stitch.
        return None;
    }
    let mut data = vec![0u8; usize::try_from(bytes).ok()?];
    let stride = usize::try_from(width).ok()?.checked_mul(4)?;
    // Copy every frame row by row into place.
    for (x, y, image) in &placed {
        let row_len = usize::try_from(image.width).ok()?.checked_mul(4)?;
        // A buffer of the wrong size would make the row slices wrong: refuse it.
        if image.data.len() != row_len.checked_mul(usize::try_from(image.height).ok()?)? {
            return None;
        }
        let dx = usize::try_from(x - left).ok()?;
        let dy = usize::try_from(y - top).ok()?;
        // Copy the frame row by row to its place in the canvas.
        for row in 0..usize::try_from(image.height).ok()? {
            let src = image.data.get(row * row_len..(row + 1) * row_len)?;
            let start = (dy + row).checked_mul(stride)?.checked_add(dx.checked_mul(4)?)?;
            data.get_mut(start..start.checked_add(row_len)?)?
                .copy_from_slice(src);
        }
    }
    // The bounds are the union of the frames' own rectangles.
    let bounds = frames
        .iter()
        .skip(1)
        .fold(frames.first()?.bounds, |a, f| a.union(&f.bounds));
    Some((
        RgbaImage {
            width,
            height,
            data: data.into(),
        },
        bounds,
    ))
}

/// Cuts `rect` (virtual-screen pixels) out of `image`, whose top-left corner sits at `origin`; the part of the
/// rectangle that lies on the image is kept. `None` when it misses the image or the buffer is inconsistent.
pub fn crop(image: &RgbaImage, origin: (f64, f64), rect: Rect<Physical>) -> Option<RgbaImage> {
    // The overlap in picture coordinates, rounded to whole pixels.
    let x0 = (rect.x - origin.0).round().max(0.0);
    let y0 = (rect.y - origin.1).round().max(0.0);
    let x1 = (rect.right() - origin.0).round().min(f64::from(image.width));
    let y1 = (rect.bottom() - origin.1).round().min(f64::from(image.height));
    // No overlap: nothing to cut.
    if !(x1 > x0 && y1 > y0) {
        return None;
    }
    let (x0, y0) = (x0 as usize, y0 as usize);
    let width = (x1 as usize).checked_sub(x0)?;
    let height = (y1 as usize).checked_sub(y0)?;
    let stride = usize::try_from(image.width).ok()?.checked_mul(4)?;
    let row_len = width.checked_mul(4)?;
    let mut data = Vec::with_capacity(row_len.checked_mul(height)?);
    // One row at a time from the picture.
    for row in 0..height {
        let start = (y0 + row).checked_mul(stride)?.checked_add(x0.checked_mul(4)?)?;
        data.extend_from_slice(image.data.get(start..start.checked_add(row_len)?)?);
    }
    Some(RgbaImage {
        width: u32::try_from(width).ok()?,
        height: u32::try_from(height).ok()?,
        data: data.into(),
    })
}
