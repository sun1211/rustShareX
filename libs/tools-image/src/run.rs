//! The tool runner: decodes the inputs, runs one tool and encodes its files.
//!
//! Original: `ImageToolService` (the tool windows' process step). Ported from: `$TS packages/core/src/features/tools/image/run.ts`
//! (the watermark tool belongs to another feature and is not part of this runner).

use crate::combiner::CombinerOptions;
use crate::comparer::{DEFAULT_DIFF_PREVIEW_DIMENSION, ImageComparison, compare_images};
use crate::converter::{ConverterOptions, converter_extension};
use crate::encode::encode_converted;
use crate::error::ToolError;
use crate::icon::convert_to_icon;
use crate::render::{
    ResizeMode, combine_images, encode_resizer_output, encode_tool_thumbnail, render_split_tiles,
    resize_for_tool,
};
use crate::resizer::ResizeFormat;
use sx_codecs::{IconBitDepth, PngOptions, decode_image, encode_png};
use sx_raster::RgbaImage;

/// One tool and its settings.
#[derive(Clone, Debug)]
pub enum ImageToolRequest {
    /// Combine all inputs into one picture.
    Combine(CombinerOptions),
    /// Resize the first input.
    Resize {
        /// Target width.
        width: i64,
        /// Target height.
        height: i64,
        /// How the source maps into the target.
        mode: ResizeMode,
        /// Output format.
        format: ResizeFormat,
        /// JPEG quality (clamped to 0..=100).
        jpeg_quality: i64,
        /// Background of a flattened JPEG.
        background: [u8; 4],
    },
    /// Convert the first input.
    Convert(ConverterOptions),
    /// Cover-crop thumbnail (JPEG) of the first input.
    Thumbnail {
        /// Target width.
        width: i64,
        /// Target height.
        height: i64,
        /// JPEG quality (clamped to 0..=100).
        quality: i64,
    },
    /// Cut the first input into a grid of PNG tiles.
    Split {
        /// Number of rows.
        rows: i64,
        /// Number of columns.
        columns: i64,
    },
    /// ICO file of the first input.
    Icon {
        /// Standard sizes to include.
        sizes: Vec<u32>,
        /// Palette or true colour.
        bit_depth: IconBitDepth,
    },
    /// Difference of the first two inputs.
    Compare,
}

/// One output file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolFile {
    /// File extension without the dot.
    pub extension: &'static str,
    /// Encoded content.
    pub bytes: Vec<u8>,
}

/// The result of one run.
#[derive(Clone, Debug)]
pub struct ImageToolOutput {
    /// Files to save, in order.
    pub files: Vec<ToolFile>,
    /// PNG or source bytes to show in the tool window.
    pub preview: Option<Vec<u8>>,
    /// The comparer's counts and diff picture.
    pub comparison: Option<ImageComparison>,
}

/// A PNG file of the picture.
fn png_bytes(image: &RgbaImage) -> Result<Vec<u8>, ToolError> {
    Ok(encode_png(image, &PngOptions::default())?
        .bytes
        .unwrap_or_default())
}

/// An output with one file whose bytes also serve as the preview.
fn single(extension: &'static str, bytes: Vec<u8>) -> ImageToolOutput {
    ImageToolOutput {
        preview: Some(bytes.clone()),
        files: vec![ToolFile { extension, bytes }],
        comparison: None,
    }
}

/// Decodes every input; the failing one is reported by its index.
fn decode_all(inputs: &[&[u8]]) -> Result<Vec<RgbaImage>, ToolError> {
    let mut images = Vec::with_capacity(inputs.len());
    // Decode in order so the first bad input is the one reported
    for (index, bytes) in inputs.iter().enumerate() {
        images.push(decode_image(bytes, true).map_err(|_| ToolError::Input { index })?);
    }
    Ok(images)
}

/// Runs the tool over the encoded inputs.
pub fn run_image_tool(request: &ImageToolRequest, inputs: &[&[u8]]) -> Result<ImageToolOutput, ToolError> {
    let images = decode_all(inputs)?;
    let first = images.first();
    // One branch per tool
    match request {
        ImageToolRequest::Combine(options) => {
            // Fewer than two pictures produce nothing, like the disabled button
            Ok(match combine_images(&images, options)? {
                Some(image) => single("png", png_bytes(&image)?),
                None => ImageToolOutput {
                    files: Vec::new(),
                    preview: None,
                    comparison: None,
                },
            })
        }
        ImageToolRequest::Compare => {
            // The comparer needs two pictures
            let (Some(a), Some(b)) = (images.first(), images.get(1)) else {
                return Err(ToolError::TooFewImages);
            };
            let comparison = compare_images(a, b, DEFAULT_DIFF_PREVIEW_DIMENSION)
                .ok_or_else(|| ToolError::Encode("comparison failed".to_owned()))?;
            Ok(ImageToolOutput {
                files: Vec::new(),
                preview: Some(png_bytes(&comparison.diff)?),
                comparison: Some(comparison),
            })
        }
        ImageToolRequest::Resize {
            width,
            height,
            mode,
            format,
            jpeg_quality,
            background,
        } => {
            let source = first.ok_or(ToolError::TooFewImages)?;
            let resized = resize_for_tool(source, *width, *height, *mode)?;
            // The file extension follows the format
            let extension = match format {
                ResizeFormat::Png => "png",
                ResizeFormat::Jpeg => "jpg",
            };
            Ok(single(
                extension,
                encode_resizer_output(&resized, *format, *jpeg_quality, *background)?,
            ))
        }
        ImageToolRequest::Convert(options) => {
            let source = first.ok_or(ToolError::TooFewImages)?;
            let mut output = single(
                converter_extension(options.format),
                encode_converted(source, options)?,
            );
            // The preview shows the source, not the converted file
            output.preview = inputs.first().map(|b| b.to_vec());
            Ok(output)
        }
        ImageToolRequest::Thumbnail {
            width,
            height,
            quality,
        } => {
            let source = first.ok_or(ToolError::TooFewImages)?;
            Ok(single(
                "jpg",
                encode_tool_thumbnail(source, *width, *height, *quality)?,
            ))
        }
        ImageToolRequest::Split { rows, columns } => {
            let source = first.ok_or(ToolError::TooFewImages)?;
            let mut files = Vec::new();
            // Every tile is a PNG
            for tile in render_split_tiles(source, *rows, *columns)? {
                files.push(ToolFile {
                    extension: "png",
                    bytes: png_bytes(&tile)?,
                });
            }
            Ok(ImageToolOutput {
                files,
                preview: None,
                comparison: None,
            })
        }
        ImageToolRequest::Icon { sizes, bit_depth } => {
            let source = first.ok_or(ToolError::TooFewImages)?;
            Ok(ImageToolOutput {
                files: vec![ToolFile {
                    extension: "ico",
                    bytes: convert_to_icon(source, sizes, *bit_depth)?,
                }],
                preview: None,
                comparison: None,
            })
        }
    }
}
