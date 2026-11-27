//! Image operations of the editor and how they move the annotations.
//!
//! Original: `EditorCore.ResizeImage / ResizeCanvas / Rotate* / Flip* / AutoCrop / Crop / CutOut`, `ImageHelpers.CutOut /
//! FindContentBounds / CropToContentBounds`. Ported from: `$TS packages/core/src/features/editor/image-operations.ts`.

use crate::handles::RectXywh;
use sx_annotations::{Annotation, Pt, pt, scale_annotation, transform_points};
use sx_raster::RgbaImage;

/// An integer box: `right` and `bottom` are exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntBox {
    /// Left column.
    pub left: u32,
    /// Top row.
    pub top: u32,
    /// Column after the last.
    pub right: u32,
    /// Row after the last.
    pub bottom: u32,
}

/// Brings an angle into `0..360`.
fn normalize_angle(angle: f64) -> f64 {
    let mut value = angle;
    // Wrap in both directions
    // Subtract full turns until the angle is below 360
    while value >= 360.0 {
        value -= 360.0;
    }
    // Add full turns until the angle is not negative
    while value < 0.0 {
        value += 360.0;
    }
    value
}

/// `a` with its own rotation set to `angle` (normalised).
fn with_angle(mut a: Annotation, angle: f64) -> Annotation {
    a.rotation_angle = normalize_angle(angle);
    a
}

/// Original: `TranslateAnnotations`.
#[must_use]
pub fn translate_annotations(list: &[Annotation], dx: f64, dy: f64) -> Vec<Annotation> {
    list.iter()
        .map(|a| transform_points(a, &|p: Pt| pt(p.x + dx, p.y + dy)))
        .collect()
}

/// Original: `ScaleAnnotations`.
#[must_use]
pub fn scale_annotations(list: &[Annotation], scale_x: f64, scale_y: f64) -> Vec<Annotation> {
    list.iter()
        .map(|a| scale_annotation(a, scale_x, scale_y))
        .collect()
}

/// Original: `RotateAnnotationsOrthogonal`: 90, 180 or 270° clockwise; each annotation's own rotation turns with the image.
#[must_use]
pub fn rotate_annotations_orthogonal(
    list: &[Annotation],
    degrees: u32,
    old_width: f64,
    old_height: f64,
) -> Vec<Annotation> {
    // Each quarter turn has its own mapping of the old canvas onto the new one
    let map = move |p: Pt| match degrees {
        90 => pt(old_height - p.y, p.x),
        180 => pt(old_width - p.x, old_height - p.y),
        270 => pt(p.y, old_width - p.x),
        _ => p,
    };
    list.iter()
        .map(|a| with_angle(transform_points(a, &map), a.rotation_angle + f64::from(degrees)))
        .collect()
}

/// Original: `RotateAnnotationsArbitrary`: around the old centre; with auto resize the centre moves to the new canvas centre.
#[must_use]
pub fn rotate_annotations_arbitrary(
    list: &[Annotation],
    degrees: f64,
    old_width: f64,
    old_height: f64,
    new_width: f64,
    new_height: f64,
    auto_resize: bool,
) -> Vec<Annotation> {
    // 1. Rotation matrix and the two centres
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (cx, cy) = (old_width / 2.0, old_height / 2.0);
    let (tx, ty) = (new_width / 2.0, new_height / 2.0);
    let map = move |p: Pt| {
        let nx = cx + (p.x - cx) * cos - (p.y - cy) * sin;
        let ny = cy + (p.x - cx) * sin + (p.y - cy) * cos;
        // 2. A grown canvas keeps the content around its new centre
        if auto_resize {
            pt(nx - cx + tx, ny - cy + ty)
        } else {
            pt(nx, ny)
        }
    };
    list.iter()
        .map(|a| with_angle(transform_points(a, &map), a.rotation_angle + degrees))
        .collect()
}

/// Original: `FlipAnnotations`: mirrored points; each flipped axis turns the annotation's angle into `360 - angle`.
#[must_use]
pub fn flip_annotations(
    list: &[Annotation],
    horizontal: bool,
    vertical: bool,
    width: f64,
    height: f64,
) -> Vec<Annotation> {
    // Mirror each coordinate around the canvas centre on the flipped axes
    let map = move |p: Pt| {
        pt(
            if horizontal { width - p.x } else { p.x }, // x mirrors only on a horizontal flip
            if vertical { height - p.y } else { p.y },  // y mirrors only on a vertical flip
        )
    };
    // Move every annotation's points and fix its angle
    list.iter()
        .map(|a| {
            let moved = transform_points(a, &map);
            let mut angle = moved.rotation_angle;
            // Each mirrored axis reverses the rotation direction
            // Horizontal mirror reverses the angle
            if horizontal {
                angle = 360.0 - angle;
            }
            // Vertical mirror reverses it again
            if vertical {
                angle = 360.0 - angle;
            }
            with_angle(moved, angle)
        })
        .collect()
}

