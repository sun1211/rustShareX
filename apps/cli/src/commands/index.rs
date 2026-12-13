//! `sharex index <folder> [--format html|txt|xml|json]` (F-T-08): a listing of a folder, written to a file or standard
//! output.
//!
//! Ported from: `$TS` `apps/cli/src/commands/index-folder.ts`. The scanner and the renderers are the directory
//! indexer's own (`sx_tools_data::indexer`), the folder lister its platform source.

use crate::EXIT_OK;
use crate::usage::{CliError, CliResult, Flag, parse, print_json, print_line, resolve};
use serde_json::json;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use sx_feature_tools_data::data_tools::real::FsIndexerSource;
use sx_platform::fs::FileSystem;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::time::{Clock, SystemClock};
use sx_tools_data::indexer::{
    IndexerOutput, IndexerSettings, RenderOptions, indexer_file_extension, render_index, scan_folder,
};

/// The usage of `index`.
pub(crate) const USAGE: &str = "Usage: sharex index <folder> [--format html|txt|xml|json] [--depth N] [--hidden] [--folders-only] [--no-sizes] [--no-footer] [--output <file>] [--json]\n\n--depth 0 is unlimited. Without --output the listing goes to standard output.";

/// The flags of `index`.
const FLAGS: [Flag; 7] = [
    Flag::value("format", Some('f')),
    Flag::value("depth", None),
    Flag::switch("hidden"),
    Flag::switch("folders-only"),
    Flag::switch("no-sizes"),
    Flag::switch("no-footer"),
    Flag::value("output", Some('o')),
];

/// The output format of a `--format` word (`$TS` `FORMATS`).
fn output_format(word: &str) -> Option<IndexerOutput> {
    // The four formats, `text` being another name of `txt`
    match word {
        "html" => Some(IndexerOutput::Html),
        "txt" | "text" => Some(IndexerOutput::Txt),
        "xml" => Some(IndexerOutput::Xml),
        "json" => Some(IndexerOutput::Json),
        _ => None,
    }
}

/// Runs `sharex index`.
pub(crate) fn run(args: &[String], out: &mut dyn Write) -> CliResult {
    let flags = parse(args, &FLAGS)?;
    // The folder is required
    let Some(folder) = flags.positionals.first() else {
        return Err(CliError::usage("A folder is required."));
    };
    // Only the four output formats exist
    let Some(output) = output_format(&flags.value("format").unwrap_or("html").to_lowercase()) else {
        return Err(CliError::usage("Unknown --format. Use html, txt, xml or json."));
    };
    // The depth is a whole number of levels; 0 is unlimited
    let defaults = IndexerSettings::default();
    // No `--depth` keeps the default (unlimited)
    let depth = match flags.value("depth") {
        Some(text) => text
            .trim()
            .parse::<u32>()
            .map_err(|_| CliError::usage("--depth must be a whole number (0 is unlimited)."))?,
        None => defaults.max_depth_level,
    };
    let fs: Arc<dyn FileSystem> = Arc::new(NativeFileSystem);
    // The folder is resolved once ($TS `context.resolve`): a trailing separator or a `..` never reaches the root name
    let resolved = resolve(folder).to_string_lossy().into_owned();
    // The folder must exist
    if !fs.stat(Path::new(&resolved)).is_ok_and(|stat| stat.is_dir) {
        return Err(CliError::not_found(format!("Folder not found: {folder}")));
    }
    // Hidden entries stay out unless asked for; the other switches turn a default off
    let settings = IndexerSettings {
        output: output.clone(),
        max_depth_level: depth,
        skip_hidden_folders: !flags.has("hidden"),
        skip_hidden_files: !flags.has("hidden"),
        skip_files: flags.has("folders-only"),
        show_size_info: !flags.has("no-sizes"),
        add_footer: !flags.has("no-footer"),
        ..defaults
    };
    let options = RenderOptions {
        now: i64::try_from(SystemClock.now_ms()).unwrap_or(0),
        input_path: Some(resolved.clone()),
        separator: Some(std::path::MAIN_SEPARATOR),
        // The command line writes plain line feeds, not the original's CRLF
        new_line: Some("\n".to_owned()),
        ..RenderOptions::default()
    };
    let root = scan_folder(&FsIndexerSource::new(Arc::clone(&fs)), &resolved, &settings);
    let text = render_index(&root, &settings, &options);
    // Without --output the listing goes to standard output
    let Some(target) = flags.value("output") else {
        let _ = out.write_all(text.as_bytes());
        // The listing ends with a line break
        if !text.ends_with('\n') {
            let _ = out.write_all(b"\n");
        }
        // The listing is on standard output: nothing was written to a file
        return Ok(EXIT_OK);
    };
    // The file is written where the resolved `--output` points ($TS `context.resolve(target)`)
    fs.write_atomic(&resolve(target), text.as_bytes(), false)
        .map_err(|e| CliError::failed(e.to_string()))?;
    // JSON reports the file written; text confirms it
    if flags.json() {
        let extension = indexer_file_extension(&output);
        print_json(
            out,
            &json!({ "output": target, "extension": extension, "bytes": text.len() }),
        );
    } else {
        print_line(out, &format!("Saved {target}"));
    }
    Ok(EXIT_OK)
}
