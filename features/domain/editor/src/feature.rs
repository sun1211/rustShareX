//! The `editor` kernel feature: the `ImageEditor` and `ImageBeautifier` jobs and the close command (R6-04).
//!
//! Original: `ImageEditor` / `ImageBeautifier` hotkey tasks. Ported from: `$TS apps/desktop/src/editor-sessions.ts`
//! `registerJobs`. The window itself is `ui::EditorWindow`, which follows the hub.
use crate::hub::{EditorHub, SessionOutcome, SessionRequest};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;
use sx_platform::fs::FileSystem;

/// The pieces the commands need.
pub struct EditorDeps {
    /// The sessions.
    pub hub: EditorHub,
    /// Reads the file a job starts with.
    pub fs: Arc<dyn FileSystem>,
}

/// Holds [`EditorDeps`] in a slice; never written.
#[derive(Clone)]
pub struct EditorEnv(pub Arc<EditorDeps>);

impl Serialize for EditorEnv {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Handles hold nothing worth showing
        serializer.serialize_unit()
    }
}

/// What `state.inspect` shows: counts only, never a path or a pixel.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorCounters {
    /// Editor sessions opened.
    pub opened: u64,
    /// Opens that found no picture to show.
    pub refused: u64,
}

/// The feature.
pub struct Editor {
    deps: Arc<EditorDeps>,
}

impl Editor {
    /// The editor over `hub`, reading job files through the platform's file system.
    pub fn new(platform: &Platform, hub: EditorHub) -> Self {
        Self {
            deps: Arc::new(EditorDeps {
                hub,
                fs: Arc::clone(&platform.fs),
            }),
        }
    }
}

/// Params of the job handlers.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct OpenParams {
    /// The effective task settings (unused: the editor reads its own options).
    pub task_settings: Value,
    /// The file the job was started with.
    pub file: Option<String>,
}

/// Params of `editor.close`.
#[derive(Deserialize, Serialize, Default)]
#[serde(default)]
pub struct CloseParams {
    /// The session; the one in the window when absent.
    pub id: Option<u64>,
}

/// Reads and decodes the job's file; `None` when it is not a readable picture.
fn load_file(fs: &dyn FileSystem, file: &str) -> Option<sx_raster::RgbaImage> {
    let bytes = fs.read(Path::new(file)).ok()?;
    sx_codecs::decode_image(&bytes, true).ok()
}

/// Opens a standalone session for a job.
fn open_session(ctx: &mut Ctx, p: OpenParams, beautify: bool) -> Result<(), CommandError> {
    let d = Arc::clone(&ctx.read::<EditorEnv>()?.0);
    let mut request = SessionRequest {
        beautify,
        ..SessionRequest::default()
    };
    // A file is loaded now; none opens the start screen (or, for the beautifier, the open dialog)
    if let Some(file) = p.file.filter(|f| !f.is_empty()) {
        // A file that is no picture opens nothing
        let Some(image) = load_file(d.fs.as_ref(), &file) else {
            ctx.write::<EditorCounters, _>(|s| s.refused += 1)?;
            return Err(CommandError::Failed {
                key: "editor-error-open".to_owned(),
                detail: String::new(),
            });
        };
        request.image = Some(image);
        request.path = Some(file);
    }
    d.hub.open(request);
    ctx.write::<EditorCounters, _>(|s| s.opened += 1)
}

/// `ImageEditor`: the editor with the file, or the start screen.
pub struct Open;

impl Command for Open {
    const ID: &'static str = "editor.open";
    type Params = OpenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.editor.open")
    }

    fn run(ctx: &mut Ctx, p: OpenParams) -> Result<(), CommandError> {
        open_session(ctx, p, false)
    }
}

/// `ImageBeautifier`: the editor with the Background panel open.
pub struct Beautify;

impl Command for Beautify {
    const ID: &'static str = "editor.beautify";
    type Params = OpenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.editor.beautify")
    }

    fn run(ctx: &mut Ctx, p: OpenParams) -> Result<(), CommandError> {
        open_session(ctx, p, true)
    }
}

/// Cancels a session and closes the window.
pub struct Close;

impl Command for Close {
    const ID: &'static str = "editor.close";
    type Params = CloseParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.editor.close")
    }

    fn run(ctx: &mut Ctx, p: CloseParams) -> Result<(), CommandError> {
        let hub = ctx.read::<EditorEnv>()?.0.hub.clone();
        // Without an id the session in the window is meant
        let id = p.id.or_else(|| hub.active().map(|a| a.id));
        // Nothing to close is not an error
        if let Some(id) = id {
            hub.finish(id, SessionOutcome::Cancelled);
        }
        Ok(())
    }
}

impl Feature for Editor {
    fn id(&self) -> &'static str {
        "editor"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // Registers the commands and the two job handlers
        ins.slice(false, EditorEnv(Arc::clone(&self.deps)))?;
        ins.slice(true, EditorCounters::default())?;
        ins.command::<Open>()?;
        ins.command::<Beautify>()?;
        ins.command::<Close>()?;
        ins.job_handler(JobHandler {
            job: JobKind::ImageEditor,
            command: "editor.open",
        })?;
        ins.job_handler(JobHandler {
            job: JobKind::ImageBeautifier,
            command: "editor.beautify",
        })
    }
}
