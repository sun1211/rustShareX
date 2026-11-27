//! The planners: the worker-thread order of `pipeline-plan` flattened into step specs.

use crate::model::StepSpec;
use crate::policy::ensure_persisted;
use sx_contracts::flags::AfterCaptureTasks;
use sx_pipeline_plan::{
    AfterCaptureOptions, DataType, TaskJob, TaskThreadInput, TaskThreadStep, plan_file_jobs, plan_task_thread,
};

/// Step kinds of one thread step; steps without a kind of their own here (the upload stream rewind, downloads) are
/// other cards' work and give none.
fn kinds_of(step: &TaskThreadStep) -> Vec<&'static str> {
    // Each thread step expands into its own list.
    match step {
        TaskThreadStep::ClearClipboard => vec!["clear-clipboard"],
        TaskThreadStep::AfterCapture(steps) => steps.iter().map(|s| s.kind()).collect(),
        TaskThreadStep::FileJobs(steps) => steps.iter().map(|s| s.kind()).collect(),
        TaskThreadStep::TextJobs { save_as_file } => {
            // Text is only a file when the setting says so.
            if *save_as_file {
                vec!["save-text"]
            } else {
                Vec::new()
            }
        }
        TaskThreadStep::Ocr => vec!["ocr"],
        TaskThreadStep::Download | TaskThreadStep::RewindStream => Vec::new(),
    }
}

/// The steps of a task: the thread plan, flattened.
fn flatten(input: &TaskThreadInput) -> Vec<StepSpec> {
    plan_task_thread(input)
        .iter()
        .flat_map(kinds_of)
        .map(StepSpec::new)
        .collect()
}

/// The steps of a captured image task, with the persist step before the first risky one (I16).
pub fn plan_image_steps(flags: AfterCaptureFlags, has_active_actions: bool) -> Vec<StepSpec> {
    let steps = flatten(&TaskThreadInput {
        job: TaskJob::Job,
        data_type: DataType::Image,
        after_capture: flags,
        auto_clear_clipboard: false,
        use_after_capture_tasks_during_file_upload: false,
        text_task_save_as_file: false,
        after_capture_options: AfterCaptureOptions {
            already_annotated: false,
            has_active_actions,
        },
        has_active_actions,
    });
    ensure_persisted(steps, true)
}

/// The steps of a file task: the file jobs on the file that exists already.
pub fn plan_file_steps(
    flags: AfterCaptureFlags,
    has_active_actions: bool,
    auto_clear_clipboard: bool,
) -> Vec<StepSpec> {
    let mut steps = Vec::new();
    // A stale clipboard value must not look like the new result.
    if auto_clear_clipboard && flags.contains(AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST) {
        steps.push(StepSpec::new("clear-clipboard"));
    }
    // The file jobs act on the file of the task.
    steps.extend(
        plan_file_jobs(flags, DataType::File, has_active_actions)
            .iter()
            .map(|s| StepSpec::new(s.kind())),
    );
    // OCR reads the image of the file.
    if flags.contains(AfterCaptureTasks::DO_OCR) {
        steps.push(StepSpec::new("ocr"));
    }
    steps
}

/// The steps of a text task.
pub fn plan_text_steps(save_as_file: bool, auto_clear_clipboard: bool) -> Vec<StepSpec> {
    flatten(&TaskThreadInput {
        job: TaskJob::TextUpload,
        data_type: DataType::Text,
        after_capture: AfterCaptureFlags::empty(),
        auto_clear_clipboard,
        use_after_capture_tasks_during_file_upload: false,
        text_task_save_as_file: save_as_file,
        after_capture_options: AfterCaptureOptions::default(),
        has_active_actions: false,
    })
}

/// The flags type of the plans.
pub type AfterCaptureFlags = AfterCaptureTasks;
