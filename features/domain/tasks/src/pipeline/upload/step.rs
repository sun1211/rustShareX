//! The `upload` step: policies, large-file and destination questions, the destination, the retries and the
//! after-upload steps on the result.

use super::after::{self, Context};
use super::document::overlay_upload_settings;
use super::{
    Attempt, UploadError, UploadPipeline, UploadRequest, UploadSettings, destination_id_for,
    with_destination_id,
};
use crate::model::{AwaitKind, Decision, Outcome, StepReport, StepSpec};
use crate::pipeline::interactive_steps::preview_of;
use crate::pipeline::store::Pipeline;
use crate::policy::SKIP_UPLOAD;
use crate::registry::{StepCx, StepExecutor};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::flags::{AfterCaptureTasks, AfterUploadTasks};
use sx_contracts::ids::TaskId;
use sx_pipeline_plan::{
    DataType, FILE_UPLOADER, TaskJob, UploadBlockReason, UploadDecision, data_type_by_extension,
    is_upload_allowed, is_url_expected_after_upload, needs_large_file_warning, plan_retries,
    prepare_upload_file_name,
};

/// The step executor.
pub(super) struct UploadStep {
    pipe: Arc<Pipeline>,
    up: Arc<UploadPipeline>,
}

/// The data one upload sends.
struct Data {
    name: String,
    bytes: Vec<u8>,
    data_type: DataType,
}

impl UploadStep {
    pub(super) fn new(pipe: Arc<Pipeline>, up: Arc<UploadPipeline>) -> Self {
        Self { pipe, up }
    }
}

