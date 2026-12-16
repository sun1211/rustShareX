//! The `scrolling` kernel feature: the `ScrollingCapture` job. It asks the window to open and to start a capture.
//! Original: the `ScrollingCapture` hotkey task opening `ScrollingCaptureForm`. Ported from: `$TS`
//! `services/scrolling-capture-service.ts` `registerJobs`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer};

/// What the job tells the window: open now, and start a capture once it shows.
#[derive(Debug, Default)]
pub struct ScrollingSignal {
    open: AtomicBool,
    start: AtomicBool,
}

impl ScrollingSignal {
    /// A signal nobody has raised.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The job asks for the window and a capture.
    pub fn raise(&self) {
        self.open.store(true, Ordering::SeqCst);
        self.start.store(true, Ordering::SeqCst);
    }

    /// Asks for the window alone, without a capture: the test hook `app.openWindow` shows it at rest.
    pub fn show(&self) {
        self.open.store(true, Ordering::SeqCst);
    }

    /// True once per request: the window opens.
    pub fn take_open(&self) -> bool {
        self.open.swap(false, Ordering::SeqCst)
    }

    /// True once per request: the window starts the capture.
    pub fn take_start(&self) -> bool {
        self.start.swap(false, Ordering::SeqCst)
    }
}

/// Holds the signal in a slice; never written.
#[derive(Clone)]
pub struct ScrollingEnv(pub Arc<ScrollingSignal>);

impl Serialize for ScrollingEnv {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // A handle holds nothing worth showing
        serializer.serialize_unit()
    }
}

/// What `state.inspect` shows: a count only.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ScrollingJobs {
    /// Jobs handled.
    pub runs: u64,
}

/// Params of the job.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RunParams {
    /// The effective task settings.
    pub task_settings: Value,
}

/// `ScrollingCapture`.
pub struct Run;

impl Command for Run {
    const ID: &'static str = "scrolling.run";
    type Params = RunParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.scrolling.run")
    }

    fn run(ctx: &mut Ctx, _p: RunParams) -> Result<(), CommandError> {
        // The window and its capture start from the UI thread, which reads the signal
        ctx.read::<ScrollingEnv>()?.0.raise();
        ctx.write::<ScrollingJobs, _>(|s| s.runs += 1)
    }
}

/// The feature.
pub struct Scrolling {
    signal: Arc<ScrollingSignal>,
}

impl Scrolling {
    /// The job over `signal`.
    pub fn new(signal: Arc<ScrollingSignal>) -> Self {
        Self { signal }
    }
}

impl Feature for Scrolling {
    fn id(&self) -> &'static str {
        "scrolling"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(false, ScrollingEnv(Arc::clone(&self.signal)))?;
        ins.slice(true, ScrollingJobs::default())?;
        ins.command::<Run>()?;
        ins.job_handler(JobHandler {
            job: JobKind::ScrollingCapture,
            command: "scrolling.run",
        })
    }
}
