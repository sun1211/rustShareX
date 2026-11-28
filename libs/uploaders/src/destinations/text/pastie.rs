//! Pastie: a form post that redirects to the new paste.
//!
//! Original: `TextUploaders/Pastie.cs`. Ported from: `$TS destinations/text-hosts.ts` (Pastie).

use sx_http_codec::HttpMethod;

use super::pastebin::empty_result;
use crate::destinations::common::{flag, text_result, upload_text};
use crate::destinations::{Env, Uploaded};

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, _file_name: &str, data: &[u8]) -> Uploaded {
    let text = upload_text(data);
    // Nothing to send for an empty text
    if text.is_empty() {
        return Ok(empty_result(env));
    }
    // A public paste is not restricted
    let restricted = if flag(env.config, "PastieIsPublic") {
        "0"
    } else {
        "1"
    };
    let args = [
        ("paste[body]", text.as_str()),
        ("paste[restricted]", restricted),
        ("paste[authorization]", "burger"),
    ];
    let response =
        env.requester
            .send_url_encoded(HttpMethod::Post, "http://pastie.org/pastes", &args, &[])?;
    let mut result = text_result(env.requester, response);
    // The form redirects to the new paste
    result.url = env.requester.last().map(|last| last.response_url);
    Ok(result)
}