impl StepExecutor for UploadStep {
    fn run(&self, _step: &StepSpec, cx: &StepCx) -> StepReport {
        let mut s = self.up.settings();
        // The members the task's own run brought (a workflow's destinations, after-upload tasks, link rewrite) replace the
        // step's own, for this task only (ADR 0023)
        if let Some(own) = self.pipe.task_settings_of(cx.task) {
            s = overlay_upload_settings(&s, &own);
        }
        // The after-upload flags the user chose for this run (quick task menu, after-capture window) win over the settings'
        if let Some(flags) = self.pipe.after_upload_for(cx.task) {
            s.after_upload = flags.bits();
        }
        // The destination the after-capture window picked for this run replaces the settings' one, for this run only
        // (Original: the chosen radio sets this task's own settings; `$TS` `withDestinationId(settings, "image", id)`)
        if let Some(id) = self.pipe.destination_for(cx.task) {
            with_destination_id(&mut s.destinations, DataType::Image, &id);
        }
        // Debug ▸ Test file upload: the picture goes through the file uploader to the file destination of the defaults
        // (Original: `UploadImage(Logo, ImageDestination.FileUploader, DefaultTaskSettings.FileDestination)`; `$TS`
        // `testImageSettings(defaults, true)`). Only this run's copy of the settings changes.
        if cx
            .payload
            .get("viaFileDestination")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            s.destinations.image_destination = FILE_UPLOADER.to_owned();
            s.destinations.image_file_destination = s.destinations.file_destination.clone();
        }
        // The after-capture flag of this run asks for the destination window (`$TS` `decodeAfterCaptureFlags(..).has("ShowBeforeUploadWindow")`)
        match self.pipe.run_flags_for(cx.task) {
            // A run with flags of its own (a capture, a quick task) decides alone
            Some(flags) => {
                s.show_before_upload_window = flags.contains(AfterCaptureTasks::SHOW_BEFORE_UPLOAD_WINDOW);
            }
            // Any other task (a file the user asked to upload) follows the settings: the document's default after-capture
            // tasks, or the pipeline's own flags
            None => {
                s.show_before_upload_window |= self
                    .pipe
                    .flags_for(cx.task)
                    .contains(AfterCaptureTasks::SHOW_BEFORE_UPLOAD_WINDOW);
            }
        }
        // 1. The policy wins over the setting, so the message names the real cause.
        if let UploadDecision::Blocked(reason) = is_upload_allowed(s.policy_disable_upload, s.disable_upload)
        {
            // The message tells the user who disabled the upload.
            return stopped(match reason {
                UploadBlockReason::Policy => "Upload is disabled by your administrator.",
                UploadBlockReason::Setting => "Upload is disabled in the application settings.",
            });
        }
        let job = job_of(cx.payload);
        // 2. Shorten and share tasks work on the URL they were given; nothing is uploaded.
        if matches!(job, TaskJob::ShortenUrl | TaskJob::ShareUrl) {
            return self.link_job(&s, job, cx);
        }
        // 3. The data: the task's file, else the encoded picture, else its text.
        let Some(data) = self.load(&s, cx) else {
            return StepReport::fail("The task has no data to upload");
        };
        // 4. The questions before the upload: a large file and the destination window.
        let destination = match self.gate(&s, &data, cx) {
            Gate::Go(destination) => destination,
            Gate::Ask(report) => return *report,
            Gate::Stop => return stopped(""),
            // Cancel in the destination window: nothing is uploaded, the task completes and expects no URL
            Gate::Skip => {
                let mut report = StepReport::done();
                report.patch.url_expected = Some(false);
                // The skipped upload ends the step here
                return report;
            }
        };
        let destination = destination.unwrap_or_else(|| {
            destination_id_for(&s, data.data_type, &data.name, &|id| self.up.port().is_known(id))
        });
        // The after-upload window opens when the settings ask for it and the completion toast is on (FS-07-07: the window
        // lives inside the toast branch); its picture's size is read now, before the bytes go to the host
        let wants_window =
            s.after_upload & AfterUploadTasks::SHOW_AFTER_UPLOAD_WINDOW.bits() != 0 && self.toast_on();
        // Only a window that opens needs the size, so a plain upload never decodes its picture
        let image_size = if wants_window { image_size_of(&data) } else { None };
        // 5. The upload with its retries.
        let request = UploadRequest {
            task: cx.task,
            destination: destination.clone(),
            file_name: prepare_upload_file_name(&data.name, s.replace_problematic),
            data_type: type_name(data.data_type).to_owned(),
            data: data.bytes,
            ftp_index: s.override_ftp.then_some(s.ftp_index),
            custom_uploader_index: s.override_custom_uploader.then_some(s.custom_uploader_index),
        };
        // The attempts end with a result, a stop or a destination without settings.
        let attempt = match self.attempts(&s, &request, cx) {
            Ok(attempt) => attempt,
            // A stop ends the task quietly.
            Err(Ended::Stopped) => return stopped(""),
            // A missing configuration fails the task with the original text.
            Err(Ended::Missing) => return StepReport::fail(&missing(&destination)),
        };
        // 6. A failed upload ends the task with the last attempt's errors; errors beside a link do not fail it.
        if let Some(first) = attempt.errors.first().filter(|_| attempt.is_error()) {
            let mut report = StepReport::fail(first);
            // The response of a failed upload is what the response window explains it with
            report.patch.response = attempt.response.clone();
            // With the status, the address and the headers it came with
            report.patch.response_status = attempt.response_status;
            report.patch.response_url.clone_from(&attempt.response_url);
            report
                .patch
                .response_headers
                .clone_from(&attempt.response_headers);
            report.errors = attempt.errors.iter().skip(1).cloned().collect();
            // Later errors travel in the report; the first one is the failure text.
            return report;
        }
        // 7. Original: `WorkerTask.ThreadDoWork` runs the after-upload steps only when `IsURLExpected && !IsError`. A destination
        // that promises no link (Email, a Dropbox without sharing) ends quietly: no "URL is empty." and no after-upload step.
        if !attempt.url_expected {
            return without_link(destination, attempt);
        }
        // 8. A worked upload that promised a link and gave none is a failure of its own.
        let Some(url) = attempt.url.clone().filter(|u| !u.is_empty()) else {
            return StepReport::fail("URL is empty.");
        };
        // 9. The after-upload steps on the URL.
        let file_path = cx.file_path;
        let done = after::run(
            &self.up,
            &self.pipe,
            &s,
            job,
            &url,
            &Context {
                file_name: &data.name,
                file_path,
            },
            cx.cancel,
        );
        let mut report = StepReport::done();
        // The errors the upload kept beside its link join the task, then the after-upload errors (`$TS addError(ctx, final.result.errors)`).
        report.errors = attempt.errors;
        report.errors.extend(done.errors);
        report.patch.url = Some(done.url);
        report.patch.shortened_url = done.shortened;
        report.patch.thumbnail_url = attempt.thumbnail_url;
        report.patch.response = attempt.response;
        // The response window's status line, address and headers
        report.patch.response_status = attempt.response_status;
        report.patch.response_url = attempt.response_url;
        report.patch.response_headers = attempt.response_headers;
        report.patch.deletion_url = attempt.deletion_url;
        report.patch.host = Some(destination);
        // A file named by the pattern shows that name in the task list, as `$TS` `info.fileName` does
        if s.use_name_pattern {
            report.patch.file_name = Some(data.name.clone());
        }
        // The QR code window shows the link the steps ended with
        report.patch.qr_code = done.qr;
        // The window opens when the settings ask for it and the completion toast is on (FS-07-07: it lives inside the toast)
        report.patch.show_window = Some(wants_window);
        // The window closes by itself when the task's settings say so (`$TS` `upload-windows-service.ts` `autoClose`)
        report.patch.auto_close_window = Some(wants_window && s.auto_close_after_upload_form);
        // What the window draws beside the URL: the picture's size and the user's clipboard formats (Custom rows)
        if wants_window {
            report.patch.image_size = image_size;
            report.patch.custom_formats = Some(s.clipboard_formats.clone());
        }
        report.patch.url_expected = Some(is_url_expected_after_upload(job));
        report
    }
}

