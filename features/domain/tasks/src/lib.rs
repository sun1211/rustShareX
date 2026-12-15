//! The `tasks` feature: the task queue and its state machine (architect §9.5, plan R4-06).
//!
//! Original: `TaskManager`/`WorkerTask`/`TaskInfo`. Ported from: `$TS packages/core/src/services/task-service/` and
//! `task-actions-service.ts`. The persist-before-upload/action policy (convention §11.4) lives in [`policy`]; the
//! feature enqueues `history.record` and `recovery.cleanup` itself when a task ends. No UI here.

pub mod actions;
pub mod commands;
pub mod completion;
pub mod drop_window;
pub mod interaction;
pub mod model;
mod native_message;
pub mod pipeline;
pub mod policy;
pub mod queue;
pub mod registry;
pub mod state;
pub mod toast_actions;
#[cfg(feature = "ui")]
pub mod ui;

/// The English catalog; the host adds it to the translator under the feature name `tasks`.
pub const TASKS_EN: &str = include_str!("../i18n/en.ftl");

pub use model::{
    AwaitKind, Decision, FailKind, NewTask, Outcome, Patch, Plan, StepReport, StepSpec, TaskRecord, TaskState,
};
pub use registry::{StepCx, StepExecutor, StepRegistry};
pub use state::{
    QueueIdle, TaskAdded, TaskFinished, TaskProgress, TaskRemoved, TaskStatusChanged, TasksDeps, TasksEnv,
    TasksState,
};

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::events::capture::{FileCaptured, ImageCaptured};
use sx_contracts::jobs::JobKind;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_contracts::shared::task_list::TaskList;
use sx_kernel::{CommandRequest, Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;
use sx_platform::time::Clock;

/// The feature.
pub struct Tasks {
    deps: Arc<TasksDeps>,
}

impl Tasks {
    /// Tasks on the platform's launcher, clipboard and file system, timed by `clock`.
    pub fn new(platform: &Platform, clock: Arc<dyn Clock>) -> Self {
        let pipeline = Arc::new(pipeline::Pipeline::new(
            Arc::clone(&platform.fs),
            Arc::clone(&platform.clipboard),
            Arc::clone(&platform.launcher),
            Arc::clone(&clock),
            Arc::clone(&platform.paths),
        ));
        Self {
            deps: Arc::new(TasksDeps {
                registry: StepRegistry::default(),
                launcher: Arc::clone(&platform.launcher),
                clipboard: Arc::clone(&platform.clipboard),
                fs: Arc::clone(&platform.fs),
                dialogs: Arc::clone(&platform.dialogs),
                clock,
                pipeline,
                upload: Mutex::new(None),
                tokens: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// The handle other features register their step executors and planners on.
    pub fn registry(&self) -> StepRegistry {
        self.deps.registry.clone()
    }

    /// The capture pipeline: configure its settings, hand it pixels.
    pub fn pipeline(&self) -> Arc<pipeline::Pipeline> {
        Arc::clone(&self.deps.pipeline)
    }

    /// Registers the pipeline's steps and planners, calling `hooks` for work other features own.
    pub fn register_pipeline(
        &self,
        hooks: Arc<dyn pipeline::PipelineHooks>,
    ) -> Result<(), registry::RegistryError> {
        pipeline::register(&self.deps.registry, &self.deps.pipeline, hooks)
    }

    /// Registers the `upload` step on `port`; the handle configures the upload settings.
    pub fn register_upload(
        &self,
        port: Arc<dyn pipeline::upload::UploadPort>,
    ) -> Result<Arc<pipeline::upload::UploadPipeline>, registry::RegistryError> {
        let up = pipeline::upload::register(&self.deps.registry, &self.deps.pipeline, port)?;
        // The command and the settings subscription reach the step's settings through the deps
        *self.deps.upload.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&up));
        Ok(up)
    }
}

impl Feature for Tasks {
    fn id(&self) -> &'static str {
        "tasks"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The handles first: commands read them from this slice.
        ins.slice(false, TasksEnv(Arc::clone(&self.deps)))?;
        // The queue state and the shared task list other features read.
        ins.slice(true, TasksState::default())?;
        ins.slice(true, TaskList::default())?;
        commands::install(ins)?;
        ins.command::<pipeline::ConfigurePipeline>()?;
        ins.command::<pipeline::upload::ConfigureUpload>()?;
        // The destinations chosen in the settings reach the upload step when a document loads or changes
        let up_deps = Arc::clone(&self.deps);
        ins.subscribe::<sx_contracts::events::settings::SettingsChanged>(move |e, view, _rx| {
            // 1. The destinations come only from the application document (`DefaultTaskSettings`), so a save of the uploaders
            // document (a pinned server key, a refreshed token) must not re-apply them over what a command set for the step
            if e.section == "uploaders" {
                return;
            }
            // 2. Any other section (the application document, a reset) follows the destinations
            pipeline::upload::follow_settings(&up_deps, view);
        });
        ins.command::<pipeline::Complete>()?;
        let pipe = self.deps.pipeline.clone();
        // The `StopUploads` job of the original `HotkeyType` stops every task.
        ins.job_handler(JobHandler {
            job: JobKind::StopUploads,
            command: "tasks.stop_all",
        })?;
        // A finished capture becomes a task, with the id its capturer chose.
        ins.subscribe::<ImageCaptured>(move |e, view, rx| {
            // The pixels move into the pipeline store, which the steps read (blobs are visible only here).
            if pipe.enabled() {
                pipeline::take_blob(&pipe, e.task, view.blob(e.blob));
                pipe.put_window(e.task, e.window_title.clone(), e.process_name.clone());
                // The flags of this run decide the task's steps and its completion.
                if let Some(bits) = e.after_capture {
                    pipe.put_flags(e.task, bits);
                }
                // The settings of this run decide how it is saved and named (ADR 0023)
                if let Some(own) = &e.task_settings {
                    pipe.put_task_settings(e.task, own);
                }
            }
            rx.enqueue(CommandRequest {
                id: "tasks.start_image".into(),
                params: serde_json::json!({
                    "task": e.task.0,
                    "blob": e.blob.0,
                    "afterCapture": e.after_capture,
                }),
            });
        });
        let pipe = self.deps.pipeline.clone();
        ins.subscribe::<FileCaptured>(move |e, _view, rx| {
            // The settings of the run that made the file decide its task (ADR 0023): how it is named and which jobs follow
            if pipe.enabled()
                && let Some(own) = &e.task_settings
            {
                pipe.put_task_settings(e.task, own);
                // The flags the run named decide the task's steps, as the flags of a capture do
                if let Some(bits) = commands::image_upload::after_capture_of(own) {
                    pipe.put_flags(e.task, bits);
                }
            }
            rx.enqueue(CommandRequest {
                id: "tasks.start_file".into(),
                params: serde_json::json!({ "task": e.task.0, "path": e.path }),
            });
        });
        // A completed task goes to the history (history decides by its own rules).
        let pipe = self.deps.pipeline.clone();
        ins.subscribe::<TaskFinished>(move |e, view, rx| {
            // Every ended task is announced (sound, toast, recent list, clipboard, delete rule).
            rx.enqueue(CommandRequest {
                id: "tasks.complete".into(),
                params: serde_json::json!({ "task": e.task.0 }),
            });
            // Failed and stopped tasks are not history.
            if e.status != "Completed" {
                return;
            }
            let (save, check) = view
                .get::<TasksState>()
                .map_or((false, false), |s| (s.history_save_tasks, s.history_check_url));
            // The two switches of the settings document win over the queue's own copy; a missing member keeps the copy
            let document = view
                .get::<AppConfigView>()
                .map_or(serde_json::Value::Null, |c| c.menu_settings.clone());
            let flag = |key: &str, fallback: bool| {
                document
                    .get(key)
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(fallback)
            };
            let (save, check) = (flag("HistorySaveTasks", save), flag("HistoryCheckURL", check));
            rx.enqueue(CommandRequest {
                id: "history.record".into(),
                // The window of a window capture becomes the row's tags
                params: completion::history_params(e, save, check, pipe.slot(e.task).and_then(|s| s.window)),
            });
        });
        // A removed task frees its pixels.
        let pipe = self.deps.pipeline.clone();
        ins.subscribe::<TaskRemoved>(move |e, _view, _rx| pipe.release(e.task));
        // The `OpenScreenshotsFolder` shell job opens the folder the captures are saved into
        let pipe = self.deps.pipeline.clone();
        ins.subscribe::<sx_contracts::events::app::ShellJob>(move |e, _view, _rx| {
            // The other shell jobs belong to other features
            if e.job == JobKind::OpenScreenshotsFolder {
                pipe.open_screenshots_folder();
            }
        });
        Ok(())
    }
}
