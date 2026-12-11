//! `sharex ocr <image>`: the text of a picture.
//!
//! Original: `OCRHelper` and `TaskHelpers.OCRImage`. Ported from: `$TS` `apps/cli/src/commands/ocr.ts`. The service
//! (language check, language packs, the options) is `sx-feature-tools-data`'s `PlatformOcrIo`, the recognition itself
//! is the platform's `OcrEngine`; the language packs live in `<personal>/Tessdata` like the desktop's.

use crate::image::args::{self, Flags, Opt, Stop};
use serde_json::json;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use sx_feature_tools_data::ocr::io::OcrIo;
use sx_feature_tools_data::ocr::real::{NoRegion, PlatformOcrIo};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_tools_data::ocr::{OcrOverrides, OcrRunResult};

/// The usage text of `ocr` (and of every usage error of it).
const USAGE: &str = "Usage:
  sharex ocr <image> [--lang en] [--scale 2] [--single-line] [--json]

The language pack (tessdata_fast, Apache-2.0) is downloaded on first use into <personal folder>/Tessdata.";

/// The options of `ocr` (`--json` is implicit).
const OPTIONS: &[Opt] = &[
    Opt::text("lang", None),
    Opt::text("scale", None),
    Opt::flag("single-line"),
];

/// Runs `sharex ocr ...` and returns the exit code.
pub(crate) fn run(args: &[String], env: crate::Env, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    args::drive(args, USAGE, out, err, |out, err| ocr(args, env, out, err))
}

/// The command: read the picture, recognize it, print the text.
fn ocr(args: &[String], env: crate::Env, out: &mut dyn Write, err: &mut dyn Write) -> Result<i32, Stop> {
    let flags = Flags::parse(args, OPTIONS)?;
    // An image is required
    let Some(file) = flags.positionals.first() else {
        return Err(Stop::usage("`ocr` needs an image file."));
    };
    // The scale factor is 1 to 4 like the window's box; a text that is no number is the same mistake
    let scale = flags
        .number("scale", 2.0)
        .ok()
        .filter(|scale| (1.0..=4.0).contains(scale))
        .ok_or_else(|| Stop::usage("--scale must be a number from 1 to 4."))?;
    let path = args::resolve(file);
    // A missing file is exit 3
    if !args::exists(&NativeFileSystem, &path) {
        return Err(Stop::not_found(format!("The file {file} could not be found.")));
    }
    let language = flags.text("lang").unwrap_or("en").to_owned();
    // The packs are kept where the desktop keeps them
    let platform =
        crate::platform(env).map_err(|e| Stop::failed(format!("The platform failed to start: {e}")))?;
    let tessdata = crate::personal_folder(env, platform.paths.as_ref()).join("Tessdata");
    let io = PlatformOcrIo::new(
        &platform,
        &tessdata.to_string_lossy(),
        Arc::new(NoRegion),
        Box::new(|_message| {}),
    );
    // The picture goes to the engine as PNG
    let bytes = platform
        .fs
        .read(Path::new(&path))
        .map_err(|e| Stop::failed(format!("{file}: {e}")))?;
    let png = io
        .to_png(&bytes)
        .ok_or_else(|| Stop::failed("The image could not be read."))?;
    let overrides = OcrOverrides {
        language: Some(language.clone()),
        scale_factor: Some(scale),
        single_line: Some(flags.on("single-line")),
    };
    // The download of a language pack reports its progress on standard error
    let mut progress = |received: u64, total: u64| {
        let percent = (received as f64 / total.max(1) as f64 * 100.0).round();
        // A closed pipe is not a failure of the command
        let _ = write!(err, "Downloading the language pack: {percent}%\r");
    };
    // An unknown language, a failed download or an engine failure ends the command
    let text = match io.recognize(&png, &overrides, &mut progress) {
        OcrRunResult::Text(text) => text,
        OcrRunResult::Failed { message } => return Err(Stop::failed(message)),
    };
    // JSON carries the text and language; text prints just the text
    if flags.json {
        args::print_json(out, &json!({ "file": file, "language": language, "text": text }));
    } else {
        // A closed pipe is not a failure of the command
        let _ = writeln!(out, "{text}");
    }
    Ok(crate::EXIT_OK)
}
