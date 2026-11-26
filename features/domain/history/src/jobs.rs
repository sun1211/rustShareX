//! Shared plumbing of the history commands: reaching the platform pieces, input checks and the job that applies one
//! change to the database.

use crate::state::{HistoryDeps, HistoryEnv};
use serde_json::json;
use std::sync::Arc;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::message::message;
use sx_kernel::{CommandError, CommandRequest, Ctx};
use sx_platform::error::PlatformResult;
use sx_platform::history_db::HistoryDb;

/// Translation key shown when the database or a file operation failed.
pub const STORAGE_ERROR: &str = "error.storage";
/// Most ids one command accepts, so a hostile caller cannot make one job unbounded.
pub const MAX_IDS: usize = 100_000;

/// The platform pieces and the database; history is off (disabled) in sandbox mode.
pub fn enabled(ctx: &Ctx) -> Result<(Arc<HistoryDeps>, Arc<dyn HistoryDb>), CommandError> {
    let deps = Arc::clone(&ctx.read::<HistoryEnv>()?.0);
    // No database means no personal folder: every history command is greyed out.
    match deps.db.clone() {
        Some(db) => Ok((deps, db)),
        None => Err(CommandError::Disabled(message("history.disabled"))),
    }
}

/// Refuses an empty or oversized id list.
pub fn check_ids(ids: &[i64]) -> Result<(), CommandError> {
    // Nothing to act on.
    if ids.is_empty() {
        return Err(CommandError::InvalidParams("ids must not be empty".to_owned()));
    }
    // Too many for one job.
    if ids.len() > MAX_IDS {
        return Err(CommandError::InvalidParams("too many ids".to_owned()));
    }
    Ok(())
}

/// The completion command of a mutation.
fn mutated(op: &str, count: usize, failed: bool) -> CommandRequest {
    CommandRequest {
        id: "history.mutated".into(),
        params: json!({ "op": op, "count": count, "failed": failed }),
    }
}

/// Runs `work` on the IO pool and reports its count (or failure) to `history.mutated`.
pub fn mutate(
    ctx: &mut Ctx,
    op: &'static str,
    work: impl FnOnce(&HistoryDeps, &dyn HistoryDb) -> PlatformResult<usize> + Send + 'static,
) -> Result<(), CommandError> {
    let (deps, db) = enabled(ctx)?;
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: None,
        group: None,
        name: "history.mutate",
        run: Box::new(move |_env| {
            // A failed storage call is a count of 0 and a flag, never a panic.
            match work(&deps, db.as_ref()) {
                Ok(count) => mutated(op, count, false),
                Err(_) => mutated(op, 0, true),
            }
        }),
        // A panicking job still ends as a failed mutation.
        failure: mutated(op, 0, true),
    });
    Ok(())
}
