//! After-upload planning (`$ORIG WorkerTask.DoAfterUploadJobs`, flow 08 §7) and the URL rewrites it uses.

use fancy_regex::Regex;
use sx_contracts::flags::AfterUploadTasks as U;

use crate::types::{AfterUploadStep, TaskJob};

/// What the after-upload planner reads besides the flags.
#[derive(Clone, Debug)]
pub struct AfterUploadOptions {
    /// The job kind.
    pub job: TaskJob,
    /// Rewrite the URL with the regex.
    pub url_regex_replace: bool,
    /// Regex pattern.
    pub url_regex_replace_pattern: String,
    /// Regex replacement.
    pub url_regex_replace_replacement: String,
    /// Force `https`.
    pub result_force_https: bool,
    /// Characters of the uploaded URL.
    pub url_length: usize,
    /// A positive value shortens longer URLs automatically.
    pub auto_shorten_url_length: usize,
}

/// The after-upload steps in their fixed order.
#[must_use]
pub fn plan_after_upload(flags: U, options: &AfterUploadOptions) -> Vec<AfterUploadStep> {
    let mut steps = Vec::new();
    // Rewrites run first so everything after them sees the final URL
    if options.url_regex_replace {
        steps.push(AfterUploadStep::UrlRegexReplace {
            pattern: options.url_regex_replace_pattern.clone(),
            replacement: options.url_regex_replace_replacement.clone(),
        });
    }
    // The scheme rewrite follows the regex
    if options.result_force_https {
        steps.push(AfterUploadStep::ForceHttps);
    }
    let is_share_job = options.job == TaskJob::ShareUrl;
    let is_shorten_job = options.job == TaskJob::ShortenUrl;
    let auto_shorten =
        options.auto_shorten_url_length > 0 && options.url_length > options.auto_shorten_url_length;
    // Shorten: never for share jobs; by flag, job kind or the length rule
    if !is_share_job && (flags.contains(U::USE_URL_SHORTENER) || is_shorten_job || auto_shorten) {
        steps.push(AfterUploadStep::ShortenUrl);
    }
    // Share: never for shorten jobs
    if !is_shorten_job && (flags.contains(U::SHARE_URL) || is_share_job) {
        steps.push(AfterUploadStep::ShareUrl);
    }
    // Copy, open and QR close the list in that order
    if flags.contains(U::COPY_URL_TO_CLIPBOARD) {
        steps.push(AfterUploadStep::CopyUrl);
    }
    // Open the URL after copying it
    if flags.contains(U::OPEN_URL) {
        steps.push(AfterUploadStep::OpenUrl);
    }
    // The QR window comes last
    if flags.contains(U::SHOW_QR_CODE) {
        steps.push(AfterUploadStep::ShowQrCode);
    }
    steps
}

/// For share jobs the URL is not expected afterwards (nothing is copied or recorded as an upload URL).
#[must_use]
pub fn is_url_expected_after_upload(job: TaskJob) -> bool {
    job != TaskJob::ShareUrl
}

/// `ResultForceHTTPS`: a leading `http://` (any case) becomes `https://`.
#[must_use]
pub fn force_https_url(url: &str) -> String {
    // Only a leading scheme counts; the prefix is ASCII so the slice is on a char boundary
    match url.get(..7) {
        Some(head) if head.eq_ignore_ascii_case("http://") => format!("https://{}", &url[7..]),
        _ => url.to_string(),
    }
}

/// The URL after the user's regex, and the error when the pattern did not compile or run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UrlRegexResult {
    /// The rewritten URL (unchanged on error).
    pub url: String,
    /// The pattern error, when there was one.
    pub error: Option<String>,
}

/// Applies the regex to the first match; an invalid pattern leaves the URL untouched and reports the error.
#[must_use]
pub fn apply_url_regex(url: &str, pattern: &str, replacement: &str) -> UrlRegexResult {
    // The pattern is user text and may be invalid
    let regex = match Regex::new(pattern) {
        Ok(regex) => regex,
        Err(error) => {
            // Keep the URL and report the compile error
            return UrlRegexResult {
                url: url.to_string(),
                error: Some(error.to_string()),
            };
        }
    };
    // `replace` changes the first match only, like the original default
    match regex.try_replacen(url, 1, replacement) {
        Ok(replaced) => UrlRegexResult {
            url: replaced.into_owned(),
            error: None,
        },
        Err(error) => UrlRegexResult {
            url: url.to_string(),
            error: Some(error.to_string()),
        },
    }
}
