//! Slexy: a form post that redirects to the new paste.
//!
//! Original: `TextUploaders/Slexy.cs`. Ported from: `$TS destinations/text-hosts.ts` (Slexy).

use sx_http_codec::HttpMethod;

use super::{pastebin::empty_result, task_format};
use crate::destinations::common::{text_result, upload_text};
use crate::destinations::{Env, Uploaded};

/// Original: `SlexySettings`.
#[derive(Clone, Debug)]
pub struct Settings {
    /// The syntax of the paste.
    pub text_format: String,
    /// The author shown on the paste.
    pub author: String,
    /// Original: `Visibility == Privacy.Private`.
    pub is_private: bool,
    /// The description.
    pub description: String,
    /// Whether the page numbers lines.
    pub line_numbers: bool,
    /// Seconds; "0" = forever.
    pub expiration: String,
}

impl Settings {
    /// Original: `new SlexySettings()`: the defaults the service uses with the task's text format.
    pub fn new(text_format: &str) -> Self {
        Self {
            text_format: text_format.to_owned(),
            author: String::new(),
            is_private: true,
            description: String::new(),
            line_numbers: true,
            expiration: "2592000".to_owned(),
        }
    }
}

/// Original: `Upload` with the service's default settings.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    upload_with(
        env,
        file_name,
        data,
        &Settings::new(task_format(env.config).unwrap_or("text")),
    )
}

/// Original: `Upload` with explicit settings.
pub fn upload_with(env: &Env<'_>, _file_name: &str, data: &[u8], settings: &Settings) -> Uploaded {
    let text = upload_text(data);
    // Nothing to send for an empty text
    if text.is_empty() {
        return Ok(empty_result(env));
    }
    // The form wants 1 and 0
    let flag = |on: bool| if on { "1" } else { "0" };
    let args = [
        ("raw_paste", text.as_str()),
        ("author", settings.author.as_str()),
        ("comment", ""),
        ("desc", settings.description.as_str()),
        ("expire", settings.expiration.as_str()),
        ("language", settings.text_format.as_str()),
        ("linenumbers", flag(settings.line_numbers)),
        ("permissions", flag(settings.is_private)),
        ("submit", "Submit Paste"),
        ("tabbing", "true"),
        ("tabtype", "real"),
    ];
    let response =
        env.requester
            .send_multipart("http://slexy.org/index.php/submit", &args, &[], HttpMethod::Post)?;
    let mut result = text_result(env.requester, response);
    // The form redirects to the new paste
    result.url = env.requester.last().map(|last| last.response_url);
    Ok(result)
}
