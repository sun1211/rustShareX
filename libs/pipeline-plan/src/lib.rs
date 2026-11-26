//! Pure planning of the task pipeline: what runs after a capture, on the saved file, after an upload and when a task
//! ends, as data the task service (R4) executes step by step. No file, network or OS access here.
//!
//! Two deviations from the original are planned in: **X1** (`DeleteFile` only after every requested upload succeeded)
//! and **X2** (persist before risk: an upload, OCR or action never holds the only copy of a capture).

#![forbid(unsafe_code)]

mod after_capture;
mod after_upload;
mod completion;
mod encoding;
mod file_exists;
mod flags;
mod interactive;
mod task_actions;
mod thumbnail;
mod toast;
mod types;
mod upload;

pub use after_capture::{
    AFTER_CAPTURE_DISPOSITION, AfterCaptureOptions, CaptureContext, FlagStage, TaskThreadInput,
    needs_encoded_image, plan_after_capture, plan_file_jobs, plan_task_thread, prepare_after_capture_flags,
};
pub use after_upload::{
    AfterUploadOptions, UrlRegexResult, apply_url_regex, force_https_url, is_url_expected_after_upload,
    plan_after_upload,
};
pub use completion::{
    CompletionDecision, CompletionInput, Sound, Toast, decide_completion, should_delete_file,
    should_delete_file_for, task_status_for,
};
pub use encoding::{
    AutoJpegDecision, AutoJpegPlan, BmpPlan, EncodePlan, EncodeSettings, GifPlan, JpegPlan, PngPlan,
    QualityResult, QualitySearch, decide_auto_jpeg, plan_encoding, resolve_image_format, search_jpeg_quality,
};
pub use file_exists::{
    FileExistsDecision, FileExistsOutcome, PathParts, resolve_existing_file, unique_file_name,
};
pub use flags::{
    decode_after_capture, decode_after_capture_mask, decode_after_upload, decode_after_upload_mask,
    encode_after_capture, encode_after_upload,
};
pub use interactive::{
    AfterCaptureWindowAction, MenuFlagSkips, QuickTaskInfo, RunSettings, apply_after_capture_window,
    apply_quick_task, custom_file_name, without_menu_flags,
};
pub use sx_contracts::flags::FileExistAction;
pub use task_actions::{
    NOT_AVAILABLE_YET, PENDING_ACTIONS, TASK_IMAGE_EXTENSIONS, TASK_TEXT_EXTENSIONS, TASK_VIDEO_EXTENSIONS,
    TaskItem, TaskItemStatus, TaskMenuContext, TaskMenuNode, build_task_context_menu, flatten_menu,
    status_of,
};
pub use thumbnail::{
    DropRect, Size, THUMBNAIL_JPEG_QUALITY, ThumbnailSettings, drop_opacity_of, drop_window_bounds,
    should_create_thumbnail, thumbnail_file_name, thumbnail_size,
};
pub use toast::{ToastCall, ToastContext, available_toast_buttons, can_execute_toast_action, toast_call};
pub use types::{
    AfterCaptureStep, AfterUploadStep, DataType, FileJobStep, TaskJob, TaskStatus, TaskThreadStep,
};
pub use upload::{
    DestinationChoices, FILE_UPLOADER, RetryPlan, UploadBlockReason, UploadDecision, UploadServiceChoice,
    UploaderFilterRule, data_type_by_extension, is_upload_allowed, is_upload_job, needs_large_file_warning,
    plan_retries, prepare_upload_file_name, select_upload_service,
};
