//! vgy.me: a file post with an optional user key.
//!
//! Original: `ImageUploaders/VgymeUploader.cs`. Ported from: `$TS destinations/image-hosts.ts` (vgy.me).

use crate::destinations::common::{setting, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::request::FileOptions;

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let key = setting(env.config, "VgymeUserKey");
    // The key field is only sent when the user has one
    let args = if key.is_empty() {
        vec![]
    } else {
        vec![("userkey".to_owned(), key.to_owned())]
    };
    let options = FileOptions {
        args,
        ..FileOptions::default()
    };
    let mut result = env
        .requester
        .send_file("https://vgy.me/upload", data, file_name, "file", &options)?;
    // Only a successful request has an answer to map
    if result.is_success {
        let answer = result.response.as_deref().and_then(try_parse_json);
        // An answer flagged `error` maps nothing
        if let Some(answer) =
            answer.filter(|a| a.get("error").and_then(serde_json::Value::as_bool) != Some(true))
        {
            let text = |key: &str| {
                answer
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            };
            result.url = text("image");
            result.deletion_url = text("delete");
        }
    }
    Ok(result)
}
