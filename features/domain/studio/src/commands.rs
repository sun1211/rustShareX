//! The commands of the Studio editor (plan v8 K-08).

use crate::export_choices::ChoiceStore;
use crate::files::unpack_pictures;
use crate::hub::{CropOf, StudioHub};
use crate::insert::Combined;
use crate::jobs::{ExportShared, ExportStatus};
use crate::kept::Kept;
use crate::library::{LibraryEnv, LibraryState, remember, scan};
use crate::open::{RECORDLY, display_name, is_fresh, is_project, read_project};
use crate::presets::PresetStore;
use crate::project::{FileState, Leave, leave};
use crate::recordly_sound::join_sounds;
use crate::speech::SpeechTools;
use crate::speech_job::{self, SpeechState};
use crate::timeline_model::{Block, blocks};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_hotkeys_model::EditorShortcuts;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_platform::capture::WallpaperReader;
use sx_platform::dialogs::Dialogs;
use sx_platform::launcher::Launcher;
use sx_studio_model::{
    Clip, CopiedBlock, Editor, ExportPrefs, History, Project, Selection, StylePresets, suggest_zooms,
};

/// What the window shows instead of, or besides, the recording.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StudioStatus {
    /// No recording was asked for.
    #[default]
    Home,
    /// The recording is being read.
    Loading,
    /// The recording is open.
    Ready,
    /// The recording of the project is not where it was.
    Missing,
    /// It could not be opened; the key of the text that says why.
    Failed(&'static str),
}

impl StudioStatus {
    /// The name in the state view.
    fn name(self) -> &'static str {
        // One word per status
        match self {
            Self::Home => "home",
            Self::Loading => "loading",
            Self::Ready => "ready",
            Self::Missing => "missing",
            Self::Failed(_) => "failed",
        }
    }
}

impl Serialize for StudioStatus {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

/// The tools of the icon rail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    /// Background, frame, crop and ratio.
    #[default]
    Scene,
    /// The cursor.
    Cursor,
    /// The camera bubble.
    Webcam,
    /// Captions.
    Captions,
    /// Motion, presets and shortcuts.
    Settings,
}

/// The pill of the Studio (S-STU-01).
#[derive(Clone, Debug, Default, Serialize)]
pub struct HudState {
    /// It is on the screen. During a recording it is there in any case.
    pub open: bool,
    /// How often it was asked for; its choices start over when this grows.
    pub opens: u64,
    /// The task settings of the job that opened it; they may hold what the user typed.
    #[serde(skip)]
    pub settings: Value,
    /// The settings of a recording that waits for the answer whether it may go without clicks.
    #[serde(skip)]
    pub clicks_asked: Option<Value>,
}

/// What the window reads. Names and contents of the recording stay out of `state.inspect`.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioState {
    /// How often the window was asked for; it opens when this grows.
    pub opens: u64,
    /// What is open.
    pub status: StudioStatus,
    /// The tool of the rail.
    pub tool: Tool,
    /// Length of the recording.
    pub duration_ms: u64,
    /// Where the export is; it goes on when another recording is opened.
    pub export: ExportStatus,
    /// The pill.
    pub hud: HudState,
    /// The name in the header.
    #[serde(skip)]
    pub name: String,
    /// Its file.
    pub file: FileState,
    /// The open project.
    #[serde(skip)]
    pub project: Option<Arc<Project>>,
    /// What is selected on the timeline.
    pub selection: Selection,
    /// There is a step to take back.
    pub can_undo: bool,
    /// There is a step to do again.
    pub can_redo: bool,
    /// Another recording is being put into the timeline.
    pub inserting: bool,
    /// The key of the text that says why the last change was refused.
    pub notice: Option<&'static str>,
    /// How often something was said; the window shows it again when this grows.
    pub notices: u64,
    /// What the open crop editor cuts; the preview shows all of it.
    pub cropping: Option<CropOf>,
    /// The list of the keys is open.
    pub keys_open: bool,
    /// The export dialog is open.
    pub exporting: bool,
    /// What it offers first.
    pub export_prefs: ExportPrefs,
    /// Projects and recordings.
    pub library: LibraryState,
    /// Captions from speech.
    pub speech: SpeechState,
    /// The marked times of the timeline.
    pub marks: Vec<i64>,
    /// The keys of the editor.
    #[serde(skip)]
    pub shortcuts: Arc<EditorShortcuts>,
    /// The copied block; it may hold the user's words.
    #[serde(skip)]
    pub copied: Option<CopiedBlock>,
    /// The saved looks; their names are the user's words.
    #[serde(skip)]
    pub style_presets: Arc<StylePresets>,
}

