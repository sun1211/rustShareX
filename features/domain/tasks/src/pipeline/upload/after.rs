//! The after-upload steps on an upload's URL, in the original's order: regex, HTTPS, shorten, share, copy, open, QR.

use super::{Attempt, UploadPipeline, UploadSettings};
use crate::pipeline::store::Pipeline;
use sx_contracts::cancel::Cancel;
use sx_contracts::flags::AfterUploadTasks;
use sx_pipeline_plan::{
    AfterUploadOptions, AfterUploadStep, TaskJob, apply_url_regex, force_https_url, plan_after_upload,
};
use sx_tokens::{UploadInfoInput, UploadResult, format_upload_info};

/// The URLs and error texts after the steps ran.
pub(super) struct Finished {
    /// The URL after the rewrites.
    pub url: String,
    /// The shortened URL, when a shortener ran and worked.
    pub shortened: Option<String>,
    /// Errors the steps added; the upload itself stays a success.
    pub errors: Vec<String>,
    /// The link the QR code window is to show, when the QR step ran.
    pub qr: Option<String>,
}

/// What the formats may expand besides the URLs.
pub(super) struct Context<'a> {
    /// The task's file name.
    pub file_name: &'a str,
    /// The task's file path.
    pub file_path: Option<&'a str>,
}

/// Runs the steps the flags and the job ask for on `url`; `cancel` is the task's stop token, which the shortener and
/// the sharing service watch while they wait for their host.
pub(super) fn run(
    up: &UploadPipeline,
    pipe: &Pipeline,
    s: &UploadSettings,
    job: TaskJob,
    url: &str,
    ctx: &Context,
    cancel: &dyn Cancel,
) -> Finished {
    let steps = plan_after_upload(
        AfterUploadTasks::from_bits_truncate(s.after_upload),
        &AfterUploadOptions {
            job,
            url_regex_replace: s.url_regex_replace,
            url_regex_replace_pattern: s.url_regex_replace_pattern.clone(),
            url_regex_replace_replacement: s.url_regex_replace_replacement.clone(),
            result_force_https: s.result_force_https,
            url_length: url.chars().count(),
            auto_shorten_url_length: s.auto_shorten_url_length,
        },
    );
    let mut done = Finished {
        url: url.to_owned(),
        shortened: None,
        errors: Vec::new(),
        qr: None,
    };
    // Each planned step changes the URL, adds errors or acts on the system.
    for step in steps {
        // The link every later step uses: the shortened one once there is one.
        let current = done.shortened.clone().unwrap_or_else(|| done.url.clone());
        // One arm per planned step kind.
        match step {
            // A bad pattern leaves the URL as it was and reports why.
            AfterUploadStep::UrlRegexReplace { pattern, replacement } => {
                let r = apply_url_regex(&done.url, &pattern, &replacement);
                done.url = r.url;
                // A pattern error is the task's error text.
                if let Some(error) = r.error {
                    done.errors.push(error);
                }
            }
            AfterUploadStep::ForceHttps => done.url = force_https_url(&done.url),
            AfterUploadStep::ShortenUrl => {
                // A shortener that fails adds its errors but keeps the URL.
                match up.port().shorten(&done.url, &s.shortener_destination, cancel) {
                    Ok(a) => absorb_shortened(&mut done, a),
                    Err(e) => done.errors.push(port_error(&e, "URL shortener")),
                }
            }
            AfterUploadStep::ShareUrl => {
                // Sharing errors only add texts.
                match up.port().share(&current, &s.sharing_destination, cancel) {
                    Ok(a) => done.errors.extend(a.errors),
                    Err(e) => done.errors.push(port_error(&e, "URL sharing service")),
                }
            }
            AfterUploadStep::CopyUrl => {
                let text = formatted(&s.clipboard_content_format, &current, &done, ctx);
                // A busy clipboard loses only the copy.
                let _ = pipe.clipboard.write_text(&text);
            }
            AfterUploadStep::OpenUrl => {
                let text = formatted(&s.open_url_format, &current, &done, ctx);
                // A launcher that refuses the URL is not a failed upload.
                let _ = pipe.launcher.open_url(&text);
            }
            AfterUploadStep::ShowQrCode => {
                // The port may show the window itself; the step also reports the link, which the step-done command
                // hands to the QR tool (the desktop port does not show it)
                up.port().show_qr(&current);
                done.qr = Some(current);
            }
        }
    }
    done
}

/// Takes the shortener's URL; its errors are the task's errors.
fn absorb_shortened(done: &mut Finished, attempt: Attempt) {
    // Original: `Info.Result.ShortenedURL = result.ShortenedURL; Info.Result.Errors.Add(result.Errors)` (`$TS` "shorten-url"):
    // a link the shortener gave is kept even when it reported an error beside it; an empty one never replaces the field
    if let Some(url) = attempt.url.filter(|u| !u.is_empty()) {
        done.shortened = Some(url);
    }
    // The shortener's errors always join the task's
    done.errors.extend(attempt.errors);
}

/// The text for a port failure of a kind of destination.
fn port_error(error: &super::UploadError, what: &str) -> String {
    // A missing destination setting reads like the upload's own message.
    match error {
        super::UploadError::NotConfigured => {
            format!(
                "{what} configuration is invalid or missing. Please check Destination settings window to configure it."
            )
        }
        super::UploadError::Cancelled => format!("{what} was stopped."),
    }
}

/// `format` over the upload-info tokens, or the plain link when there is no format.
fn formatted(format: &str, link: &str, done: &Finished, ctx: &Context) -> String {
    // No format means the link itself.
    if format.is_empty() {
        return link.to_owned();
    }
    format_upload_info(
        format,
        &UploadInfoInput {
            result: Some(UploadResult {
                url: Some(done.url.clone()),
                shortened_url: done.shortened.clone(),
                thumbnail_url: None,
                deletion_url: None,
            }),
            file_name: Some(ctx.file_name.to_owned()),
            file_path: ctx.file_path.map(str::to_owned),
            thumbnail_file_path: None,
            upload_duration_ms: None,
        },
    )
}
