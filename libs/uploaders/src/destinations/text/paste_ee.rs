//! Paste.ee: a JSON post with the auth token header.
//!
//! Original: `TextUploaders/Paste_ee.cs`. Ported from: `$TS destinations/text-hosts.ts` (Paste.ee).

use serde_json::json;
use sx_http_codec::HttpMethod;

use super::pastebin::empty_result;
use crate::destinations::common::{flag, non_empty, text_result, try_parse_json, upload_text};
use crate::destinations::{Env, Uploaded};
use crate::request::{CONTENT_TYPE_JSON, RequestOptions};

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, _file_name: &str, data: &[u8]) -> Uploaded {
    // The user's key, else the application's
    let key = non_empty(env.config, "Paste_eeUserKey").unwrap_or(&env.keys.paste_ee_application_key);
    // The original throws; the task shows the same text as an error
    if key.is_empty() {
        env.requester.add_error("API key is missing.");
        return Ok(empty_result(env));
    }
    let text = upload_text(data);
    // Nothing to send for an empty text
    if text.is_empty() {
        return Ok(empty_result(env));
    }
    let body = json!({
        "encrypted": flag(env.config, "Paste_eeEncryptPaste"),
        "description": "",
        "expiration": "never",
        "sections": [{ "name": "", "syntax": "autodetect", "contents": text }],
    });
    let options = RequestOptions {
        body: body.to_string().into_bytes().into(),
        content_type: CONTENT_TYPE_JSON.to_owned(),
        headers: vec![("X-Auth-Token".to_owned(), key.to_owned())],
        ..RequestOptions::default()
    };
    let response = env
        .requester
        .send_text(HttpMethod::Post, "https://api.paste.ee/v1/pastes", &options)?;
    let mut result = text_result(env.requester, response.clone());
    result.url = response.as_deref().and_then(try_parse_json).and_then(|v| {
        v.get("link")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    });
    Ok(result)
}