impl StudioState {
    /// Tells the user something: the key of a text.
    pub fn say(&mut self, key: &'static str) {
        self.notice = Some(key);
        self.notices += 1;
    }
}

/// What the commands reach. Built by the feature; never written.
#[derive(Clone)]
pub struct StudioEnv {
    /// The preview and the platform behind it.
    pub hub: Arc<StudioHub>,
    /// What the last read found, until `studio.opened` takes it.
    found: Arc<Mutex<Option<Found>>>,
    /// The running export.
    pub export: Arc<ExportShared>,
    /// The steps of the open project.
    history: Arc<Mutex<Option<History>>>,
    /// What `studio.insert` made, until `studio.inserted` takes it.
    combined: Arc<Mutex<Option<Insertion>>>,
    /// The saved looks.
    pub(crate) presets: PresetStore,
    /// The keys of the editor.
    pub(crate) shortcuts: Kept<EditorShortcuts>,
    /// The choices of the export dialog.
    pub(crate) choices: ChoiceStore,
    /// Dialogs and the browser; a build without windows has neither.
    pub(crate) desktop: Option<Desktop>,
    /// The folder the project dialogs begin with.
    pub(crate) projects: Option<PathBuf>,
    /// The files of the library.
    pub(crate) library: LibraryEnv,
    /// The speech engine; a build without a folder has none.
    pub(crate) speech: Option<SpeechTools>,
}

/// What the Studio asks of the desktop.
#[derive(Clone)]
pub struct Desktop {
    /// Asks for files.
    pub dialogs: Arc<dyn Dialogs>,
    /// Opens pages.
    pub launcher: Arc<dyn Launcher>,
    /// Reads the desktop picture.
    pub wallpaper: Arc<dyn WallpaperReader>,
}

/// The `opens` an insertion belongs to, its place and the new file.
type Insertion = (u64, i64, Combined);