/// The width and height of the picture in `data`; `None` for data that is no picture or cannot be decoded.
fn image_size_of(data: &Data) -> Option<(u32, u32)> {
    // Only a picture has a size
    if !matches!(data.data_type, DataType::Image) {
        return None;
    }
    sx_codecs::decode_image_raw(&data.bytes)
        .ok()
        .map(|image| (image.width(), image.height()))
}

/// The text of the settings-missing error.
fn missing(destination: &str) -> String {
    // The label is the destination's name without its kind.
    let label = destination.split_once(':').map_or(destination, |(_, name)| name);
    format!(
        "{label} configuration is invalid or missing. Please check Destination settings window to configure it."
    )
}

/// Why the attempts ended without a result.
enum Ended {
    Stopped,
    Missing,
}

/// What the questions before the upload decided.
enum Gate {
    /// Upload now, to this destination when the window chose one.
    Go(Option<String>),
    /// A question to the user (boxed: the report is big).
    Ask(Box<StepReport>),
    /// The user cancelled.
    Stop,
    /// The user skipped the upload in the destination window: the task completes without one.
    Skip,
}

/// A quiet stop; no URL is expected from a task that did not upload.
fn stopped(message: &str) -> StepReport {
    let mut report = StepReport::new(Outcome::Stop);
    report.patch.url_expected = Some(false);
    // Only a stop with a reason shows a text.
    if !message.is_empty() {
        report.status_text = Some(message.to_owned());
    }
    report
}

/// The end of an upload whose destination promises no link: what it returned stays on the task, nothing follows it, and the
/// missing link is no error (Original: `UploadResult.IsURLExpected = false`; `$TS` `info.result.urlExpected = false`).
fn without_link(destination: String, attempt: Attempt) -> StepReport {
    let mut report = StepReport::done();
    // Whatever the destination did return is recorded as it came (a link that was not promised may still be there)
    report.patch.url = attempt.url;
    report.patch.thumbnail_url = attempt.thumbnail_url;
    report.patch.response = attempt.response;
    // The response window's status line, address and headers
    report.patch.response_status = attempt.response_status;
    report.patch.response_url = attempt.response_url;
    report.patch.response_headers = attempt.response_headers;
    report.patch.deletion_url = attempt.deletion_url;
    report.patch.host = Some(destination);
    // The task shows no link and expects none
    report.patch.url_expected = Some(false);
    report
}

