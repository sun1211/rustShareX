//! The window side of the image tools: the shared session state the windows read, the outside seam (pickers, clipboard)
//! and the kernel feature whose jobs open the background remover and Analyze image windows (S-TOOL-09, S-TOOL-13).
//!
//! Original: `BackgroundRemoverForm`, `AnalyzeImageForm`. Ported from:
//! `$TS apps/desktop/src/main/{tool-jobs,analyze-host,background-remover-host}.ts`.

use crate::ToolsImageDeps;
use crate::remover::RemoverService;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer};

/// What the windows need from the outside.
pub trait ToolsImageIo: Send + Sync {
    /// A region picked in the overlay as PNG; `None` when cancelled.
    fn region_png(&self) -> Option<Vec<u8>>;
    /// The native open dialog for a picture; `None` when cancelled.
    fn pick_image(&self) -> Option<String>;
    /// The native save dialog; `None` when cancelled.
    fn pick_save_path(&self, suggested_name: &str) -> Option<String>;
    /// Opens a web address.
    fn open_url(&self, url: &str);
    /// Opens a folder in the file manager.
    fn open_folder(&self, path: &str);
    /// Copies text to the clipboard.
    fn copy_text(&self, text: &str);
    /// Plays the task-completed sound.
    fn play_sound(&self);
}

/// The picture of the Analyze window.
#[derive(Clone, Debug)]
pub struct AnalyzeSession {
    /// The encoded picture; `None` when the window opened empty.
    pub image: Option<Arc<Vec<u8>>>,
    /// The file name or "Captured region" (empty without a picture).
    pub name: String,
    /// The file the picture came from.
    pub path: Option<String>,
    /// Counts sessions so a window recognises a new one.
    pub id: u64,
}

/// A background remover session: the file the job handed over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoverSession {
    /// The picture to load at once.
    pub file: Option<String>,
    /// Counts sessions.
    pub id: u64,
}

/// What the window does on its own when it opens (Original: the three `AnalyzeImage` task settings).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Behavior {
    /// Select a region at once when no picture came with the job.
    pub auto_region: bool,
    /// Analyze at once when a picture came with the job.
    pub auto_analyze: bool,
    /// Copy the answer when it arrives.
    pub auto_copy: bool,
}

#[derive(Default)]
struct Inner {
    behavior: Behavior,
    analyze: Option<AnalyzeSession>,
    options_open: bool,
    remover: Option<RemoverSession>,
    next_id: u64,
}

/// Locks, treating a poisoned lock as still usable (the data is plain state).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What wakes the UI after a change from another thread.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// Shared state of the image-tool windows.
#[derive(Clone, Default)]
pub struct ImageToolsHub {
    inner: Arc<Mutex<Inner>>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl ImageToolsHub {
    /// An empty hub.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the callback that wakes the UI.
    pub fn set_waker(&self, waker: Waker) {
        *lock(&self.waker) = Some(waker);
    }

    /// Wakes the UI when one is attached.
    pub fn wake(&self) {
        let waker = lock(&self.waker).clone();
        // Only an attached UI has something to wake
        if let Some(wake) = waker {
            wake();
        }
    }

    /// Opens an Analyze session.
    pub fn open_analyze(&self, image: Option<Vec<u8>>, name: &str, path: Option<String>) {
        // The window takes the picture over as a new session and wakes up
        {
            let mut inner = lock(&self.inner);
            inner.next_id += 1;
            let id = inner.next_id;
            inner.analyze = Some(AnalyzeSession {
                image: image.map(Arc::new),
                name: name.to_owned(),
                path,
                id,
            });
        }
        self.wake();
    }

    /// The open Analyze session.
    pub fn analyze(&self) -> Option<AnalyzeSession> {
        lock(&self.inner).analyze.clone()
    }

    /// Closes the Analyze window (and its options window).
    pub fn close_analyze(&self) {
        // Closing the analyze window closes its options window too
        {
            let mut inner = lock(&self.inner);
            inner.analyze = None;
            inner.options_open = false;
        }
        self.wake();
    }

    /// The behaviour switches of the options window.
    pub fn behavior(&self) -> Behavior {
        lock(&self.inner).behavior
    }

    /// Replaces the behaviour switches.
    pub fn set_behavior(&self, behavior: Behavior) {
        lock(&self.inner).behavior = behavior;
    }

    /// Opens or closes the options window.
    pub fn set_options_open(&self, open: bool) {
        lock(&self.inner).options_open = open;
        self.wake();
    }

    /// Whether the options window is open.
    pub fn options_open(&self) -> bool {
        lock(&self.inner).options_open
    }

    /// Opens a remover session.
    pub fn open_remover(&self, file: Option<String>) {
        // Each start is a new session so an open window reloads
        {
            let mut inner = lock(&self.inner);
            inner.next_id += 1;
            let id = inner.next_id;
            inner.remover = Some(RemoverSession { file, id });
        }
        self.wake();
    }

    /// The open remover session.
    pub fn remover(&self) -> Option<RemoverSession> {
        lock(&self.inner).remover.clone()
    }

    /// Closes the remover window.
    pub fn close_remover(&self) {
        lock(&self.inner).remover = None;
        self.wake();
    }
}

/// The host the windows and the feature share.
#[derive(Clone)]
pub struct ImageToolsHost {
    deps: Arc<ToolsImageDeps>,
    io: Arc<dyn ToolsImageIo>,
    hub: ImageToolsHub,
}

impl ImageToolsHost {
    /// A host over the deps and the outside.
    pub fn new(deps: Arc<ToolsImageDeps>, io: Arc<dyn ToolsImageIo>) -> Self {
        Self {
            deps,
            io,
            hub: ImageToolsHub::new(),
        }
    }

