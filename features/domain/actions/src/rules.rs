//! Pure rules of the actions feature: input checks, the confirmation text and the default programs.
//!
//! Original: `ExternalProgram.CheckExtension`, `TaskHelpers.AddDefaultExternalPrograms`. Ported from: `$TS
//! packages/core/src/services/actions-service.ts`, `apps/desktop/src/main/{default-actions,program-confirm}.ts`.

use crate::model::{DEFAULT_ARGS, ExternalProgram};
use std::path::{Path, PathBuf};
use sx_contracts::os::Os;

/// The file an action works on, cleaned: surrounding quotes dropped (the original passes the quoted path), blank,
/// NUL-carrying and option-looking paths refused. A path that starts with `-` would be read as an option by the
/// program (`-rf`, `--version`), so it is never passed on; an absolute path never starts with it.
pub fn clean_input(raw: &str) -> Option<String> {
    // Trim, then drop one quote at each end (`"C:\a b.png"`).
    let trimmed = raw.trim();
    let unquoted = trimmed.strip_prefix('"').unwrap_or(trimmed);
    let unquoted = unquoted.strip_suffix('"').unwrap_or(unquoted);
    let path = unquoted.trim();
    // Nothing to work on.
    if path.is_empty() {
        return None;
    }
    // A NUL or newline cannot be part of a real path argument.
    if path.chars().any(|c| c == '\0' || c == '\n' || c == '\r') {
        return None;
    }
    // Option-looking: refused instead of rewritten to `./-x`, so the caller notices.
    if path.starts_with('-') {
        return None;
    }
    Some(path.to_owned())
}

/// What the user must approve before programs are saved: exactly what would run, one line per program.
/// Returns `None` when there is nothing to approve.
pub fn confirm_text(programs: &[ExternalProgram]) -> Option<String> {
    // Nothing to approve needs no question.
    if programs.is_empty() {
        return None;
    }
    // One line per program: its path and arguments, as they would run.
    let lines: Vec<String> = programs
        .iter()
        .map(|p| {
            format!("{} {}", p.path.as_deref().unwrap_or("(no program)"), p.args)
                .trim()
                .to_owned()
        })
        .collect();
    Some(format!(
        "ShareX is about to save an action that runs:\n\n{}\n\nAllow it?",
        lines.join("\n")
    ))
}

/// A known image program: where to look for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefaultSpec {
    /// Display name (the key that stops a second copy being added).
    pub name: &'static str,
    /// Executable names or absolute paths to look for; the first hit wins.
    pub candidates: &'static [&'static str],
}

/// The default programs of an OS (original: the registry lookups of `AddDefaultExternalPrograms`).
pub fn default_specs(os: Os) -> &'static [DefaultSpec] {
    match os {
        Os::Windows => &[
            DefaultSpec {
                name: "Paint",
                candidates: &["mspaint.exe"],
            },
            DefaultSpec {
                name: "Paint.NET",
                candidates: &["PaintDotNet.exe"],
            },
            DefaultSpec {
                name: "Adobe Photoshop",
                candidates: &["Photoshop.exe"],
            },
            DefaultSpec {
                name: "IrfanView",
                candidates: &["i_view32.exe", "i_view64.exe"],
            },
            DefaultSpec {
                name: "XnView",
                candidates: &["xnview.exe"],
            },
        ],
        Os::Macos => &[
            DefaultSpec {
                name: "Preview",
                candidates: &["/System/Applications/Preview.app/Contents/MacOS/Preview"],
            },
            DefaultSpec {
                name: "GIMP",
                candidates: &["/Applications/GIMP.app/Contents/MacOS/gimp"],
            },
        ],
        Os::Linux => &[
            DefaultSpec {
                name: "GIMP",
                candidates: &["gimp"],
            },
            DefaultSpec {
                name: "Pinta",
                candidates: &["pinta"],
            },
            DefaultSpec {
                name: "Krita",
                candidates: &["krita"],
            },
        ],
    }
}

/// Adds the defaults whose program was found and whose name is not in the list yet; existing entries are never
/// touched. Found programs are appended inactive, like the original.
pub fn add_default_actions(
    existing: &[ExternalProgram],
    os: Os,
    mut resolve: impl FnMut(&str) -> Option<String>,
) -> Vec<ExternalProgram> {
    let mut list = existing.to_vec();
    // Each default is looked up once.
    for spec in default_specs(os) {
        // Already in the list by name (the user may have edited it).
        if list.iter().any(|p| p.name == spec.name) {
            continue;
        }
        // The first candidate that exists wins.
        if let Some(found) = spec.candidates.iter().find_map(|c| resolve(c)) {
            list.push(ExternalProgram {
                name: spec.name.to_owned(),
                path: Some(found),
                args: DEFAULT_ARGS.to_owned(),
                ..ExternalProgram::default()
            });
        }
    }
    list
}

/// Whether a candidate is an absolute path (`/x`, `C:\x`, `C:/x`).
fn is_absolute_candidate(candidate: &str) -> bool {
    let bytes = candidate.as_bytes();
    // A Unix path, or a Windows drive path.
    candidate.starts_with('/')
        || (bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && (bytes[2] == b'\\' || bytes[2] == b'/'))
}

/// Finds a candidate: an absolute path as it is (when it exists), a bare name in the `search_path` folders.
pub fn resolve_program(
    candidate: &str,
    exists: impl Fn(&Path) -> bool,
    search_path: &[PathBuf],
) -> Option<String> {
    // An absolute path must exist; it is never searched for.
    if is_absolute_candidate(candidate) {
        return exists(Path::new(candidate)).then(|| candidate.to_owned());
    }
    // The first folder holding the program wins.
    search_path
        .iter()
        .map(|folder| folder.join(candidate))
        .find(|path| exists(path))
        .map(|path| path.to_string_lossy().into_owned())
}
