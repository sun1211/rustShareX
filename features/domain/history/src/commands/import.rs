//! Commands that add rows from disk: a folder of files and the old history files.
//! Original: `HistoryForm` "Import folder" and the history migration at start. Ported from: `$TS packages/core/src/
//! features/history/history-service.ts` (`importFolder`) and `history-migration.ts`.

use super::meta;
use crate::import::{ImportFile, plan_folder_import};
use crate::jobs::mutate;
use crate::legacy::migrate;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx};
use sx_platform::error::PlatformResult;
use sx_platform::fs::FileSystem;
use sx_platform::history_db::HistoryFilter;

/// Deepest folder level the import descends, so a link loop cannot run forever.
const MAX_DEPTH: usize = 32;
/// Most files one import lists.
const MAX_FILES: usize = 200_000;

/// What to import.
#[derive(Deserialize, Serialize)]
pub struct FolderParams {
    /// Folder to walk (subfolders included).
    pub folder: String,
    /// Only picture files.
    #[serde(default)]
    pub only_images: bool,
    /// Skip files already in history (default on).
    #[serde(default = "yes")]
    pub skip_duplicates: bool,
}

/// Serde default for `skip_duplicates`.
fn yes() -> bool {
    true
}

/// Lists every file below `dir`; a folder that cannot be read is skipped except the first.
fn walk(fs: &dyn FileSystem, dir: &Path, depth: usize, out: &mut Vec<ImportFile>) -> PlatformResult<()> {
    // Every entry of the folder: files are listed, folders are walked.
    for entry in fs.list(dir)? {
        // The file cap stops a huge tree.
        if out.len() >= MAX_FILES {
            return Ok(());
        }
        let path = dir.join(&entry.name);
        // A folder or a file.
        if entry.is_dir {
            // Subfolders are walked to a bounded depth; an unreadable one is skipped.
            if depth < MAX_DEPTH {
                let _ = walk(fs, &path, depth + 1, out);
            }
        } else {
            // The write time orders the rows; a file that vanished meanwhile is skipped.
            if let Ok(stat) = fs.stat(&path) {
                out.push(ImportFile {
                    path: path.to_string_lossy().into_owned(),
                    name: entry.name,
                    modified_ms: stat.modified_ms,
                });
            }
        }
    }
    Ok(())
}

/// Adds the files of a folder to history.
pub struct ImportFolder;

impl Command for ImportFolder {
    const ID: &'static str = "history.import_folder";
    type Params = FolderParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.import_folder")
    }

    fn run(ctx: &mut Ctx, p: FolderParams) -> Result<(), CommandError> {
        // A blank folder is a caller bug, not a storage failure.
        if p.folder.trim().is_empty() {
            return Err(CommandError::InvalidParams("folder must not be empty".to_owned()));
        }
        mutate(ctx, "import", move |deps, db| {
            let mut files = Vec::new();
            walk(deps.fs.as_ref(), Path::new(&p.folder), 0, &mut files)?;
            // Known paths come from the whole history, only when duplicates are skipped.
            let mut known = HashSet::new();
            // Skipping is the default.
            if p.skip_duplicates {
                // Every stored path is known.
                for row in db.query(&HistoryFilter::default())? {
                    known.insert(row.item.file_path);
                }
            }
            let plan = plan_folder_import(&files, &known, p.only_images);
            // One add per row keeps the write order, oldest first.
            for item in &plan {
                db.add(item)?;
            }
            Ok(plan.len())
        })
    }
}

/// Where the old files are.
#[derive(Deserialize, Serialize)]
pub struct LegacyParams {
    /// Folder holding `History.json` / `History.xml`.
    pub folder: String,
    /// Folder the files are moved to afterwards.
    pub backup_folder: String,
    /// The database existed before this start; then the files are only set aside.
    #[serde(default)]
    pub database_existed: bool,
}

/// Imports the legacy history files once.
pub struct ImportLegacy;

impl Command for ImportLegacy {
    const ID: &'static str = "history.import_legacy";
    type Params = LegacyParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.import_legacy")
    }

    fn run(ctx: &mut Ctx, p: LegacyParams) -> Result<(), CommandError> {
        // Both folders are needed to read and to set aside.
        if p.folder.trim().is_empty() || p.backup_folder.trim().is_empty() {
            return Err(CommandError::InvalidParams(
                "folders must not be empty".to_owned(),
            ));
        }
        mutate(ctx, "legacy", move |deps, db| {
            migrate(
                deps.fs.as_ref(),
                db,
                Path::new(&p.folder),
                Path::new(&p.backup_folder),
                p.database_existed,
            )
        })
    }
}
