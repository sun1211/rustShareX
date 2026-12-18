//! Straight-RGBA buffers and engine images.

use crate::{RasterError, checked_size};
use skia_safe::image::CachingHint;
use skia_safe::{AlphaType, ColorType, Data, ImageInfo, images};
use std::sync::Arc;

/// The pixel bytes of a picture: its own, or shared with whoever made them (a capture frame, a blob).
#[derive(Clone)]
enum Pixels {
    /// A buffer only this picture holds.
    Owned(Vec<u8>),
    /// A buffer shared with its maker: cloning the picture clones a pointer, not the bytes.
    Shared(Arc<[u8]>),
}

impl Pixels {
    /// The bytes, whichever way they are held.
    fn as_slice(&self) -> &[u8] {
        // Both ways hold the same kind of bytes
        match self {
            Pixels::Owned(bytes) => bytes,
            Pixels::Shared(bytes) => bytes,
        }
    }
}

/// An 8-bit RGBA picture with straight (non-premultiplied) alpha, rows top to bottom.
#[derive(Clone)]
pub struct RgbaImage {
    width: u32,
    height: u32,
    data: Pixels,
}

impl PartialEq for RgbaImage {
    fn eq(&self, other: &Self) -> bool {
        // Equal pictures have the same size and the same bytes, however each holds them
        self.width == other.width && self.height == other.height && self.data() == other.data()
    }
}

impl Eq for RgbaImage {}

impl std::fmt::Debug for RgbaImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Size only: dumping the pixels would flood a failing assertion
        write!(f, "RgbaImage({}x{})", self.width, self.height)
    }
}

/// Refuses a size that is zero or huge, and a buffer that is not one RGBA quadruple per pixel.
fn check(width: u32, height: u32, actual: usize) -> Result<(), RasterError> {
    // The size first, so an overflowing byte count is "too large" and never a wrapped length
    checked_size(width, height)?;
    let expected = width as usize * height as usize * 4;
    // The buffer must hold exactly one RGBA quadruple per pixel
    if actual != expected {
        return Err(RasterError::BadBuffer { expected, actual });
    }
    Ok(())
}

impl RgbaImage {
    /// A picture from `width * height * 4` bytes; zero, huge or mismatched sizes are refused.
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Result<Self, RasterError> {
        check(width, height, data.len())?;
        Ok(Self {
            width,
            height,
            data: Pixels::Owned(data),
        })
    }

    /// A picture over a buffer it shares with its maker (a capture frame): no byte is copied. The same checks as [`RgbaImage::new`].
    pub fn from_shared(width: u32, height: u32, data: Arc<[u8]>) -> Result<Self, RasterError> {
        check(width, height, data.len())?;
        Ok(Self {
            width,
            height,
            data: Pixels::Shared(data),
        })
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The straight RGBA bytes.
    pub fn data(&self) -> &[u8] {
        self.data.as_slice()
    }

    /// The shared buffer, when the picture holds one rather than owning its bytes.
    pub fn shared(&self) -> Option<&Arc<[u8]>> {
        // Only a picture made over a shared buffer has one
        match &self.data {
            Pixels::Shared(bytes) => Some(bytes),
            Pixels::Owned(_) => None,
        }
    }

    /// Gives the buffer back: without a copy when the picture owns it, with the one copy that cannot be avoided when it
    /// shares it with its maker.
    pub fn into_data(self) -> Vec<u8> {
        // An owned buffer moves out; a shared one is copied, since others still hold it
        match self.data {
            Pixels::Owned(bytes) => bytes,
            Pixels::Shared(bytes) => bytes.to_vec(),
        }
    }
}

/// `round(c * a / 255)` with Skia's `SkMulDiv255Round`.
fn mul_div255(c: u32, a: u32) -> u8 {
    let product = c * a + 128;
    // (x + 128) * 257 >> 16 is the exact rounded division by 255 for 0..=65025
    ((product + (product >> 8)) >> 8) as u8
}

/// The straight RGBA8 layout used at the boundary.
pub(crate) fn rgba_info(width: i32, height: i32) -> ImageInfo {
    ImageInfo::new((width, height), ColorType::RGBA8888, AlphaType::Unpremul, None)
}

/// An immutable engine image; cloning shares the pixels.
#[derive(Clone)]
pub struct Image {
    pub(crate) inner: skia_safe::Image,
    width: u32,
    height: u32,
}

impl Image {
    /// Uploads straight pixels (one copy); they are premultiplied here, with the engine's rounding, because the engine's
    /// blur would otherwise premultiply a straight-alpha image twice and darken translucent edges.
    pub fn from_rgba(image: &RgbaImage) -> Result<Self, RasterError> {
        let (w, h) = checked_size(image.width, image.height)?;
        let info = ImageInfo::new((w, h), ColorType::RGBA8888, AlphaType::Premul, None);
        let mut premul = Vec::with_capacity(image.data().len());
        // The buffer length is a multiple of 4 (checked by RgbaImage::new), so no remainder is dropped
        let (pixels, _) = image.data().as_chunks::<4>();
        // One pass: every pixel's colour scaled by its alpha
        for px in pixels {
            let alpha = u32::from(px[3]);
            // Opaque pixels need no arithmetic
            if alpha == 255 {
                premul.extend_from_slice(px);
            } else {
                premul.extend(px[..3].iter().map(|c| mul_div255(u32::from(*c), alpha)));
                premul.push(px[3]);
            }
        }
        // Row stride of tightly packed RGBA
        let inner = images::raster_from_data(&info, Data::new_copy(&premul), image.width as usize * 4)
            .ok_or(RasterError::Engine("image upload"))?;
        Ok(Self {
            inner,
            width: image.width,
            height: image.height,
        })
    }

    /// Wraps a snapshot of a surface.
    pub(crate) fn from_engine(inner: skia_safe::Image, width: u32, height: u32) -> Self {
        Self { inner, width, height }
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Copies the pixels out as straight RGBA (the engine un-premultiplies with its own rounding).
    pub fn to_rgba(&self) -> Result<RgbaImage, RasterError> {
        let (w, h) = checked_size(self.width, self.height)?;
        let mut data = vec![0u8; self.width as usize * self.height as usize * 4];
        // Read the whole image at the origin into the tightly packed buffer
        let ok = self.inner.read_pixels(
            &rgba_info(w, h),
            &mut data,
            self.width as usize * 4,
            (0, 0),
            CachingHint::Allow,
        );
        // A failed read leaves the buffer untouched, which must not be reported as a picture
        if !ok {
            return Err(RasterError::Engine("image read"));
        }
        RgbaImage::new(self.width, self.height, data)
    }
}
