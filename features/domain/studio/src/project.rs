//! The project as a file: save, autosave, the question before something is lost, and a recording that is not where it was.
//!
//! Original: none (deviation X19, plan v8 U-39).

use crate::commands::{NoParams, StudioEnv, StudioState, StudioStatus, chosen_ffmpeg};
use crate::files::{FileUse, length_of};
use crate::hub::StudioHub;
use crate::library::{keep_picture, plan_picture, remember};
use crate::open::{PROJECT, RECORDLY, display_name, is_project};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_kernel::effects::Effect;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::scheduler::TimerKey;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_platform::fs::FileSystem;
use sx_studio_model::Project;

/// How long a change of a named project waits for its save. Cited: `$RL` `projectAutosave.ts:1`.
pub const AUTOSAVE: Duration = Duration::from_millis(300);
/// The folder the save dialog begins with, in the personal folder.
pub const PROJECTS: &str = "StudioProjects";
/// How much another recording may be longer or shorter than the lost one (plan U-39).
const LENGTH_TOLERANCE_MS: i64 = 1000;
/// The title of the file dialogs.
const TITLE: &str = "ShareX - Studio";

/// Where the user goes from the open project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leave {
    /// The window closes.
    Close,
    /// The app ends.
    Quit,
    /// Something else is opened; `None` is Home.
    Open(Option<String>),
}

/// How the open project and its file stand.
#[derive(Clone, Debug, Default, Serialize)]
pub struct FileState {
    /// The project file; an unnamed project has none.
    #[serde(skip)]
    pub path: Option<PathBuf>,
    /// The project as it was opened or saved last.
    #[serde(skip)]
    pub saved: Option<Arc<Project>>,
    /// The project a save writes now. There is one at a time.
    #[serde(skip)]
    pub writing: Option<Arc<Project>>,
    /// The next save is planned.
    pub planned: bool,
    /// The last save failed.
    pub failed: bool,
    /// What waits until the project is saved or given up.
    #[serde(skip)]
    pub leaving: Option<Leave>,
    /// The user is asked what to do with the changes.
    pub asking: bool,
    /// What `studio.open` was asked for.
    #[serde(skip)]
    pub opened: Option<String>,
    /// How often the window was asked to close; it does when this grows.
    pub closes: u64,
    /// The app may end now.
    pub quits: bool,
}

impl StudioState {
    /// Something was changed since the project was opened or saved.
    pub fn is_changed(&self) -> bool {
        // Every change makes a new project
        match (&self.project, &self.file.saved) {
            (Some(now), Some(saved)) => !Arc::ptr_eq(now, saved),
            _ => false,
        }
    }

    /// Closing the window has to ask, or save, first: the project has no name or was changed.
    pub fn holds_window(&self) -> bool {
        self.project.is_some() && (self.file.path.is_none() || self.is_changed())
    }
}

/// The text of the project file at `path`. A recording in the same folder is named without its folder, so both can be moved
/// together.
fn file_text(project: &Project, history: Option<Value>, source_ms: i64, path: &Path) -> Option<String> {
    let video = Path::new(&project.video_path);
    let mut stored = project.clone();
    // Only the name stays
    if video.parent() == path.parent()
        && let Some(name) = video.file_name()
    {
        stored.video_path = name.to_string_lossy().into_owned();
    }
    stored.source_ms = source_ms;
    stored.history = history;
    stored.to_json().ok()
}

/// Writes the project now, unless a save is still on its way; its end starts the next one.
fn begin_write(ctx: &mut Ctx) -> Result<(), CommandError> {
    let state = ctx.read::<StudioState>()?;
    let (run, file) = (state.opens, &state.file);
    // One save at a time, and only a named project has a file
    let (Some(project), Some(path), None) = (state.project.clone(), file.path.clone(), &file.writing) else {
        // Nothing starts
        return Ok(());
    };
    let env = ctx.read::<StudioEnv>()?.clone();
    let history = env
        .history()
        .as_ref()
        .and_then(sx_studio_model::History::to_value);
    let source_ms = env.hub.recording().map_or(0, |(length, _)| length);
    let written = Arc::clone(&project);
    ctx.write::<StudioState, _>(|s| s.file.writing = Some(written))?;
    let done = move |ok: bool| CommandRequest {
        id: Saved::ID.into(),
        params: json!({ "run": run, "ok": ok }),
    };
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: None,
        group: None,
        name: "studio.save",
        run: Box::new(move |_env| {
            let text = file_text(&project, history, source_ms, &path);
            done(text.is_some_and(|text| env.hub.fs.write_atomic(&path, text.as_bytes(), false).is_ok()))
        }),
        failure: done(false),
    });
    Ok(())
}

