//! `sharex qr encode <text|-> [--output file] [--size N]` and `sharex qr decode <image|->` (F-T-02): make a QR code
//! picture or read the codes in one.
//!
//! Ported from: `$TS` `apps/cli/src/commands/qr.ts`. The encoder and the scanner are the QR tool's own
//! (`sx_tools_data::qr`), the picture formats the codecs'.

use crate::usage::{CliError, CliResult, Flag, parse, print_json, print_line, read_input};
use crate::{EXIT_FAILED, EXIT_OK};
use serde_json::json;
use std::io::Write;
use std::path::Path;
use sx_codecs::{BmpBitDepth, JpegOptions, PngOptions, decode_image, encode_bmp, encode_jpeg, encode_png};
use sx_platform::fs::FileSystem;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_raster::RgbaImage;
use sx_tools_data::qr::{
    MAX_QR_CONTENT_BYTES, QrScanOptions, check_qr_content, generate_qr_code, generate_qr_svg, scan_qr_codes,
};
use sx_tools_data::ruler::PixelImage;

/// The usage of `qr`.
pub(crate) const USAGE: &str = "Usage:\n  sharex qr encode <text|-> [--output <file.png|jpg|bmp|svg>] [--size N] [--json]\n  sharex qr decode <image|-> [--json]\n\nencode without --output prints the SVG. decode prints one line per code (exit code 1 when none is found).";

/// The flags of `qr`.
const FLAGS: [Flag; 2] = [Flag::value("output", Some('o')), Flag::value("size", None)];

/// The side of the picture when `--size` is not given (`$TS` default).
const DEFAULT_SIZE: i32 = 256;

/// The scanner's picture of a decoded image.
fn to_pixels(image: &RgbaImage) -> Option<PixelImage> {
    Some(PixelImage {
        width: i32::try_from(image.width()).ok()?,
        height: i32::try_from(image.height()).ok()?,
        data: image.data().to_vec(),
    })
}

/// The encoders' picture of a generated code.
fn to_image(pixels: PixelImage) -> Option<RgbaImage> {
    RgbaImage::new(
        u32::try_from(pixels.width).ok()?,
        u32::try_from(pixels.height).ok()?,
        pixels.data,
    )
    .ok()
}

/// `qr decode`: prints the codes of a picture, exit code 1 when there is none.
fn decode(input: &str, json: bool, out: &mut dyn Write) -> CliResult {
    let bytes = read_input(&NativeFileSystem, input)?;
    // A file that is not a picture
    let Ok(image) = decode_image(&bytes, true) else {
        return Err(CliError::failed("The file is not an image that can be read."));
    };
    let codes = to_pixels(&image)
        .and_then(|pixels| scan_qr_codes(&pixels, &QrScanOptions::default()))
        .unwrap_or_default();
    // JSON lists the codes; text prints one per line
    if json {
        print_json(out, &json!({ "codes": codes }));
    } else {
        // One line per code
        for code in &codes {
            print_line(out, code);
        }
    }
    // No code at all is a failure, so a script can test it
    Ok(if codes.is_empty() { EXIT_FAILED } else { EXIT_OK })
}

/// The file bytes of the code for `text` by the extension of `output`.
fn encoded_bytes(text: &str, size: i32, output: &str) -> Result<Vec<u8>, CliError> {
    // The text after the last dot, lower case, decides the format
    let extension = output.rsplit('.').next().unwrap_or_default().to_lowercase();
    // SVG is drawn from the module matrix, the others from the pixel picture
    if extension == "svg" {
        return Ok(generate_qr_svg(text, size).unwrap_or_default().into_bytes());
    }
    // The encoder may refuse the content
    let Some(image) = generate_qr_code(text, size).and_then(to_image) else {
        return Err(CliError::failed(
            "Unable to generate a QR code from this content.",
        ));
    };
    // JPEG at full quality, BMP at the original's default depth, anything else PNG at level 6
    let bytes = match extension.as_str() {
        "jpg" | "jpeg" => encode_jpeg(
            &image,
            &JpegOptions {
                quality: 100,
                ..JpegOptions::default()
            },
        ),
        "bmp" => encode_bmp(&image, BmpBitDepth::default()),
        _ => encode_png(&image, &PngOptions::default())
            .ok()
            .and_then(|result| result.bytes)
            .unwrap_or_default(),
    };
    Ok(bytes)
}

/// `qr encode`: the SVG on standard output, or the picture in a file.
fn encode(input: &str, flags: &crate::usage::Args, out: &mut dyn Write) -> CliResult {
    // `-` reads the text from standard input
    let text = if input == "-" {
        String::from_utf8_lossy(&read_input(&NativeFileSystem, "-")?).into_owned()
    } else {
        input.to_owned()
    };
    // Empty or oversized content has no code
    if !check_qr_content(Some(&text)) {
        return Err(CliError::failed(if text.is_empty() {
            "There is nothing to encode.".to_owned()
        } else {
            format!("The content is too large for a QR code (at most {MAX_QR_CONTENT_BYTES} bytes).")
        }));
    }
    // The side in pixels must be a whole number above zero
    let size = match flags.value("size") {
        Some(text) => match text.trim().parse::<i32>() {
            Ok(size) if size > 0 => size,
            _ => return Err(CliError::usage("--size must be a whole number above zero.")),
        },
        None => DEFAULT_SIZE,
    };
    // Without --output the SVG goes to standard output
    let Some(output) = flags.value("output") else {
        let _ = write!(out, "{}", generate_qr_svg(&text, size).unwrap_or_default());
        return Ok(EXIT_OK);
    };
    let bytes = encoded_bytes(&text, size, output)?;
    NativeFileSystem
        .write_atomic(Path::new(output), &bytes, false)
        .map_err(|e| CliError::failed(e.to_string()))?;
    // JSON reports the file; text confirms it
    if flags.json() {
        print_json(out, &json!({ "output": output, "bytes": bytes.len() }));
    } else {
        print_line(out, &format!("Saved {output}"));
    }
    Ok(EXIT_OK)
}

/// Runs `sharex qr`.
pub(crate) fn run(args: &[String], out: &mut dyn Write) -> CliResult {
    let (action, rest) = args.split_first().map_or(("", &[][..]), |(a, r)| (a.as_str(), r));
    let flags = parse(rest, &FLAGS)?;
    // An action and an input are required
    let (true, Some(input)) = (matches!(action, "encode" | "decode"), flags.positionals.first()) else {
        return Err(CliError::usage("Use `qr encode <text>` or `qr decode <image>`."));
    };
    // The two actions share the argument parsing and differ in what they do with the input
    if action == "decode" {
        decode(input, flags.json(), out)
    } else {
        encode(input, &flags, out)
    }
}
