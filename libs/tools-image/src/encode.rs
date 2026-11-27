//! Converter encoding: the options of the tool become the codec options.
//!
//! Original: `ImageConverterService`. Ported from: `$TS packages/core/src/features/tools/image/converter.ts`.

use crate::converter::{ConverterFormat, ConverterOptions};
use crate::error::ToolError;
use image::{ExtendedColorType, ImageEncoder, codecs::webp::WebPEncoder};
use sx_codecs::gif::encode_gif;
use sx_codecs::{
    BmpBitDepth, JpegOptions, JpegSubsampling, PngBitDepth, PngFilter, PngOptions, encode_bmp, encode_jpeg,
    encode_png, fill_background,
};
use sx_raster::RgbaImage;

/// The PNG filter list in the original's order.
const PNG_FILTERS: [PngFilter; 6] = [
    PngFilter::All,
    PngFilter::None,
    PngFilter::Sub,
    PngFilter::Up,
    PngFilter::Avg,
    PngFilter::Paeth,
];

/// The JPEG subsampling list in the original's order.
const SUBSAMPLINGS: [JpegSubsampling; 3] = [
    JpegSubsampling::S420,
    JpegSubsampling::S422,
    JpegSubsampling::S444,
];

/// Index of the 24-bit entry, the last of the depth lists (automatic, 32, 24).
const BIT24_INDEX: usize = 2;

/// A list entry for a stored index; indexes beyond the list use the last entry.
fn pick<T: Copy>(list: &[T], index: usize, fallback: T) -> T {
    list.get(index).or(list.last()).copied().unwrap_or(fallback)
}

/// The picture flattened on the colour (alpha of the colour ignored).
fn flatten(image: &RgbaImage, color: [u8; 4]) -> Result<RgbaImage, ToolError> {
    Ok(fill_background(image, [color[0], color[1], color[2]])?)
}

/// Lossless WebP of the straight RGBA pixels. The codecs crate only decodes WebP, so the `image` encoder is used; the
/// original's lossy mode is not available (always lossless).
fn encode_webp(image: &RgbaImage) -> Result<Vec<u8>, ToolError> {
    let mut out = Vec::new();
    WebPEncoder::new_lossless(&mut out)
        .write_image(
            image.data(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|e| ToolError::Encode(e.to_string()))?;
    Ok(out)
}

/// Original: `Convert`: encodes the picture in the chosen format. Indexes beyond their lists use the last entry, the quality
/// is clamped to 0..=100 and the PNG compression to 0..=9. JPEG and 24-bit PNG/BMP flatten on the background colour.
pub fn encode_converted(image: &RgbaImage, options: &ConverterOptions) -> Result<Vec<u8>, ToolError> {
    let quality = options.quality.min(100) as i32;
    // One encoder per format
    match options.format {
        ConverterFormat::Png => {
            // 24 bit drops the alpha channel, so the picture is flattened first
            let depth = options.png_bit_depth_index.min(BIT24_INDEX);
            // 0 is automatic, 1 is 32 bit, the rest is 24 bit
            let (bit_depth, source) = match depth {
                0 => (PngBitDepth::Automatic, image.clone()),
                1 => (PngBitDepth::Bit32, image.clone()),
                _ => (PngBitDepth::Bit24, flatten(image, options.background_color)?),
            };
            let png = PngOptions {
                bit_depth,
                filter: pick(&PNG_FILTERS, options.png_filter_index, PngFilter::All),
                compression_level: options.png_compression_level.min(9) as i32,
                ..PngOptions::default()
            };
            Ok(encode_png(&source, &png)?.bytes.unwrap_or_default())
        }
        ConverterFormat::Jpeg => Ok(encode_jpeg(
            &flatten(image, options.background_color)?,
            &JpegOptions {
                quality,
                subsampling: pick(
                    &SUBSAMPLINGS,
                    options.jpeg_subsampling_index,
                    JpegSubsampling::S420,
                ),
            },
        )),
        ConverterFormat::Webp => encode_webp(image),
        ConverterFormat::Gif => Ok(encode_gif(image, &options.gif_quality)?),
        ConverterFormat::Bmp => {
            // The same three-entry depth list as PNG
            let depth = options.bmp_bit_depth_index.min(BIT24_INDEX);
            // Same order as PNG: automatic, 32 bit, 24 bit
            Ok(match depth {
                0 => encode_bmp(image, BmpBitDepth::Automatic),
                1 => encode_bmp(image, BmpBitDepth::Bit32),
                _ => encode_bmp(&flatten(image, options.background_color)?, BmpBitDepth::Bit24),
            })
        }
    }
}
