//! `sharex hash <file> [--algorithm ...] [--compare <hash|file>]` (F-T-05): the checksum of a file; with `--compare`,
//! whether it matches a hash text or another file, and exit code 1 when it does not.
//!
//! Ported from: `$TS` `apps/cli/src/commands/hash.ts`. The streaming hasher is the hash checker's own
//! (`sx_tools_data::hash`), the file reader its disk source.

use crate::usage::{CliError, CliResult, Flag, parse, print_json, print_line};
use crate::{EXIT_FAILED, EXIT_OK};
use serde_json::json;
use std::io::Write;
use sx_feature_tools_data::data_tools::real::DiskHashFiles;
use sx_platform::fs::FileSystem;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::time::{Clock, SystemClock};
use sx_tools_data::hash::{HASH_ALGORITHMS, HashType, StopFlag, try_check_file_hash};

/// The usage of `hash`.
pub(crate) const USAGE: &str = "Usage: sharex hash <file> [--algorithm crc32|md5|sha1|sha256|sha384|sha512] [--compare <hash|file>] [--json]\n\nThe default algorithm is sha256. Exit code 1 when --compare does not match.";

/// The flags of `hash`.
const FLAGS: [Flag; 2] = [
    Flag::value("algorithm", Some('a')),
    Flag::value("compare", Some('c')),
];

/// The names `--algorithm` accepts, each with its algorithm (`$TS` `ALGORITHM_NAMES`).
const ALGORITHM_NAMES: [(&str, HashType); 6] = [
    ("crc32", HashType::Crc32),
    ("md5", HashType::Md5),
    ("sha1", HashType::Sha1),
    ("sha256", HashType::Sha256),
    ("sha384", HashType::Sha384),
    ("sha512", HashType::Sha512),
];

/// The upper-case hash of the file at `path`; a missing file is exit code 3, a failed read exit code 1.
fn hash_of(path: &str, algorithm: HashType) -> Result<String, CliError> {
    let clock = SystemClock;
    let now = move || clock.now_ms();
    // The progress is not shown; the check is never stopped
    let hash = try_check_file_hash(
        &DiskHashFiles,
        &now,
        path,
        algorithm,
        &mut |_| {},
        &StopFlag::new(),
    );
    // Each outcome of the read has its own exit code
    match hash {
        Ok(Some(hash)) => Ok(hash.to_uppercase()),
        // A missing file has no hash
        Ok(None) => Err(CliError::not_found(format!("File not found: {path}"))),
        // The file exists but could not be read
        Err(message) => Err(CliError::failed(message)),
    }
}

/// Runs `sharex hash`.
pub(crate) fn run(args: &[String], out: &mut dyn Write) -> CliResult {
    let flags = parse(args, &FLAGS)?;
    // The file is required
    let Some(file) = flags.positionals.first() else {
        return Err(CliError::usage("A file is required."));
    };
    let name = flags.value("algorithm").unwrap_or("sha256").to_lowercase();
    // Only the six algorithms of the hash checker exist
    let Some((_, algorithm)) = ALGORITHM_NAMES.iter().find(|(known, _)| *known == name) else {
        let names: Vec<&str> = ALGORITHM_NAMES.iter().map(|(known, _)| *known).collect();
        return Err(CliError::usage(format!(
            "Unknown algorithm \"{name}\". Use {}.",
            names.join(", ")
        )));
    };
    let hash = hash_of(file, *algorithm)?;
    // --compare takes another file when one exists by that name, else a hash text
    let matched = match flags.value("compare") {
        Some(other) => {
            // An existing file is hashed with the same algorithm; anything else is the hash text itself
            let target = if NativeFileSystem.stat(std::path::Path::new(other)).is_ok() {
                hash_of(other, *algorithm)?
            } else {
                other.trim().to_uppercase()
            };
            Some(hash == target)
        }
        None => None,
    };
    // The window's display name of the algorithm ("SHA-256"), the typed name when it has none
    let display = HASH_ALGORITHMS
        .iter()
        .find(|(kind, _)| kind == algorithm)
        .map_or(name.as_str(), |(_, display)| *display);
    // JSON carries everything; text prints the hash and the verdict
    if flags.json() {
        let mut doc = json!({ "file": file, "algorithm": display, "hash": hash });
        // The verdict is there only when something was compared
        if let (Some(verdict), Some(map)) = (matched, doc.as_object_mut()) {
            map.insert("match".to_owned(), json!(verdict));
        }
        print_json(out, &doc);
    } else {
        print_line(out, &hash);
        // The verdict line follows the hash
        if let Some(verdict) = matched {
            // The wording of the original's verdicts
            let line = if verdict {
                "The hashes match."
            } else {
                "The hashes are different."
            };
            print_line(out, line);
        }
    }
    // A difference is a failure, so a script can test it
    Ok(if matched == Some(false) {
        EXIT_FAILED
    } else {
        EXIT_OK
    })
}
