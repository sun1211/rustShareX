//! `sharex image <tool>`: combine, split, resize, convert, watermark, thumbnail, compare and icon on files.
//!
//! Original: the process steps of the image tool windows (`ImageCombinerViewModel`, `ImageSplitterViewModel`,
//! `ImageResizerViewModel`, `ImageConverterViewModel`, `ImageWatermarkViewModel`, `ImageThumbnailerViewModel`,
//! `ImageComparerViewModel`, `IconConverterViewModel`). Ported from: `$TS` `apps/cli/src/commands/image.ts`.
//! The tools are `sx-tools-image` (`run_image_tool`) and the watermark is `sx-beautify`; this file only parses the
//! flags, reads the inputs and writes the results.

use crate::usage::{Args, CliError, CliResult, Flag, parse, print_json, read_input, resolve, write_output};
use serde_json::json;
use std::io::Write;
use sx_beautify::{WatermarkOptions, WatermarkPosition, WatermarkResources, WatermarkType, apply_watermark};
use sx_codecs::{ICON_SIZES, IconBitDepth, PngOptions, decode_image, encode_png};
use sx_platform::fs::FileSystem;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_raster::Typeface;
use sx_tools_image::{
    CombinerAlignment, CombinerOptions, CombinerOrientation, ConverterFormat, ConverterOptions,
    ImageToolOutput, ImageToolRequest, ResizeFormat, ResizeMode, ToolError, ToolFile, is_identical,
    run_image_tool, split_output_paths,
};

