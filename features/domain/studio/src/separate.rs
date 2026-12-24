//! Separates a clip from its sound: what the clip plays becomes a file, which lies under the silent clip as a sound of its own.
//!
//! Original: none (deviation X19, plan v8 U-31).

use crate::commands::{StudioEnv, StudioState, chosen_ffmpeg};
use crate::decode::FrameSource;
use crate::export::clip_sound;
use crate::insert::{InsertError, free_name};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_ffmpeg::build_sound_args;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_platform::fs::FileSystem;
use sx_platform::process::{ProcessRunner, SpawnRequest};
use sx_studio_model::{Project, timeline_duration};

/// Writes what the clip `id` plays, as loud and fast as it plays it; answers the file. `None` when the clip has no sound.
///
/// # Errors
/// [`InsertError`].
pub fn write_clip_sound(
    runner: &Arc<dyn ProcessRunner>,
    fs: &dyn FileSystem,
    ffmpeg: &str,
    project: &Project,
    id: &str,
) -> Result<Option<String>, InsertError> {
    let source = FrameSource::open(Arc::clone(runner), ffmpeg, Path::new(&project.video_path))?;
    // Nothing to separate from a silent recording or a clip that is gone
    let Some((sound, length)) = clip_sound(project, &source, id) else {
        return Ok(None);
    };
    let output = free_name(fs, &project.video_path, "sound", "m4a")?;
    let unfinished = output.with_extension("part");
    let request = SpawnRequest {
        program: ffmpeg.to_owned(),
        args: build_sound_args(&sound, length, &unfinished.to_string_lossy()),
        ..SpawnRequest::default()
    };
    let ended = runner.spawn(request)?.wait()?;
    // Half a file is of no use
    if ended.code != Some(0) {
        let _ = fs.delete(&unfinished);
        let said = String::from_utf8_lossy(&ended.stderr);
        // The last line of FFmpeg says what went wrong
        return Err(InsertError::Encoder(
            said.lines().last().unwrap_or_default().to_owned(),
        ));
    }
    fs.rename(&unfinished, &output)?;
    Ok(Some(output.to_string_lossy().into_owned()))
}

/// Parameters of `studio.separate_audio`.
#[derive(Deserialize, Serialize)]
pub struct SeparateParams {
    /// The clip.
    pub id: String,
}

/// Separates a clip from its sound.
pub struct Separate;

impl Command for Separate {
    const ID: &'static str = "studio.separate_audio";
    type Params = SeparateParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.separate_audio")
    }

    fn run(ctx: &mut Ctx, p: SeparateParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        let run = state.opens;
        // Nothing is open
        let Some(project) = state.project.clone() else {
            return Err(CommandError::InvalidParams("no recording is open".to_owned()));
        };
        // The sound is written by a job
        let env = ctx.read::<StudioEnv>()?.clone();
        let chosen = ctx.read::<AppConfigView>().ok().and_then(chosen_ffmpeg);
        ctx.write::<StudioState, _>(|s| s.notice = None)?;
        let answer = move |id: &str, path: Option<String>| CommandRequest {
            id: "studio.separated".into(),
            params: json!({ "run": run, "id": id, "path": path }),
        };
        let failure = answer(&p.id, None);
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "studio.separate_audio",
            run: Box::new(move |_env| {
                let hub = &env.hub;
                let path = (hub.ffmpeg)(chosen.as_deref()).and_then(|ffmpeg| {
                    let written = write_clip_sound(&hub.process, &*hub.fs, &ffmpeg, &project, &p.id);
                    written.ok().flatten()
                });
                answer(&p.id, path)
            }),
            failure,
        });
        Ok(())
    }
}

/// Parameters of `studio.separated`.
#[derive(Deserialize, Serialize)]
pub struct SeparatedParams {
    /// The `opens` it belongs to.
    pub run: u64,
    /// The clip.
    pub id: String,
    /// The file with its sound.
    pub path: Option<String>,
}

/// The sound of the clip is written.
pub struct Separated;

impl Command for Separated {
    const ID: &'static str = "studio.separated";
    type Params = SeparatedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Job],
            ..CommandMeta::new("cmd.studio.separated")
        }
    }

    fn run(ctx: &mut Ctx, p: SeparatedParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        // Another recording was opened meanwhile
        let Some(project) = state.project.clone().filter(|_| state.opens == p.run) else {
            return Ok(());
        };
        let mut project = project.as_ref().clone();
        let source = ctx.read::<StudioEnv>()?.hub.recording();
        let total = timeline_duration(&project.editor.clips, source.map_or(0, |(length, _)| length));
        let sound = p
            .path
            .and_then(|path| project.editor.separate_audio(&p.id, &path, total).ok());
        // The clip has no sound, or it was deleted while FFmpeg worked
        let Some(sound) = sound else {
            return ctx.write::<StudioState, _>(|s| s.say("studio-separate-failed"));
        };
        ctx.write::<StudioState, _>(|s| s.selection.audio = Some(sound))?;
        crate::edit::commit(ctx, project, false)
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<Separate>()?;
    ins.command::<Separated>()
}