/// The result of reading a path: the project, its length and what the user should know about it.
type Opened = Result<(Project, u64, Option<&'static str>), StudioStatus>;

/// The answer to one `studio.open`.
struct Found {
    /// The `opens` it answers.
    run: u64,
    result: Opened,
}

impl StudioEnv {
    /// The environment over the hub.
    pub fn new(
        hub: Arc<StudioHub>,
        (presets, shortcuts, choices): (PresetStore, Kept<EditorShortcuts>, ChoiceStore),
        (desktop, projects, library): (Option<Desktop>, Option<PathBuf>, LibraryEnv),
    ) -> Self {
        Self {
            export: Arc::clone(&hub.export),
            hub,
            presets,
            shortcuts,
            choices,
            desktop,
            projects,
            library,
            speech: None,
            found: Arc::default(),
            history: Arc::default(),
            combined: Arc::default(),
        }
    }

    /// The steps of the open project.
    pub(crate) fn history(&self) -> MutexGuard<'_, Option<History>> {
        self.history.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps the new file until the kernel takes it.
    pub(crate) fn put_combined(&self, combined: Option<Insertion>) {
        *self.combined.lock().unwrap_or_else(PoisonError::into_inner) = combined;
    }

    /// Takes the new file.
    pub(crate) fn take_combined(&self) -> Option<Insertion> {
        self.combined
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Why the recording of `path` did not open: only a project can have lost it.
    fn why_not(&self, path: &str, video: &str) -> StudioStatus {
        // Moved or deleted, or there but not a video
        if is_project(path) && self.hub.fs.stat(Path::new(video)).is_err() {
            StudioStatus::Missing
        } else {
            StudioStatus::Failed("studio-failed-video")
        }
    }

    /// Reads `path` and opens its recording. `chosen`: the FFmpeg of the settings. `auto_zoom`: a new recording gets the suggested
    /// zooms at once.
    fn read(&self, path: &str, chosen: Option<&str>, auto_zoom: bool) -> Opened {
        let mut project =
            read_project(&*self.hub.fs, path).ok_or(StudioStatus::Failed("studio-failed-read"))?;
        unpack_pictures(
            &*self.hub.fs,
            self.projects.as_deref(),
            &mut project.editor.annotations,
        );
        let ffmpeg = (self.hub.ffmpeg)(chosen).ok_or(StudioStatus::Failed("studio-failed-ffmpeg"))?;
        let mut notice = None;
        // The sound of a Recordly recording lies beside its video
        if path.ends_with(RECORDLY) {
            let hub = &self.hub;
            let joined = join_sounds(&hub.process, &*hub.fs, &ffmpeg, &project.video_path);
            // The edits are worth opening without the sound, but not in silence; a video that does not open says so itself
            notice = joined.is_err().then_some("studio-import-no-sound");
            project.video_path = joined.ok().flatten().unwrap_or(project.video_path);
        }
        let opened = self.hub.open(&ffmpeg, &mut project);
        let duration = opened.map_err(|_| self.why_not(path, &project.video_path))?;
        // Once, when the recording is new; from then on the zooms are the user's
        if auto_zoom && is_fresh(path) {
            let (total, samples) = self.hub.recording().unwrap_or_default();
            let editor = &mut project.editor;
            let (_, zooms) =
                suggest_zooms(&samples, &editor.clips, &editor.zooms, &editor.zoom_motion, total);
            editor.add_suggested_zooms(&zooms);
            self.hub.update(editor);
        }
        Ok((project, duration, notice))
    }
}

impl Serialize for StudioEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing in the handles is worth showing
        serializer.serialize_unit()
    }
}

/// Parameters of `studio.open`.
#[derive(Deserialize, Serialize)]
pub struct OpenParams {
    /// A session, a project or a video; without one the window shows Home.
    #[serde(default)]
    pub path: Option<String>,
}

/// Opens the window, on a recording when a path is given.
pub struct Open;

impl Command for Open {
    const ID: &'static str = "studio.open";
    type Params = OpenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            // The recorder asks for it when a Studio recording is complete
            reaction_safe: true,
            origins: &Origin::ALL,
            ..CommandMeta::new("cmd.studio.open")
        }
    }

    fn run(ctx: &mut Ctx, p: OpenParams) -> Result<(), CommandError> {
        let env = ctx.read::<StudioEnv>()?.clone();
        let path = p.path.filter(|path| !path.is_empty());
        // Changes that are in no file are saved or given up first
        if ctx.read::<StudioState>()?.is_changed() {
            // The pill has done its work here, too
            ctx.write::<StudioState, _>(|s| s.hud.open = false)?;
            // The question comes first; its answer opens the path
            return leave(ctx, Leave::Open(path));
        }
        env.hub.close();
        // A path is read, without one the window shows Home
        let (name, status) = match &path {
            Some(path) => (display_name(path), StudioStatus::Loading),
            None => (String::new(), StudioStatus::Home),
        };
        let run = ctx.write::<StudioState, _>(|s| {
            // The chosen tool stays, everything else belongs to the recording
            *s = StudioState {
                opens: s.opens + 1,
                tool: s.tool,
                export: s.export,
                shortcuts: Arc::clone(&s.shortcuts),
                export_prefs: s.export_prefs,
                library: std::mem::take(&mut s.library),
                copied: s.copied.take(),
                // The pill has done its work when the editor or Home opens
                hud: HudState {
                    opens: s.hud.opens,
                    ..HudState::default()
                },
                status,
                name,
                file: FileState {
                    opened: path.clone(),
                    closes: s.file.closes,
                    ..FileState::default()
                },
                ..StudioState::default()
            };
            s.opens
        })?;
        // Home shows the library
        let Some(path) = path else {
            return scan(ctx);
        };
        let config = ctx.read::<AppConfigView>().ok();
        let chosen = config.and_then(chosen_ffmpeg);
        let auto_zoom = config
            .and_then(|config| config.menu_settings.get("StudioAutoZoom")?.as_bool())
            .unwrap_or_default();
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "studio.open",
            run: Box::new(move |_env| {
                env.presets.load(&*env.hub.fs);
                env.shortcuts.load(&*env.hub.fs);
                env.choices.load(&*env.hub.fs);
                env.library.shelf.load(&*env.hub.fs);
                let result = env.read(&path, chosen.as_deref(), auto_zoom);
                *env.found.lock().unwrap_or_else(PoisonError::into_inner) = Some(Found { run, result });
                CommandRequest {
                    id: "studio.opened".into(),
                    params: json!({ "run": run }),
                }
            }),
            // A crashed job left nothing behind, which reads as a failure
            failure: CommandRequest {
                id: "studio.opened".into(),
                params: json!({ "run": run }),
            },
        });
        Ok(())
    }
}