/// Plans the next save of a named project. Changes in the meantime join it.
pub(crate) fn plan_save(ctx: &mut Ctx) -> Result<(), CommandError> {
    let state = ctx.read::<StudioState>()?;
    // A planned save writes this change too
    if state.file.path.is_none() || state.file.planned || !state.is_changed() {
        return Ok(());
    }
    ctx.write::<StudioState, _>(|s| s.file.planned = true)?;
    let then = CommandRequest {
        id: Autosave::ID.into(),
        params: json!({}),
    };
    ctx.schedule(TimerKey(Autosave::ID.to_owned()), AUTOSAVE, then);
    Ok(())
}

/// The planned save.
pub struct Autosave;

impl Command for Autosave {
    const ID: &'static str = "studio.autosave";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            // The timer fires it
            origins: &Origin::ALL,
            reaction_safe: true,
            ..CommandMeta::new("cmd.studio.autosave")
        }
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| s.file.planned = false)?;
        // Saved by hand in the meantime
        if !ctx.read::<StudioState>()?.is_changed() {
            return Ok(());
        }
        begin_write(ctx)
    }
}

/// Parameters of `studio.save`.
#[derive(Deserialize, Serialize)]
pub struct SaveParams {
    /// Ask for a name although the project has one.
    #[serde(default, rename = "as")]
    pub save_as: bool,
}

/// Saves the project; one without a name asks for it.
pub struct Save;

impl Command for Save {
    const ID: &'static str = "studio.save";
    type Params = SaveParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.save")
    }

    fn run(ctx: &mut Ctx, p: SaveParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        // Nothing is open
        if state.project.is_none() {
            return Ok(());
        }
        // A name is needed once
        if state.file.path.is_none() || p.save_as {
            ask_name(ctx)
        } else {
            begin_write(ctx)
        }
    }
}

/// The dialogs of the desktop; a build without windows has none.
fn dialogs(ctx: &Ctx) -> Result<Option<Arc<dyn Dialogs>>, CommandError> {
    let desktop = &ctx.read::<StudioEnv>()?.desktop;
    Ok(desktop.as_ref().map(|desktop| Arc::clone(&desktop.dialogs)))
}

/// Asks where the project goes.
fn ask_name(ctx: &mut Ctx) -> Result<(), CommandError> {
    // Without a dialog there is no name
    let Some(dialogs) = dialogs(ctx)? else {
        return Ok(());
    };
    let state = ctx.read::<StudioState>()?;
    let run = state.opens;
    let env = ctx.read::<StudioEnv>()?;
    let (fs, projects) = (Arc::clone(&env.hub.fs), env.projects.clone());
    // Save As begins where the project is
    let known = state.file.path.as_deref().and_then(Path::parent);
    let folder = known.map(Path::to_path_buf).or(projects);
    let options = FileDialogOptions {
        title: TITLE.to_owned(),
        directory: folder.clone(),
        extensions: vec![PROJECT.trim_start_matches('.').to_owned()],
        file_name: Some(format!("{}{PROJECT}", state.name)),
    };
    // The dialog waits for the user, so it does not hold the engine
    ctx.effect(Effect {
        name: "studio.save",
        run: Box::new(move |_env| {
            // The dialog can only begin in a folder that is there
            if let Some(folder) = folder {
                let _ = fs.create_dir_all(&folder);
            }
            let path = dialogs.save_file(&options).ok().flatten();
            Some(CommandRequest {
                id: SaveTo::ID.into(),
                params: json!({ "run": run, "path": path.map(|path| path.to_string_lossy().into_owned()) }),
            })
        }),
        failure: None,
    });
    Ok(())
}

/// Metadata of a command only a finished job may send.
fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: &[Origin::Job],
        ..CommandMeta::new(label)
    }
}

