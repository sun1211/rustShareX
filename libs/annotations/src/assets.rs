//! Insertion assets: image, cursor and emoji annotations made from pixels the host supplies.
//!
//! Original: `ImageAnnotation`, `CursorAnnotation`, `EmojiAnnotation` and the editor's insert tools. Ported from: `$TS
//! .../editor/annotations/{image,cursor,emoji}` creation in the editor. The library draws and serializes these annotations but
//! ships no pictures: the host decodes a file (or renders a glyph) and hands the pixels over, the annotation keeps the source
//! path or code points so a saved document can find them again.

use sx_raster::RgbaImage;

use crate::defaults::{create_cursor, create_emoji, create_image};
use crate::types::{Annotation, CursorType, Kind, Pixels, Pt};

/// The size a picture takes when inserted: its own size, scaled down (never up) so the longer edge is at most `max_edge`
/// (a `max_edge` of 0 or less, or NaN, keeps the own size).
pub fn fitted_size(width: u32, height: u32, max_edge: f64) -> (f64, f64) {
    let (w, h) = (f64::from(width), f64::from(height));
    let longest = w.max(h);
    // No limit, or already small enough
    if max_edge.is_nan() || max_edge <= 0.0 || longest <= max_edge {
        return (w, h);
    }
    let scale = max_edge / longest;
    (w * scale, h * scale)
}

/// Places `a` so that its box is centred on `center` with the fitted size of `pixels`.
fn place(a: &mut Annotation, pixels: &RgbaImage, center: Pt, max_edge: f64) {
    let (w, h) = fitted_size(pixels.width(), pixels.height(), max_edge);
    a.start_point = Pt {
        x: center.x - w / 2.0,
        y: center.y - h / 2.0,
    };
    a.end_point = Pt {
        x: center.x + w / 2.0,
        y: center.y + h / 2.0,
    };
}

/// An inserted picture of the user's file `path`, centred on `center`.
pub fn insert_image(id: &str, path: &str, pixels: RgbaImage, center: Pt, max_edge: f64) -> Annotation {
    let mut a = create_image(id);
    place(&mut a, &pixels, center, max_edge);
    // Keep the source path and the pixels
    if let Kind::Image {
        image_path, image, ..
    } = &mut a.kind
    {
        *image_path = path.to_owned();
        *image = Pixels(Some(pixels));
    }
    a
}

/// An inserted mouse cursor of `cursor_type`, centred on `center`.
pub fn insert_cursor(
    id: &str,
    cursor_type: CursorType,
    pixels: RgbaImage,
    center: Pt,
    max_edge: f64,
) -> Annotation {
    let mut a = create_cursor(id);
    place(&mut a, &pixels, center, max_edge);
    // Keep the cursor kind and the pixels
    if let Kind::Cursor {
        cursor_type: kind,
        image,
        ..
    } = &mut a.kind
    {
        *kind = cursor_type;
        *image = Pixels(Some(pixels));
    }
    a
}

/// An inserted emoji with its code points (`unicode_sequence`, e.g. "1F600") and human name, centred on `center`.
pub fn insert_emoji(
    id: &str,
    unicode_sequence: &str,
    display_name: &str,
    pixels: RgbaImage,
    center: Pt,
    max_edge: f64,
) -> Annotation {
    let mut a = create_emoji(id);
    place(&mut a, &pixels, center, max_edge);
    // Keep the code points, the name and the pixels
    if let Kind::Emoji {
        unicode_sequence: sequence,
        display_name: name,
        image,
        ..
    } = &mut a.kind
    {
        *sequence = unicode_sequence.to_owned();
        *name = display_name.to_owned();
        *image = Pixels(Some(pixels));
    }
    a
}