    /// The shared deps.
    pub fn deps(&self) -> &Arc<ToolsImageDeps> {
        &self.deps
    }

    /// The outside.
    pub fn io(&self) -> &Arc<dyn ToolsImageIo> {
        &self.io
    }

    /// The shared window state.
    pub fn hub(&self) -> &ImageToolsHub {
        &self.hub
    }

    /// The remover over the shared deps.
    pub fn remover(&self) -> RemoverService<'_> {
        RemoverService::new(
            &*self.deps.files,
            &*self.deps.process,
            &*self.deps.store,
            &*self.deps.clock,
        )
    }

    /// `AnalyzeImage` with a file: reads it; an unreadable file is refused.
    pub fn start_analyze_file(&self, path: &str) -> bool {
        // An unreadable file opens nothing
        let Ok(bytes) = self.deps.files.read(path) else {
            return false;
        };
        let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned();
        self.hub.open_analyze(Some(bytes), &name, Some(path.to_owned()));
        true
    }

    /// `AnalyzeImage` without a file: the window opens empty (it selects a region itself when asked to).
    pub fn start_analyze_empty(&self) {
        self.hub.open_analyze(None, "", None);
    }
}

/// Holds the host in a slice; never written.
#[derive(Clone)]
pub struct WindowsEnv(pub ImageToolsHost);

impl Serialize for WindowsEnv {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Handles hold nothing worth showing
        serializer.serialize_unit()
    }
}

/// Params of the start jobs.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct StartParams {
    /// The effective task settings (unused here).
    pub task_settings: serde_json::Value,
    /// The file the job was started with.
    pub file: Option<String>,
}

/// Params of commands without any.
#[derive(Deserialize, Serialize, Default)]
pub struct NoParams {}

/// The host of the context.
fn host(ctx: &Ctx) -> Result<ImageToolsHost, CommandError> {
    Ok(ctx.read::<WindowsEnv>()?.0.clone())
}

/// `BackgroundRemover`: opens the window, with the file when one was handed over.
pub struct StartRemover;

impl Command for StartRemover {
    const ID: &'static str = "tools_image.remover.start";
    type Params = StartParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.remover.start")
    }

    fn run(ctx: &mut Ctx, p: StartParams) -> Result<(), CommandError> {
        // An empty file name means no file
        host(ctx)?.hub().open_remover(p.file.filter(|f| !f.is_empty()));
        Ok(())
    }
}

/// Closes the background remover window.
pub struct CloseRemover;

impl Command for CloseRemover {
    const ID: &'static str = "tools_image.remover.close";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.remover.close")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        host(ctx)?.hub().close_remover();
        Ok(())
    }
}

/// `AnalyzeImage`: a file is read and shown, no file opens the window empty.
pub struct StartAnalyze;

impl Command for StartAnalyze {
    const ID: &'static str = "tools_image.analyze.start";
    type Params = StartParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.analyze.start")
    }

    fn run(ctx: &mut Ctx, p: StartParams) -> Result<(), CommandError> {
        let host = host(ctx)?;
        // A file is read as is; no file opens an empty window
        match p.file.filter(|f| !f.is_empty()) {
            Some(file) if !host.start_analyze_file(&file) => Err(CommandError::Failed {
                key: "tools-image-read".to_owned(),
                detail: String::new(),
            }),
            Some(_) => Ok(()),
            None => {
                host.start_analyze_empty();
                Ok(())
            }
        }
    }
}

/// Closes the Analyze window.
pub struct CloseAnalyze;

impl Command for CloseAnalyze {
    const ID: &'static str = "tools_image.analyze.close";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.analyze.close")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        host(ctx)?.hub().close_analyze();
        Ok(())
    }
}

/// Opens or closes the options window.
pub struct SetOptionsOpen;

/// Params of `tools_image.analyze.options_window`.
#[derive(Deserialize, Serialize, Default)]
pub struct OptionsWindowParams {
    /// Show the window.
    pub open: bool,
}

impl Command for SetOptionsOpen {
    const ID: &'static str = "tools_image.analyze.options_window";
    type Params = OptionsWindowParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_image.analyze.options_window")
    }

    fn run(ctx: &mut Ctx, p: OptionsWindowParams) -> Result<(), CommandError> {
        host(ctx)?.hub().set_options_open(p.open);
        Ok(())
    }
}

/// The feature that opens the windows.
pub struct ToolsImageWindows {
    host: ImageToolsHost,
}

impl ToolsImageWindows {
    /// The feature over `host`.
    pub fn new(host: ImageToolsHost) -> Self {
        Self { host }
    }
}

impl Feature for ToolsImageWindows {
    fn id(&self) -> &'static str {
        "tools-image-windows"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The host first, then the commands and the two job handlers
        ins.slice(false, WindowsEnv(self.host.clone()))?;
        ins.command::<StartRemover>()?;
        ins.command::<CloseRemover>()?;
        ins.command::<StartAnalyze>()?;
        ins.command::<CloseAnalyze>()?;
        ins.command::<SetOptionsOpen>()?;
        ins.job_handler(JobHandler {
            job: JobKind::BackgroundRemover,
            command: "tools_image.remover.start",
        })?;
        ins.job_handler(JobHandler {
            job: JobKind::AnalyzeImage,
            command: "tools_image.analyze.start",
        })
    }
}