/// Parameters of `studio.save_to`.
#[derive(Deserialize, Serialize)]
pub struct SaveToParams {
    /// The opening the name was asked for.
    pub run: u64,
    /// The file; `None` when the dialog was cancelled.
    pub path: Option<String>,
}

/// The project got a name.
pub struct SaveTo;

impl Command for SaveTo {
    const ID: &'static str = "studio.save_to";
    type Params = SaveToParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.studio.save_to")
    }

    fn run(ctx: &mut Ctx, p: SaveToParams) -> Result<(), CommandError> {
        // Another project was opened while the dialog was there
        if ctx.read::<StudioState>()?.opens != p.run {
            return Ok(());
        }
        // No name, so the project stays open as it is
        let Some(path) = p.path else {
            return ctx.write::<StudioState, _>(|s| s.file.leaving = None);
        };
        // Some systems leave the ending to the app
        let path = if is_project(&path) { path } else { path + PROJECT };
        ctx.write::<StudioState, _>(|s| {
            s.name = display_name(&path);
            s.file.path = Some(PathBuf::from(path));
            // The new file holds nothing yet, whatever the old one does
            s.file.saved = Some(Arc::default());
        })?;
        remember(ctx)?;
        begin_write(ctx)
    }
}

/// Parameters of `studio.saved`.
#[derive(Deserialize, Serialize)]
pub struct SavedParams {
    /// The opening the save belongs to.
    pub run: u64,
    /// The file is written.
    pub ok: bool,
}

/// A save ended.
pub struct Saved;

impl Command for Saved {
    const ID: &'static str = "studio.saved";
    type Params = SavedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.studio.saved")
    }

    fn run(ctx: &mut Ctx, p: SavedParams) -> Result<(), CommandError> {
        // The save of a project that is not open any more
        if ctx.read::<StudioState>()?.opens != p.run {
            return Ok(());
        }
        ctx.write::<StudioState, _>(|s| {
            let written = s.file.writing.take();
            // Said once, not at every tick while the disk is full
            if !p.ok && !s.file.failed {
                s.say("studio-save-failed");
            }
            s.file.failed = !p.ok;
            // What was changed meanwhile is still to be saved
            if p.ok {
                s.file.saved = written;
            }
        })?;
        // The card of the project shows what was saved
        if p.ok {
            plan_picture(ctx);
        }
        let state = ctx.read::<StudioState>()?;
        // Nobody waits: the next tick takes what is left, also after a failure
        if state.file.leaving.is_none() {
            return plan_save(ctx);
        }
        // Whoever leaves goes on once everything is saved, and decides when it cannot be
        match (p.ok, state.is_changed()) {
            (true, false) => finish_leaving(ctx),
            (true, true) => begin_write(ctx),
            (false, _) => ctx.write::<StudioState, _>(|s| s.file.asking = true),
        }
    }
}

/// Leaves the open project for `to`; saves or asks first.
pub(crate) fn leave(ctx: &mut Ctx, to: Leave) -> Result<(), CommandError> {
    let state = ctx.read::<StudioState>()?;
    let must_ask = state.file.path.is_none() || state.file.failed;
    ctx.write::<StudioState, _>(|s| {
        s.file.leaving = Some(to);
        s.file.asking = must_ask;
        // The end that was allowed once may have been called off elsewhere
        s.file.quits = false;
    })?;
    // The last change of a named project is saved without a question
    if must_ask { Ok(()) } else { begin_write(ctx) }
}

/// Goes where the user wanted to go. The project is saved or given up.
fn finish_leaving(ctx: &mut Ctx) -> Result<(), CommandError> {
    // The preview is gone after this
    keep_picture(ctx)?;
    let to = ctx.write::<StudioState, _>(|s| {
        s.file.asking = false;
        // Nothing is held back any more
        s.file.saved.clone_from(&s.project);
        s.file.leaving.take()
    })?;
    // One way each
    match to {
        Some(Leave::Close) => {
            ctx.read::<StudioEnv>()?.hub.close();
            ctx.write::<StudioState, _>(|s| {
                // The window that comes back shows Home
                s.project = None;
                s.status = StudioStatus::Home;
                s.name.clear();
                s.file = FileState {
                    closes: s.file.closes + 1,
                    ..FileState::default()
                };
            })
        }
        Some(Leave::Quit) => ctx.write::<StudioState, _>(|s| s.file.quits = true),
        Some(Leave::Open(path)) => {
            ctx.enqueue(CommandRequest {
                id: "studio.open".into(),
                params: json!({ "path": path }),
            });
            Ok(())
        }
        None => Ok(()),
    }
}

