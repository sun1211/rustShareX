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
    // The first match only, like the original default; no match leaves the URL as is
    match regex.captures(url) {
        Ok(None) => UrlRegexResult {
            url: url.to_string(),
            error: None,
        },
        Ok(Some(caps)) => {
            // The whole match gives the span that the expanded replacement takes over
            let whole = caps.get(0).map_or(0..0, |m| m.range());
            let expanded = expand_js_replacement(replacement, url, &caps);
            UrlRegexResult {
                url: format!("{}{}{}", &url[..whole.start], expanded, &url[whole.end..]),
                error: None,
            }
        }
        Err(error) => UrlRegexResult {
            url: url.to_string(),
            error: Some(error.to_string()),
        },
    }
}

/// Expands a JavaScript `String.replace` replacement: `$$`, `$&`, `` $` ``, `$'`, `$n` and `$nn` (a missing group stays literal).
fn expand_js_replacement(replacement: &str, url: &str, caps: &fancy_regex::Captures<'_, str>) -> String {
    let whole = caps.get(0).map_or(0..0, |m| m.range());
    let chars: Vec<char> = replacement.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    // Walk the replacement; only a `$` starts a token
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        // Plain characters are copied as they are
        if c != '$' {
            out.push(c);
            i += 1;
            continue;
        }
        // Pick the token by the character after the `$`
        match next {
            // `$$` is one dollar
            Some('$') => {
                out.push('$');
                i += 2;
            }
            // `$&` is the whole match
            Some('&') => {
                out.push_str(&url[whole.clone()]);
                i += 2;
            }
            // `` $` `` is the text before the match
            Some('`') => {
                out.push_str(&url[..whole.start]);
                i += 2;
            }
            // `$'` is the text after the match
            Some('\'') => {
                out.push_str(&url[whole.end..]);
                i += 2;
            }
            // `$n` / `$nn` is a group when it exists (two digits win when valid)
            Some(d) if d.is_ascii_digit() => {
                let one = d.to_digit(10).map_or(0, |n| n as usize);
                let two = chars
                    .get(i + 2)
                    .and_then(|t| t.to_digit(10))
                    .map(|t| one * 10 + t as usize);
                // The two-digit form needs an existing non-zero group
                let (index, width) = match two {
                    Some(n) if n >= 1 && n < caps.len() => (n, 3),
                    _ => (one, 2),
                };
                // Group 0 and missing groups are literal text, like JavaScript
                if index >= 1 && index < caps.len() {
                    out.push_str(caps.get(index).map_or("", |m| m.as_str()));
                    i += width;
                } else {
                    out.push('$');
                    i += 1;
                }
            }
            // Any other `$` is literal
            _ => {
                out.push('$');
                i += 1;
            }
        }
    }
    out
}