/// Parameters of `studio.hud_open`.
#[derive(Deserialize, Serialize)]
pub struct HudOpenParams {
    /// The effective task settings of the job.
    #[serde(default)]
    pub settings: Value,
}

/// Shows the pill.
pub struct HudOpen;

impl Command for HudOpen {
    const ID: &'static str = "studio.hud_open";
    type Params = HudOpenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            // The Studio job of the recorder asks for it
            reaction_safe: true,
            origins: &Origin::ALL,
            ..CommandMeta::new("cmd.studio.hud_open")
        }
    }

    fn run(ctx: &mut Ctx, p: HudOpenParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| {
            s.hud = HudState {
                open: true,
                opens: s.hud.opens + 1,
                settings: p.settings,
                clicks_asked: None,
            };
        })
    }
}

/// Parameters of `studio.ask_clicks`.
#[derive(Deserialize, Serialize)]
pub struct AskClicksParams {
    /// The task settings of the recording that waits; absent once the user answered.
    #[serde(default)]
    pub settings: Option<Value>,
}

/// Asks whether to record although no click will be heard; the app shows the question.
pub struct AskClicks;

impl Command for AskClicks {
    const ID: &'static str = "studio.ask_clicks";
    type Params = AskClicksParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.ask_clicks")
    }

    fn run(ctx: &mut Ctx, p: AskClicksParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| s.hud.clicks_asked = p.settings)
    }
}

/// Hides the pill.
pub struct HudClose;

impl Command for HudClose {
    const ID: &'static str = "studio.hud_close";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.hud_close")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| s.hud.open = false)
    }
}

/// The FFmpeg the user chose in the settings (`FFmpegOptions.OverrideCLIPath`, `CLIPath`).
pub fn chosen_ffmpeg(config: &AppConfigView) -> Option<String> {
    let options = &config.ffmpeg_options;
    options
        .get("OverrideCLIPath")
        .and_then(Value::as_bool)
        .unwrap_or_default()
        .then(|| options.get("CLIPath").and_then(Value::as_str))
        .flatten()
        .map(str::to_owned)
}

/// Parameters of `studio.opened`.
#[derive(Deserialize, Serialize)]
pub struct OpenedParams {
    /// The `opens` the job answers.
    pub run: u64,
}

/// The job has read the recording.
pub struct Done;

