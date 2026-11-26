//! Image encoding decisions (`$ORIG TaskHelpers.PrepareImage / SaveImageAsStream`, flow 06 §9).

use sx_contracts::image::ImageFormat;

/// The `TaskSettingsImage` values the encoder planner reads.
#[derive(Clone, Debug, PartialEq)]
pub struct EncodeSettings {
    /// Stored format name (`PNG`, `JPEG`, `GIF`, `BMP`; anything else means PNG).
    pub image_format: String,
    /// PNG bit depth name.
    pub png_bit_depth: String,
    /// PNG compression level (clamped to 0..=9).
    pub png_compression_level: i32,
    /// PNG filter, opaque (absent by default).
    pub png_filter: Option<String>,
    /// JPEG quality.
    pub jpeg_quality: i32,
    /// JPEG subsampling, opaque (absent by default).
    pub jpeg_subsampling: Option<String>,
    /// GIF quality name.
    pub gif_quality: String,
    /// BMP bit depth name.
    pub bmp_bit_depth: String,
    /// Switch big non-JPEG images to JPEG.
    pub auto_use_jpeg: bool,
    /// The size limit in KB (1000 bytes).
    pub auto_use_jpeg_size: u64,
    /// Search the JPEG quality that fits the limit.
    pub auto_jpeg_quality: bool,
}

impl Default for EncodeSettings {
    /// The defaults of the settings schema.
    fn default() -> Self {
        Self {
            image_format: "PNG".to_string(),
            png_bit_depth: "Default".to_string(),
            png_compression_level: 1,
            png_filter: None,
            jpeg_quality: 90,
            jpeg_subsampling: None,
            gif_quality: "Adaptive".to_string(),
            bmp_bit_depth: "Bit24".to_string(),
            auto_use_jpeg: true,
            auto_use_jpeg_size: 2048,
            auto_jpeg_quality: false,
        }
    }
}

/// PNG options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PngPlan {
    /// Bit depth name.
    pub bit_depth: String,
    /// Compression level 0..=9.
    pub compression_level: i32,
    /// Filter.
    pub filter: Option<String>,
    /// Drop the colour-space chunks.
    pub strip_color_space: bool,
}

/// JPEG options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JpegPlan {
    /// Quality.
    pub quality: i32,
    /// Subsampling.
    pub subsampling: Option<String>,
    /// JPEG has no alpha: fill white behind the image.
    pub fill_white: bool,
}

/// GIF options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GifPlan {
    /// Quality name.
    pub quality: String,
}

/// BMP options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BmpPlan {
    /// Bit depth name.
    pub bit_depth: String,
}

/// Auto-JPEG options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoJpegPlan {
    /// A PNG over this many bytes switches to JPEG.
    pub size_limit_bytes: u64,
    /// Search the quality instead of using the fixed one.
    pub auto_quality: bool,
}

/// How to encode one image; only the chosen format carries options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncodePlan {
    /// Target format.
    pub format: ImageFormat,
    /// Extension without the dot.
    pub extension: &'static str,
    /// PNG options.
    pub png: Option<PngPlan>,
    /// JPEG options.
    pub jpeg: Option<JpegPlan>,
    /// GIF options.
    pub gif: Option<GifPlan>,
    /// BMP options.
    pub bmp: Option<BmpPlan>,
    /// Auto-JPEG options (non-JPEG targets only).
    pub auto_jpeg: Option<AutoJpegPlan>,
}

/// The format a stored name means; unknown names mean PNG.
#[must_use]
pub fn resolve_image_format(name: &str) -> ImageFormat {
    // Names compare case-insensitively
    match name.to_lowercase().as_str() {
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "gif" => ImageFormat::Gif,
        "bmp" => ImageFormat::Bmp,
        _ => ImageFormat::Png,
    }
}

