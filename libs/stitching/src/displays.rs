//! Stitching of display frames into one picture (`$TS` `stitchFrames`).

use sx_raster::RgbaImage;

/// Position and size of a display in virtual-screen pixels (the origin may be negative).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameBounds {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// One captured display.
#[derive(Clone, Debug)]
pub struct DisplayFrame {
    /// The pixels of the display.
    pub image: RgbaImage,
    /// Where the display sits on the virtual screen.
    pub bounds: FrameBounds,
}

/// The union picture and its bounds.
#[derive(Clone, Debug)]
pub struct JoinedFrames {
    /// The union picture; gaps stay transparent.
    pub image: RgbaImage,
    /// The union of the frame bounds.
    pub bounds: FrameBounds,
}

/// Joins display frames onto one transparent canvas; `None` for no frames or an unusable union.
pub fn stitch_frames(frames: &[DisplayFrame]) -> Option<JoinedFrames> {
    // No frames give nothing
    if frames.is_empty() {
        return None;
    }
    // 1. The union of all bounds (i64 so extreme origins cannot overflow)
    let mut left = i64::MAX;
    let mut top = i64::MAX;
    let mut right = i64::MIN;
    let mut bottom = i64::MIN;
    // Visit every frame to extend the bounds
    for frame in frames {
        // Grow the union by this frame
        left = left.min(i64::from(frame.bounds.x));
        top = top.min(i64::from(frame.bounds.y));
        right = right.max(i64::from(frame.bounds.x) + i64::from(frame.bounds.width));
        bottom = bottom.max(i64::from(frame.bounds.y) + i64::from(frame.bounds.height));
    }
    let width = u32::try_from(right - left).ok()?;
    let height = u32::try_from(bottom - top).ok()?;
    // 2. A transparent canvas of the union size
    let stride = usize::try_from(width).ok()?.checked_mul(4)?;
    let total = stride.checked_mul(usize::try_from(height).ok()?)?;
    let mut data = vec![0_u8; total];
    // 3. Copy every frame row by row at its offset inside the union
    for frame in frames {
        let frame_width = usize::try_from(frame.image.width()).ok()?;
        let offset_x = usize::try_from(i64::from(frame.bounds.x) - left).ok()?;
        let offset_y = usize::try_from(i64::from(frame.bounds.y) - top).ok()?;
        // Rows of the frame picture (it may be smaller than its bounds; never read outside it)
        for (row, source) in frame.image.data().chunks_exact(frame_width * 4).enumerate() {
            let start = (offset_y + row) * stride + offset_x * 4;
            // Skip rows that would fall outside the canvas
            if let Some(target) = data.get_mut(start..start + source.len()) {
                target.copy_from_slice(source);
            }
        }
    }
    let image = RgbaImage::new(width, height, data).ok()?;
    let bounds = FrameBounds {
        x: i32::try_from(left).ok()?,
        y: i32::try_from(top).ok()?,
        width,
        height,
    };
    Some(JoinedFrames { image, bounds })
}
