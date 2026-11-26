//! Commands that change rows: favourite, tag, edit, delete and rename.
//! Original: `HistoryForm` context menu. Ported from: `$TS packages/core/src/features/history/
//! history-actions-service.ts` (toggle favourite, set tag, delete, rename) and `history-service.ts`.

use super::meta;
use crate::jobs::{check_ids, mutate};
use crate::model::ItemDto;
use crate::rules::{set_tag, toggle_favorite, valid_file_name};
use serde::{Deserialize, Serialize};
use std::path::Path;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx};
use sx_platform::error::PlatformError;
use sx_platform::history_db::{HistoryItem, HistoryRecord};
use sx_platform::net::{HttpOptions, HttpRequest};

/// Whether a deletion URL may be requested: web addresses only, never `file:` or other schemes.
fn is_web_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Rows named by id.
#[derive(Deserialize, Serialize)]
pub struct Ids {
    /// Database ids.
    pub ids: Vec<i64>,
}

/// Flips the favourite tag of rows.
pub struct ToggleFavorite;

impl Command for ToggleFavorite {
    const ID: &'static str = "history.toggle_favorite";
    type Params = Ids;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.toggle_favorite")
    }

    fn run(ctx: &mut Ctx, p: Ids) -> Result<(), CommandError> {
        check_ids(&p.ids)?;
        mutate(ctx, "favorite", move |_deps, db| {
            let mut changed = 0;
            // Each row is read, flipped and written back, so other tags stay.
            for mut row in db.by_ids(&p.ids)? {
                toggle_favorite(&mut row.item);
                db.update(&row)?;
                changed += 1;
            }
            Ok(changed)
        })
    }
}

/// Sets or clears the custom tag of one row.
#[derive(Deserialize, Serialize)]
pub struct TagParams {
    /// Database id.
    pub id: i64,
    /// New tag; `null` or empty clears it.
    #[serde(default)]
    pub tag: Option<String>,
}

/// Sets the custom tag.
pub struct SetTag;

impl Command for SetTag {
    const ID: &'static str = "history.set_tag";
    type Params = TagParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.set_tag")
    }

    fn run(ctx: &mut Ctx, p: TagParams) -> Result<(), CommandError> {
        mutate(ctx, "tag", move |_deps, db| {
            let mut changed = 0;
            // An unknown id changes nothing.
            for mut row in db.by_ids(&[p.id])? {
                set_tag(&mut row.item, p.tag.as_deref());
                db.update(&row)?;
                changed += 1;
            }
            Ok(changed)
        })
    }
}

/// Replaces the fields of one row.
#[derive(Deserialize, Serialize)]
pub struct UpdateParams {
    /// Database id.
    pub id: i64,
    /// The new fields.
    pub item: ItemDto,
}

/// Edits a row (the history window's edit dialog).
pub struct Update;

impl Command for Update {
    const ID: &'static str = "history.update";
    type Params = UpdateParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.update")
    }

    fn run(ctx: &mut Ctx, p: UpdateParams) -> Result<(), CommandError> {
        mutate(ctx, "update", move |_deps, db| {
            // An unknown id is an error from the database, shown as a failure.
            db.update(&HistoryRecord {
                id: p.id,
                item: HistoryItem::from(p.item),
            })?;
            Ok(1)
        })
    }
}

/// Deletes rows and leaves their files.
pub struct Delete;

impl Command for Delete {
    const ID: &'static str = "history.delete";
    type Params = Ids;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.delete")
    }

    fn run(ctx: &mut Ctx, p: Ids) -> Result<(), CommandError> {
        check_ids(&p.ids)?;
        mutate(ctx, "delete", move |_deps, db| {
            db.delete(&p.ids)?;
            Ok(p.ids.len())
        })
    }
}

/// Deletes rows together with their files.
#[derive(Deserialize, Serialize)]
pub struct DeleteFilesParams {
    /// Database ids.
    pub ids: Vec<i64>,
    /// Also request each row's deletion URL (web addresses only).
    #[serde(default)]
    pub request_deletion_urls: bool,
}

/// Deletes rows, their local files and, when asked, their remote copies.
pub struct DeleteWithFiles;

impl Command for DeleteWithFiles {
    const ID: &'static str = "history.delete_with_files";
    type Params = DeleteFilesParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.delete_with_files")
    }

    fn run(ctx: &mut Ctx, p: DeleteFilesParams) -> Result<(), CommandError> {
        check_ids(&p.ids)?;
        mutate(ctx, "delete_files", move |deps, db| {
            // The rows are read first; if that fails no file is touched.
            let rows = db.by_ids(&p.ids)?;
            // Each row: remote copy first, then the local file.
            for row in &rows {
                // Remote copy: one best-effort GET, a failure never keeps the row.
                if p.request_deletion_urls && is_web_url(&row.item.deletion_url) {
                    let request = HttpRequest {
                        method: "GET".to_owned(),
                        url: row.item.deletion_url.clone(),
                        follow_redirects: true,
                        timeout_ms: Some(10_000),
                        ..HttpRequest::default()
                    };
                    let _ = deps.http.request(&request, &HttpOptions::default());
                }
                // Local file: a missing one is fine, the row goes either way.
                if !row.item.file_path.is_empty() {
                    let _ = deps.fs.delete(Path::new(&row.item.file_path));
                }
            }
            // The rows go last, so a crash in between leaves rows that can be retried.
            db.delete(&p.ids)?;
            Ok(rows.len())
        })
    }
}

/// Renames the file of a row.
#[derive(Deserialize, Serialize)]
pub struct RenameParams {
    /// Database id.
    pub id: i64,
    /// New file name (one plain name, same folder).
    pub new_name: String,
}

/// Renames a file beside its old name and updates the row.
pub struct RenameFile;

impl Command for RenameFile {
    const ID: &'static str = "history.rename_file";
    type Params = RenameParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.rename_file")
    }

    fn run(ctx: &mut Ctx, p: RenameParams) -> Result<(), CommandError> {
        // A name with a separator could move the file out of its folder.
        if !valid_file_name(&p.new_name) {
            return Err(CommandError::InvalidParams(
                "new_name must be a plain file name".to_owned(),
            ));
        }
        mutate(ctx, "rename", move |deps, db| {
            // An unknown row changes nothing.
            let Some(mut row) = db.by_ids(&[p.id])?.into_iter().next() else {
                // Nothing was renamed.
                return Ok(0);
            };
            let old = Path::new(&row.item.file_path).to_path_buf();
            // A row without a file has no folder to rename in.
            let Some(parent) = old.parent().filter(|_| !row.item.file_path.is_empty()) else {
                // Nothing was renamed.
                return Ok(0);
            };
            let target = parent.join(&p.new_name);
            // The old file must exist.
            if deps.fs.stat(&old).is_err() {
                return Ok(0);
            }
            // An existing target is never overwritten.
            match deps.fs.stat(&target) {
                Ok(_) => return Ok(0),
                Err(PlatformError::NotFound(_)) => {}
                Err(other) => return Err(other),
            }
            deps.fs.rename(&old, &target)?;
            row.item.file_name = p.new_name.clone();
            row.item.file_path = target.to_string_lossy().into_owned();
            db.update(&row)?;
            Ok(1)
        })
    }
}
