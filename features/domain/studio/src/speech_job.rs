//! Captions from speech as background jobs: the question before a download, the download, and the captions in the project.
//!
//! Original: none (deviation X19, plan v8 U-37).

use crate::commands::{NoParams, StudioEnv, StudioState, StudioStatus, chosen_ffmpeg};
use crate::edit::change;
use crate::jobs::Either;
use crate::speech::{Model, SpeechError};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_studio_model::CaptionCue;

/// What would be downloaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wanted {
    /// All bytes.
    pub bytes: u64,
    /// The engine is part of it.
    pub program: bool,
}

/// What the running job tells the window.
#[derive(Debug, Default)]
pub struct SpeechShared {
    /// Percent of the download; above 100 it is done and the engine listens.
    percent: AtomicU32,
    cancel: Mutex<CancelToken>,
    /// The `opens` and the captions, until `studio.speech_made` takes them.
    heard: Mutex<Option<(u64, Vec<CaptionCue>)>>,
}

/// The lock, also after a panic elsewhere: the value is valid after every statement.
fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl SpeechShared {
    /// Percent of the download, or `None` while the engine listens.
    pub fn percent(&self) -> Option<u32> {
        Some(self.percent.load(Ordering::Relaxed)).filter(|percent| *percent <= 100)
    }

    /// Notes how far the download is; `None` when it is done.
    pub fn set_percent(&self, percent: Option<u32>) {
        self.percent.store(percent.unwrap_or(u32::MAX), Ordering::Relaxed);
    }
}

/// Captions from speech, as the window shows them.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SpeechState {
    /// The chosen model.
    pub model: Model,
    /// The user chose it.
    #[serde(skip)]
    pub picked: bool,
    /// Whether [`Model::Base`] and [`Model::Small`] are on this computer.
    pub models: [bool; 2],
    /// A download waits for the user's yes.
    pub asked: Option<Wanted>,
    /// Captions are being made.
    pub running: bool,
    /// How far they are.
    #[serde(skip)]
    pub shared: Arc<SpeechShared>,
}

impl SpeechState {
    /// Whether the chosen model is on this computer.
    pub fn has_model(&self) -> bool {
        let [base, small] = self.models;
        // As they are listed
        match self.model {
            Model::Base => base,
            Model::Small => small,
        }
    }
}

/// Looks which models are there.
pub(crate) fn look(ctx: &mut Ctx) -> Result<(), CommandError> {
    let env = ctx.read::<StudioEnv>()?.clone();
    // A build without a folder has no models
    let Some(tools) = env.speech else {
        return Ok(());
    };
    let answer = |models: [bool; 2]| CommandRequest {
        id: Looked::ID.into(),
        params: json!({ "models": models }),
    };
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: None,
        group: None,
        name: "studio.speech_look",
        run: Box::new(move |_env| {
            answer([Model::Base, Model::Small].map(|model| tools.has_model(&*env.hub.fs, model)))
        }),
        failure: answer([false; 2]),
    });
    Ok(())
}

/// Parameters of `studio.speech_looked`.
#[derive(Deserialize, Serialize)]
pub struct LookedParams {
    /// Which models are there.
    pub models: [bool; 2],
}

/// The models were looked for.
pub struct Looked;

impl Command for Looked {
    const ID: &'static str = "studio.speech_looked";
    type Params = LookedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Job],
            ..CommandMeta::new("cmd.studio.speech_looked")
        }
    }

    fn run(ctx: &mut Ctx, p: LookedParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| {
            s.speech.models = p.models;
            // Until the user chooses, the one that is there is offered
            if !s.speech.picked && p.models == [false, true] {
                s.speech.model = Model::Small;
            }
        })
    }
}

/// Parameters of `studio.speech_model`.
#[derive(Deserialize, Serialize)]
pub struct ModelParams {
    /// The model to use.
    pub model: Model,
}

/// Chooses the model.
pub struct PickModel;

impl Command for PickModel {
    const ID: &'static str = "studio.speech_model";
    type Params = ModelParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.speech_model")
    }

    fn run(ctx: &mut Ctx, p: ModelParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| {
            s.speech.model = p.model;
            s.speech.picked = true;
        })
    }
}

/// Parameters of `studio.speech_make`.
#[derive(Deserialize, Serialize)]
pub struct MakeParams {
    /// The user agreed to the download.
    #[serde(default)]
    pub download: bool,
}

/// Makes captions from the speech of the open recording.
pub struct Make;

