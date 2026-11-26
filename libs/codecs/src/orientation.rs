//! EXIF orientation: reading tag 0x0112 from JPEG, PNG and WebP and moving the pixels upright.
//!
//! Original: `SkiaImageHelpers.Decode` with `SKEncodedOrigin`; setting `RotateImageByExifOrientationData`.
//! Ported from: `$TS packages/core/src/formats/image/orientation.ts`.
#![deny(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use crate::error::CodecError;
use sx_raster::RgbaImage;

/// Orientation values 1..=8 as in the EXIF spec (`SKEncodedOrigin`: `TopLeft` = 1 ... `LeftBottom` = 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExifOrientation {
    /// 1: upright.
    TopLeft,
    /// 2: mirrored horizontally.
    TopRight,
    /// 3: rotated 180 degrees.
    BottomRight,
    /// 4: mirrored vertically.
    BottomLeft,
    /// 5: transposed.
    LeftTop,
    /// 6: rotated 90 degrees clockwise.
    RightTop,
    /// 7: transversed.
    RightBottom,
    /// 8: rotated 90 degrees counter-clockwise.
    LeftBottom,
}

impl ExifOrientation {
    /// The orientation for an EXIF value; `None` for anything outside 1..=8.
    pub fn from_value(value: u16) -> Option<Self> {
        // One variant per EXIF value
        match value {
            1 => Some(Self::TopLeft),
            2 => Some(Self::TopRight),
            3 => Some(Self::BottomRight),
            4 => Some(Self::BottomLeft),
            5 => Some(Self::LeftTop),
            6 => Some(Self::RightTop),
            7 => Some(Self::RightBottom),
            8 => Some(Self::LeftBottom),
            _ => None,
        }
    }
}

/// Bytes `[at, at + len)` or `None` when they are not all there.
fn slice(bytes: &[u8], at: usize, len: usize) -> Option<&[u8]> {
    bytes.get(at..at.checked_add(len)?)
}

/// True when `text` is at `at`.
fn ascii_at(bytes: &[u8], at: usize, text: &str) -> bool {
    slice(bytes, at, text.len()) == Some(text.as_bytes())
}

/// A 16-bit number at `at` in the given byte order.
fn u16_at(bytes: &[u8], at: usize, little: bool) -> Option<u16> {
    let raw: [u8; 2] = slice(bytes, at, 2)?.try_into().ok()?;
    // Byte order picks the decoding
    Some(if little {
        u16::from_le_bytes(raw)
    } else {
        u16::from_be_bytes(raw)
    })
}

/// A 32-bit number at `at` in the given byte order.
fn u32_at(bytes: &[u8], at: usize, little: bool) -> Option<u32> {
    let raw: [u8; 4] = slice(bytes, at, 4)?.try_into().ok()?;
    // Byte order picks the decoding
    Some(if little {
        u32::from_le_bytes(raw)
    } else {
        u32::from_be_bytes(raw)
    })
}

/// Reads tag 0x0112 from IFD0 of a TIFF block (the payload of a JPEG APP1, PNG eXIf or WebP EXIF chunk).
fn orientation_from_tiff(tiff: &[u8]) -> Option<ExifOrientation> {
    // 1. Byte order mark: "II" little endian, "MM" big endian; anything else is not a TIFF block
    let little = ascii_at(tiff, 0, "II");
    // Neither "II" nor "MM": not a TIFF block
    if !little && !ascii_at(tiff, 0, "MM") {
        // No orientation
        return None;
    }
    // 2. Offset of IFD0 and its entry count must lie inside the block
    let ifd = usize::try_from(u32_at(tiff, 4, little)?).ok()?;
    let count = usize::from(u16_at(tiff, ifd, little)?);
    // 3. Entries are 12 bytes: tag, type, count, value; orientation is a SHORT stored inline
    for i in 0..count {
        // An entry past the end means a truncated block
        let entry = ifd.checked_add(2)?.checked_add(i.checked_mul(12)?)?;
        slice(tiff, entry, 12)?;
        // Tag 0x0112 holds the orientation in its first two value bytes
        if u16_at(tiff, entry, little)? == 0x0112 {
            return ExifOrientation::from_value(u16_at(tiff, entry.checked_add(8)?, little)?);
        }
    }
    None
}