/// Original: `ImageHelpers.CutOut`: removes the columns (vertical) or rows `[start, end)` and joins the rest; invalid ranges
/// return the image.
#[must_use]
pub fn cut_out_image(image: &RgbaImage, start_pos: u32, end_pos: u32, vertical: bool) -> RgbaImage {
    let start = start_pos.min(end_pos);
    let end = start_pos.max(end_pos);
    let cut = end - start;
    // The cut runs along columns or rows, so the axis length differs
    let length = if vertical { image.width() } else { image.height() };
    // Nothing to cut, or the cut would remove everything
    if cut == 0 || cut >= length {
        return image.clone();
    }
    // The result shrinks only along the cut axis
    let width = if vertical {
        image.width() - cut
    } else {
        image.width()
    };
    // Same for the height
    let height = if vertical {
        image.height()
    } else {
        image.height() - cut
    };
    let mut data = Vec::with_capacity(width as usize * height as usize * 4);
    // Copy the part before the cut, then the part after it
    for y in 0..height {
        for x in 0..width {
            // Source column skips the removed strip once past its start
            let sx = if vertical && x >= start { x + cut } else { x };
            // Source row likewise
            let sy = if !vertical && y >= start { y + cut } else { y };
            let from = (sy as usize * image.width() as usize + sx as usize) * 4;
            data.extend_from_slice(image.data().get(from..from + 4).unwrap_or(&[0, 0, 0, 0]));
        }
    }
    RgbaImage::new(width, height, data).unwrap_or_else(|_| image.clone())
}

/// Original: `ColorsMatch`: all four channels within the tolerance.
fn colors_match(data: &[u8], at: usize, background: [u8; 4], tolerance: i32) -> bool {
    (0..4).all(|c| {
        let value = i32::from(data.get(at + c).copied().unwrap_or(0));
        (value - i32::from(background[c])).abs() <= tolerance
    })
}

/// Original: `FindContentBounds`: the box of every pixel that differs from the top-left one by more than `tolerance`; `None` for a
/// uniform image.
#[must_use]
pub fn find_content_bounds(image: &RgbaImage, tolerance: i32) -> Option<IntBox> {
    let (w, h) = (image.width(), image.height());
    // An empty image has no content
    if w == 0 || h == 0 {
        return None;
    }
    let data = image.data();
    let background = [data[0], data[1], data[2], data[3]];
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, 0, 0);
    let mut found = false;
    // Every non-background pixel widens the box
    for y in 0..h {
        for x in 0..w {
            // Matching pixels are background
            if colors_match(
                data,
                (y as usize * w as usize + x as usize) * 4,
                background,
                tolerance,
            ) {
                continue;
            }
            found = true;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    found.then_some(IntBox {
        left: min_x,
        top: min_y,
        right: max_x + 1,
        bottom: max_y + 1,
    })
}

/// The pixels of `image` inside the rectangle; `None` when it does not fit the picture.
#[must_use]
pub fn crop_image(image: &RgbaImage, x: u32, y: u32, width: u32, height: u32) -> Option<RgbaImage> {
    // The rectangle must be non-empty and inside the picture
    if width == 0
        || height == 0
        || x.checked_add(width)? > image.width()
        || y.checked_add(height)? > image.height()
    {
        return None; // Out-of-range crops are rejected
    }
    let mut data = Vec::with_capacity(width as usize * height as usize * 4);
    // One row slice at a time
    for row in y..y + height {
        let from = (row as usize * image.width() as usize + x as usize) * 4;
        data.extend_from_slice(image.data().get(from..from + width as usize * 4)?);
    }
    RgbaImage::new(width, height, data).ok()
}

/// Original: `CropToContentBounds`: the content box, or an empty 1 x 1 picture for a uniform image.
#[must_use]
pub fn crop_to_content_bounds(image: &RgbaImage, bounds: Option<IntBox>) -> RgbaImage {
    match bounds {
        // A uniform image becomes one transparent pixel
        None => RgbaImage::new(1, 1, vec![0; 4]).unwrap_or_else(|_| image.clone()),
        Some(b) => crop_image(image, b.left, b.top, b.right - b.left, b.bottom - b.top)
            .unwrap_or_else(|| image.clone()),
    }
}

/// Original: `CropAnnotation.GetAutoCropBounds`: the content box (tolerance 10) scaled to the canvas, or the whole canvas.
#[must_use]
pub fn auto_crop_region(image: Option<&RgbaImage>, canvas_width: f64, canvas_height: f64) -> RectXywh {
    let full = RectXywh {
        x: 0.0,
        y: 0.0,
        width: canvas_width,
        height: canvas_height,
    };
    // No image: the whole canvas
    let Some(image) = image.filter(|i| i.width() > 0 && i.height() > 0) else {
        return full;
    };
    // A picture without detectable content keeps the full canvas
    let Some(b) = find_content_bounds(image, 10) else {
        // Uniform picture: nothing to trim
        return full;
    };
    // Content that fills the image leaves the whole canvas
    if b.right - b.left >= image.width() && b.bottom - b.top >= image.height() {
        return full;
    }
    let sx = canvas_width / f64::from(image.width());
    let sy = canvas_height / f64::from(image.height());
    RectXywh {
        x: f64::from(b.left) * sx,
        y: f64::from(b.top) * sy,
        width: f64::from(b.right - b.left) * sx,
        height: f64::from(b.bottom - b.top) * sy,
    }
}
