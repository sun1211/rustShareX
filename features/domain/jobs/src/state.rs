//! State, handler table and events of the jobs feature.

use serde::{Serialize, Serializer};
use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError, RwLock};
use sx_contracts::capabilities::{PlatformFeature, SupportLevel};
use sx_contracts::events::Event;
use sx_contracts::jobs::JobKind;
use sx_kernel::Registry;
use sx_platform::fs::FileSystem;
use sx_sharex_json::Value;

/// Which command handles each job. A command's `Ctx` cannot see the registry, so the composition root fills this
/// handle once all features are installed (`fill_from`); kernel gap: a `Ctx::handler_for` would remove it.
#[derive(Clone, Default)]
pub struct HandlerTable {
    commands: Arc<RwLock<BTreeMap<usize, &'static str>>>,
}

impl HandlerTable {
    /// An empty table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Copies every job handler of the registry.
    pub fn fill_from(&self, registry: &Registry) {
        let mut commands = self.commands.write().unwrap_or_else(PoisonError::into_inner);
        commands.clear();
        // Ask the registry about each job; those without a handler stay out.
        for job in JobKind::ALL {
            // A job has at most one handler.
            if let Some(command) = registry.handler_for(job) {
                commands.insert(job as usize, command);
            }
        }
    }

    /// The command that handles `job`.
    pub fn get(&self, job: JobKind) -> Option<&'static str> {
        self.commands
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(job as usize))
            .copied()
    }
}

/// A job whose handler arrives with a later card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Pending {
    /// The job.
    pub job: JobKind,
    /// The card that brings the handler.
    pub card: String,
}

/// What the jobs feature knows.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobsState {
    /// Jobs dispatched to a handler.
    pub dispatched: u64,
    /// Jobs refused for a missing platform feature.
    pub rejected: u64,
    /// The job last dispatched.
    pub last_job: Option<JobKind>,
    /// Number of capability rows pushed (zero: the gate is off).
    pub capability_rows: usize,
    /// Jobs with a later handler.
    pub pending: Vec<Pending>,
    /// What the platform supports; `None` until the composition root pushes it.
    #[serde(skip)]
    pub capabilities: Option<BTreeMap<PlatformFeature, SupportLevel>>,
    /// The default task settings (the fallback of every run).
    #[serde(skip)]
    pub defaults: Value,
}

impl Default for JobsState {
    fn default() -> Self {
        Self {
            dispatched: 0,
            rejected: 0,
            last_job: None,
            capability_rows: 0,
            pending: Vec::new(),
            capabilities: None,
            // Until the settings feature pushes the real defaults, the schema's own.
            defaults: sx_config::task::create_task_settings().unwrap_or(Value::Null),
        }
    }
}

/// The handles commands use.
pub struct JobsDeps {
    /// Job to handler command.
    pub table: HandlerTable,
    /// Existence checks of launch arguments.
    pub fs: Arc<dyn FileSystem>,
}

/// Holds [`JobsDeps`] in a slice. Never written.
#[derive(Clone)]
pub struct JobsEnv(pub Arc<JobsDeps>);

impl Serialize for JobsEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The handles are not state.
        serializer.serialize_unit()
    }
}

/// A job refused because the platform lacks a feature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobRejected {
    /// The job.
    pub job: JobKind,
    /// The first missing feature.
    pub feature: PlatformFeature,
}

impl Event for JobRejected {}

/// A job is about to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobExecuting {
    /// The job.
    pub job: JobKind,
}

impl Event for JobExecuting {}

/// An app-shell job: the host (tray, windows, exit) acts on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellJob {
    /// The job.
    pub job: JobKind,
}

impl Event for ShellJob {}

/// The "other" jobs that only raise an app-shell event (flow 04).
pub const SHELL_JOBS: [JobKind; 7] = [
    JobKind::OpenMainWindow,
    JobKind::OpenScreenshotsFolder,
    JobKind::OpenHistory,
    JobKind::OpenImageHistory,
    JobKind::ToggleActionsToolbar,
    JobKind::ToggleTrayMenu,
    JobKind::ExitShareX,
];
