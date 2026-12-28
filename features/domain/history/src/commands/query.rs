//! Read-only commands: the filtered list (with image-history paging), statistics, thumbnail sources and the preview picture.
//! Original: `HistoryForm`, `ImageHistoryWindow`. Ported from: `$TS packages/core/src/features/history/history-service.ts`
//! (`query`, `statistics`) and `window-model.ts` (image history rows).

use super::meta;
use super::meta_job;
use crate::jobs::{STORAGE_ERROR, enabled};
use crate::model::{FilterParams, ImagePaging, RowDto};
use crate::state::{HistoryDeps, HistoryState, Preview, THUMBNAIL_CACHE_LIMIT, ThumbStatus};
use crate::stats::statistics;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, PoisonError};
use sx_beautify::{TileBox, scale_to_fit};
use sx_codecs::decode_image;
use sx_contracts::ids::JobKey;
use sx_history_format::{ImageHistoryOptions, image_history_rows, image_history_visible_count};
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx};
use sx_platform::error::PlatformResult;
use sx_platform::history_db::{HistoryDb, HistoryFilter, HistoryRecord};
use sx_raster::RgbaImage;

/// What to list.
#[derive(Deserialize, Serialize)]
pub struct QueryParams {
    /// The row filter.
    #[serde(default)]
    pub filter: FilterParams,
    /// Image-history rules and paging; absent for the plain history window.
    #[serde(default)]
    pub image: Option<ImagePaging>,
}

/// The rows of one query and how many matched before paging.
fn run_query(
    deps: &HistoryDeps,
    db: &dyn HistoryDb,
    filter: FilterParams,
    image: Option<ImagePaging>,
) -> PlatformResult<(Vec<RowDto>, usize)> {
    let mut rows = db.query(&HistoryFilter::from(filter))?;
    // The plain window shows what the database returned.
    let Some(paging) = image else {
        let total = rows.len();
        return Ok((rows.iter().map(RowDto::from).collect(), total));
    };
    // The library rules work on its own row type; only the path matters for them.
    let lib: Vec<sx_history_format::HistoryRecord> = rows
        .iter()
        .map(|r| sx_history_format::HistoryRecord {
            id: r.id,
            item: sx_history_format::HistoryItem {
                file_path: Some(r.item.file_path.clone()).filter(|p| !p.is_empty()),
                ..sx_history_format::HistoryItem::default()
            },
        })
        .collect();
    // Which files exist is only asked when missing ones are hidden.
    let existing: HashSet<i64> = if paging.hide_missing {
        rows.iter()
            .filter(|r| !r.item.file_path.is_empty() && deps.fs.stat(Path::new(&r.item.file_path)).is_ok())
            .map(|r| r.id)
            .collect()
    } else {
        HashSet::new()
    };
    let keep: HashSet<i64> = image_history_rows(
        &lib,
        ImageHistoryOptions {
            image_only: paging.image_only,
            hide_missing: paging.hide_missing,
            existing: &existing,
        },
    )
    .into_iter()
    .map(|r| r.id)
    .collect();
    rows.retain(|r| keep.contains(&r.id));
    // Batches loaded so far decide how many tiles show.
    let total = rows.len();
    let visible = image_history_visible_count(total, paging.batch_size, paging.pages);
    rows.truncate(visible);
    Ok((rows.iter().map(RowDto::from).collect(), total))
}

/// Starts a query; the newest one wins.
pub struct Query;

impl Command for Query {
    const ID: &'static str = "history.query";
    type Params = QueryParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.query")
    }

    fn run(ctx: &mut Ctx, p: QueryParams) -> Result<(), CommandError> {
        let (deps, db) = enabled(ctx)?;
        // A new generation makes every older answer stale.
        let generation = ctx.write::<HistoryState, _>(|s| {
            s.query_generation += 1;
            s.loading = true;
            s.query_generation
        })?;
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            // The same key cancels the previous query (latest wins).
            key: Some(JobKey("history.query".to_owned())),
            group: None,
            name: "history.query",
            run: Box::new(move |_env| {
                // A failed query is its own completion; rows and total otherwise.
                let params = match run_query(&deps, db.as_ref(), p.filter, p.image) {
                    Ok((rows, total)) => json!({ "generation": generation, "rows": rows, "total": total }),
                    // Report the failure for this generation.
                    Err(_) => return failed_query(generation),
                };
                CommandRequest {
                    id: "history.queried".into(),
                    params,
                }
            }),
            failure: failed_query(generation),
        });
        Ok(())
    }
}

