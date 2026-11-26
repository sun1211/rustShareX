//! After-capture planning (`$ORIG WorkerTask.DoAfterCaptureJobs`, flow 06 §4-§5): flag preparation, the step list,
//! the file jobs, the worker-thread order and the table saying where every flag is acted on.

use sx_contracts::flags::AfterCaptureTasks as F;

use crate::types::{AfterCaptureStep, DataType, FileJobStep, TaskJob, TaskThreadStep};
use crate::upload::is_upload_job;

/// Where an after-capture flag is acted on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagStage {
    /// Consumed before the task exists (quick-task menu, after-capture window).
    Interactive,
    /// An image step before encoding.
    ImageStep,
    /// Part of encode and save.
    SaveStep,
    /// Runs on the saved file.
    FileJob,
    /// Upload stage or its gating.
    Upload,
    /// After-upload cleanup.
    Cleanup,
}

/// The stage of each of the 22 flags (`$TS AFTER_CAPTURE_DISPOSITION`).
pub const AFTER_CAPTURE_DISPOSITION: [(F, FlagStage); 22] = [
    (F::SHOW_QUICK_TASK_MENU, FlagStage::Interactive),
    (F::SHOW_AFTER_CAPTURE_WINDOW, FlagStage::Interactive),
    (F::BEAUTIFY_IMAGE, FlagStage::ImageStep),
    (F::ADD_IMAGE_EFFECTS, FlagStage::ImageStep),
    (F::ANNOTATE_IMAGE, FlagStage::ImageStep),
    (F::COPY_IMAGE_TO_CLIPBOARD, FlagStage::ImageStep),
    (F::PIN_TO_SCREEN, FlagStage::ImageStep),
    (F::SEND_IMAGE_TO_PRINTER, FlagStage::ImageStep),
    (F::SAVE_IMAGE_TO_FILE, FlagStage::SaveStep),
    (F::SAVE_IMAGE_TO_FILE_WITH_DIALOG, FlagStage::SaveStep),
    (F::SAVE_THUMBNAIL_IMAGE_TO_FILE, FlagStage::SaveStep),
    (F::PERFORM_ACTIONS, FlagStage::FileJob),
    (F::COPY_FILE_TO_CLIPBOARD, FlagStage::FileJob),
    (F::COPY_FILE_PATH_TO_CLIPBOARD, FlagStage::FileJob),
    (F::COPY_FOLDER_PATH_TO_CLIPBOARD, FlagStage::FileJob),
    (F::SHOW_IN_EXPLORER, FlagStage::FileJob),
    (F::ANALYZE_IMAGE, FlagStage::FileJob),
    (F::SCAN_QR_CODE, FlagStage::FileJob),
    (F::DO_OCR, FlagStage::Upload),
    (F::SHOW_BEFORE_UPLOAD_WINDOW, FlagStage::Upload),
    (F::UPLOAD_IMAGE_TO_HOST, FlagStage::Upload),
    (F::DELETE_FILE, FlagStage::Cleanup),
];

/// What the capture kind allows (`$ORIG CaptureBase.AfterCapture`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptureContext {
    /// The kind supports the in-overlay annotation flow.
    pub allow_annotation: bool,
    /// Region or last-region capture.
    pub is_region_capture: bool,
    /// Image effects are limited to region captures.
    pub image_effect_only_region_capture: bool,
}

/// Per-run facts the planner needs besides the flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AfterCaptureOptions {
    /// The overlay already annotated this capture: skip the editor step.
    pub already_annotated: bool,
    /// At least one active external program exists, so `PerformActions` really runs something.
    pub has_active_actions: bool,
}

/// Flags removed before the task is created.
#[must_use]
pub fn prepare_after_capture_flags(flags: F, ctx: CaptureContext) -> F {
    let mut out = flags;
    // This capture kind has no annotation flow
    if !ctx.allow_annotation {
        out.remove(F::ANNOTATE_IMAGE);
    }
    // Effects apply only to region captures when the setting limits them
    if ctx.image_effect_only_region_capture && !ctx.is_region_capture {
        out.remove(F::ADD_IMAGE_EFFECTS);
    }
    out
}

/// Whether any later step needs the encoded image bytes.
#[must_use]
pub fn needs_encoded_image(flags: F) -> bool {
    flags.intersects(
        F::SAVE_IMAGE_TO_FILE
            | F::SAVE_IMAGE_TO_FILE_WITH_DIALOG
            | F::DO_OCR
            | F::UPLOAD_IMAGE_TO_HOST
            | F::ANALYZE_IMAGE,
    )
}

