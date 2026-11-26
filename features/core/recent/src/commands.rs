//! The commands of the recent-tasks feature (architect §7.1).

use crate::state::{RecentEnv, RecentState, RecentTask, clamp_recent_count};
use serde::{Deserialize, Serialize};
use sx_kernel::effects::Effect;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, InstallError, Installer};

/// Answer of `recent.add`.
#[derive(Serialize)]
pub struct AddOutput {
    /// The task had something to open and was kept.
    pub recorded: bool,
}

/// Records a finished task. Params are the task itself.
pub struct Add;

impl Command for Add {
    const ID: &'static str = "recent.add";
    type Params = RecentTask;
    type Output = AddOutput;

    fn metadata() -> CommandMeta {
        // The tasks feature calls it from its completion reaction.
        CommandMeta {
            reaction_safe: true,
            ..CommandMeta::new("cmd.recent.add")
        }
    }

    fn run(ctx: &mut Ctx, task: RecentTask) -> Result<AddOutput, CommandError> {
        // A task without URL or file has nothing to open from the tray, so it is not recorded.
        if task.primary().is_empty() {
            return Ok(AddOutput { recorded: false });
        }
        ctx.write::<RecentState, _>(|s| {
            s.tasks.push(task);
            // Keep the newest `max_count`.
            s.trim();
        })?;
        Ok(AddOutput { recorded: true })
    }
}

/// `recent.configure` params: the three settings (they come from the settings feature once it exists).
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureParams {
    /// `RecentTasksMaxCount`; clamped to 1–100.
    pub max_count: u32,
    /// `RecentTasksTrayMenuMostRecentFirst`.
    #[serde(default)]
    pub most_recent_first: bool,
    /// `RecentTasksSave`.
    #[serde(default)]
    pub save: bool,
}

/// Applies the settings; a lowered maximum drops the oldest entries at once (F-APP-14).
pub struct Configure;

impl Command for Configure {
    const ID: &'static str = "recent.configure";
    type Params = ConfigureParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recent.configure")
    }

    fn run(ctx: &mut Ctx, p: ConfigureParams) -> Result<(), CommandError> {
        // The clamped count, then the trimmed list.
        ctx.write::<RecentState, _>(|s| {
            s.max_count = clamp_recent_count(p.max_count);
            s.most_recent_first = p.most_recent_first;
            s.save = p.save;
            s.trim();
        })?;
        Ok(())
    }
}

/// Empties the list.
pub struct Clear;

impl Command for Clear {
    const ID: &'static str = "recent.clear";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recent.clear")
    }

    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.write::<RecentState, _>(|s| {
            s.tasks.clear();
            s.trim();
        })?;
        Ok(())
    }
}

/// Publishes what the settings file should hold: the list when saving is on, else nothing (`RecentTasksSave`).
pub struct Persist;

impl Command for Persist {
    const ID: &'static str = "recent.persist";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recent.persist")
    }

    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        ctx.write::<RecentState, _>(|s| {
            // Saving off: the stored list is removed, not kept stale.
            s.persisted = if s.save { Some(s.tasks.clone()) } else { None };
            s.revision += 1;
        })?;
        Ok(())
    }
}

/// `recent.load` params.
#[derive(Serialize, Deserialize, Default)]
pub struct LoadParams {
    /// The list read from the settings file, if any.
    #[serde(default)]
    pub stored: Option<Vec<RecentTask>>,
}

/// Restores the stored list at start-up.
pub struct Load;

impl Command for Load {
    const ID: &'static str = "recent.load";
    type Params = LoadParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recent.load")
    }

    fn run(ctx: &mut Ctx, p: LoadParams) -> Result<(), CommandError> {
        ctx.write::<RecentState, _>(|s| {
            // Restore only when saving is enabled; then enforce the current maximum.
            s.tasks = match (s.save, p.stored) {
                (true, Some(list)) => list,
                (true, None) | (false, _) => Vec::new(),
            };
            s.trim();
        })?;
        Ok(())
    }
}

/// `recent.open` / `recent.copy` params.
#[derive(Serialize, Deserialize)]
pub struct IndexParams {
    /// Position in the tray order (the order the menu shows).
    pub index: usize,
}

/// The task at tray position `index`, or an error the caller sees.
fn pick(ctx: &Ctx, index: usize) -> Result<RecentTask, CommandError> {
    // An index past the end is a stale menu: refuse, never panic.
    ctx.read::<RecentState>()?
        .tray_items()
        .into_iter()
        .nth(index)
        .ok_or_else(|| CommandError::InvalidParams("no such recent task".to_owned()))
}

/// Opens the task's link, or its file when it has no link.
pub struct Open;

impl Command for Open {
    const ID: &'static str = "recent.open";
    type Params = IndexParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recent.open")
    }

    fn run(ctx: &mut Ctx, p: IndexParams) -> Result<(), CommandError> {
        let task = pick(ctx, p.index)?;
        let target = task.primary().to_owned();
        // Nothing to open for an entry whose first value is empty.
        if target.is_empty() {
            return Err(CommandError::InvalidParams("nothing to open".to_owned()));
        }
        let env = ctx.read::<RecentEnv>()?.clone();
        let link = task.primary_is_link();
        ctx.effect(Effect {
            name: "recent.open",
            run: Box::new(move |_env| {
                // A launch that fails (file gone) has no follow-up: the tray stays as it is.
                let _ = if link {
                    env.launcher.open_url(&target)
                } else {
                    env.launcher.open_path(std::path::Path::new(&target))
                };
                None
            }),
            failure: None,
        });
        Ok(())
    }
}

/// Copies the task's link (or file path) to the clipboard.
pub struct Copy;

impl Command for Copy {
    const ID: &'static str = "recent.copy";
    type Params = IndexParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.recent.copy")
    }

    fn run(ctx: &mut Ctx, p: IndexParams) -> Result<(), CommandError> {
        let target = pick(ctx, p.index)?.primary().to_owned();
        // Copying an empty string would clear the user's clipboard.
        if target.is_empty() {
            return Err(CommandError::InvalidParams("nothing to copy".to_owned()));
        }
        let env = ctx.read::<RecentEnv>()?.clone();
        ctx.effect(Effect {
            name: "recent.copy",
            run: Box::new(move |_env| {
                let _ = env.clipboard.write_text(&target);
                None
            }),
            failure: None,
        });
        Ok(())
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // The list commands, then the persistence and the tray actions.
    ins.command::<Add>()?;
    ins.command::<Configure>()?;
    ins.command::<Clear>()?;
    ins.command::<Persist>()?;
    ins.command::<Load>()?;
    ins.command::<Open>()?;
    ins.command::<Copy>()?;
    Ok(())
}