/// The completion for a query that failed.
fn failed_query(generation: u64) -> CommandRequest {
    CommandRequest {
        id: "history.query_failed".into(),
        params: json!({ "generation": generation }),
    }
}

/// A finished query.
#[derive(Deserialize, Serialize)]
pub struct QueriedParams {
    /// Generation the query started with.
    pub generation: u64,
    /// The page.
    pub rows: Vec<RowDto>,
    /// Rows matched before paging.
    pub total: usize,
}

/// Stores the rows of the newest query.
pub struct Queried;

impl Command for Queried {
    const ID: &'static str = "history.queried";
    type Params = QueriedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.history.queried")
    }

    fn run(ctx: &mut Ctx, p: QueriedParams) -> Result<(), CommandError> {
        ctx.write::<HistoryState, _>(|s| {
            // An answer of an older generation is dropped.
            if p.generation != s.query_generation {
                return;
            }
            s.row_count = p.rows.len();
            s.total = p.total;
            s.rows = p.rows;
            s.loading = false;
            s.last_error = None;
            s.revision += 1;
        })
    }
}

/// A failed query.
#[derive(Deserialize, Serialize)]
pub struct FailedParams {
    /// Generation the query started with.
    pub generation: u64,
}

/// Ends loading and reports the failure of the newest query.
pub struct QueryFailed;

impl Command for QueryFailed {
    const ID: &'static str = "history.query_failed";
    type Params = FailedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.history.query_failed")
    }

    fn run(ctx: &mut Ctx, p: FailedParams) -> Result<(), CommandError> {
        ctx.write::<HistoryState, _>(|s| {
            // A failure of an older query is not news.
            if p.generation == s.query_generation {
                s.loading = false;
                s.last_error = Some(STORAGE_ERROR.to_owned());
            }
        })
    }
}

/// Statistics take no parameters; an empty object keeps the JSON shape `{}` the callers send.
#[derive(Deserialize, Serialize)]
pub struct NoParams {}

/// Builds the statistics text.
pub struct Statistics;

impl Command for Statistics {
    const ID: &'static str = "history.statistics";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.statistics")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        // The whole history is read in the job; the sandbox refuses here.
        let (_deps, db) = enabled(ctx)?;
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: Some(JobKey("history.statistics".to_owned())),
            group: None,
            name: "history.statistics",
            // The report or, when the database fails, a failed mutation.
            run: Box::new(move |_env| match db.query(&HistoryFilter::default()) {
                Ok(rows) => {
                    let items: Vec<_> = rows.into_iter().map(|r: HistoryRecord| r.item).collect();
                    CommandRequest {
                        id: "history.statistics_ready".into(),
                        params: json!({ "text": statistics(&items) }),
                    }
                }
                Err(_) => CommandRequest {
                    id: "history.mutated".into(),
                    params: json!({ "op": "statistics", "count": 0, "failed": true }),
                },
            }),
            failure: CommandRequest {
                id: "history.mutated".into(),
                params: json!({ "op": "statistics", "count": 0, "failed": true }),
            },
        });
        Ok(())
    }
}

/// The statistics text.
#[derive(Deserialize, Serialize)]
pub struct TextParams {
    /// The report.
    pub text: String,
}

/// Stores the statistics text.
pub struct StatisticsReady;

impl Command for StatisticsReady {
    const ID: &'static str = "history.statistics_ready";
    type Params = TextParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.history.statistics_ready")
    }

    fn run(ctx: &mut Ctx, p: TextParams) -> Result<(), CommandError> {
        ctx.write::<HistoryState, _>(|s| {
            s.statistics = Some(p.text);
            s.last_error = None;
        })
    }
}

/// A thumbnail source to check.
#[derive(Deserialize, Serialize)]
pub struct ThumbParams {
    /// File path of the picture.
    pub path: String,
}

/// Checks that a thumbnail source file is readable. Decoding and scaling arrive with the image library (R3).
pub struct Thumbnail;

