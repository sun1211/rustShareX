//! Chevereto: a self-hosted image host with an API key.
//!
//! Original: `ImageUploaders/Chevereto.cs`. Ported from: `$TS destinations/image-hosts.ts` (Chevereto).

use serde_json::Value;

use crate::destinations::common::{fix_url_prefix, flag, non_empty, setting, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::request::FileOptions;
use crate::types::ConfigSource;

/// Original: `CheckConfig`: both the address and the key are required.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    non_empty(config, "CheveretoUploader.UploadURL").is_some()
        && non_empty(config, "CheveretoUploader.APIKey").is_some()
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    // Original `Chevereto.cs:69` `URLHelpers.FixPrefix`: a known scheme the user typed stays, only a missing one gets `https://`
    let url = fix_url_prefix(setting(env.config, "CheveretoUploader.UploadURL"));
    let args = vec![
        (
            "key".to_owned(),
            setting(env.config, "CheveretoUploader.APIKey").to_owned(),
        ),
        ("format".to_owned(), "json".to_owned()),
    ];
    let options = FileOptions {
        args,
        ..FileOptions::default()
    };
    let mut result = env
        .requester
        .send_file(&url, data, file_name, "source", &options)?;
    // Only a successful request has an answer to map
    if result.is_success {
        let answer = result.response.as_deref().and_then(try_parse_json);
        // The answer's `image` object holds both addresses
        if let Some(image) = answer.as_ref().and_then(|a| a.get("image")) {
            let key = if flag(env.config, "CheveretoDirectURL") {
                "url"
            } else {
                "url_viewer"
            };
            result.url = image.get(key).and_then(Value::as_str).map(str::to_owned);
            // The thumbnail is optional
            if let Some(thumb) = image.get("thumb") {
                result.thumbnail_url = thumb.get("url").and_then(Value::as_str).map(str::to_owned);
            }
        }
    }
    Ok(result)
}