impl Command for Done {
    const ID: &'static str = "studio.opened";
    type Params = OpenedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Job],
            ..CommandMeta::new("cmd.studio.opened")
        }
    }

    fn run(ctx: &mut Ctx, p: OpenedParams) -> Result<(), CommandError> {
        let env = ctx.read::<StudioEnv>()?.clone();
        // Another path was asked for meanwhile: its own answer comes
        if ctx.read::<StudioState>()?.opens != p.run {
            return Ok(());
        }
        let found = env
            .found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .filter(|found| found.run == p.run);
        let result = found.map_or(Err(StudioStatus::Failed("studio-failed-read")), |found| {
            found.result
        });
        let steps = result.as_ref().ok().map(|(project, ..)| {
            let stored = project.history.as_ref();
            // The steps of the file, or a history that begins with what was opened
            stored
                .and_then(|stored| History::from_value(stored, &project.editor))
                .unwrap_or_else(|| History::new(&project.editor))
        });
        let can = steps
            .as_ref()
            .map_or((false, false), |steps| (steps.can_undo(), steps.can_redo()));
        *env.history() = steps;
        let presets = Arc::new(env.presets.get());
        let shortcuts = Arc::new(env.shortcuts.get());
        let choices = env.choices.get();
        // The recording, or the reason why there is none
        ctx.write::<StudioState, _>(|s| match result {
            Ok((project, duration, notice)) => {
                notice.into_iter().for_each(|key| s.say(key));
                s.style_presets = presets;
                s.shortcuts = shortcuts;
                s.export_prefs = choices;
                s.marks.clear();
                s.cropping = None;
                (s.can_undo, s.can_redo) = can;
                s.status = StudioStatus::Ready;
                s.duration_ms = duration;
                let project = Arc::new(project);
                s.file.path = s
                    .file
                    .opened
                    .clone()
                    .filter(|path| is_project(path))
                    .map(PathBuf::from);
                s.file.saved = Some(Arc::clone(&project));
                s.project = Some(project);
            }
            Err(why) => s.status = why,
        })?;
        // A project that opened is the newest one
        if ctx.read::<StudioState>()?.status == StudioStatus::Ready {
            remember(ctx)
        } else {
            Ok(())
        }
    }
}

/// Parameters of `studio.seek`.
#[derive(Deserialize, Serialize)]
pub struct SeekParams {
    /// Where to, in milliseconds.
    pub ms: u64,
}

/// Moves the position.
pub struct Seek;

impl Command for Seek {
    const ID: &'static str = "studio.seek";
    type Params = SeekParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.seek")
    }

    fn run(ctx: &mut Ctx, p: SeekParams) -> Result<(), CommandError> {
        ctx.read::<StudioEnv>()?.hub.seek(p.ms);
        Ok(())
    }
}

/// Parameters of `studio.play`.
#[derive(Deserialize, Serialize)]
pub struct PlayParams {
    /// Play or pause; without it the other of the two.
    #[serde(default)]
    pub playing: Option<bool>,
}

/// Starts or pauses playback.
pub struct Play;

impl Command for Play {
    const ID: &'static str = "studio.play";
    type Params = PlayParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.play")
    }

    fn run(ctx: &mut Ctx, p: PlayParams) -> Result<(), CommandError> {
        ctx.read::<StudioEnv>()?.hub.play(p.playing);
        Ok(())
    }
}

/// Parameters of `studio.tool`.
#[derive(Deserialize, Serialize)]
pub struct ToolParams {
    /// The tool to show.
    pub tool: Tool,
}

/// Picks a tool of the rail.
pub struct PickTool;

impl Command for PickTool {
    const ID: &'static str = "studio.tool";
    type Params = ToolParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.tool")
    }

    fn run(ctx: &mut Ctx, p: ToolParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| {
            s.tool = p.tool;
            // The clips panel or the inspector of a selected block would hide that of the tool
            s.selection = Selection::default();
            s.library.clips = false;
        })?;
        // Its button says whether the model has to be downloaded
        if p.tool == Tool::Captions {
            speech_job::look(ctx)?;
        }
        Ok(())
    }
}

/// For commands without parameters.
#[derive(Deserialize, Serialize)]
pub struct NoParams {}

/// What `studio.state` answers; no names and no contents.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    status: &'static str,
    position_ms: u64,
    duration_ms: u64,
    playing: bool,
    /// The moment of the picture on the screen.
    preview_ms: Option<u64>,
    /// A number that changes with any pixel of that picture.
    preview_hash: Option<String>,
    export: ExportStatus,
    /// Frames written and frames of the whole video.
    export_done: u64,
    export_total: u64,
    /// The blocks of the timeline without what they say.
    blocks: Vec<Block>,
    /// Where the footage of each clip starts.
    sources: Vec<i64>,
}

