//! The user's keys of the editor and the marks that one of them sets.
//!
//! Original: none (deviation X19, plan v8 U-36).

use crate::commands::{StudioEnv, StudioState};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_hotkeys_model::{EditorAction, EditorKey, EditorShortcuts};
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};

/// The name of the file in the personal folder.
pub const SHORTCUTS_FILE: &str = "StudioShortcuts.json";

/// Changes the keys, shows them and writes the file. `change` answers whether anything changed.
fn change(ctx: &mut Ctx, change: impl FnOnce(&mut EditorShortcuts) -> bool) -> Result<(), CommandError> {
    let env = ctx.read::<StudioEnv>()?.clone();
    let changed = env.shortcuts.change(change);
    let keys = Arc::new(env.shortcuts.get());
    ctx.write::<StudioState, _>(|s| {
        s.shortcuts = keys;
        s.notice = None;
        // The dialog names the owner of the key; this is for everyone else
        if !changed {
            s.say("studio-key-taken");
        }
    })?;
    // The file is as it was
    if !changed {
        return Ok(());
    }
    let answer = |written: bool| CommandRequest {
        id: KeysWritten::ID.into(),
        params: json!({ "written": written }),
    };
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: None,
        group: None,
        name: "studio.keys_write",
        run: Box::new(move |_env| answer(env.shortcuts.write(&*env.hub.fs))),
        failure: answer(false),
    });
    Ok(())
}

/// Parameters of `studio.set_key`.
#[derive(Deserialize, Serialize)]
pub struct KeyParams {
    /// The action.
    pub action: EditorAction,
    /// Its new key.
    pub key: EditorKey,
}

/// Gives an action another key.
pub struct SetKey;

impl Command for SetKey {
    const ID: &'static str = "studio.set_key";
    type Params = KeyParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.set_key")
    }

    fn run(ctx: &mut Ctx, p: KeyParams) -> Result<(), CommandError> {
        change(ctx, |keys| keys.set(p.action, p.key).is_ok())
    }
}

/// Parameters of a command without any.
#[derive(Deserialize, Serialize)]
pub struct NoKey {}

/// Gives every action its first key.
pub struct ResetKeys;

impl Command for ResetKeys {
    const ID: &'static str = "studio.reset_keys";
    type Params = NoKey;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.reset_keys")
    }

    fn run(ctx: &mut Ctx, _p: NoKey) -> Result<(), CommandError> {
        change(ctx, |keys| {
            *keys = EditorShortcuts::default();
            true
        })
    }
}

/// Parameters of `studio.keys_written`.
#[derive(Deserialize, Serialize)]
pub struct KeysWrittenParams {
    /// The file has the keys.
    pub written: bool,
}

/// The file was written, or not.
pub struct KeysWritten;

impl Command for KeysWritten {
    const ID: &'static str = "studio.keys_written";
    type Params = KeysWrittenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Job],
            ..CommandMeta::new("cmd.studio.keys_written")
        }
    }

    fn run(ctx: &mut Ctx, p: KeysWrittenParams) -> Result<(), CommandError> {
        // A key that is the old one again after a restart must not look saved
        if !p.written {
            ctx.write::<StudioState, _>(|s| s.say("studio-keys-not-saved"))?;
        }
        Ok(())
    }
}

/// Parameters of `studio.mark`.
#[derive(Deserialize, Serialize)]
pub struct MarkParams {
    /// The time on the timeline.
    pub at: i64,
}

/// Marks a time on the timeline, or takes the mark there away. Marks last until another recording is opened.
pub struct Mark;

impl Command for Mark {
    const ID: &'static str = "studio.mark";
    type Params = MarkParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.mark")
    }

    fn run(ctx: &mut Ctx, p: MarkParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| {
            let count = s.marks.len();
            s.marks.retain(|mark| *mark != p.at);
            // There was none here
            if s.marks.len() == count {
                s.marks.push(p.at);
            }
        })
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<SetKey>()?;
    ins.command::<ResetKeys>()?;
    ins.command::<KeysWritten>()?;
    ins.command::<Mark>()
}
