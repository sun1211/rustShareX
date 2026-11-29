//! The headless run of the image tool windows (S-TOOL-01..08): read the inputs, run one tool, write the outputs. The
//! windows call these from a background thread; nothing here draws.
//!
//! Original: the process steps of `ImageCombinerViewModel`, `ImageSplitterViewModel`, `ImageResizerViewModel`,
//! `ImageConverterViewModel`, `ImageWatermarkViewModel`, `ImageThumbnailerViewModel`, `ImageComparerViewModel`,
//! `IconConverterViewModel`. Ported from: `$TS apps/desktop/src/main/image-tool-host.ts`.

use crate::remover::RemoverFiles;
use sx_beautify::{WatermarkOptions, WatermarkResources, WatermarkType, apply_watermark};
use sx_codecs::{PngOptions, decode_image, encode_png};
use sx_raster::Typeface;
use sx_tools_image::{
    CombinerOptions, ImageComparison, ImageToolRequest, ResizeFormat, batch_output_path, converter_extension,
    run_image_tool, split_output_paths,
};

/// The eight tool windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    /// S-TOOL-01.
    Combiner,
    /// S-TOOL-02.
    Splitter,
    /// S-TOOL-03.
    Resizer,
    /// S-TOOL-04.
    Converter,
    /// S-TOOL-05.
    Watermark,
    /// S-TOOL-06.
    Thumbnailer,
    /// S-TOOL-07.
    Comparer,
    /// S-TOOL-08.
    Icon,
}

impl Tool {
    /// Every tool, in window order.
    pub const ALL: [Tool; 8] = [
        Tool::Combiner,
        Tool::Splitter,
        Tool::Resizer,
        Tool::Converter,
        Tool::Watermark,
        Tool::Thumbnailer,
        Tool::Comparer,
        Tool::Icon,
    ];

    /// The id used in command names.
    pub fn id(self) -> &'static str {
        // One id per tool
        match self {
            Tool::Combiner => "combiner",
            Tool::Splitter => "splitter",
            Tool::Resizer => "resizer",
            Tool::Converter => "converter",
            Tool::Watermark => "watermark",
            Tool::Thumbnailer => "thumbnailer",
            Tool::Comparer => "comparer",
            Tool::Icon => "icon",
        }
    }

    /// The tool with this id.
    pub fn from_id(id: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|tool| tool.id() == id)
    }
}

/// What a batch run does to every input.
#[derive(Clone, Debug)]
pub enum Run {
    /// A tool of the library runner.
    Tool(ImageToolRequest),
    /// A text or image watermark.
    Watermark {
        /// The look and place.
        options: WatermarkOptions,
        /// The file of an image watermark.
        image: Option<String>,
    },
}

/// What a single-input tool produced.
#[derive(Clone, Debug)]
pub struct Single {
    /// The files written.
    pub files: Vec<String>,
    /// The comparer's numbers and diff.
    pub comparison: Option<ImageComparison>,
}

/// The extension of what a run writes.
fn extension_of(run: &Run) -> &'static str {
    // The format decides, a watermark is a PNG
    match run {
        Run::Tool(ImageToolRequest::Resize { format, .. }) => match format {
            ResizeFormat::Png => "png",
            ResizeFormat::Jpeg => "jpg",
        },
        Run::Tool(ImageToolRequest::Convert(options)) => converter_extension(options.format),
        Run::Tool(ImageToolRequest::Thumbnail { .. }) => "jpg",
        Run::Tool(
            ImageToolRequest::Combine(_)
            | ImageToolRequest::Split { .. }
            | ImageToolRequest::Icon { .. }
            | ImageToolRequest::Compare,
        )
        | Run::Watermark { .. } => "png",
    }
}

/// Reads one picture.
fn read(files: &dyn RemoverFiles, path: &str) -> Result<Vec<u8>, String> {
    files.read(path).map_err(|reason| format!("{path}: {reason}"))
}

/// The watermarked PNG of one picture.
fn watermarked(
    files: &dyn RemoverFiles,
    bytes: &[u8],
    options: &WatermarkOptions,
    image: Option<&str>,
) -> Result<Vec<u8>, String> {
    let source = decode_image(bytes, true).map_err(|e| e.to_string())?;
    // An image watermark needs its picture
    let mark = match (options.kind, image) {
        (WatermarkType::Image, Some(path)) => {
            Some(decode_image(&read(files, path)?, true).map_err(|e| e.to_string())?)
        }
        (WatermarkType::Image, None) | (WatermarkType::Text, _) => None,
    };
    let typeface = Typeface::from_system("", false, false);
    let resources = WatermarkResources {
        typeface: typeface.as_ref(),
        watermark_image: mark.as_ref(),
    };
    let result = apply_watermark(&source, options, &resources).map_err(|e| e.to_string())?;
    let png = encode_png(&result, &PngOptions::default()).map_err(|e| e.to_string())?;
    Ok(png.bytes.unwrap_or_default())
}

