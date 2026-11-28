//! Hostr (registered as Localhostr): a file post with basic authentication.
//!
//! Original: `FileUploaders/Hostr.cs`. Ported from: `$TS destinations/account-hosts.ts` (Hostr).

use serde_json::Value;

use crate::destinations::common::{basic_auth_header, flag_or_on, non_empty, setting, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::request::FileOptions;
use crate::types::{ConfigSource, UploadResult};

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    non_empty(config, "LocalhostrEmail").is_some() && non_empty(config, "LocalhostrPassword").is_some()
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let email = setting(env.config, "LocalhostrEmail");
    let password = setting(env.config, "LocalhostrPassword");
    // Both the e-mail and the password are needed
    if email.is_empty() || password.is_empty() {
        let mut result = UploadResult::new();
        result.errors = env.requester.errors();
        // Without both credentials nothing is sent; the result carries only the collected errors
        return Ok(result);
    }
    let options = FileOptions {
        headers: vec![basic_auth_header(email, password)],
        ..FileOptions::default()
    };
    let mut result =
        env.requester
            .send_file("https://api.hostr.co/file", data, file_name, "file", &options)?;
    // A successful request: the answer describes the new file
    if result.is_success {
        let answer = result.response.as_deref().and_then(try_parse_json);
        // The answer is JSON; anything else leaves the upload as the host reported it
        if let Some(answer) = answer {
            let text = |name: &str| answer.get(name).and_then(Value::as_str).unwrap_or("").to_owned();
            let direct = answer.get("direct");
            // The direct form is the file's own address and its 150 px preview
            if let (true, Some(direct)) = (flag_or_on(env.config, "LocalhostrDirectURL"), direct) {
                result.url = Some(format!("http://hostr.co/file/{}/{}", text("id"), text("name")));
                result.thumbnail_url = direct.get("150x").and_then(Value::as_str).map(str::to_owned);
            } else {
                result.url = answer.get("href").and_then(Value::as_str).map(str::to_owned);
            }
        }
    }
    Ok(result)
}
