//! `sharex effects apply <preset.sxie> <input> <output>`: an image effect preset package over a picture.
//!
//! Original: `ImageEffectPackager` and `ImageEffectPreset.ApplyEffects`. Ported from: `$TS`
//! `apps/cli/src/commands/effects.ts`. The package, its preset and its asset reader are `sx-effects`; the pictures the
//! effects draw (watermarks, particles) come from the package, nothing outside it is read.

use crate::image::args::{self, Flags, Stop};
use serde_json::json;
use std::ffi::OsStr;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use sx_codecs::decode_image;
use sx_effects::{
    EffectContext, EffectError, PackageAssetReader, apply_preset, effect_catalog, import_preset_package,
};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_tools_image::{ConverterFormat, ConverterOptions, encode_converted};

/// The usage text of `effects` (and of every usage error of it).
const USAGE: &str = "Usage:
  sharex effects apply <preset.sxie> <input> <output> [--json]

The output format follows the extension of <output> (png, jpg, bmp, webp, gif).";

/// Runs `sharex effects ...` and returns the exit code.
pub(crate) fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    args::drive(args, USAGE, out, err, |out, _err| apply(args, out))
}

/// The format a picture is written in, from the extension of its file name; anything unknown is a PNG.
fn format_of(output: &str) -> ConverterFormat {
    let extension = Path::new(output)
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_lowercase);
    // One format per extension, jpg is jpeg
    match extension.as_deref() {
        Some("jpg" | "jpeg") => ConverterFormat::Jpeg,
        Some("bmp") => ConverterFormat::Bmp,
        Some("gif") => ConverterFormat::Gif,
        Some("webp") => ConverterFormat::Webp,
        Some(_) | None => ConverterFormat::Png,
    }
}

/// Why a package could not be used, as the command says it.
fn package_stop(error: EffectError) -> Stop {
    // A damaged or oversized package is refused with its reason; one without effects has nothing to apply
    match error {
        EffectError::NoEffects => Stop::failed("The package contains no image effects."),
        EffectError::Package(refused) => Stop::failed(refused.to_string()),
        EffectError::DuplicateId(_)
        | EffectError::EnumDefaultMissing { .. }
        | EffectError::Apply(_)
        | EffectError::Raster(_)
        | EffectError::PackageConfig(_) => Stop::failed("The preset package could not be read."),
    }
}

/// `apply`: the preset of the package over the picture, written in the format of the output extension.
fn apply(args: &[String], out: &mut dyn Write) -> Result<i32, Stop> {
    let fs = NativeFileSystem;
    // The first word is the action, the rest are paths
    let (action, rest) = match args.split_first() {
        Some((action, rest)) => (Some(action.as_str()), rest),
        None => (None, args),
    };
    let flags = Flags::parse(rest, &[])?;
    // `apply` with the three paths is the only form
    let (Some("apply"), [preset, input, output, ..]) = (action, flags.positionals.as_slice()) else {
        return Err(Stop::usage("Use `effects apply <preset.sxie> <input> <output>`."));
    };
    // Both inputs must exist
    for file in [preset, input] {
        // A missing preset or picture is a missing input
        if !args::exists(&fs, &args::resolve(file)) {
            return Err(Stop::not_found(format!("The file {file} could not be found.")));
        }
    }
    // 1. Read the package and its preset (`Name` / `Effects` as ShareX writes them)
    let package = sx_platform::fs::FileSystem::read(&fs, &args::resolve(preset))
        .map_err(|_| Stop::failed("The preset package could not be read."))
        .and_then(|bytes| import_preset_package(&bytes).map_err(package_stop))?;
    // 2. Apply it to the picture; the effects read their pictures from the package
    let picture = sx_platform::fs::FileSystem::read(&fs, &args::resolve(input))
        .map_err(|e| Stop::failed(format!("{input}: {e}")))?;
    let source = decode_image(&picture, true).map_err(|_| Stop::failed("The image could not be decoded"))?;
    let context =
        EffectContext::new(false).with_assets(Arc::new(PackageAssetReader::with_codecs(package.assets)));
    let applied = apply_preset(effect_catalog(), &package.preset, &source, &context)
        .map_err(|_| Stop::failed("The effects could not be applied to this picture."))?;
    // 3. Encode by the output extension and write
    let options = ConverterOptions {
        format: format_of(output),
        ..ConverterOptions::default()
    };
    let encoded = encode_converted(&applied.image, &options).map_err(|e| Stop::failed(e.to_string()))?;
    args::write_output(&fs, &args::resolve(output), &encoded)?;
    // JSON reports the files and the preset; text says it in words
    if flags.json {
        args::print_json(
            out,
            &json!({
                "preset": package.preset.name,
                "input": input,
                "output": output,
                "bytes": encoded.len(),
            }),
        );
    } else {
        // A closed pipe is not a failure of the command
        let _ = writeln!(out, "Applied \"{}\" and saved {output}", package.preset.name);
    }
    Ok(crate::EXIT_OK)
}
