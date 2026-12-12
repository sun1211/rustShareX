//! The `viewer` kernel feature: the `ImageViewer` job and the close command.
//! Original: `ImageViewer` hotkey task; `$TS packages/core/src/services/image-viewer-service.ts` `registerJobs`.

use crate::session::{ViewerHub, ViewerRequest};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;
use sx_platform::fs::FileSystem;

/// The pieces the commands need.
pub struct ViewerDeps {
    /// The sessions.
    pub hub: ViewerHub,
    /// Lists folders and reads files.
    pub fs: Arc<dyn FileSystem>,
}

/// Holds [`ViewerDeps`] in a slice; never written.
#[derive(Clone)]
pub struct ViewerEnv(pub Arc<ViewerDeps>);

impl Serialize for ViewerEnv {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Handles hold nothing worth showing
        serializer.serialize_unit()
    }
}

/// What `state.inspect` shows: counts only, never a path.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerState {
    /// Viewers opened.
    pub opened: u64,
    /// Opens that found nothing to show.
    pub refused: u64,
}

/// The feature.
pub struct Viewer {
    deps: Arc<ViewerDeps>,
}

impl Viewer {
    /// The viewer over `hub`, listing and reading through the platform's file system.
    pub fn new(platform: &Platform, hub: ViewerHub) -> Self {
        Self {
            deps: Arc::new(ViewerDeps {
                hub,
                fs: Arc::clone(&platform.fs),
            }),
        }
    }
}

/// Params of the `ImageViewer` job handler.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct OpenParams {
    /// The effective task settings (unused: the viewer has no options).
    pub task_settings: Value,
    /// The file the job was started with.
    pub file: Option<String>,
    /// Pictures to show as they are (the shown thumbnails of the main window), instead of one file's folder; the ones that
    /// are no picture file any more are dropped. Empty uses `file`.
    pub files: Vec<String>,
    /// The picture of `files` that is selected first.
    pub index: usize,
}

/// Params of `viewer.close`.
#[derive(Deserialize, Serialize)]
pub struct CloseParams {
    /// The viewer.
    pub id: u64,
}

/// `ImageViewer`: a file opens with its folder, no file opens the empty viewer that asks for one.
pub struct Open;

impl Command for Open {
    const ID: &'static str = "viewer.open";
    type Params = OpenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.viewer.open")
    }

    fn run(ctx: &mut Ctx, p: OpenParams) -> Result<(), CommandError> {
        let d = Arc::clone(&ctx.read::<ViewerEnv>()?.0);
        // The caller's own list wins: it is the pictures the user was looking at, opened as they are
        let request = if p.files.is_empty() {
            // No file means the picker; a file means that file's folder
            match p.file.filter(|f| !f.is_empty()) {
                Some(file) => ViewerRequest::File(file),
                None => ViewerRequest::Empty,
            }
        } else {
            ViewerRequest::Files {
                files: p.files,
                index: p.index,
            }
        };
        // A file that is no picture opens nothing
        if d.hub.open(d.fs.as_ref(), request).is_none() {
            ctx.write::<ViewerState, _>(|s| s.refused += 1)?;
            return Err(CommandError::Failed {
                key: "viewer-error-open".to_owned(),
                detail: String::new(),
            });
        }
        ctx.write::<ViewerState, _>(|s| s.opened += 1)
    }
}

/// Closes a viewer (Esc, Enter, Space, a click, losing focus).
pub struct Close;

impl Command for Close {
    const ID: &'static str = "viewer.close";
    type Params = CloseParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.viewer.close")
    }

    fn run(ctx: &mut Ctx, p: CloseParams) -> Result<(), CommandError> {
        ctx.read::<ViewerEnv>()?.0.hub.close(p.id);
        Ok(())
    }
}

impl Feature for Viewer {
    fn id(&self) -> &'static str {
        "viewer"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // Registers the open and close commands and the job handler
        ins.slice(false, ViewerEnv(Arc::clone(&self.deps)))?;
        ins.slice(true, ViewerState::default())?;
        ins.command::<Open>()?;
        ins.command::<Close>()?;
        ins.job_handler(JobHandler {
            job: JobKind::ImageViewer,
            command: "viewer.open",
        })
    }
}