/// How the window or the app wants to end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LeaveKind {
    /// The window closes.
    Close,
    /// The app ends.
    Quit,
}

/// Parameters of `studio.leave`.
#[derive(Deserialize, Serialize)]
pub struct LeaveParams {
    /// How.
    pub to: LeaveKind,
}

/// The window is closed or the app ended while the project is not saved.
pub struct LeaveProject;

impl Command for LeaveProject {
    const ID: &'static str = "studio.leave";
    type Params = LeaveParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.leave")
    }

    fn run(ctx: &mut Ctx, p: LeaveParams) -> Result<(), CommandError> {
        // Each has its own end
        let to = match p.to {
            LeaveKind::Close => Leave::Close,
            LeaveKind::Quit => Leave::Quit,
        };
        leave(ctx, to)
    }
}

/// The answers to "save the changes?".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    /// Save, then go on.
    Save,
    /// Go on without the changes.
    Discard,
    /// Stay.
    Cancel,
}

/// Parameters of `studio.answer_leave`.
#[derive(Deserialize, Serialize)]
pub struct AnswerParams {
    /// The button.
    pub choice: Choice,
}

/// The user answered.
pub struct AnswerLeave;

impl Command for AnswerLeave {
    const ID: &'static str = "studio.answer_leave";
    type Params = AnswerParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.answer_leave")
    }

    fn run(ctx: &mut Ctx, p: AnswerParams) -> Result<(), CommandError> {
        let named = ctx.read::<StudioState>()?.file.path.is_some();
        ctx.write::<StudioState, _>(|s| s.file.asking = false)?;
        // One way each; a cancelled name dialog also stays
        match p.choice {
            Choice::Save if named => begin_write(ctx),
            Choice::Save => ask_name(ctx),
            Choice::Discard => finish_leaving(ctx),
            Choice::Cancel => ctx.write::<StudioState, _>(|s| s.file.leaving = None),
        }
    }
}

/// Asks for a project, a recording or a video and opens it.
pub struct OpenDialog;

impl Command for OpenDialog {
    const ID: &'static str = "studio.open_dialog";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.open_dialog")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        // Without a dialog there is nothing to choose
        let Some(dialogs) = dialogs(ctx)? else {
            return Ok(());
        };
        let projects = ctx.read::<StudioEnv>()?.projects.clone();
        let own = [PROJECT, RECORDLY].map(|end| end.trim_start_matches('.').to_owned());
        let videos = FileUse::Webcam.extensions().iter().map(|one| (*one).to_owned());
        let options = FileDialogOptions {
            title: TITLE.to_owned(),
            directory: projects,
            extensions: own.into_iter().chain(videos).collect(),
            file_name: None,
        };
        ctx.effect(Effect {
            name: "studio.open_dialog",
            run: Box::new(move |_env| {
                let path = dialogs.open_files(&options).ok()?.into_iter().next()?;
                Some(CommandRequest {
                    id: "studio.open".into(),
                    params: json!({ "path": path.to_string_lossy() }),
                })
            }),
            failure: None,
        });
        Ok(())
    }
}

/// `length` is that of the recording the project was made with. An older file does not say it; then the recording must hold all the
/// footage that is used.
pub fn length_fits(project: &Project, length: i64) -> bool {
    let used = project.editor.clips.iter().map(sx_studio_model::Clip::source_end);
    // 0: the file does not say
    if project.source_ms > 0 {
        (length - project.source_ms).abs() <= LENGTH_TOLERANCE_MS
    } else {
        length + LENGTH_TOLERANCE_MS >= used.max().unwrap_or(0)
    }
}