/// The job of the task from its payload.
fn job_of(payload: &Value) -> TaskJob {
    // Only the two URL jobs change what the step does.
    match payload.get("job").and_then(Value::as_str) {
        Some("ShortenUrl") => TaskJob::ShortenUrl,
        Some("ShareUrl") => TaskJob::ShareUrl,
        _ => TaskJob::Job,
    }
}

/// The name of a data type in requests.
const fn type_name(t: DataType) -> &'static str {
    // One name per data type.
    match t {
        DataType::Image => "image",
        DataType::Text => "text",
        DataType::File => "file",
    }
}

impl UploadStep {
    /// Shortens or shares the URL of the payload.
    fn link_job(&self, s: &UploadSettings, job: TaskJob, cx: &StepCx) -> StepReport {
        let url = cx.payload.get("url").and_then(Value::as_str).unwrap_or_default();
        // An empty URL leaves nothing to shorten or share.
        if url.is_empty() {
            return stopped("");
        }
        let done = after::run(
            &self.up,
            &self.pipe,
            s,
            job,
            url,
            &Context {
                file_name: "",
                file_path: None,
            },
            cx.cancel,
        );
        let mut report = StepReport::done();
        report.errors = done.errors;
        report.patch.shortened_url = done.shortened;
        report.patch.qr_code = done.qr;
        report.patch.url_expected = Some(is_url_expected_after_upload(job));
        // A share task records no URL of its own.
        if job == TaskJob::ShortenUrl {
            report.patch.url = Some(done.url);
        }
        report
    }

    /// The data of the task and its name; `s` holds the extension lists and the name pattern.
    fn load(&self, s: &UploadSettings, cx: &StepCx) -> Option<Data> {
        // The data type the task declared, when it did.
        let declared = match cx.payload.get("dataType").and_then(Value::as_str) {
            Some("image") => Some(DataType::Image),
            Some("text") => Some(DataType::Text),
            Some("file") => Some(DataType::File),
            _ => None,
        };
        // 0. A URL to download: the file behind it is what uploads.
        if let Some(url) = cx.payload.get("downloadUrl").and_then(Value::as_str) {
            // A failed download leaves the task without data
            let (name, bytes) = self.up.port().download(url).ok()?;
            // The type comes from the extension lists of the settings
            let data_type = data_type_by_extension(&name, &s.image_extensions, &s.text_extensions);
            // The downloaded file is the data to upload, named by the pattern when the settings ask
            return Some(Data {
                name: self.upload_name(s, name),
                bytes,
                data_type,
            });
        }
        // 1. A file that exists is uploaded as it is.
        if let Some(path) = cx.file_path {
            // A vanished file falls through to the other sources.
            if let Ok(bytes) = self.pipe.fs.read(Path::new(path)) {
                let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned();
                // The task's own type wins; else the extension lists of the settings decide
                let data_type = declared.unwrap_or_else(|| {
                    data_type_by_extension(&name, &s.image_extensions, &s.text_extensions)
                });
                // A file that exists is sent as it is, under the pattern's name when the settings ask.
                return Some(Data {
                    name: self.upload_name(s, name),
                    bytes,
                    data_type,
                });
            }
        }
        // 2. The encoded picture of a capture that was never saved.
        if let Some(encoded) = self.pipe.slot(cx.task).and_then(|slot| slot.encoded) {
            return Some(Data {
                name: encoded.name,
                bytes: encoded.bytes.as_ref().clone(),
                data_type: DataType::Image,
            });
        }
        // 3. The text of a text task.
        let text = cx.payload.get("text").and_then(Value::as_str)?;
        let name = cx
            .payload
            .get("fileName")
            .and_then(Value::as_str)
            .unwrap_or("text.txt");
        Some(Data {
            name: name.to_owned(),
            bytes: text.as_bytes().to_vec(),
            data_type: DataType::Text,
        })
    }