impl Command for Thumbnail {
    const ID: &'static str = "history.thumbnail";
    type Params = ThumbParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.thumbnail")
    }

    fn run(ctx: &mut Ctx, p: ThumbParams) -> Result<(), CommandError> {
        // A blank path has nothing to check.
        if p.path.trim().is_empty() {
            return Err(CommandError::InvalidParams("path must not be empty".to_owned()));
        }
        let (deps, _db) = enabled(ctx)?;
        let path = p.path;
        let done = path.clone();
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            // One job per file; asking again for the same file replaces the older check.
            key: Some(JobKey(format!("history.thumbnail:{path}"))),
            group: None,
            name: "history.thumbnail",
            run: Box::new(move |_env| {
                let size = deps.fs.stat(Path::new(&path)).ok().map(|s| s.size);
                CommandRequest {
                    id: "history.thumbnail_ready".into(),
                    params: json!({ "path": path, "size": size }),
                }
            }),
            failure: CommandRequest {
                id: "history.thumbnail_ready".into(),
                params: json!({ "path": done, "size": null }),
            },
        });
        Ok(())
    }
}

/// The result of a thumbnail source check.
#[derive(Deserialize, Serialize)]
pub struct ThumbReady {
    /// File path.
    pub path: String,
    /// Size in bytes; `null` when the file is missing.
    pub size: Option<u64>,
}

/// Stores the status of a thumbnail source.
pub struct ThumbnailReady;

impl Command for ThumbnailReady {
    const ID: &'static str = "history.thumbnail_ready";
    type Params = ThumbReady;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.history.thumbnail_ready")
    }

    fn run(ctx: &mut Ctx, p: ThumbReady) -> Result<(), CommandError> {
        ctx.write::<HistoryState, _>(|s| {
            // A full cache is cleared first; the window asks again for what it still shows.
            if s.thumbnails.len() >= THUMBNAIL_CACHE_LIMIT && !s.thumbnails.contains_key(&p.path) {
                s.thumbnails.clear();
            }
            // The size says the file is there; no size says it is missing.
            let status = match p.size {
                Some(size) => ThumbStatus::Ready(size),
                None => ThumbStatus::Missing,
            };
            s.thumbnails.insert(p.path, status);
        })
    }
}

/// The long side of the preview picture, in pixels: enough for the card on a 2x display.
const PREVIEW_EDGE: u32 = 1024;

/// The small copy of the picture file at `path`; `None` when it cannot be read as a picture.
fn small_picture(deps: &HistoryDeps, path: &str) -> Option<Arc<RgbaImage>> {
    let whole = decode_image(&deps.fs.read(Path::new(path)).ok()?, true).ok()?;
    let edge = TileBox {
        width: PREVIEW_EDGE,
        height: PREVIEW_EDGE,
    };
    Some(Arc::new(scale_to_fit(&whole, edge).into_owned()))
}

/// Makes the picture of the preview card from the file of the selected row.
pub struct MakePreview;

impl Command for MakePreview {
    const ID: &'static str = "history.preview";
    type Params = ThumbParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.preview")
    }

    fn run(ctx: &mut Ctx, p: ThumbParams) -> Result<(), CommandError> {
        // A blank path has no picture.
        if p.path.trim().is_empty() {
            return Err(CommandError::InvalidParams("path must not be empty".to_owned()));
        }
        let (deps, _db) = enabled(ctx)?;
        let ready = || CommandRequest {
            id: "history.preview_ready".into(),
            params: json!({}),
        };
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            // One card, one job: a newer selection replaces the older one.
            key: Some(JobKey("history.preview".to_owned())),
            group: None,
            name: "history.preview",
            run: Box::new(move |_env| {
                let preview = Preview {
                    picture: small_picture(&deps, &p.path),
                    path: p.path,
                };
                *deps.made_preview.lock().unwrap_or_else(PoisonError::into_inner) = Some(preview);
                ready()
            }),
            failure: ready(),
        });
        Ok(())
    }
}

/// Puts the preview the job made into the state.
pub struct PreviewReady;

impl Command for PreviewReady {
    const ID: &'static str = "history.preview_ready";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.history.preview_ready")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let (deps, _db) = enabled(ctx)?;
        let made = deps
            .made_preview
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        // A job that made nothing leaves the card as it is
        let Some(made) = made else {
            return Ok(());
        };
        ctx.write::<HistoryState, _>(|s| s.preview = Some(made))
    }
}