/// Writes `video` into the project file; answers the text that says why not.
fn relink(
    hub: &StudioHub,
    chosen: Option<&str>,
    project_file: &Path,
    video: &Path,
) -> Result<(), &'static str> {
    let ffmpeg = (hub.ffmpeg)(chosen).ok_or("studio-failed-ffmpeg")?;
    let length = length_of(&hub.process, &ffmpeg, video).ok_or("studio-relink-unreadable")?;
    let fs: &dyn FileSystem = &*hub.fs;
    let text = fs.read(project_file).map_err(|_| "studio-failed-read")?;
    let mut project =
        Project::from_json(&String::from_utf8_lossy(&text)).map_err(|_| "studio-failed-read")?;
    // Another recording would leave the edits without footage
    if !length_fits(&project, length) {
        return Err("studio-relink-length");
    }
    project.video_path = video.to_string_lossy().into_owned();
    let history = project.history.take();
    let text = file_text(&project, history, length, project_file).ok_or("studio-save-failed")?;
    fs.write_atomic(project_file, text.as_bytes(), false)
        .map_err(|_| "studio-save-failed")
}

/// Asks where the missing recording is now.
pub struct Relink;

impl Command for Relink {
    const ID: &'static str = "studio.relink";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.relink")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        let run = state.opens;
        // Only a project without its recording has something to look for
        let (StudioStatus::Missing, Some(path)) = (state.status, state.file.opened.clone()) else {
            return Ok(());
        };
        // Without a dialog there is nothing to choose
        let Some(dialogs) = dialogs(ctx)? else {
            return Ok(());
        };
        let env = ctx.read::<StudioEnv>()?.clone();
        let chosen = ctx.read::<AppConfigView>().ok().and_then(chosen_ffmpeg);
        ctx.effect(Effect {
            name: "studio.relink",
            run: Box::new(move |_env| {
                let videos = FileUse::Webcam.extensions().iter().map(|one| (*one).to_owned());
                let options = FileDialogOptions {
                    title: TITLE.to_owned(),
                    directory: Path::new(&path).parent().map(Path::to_path_buf),
                    extensions: videos.collect(),
                    file_name: None,
                };
                let video = dialogs.open_files(&options).ok()?.into_iter().next()?;
                let problem = relink(&env.hub, chosen.as_deref(), Path::new(&path), &video).err();
                Some(CommandRequest {
                    id: Relinked::ID.into(),
                    params: json!({ "run": run, "problem": problem }),
                })
            }),
            failure: None,
        });
        Ok(())
    }
}

/// Parameters of `studio.relinked`.
#[derive(Deserialize, Serialize)]
pub struct RelinkedParams {
    /// The opening the recording was looked for.
    pub run: u64,
    /// The key of the text that says why the chosen file does not fit.
    pub problem: Option<String>,
}

/// A recording was chosen.
pub struct Relinked;

/// The texts of [`relink`].
const PROBLEMS: [&str; 5] = [
    "studio-relink-length",
    "studio-relink-unreadable",
    "studio-failed-ffmpeg",
    "studio-failed-read",
    "studio-save-failed",
];

impl Command for Relinked {
    const ID: &'static str = "studio.relinked";
    type Params = RelinkedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.studio.relinked")
    }

    fn run(ctx: &mut Ctx, p: RelinkedParams) -> Result<(), CommandError> {
        let state = ctx.read::<StudioState>()?;
        // Something else was opened while the dialog was there
        if state.opens != p.run {
            return Ok(());
        }
        let path = state.file.opened.clone();
        // The file fits: the project opens with it
        let Some(problem) = p.problem else {
            ctx.enqueue(CommandRequest {
                id: "studio.open".into(),
                params: json!({ "path": path }),
            });
            // Nothing went wrong
            return Ok(());
        };
        let known = PROBLEMS.into_iter().find(|one| *one == problem);
        ctx.write::<StudioState, _>(|s| s.say(known.unwrap_or("studio-relink-unreadable")))
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Saving, leaving and finding a moved recording
    ins.command::<Save>()?;
    ins.command::<SaveTo>()?;
    ins.command::<Saved>()?;
    ins.command::<Autosave>()?;
    ins.command::<LeaveProject>()?;
    ins.command::<AnswerLeave>()?;
    ins.command::<OpenDialog>()?;
    ins.command::<Relink>()?;
    ins.command::<Relinked>()
}