    /// The name a file uploads under: its own, or the name pattern's with the file's extension when
    /// `FileUploadUseNamePattern` is on (Original: `UploadManager.UploadFile` with `FileUploadUseNamePattern`).
    fn upload_name(&self, s: &UploadSettings, name: String) -> String {
        // Without the option the file keeps its own name
        if !s.use_name_pattern {
            return name;
        }
        // The text after the last dot is the extension the pattern's name keeps; none gives a name without one
        let extension = name.rsplit_once('.').map_or("", |(_, ext)| ext);
        // A pattern that cannot be parsed leaves the file's own name
        self.pipe
            .pattern_file_name(&s.name_pattern, extension)
            .unwrap_or(name)
    }

    /// The large-file question and the destination window, and what the user answered.
    fn gate(&self, s: &UploadSettings, data: &Data, cx: &StepCx) -> Gate {
        // An answer naming a destination comes from the window, which asks after the large-file question; the window
        // names it `destination:<id>` (the namespace of its answers), the id itself holds a colon too.
        match &cx.answer {
            // The window's Cancel skips the upload
            Some(Decision::Choice(id)) if id == SKIP_UPLOAD => return Gate::Skip,
            Some(Decision::Choice(id)) if id.contains(':') => {
                let id = id.strip_prefix("destination:").unwrap_or(id);
                // The upload goes to the destination the window chose
                return Gate::Go(Some(id.to_owned()));
            }
            _ => {}
        }
        // A cancel or a refusal ends the task.
        if matches!(cx.answer, Some(Decision::Cancel | Decision::Reject)) {
            return Gate::Stop;
        }
        let size = u64::try_from(data.bytes.len()).unwrap_or(u64::MAX);
        let large = needs_large_file_warning(size, s.show_large_file_size_warning, s.binary_units);
        // No answer yet: the large file asks first.
        if large && cx.answer.is_none() {
            let mut report = ask(AwaitKind::Confirm, "upload.large_file");
            // The window shows the size and the limit it was asked for (S-PIPE-05); the limit is whole MB (or MiB)
            report.patch.dialog = Some(json!({
                "kind": "largeFile",
                "sizeBytes": size,
                "limitMb": s.show_large_file_size_warning.max(0.0) as u64,
            }));
            // The task waits at the large-file question
            return Gate::Ask(Box::new(report));
        }
        // Then the destination window, when the settings want it: it lists the configured destinations of the data type
        // and starts on the one the upload would use.
        if s.show_before_upload_window {
            let custom_index = s.override_custom_uploader.then_some(s.custom_uploader_index);
            let choices = self.up.port().choices(type_name(data.data_type), custom_index);
            let ids: Vec<&str> = choices.iter().map(|c| c.id.as_str()).collect();
            let current =
                destination_id_for(s, data.data_type, &data.name, &|id| self.up.port().is_known(id));
            let mut report = ask(
                AwaitKind::BeforeUpload,
                &format!("upload.destination:{}", ids.join(",")),
            );
            report.patch.dialog = Some(json!({
                "fileName": data.name,
                "destinations": choices,
                "current": current,
                // A picture previews in the window; any other data shows its name (S-PIPE-02)
                "image": self.preview(data, cx.task),
            }));
            // The task waits at the before-upload window
            return Gate::Ask(Box::new(report));
        }
        Gate::Go(None)
    }

    /// Whether the completion toast is on (`ShowToastNotificationAfterTaskCompleted`, on while the settings say nothing).
    fn toast_on(&self) -> bool {
        self.pipe
            .settings()
            .notification
            .get("showToastNotificationAfterTaskCompleted")
            .and_then(Value::as_bool)
            .unwrap_or(true)
    }

