//! Paste2: a form post that redirects to the new paste.
//!
//! Original: `TextUploaders/Paste2.cs`. Ported from: `$TS destinations/text-hosts.ts` (Paste2).

use sx_http_codec::HttpMethod;

use super::{pastebin::empty_result, task_format};
use crate::destinations::common::{text_result, upload_text};
use crate::destinations::{Env, Uploaded};

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, _file_name: &str, data: &[u8]) -> Uploaded {
    let text = upload_text(data);
    // Nothing to send for an empty text
    if text.is_empty() {
        return Ok(empty_result(env));
    }
    let format = task_format(env.config).unwrap_or("text");
    let args = [
        ("code", text.as_str()),
        ("lang", format),
        ("description", ""),
        ("parent", ""),
    ];
    let response = env
        .requester
        .send_multipart("https://paste2.org/", &args, &[], HttpMethod::Post)?;
    let mut result = text_result(env.requester, response);
    // The page the form posted to redirects to the new paste
    result.url = env.requester.last().map(|last| last.response_url);
    Ok(result)
}