/// The after-capture steps in the original order, plus the X2 persist-before-risk step.
#[must_use]
pub fn plan_after_capture(flags: F, options: AfterCaptureOptions) -> Vec<AfterCaptureStep> {
    let mut steps = Vec::new();
    // 1. Image-changing steps first, in the original order, so later steps see the final pixels
    let image_steps = [
        (F::BEAUTIFY_IMAGE, AfterCaptureStep::Beautify),
        (F::ADD_IMAGE_EFFECTS, AfterCaptureStep::ImageEffects),
        (F::ANNOTATE_IMAGE, AfterCaptureStep::Annotate),
        (F::COPY_IMAGE_TO_CLIPBOARD, AfterCaptureStep::CopyImage),
        (F::PIN_TO_SCREEN, AfterCaptureStep::Pin),
        (F::SEND_IMAGE_TO_PRINTER, AfterCaptureStep::Print),
    ];
    // Each set flag adds its step
    for (flag, step) in image_steps {
        // The overlay may already have annotated the capture
        if flags.contains(flag) && !(flag == F::ANNOTATE_IMAGE && options.already_annotated) {
            steps.push(step);
        }
    }
    // 2. Without bytes nothing below applies
    if !needs_encoded_image(flags) {
        return steps;
    }
    // Encode once so the file and the upload use the same bytes
    steps.push(AfterCaptureStep::Encode);
    let saves_file = flags.intersects(F::SAVE_IMAGE_TO_FILE | F::ANALYZE_IMAGE);
    // Analysis needs a file on disk, so it saves too
    if saves_file {
        steps.push(AfterCaptureStep::SaveFile);
    }
    // The dialog save follows the plain save
    if flags.contains(F::SAVE_IMAGE_TO_FILE_WITH_DIALOG) {
        steps.push(AfterCaptureStep::SaveWithDialog);
    }
    // The thumbnail is written last, after the files exist
    if flags.contains(F::SAVE_THUMBNAIL_IMAGE_TO_FILE) {
        steps.push(AfterCaptureStep::SaveThumbnail);
    }
    // 3. X2: upload, OCR or actions must never be the only holder of the capture
    let risky = flags.intersects(F::UPLOAD_IMAGE_TO_HOST | F::DO_OCR)
        || (flags.contains(F::PERFORM_ACTIONS) && options.has_active_actions);
    // A save dialog may be cancelled, so the step stays and is skipped at run time when a path exists
    if risky && !saves_file {
        steps.push(AfterCaptureStep::PersistRecovery);
    }
    steps
}

/// The file jobs on the saved file; exactly one clipboard action wins (file, then path, then folder).
#[must_use]
pub fn plan_file_jobs(flags: F, data_type: DataType, has_active_actions: bool) -> Vec<FileJobStep> {
    let mut steps = Vec::new();
    // Actions run first and only when a program is active
    if flags.contains(F::PERFORM_ACTIONS) && has_active_actions {
        steps.push(FileJobStep::RunActions);
    }
    // One clipboard format at a time
    if flags.contains(F::COPY_FILE_TO_CLIPBOARD) {
        steps.push(FileJobStep::CopyFile);
    } else if flags.contains(F::COPY_FILE_PATH_TO_CLIPBOARD) {
        steps.push(FileJobStep::CopyFilePath);
    } else if flags.contains(F::COPY_FOLDER_PATH_TO_CLIPBOARD) {
        steps.push(FileJobStep::CopyFolderPath);
    }
    // Reveal in the file manager
    if flags.contains(F::SHOW_IN_EXPLORER) {
        steps.push(FileJobStep::ShowInExplorer);
    }
    // Analyse and QR work on images only
    if data_type == DataType::Image {
        if flags.contains(F::ANALYZE_IMAGE) {
            steps.push(FileJobStep::AnalyzeImage);
        }
        // The QR scan follows the analysis
        if flags.contains(F::SCAN_QR_CODE) {
            steps.push(FileJobStep::ScanQrCode);
        }
    }
    steps
}

/// Everything the worker-thread planner reads.
#[derive(Clone, Debug)]
pub struct TaskThreadInput {
    /// The job kind.
    pub job: TaskJob,
    /// The data kind.
    pub data_type: DataType,
    /// The after-capture flags of this run.
    pub after_capture: F,
    /// Clear the clipboard before an upload.
    pub auto_clear_clipboard: bool,
    /// File uploads run the after-capture file jobs.
    pub use_after_capture_tasks_during_file_upload: bool,
    /// Text tasks save their text as a file.
    pub text_task_save_as_file: bool,
    /// After-capture planner options.
    pub after_capture_options: AfterCaptureOptions,
    /// An active external program exists.
    pub has_active_actions: bool,
}

/// The order of a task's worker thread (`$ORIG WorkerTask.ThreadDoWork`, flow 06 §2-§3).
#[must_use]
pub fn plan_task_thread(input: &TaskThreadInput) -> Vec<TaskThreadStep> {
    let mut steps = Vec::new();
    // 1. An upload clears the clipboard first so a stale value never looks like the new URL
    if is_upload_job(input.job, input.after_capture) && input.auto_clear_clipboard {
        steps.push(TaskThreadStep::ClearClipboard);
    }
    // 2. Downloads
    if matches!(input.job, TaskJob::Download | TaskJob::DownloadUpload) {
        steps.push(TaskThreadStep::Download);
    }
    // A pure download ends here
    if input.job == TaskJob::Download {
        return steps;
    }
    let file_jobs = || {
        TaskThreadStep::FileJobs(plan_file_jobs(
            input.after_capture,
            input.data_type,
            input.has_active_actions,
        ))
    };
    // 3. Capture jobs: after-capture, then the file jobs
    if input.job == TaskJob::Job {
        steps.push(TaskThreadStep::AfterCapture(plan_after_capture(
            input.after_capture,
            input.after_capture_options,
        )));
        steps.push(file_jobs());
    }
    // 4. Text uploads
    if input.job == TaskJob::TextUpload {
        steps.push(TaskThreadStep::TextJobs {
            save_as_file: input.text_task_save_as_file,
        });
    }
    // 5. File uploads may run the file jobs
    if input.job == TaskJob::FileUpload && input.use_after_capture_tasks_during_file_upload {
        steps.push(file_jobs());
    }
    // 6. OCR after saving
    if input.after_capture.contains(F::DO_OCR) {
        steps.push(TaskThreadStep::Ocr);
    }
    // 7. The upload stream is rewound for the uploader
    steps.push(TaskThreadStep::RewindStream);
    steps
}