impl Command for Make {
    const ID: &'static str = "studio.speech_make";
    type Params = MakeParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.speech_make")
    }

    fn run(ctx: &mut Ctx, p: MakeParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        let env = ctx.read::<StudioEnv>()?.clone();
        // An open recording, and one at a time
        let (Some(project), StudioStatus::Ready, false, Some(tools)) = (
            state.project.clone(),
            state.status,
            state.speech.running,
            env.speech.clone(),
        ) else {
            // The button is off in this state, so only a script gets here
            return Err(CommandError::InvalidParams(
                "no recording is open, or captions are being made".to_owned(),
            ));
        };
        let (run, model, shared) = (state.opens, state.speech.model, Arc::clone(&state.speech.shared));
        let chosen = ctx.read::<AppConfigView>().ok().and_then(chosen_ffmpeg);
        let token = CancelToken::default();
        *lock(&shared.cancel) = token.clone();
        shared.set_percent(Some(0));
        ctx.write::<StudioState, _>(|s| {
            s.speech.running = true;
            s.speech.asked = None;
            s.notice = None;
        })?;
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "studio.speech_make",
            run: Box::new(move |job_env| {
                let hub = &env.hub;
                let system = (&hub.process, &*hub.fs);
                let has_program = tools.find_program(system.1).is_some();
                let has_model = tools.has_model(system.1, model);
                // It cannot be had, so the model would be of no use
                if !has_program && tools.program.is_none() {
                    return made(Some(SpeechError::NoProgram.key()), None);
                }
                // The user is asked first
                if !p.download && !(has_program && has_model) {
                    let program = tools.program.as_ref().filter(|_| !has_program);
                    let model = (!has_model).then(|| tools.part(model));
                    let bytes = program.map_or(0, |program| program.archive.bytes)
                        + model.map_or(0, |model| model.bytes);
                    let program = program.is_some();
                    // The window shows the question
                    return made(None, Some(Wanted { bytes, program }));
                }
                let cancel = Either(job_env.cancel, &token);
                let cues = tools
                    .install(system, model, &cancel, &|percent| {
                        shared.set_percent(Some(percent));
                        // The window shows how far it is
                        hub.wake();
                    })
                    .and_then(|()| {
                        shared.set_percent(None);
                        hub.wake();
                        let ffmpeg = (hub.ffmpeg)(chosen.as_deref())
                            .ok_or_else(|| SpeechError::Engine("FFmpeg was not found".to_owned()))?;
                        let tracks = hub.footage().unwrap_or_default().1;
                        let language = project.editor.caption_settings.language.as_str();
                        let sound = (project.video_path.as_str(), tracks.as_slice());
                        tools.listen(system, &ffmpeg, sound, (model, language), &cancel)
                    });
                // What was said does not go through the command
                match cues {
                    Ok(cues) => {
                        *lock(&shared.heard) = Some((run, cues));
                        made(None, None)
                    }
                    Err(error) => made(Some(error.key()), None),
                }
            }),
            failure: made(Some("studio-speech-failed"), None),
        });
        Ok(())
    }
}

/// The answer of the job.
fn made(failure: Option<&str>, asked: Option<Wanted>) -> CommandRequest {
    CommandRequest {
        id: Made::ID.into(),
        params: json!({ "failure": failure, "asked": asked }),
    }
}

/// Parameters of `studio.speech_made`.
#[derive(Deserialize, Serialize)]
pub struct MadeParams {
    /// The key of the text that says why there are none.
    pub failure: Option<String>,
    /// What has to be downloaded first.
    pub asked: Option<Wanted>,
}

/// The texts a job can end with.
const FAILURES: [&str; 7] = [
    "studio-speech-cancelled",
    "studio-speech-network",
    "studio-speech-damaged",
    "studio-speech-disk",
    "studio-speech-no-program",
    "studio-speech-no-sound",
    "studio-speech-failed",
];

/// The captions are there, or not.
pub struct Made;

impl Command for Made {
    const ID: &'static str = "studio.speech_made";
    type Params = MadeParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Job],
            ..CommandMeta::new("cmd.studio.speech_made")
        }
    }

    fn run(ctx: &mut Ctx, p: MadeParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        let opens = state.opens;
        let heard = lock(&state.speech.shared.heard).take();
        let failure = p
            .failure
            .and_then(|key| FAILURES.into_iter().find(|known| *known == key));
        ctx.write::<StudioState, _>(|s| {
            s.speech.running = false;
            s.speech.asked = p.asked;
        })?;
        // A download may have brought the model
        look(ctx)?;
        let say = |ctx: &mut Ctx, key| ctx.write::<StudioState, _>(|s| s.say(key));
        // One ending each
        match (failure, heard) {
            (Some(key), _) => say(ctx, key),
            // It waits for the user
            (None, None) => Ok(()),
            // Another recording was opened meanwhile
            (None, Some((run, _))) if run != opens => say(ctx, "studio-speech-other"),
            (None, Some((_, cues))) if cues.is_empty() => say(ctx, "studio-speech-nothing"),
            (None, Some((_, cues))) => {
                // One step of the history: undo brings the old ones back
                change(ctx, false, |editor, _, selection| {
                    editor.captions = cues;
                    editor.caption_settings.enabled = true;
                    let mut selection = selection.clone();
                    // The selected one may be gone
                    selection.caption = None;
                    Ok(Some(selection))
                })
                .map(|_| ())
            }
        }
    }
}

/// Stops the download or the engine, or says no to the download.
pub struct Cancel;

impl Command for Cancel {
    const ID: &'static str = "studio.speech_cancel";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.speech_cancel")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| {
            s.speech.asked = None;
            lock(&s.speech.shared.cancel).cancel();
        })
    }
}

/// Deletes the chosen model from this computer; it can be downloaded again.
pub struct Delete;

impl Command for Delete {
    const ID: &'static str = "studio.speech_delete";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.speech_delete")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let env = ctx.read::<StudioEnv>()?.clone();
        let speech = &ctx.read::<StudioState>()?.speech;
        let model = speech.model;
        // The engine reads it
        let (false, Some(tools)) = (speech.running, env.speech.clone()) else {
            return Err(CommandError::InvalidParams("captions are being made".to_owned()));
        };
        // Nothing else may use it meanwhile
        ctx.write::<StudioState, _>(|s| s.speech.running = true)?;
        let answer = |failure: Option<&str>| made(failure, None);
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "studio.speech_delete",
            run: Box::new(move |_env| {
                let gone = env.hub.fs.delete(&tools.model_path(model));
                answer(gone.err().map(|_| "studio-speech-disk"))
            }),
            failure: answer(Some("studio-speech-disk")),
        });
        Ok(())
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // The answers of the jobs and what the window asks
    ins.command::<Looked>()?;
    ins.command::<PickModel>()?;
    ins.command::<Make>()?;
    ins.command::<Made>()?;
    ins.command::<Cancel>()?;
    ins.command::<Delete>()
}
