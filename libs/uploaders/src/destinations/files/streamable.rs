//! Streamable: upload with basic authentication, then poll the video's status until it is transcoded.
//!
//! Original: `FileUploaders/Streamable.cs`. Ported from: `$TS destinations/streamable.ts`.

use serde_json::Value;

use crate::destinations::common::{
    basic_auth_header, combine_url, flag, force_prefix, non_empty, setting, try_parse_json,
};
use crate::destinations::{Env, Uploaded};
use crate::request::{FileOptions, RequestOptions};
use crate::types::ConfigSource;
use sx_http_codec::HttpMethod;

const HOST: &str = "https://api.streamable.com";

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    non_empty(config, "StreamableUsername").is_some() && non_empty(config, "StreamablePassword").is_some()
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let config = env.config;
    let email = setting(config, "StreamableUsername");
    let password = setting(config, "StreamablePassword");
    // 1. Upload the file; an account signs the request, without one the video is anonymous
    let mut options = FileOptions::default();
    // Only a complete account signs the request
    if !email.is_empty() && !password.is_empty() {
        options.headers.push(basic_auth_header(email, password));
    }
    let mut result =
        env.requester
            .send_file(&combine_url(HOST, "upload"), data, file_name, "file", &options)?;
    let shortcode = result
        .response
        .as_deref()
        .and_then(try_parse_json)
        .and_then(|a| a.get("shortcode").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_default();
    // 2. No shortcode means no video was created
    if shortcode.is_empty() {
        env.requester.add_error("Could not create the video.");
        result.errors = env.requester.errors();
        result.is_success = false;
        // No video: the result carries the errors
        return Ok(result);
    }
    let report = |position: u64| {
        // The progress is out of 100
        if let Some(on_progress) = env.on_progress {
            on_progress(position.min(100), 100);
        }
    };
    report(0);
    let status_url = combine_url(&combine_url(HOST, "videos"), &shortcode);
    // 3. Poll once a second until the status says done (2) or failed (> 2); a stop request ends the wait inside the request
    loop {
        let text = env
            .requester
            .send_text(HttpMethod::Get, &status_url, &RequestOptions::default())?;
        let status = text.as_deref().and_then(try_parse_json);
        let code = status
            .as_ref()
            .and_then(|s| s.get("status"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        // A status above 2 is a transcoding failure with the service's message
        if code > 2 {
            let message = status
                .as_ref()
                .and_then(|s| s.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("");
            env.requester.add_error(message);
            result.errors = env.requester.errors();
            result.is_success = false;
            break;
        }
        // Status 2: ready; the progress jumps to 100 and the address is the page or the direct mp4
        if code == 2 {
            report(100);
            result.is_success = true;
            let direct = status
                .as_ref()
                .and_then(|s| s.get("files"))
                .and_then(|f| f.get("mp4"))
                .and_then(|m| m.get("url"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let page = status
                .as_ref()
                .and_then(|s| s.get("url"))
                .and_then(Value::as_str)
                .unwrap_or("");
            // The direct file link is preferred when asked for and present, otherwise the video page
            let chosen = if flag(config, "StreamableUseDirectURL") && !direct.is_empty() {
                direct
            } else {
                page
            };
            result.url = Some(force_prefix(chosen, "https://"));
            break;
        }
        let percent = status
            .as_ref()
            .and_then(|s| s.get("percent"))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        report(percent);
        (env.sleep)(1000);
    }
    Ok(result)
}
