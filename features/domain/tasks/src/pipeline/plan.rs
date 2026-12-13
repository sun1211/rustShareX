//! The planners: the worker-thread order of `pipeline-plan` flattened into step specs.

use crate::model::StepSpec;
use crate::pipeline::store::Pipeline;
use crate::policy::{AFTER_CAPTURE_STEP, QUICK_TASK_STEP, ensure_persisted};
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

/// The work of an image run with these flags, upload included; the two questions are not part of it.
pub(crate) fn plan_run(p: &Pipeline, flags: AfterCaptureFlags) -> Vec<StepSpec> {
    let mut steps = plan_image_steps(flags, p.settings().has_active_actions);
    // A capture uploads only when the flag asks and the upload step exists.
    if p.upload_enabled() && flags.contains(AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST) {
        steps.push(StepSpec::new("upload"));
        // Upload is risky: the capture reaches the disk before it.
        steps = ensure_persisted(steps, true);
    }
    steps
}

/// The steps behind the quick task menu: the after-capture window when the flags still ask for it, else the work.
pub(crate) fn plan_after_menu(p: &Pipeline, flags: AfterCaptureFlags) -> Vec<StepSpec> {
    // The window shows once per capture; the work is planned once it is answered
    if flags.contains(AfterCaptureTasks::SHOW_AFTER_CAPTURE_WINDOW) {
        return vec![StepSpec::new(AFTER_CAPTURE_STEP)];
    }
    plan_run(p, flags)
}

/// The steps of an image task as it starts: the first question the flags ask, whose answer plans the rest, else the
/// work (`$TS runImageTask` asks the menu first, then the window, then plans).
pub(crate) fn plan_image(p: &Pipeline, flags: AfterCaptureFlags) -> Vec<StepSpec> {
    // The menu comes first and brings the window after it when the flags still ask
    if flags.contains(AfterCaptureTasks::SHOW_QUICK_TASK_MENU) {
        return vec![StepSpec::new(QUICK_TASK_STEP)];
    }
    plan_after_menu(p, flags)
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

/// The work of a file task with these flags, upload included: the file jobs of the flags, then the upload when the flag
/// asks and the upload step exists.
pub(crate) fn plan_file(p: &Pipeline, flags: AfterCaptureFlags) -> Vec<StepSpec> {
    let s = p.settings();
    let mut steps = plan_file_steps(flags, s.has_active_actions, s.auto_clear_clipboard);
    // The file uploads only when the flag asks and the upload step exists.
    if p.upload_enabled() && flags.contains(AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST) {
        steps.push(StepSpec::new("upload"));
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