/// Orientation stored in a JPEG, PNG or WebP file, or `None` when absent (or for other formats).
pub fn read_exif_orientation(file: &[u8]) -> Option<ExifOrientation> {
    // JPEG: scan the segments for APP1 "Exif\0\0"
    if file.starts_with(&[0xff, 0xd8]) {
        let mut pos = 2usize;
        // Walk marker segments until the scan starts
        while file.get(pos) == Some(&0xff) && slice(file, pos, 4).is_some() {
            let marker = *file.get(pos.checked_add(1)?)?;
            let length = usize::from(u16_at(file, pos.checked_add(2)?, false)?);
            // Start of scan or end of image: no more metadata segments
            if marker == 0xda || marker == 0xd9 {
                // The file has no EXIF segment
                return None;
            }
            // The EXIF header is "Exif\0\0" followed by the TIFF block
            if marker == 0xe1 && ascii_at(file, pos.checked_add(4)?, "Exif") {
                let start = pos.checked_add(10)?;
                let end = pos.checked_add(2)?.checked_add(length)?;
                // The orientation lives in the TIFF block of this segment
                return orientation_from_tiff(file.get(start..end.min(file.len()))?);
            }
            pos = pos.checked_add(2)?.checked_add(length)?;
        }
        // Ran out of segments without finding EXIF
        return None;
    }
    // PNG: the eXIf chunk holds the TIFF block directly
    if file.first() == Some(&0x89) && ascii_at(file, 1, "PNG") {
        let mut pos = 8usize;
        // Walk chunks: length(4) type(4) data crc(4)
        while slice(file, pos, 8).is_some() {
            let length = usize::try_from(u32_at(file, pos, false)?).ok()?;
            // The eXIf chunk carries the orientation
            if ascii_at(file, pos.checked_add(4)?, "eXIf") {
                let start = pos.checked_add(8)?;
                let end = start.checked_add(length)?;
                // The chunk data is the TIFF block
                return orientation_from_tiff(file.get(start..end.min(file.len()))?);
            }
            pos = pos.checked_add(12)?.checked_add(length)?;
        }
        // Ran out of chunks without finding eXIf
        return None;
    }
    // WebP: RIFF chunks; the EXIF chunk holds the TIFF block (some writers prefix "Exif\0\0")
    if ascii_at(file, 0, "RIFF") && ascii_at(file, 8, "WEBP") {
        let mut pos = 12usize;
        // Walk chunks: fourcc(4) size(4, little endian) data (padded to even)
        while slice(file, pos, 8).is_some() {
            let size = usize::try_from(u32_at(file, pos.checked_add(4)?, true)?).ok()?;
            // The EXIF chunk may start with the "Exif\0\0" header
            if ascii_at(file, pos, "EXIF") {
                let data = pos.checked_add(8)?;
                // Use the header-less data when there is no "Exif" prefix
                let start = if ascii_at(file, data, "Exif") {
                    pos.checked_add(14)?
                } else {
                    data
                };
                let end = data.checked_add(size)?;
                // The chunk data is the TIFF block
                return orientation_from_tiff(file.get(start..end.min(file.len()))?);
            }
            pos = pos.checked_add(8)?.checked_add(size)?.checked_add(size & 1)?;
        }
    }
    None
}

/// Where the source pixel `(x, y)` of a `width` x `height` image lands, per orientation.
// `x < width` and `y < height` hold by the caller's loop, so the mirrored coordinates cannot underflow.
#[allow(clippy::arithmetic_side_effects)]
fn destination(orientation: ExifOrientation, x: u32, y: u32, width: u32, height: u32) -> (u32, u32) {
    let (mx, my) = (width - 1 - x, height - 1 - y);
    // Each orientation is a mirror, a rotation or a transpose of the pixel grid
    match orientation {
        ExifOrientation::TopLeft => (x, y),
        ExifOrientation::TopRight => (mx, y),
        ExifOrientation::BottomRight => (mx, my),
        ExifOrientation::BottomLeft => (x, my),
        ExifOrientation::LeftTop => (y, x),
        ExifOrientation::RightTop => (my, x),
        ExifOrientation::RightBottom => (my, mx),
        ExifOrientation::LeftBottom => (y, mx),
    }
}

/// Rotates and mirrors the pixels so the image shows upright. Orientation 1 (and `None`) returns the image unchanged.
// The pixel index is below the validated pixel count and `source_width` is at least 1, so `%` and `/` are safe.
#[allow(clippy::arithmetic_side_effects)]
pub fn apply_exif_orientation(
    image: RgbaImage,
    orientation: Option<ExifOrientation>,
) -> Result<RgbaImage, CodecError> {
    // Upright already
    // No orientation (or the upright one): nothing to do
    let Some(orientation) = orientation else {
        // Hand the image back untouched
        return Ok(image);
    };
    // Already upright
    if orientation == ExifOrientation::TopLeft {
        // Hand the image back untouched
        return Ok(image);
    }
    // 1. Orientations 5..=8 swap width and height
    let swap = matches!(
        orientation,
        ExifOrientation::LeftTop
            | ExifOrientation::RightTop
            | ExifOrientation::RightBottom
            | ExifOrientation::LeftBottom
    );
    // The rotated orientations have swapped sides
    let (width, height) = if swap {
        (image.height(), image.width())
    } else {
        (image.width(), image.height())
    };
    let mut data = vec![0u8; image.data().len()];
    let source_width = image.width();
    // 2. Move every pixel to its destination
    for (index, pixel) in image.data().chunks_exact(4).enumerate() {
        let index = u32::try_from(index).map_err(|_| CodecError::out_of_range("raster", "pixel index"))?;
        let (x, y) = (index % source_width, index / source_width);
        let (dx, dy) = destination(orientation, x, y, source_width, image.height());
        let to = (dy as usize)
            .checked_mul(width as usize)
            .and_then(|row| row.checked_add(dx as usize))
            .and_then(|p| p.checked_mul(4));
        // A destination inside the buffer by construction; the guard keeps a bug from panicking
        if let Some(target) = to.and_then(|at| data.get_mut(at..at.checked_add(4)?)) {
            target.copy_from_slice(pixel);
        }
    }
    Ok(RgbaImage::new(width, height, data)?)
}