    /// The picture the destination window previews (its file, width and height); `Null` for data that is no picture or
    /// that cannot be decoded, which the window shows as "No preview available".
    fn preview(&self, data: &Data, task: TaskId) -> Value {
        // Only a picture has a preview
        if !matches!(data.data_type, DataType::Image) {
            return Value::Null;
        }
        sx_codecs::decode_image_raw(&data.bytes)
            .ok()
            .and_then(|image| preview_of(&self.pipe, task, &image))
            .unwrap_or(Value::Null)
    }

    /// Uploads with `MaxUploadFailRetry` retries and a pause; the last attempt's result stays.
    fn attempts(&self, s: &UploadSettings, request: &UploadRequest, cx: &StepCx) -> Result<Attempt, Ended> {
        let plan = plan_retries(s.max_upload_fail_retry);
        let pause = s.retry_pause_ms.unwrap_or(plan.pause_ms);
        let mut last = Attempt::default();
        // One attempt per round; the first has no pause.
        for round in 0..plan.attempts {
            // The pause between attempts is cut short by a stop.
            if round > 0 {
                sleep_unless_stopped(pause, cx);
            }
            // A stopped task makes no further attempt.
            if cx.cancel.is_cancelled() {
                return Err(Ended::Stopped);
            }
            // The early link goes to the clipboard when the settings ask and the link would be copied anyway
            let copies_early =
                s.early_copy_url && s.after_upload & AfterUploadTasks::COPY_URL_TO_CLIPBOARD.bits() != 0;
            // The destination tells the link before the upload ends; the pipeline remembers it for the failure case
            let early = |url: &str| self.copy_early(cx, url);
            // The port reports the link through `early` while the request runs; without the option the plain upload runs
            let attempt = if copies_early {
                self.up.port().upload_early(request, cx.cancel, &early)
            } else {
                self.up.port().upload(request, cx.cancel)
            };
            // A worked attempt ends the loop; a failed one is kept and tried again.
            match attempt {
                Ok(attempt) => {
                    // Errors alone do not fail an attempt that brought its link (`$TS isResultError`)
                    let worked = !attempt.is_error();
                    last = attempt;
                    // Success ends the loop.
                    if worked {
                        break;
                    }
                }
                // A stop is final.
                Err(UploadError::Cancelled) => return Err(Ended::Stopped),
                Err(UploadError::NotConfigured) => {
                    self.up.port().open_settings(&request.destination);
                    // The destination settings open at the destination that lacks them.
                    return Err(Ended::Missing);
                }
            }
        }
        Ok(last)
    }
}

impl UploadStep {
    /// Copies the link the destination announced before its upload ended, and remembers it so that a failed or stopped
    /// task takes it off the clipboard again (`$TS` `clipboardService.copyEarlyUrl`).
    fn copy_early(&self, cx: &StepCx, url: &str) {
        // Nothing to copy yet
        if url.is_empty() {
            return;
        }
        // A busy clipboard loses only the early copy; the link is remembered only when it got there
        if self.pipe.clipboard.write_text(url).is_ok() {
            self.pipe.put_early_url(cx.task, url);
        }
    }
}

/// A question to the user, asked through the task's question text; the destination pick is a menu answer.
fn ask(kind: AwaitKind, question: &str) -> StepReport {
    let mut report = StepReport::new(Outcome::Await(kind));
    report.patch.question = Some(question.to_owned());
    report
}

/// Waits `ms`, in small slices so that a stop ends the wait.
fn sleep_unless_stopped(ms: u64, cx: &StepCx) {
    let mut left = ms;
    // Slices of at most 20 ms until the time is up or the task stopped.
    while left > 0 && !cx.cancel.is_cancelled() {
        let slice = left.min(20);
        std::thread::sleep(Duration::from_millis(slice));
        left -= slice;
    }
}
