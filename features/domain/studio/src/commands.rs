//! The commands of the Studio editor (plan v8 K-08).

use crate::hub::StudioHub;
use crate::jobs::{ExportShared, ExportStatus};
use crate::open::{display_name, read_project};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_studio_model::Project;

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
    /// The name in the header.
    #[serde(skip)]
    pub name: String,
    /// The open project.
    #[serde(skip)]
    pub project: Option<Arc<Project>>,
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
}

/// The result of reading a path.
type Opened = Result<(Project, u64), &'static str>;

/// The answer to one `studio.open`.
struct Found {
    /// The `opens` it answers.
    run: u64,
    result: Opened,
}

impl StudioEnv {
    /// The environment over the hub.
    pub fn new(hub: Arc<StudioHub>) -> Self {
        Self {
            hub,
            found: Arc::default(),
            export: Arc::default(),
        }
    }

    /// Reads `path` and opens its recording. `chosen`: the FFmpeg of the settings.
    fn read(&self, path: &str, chosen: Option<&str>) -> Opened {
        let project = read_project(&*self.hub.fs, path).ok_or("studio-failed-read")?;
        let ffmpeg = (self.hub.ffmpeg)(chosen).ok_or("studio-failed-ffmpeg")?;
        let duration = self
            .hub
            .open(&ffmpeg, &project)
            .map_err(|_| "studio-failed-video")?;
        Ok((project, duration))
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
        env.hub.close();
        let path = p.path.filter(|path| !path.is_empty());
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
                status,
                name,
                ..StudioState::default()
            };
            s.opens
        })?;
        // Home needs nothing from the disk
        let Some(path) = path else {
            return Ok(());
        };
        let chosen = ctx.read::<AppConfigView>().ok().and_then(chosen_ffmpeg);
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "studio.open",
            run: Box::new(move |_env| {
                let result = env.read(&path, chosen.as_deref());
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

/// The FFmpeg the user chose in the settings (`FFmpegOptions.OverrideCLIPath`, `CLIPath`).
pub(crate) fn chosen_ffmpeg(config: &AppConfigView) -> Option<String> {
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
        let result = found.map_or(Err("studio-failed-read"), |found| found.result);
        // The recording, or the reason why there is none
        ctx.write::<StudioState, _>(|s| match result {
            Ok((project, duration)) => {
                s.status = StudioStatus::Ready;
                s.duration_ms = duration;
                s.project = Some(Arc::new(project));
            }
            Err(why) => s.status = StudioStatus::Failed(why),
        })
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
        ctx.write::<StudioState, _>(|s| s.tool = p.tool)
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
        })
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    ins.command::<Open>()?;
    ins.command::<Done>()?;
    // The transport
    ins.command::<Seek>()?;
    ins.command::<Play>()?;
    ins.command::<PickTool>()?;
    ins.command::<State>()
}
