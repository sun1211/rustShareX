//! Hastebin: a text post that answers the document key.
//!
//! Original: `TextUploaders/Hastebin.cs`. Ported from: `$TS destinations/text-hosts.ts` (Hastebin).

use serde_json::Value;
use sx_http_codec::HttpMethod;

use super::pastebin::empty_result;
use crate::destinations::common::{
    combine_url, flag, non_empty, setting, text_result, try_parse_json, upload_text,
};
use crate::destinations::{Env, Uploaded};
use crate::file_types::extension_of;
use crate::request::RequestOptions;

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let text = upload_text(data);
    // Nothing to send for an empty text
    if text.is_empty() {
        return Ok(empty_result(env));
    }
    let domain = non_empty(env.config, "HastebinCustomDomain").unwrap_or("https://hastebin.com");
    let options = RequestOptions {
        body: text.into_bytes().into(),
        ..RequestOptions::default()
    };
    let response = env
        .requester
        .send_text(HttpMethod::Post, &combine_url(domain, "documents"), &options)?;
    let mut result = text_result(env.requester, response.clone());
    let key = response
        .as_deref()
        .and_then(try_parse_json)
        .and_then(|v| v.get("key").and_then(Value::as_str).map(str::to_owned));
    // The answer's key is the document's name
    if let Some(key) = key.filter(|k| !k.is_empty()) {
        let mut highlight = setting(env.config, "HastebinSyntaxHighlighting").to_owned();
        let extension = extension_of(file_name);
        // The file's own extension picks the highlighting, except plain "txt"
        if flag(env.config, "HastebinUseFileExtension") && !extension.is_empty() && extension != "txt" {
            highlight = extension;
        }
        // No highlighting means no suffix
        let suffix = if highlight.is_empty() {
            String::new()
        } else {
            format!(".{highlight}")
        };
        result.url = Some(format!("{}{suffix}", combine_url(domain, &key)));
    }
    Ok(result)
}
