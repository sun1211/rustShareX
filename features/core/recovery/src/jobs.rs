//! The work of the recovery jobs, as plain functions over the file system so they can be tested without a kernel.

use crate::state::RecoveryFile;
use serde::{Deserialize, Serialize};
use std::path::{Component, Path};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fs::FileSystem;
use sx_studio_model::{SessionManifest, SessionState};

/// How a removal ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The recovery file was deleted.
    Deleted,
    /// Kept: no independent copy of the capture exists, so this is the only one.
    KeptNoCopy,
    /// Kept: the task did not succeed, so the capture is still needed.
    KeptTaskFailed,
    /// The file was already gone.
    Missing,
    /// The file system refused.
    Failed,
}

impl Outcome {
    /// The text kept in the state.
    pub fn key(self) -> &'static str {
        match self {
            Outcome::Deleted => "deleted",
            Outcome::KeptNoCopy => "kept_no_copy",
            Outcome::KeptTaskFailed => "kept_task_failed",
            Outcome::Missing => "missing",
            Outcome::Failed => "failed",
        }
    }
}

/// Lists the files of `folder` (sub-folders are not offered), sorted by name. A missing folder has no files.
pub fn scan(fs: &dyn FileSystem, folder: &Path) -> PlatformResult<Vec<RecoveryFile>> {
    // A recovery folder that was never made holds nothing; any other failure is reported.
    let entries = match fs.list(folder) {
        Ok(entries) => entries,
        Err(PlatformError::NotFound(_)) => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut files = Vec::new();
    // Only plain files are offered; a file that vanishes between list and stat is skipped.
    for entry in entries.into_iter().filter(|e| !e.is_dir) {
        // A file that vanished since the listing is skipped.
        if let Ok(stat) = fs.stat(&folder.join(&entry.name)) {
            // A folder that looked like a file (race) is not offered either.
            if !stat.is_dir {
                files.push(RecoveryFile {
                    name: entry.name,
                    size: stat.size,
                    modified_ms: stat.modified_ms,
                });
            }
        }
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

/// Deletes one file; the caller has already checked the name.
pub fn remove(fs: &dyn FileSystem, path: &Path) -> Outcome {
    match fs.stat(path) {
        // Nothing to delete.
        Err(PlatformError::NotFound(_)) => Outcome::Missing,
        Err(_) => Outcome::Failed,
        // A folder under a file's name is never deleted here.
        Ok(stat) if stat.is_dir => Outcome::Failed,
        Ok(_) => match fs.delete(path) {
            Ok(()) => Outcome::Deleted,
            // Gone between stat and delete.
            Err(PlatformError::NotFound(_)) => Outcome::Missing,
            Err(_) => Outcome::Failed,
        },
    }
}

/// Whether `kept` is a copy of the capture that does not depend on the recovery folder: a non-empty file outside it.
fn is_independent_copy(fs: &dyn FileSystem, folder: &Path, kept: &str) -> bool {
    let path = Path::new(kept);
    // No path, or one that climbs with `..` (it could lead back into the recovery folder), is not trusted.
    if kept.is_empty() || path.components().any(|c| c == Component::ParentDir) {
        return false;
    }
    // A path inside the recovery folder is the capture itself or a sibling, never a second copy. Compared without
    // case and with one separator kind, because a case-insensitive disk would name the same file.
    let plain = |p: &str| p.to_lowercase().replace('\\', "/");
    let folder_text = plain(&folder.to_string_lossy());
    let folder_text = folder_text.trim_end_matches('/');
    let kept_text = plain(kept);
    // A path equal to or under the recovery folder is no second copy.
    if kept_text == folder_text || kept_text.starts_with(&format!("{folder_text}/")) {
        // Refused.
        return false;
    }
    // The copy must really exist and hold data.
    matches!(fs.stat(path), Ok(stat) if !stat.is_dir && stat.size > 0)
}

/// Deletes the recovery file `path` after a task finished: only when the task succeeded and `kept` is an independent
/// copy. The only copy of a capture is never deleted.
pub fn cleanup(fs: &dyn FileSystem, folder: &Path, path: &Path, ok: bool, kept: Option<&str>) -> Outcome {
    // A task that failed or was stopped still needs the capture.
    if !ok {
        return Outcome::KeptTaskFailed;
    }
    // Without a verified second copy the recovery file stays.
    match kept {
        Some(kept) if is_independent_copy(fs, folder, kept) => remove(fs, path),
        _ => Outcome::KeptNoCopy,
    }
}

/// The end of a session file's name.
const SESSION: &str = ".session.json";

/// The session files in `folder` whose recording was not finished, sorted. A folder that cannot be read has none.
pub fn unfinished(fs: &dyn FileSystem, folder: &Path) -> Vec<String> {
    let entries = fs.list(folder).unwrap_or_default();
    // Session files whose recording never reached its end
    let mut found: Vec<String> = entries
        .into_iter()
        .filter(|entry| !entry.is_dir && entry.name.ends_with(SESSION))
        .map(|entry| folder.join(entry.name))
        .filter(|path| {
            let text = fs.read(path).ok().and_then(|bytes| String::from_utf8(bytes).ok());
            let session = text.and_then(|text| SessionManifest::from_json(&text));
            session.is_some_and(|session| session.state == SessionState::Recording)
        })
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

/// Whether `name` is a file of the recording `stem`: the video, its parts, its telemetry, the camera or the session file. Other
/// files that only begin like it stay.
fn is_part_of(name: &str, stem: &str) -> bool {
    // Another recording
    let Some(rest) = name.strip_prefix(stem).and_then(|rest| rest.strip_prefix('.')) else {
        // Not one of its files
        return false;
    };
    let whole = [
        "mkv",
        "mkv.cursor.json",
        "mkv.cursor.json.part",
        "webcam.mkv",
        "joined.mkv",
    ];
    // `part<number>.` and whatever the segment left
    let part = rest
        .strip_prefix("part")
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
    whole.contains(&rest) || part
}

/// Moves every file of the session `path` to the trash, the session file last: when one cannot be moved, the session is offered
/// again.
pub fn trash_session(fs: &dyn FileSystem, path: &Path) -> PlatformResult<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let stem = name.strip_suffix(SESSION).unwrap_or(&name);
    let folder = path.parent().unwrap_or(path);
    // Every file is tried in the order of the listing; the first refusal ends it
    for entry in fs.list(folder)? {
        // Folders and other recordings stay
        if !entry.is_dir && is_part_of(&entry.name, stem) {
            fs.trash(&folder.join(&entry.name))?;
        }
    }
    fs.trash(path)
}