/// The usage text of `image` (and of every usage error of it).
pub(crate) const USAGE: &str = "Usage: sharex image <tool> [options] [--json]

  combine <images...> -o <out.png> [--horizontal] [--align start|center|end] [--space N] [--wrap N] [--fill]
  split <image> [--rows N] [--columns N] [--output-dir <dir>]
  resize <image> -o <out> [--width N] [--height N] [--mode fill|fit|stretch] [--format png|jpeg] [--quality N]
  convert <image> -o <out> [--format png|jpeg|webp|gif|bmp] [--quality N] [--lossless]
  watermark <image> -o <out.png> [--text \"...\"|--image <file>] [--position bottom-right|...] [--margin N] [--opacity N] [--rotation N] [--size N]
  thumbnail <image> -o <out.jpg> [--width N] [--height N] [--quality N]
  compare <image1> <image2> [--diff <out.png>]      (exit code 1 when the images differ)
  icon <image> -o <out.ico> [--sizes 16,32,48,256] [--bits 8|32]";

/// The options of `image` (`$TS` `parseFlags(rest, {...})`; `--json` is implicit).
const OPTIONS: &[Flag] = &[
    Flag::value("output", Some('o')),
    Flag::value("output-dir", None),
    Flag::value("width", None),
    Flag::value("height", None),
    Flag::value("mode", None),
    Flag::value("format", Some('f')),
    Flag::value("quality", None),
    Flag::switch("lossless"),
    Flag::switch("horizontal"),
    Flag::value("align", None),
    Flag::value("space", None),
    Flag::value("wrap", None),
    Flag::switch("fill"),
    Flag::value("rows", None),
    Flag::value("columns", None),
    Flag::value("text", None),
    Flag::value("image", None),
    Flag::value("position", None),
    Flag::value("margin", None),
    Flag::value("opacity", None),
    Flag::value("rotation", None),
    Flag::value("size", None),
    Flag::value("diff", None),
    Flag::value("sizes", None),
    Flag::value("bits", None),
];

/// The nine watermark positions as the command line names them.
const POSITION_NAMES: &str = "top-left, top-center, top-right, middle-left, center, middle-right, bottom-left, \
                              bottom-center, bottom-right";

/// Runs `sharex image ...`: one tool per name, each on the inputs named after it.
pub(crate) fn run(args: &[String], out: &mut dyn Write) -> CliResult {
    let fs = NativeFileSystem;
    // The first word names the tool, the rest are options and inputs
    let (tool, rest) = match args.split_first() {
        Some((tool, rest)) => (Some(tool.as_str()), rest),
        None => (None, args),
    };
    let flags = parse(rest, OPTIONS)?;
    // The tool name and at least one input are required
    let Some(tool) = tool.filter(|_| !flags.positionals.is_empty()) else {
        return Err(CliError::usage("Name a tool and give it at least one image."));
    };
    // One branch per tool
    match tool {
        "combine" => combine(&fs, &flags, out),
        "split" => split(&fs, &flags, out),
        "resize" => resize(&fs, &flags, out),
        "convert" => convert(&fs, &flags, out),
        "watermark" => watermark(&fs, &flags, out),
        "thumbnail" => thumbnail(&fs, &flags, out),
        "compare" => compare(&fs, &flags, out),
        "icon" => icon(&fs, &flags, out),
        other => Err(CliError::usage(format!("Unknown image tool \"{other}\"."))),
    }
}

/// The failure of a picture that cannot be read, naming its position counted from 1 (`$TS` `ImageToolInputError`).
fn unreadable(index: usize) -> CliError {
    CliError::failed(format!("Unable to load image {}", index.saturating_add(1)))
}

/// A tool error as the command reports it.
fn tool_stop(error: ToolError) -> CliError {
    // The picture that cannot be read names itself
    if let ToolError::Input { index } = &error {
        return unreadable(*index);
    }
    CliError::failed(error.to_string())
}

/// A number option as a whole number of pixels (the tools take integers).
fn whole(value: f64) -> i64 {
    // Truncation toward zero, like the integer sizes of the original
    value.trunc() as i64
}

/// The `--output` path, which the tools that write one file need.
fn needs_output(flags: &Args) -> Result<&str, CliError> {
    // These tools write one file, so they need to know where
    flags
        .value("output")
        .ok_or_else(|| CliError::usage("--output is required."))
}

/// Every positional input, read in order (`-` is standard input).
fn read_all(fs: &dyn FileSystem, flags: &Args) -> Result<Vec<Vec<u8>>, CliError> {
    flags
        .positionals
        .iter()
        .map(|input| read_input(fs, input))
        .collect()
}

/// Runs one tool over the encoded inputs.
fn run_tool(request: &ImageToolRequest, inputs: &[Vec<u8>]) -> Result<ImageToolOutput, CliError> {
    let refs: Vec<&[u8]> = inputs.iter().map(Vec::as_slice).collect();
    run_image_tool(request, &refs).map_err(tool_stop)
}

/// The first file a tool produced.
fn first_file(output: &ImageToolOutput) -> Result<&ToolFile, CliError> {
    output
        .files
        .first()
        .ok_or_else(|| CliError::failed("The tool produced no file."))
}

/// Writes the first file of a one-file tool to `--output` and reports it with `extra` members.
fn save_first(
    fs: &dyn FileSystem,
    flags: &Args,
    out: &mut dyn Write,
    output: &ImageToolOutput,
    extra: serde_json::Value,
) -> CliResult {
    let target = needs_output(flags)?;
    write_output(fs, &resolve(target), &first_file(output)?.bytes)?;
    // The result object names the output, plus what the tool adds
    let mut value = json!({ "output": target });
    // Merge the tool's own members into the result object
    if let (Some(base), Some(more)) = (value.as_object_mut(), extra.as_object()) {
        base.extend(more.clone());
    }
    report(out, flags, &value)
}

/// What a tool prints: the result object under `--json`, else the file or the number of files saved.
fn report(out: &mut dyn Write, flags: &Args, value: &serde_json::Value) -> CliResult {
    // JSON prints the result object
    if flags.json() {
        print_json(out, value);
    } else {
        // Text names what was written
        let line = match value.get("output").and_then(serde_json::Value::as_str) {
            Some(output) => format!("Saved {output}"),
            None => format!(
                "Saved {} files",
                value
                    .get("files")
                    .and_then(serde_json::Value::as_array)
                    .map_or(0, Vec::len)
            ),
        };
        // A closed pipe is not a failure of the command
        let _ = writeln!(out, "{line}");
    }
    Ok(crate::EXIT_OK)
}

/// `combine`: the inputs joined into one PNG.
fn combine(fs: &dyn FileSystem, flags: &Args, out: &mut dyn Write) -> CliResult {
    // Only start, center and end align
    let alignment = match flags.value("align").unwrap_or("start") {
        "start" => CombinerAlignment::LeftOrTop,
        "center" => CombinerAlignment::Center,
        "end" => CombinerAlignment::RightOrBottom,
        // Anything else is a mistake in the command line
        _ => return Err(CliError::usage("--align must be start, center or end.")),
    };
    let options = CombinerOptions {
        // A row with --horizontal, else a column
        orientation: if flags.has("horizontal") {
            CombinerOrientation::Horizontal
        } else {
            CombinerOrientation::Vertical
        },
        alignment,
        space: whole(flags.number("space", 0.0)?),
        wrap_after: whole(flags.number("wrap", 0.0)?),
        // The command line fills the background only when asked (the window defaults to filling)
        auto_fill_background: flags.has("fill"),
    };
    let output = run_tool(&ImageToolRequest::Combine(options), &read_all(fs, flags)?)?;
    // Fewer than two pictures combine into nothing
    if output.files.is_empty() {
        return Err(CliError::usage("Combining needs at least two images."));
    }
    save_first(
        fs,
        flags,
        out,
        &output,
        json!({ "images": flags.positionals.len() }),
    )
}

/// `split`: numbered PNG tiles beside the image, or in `--output-dir`.
fn split(fs: &dyn FileSystem, flags: &Args, out: &mut dyn Write) -> CliResult {
    let request = ImageToolRequest::Split {
        rows: whole(flags.number("rows", 2.0)?),
        columns: whole(flags.number("columns", 2.0)?),
    };
    let output = run_tool(&request, &read_all(fs, flags)?)?;
    let source = resolve(flags.positionals.first().map_or("", String::as_str));
    // The tiles go to --output-dir, else beside the image
    let directory = match flags.value("output-dir") {
        Some(dir) => resolve(dir),
        None => source
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default(),
    };
    // Tiles are named `<stem><n>.png`, numbered from 1 in reading order
    let paths = split_output_paths(
        &source.to_string_lossy(),
        &directory.to_string_lossy(),
        output.files.len(),
    );
    // One file per tile
    for (path, file) in paths.iter().zip(&output.files) {
        write_output(fs, std::path::Path::new(path), &file.bytes)?;
    }
    report(out, flags, &json!({ "files": paths }))
}

/// `resize`: the first picture at the asked size, as PNG or JPEG.
fn resize(fs: &dyn FileSystem, flags: &Args, out: &mut dyn Write) -> CliResult {
    // Only fill, fit and stretch exist (the window's default is fit)
    let mode = match flags.value("mode").unwrap_or("fit").to_lowercase().as_str() {
        "fill" => ResizeMode::Fill,
        "fit" => ResizeMode::Fit,
        "stretch" => ResizeMode::Stretch,
        // Anything else is a mistake in the command line
        _ => return Err(CliError::usage("--mode must be fill, fit or stretch.")),
    };
    // jpeg and jpg ask for a JPEG; any other format name is a PNG
    let format = match flags.value("format").unwrap_or("png").to_lowercase().as_str() {
        "jpeg" | "jpg" => ResizeFormat::Jpeg,
        _ => ResizeFormat::Png,
    };
    let request = ImageToolRequest::Resize {
        width: whole(flags.number("width", 1920.0)?),
        height: whole(flags.number("height", 1080.0)?),
        mode,
        format,
        jpeg_quality: whole(flags.number("quality", 90.0)?),
        // A JPEG is flattened on white
        background: [255, 255, 255, 255],
    };
    let output = run_tool(&request, &read_all(fs, flags)?)?;
    save_first(fs, flags, out, &output, json!({}))
}

/// `convert`: the first picture in another format.
fn convert(fs: &dyn FileSystem, flags: &Args, out: &mut dyn Write) -> CliResult {
    let name = flags.value("format").unwrap_or("png").to_lowercase();
    // Only the five converter formats exist; jpg is jpeg
    let format = match name.as_str() {
        "png" => ConverterFormat::Png,
        "jpeg" | "jpg" => ConverterFormat::Jpeg,
        "webp" => ConverterFormat::Webp,
        "gif" => ConverterFormat::Gif,
        "bmp" => ConverterFormat::Bmp,
        // Anything else is a mistake in the command line
        _ => {
            // The message lists the formats there are
            return Err(CliError::usage(
                "--format must be one of png, jpeg, webp, gif, bmp.",
            ));
        }
    };
    let options = ConverterOptions {
        format,
        quality: whole(flags.number("quality", 90.0)?)
            .max(0)
            .try_into()
            .unwrap_or(100),
        webp_lossless: flags.has("lossless"),
        ..ConverterOptions::default()
    };
    let output = run_tool(&ImageToolRequest::Convert(options), &read_all(fs, flags)?)?;
    // The report names the format in the spelling the command line accepts (`jpg` is `jpeg`)
    let shown = if name == "jpg" { "jpeg" } else { name.as_str() };
    save_first(fs, flags, out, &output, json!({ "format": shown }))
}

/// A watermark position by its command-line name.
fn position_of(name: &str) -> Option<WatermarkPosition> {
    // One name per position
    match name {
        "top-left" => Some(WatermarkPosition::TopLeft),
        "top-center" => Some(WatermarkPosition::TopCenter),
        "top-right" => Some(WatermarkPosition::TopRight),
        "middle-left" => Some(WatermarkPosition::MiddleLeft),
        "center" => Some(WatermarkPosition::Center),
        "middle-right" => Some(WatermarkPosition::MiddleRight),
        "bottom-left" => Some(WatermarkPosition::BottomLeft),
        "bottom-center" => Some(WatermarkPosition::BottomCenter),
        "bottom-right" => Some(WatermarkPosition::BottomRight),
        _ => None,
    }
}

/// `watermark`: a text or an image drawn on the first picture, saved as PNG.
fn watermark(fs: &dyn FileSystem, flags: &Args, out: &mut dyn Write) -> CliResult {
    let mark_file = flags.value("image");
    // Only the nine positions exist
    let position = position_of(flags.value("position").unwrap_or("bottom-right"))
        .ok_or_else(|| CliError::usage(format!("--position must be one of {POSITION_NAMES}.")))?;
    let options = WatermarkOptions {
        // A picture was named: an image watermark, else the text
        kind: if mark_file.is_some() {
            WatermarkType::Image
        } else {
            WatermarkType::Text
        },
        text: flags.value("text").unwrap_or("Watermark").to_owned(),
        position,
        margin: flags.number("margin", 10.0)?,
        opacity: flags.number("opacity", 50.0)?,
        rotation: flags.number("rotation", 0.0)?,
        text_size: flags.number("size", 32.0)?,
        ..WatermarkOptions::default()
    };
    // The watermark picture is read before the inputs, so a missing one is reported first (`$TS` order)
    let mark_bytes = mark_file.map(|path| read_input(fs, path)).transpose()?;
    let inputs = read_all(fs, flags)?;
    // Every input must be a picture, the first is the one that gets the watermark
    let mut pictures = Vec::with_capacity(inputs.len());
    // Decode in order so the first bad input is the one reported
    for (index, bytes) in inputs.iter().enumerate() {
        pictures.push(decode_image(bytes, true).map_err(|_| unreadable(index))?);
    }
    let base = pictures
        .first()
        .ok_or_else(|| CliError::failed("The tool produced no file."))?;
    // A watermark picture that cannot be read draws nothing, like the original's undefined picture
    let mark = mark_bytes.and_then(|bytes| decode_image(&bytes, true).ok());
    let typeface = Typeface::from_system("", false, false);
    let resources = WatermarkResources {
        typeface: typeface.as_ref(),
        watermark_image: mark.as_ref(),
    };
    let marked = apply_watermark(base, &options, &resources).map_err(|e| CliError::failed(e.to_string()))?;
    let png = encode_png(&marked, &PngOptions::default()).map_err(|e| CliError::failed(e.to_string()))?;
    let target = needs_output(flags)?;
    write_output(fs, &resolve(target), &png.bytes.unwrap_or_default())?;
    report(out, flags, &json!({ "output": target }))
}

/// `thumbnail`: a JPEG that covers the asked size.
fn thumbnail(fs: &dyn FileSystem, flags: &Args, out: &mut dyn Write) -> CliResult {
    let request = ImageToolRequest::Thumbnail {
        width: whole(flags.number("width", 150.0)?),
        height: whole(flags.number("height", 150.0)?),
        quality: whole(flags.number("quality", 90.0)?),
    };
    let output = run_tool(&request, &read_all(fs, flags)?)?;
    save_first(fs, flags, out, &output, json!({}))
}

/// `compare`: how alike two pictures are; the exit code is 1 when they differ.
fn compare(fs: &dyn FileSystem, flags: &Args, out: &mut dyn Write) -> CliResult {
    // Two pictures are compared
    if flags.positionals.len() != 2 {
        return Err(CliError::usage("Compare needs exactly two images."));
    }
    let output = run_tool(&ImageToolRequest::Compare, &read_all(fs, flags)?)?;
    // Writing the difference picture is optional
    if let (Some(diff), Some(picture)) = (flags.value("diff"), output.preview.as_deref()) {
        write_output(fs, &resolve(diff), picture)?;
    }
    let comparison = output
        .comparison
        .as_ref()
        .ok_or_else(|| CliError::failed("The pictures could not be compared."))?;
    let similarity = comparison.similarity_percentage;
    // JSON carries the numbers; text prints the percentage
    if flags.json() {
        print_json(
            out,
            &json!({
                "similarity": similarity,
                "matchingPixels": comparison.matching_pixels,
                "totalPixels": comparison.total_pixels,
            }),
        );
    } else {
        // Two decimals, then printed as a number so 100.00 reads 100 (`Number(x.toFixed(2))`)
        let rounded: f64 = format!("{similarity:.2}").parse().unwrap_or(similarity);
        // A closed pipe is not a failure of the command
        let _ = writeln!(out, "Similarity: {rounded}%");
    }
    // Identical pictures succeed, any difference fails
    Ok(if is_identical(similarity) {
        crate::EXIT_OK
    } else {
        crate::EXIT_FAILED
    })
}

/// `icon`: an ICO with one entry per size.
fn icon(fs: &dyn FileSystem, flags: &Args, out: &mut dyn Write) -> CliResult {
    let bits = flags.number("bits", 32.0)?;
    // Only 8 or 32 bits exist
    let bit_depth = if bits == 8.0 {
        Some(IconBitDepth::Indexed8)
    } else if bits == 32.0 {
        Some(IconBitDepth::Bit32)
    } else {
        None
    };
    // Each size must be one of the icon converter's
    let sizes: Option<Vec<u32>> = flags
        .value("sizes")
        .unwrap_or("16,32,48,256")
        .split(',')
        .map(|size| {
            let wanted = size.trim().parse::<f64>().ok()?;
            ICON_SIZES.iter().copied().find(|s| f64::from(*s) == wanted)
        })
        .collect();
    // A size or a depth the icon converter does not have is a mistake in the command line
    let (Some(sizes), Some(bit_depth)) = (sizes, bit_depth) else {
        // The message lists what there is
        return Err(CliError::usage(
            "--sizes takes 16, 32, 48, 64, 128 or 256; --bits takes 8 or 32.",
        ));
    };
    let request = ImageToolRequest::Icon {
        sizes: sizes.clone(),
        bit_depth,
    };
    let output = run_tool(&request, &read_all(fs, flags)?)?;
    save_first(fs, flags, out, &output, json!({ "sizes": sizes }))
}
