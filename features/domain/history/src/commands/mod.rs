//! The commands of the history feature (architect §7.1). One file per concern; `install` registers them all.

use crate::jobs::STORAGE_ERROR;
use crate::state::HistoryState;
use serde::{Deserialize, Serialize};
use sx_contracts::origin::Origin;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, InstallError, Installer};

pub mod edit;
pub mod import;
pub mod query;
pub mod record;

/// Origins of `history.record`: events and the control channel (events are admitted by `reaction_safe`).
pub const EVENT_AND_CONTROL: &[Origin] = &[Origin::Event, Origin::Control];
/// Origins of a completion command: only the job or effect that ends.
pub const JOB_ONLY: &[Origin] = &[Origin::Job];

/// Metadata of a command any origin but events may run.
pub fn meta(label: &'static str) -> CommandMeta {
    CommandMeta::new(label)
}

/// Metadata of a completion command, which only jobs and effects send.
pub fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: JOB_ONLY,
        ..CommandMeta::new(label)
    }
}

/// The result of a mutation job.
#[derive(Deserialize, Serialize)]
pub struct MutatedParams {
    /// Name of the change (`delete`, `import`…).
    pub op: String,
    /// Rows or files touched.
    pub count: usize,
    /// The storage call failed.
    pub failed: bool,
}

/// Records the outcome of a mutation job.
pub struct Mutated;

impl Command for Mutated {
    const ID: &'static str = "history.mutated";
    type Params = MutatedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.history.mutated")
    }

    fn run(ctx: &mut Ctx, p: MutatedParams) -> Result<(), CommandError> {
        ctx.write::<HistoryState, _>(|s| {
            s.last_op = Some(p.op);
            s.last_count = p.count;
            // A failure shows a key; a success clears the previous one.
            s.last_error = p.failed.then(|| STORAGE_ERROR.to_owned());
            // Windows refresh on every outcome, so a failed change also reloads.
            s.revision += 1;
        })
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // The task completion pair.
    ins.command::<record::Record>()?;
    ins.command::<record::RecordedDone>()?;
    // The list, statistics and thumbnail pairs.
    ins.command::<query::Query>()?;
    ins.command::<query::Queried>()?;
    ins.command::<query::QueryFailed>()?;
    ins.command::<query::Statistics>()?;
    ins.command::<query::StatisticsReady>()?;
    ins.command::<query::Thumbnail>()?;
    ins.command::<query::ThumbnailReady>()?;
    // The shared outcome of every mutation, then the mutations themselves.
    ins.command::<Mutated>()?;
    ins.command::<edit::ToggleFavorite>()?;
    ins.command::<edit::SetTag>()?;
    ins.command::<edit::Update>()?;
    ins.command::<edit::Delete>()?;
    ins.command::<edit::DeleteWithFiles>()?;
    ins.command::<edit::RenameFile>()?;
    ins.command::<import::ImportFolder>()?;
    ins.command::<import::ImportLegacy>()?;
    Ok(())
}
