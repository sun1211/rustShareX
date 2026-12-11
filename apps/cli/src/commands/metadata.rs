//! `sharex metadata show <file>` and `sharex metadata strip <file>` (F-T-06): the tags of a file, and removing them in
//! place.
//!
//! Ported from: `$TS` `apps/cli/src/commands/metadata.ts`. The reader and the stripper are the metadata viewer's own
//! service over the disk files.

use crate::EXIT_OK;
use crate::usage::{CliError, CliResult, EXIT_NOT_FOUND, parse, print_json, print_line};
use serde_json::json;
use std::io::Write;
use std::sync::Arc;
use sx_feature_tools_data::data_tools::real::DiskMetadataFiles;
use sx_feature_tools_data::metadata::service::{MetadataOutcome, MetadataService, StripResult};
use sx_platform::time::SystemClock;

/// The usage of `metadata`.
pub(crate) const USAGE: &str = "Usage:\n  sharex metadata show <file> [--json]\n  sharex metadata strip <file> [--json]\n\nstrip removes all non-essential metadata from the file itself (it cannot be undone).";

/// The failure of a service message: a missing file is exit code 3, anything else exit code 1.
fn failure(message: String) -> CliError {
    // The service words a missing file as "could not be found"
    let code = if message.contains("could not be found") {
        EXIT_NOT_FOUND
    } else {
        crate::EXIT_FAILED
    };
    CliError::Failed { message, code }
}

/// Runs `sharex metadata`.
pub(crate) fn run(args: &[String], out: &mut dyn Write) -> CliResult {
    let (action, rest) = args.split_first().map_or(("", &[][..]), |(a, r)| (a.as_str(), r));
    let flags = parse(rest, &[])?;
    // An action and a file are required
    let (true, Some(file)) = (matches!(action, "show" | "strip"), flags.positionals.first()) else {
        return Err(CliError::usage(
            "Use `metadata show <file>` or `metadata strip <file>`.",
        ));
    };
    let service = MetadataService::new(Arc::new(DiskMetadataFiles::new(Arc::new(SystemClock))));
    // show prints the rows
    if action == "show" {
        // The service answers with the rows or with the reason it has none
        let read = match service.read(file) {
            MetadataOutcome::Read(read) => read,
            // A missing or damaged file
            MetadataOutcome::Failed(message) => return Err(failure(message)),
        };
        // JSON carries the rows and strippability; text prints tab-separated rows
        if flags.json() {
            let rows: Vec<_> = read
                .rows
                .iter()
                .map(|row| json!({ "group": row.group, "tag": row.tag, "value": row.value }))
                .collect();
            print_json(
                out,
                &json!({ "file": file, "canStrip": read.can_strip, "rows": rows }),
            );
        } else {
            // One line per row
            for row in &read.rows {
                print_line(out, &format!("{}\t{}\t{}", row.group, row.tag, row.value));
            }
        }
        // Showing never changes the file
        return Ok(EXIT_OK);
    }
    // The service answers with whether anything was removed or with the reason it could not
    let removed = match service.strip(file) {
        StripResult::Done { removed } => removed,
        // The format cannot be stripped, or the file is missing
        StripResult::Failed(message) => return Err(failure(message)),
    };
    // JSON reports the result; text says it in words
    if flags.json() {
        print_json(out, &json!({ "file": file, "removed": removed }));
    } else if removed {
        print_line(out, "Metadata removed.");
    } else {
        print_line(out, "There was no metadata to remove.");
    }
    Ok(EXIT_OK)
}