/// FNV-1a over the pixels: the same picture gives the same text on every machine.
pub fn picture_hash(pixels: &[u8]) -> String {
    // hash = (hash xor byte) x prime, from the offset basis
    let hash = pixels.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// Tells tests and scripts what the editor shows.
pub struct State;

impl Command for State {
    const ID: &'static str = "studio.state";
    type Params = NoParams;
    type Output = Report;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.state")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<Report, CommandError> {
        let env = ctx.read::<StudioEnv>()?;
        let (hub, progress) = (Arc::clone(&env.hub), env.export.progress());
        let state = ctx.read::<StudioState>()?;
        let editor = state.project.as_ref().map(|project| &project.editor);
        // The picture that the window shows now
        let preview = hub.preview();
        Ok(Report {
            status: state.status.name(),
            position_ms: hub.position_ms(),
            duration_ms: state.duration_ms,
            playing: hub.playing(),
            preview_ms: preview.as_ref().map(|p| p.time_ms),
            preview_hash: preview.map(|p| picture_hash(p.picture.data())),
            export: state.export,
            export_done: progress.done,
            export_total: progress.total,
            blocks: editor.map(blocks).unwrap_or_default(),
            sources: editor
                .map(|editor| editor.clips.iter().map(Clip::source_start).collect())
                .unwrap_or_default(),
        })
    }
}

/// Parameters of the commands that show or hide a part.
#[derive(Deserialize, Serialize)]
pub struct ShowParams {
    /// Show it.
    pub open: bool,
}

/// Parameters of `studio.crop`.
#[derive(Deserialize, Serialize)]
pub struct CropParams {
    /// Show the editor.
    pub open: bool,
    /// What it cuts.
    #[serde(default)]
    pub of: CropOf,
}

/// Opens or closes the crop editor.
pub struct CropEditor;

impl Command for CropEditor {
    const ID: &'static str = "studio.crop";
    type Params = CropParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.crop")
    }

    fn run(ctx: &mut Ctx, p: CropParams) -> Result<(), CommandError> {
        let project = &ctx.read::<StudioState>()?.project;
        let is_there = |editor: &Editor| p.of == CropOf::Recording || editor.webcam.source_path.is_some();
        // There is nothing to cut without a recording or a webcam
        let open = p.open && project.as_ref().is_some_and(|project| is_there(&project.editor));
        let cropping = open.then_some(p.of);
        ctx.read::<StudioEnv>()?.hub.set_cropping(cropping);
        ctx.write::<StudioState, _>(|s| s.cropping = cropping)
    }
}

/// Shows or hides the list of the keys.
pub struct KeysDialog;

impl Command for KeysDialog {
    const ID: &'static str = "studio.keys_dialog";
    type Params = ShowParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.keys_dialog")
    }

    fn run(ctx: &mut Ctx, p: ShowParams) -> Result<(), CommandError> {
        ctx.write::<StudioState, _>(|s| s.keys_open = p.open)
    }
}

/// The documentation of the application.
const DOCS: &str = "https://getsharex.com/docs";

/// Opens the documentation in the browser.
pub struct Docs;

impl Command for Docs {
    const ID: &'static str = "studio.docs";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.studio.docs")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let desktop = ctx.read::<StudioEnv>()?.desktop.clone();
        // A browser that does not start is not worth a message
        if let Some(desktop) = desktop {
            let _ = desktop.launcher.open_url(DOCS);
        }
        Ok(())
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<Open>()?;
    ins.command::<CropEditor>()?;
    ins.command::<KeysDialog>()?;
    ins.command::<Docs>()?;
    ins.command::<HudOpen>()?;
    ins.command::<HudClose>()?;
    ins.command::<AskClicks>()?;
    ins.command::<Done>()?;
    // The transport
    ins.command::<Seek>()?;
    ins.command::<Play>()?;
    ins.command::<PickTool>()?;
    ins.command::<State>()
}
