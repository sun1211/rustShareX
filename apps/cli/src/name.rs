//! `sharex name "<pattern>"` (F-NAME): expands a file name pattern (`%y-%mo-%d`, `%rn`, ...) the way the desktop app
//! names captures.
//!
//! Ported from: `$TS` `apps/cli/src/commands/name.ts`. The evaluator is `sx_name_pattern::parse_name_pattern`; the
//! clock is the platform's, the random source its operating-system entropy.

use crate::current_os;
use crate::usage::{CliError, CliResult, Flag, parse, print_json, print_line};
use serde_json::json;
use std::io::Write;
use sx_contracts::os::Os;
use sx_feature_upload::platform_mega::SystemEntropy;
use sx_name_pattern::{
    BytesRandom, NameParserContext, NameParserType, NamePlatform, name_clock_at, parse_name_pattern,
};
use sx_platform::time::{Clock, Random, SystemClock};

/// The usage of `name`.
pub(crate) const USAGE: &str = "Usage: sharex name \"<pattern>\" [--type default|text|filename|filepath|url] [--width N] [--height N] [--title \"<window title>\"] [--json]\n\nExample: sharex name \"Screenshot %y-%mo-%d %h.%mi.%s\"";

/// The flags of `name`.
const FLAGS: [Flag; 4] = [
    Flag::value("type", None),
    Flag::value("width", None),
    Flag::value("height", None),
    Flag::value("title", None),
];

/// The parser type of a `--type` word (`$TS` `types`).
fn parser_type(word: &str) -> Option<NameParserType> {
    // The five parser types, by their lower-case names
    match word {
        "default" => Some(NameParserType::Default),
        "text" => Some(NameParserType::Text),
        "filename" => Some(NameParserType::FileName),
        "filepath" => Some(NameParserType::FilePath),
        "url" => Some(NameParserType::Url),
        _ => None,
    }
}

/// An image size flag as a whole number; nothing given is 0 (the token renders empty).
fn size_flag(value: Option<&str>, flag: &str) -> Result<i64, CliError> {
    // No flag, no size
    let Some(text) = value else {
        return Ok(0);
    };
    text.trim()
        .parse::<i64>()
        .map_err(|_| CliError::usage(format!("--{flag} must be a whole number.")))
}

/// Runs `sharex name`.
pub(crate) fn run(args: &[String], out: &mut dyn Write) -> CliResult {
    let flags = parse(args, &FLAGS)?;
    // The pattern is required
    let Some(pattern) = flags.positionals.first() else {
        return Err(CliError::usage("A pattern is required."));
    };
    // The default type names a file
    let Some(kind) = parser_type(&flags.value("type").unwrap_or("filename").to_lowercase()) else {
        return Err(CliError::usage(
            "Unknown --type. Use default, text, filename, filepath or url.",
        ));
    };
    // The date and time come from the platform clock in its local offset
    let clock = SystemClock;
    // An instant outside the calendar cannot be written as a name
    let Ok(name_clock) = name_clock_at(
        i64::try_from(clock.now_ms()).unwrap_or(0),
        clock.utc_offset_minutes(),
    ) else {
        // The clock cannot be shown as a date
        return Err(CliError::failed(
            "The clock is outside the supported calendar range.",
        ));
    };
    // The names are cleaned for the file system of this OS
    let platform = match current_os() {
        Os::Windows => NamePlatform::Windows,
        Os::Macos => NamePlatform::Macos,
        Os::Linux => NamePlatform::Linux,
    };
    let context = NameParserContext {
        kind,
        clock: name_clock,
        image_width: size_flag(flags.value("width"), "width")?,
        image_height: size_flag(flags.value("height"), "height")?,
        window_title: flags.value("title").map(str::to_owned),
        platform: Some(platform),
        ..NameParserContext::default()
    };
    // Random tokens draw from the operating system's entropy
    let mut random = BytesRandom::new(|bytes: &mut [u8]| SystemEntropy.fill(bytes));
    let result =
        parse_name_pattern(pattern, &context, &mut random).map_err(|e| CliError::failed(e.to_string()))?;
    // JSON carries the text; plain output is only the text so it can be used in a script
    if flags.json() {
        print_json(out, &json!({ "pattern": pattern, "name": result.text }));
    } else {
        print_line(out, &result.text);
    }
    Ok(crate::EXIT_OK)
}
