//! uPaste: a paste API with an optional bearer key.
//!
//! Original: `TextUploaders/Upaste.cs`. Ported from: `$TS destinations/text-hosts.ts` (uPaste).

use serde_json::Value;
use sx_http_codec::HttpMethod;

use super::pastebin::empty_result;
use crate::destinations::common::{flag, setting, text_result, try_parse_json, upload_text};
use crate::destinations::{Env, Uploaded};

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, _file_name: &str, data: &[u8]) -> Uploaded {
    let text = upload_text(data);
    // Nothing to send for an empty text
    if text.is_empty() {
        return Ok(empty_result(env));
    }
    let key = setting(env.config, "UpasteUserKey");
    // A user key signs the request; without it the paste is anonymous
    let bearer = format!("Bearer {key}");
    // The header only exists with a key
    let headers: Vec<(&str, &str)> = if key.is_empty() {
        vec![]
    } else {
        vec![("Authorization", bearer.as_str())]
    };
    // Public is 0, private 1
    let privacy = if flag(env.config, "UpasteIsPublic") {
        "0"
    } else {
        "1"
    };
    let response = env.requester.send_multipart(
        "https://upaste.me/api/v2/paste",
        &[("paste", text.as_str()), ("privacy", privacy), ("expire", "0")],
        &headers,
        HttpMethod::Post,
    )?;
    let mut result = text_result(env.requester, response.clone());
    // A parsed answer is a success with a link, or an error text
    if let Some(parsed) = response.as_deref().and_then(try_parse_json) {
        let status = parsed.get("status").and_then(Value::as_str).unwrap_or("");
        // The status word has no fixed letter case
        if status.eq_ignore_ascii_case("success") {
            result.url = parsed
                .pointer("/paste/link")
                .and_then(Value::as_str)
                .map(str::to_owned);
        } else {
            env.requester
                .add_error(parsed.get("error").and_then(Value::as_str).unwrap_or(""));
            result.errors = env.requester.errors();
        }
    }
    Ok(result)
}
