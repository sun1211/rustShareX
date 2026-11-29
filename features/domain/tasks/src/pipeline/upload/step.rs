//! The `upload` step: policies, large-file and destination questions, the destination, the retries and the
//! after-upload steps on the result.

use super::after::{self, Context};
use super::{Attempt, UploadError, UploadPipeline, UploadRequest, UploadSettings, destination_id_for};
use crate::model::{AwaitKind, Decision, Outcome, StepReport, StepSpec};
use crate::pipeline::store::Pipeline;
use crate::registry::{StepCx, StepExecutor};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::flags::AfterUploadTasks;
use sx_pipeline_plan::{
    DataType, TaskJob, UploadBlockReason, UploadDecision, data_type_by_extension, is_upload_allowed,
    is_url_expected_after_upload, needs_large_file_warning, plan_retries, prepare_upload_file_name,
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
        // The after-upload flags the user chose for this run (quick task menu, after-capture window) win over the settings'
        if let Some(flags) = self.pipe.after_upload_for(cx.task) {
            s.after_upload = flags.bits();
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
        let Some(data) = self.load(cx) else {
            return StepReport::fail("The task has no data to upload");
        };
        // 4. The questions before the upload: a large file and the destination window.
        let destination = match self.gate(&s, &data, cx) {
            Gate::Go(destination) => destination,
            Gate::Ask(report) => return *report,
            Gate::Stop => return stopped(""),
        };
        let destination = destination.unwrap_or_else(|| {
            destination_id_for(&s, data.data_type, &data.name, &|id| self.up.port().is_known(id))
        });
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
        // 6. A failed upload ends the task with the last attempt's errors.
        if let Some(first) = attempt.errors.first() {
            let mut report = StepReport::fail(first);
            // The response of a failed upload is what the response window explains it with
            report.patch.response = attempt.response.clone();
            report.errors = attempt.errors.iter().skip(1).cloned().collect();
            // Later errors travel in the report; the first one is the failure text.
            return report;
        }
        // 7. A worked upload without a URL is a failure of its own.
        let Some(url) = attempt.url.clone().filter(|u| !u.is_empty()) else {
            return StepReport::fail("URL is empty.");
        };
        // 8. The after-upload steps on the URL.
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
        report.errors = done.errors;
        report.patch.url = Some(done.url);
        report.patch.shortened_url = done.shortened;
        report.patch.thumbnail_url = attempt.thumbnail_url;
        report.patch.response = attempt.response;
        report.patch.deletion_url = attempt.deletion_url;
        report.patch.host = Some(destination);
        // The window opens when the settings ask for it
        report.patch.show_window =
            Some(s.after_upload & AfterUploadTasks::SHOW_AFTER_UPLOAD_WINDOW.bits() != 0);
        report.patch.url_expected = Some(is_url_expected_after_upload(job));
        report
    }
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
        report.patch.url_expected = Some(is_url_expected_after_upload(job));
        // A share task records no URL of its own.
        if job == TaskJob::ShortenUrl {
            report.patch.url = Some(done.url);
        }
        report
    }

    /// The data of the task and its name.
    fn load(&self, cx: &StepCx) -> Option<Data> {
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
            let images = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"].map(str::to_owned);
            let data_type = data_type_by_extension(&name, &images, &[]);
            // The downloaded file is the data to upload
            return Some(Data {
                name,
                bytes,
                data_type,
            });
        }
        // 1. A file that exists is uploaded as it is.
        if let Some(path) = cx.file_path {
            // A vanished file falls through to the other sources.
            if let Ok(bytes) = self.pipe.fs.read(Path::new(path)) {
                let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned();
                let images = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"].map(str::to_owned);
                let data_type = declared.unwrap_or_else(|| data_type_by_extension(&name, &images, &[]));
                // A file that exists is sent as it is.
                return Some(Data {
                    name,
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

    /// The large-file question and the destination window, and what the user answered.
    fn gate(&self, s: &UploadSettings, data: &Data, cx: &StepCx) -> Gate {
        // An answer naming a destination comes from the window, which asks after the large-file question.
        match &cx.answer {
            Some(Decision::Choice(id)) if id.contains(':') => return Gate::Go(Some(id.clone())),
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
            return Gate::Ask(Box::new(ask(AwaitKind::Confirm, "upload.large_file")));
        }
        // Then the destination window, when the settings want it.
        if s.show_before_upload_window {
            let offered = self.up.port().offered(type_name(data.data_type));
            return Gate::Ask(Box::new(ask(
                AwaitKind::AfterCapture,
                &format!("upload.destination:{}", offered.join(",")),
            )));
        }
        Gate::Go(None)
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
            // A worked attempt ends the loop; a failed one is kept and tried again.
            match self.up.port().upload(request, cx.cancel) {
                Ok(attempt) => {
                    let worked = attempt.errors.is_empty();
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