/// Runs `run` over every input and writes `<folder>/<template>.<ext>`; returns the written paths. The first failure
/// stops the batch with its reason.
pub fn run_batch(
    files: &dyn RemoverFiles,
    run: &Run,
    inputs: &[String],
    folder: &str,
    template: &str,
) -> Result<Vec<String>, String> {
    let extension = extension_of(run);
    let mut written = Vec::new();
    // Each input is read, processed and written in list order
    for input in inputs {
        let bytes = read(files, input)?;
        // Each input is decoded and run through its tool or the batch kind
        let out = match run {
            Run::Tool(request) => {
                let output = run_image_tool(request, &[bytes.as_slice()]).map_err(|e| e.to_string())?;
                output
                    .files
                    .into_iter()
                    .next()
                    .map(|f| f.bytes)
                    .unwrap_or_default()
            }
            Run::Watermark { options, image } => watermarked(files, &bytes, options, image.as_deref())?,
        };
        let path = batch_output_path(folder, template, input, extension);
        files.write(&path, &out)?;
        written.push(path);
    }
    Ok(written)
}

/// Combines all inputs, in order, into one PNG.
pub fn run_combine(
    files: &dyn RemoverFiles,
    options: &CombinerOptions,
    inputs: &[String],
) -> Result<Vec<u8>, String> {
    let mut all = Vec::new();
    // Every picture is read before the run
    for input in inputs {
        all.push(read(files, input)?);
    }
    let refs: Vec<&[u8]> = all.iter().map(Vec::as_slice).collect();
    let output = run_image_tool(&ImageToolRequest::Combine(*options), &refs).map_err(|e| e.to_string())?;
    // Fewer than two pictures give no file
    output
        .files
        .into_iter()
        .next()
        .map(|f| f.bytes)
        .ok_or_else(|| "too few images".to_owned())
}

/// Runs the splitter, comparer or icon converter. `target` is the output folder (split) or the icon file.
pub fn run_single(
    files: &dyn RemoverFiles,
    request: &ImageToolRequest,
    inputs: &[String],
    target: Option<&str>,
) -> Result<Single, String> {
    let mut all = Vec::new();
    // Every picture is read before the run
    for input in inputs {
        all.push(read(files, input)?);
    }
    let refs: Vec<&[u8]> = all.iter().map(Vec::as_slice).collect();
    let output = run_image_tool(request, &refs).map_err(|e| e.to_string())?;
    let mut written = Vec::new();
    // The target names where the files go
    match (request, target) {
        (ImageToolRequest::Split { .. }, Some(folder)) => {
            let source = inputs.first().map_or("", String::as_str);
            let paths = split_output_paths(source, folder, output.files.len());
            // One tile per path
            for (path, file) in paths.iter().zip(&output.files) {
                files.write(path, &file.bytes)?;
                written.push(path.clone());
            }
        }
        (ImageToolRequest::Icon { .. }, Some(path)) => {
            let bytes = output
                .files
                .first()
                .map(|f| f.bytes.as_slice())
                .unwrap_or_default();
            files.write(path, bytes)?;
            written.push(path.to_owned());
        }
        (
            ImageToolRequest::Combine(_)
            | ImageToolRequest::Resize { .. }
            | ImageToolRequest::Convert(_)
            | ImageToolRequest::Thumbnail { .. }
            | ImageToolRequest::Compare
            | ImageToolRequest::Split { .. }
            | ImageToolRequest::Icon { .. },
            _,
        ) => {}
    }
    Ok(Single {
        files: written,
        comparison: output.comparison,
    })
}

/// What a preview job found: the picture to show and, for the comparer, the similarity.
#[derive(Clone, Debug, Default)]
pub struct Preview {
    /// The PNG or source bytes to show.
    pub bytes: Option<Vec<u8>>,
    /// The comparer's similarity in percent.
    pub similarity: Option<f64>,
}

/// The preview of `run` over `inputs`, without writing anything.
pub fn preview(files: &dyn RemoverFiles, run: &Run, inputs: &[String]) -> Result<Preview, String> {
    let mut all = Vec::new();
    // Every picture is read before the run
    for input in inputs {
        all.push(read(files, input)?);
    }
    let refs: Vec<&[u8]> = all.iter().map(Vec::as_slice).collect();
    // A watermark is drawn by the beautify library, the rest by the runner
    match run {
        Run::Watermark { options, image } => {
            let first = refs.first().copied().unwrap_or_default();
            Ok(Preview {
                bytes: Some(watermarked(files, first, options, image.as_deref())?),
                similarity: None,
            })
        }
        Run::Tool(request) => {
            let output = run_image_tool(request, &refs).map_err(|e| e.to_string())?;
            Ok(Preview {
                bytes: output.preview,
                similarity: output.comparison.map(|c| c.similarity_percentage),
            })
        }
    }
}
