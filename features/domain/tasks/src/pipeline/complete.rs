//! Task completion (R4-08): what a finished task tells the recent list, the sound and toast, the clipboard and the file
//! system. The decision itself is `pipeline-plan::decide_completion` (X1/I17); this module only carries it out.
//!
//! Original: `TaskManager.Task_TaskCompleted`. Ported from: `$TS task-completion.ts` and `completion-service.ts`.

use crate::commands::meta_any;
use crate::completion::iso_local;
use crate::model::{TaskRecord, TaskState};
use crate::state::{TasksEnv, TasksState};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_kernel::effects::Effect;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx};
use sx_pipeline_plan::{CompletionInput, Sound, TaskJob, TaskStatus, Toast, decide_completion};
use sx_tokens::{UploadInfoInput, UploadResult, format_upload_info};

/// Extensions the toast shows as a picture (`FileHelpers.IsImageFile`).
const IMAGE_EXTENSIONS: [&str; 9] = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff", "ico"];

/// True when the path names a picture, by extension.
pub fn is_image_file(path: &str) -> bool {
    // The extension decides, case-insensitively.
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// What a finished task offers: the shortened URL, else the URL, else the file (`??` order of the original).
pub fn result_text(rec: &TaskRecord) -> String {
    let present = |v: &Option<String>| v.clone().filter(|s| !s.is_empty());
    present(&rec.result.shortened_url)
        .or_else(|| present(&rec.result.url))
        .or_else(|| present(&rec.file_path))
        .unwrap_or_default()
}

/// The original job kind of a task: a named job wins, else the data type decides.
pub fn plan_job(rec: &TaskRecord) -> TaskJob {
    match (rec.job.as_str(), rec.data_type.as_str()) {
        // Names of the original `TaskJob`.
        ("DataUpload", _) => TaskJob::DataUpload,
        ("FileUpload", _) => TaskJob::FileUpload,
        ("TextUpload", _) => TaskJob::TextUpload,
        ("ShortenUrl", _) => TaskJob::ShortenUrl,
        ("ShareUrl", _) => TaskJob::ShareUrl,
        ("Download", _) => TaskJob::Download,
        ("DownloadUpload", _) => TaskJob::DownloadUpload,
        ("Job", _) => TaskJob::Job,
        // Unnamed tasks: captures are jobs, text and files are uploads.
        (_, "text") => TaskJob::TextUpload,
        (_, "file") => TaskJob::FileUpload,
        _ => TaskJob::Job,
    }
}

/// The upload-info tokens of a task.
fn info_of(rec: &TaskRecord) -> UploadInfoInput {
    UploadInfoInput {
        result: Some(UploadResult {
            url: rec.result.url.clone(),
            shortened_url: rec.result.shortened_url.clone(),
            thumbnail_url: rec.result.thumbnail_url.clone(),
            deletion_url: rec.result.deletion_url.clone(),
        }),
        file_name: Some(rec.file_name.clone()),
        file_path: rec.file_path.clone(),
        thumbnail_file_path: rec.result.thumbnail_path.clone(),
        upload_duration_ms: None,
    }
}

/// The text to copy or show: `format` over the upload-info tokens, or the plain result when there is no format.
pub fn copy_text_of(format: &str, rec: &TaskRecord) -> String {
    // No format: the result itself.
    if format.is_empty() {
        return result_text(rec);
    }
    format_upload_info(format, &info_of(rec))
}

/// Params of `tasks.complete`.
#[derive(Deserialize, Serialize)]
pub struct CompleteParams {
    /// The finished task.
    pub task: u64,
}

/// Carries out the completion of a finished task.
pub struct Complete;

impl Command for Complete {
    const ID: &'static str = "tasks.complete";
    type Params = CompleteParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_any("cmd.tasks.complete")
    }

    fn run(ctx: &mut Ctx, p: CompleteParams) -> Result<(), CommandError> {
        let deps = std::sync::Arc::clone(&ctx.read::<TasksEnv>()?.0);
        // Without the pipeline nobody asked for announcements.
        if !deps.pipeline.enabled() {
            return Ok(());
        }
        let state = ctx.read::<TasksState>()?;
        let (save_history, check_url) = (state.history_save_tasks, state.history_check_url);
        // A task removed since it finished has nothing left to announce.
        let Some(rec) = state.queue.get(TaskId(p.task)).cloned() else {
            return Ok(());
        };
        let s = deps.pipeline.settings();
        // The flags of this task's run, else the global ones.
        let flags = deps.pipeline.flags_for(TaskId(p.task));
        let url = rec.result.url.clone().filter(|u| !u.is_empty());
        let text = result_text(&rec);
        // The link the upload copied before it ended (`EarlyCopyURL`), and whether the clipboard still holds a text
        let early = deps.pipeline.take_early_url(TaskId(p.task));
        let holds_text = early.is_some()
            && deps
                .clipboard
                .read_text()
                .ok()
                .flatten()
                .is_some_and(|t| !t.is_empty());
        let decision = decide_completion(&CompletionInput {
            job: plan_job(&rec),
            stop_requested: rec.state == TaskState::Stopped,
            has_errors: matches!(rec.state, TaskState::Failed(_)),
            result_text: text.clone(),
            has_url: url.is_some(),
            after_capture: flags,
            use_after_capture_tasks_during_file_upload: s.use_after_capture_tasks_during_file_upload,
            file_path_exists: rec.file_path.is_some(),
            upload_requested: flags.contains(AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST),
            upload_succeeded: url.is_some(),
            url_copied_early: early.is_some(),
            clipboard_holds_text: holds_text,
            history_save_tasks: save_history,
            history_check_url: check_url,
            show_toast: s.show_toast,
            suppressed_by_fullscreen: false,
            show_after_upload_window: false,
            is_upload_job: false,
        });
        // 1. The recent list (history is recorded by the finish subscription).
        if decision.add_recent && s.add_recent {
            let time = iso_local(
                rec.end_ms.unwrap_or_else(|| deps.clock.now_ms()),
                deps.clock.utc_offset_minutes(),
            );
            ctx.enqueue(CommandRequest {
                id: "recent.add".into(),
                params: json!({
                    "filePath": rec.file_path,
                    "url": rec.result.url,
                    "thumbnailURL": rec.result.thumbnail_url,
                    "deletionURL": rec.result.deletion_url,
                    "shortenedURL": rec.result.shortened_url,
                    "time": time,
                }),
            });
        }
        // 2. The sound.
        // A sound only when settings allow.
        if let (Some(sound), true) = (decision.sound, s.play_sound) {
            // The sound's name for the notifications feature.
            let name = match sound {
                Sound::Error => "Error",
                Sound::TaskCompleted => "TaskCompleted",
            };
            ctx.enqueue(CommandRequest {
                id: "notifications.play_sound".into(),
                params: json!({ "sound": name, "settings": s.notification }),
            });
        }
        // 3. The toast: a failure shows its first error, a success the format or the result.
        if let Some(toast) = decision.toast {
            // The title and text of the toast.
            let (title, body) = match toast {
                Toast::Failed => ("Task failed", rec.errors.first().cloned().unwrap_or_default()),
                Toast::Completed => (
                    // A URL makes it an upload.
                    if url.is_some() {
                        "Upload completed"
                    } else {
                        "Task completed"
                    },
                    copy_text_of(&s.balloon_tip_content_format, &rec),
                ),
            };
            // The toast's picture is a 192 px thumbnail, made off this thread from the pixels the task still holds (taken
            // now: step 6 lets the task's pixels go). A toast that cannot get one, or whose effect fails, shows no picture.
            let pixels = deps.pipeline.task_image(rec.id);
            let (pipeline, task_rec, task_url, notification) = (
                std::sync::Arc::clone(&deps.pipeline),
                rec.clone(),
                url.clone(),
                s.notification.clone(),
            );
            let (title_text, without_picture) = (
                title.to_owned(),
                toast_params(title, &body, &rec, url.as_deref(), &s.notification, None),
            );
            ctx.effect(Effect {
                name: "tasks.toast_thumbnail",
                run: Box::new(move |_env| {
                    // Only a picture file has a picture to show
                    let thumbnail = task_rec
                        .file_path
                        .as_deref()
                        .filter(|file| is_image_file(file))
                        .and_then(|file| pipeline.make_toast_thumbnail(task_rec.id, pixels, Some(file)))
                        .map(|path| path.to_string_lossy().into_owned());
                    Some(CommandRequest {
                        id: "notifications.show".into(),
                        params: toast_params(
                            &title_text,
                            &body,
                            &task_rec,
                            task_url.as_deref(),
                            &notification,
                            thumbnail.as_deref(),
                        ),
                    })
                }),
                failure: Some(CommandRequest {
                    id: "notifications.show".into(),
                    params: without_picture,
                }),
            });
        }
        // 4. The result to the clipboard, when the after-upload flag asks and the task produced one; the flags of this
        //    run (menu, window) win over the settings'.
        let copy_result = deps
            .pipeline
            .after_upload_for(TaskId(p.task))
            .map_or(s.copy_result_to_clipboard, |flags| {
                flags.contains(sx_contracts::flags::AfterUploadTasks::COPY_URL_TO_CLIPBOARD)
            });
        // Only a completed task with a result is copied
        if decision.status == TaskStatus::Completed && copy_result && !text.is_empty() {
            let copy = copy_text_of(&s.clipboard_content_format, &rec);
            let d = std::sync::Arc::clone(&deps);
            ctx.effect(Effect {
                name: "tasks.copy_result",
                run: Box::new(move |_env| {
                    // A busy clipboard loses only the copy.
                    let _ = d.clipboard.write_text(&copy);
                    None
                }),
                failure: None,
            });
        }
        // 4b. A stopped or failed upload takes its early link off the clipboard again, when the clipboard still holds it
        if let (true, Some(copied)) = (decision.clear_early_url_from_clipboard, early) {
            let d = std::sync::Arc::clone(&deps);
            ctx.effect(Effect {
                name: "tasks.clear_early_url",
                run: Box::new(move |_env| {
                    // Only the link this task put there is removed, never something the user copied since
                    if d.clipboard.read_text().ok().flatten().as_deref() == Some(copied.as_str()) {
                        // A busy clipboard keeps the link; nothing else can be done
                        let _ = d.clipboard.clear();
                    }
                    None
                }),
                failure: None,
            });
        }
        // 5. X1/I17: the file goes only after every requested upload succeeded.
        if let (true, Some(path)) = (decision.delete_file, rec.file_path.clone()) {
            let d = std::sync::Arc::clone(&deps);
            ctx.effect(Effect {
                name: "tasks.delete_file_after",
                run: Box::new(move |_env| {
                    // A file that is already gone is what was asked for; another failure is only a warning.
                    let _ = d.fs.delete(Path::new(&path));
                    None
                }),
                failure: None,
            });
        }
        // 6. A completed task no longer needs its pixels. A failed or stopped one whose file was saved lets them go too: the
        //    file and the encoded picture are enough for a retry (plan v6 card L3); one without a file keeps them, they are
        //    all there is.
        if rec.state == TaskState::Completed {
            deps.pipeline.release(rec.id);
        } else if rec.file_path.is_some() && matches!(rec.state, TaskState::Failed(_) | TaskState::Stopped) {
            deps.pipeline.drop_pixels(rec.id);
        }
        Ok(())
    }
}

/// The params of `notifications.show` for a finished task; `thumbnail` is the small picture file the toast shows (the actions
/// of the toast keep acting on the task's own file).
fn toast_params(
    title: &str,
    body: &str,
    rec: &TaskRecord,
    url: Option<&str>,
    notification: &Value,
    thumbnail: Option<&str>,
) -> Value {
    let image = rec.file_path.as_deref().filter(|p| is_image_file(p));
    json!({
        "context": {
            "title": title,
            "text": body,
            "url": url,
            "filePath": rec.file_path,
            "isImageFile": image.is_some(),
            "imagePath": thumbnail,
        },
        "settings": notification,
        "fullscreenActive": false,
    })
}
