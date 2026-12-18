//! The pipeline of the tasks feature (plan R4-07 image steps, R4-08 file/text jobs and completion): the settings it
//! reads, the hooks it calls for work other features own, the pixels it holds while a task runs, and the planners
//! and step executors it registers on the step registry.
//!
//! Original: `WorkerTask.DoAfterCaptureJobs`, `TaskHelpers.PrepareImage/CreateThumbnail/HandleExistsFile`. Ported
//! from: `$TS packages/core/src/services/image-pipeline-service.ts`, `image-task-service.ts`, `task-completion`.

mod complete;
mod file_steps;
mod image_steps;
mod interactive_steps;
mod plan;
mod register;
pub use register::PLAN_TEXT;
mod settings;
mod store;
mod thumbs;
pub mod upload;

pub(crate) use complete::plan_job;
pub use complete::{Complete, copy_text_of, is_image_file, result_text};
pub use plan::{plan_file_steps, plan_image_steps, plan_text_steps};
pub use register::register;
pub use settings::{
    ConfigurePipeline, PipelineSettings, apply_action_settings, apply_combiner_settings,
    apply_completion_settings, quick_task_presets_of,
};
pub(crate) use store::take_blob;
pub use store::{HookError, Pipeline, PipelineHooks};
pub(crate) use thumbs::PREVIEW_EDGE;
pub use thumbs::preview_view_of;
pub use upload::{overlay_task_settings, overlay_upload_settings};
