//! `cargo xtask orig-check`: the `$ORIG` pin must stay readable and unchanged (card R0-01 step 6).
//!
//! `$ORIG` (the original ShareX source) is not in this branch; it is read from commit `6f1119d1`. This check proves
//! the pinned tree id still matches and that nobody re-added `docs/reseach/shareX_old/` to the working tree.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Commit that holds `$ORIG` (the `$TS` release the plan pins).
const PIN_COMMIT: &str = "6f1119d1";
/// Path of the `$ORIG` tree inside the pinned commit and inside a (forbidden) working tree copy.
const ORIG_PATH: &str = "docs/reseach/shareX_old";

/// What the check found; kept separate from the I/O so the rules are unit-testable.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Findings {
    /// Tree id committed in `xtask/orig-pin.toml`.
    pub(crate) pinned: String,
    /// Tree id git reports for the pinned commit, `None` when the commit is not in this clone.
    pub(crate) actual: Option<String>,
    /// Whether `docs/reseach/shareX_old/` exists in the working tree.
    pub(crate) dir_present: bool,
}

/// Applies the three rules of the card to the findings; `Err` is the message to print.
pub(crate) fn evaluate(findings: &Findings) -> Result<(), String> {
    // Rule 1: a shallow clone without the pinned commit cannot be verified; tell the user how to fix it.
    let Some(actual) = &findings.actual else {
        return Err(format!(
            "commit {PIN_COMMIT} is not in this clone; fetch it with `git fetch origin {PIN_COMMIT}` (or `git fetch --unshallow`)"
        ));
    };
    // Rule 2: the tree id must equal the committed pin.
    if actual != &findings.pinned {
        return Err(format!(
            "{PIN_COMMIT}:{ORIG_PATH} is tree {actual} but xtask/orig-pin.toml pins {}",
            findings.pinned
        ));
    }
    // Rule 3: the original is read from the pin, never re-added to this branch.
    if findings.dir_present {
        return Err(format!(
            "{ORIG_PATH}/ must not exist in this branch; read it with `git show {PIN_COMMIT}:{ORIG_PATH}/<path>`"
        ));
    }
    Ok(())
}

/// Extracts `tree = "<id>"` from the pin file text.
pub(crate) fn parse_pin(text: &str) -> Result<String, String> {
    // Scan line by line: comments and blank lines never match `tree`; the first key wins
    for line in text.lines() {
        // Comments and blank lines are skipped; the first `tree` key wins.
        let line = line.trim();
        // Only a line starting with the `tree` key is relevant
        if let Some(value) = line.strip_prefix("tree") {
            let value = value.trim_start().strip_prefix('=').map(str::trim);
            // The id is quoted TOML; anything else is a malformed pin file.
            if let Some(id) = value
                .and_then(|v| v.strip_prefix('"'))
                .and_then(|v| v.strip_suffix('"'))
            {
                // A quoted value is the tree id
                return Ok(id.to_owned());
            }
            // Anything else after `tree =` is a malformed pin file
            return Err("orig-pin.toml: `tree` must be a quoted string".to_owned());
        }
    }
    Err("orig-pin.toml: missing `tree = \"<id>\"`".to_owned())
}

/// Entry point: `orig-check [--pin <file>] [--root <dir>]` (the overrides exist for the self-tests).
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let mut pin_file = PathBuf::from("xtask/orig-pin.toml");
    let mut root = PathBuf::from(".");
    let mut iter = args.iter();
    // Both options take one value; the loop pulls the value with the option
    while let Some(arg) = iter.next() {
        // Both options take one value; a missing value is a usage error rather than a silent default.
        let value = iter.next().ok_or_else(|| format!("{arg} needs a value"));
        // Known options set their path; anything else is a usage error
        match arg.as_str() {
            "--pin" => pin_file = PathBuf::from(value?),
            "--root" => root = PathBuf::from(value?),
            // Unknown options fail loudly so a typo cannot skip the check
            other => return Err(format!("unknown option {other}")),
        }
    }

    let pin_text = std::fs::read_to_string(&pin_file)
        .map_err(|error| format!("cannot read {}: {error}", pin_file.display()))?;
    let findings = Findings {
        pinned: parse_pin(&pin_text)?,
        actual: pinned_tree_id(&root),
        dir_present: root.join(ORIG_PATH).exists(),
    };
    evaluate(&findings)?;
    println!(
        "xtask orig-check: ok ({PIN_COMMIT}:{ORIG_PATH} = {})",
        findings.pinned
    );
    Ok(())
}

/// Asks git for the tree id of `ORIG_PATH` at the pinned commit; `None` when git cannot resolve it.
fn pinned_tree_id(root: &Path) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", &format!("{PIN_COMMIT}:{ORIG_PATH}")])
        .output()
        .ok()?;
    // A missing commit or path makes git exit non-zero: treat that as "not in this clone".
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIN: &str = "f40d43e760a10967eddce19db2e0e79b0cc0bd23";

    fn findings(actual: Option<&str>, dir_present: bool) -> Findings {
        Findings {
            pinned: PIN.to_owned(),
            actual: actual.map(str::to_owned),
            dir_present,
        }
    }

    #[test]
    fn matching_pin_without_directory_passes() {
        // Happy path: same tree id and the original is absent from the working tree.
        assert_eq!(evaluate(&findings(Some(PIN), false)), Ok(()));
    }

    #[test]
    fn wrong_tree_id_fails() {
        // Boundary: one differing digit is enough to fail.
        let error = evaluate(&findings(Some("f40d43e760a10967eddce19db2e0e79b0cc0bd24"), false)).unwrap_err();
        assert!(error.contains("pins"), "{error}");
    }

    #[test]
    fn reappearing_directory_fails() {
        // The original must never be re-added to the branch.
        let error = evaluate(&findings(Some(PIN), true)).unwrap_err();
        assert!(error.contains("must not exist"), "{error}");
    }

    #[test]
    fn missing_commit_prints_the_fetch_command() {
        // Shallow clone: the message must contain the command to run.
        let error = evaluate(&findings(None, false)).unwrap_err();
        assert!(error.contains("git fetch"), "{error}");
    }

    #[test]
    fn pin_file_parsing_rejects_malformed_input() {
        // Invalid inputs: empty file, unquoted value; valid: comment lines before the key.
        assert!(parse_pin("").is_err());
        assert!(parse_pin("tree = abc").is_err());
        assert_eq!(parse_pin("# note\ntree = \"abc\"\n"), Ok("abc".to_owned()));
    }
}
