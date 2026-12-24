//! The saved looks: one file in the personal folder, used by every project.
//!
//! Original: none (deviation X19, plan v8 U-30).

use crate::commands::{StudioEnv, StudioState};
use crate::kept::Kept;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_studio_model::StylePresets;

/// The name of the file in the personal folder.
pub const PRESETS_FILE: &str = "StudioStylePresets.json";

/// The looks and their file.
pub type PresetStore = Kept<StylePresets>;

/// Changes the list, shows it and writes the file. `change` answers whether anything changed.
fn change(
    ctx: &mut Ctx,
    refused: &'static str,
    change: impl FnOnce(&mut StylePresets) -> bool,
) -> Result<(), CommandError> {
    let env = ctx.read::<StudioEnv>()?.clone();
    let changed = env.presets.change(change);
    let list = Arc::new(env.presets.get());
    ctx.write::<StudioState, _>(|s| {
        s.style_presets = list;
        s.notice = None;
        // Say why nothing changed
        if !changed {
            s.say(refused);
        }
    })?;
    // The file is as it was
    if !changed {
        return Ok(());
    }
    let answer = |written: bool| CommandRequest {
        id: "studio.preset_written".into(),
        params: json!({ "written": written }),
    };
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: None,
        group: None,
        name: "studio.preset_write",
        run: Box::new(move |_env| answer(env.presets.write(&*env.hub.fs))),
        failure: answer(false),
    });
    Ok(())
}

/// Parameters of the commands that name a look.
#[derive(Deserialize, Serialize)]
pub struct PresetParams {
    /// The name.
    pub name: String,
}

/// Saves the look of the open project.
pub struct Save;

impl Command for Save {
    const ID: &'static str = "studio.preset_save";
    type Params = PresetParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.preset_save")
    }

    fn run(ctx: &mut Ctx, p: PresetParams) -> Result<(), CommandError> {
        // There is no look to save
        let Some(project) = ctx.read::<StudioState>()?.project.clone() else {
            return Err(CommandError::InvalidParams("no recording is open".to_owned()));
        };
        change(ctx, "studio-preset-no-name", |presets| {
            presets.save(&p.name, &project.editor)
        })
    }
}

/// Forgets a look.
pub struct Delete;

impl Command for Delete {
    const ID: &'static str = "studio.preset_delete";
    type Params = PresetParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.preset_delete")
    }

    fn run(ctx: &mut Ctx, p: PresetParams) -> Result<(), CommandError> {
        change(ctx, "studio-preset-missing", |presets| presets.delete(&p.name))
    }
}

/// Gives the open project a saved look.
pub struct Apply;

impl Command for Apply {
    const ID: &'static str = "studio.preset_apply";
    type Params = PresetParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.preset_apply")
    }

    fn run(ctx: &mut Ctx, p: PresetParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        let (project, preset) = (state.project.clone(), state.style_presets.get(&p.name).cloned());
        // Nothing is open, or the look was deleted meanwhile
        let (Some(project), Some(preset)) = (project, preset) else {
            return ctx.write::<StudioState, _>(|s| s.say("studio-preset-missing"));
        };
        let mut project = project.as_ref().clone();
        project.editor.apply_look(&preset.look);
        ctx.write::<StudioState, _>(|s| s.notice = None)?;
        crate::edit::commit(ctx, project, false)
    }
}

/// Parameters of `studio.preset_written`.
#[derive(Deserialize, Serialize)]
pub struct WrittenParams {
    /// The file has the list.
    pub written: bool,
}

/// The file was written, or not.
pub struct Written;

impl Command for Written {
    const ID: &'static str = "studio.preset_written";
    type Params = WrittenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Job],
            ..CommandMeta::new("cmd.studio.preset_written")
        }
    }

    fn run(ctx: &mut Ctx, p: WrittenParams) -> Result<(), CommandError> {
        // A look that would be gone after a restart must not look saved
        if !p.written {
            ctx.write::<StudioState, _>(|s| s.say("studio-preset-not-saved"))?;
        }
        Ok(())
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<Save>()?;
    ins.command::<Delete>()?;
    ins.command::<Apply>()?;
    ins.command::<Written>()
}
