//! Image converter rules (original: `ImageConverterViewModel`): formats, quality and background rules, output names. The
//! encoding itself is `sx-codecs`.

use crate::batch::batch_output_path;

/// Original: `ImageConverterOutputFormat` (combo box order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConverterFormat {
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// WebP.
    Webp,
    /// GIF.
    Gif,
    /// BMP.
    Bmp,
}

/// Original: the view model's field initializers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConverterOptions {
    /// Output format.
    pub format: ConverterFormat,
    /// JPEG/WebP quality.
    pub quality: u32,
    /// WebP lossless.
    pub webp_lossless: bool,
    /// PNG compression level 0..=9.
    pub png_compression_level: u32,
    /// Index into the PNG filter list.
    pub png_filter_index: usize,
    /// Index into [automatic, 32 bit, 24 bit].
    pub png_bit_depth_index: usize,
    /// Index into [automatic, 32 bit, 24 bit].
    pub bmp_bit_depth_index: usize,
    /// Index into the JPEG subsampling list.
    pub jpeg_subsampling_index: usize,
    /// GIF quantizer name.
    pub gif_quality: String,
    /// Background of formats without alpha (RGBA).
    pub background_color: [u8; 4],
    /// Output name pattern.
    pub output_file_name: String,
}

impl Default for ConverterOptions {
    fn default() -> Self {
        // The original's initial values
        Self {
            format: ConverterFormat::Png,
            quality: 90,
            webp_lossless: false,
            png_compression_level: 1,
            png_filter_index: 0,
            png_bit_depth_index: 0,
            bmp_bit_depth_index: 2,
            jpeg_subsampling_index: 0,
            gif_quality: "Adaptive".to_owned(),
            background_color: [255, 255, 255, 255],
            output_file_name: "$filename_converted".to_owned(),
        }
    }
}

/// Original: `GetFileExtension` (JPEG is "jpg").
pub fn converter_extension(format: ConverterFormat) -> &'static str {
    // One extension per format
    match format {
        ConverterFormat::Png => "png",
        ConverterFormat::Jpeg => "jpg",
        ConverterFormat::Webp => "webp",
        ConverterFormat::Gif => "gif",
        ConverterFormat::Bmp => "bmp",
    }
}

/// Original: `HasQuality`: only JPEG and WebP have a quality.
pub fn has_quality(format: ConverterFormat) -> bool {
    matches!(format, ConverterFormat::Jpeg | ConverterFormat::Webp)
}

/// Index of the 32-bit entry in the [automatic, 32 bit, 24 bit] depth lists.
const BIT32_INDEX: usize = 1;
/// Last entry of the depth lists; larger indexes clamp to it.
const LAST_DEPTH_INDEX: usize = 2;

/// Original: `HasBackgroundColor`: formats / bit depths that cannot store alpha get a background.
pub fn has_background_color(options: &ConverterOptions) -> bool {
    match options.format {
        // JPEG never stores alpha
        ConverterFormat::Jpeg => true,
        // PNG and BMP unless the 32-bit depth is chosen (indexes clamp like the original's pick)
        ConverterFormat::Png => options.png_bit_depth_index.min(LAST_DEPTH_INDEX) != BIT32_INDEX,
        ConverterFormat::Bmp => options.bmp_bit_depth_index.min(LAST_DEPTH_INDEX) != BIT32_INDEX,
        // WebP and GIF keep their own alpha handling
        ConverterFormat::Webp | ConverterFormat::Gif => false,
    }
}

/// Original: `CanConvert`.
pub fn can_convert(
    is_busy: bool,
    image_count: usize,
    output_folder_exists: bool,
    output_file_name: &str,
) -> bool {
    !is_busy && image_count > 0 && output_folder_exists && !output_file_name.trim().is_empty()
}

/// Original: the output path of one converted image.
pub fn converter_output_path(
    output_folder: &str,
    output_file_name: &str,
    source_path: &str,
    format: ConverterFormat,
) -> String {
    batch_output_path(
        output_folder,
        output_file_name,
        source_path,
        converter_extension(format),
    )
}
