//! Recording a finished task. Original: `TaskManager.TaskCompleted` history part. Ported from: `$TS packages/core/src/
//! features/history/history-service.ts` (`record`) with `completion.ts` (`decideCompletion`).

use super::{EVENT_AND_CONTROL, meta_job};
use crate::jobs::{STORAGE_ERROR, enabled};
use crate::model::RecordParams;
use crate::rules::{item_for, should_save};
use crate::state::HistoryState;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sx_contracts::events::history::HistoryItemAdded;
use sx_kernel::effects::Effect;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx};

/// Whether the task was written.
#[derive(Serialize)]
pub struct Recorded {
    /// A row was requested; the database answer follows in `history.recorded`.
    pub recorded: bool,
}

/// Records a finished task as a history row.
pub struct Record;

impl Command for Record {
    const ID: &'static str = "history.record";
    type Params = RecordParams;
    type Output = Recorded;

    fn metadata() -> CommandMeta {
        CommandMeta {
            // The tasks feature enqueues it from its completion event; scripts may send it too.
            origins: EVENT_AND_CONTROL,
            reaction_safe: true,
            ..CommandMeta::new("cmd.history.record")
        }
    }

    fn run(ctx: &mut Ctx, p: RecordParams) -> Result<Recorded, CommandError> {
        // Sandbox mode has no history: recording quietly does nothing.
        let Ok((_deps, db)) = enabled(ctx) else {
            return Ok(Recorded { recorded: false });
        };
        // The decision rule of the original: result, setting, and the URL check.
        if !should_save(&p.completion) {
            return Ok(Recorded { recorded: false });
        }
        let item = item_for(&p);
        // The database write is a recorded effect; its answer comes back as a command.
        ctx.effect(Effect {
            name: "history.add",
            run: Box::new(move |_env| {
                let row = db.add(&item).ok();
                Some(CommandRequest {
                    id: "history.recorded".into(),
                    params: json!({ "row": row }),
                })
            }),
            failure: Some(CommandRequest {
                id: "history.recorded".into(),
                params: json!({ "row": null }),
            }),
        });
        Ok(Recorded { recorded: true })
    }
}

/// The database answer.
#[derive(Deserialize, Serialize)]
pub struct RecordedParams {
    /// New row id; `null` when the write failed.
    pub row: Option<i64>,
}

/// Counts the new row and announces it.
pub struct RecordedDone;

impl Command for RecordedDone {
    const ID: &'static str = "history.recorded";
    type Params = RecordedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.history.recorded")
    }

    fn run(ctx: &mut Ctx, p: RecordedParams) -> Result<(), CommandError> {
        // A negative id cannot be a row id; treat it as a failed write.
        let row = p.row.and_then(|r| u64::try_from(r).ok());
        // A valid id counts and is announced; no id is a storage failure.
        match row {
            Some(id) => {
                ctx.write::<HistoryState, _>(|s| {
                    s.added += 1;
                    s.last_added_row = Some(id);
                    s.last_error = None;
                    s.revision += 1;
                    s.changes += 1;
                })?;
                // Windows and the notification refresh from this event.
                ctx.emit(HistoryItemAdded { row: id });
            }
            None => {
                ctx.write::<HistoryState, _>(|s| s.last_error = Some(STORAGE_ERROR.to_owned()))?;
            }
        }
        Ok(())
    }
}
