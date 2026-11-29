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
/// Every origin, events included (events are admitted by `reaction_safe`).
pub const ALL_AND_EVENT: &[Origin] = &[
    Origin::Ui,
    Origin::Shortcut,
    Origin::Hotkey,
    Origin::Launch,
    Origin::NativeMessage,
    Origin::Watch,
    Origin::Timer,
    Origin::Cli,
    Origin::Control,
    Origin::Job,
    Origin::Event,
];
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
            s.changes += 1;
        })
    }
}

/// Params of `history.open_window`.
#[derive(Deserialize, Serialize)]
pub struct OpenWindowParams {
    /// The image history window (else the history window).
    pub image: bool,
    /// Open (true) or close (false).
    pub open: bool,
}

/// Asks for one of the two history windows to open or close; the window content follows the wish.
pub struct OpenWindow;

impl Command for OpenWindow {
    const ID: &'static str = "history.open_window";
    type Params = OpenWindowParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            // The shell jobs OpenHistory and OpenImageHistory enqueue it from their event; the window and scripts send it too.
            origins: ALL_AND_EVENT,
            reaction_safe: true,
            ..CommandMeta::new("cmd.history.open_window")
        }
    }

    fn run(ctx: &mut Ctx, p: OpenWindowParams) -> Result<(), CommandError> {
        ctx.write::<HistoryState, _>(|s| {
            // One wish per window
            if p.image {
                s.image_open = p.open;
                s.image_seq += 1;
            } else {
                s.history_open = p.open;
                s.history_seq += 1;
            }
            s.revision += 1;
        })
    }
}

/// Params of `history.launch`.
#[derive(Deserialize, Serialize)]
pub struct LaunchParams {
    /// `url`, `path` (open the file) or `reveal` (show it in its folder).
    pub kind: String,
    /// The address or path.
    pub target: String,
}

/// Opens an item's URL, file or folder through the launcher.
pub struct Launch;

impl Command for Launch {
    const ID: &'static str = "history.launch";
    type Params = LaunchParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta("cmd.history.launch")
    }

    fn run(ctx: &mut Ctx, p: LaunchParams) -> Result<(), CommandError> {
        let env = ctx.read::<crate::state::HistoryEnv>()?;
        let path = std::path::Path::new(&p.target);
        // One launcher call per kind; anything else is a caller mistake
        let result = match p.kind.as_str() {
            "url" => env.0.launcher.open_url(&p.target),
            "path" => env.0.launcher.open_path(path),
            "reveal" => env.0.launcher.reveal(path),
            other => {
                // An unknown kind is a caller mistake and changes nothing
                return Err(CommandError::InvalidParams(format!(
                    "unknown launch kind `{other}`"
                )));
            }
        };
        result.map_err(|e| CommandError::InvalidParams(e.to_string()))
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
    // The window wishes.
    ins.command::<OpenWindow>()?;
    ins.command::<Launch>()?;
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
