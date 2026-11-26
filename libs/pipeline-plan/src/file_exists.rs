//! What to do when the save target exists (`$ORIG TaskHelpers.HandleExistsFile` and `FileExistWindow`, flow 06 §10).

use sx_contracts::flags::FileExistAction;

/// Path operations the planner needs, supplied by the caller so the plan stays free of OS path rules.
pub trait PathParts {
    /// Joins a directory and a name.
    fn join(&self, dir: &str, name: &str) -> String;
    /// The directory of a path.
    fn dirname(&self, path: &str) -> String;
    /// The file name of a path.
    fn basename(&self, path: &str) -> String;
}

/// The user's answer in the file-exists window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileExistsDecision {
    /// Replace the file.
    Overwrite,
    /// Use a free name.
    Unique,
    /// Save under this path.
    Rename(String),
    /// Skip the save.
    Cancel,
}

/// What the save step does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileExistsOutcome {
    /// Write to this path.
    Write(String),
    /// Skip the save; the pipeline continues.
    Skip,
}

/// `a.png` becomes `a (2).png`; a name that already ends in ` (n)` continues from `n`.
#[must_use]
pub fn unique_file_name(file_name: &str, exists: &dyn Fn(&str) -> bool) -> String {
    // A free name is unchanged
    if !exists(file_name) {
        return file_name.to_string();
    }
    // Split stem and extension; a leading dot belongs to the stem
    let (stem, ext) = match file_name.rfind('.') {
        Some(dot) if dot > 0 => (&file_name[..dot], &file_name[dot..]),
        _ => (file_name, ""),
    };
    // "a (3)" continues counting from 3 instead of becoming "a (3) (2)"
    let (base, mut n) = split_counter(stem);
    // Count up until a free name is found
    loop {
        n += 1;
        let candidate = format!("{base} ({n}){ext}");
        // The first unused candidate wins
        if !exists(&candidate) {
            return candidate;
        }
    }
}

/// Splits a trailing ` (n)` off a stem: the base and the counter (1 when there is none).
fn split_counter(stem: &str) -> (&str, u64) {
    // The counter needs a non-empty base before it and a closing parenthesis
    let Some(open) = stem.rfind(" (") else {
        return (stem, 1);
    };
    let inner = &stem[open + 2..];
    // Only "(digits)" at the very end counts
    match inner.strip_suffix(')') {
        Some(digits) if open > 0 && !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) => {
            (&stem[..open], digits.parse().unwrap_or(1))
        }
        _ => (stem, 1),
    }
}

/// Resolves an existing target; `ask` is the interactive window and runs for the `Ask` action only.
pub fn resolve_existing_file(
    action: FileExistAction,
    path: &str,
    exists: &dyn Fn(&str) -> bool,
    ask: &mut dyn FnMut(&str) -> FileExistsDecision,
    parts: &dyn PathParts,
) -> FileExistsOutcome {
    // The unique path next to the original, checked against the real folder
    let unique = || {
        let dir = parts.dirname(path);
        let name = unique_file_name(&parts.basename(path), &|candidate| {
            exists(&parts.join(&dir, candidate))
        });
        parts.join(&dir, &name)
    };
    // Each configured action decides the target
    match action {
        FileExistAction::Ask => match ask(&unique()) {
            FileExistsDecision::Overwrite => FileExistsOutcome::Write(path.to_string()),
            FileExistsDecision::Unique => FileExistsOutcome::Write(unique()),
            FileExistsDecision::Rename(renamed) => FileExistsOutcome::Write(renamed),
            FileExistsDecision::Cancel => FileExistsOutcome::Skip,
        },
        FileExistAction::UniqueName => FileExistsOutcome::Write(unique()),
        FileExistAction::Cancel => FileExistsOutcome::Skip,
        FileExistAction::Overwrite => FileExistsOutcome::Write(path.to_string()),
    }
}