/// Plans the encoding of one image.
#[must_use]
pub fn plan_encoding(settings: &EncodeSettings, strip_color_space: bool) -> EncodePlan {
    // 1. Stored name to format
    let format = resolve_image_format(&settings.image_format);
    // 2. Auto-JPEG applies to non-JPEG formats only
    let auto = settings.auto_use_jpeg && format != ImageFormat::Jpeg;
    // 3. Only the options of the chosen format are carried
    EncodePlan {
        format,
        // JPEG files use the short extension
        extension: if format == ImageFormat::Jpeg {
            "jpg"
        } else {
            extension_of(format)
        },
        png: (format == ImageFormat::Png).then(|| PngPlan {
            bit_depth: settings.png_bit_depth.clone(),
            // zlib levels run 0..=9
            compression_level: settings.png_compression_level.clamp(0, 9),
            filter: settings.png_filter.clone(),
            strip_color_space,
        }),
        jpeg: (format == ImageFormat::Jpeg).then(|| JpegPlan {
            quality: settings.jpeg_quality,
            subsampling: settings.jpeg_subsampling.clone(),
            fill_white: true,
        }),
        gif: (format == ImageFormat::Gif).then(|| GifPlan {
            quality: settings.gif_quality.clone(),
        }),
        bmp: (format == ImageFormat::Bmp).then(|| BmpPlan {
            bit_depth: settings.bmp_bit_depth.clone(),
        }),
        // The size setting is in KB of 1000 bytes, like the original
        auto_jpeg: auto.then(|| AutoJpegPlan {
            size_limit_bytes: settings.auto_use_jpeg_size.saturating_mul(1000),
            auto_quality: settings.auto_jpeg_quality,
        }),
    }
}

/// The extension of a non-JPEG format.
const fn extension_of(format: ImageFormat) -> &'static str {
    // One extension per format
    match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Gif => "gif",
        ImageFormat::Bmp => "bmp",
    }
}

/// A descending JPEG quality walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QualitySearch {
    /// Best quality, tried first.
    pub max: i32,
    /// Worst quality, tried last.
    pub min: i32,
    /// Distance between tries.
    pub step: i32,
}

impl QualitySearch {
    /// The original walk: 100 down to 70 in steps of 2.
    pub const DEFAULT: Self = Self {
        max: 100,
        min: 70,
        step: 2,
    };
}

/// Whether and how to switch to JPEG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoJpegDecision {
    /// Encode as JPEG.
    pub use_jpeg: bool,
    /// Fixed quality, absent when the search applies.
    pub quality: Option<i32>,
    /// The quality search, when it applies.
    pub search: Option<QualitySearch>,
}

/// Switches to JPEG when the PNG hit the limit early or came out larger than it.
#[must_use]
pub fn decide_auto_jpeg(
    plan: &EncodePlan,
    jpeg_quality: i32,
    png_bytes: u64,
    png_limit_exceeded: bool,
) -> AutoJpegDecision {
    let stay = AutoJpegDecision {
        use_jpeg: false,
        quality: None,
        search: None,
    };
    // Auto-JPEG off: stay
    let Some(auto) = plan.auto_jpeg else {
        return stay;
    };
    // The PNG fits the limit: stay
    if !png_limit_exceeded && png_bytes <= auto.size_limit_bytes {
        return stay;
    }
    // Over the limit: search the best fitting quality or use the fixed one
    if auto.auto_quality {
        return AutoJpegDecision {
            use_jpeg: true,
            quality: None,
            search: Some(QualitySearch::DEFAULT),
        };
    }
    AutoJpegDecision {
        use_jpeg: true,
        quality: Some(jpeg_quality),
        search: None,
    }
}

/// The quality and encoded size a search ended with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QualityResult {
    /// Chosen quality.
    pub quality: i32,
    /// Encoded size at that quality.
    pub bytes: u64,
}

/// First quality from best to worst that fits `limit_bytes`; the last (smallest) quality tried otherwise.
pub fn search_jpeg_quality(
    limit_bytes: u64,
    mut size_at: impl FnMut(i32) -> u64,
    search: QualitySearch,
) -> QualityResult {
    // 1. Sanitize the range: the setting can be edited by hand
    let step = search.step.clamp(1, 100);
    let min = search.min.clamp(0, 100);
    let max = search.max.clamp(0, 100);
    // 2. An empty range is a single try at the minimum
    if min >= max {
        return QualityResult {
            quality: min,
            bytes: size_at(min),
        };
    }
    // 3. Walk down from the best quality; stop at the first that fits
    let mut last = QualityResult {
        quality: max,
        bytes: 0,
    };
    let mut quality = max;
    // Each try goes one step lower
    while quality >= min {
        last = QualityResult {
            quality,
            bytes: size_at(quality),
        };
        // The first quality that fits wins
        if last.bytes <= limit_bytes {
            break;
        }
        quality -= step;
    }
    last
}
