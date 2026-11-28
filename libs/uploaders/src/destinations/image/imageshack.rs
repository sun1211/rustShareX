//! ImageShack: the API v2 with an auth token from a user name and password login.
//!
//! Original: `ImageUploaders/ImageShackUploader.cs`. Ported from: `$TS destinations/image-hosts.ts` (ImageShack).

use serde_json::Value;
use sx_http_codec::HttpMethod;

use crate::destinations::common::{flag, non_empty, setting, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, FileOptions, Requester};
use crate::types::ConfigSource;

/// Original: `URLAPI`.
const API: &str = "https://api.imageshack.com/v2/";

/// Original: `CheckConfig`: a saved auth token.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    non_empty(config, "ImageShackSettings.Auth_token").is_some()
}

/// Original: `GetAccessTokenAsync`: logs in with the saved user and password; the caller keeps the token.
pub fn login(requester: &Requester<'_>, user: &str, password: &str) -> Result<Option<String>, Cancelled> {
    // Both the user name and the password are needed
    if user.is_empty() || password.is_empty() {
        return Ok(None);
    }
    let response = requester.send_multipart(
        &format!("{API}user/login"),
        &[("user", user), ("password", password)],
        &[],
        HttpMethod::Post,
    )?;
    let token = response.as_deref().and_then(try_parse_json).and_then(|v| {
        v.pointer("/result/auth_token")
            .and_then(Value::as_str)
            .map(str::to_owned)
    });
    // An empty token is no token
    Ok(token.filter(|t| !t.is_empty()))
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let args = vec![
        ("api_key".to_owned(), env.keys.image_shack_key.clone()),
        (
            "auth_token".to_owned(),
            setting(env.config, "ImageShackSettings.Auth_token").to_owned(),
        ),
        (
            "public".to_owned(),
            if flag(env.config, "ImageShackSettings.IsPublic") {
                "y"
            } else {
                "n"
            }
            .to_owned(),
        ),
    ];
    let options = FileOptions {
        args,
        ..FileOptions::default()
    };
    let mut result = env
        .requester
        .send_file(&format!("{API}images"), data, file_name, "file", &options)?;
    // A body is mapped; a failure carries ImageShack's own error info
    let answer = result
        .response
        .as_deref()
        .filter(|r| !r.is_empty())
        .and_then(try_parse_json);
    // Only a parsed answer can be mapped
    if let Some(answer) = answer {
        // A success answer maps the URLs, a failed one its error
        if answer.get("success").and_then(Value::as_bool) == Some(true) {
            // The first image names server, bucket and file
            if let Some(image) = answer.pointer("/result/images/0") {
                let part = |key: &str| {
                    image.get(key).map_or_else(String::new, |v| {
                        v.as_str().map_or_else(|| v.to_string(), str::to_owned)
                    })
                };
                let (server, bucket, name) = (part("server"), part("bucket"), part("filename"));
                result.url = Some(format!(
                    "https://imagizer.imageshack.com/a/img{server}/{bucket}/{name}"
                ));
                result.thumbnail_url = Some(format!(
                    "https://imagizer.imageshack.us/v2/{}x{}q90/{server}/{name}",
                    setting(env.config, "ImageShackSettings.ThumbnailWidth"),
                    setting(env.config, "ImageShackSettings.ThumbnailHeight"),
                ));
            }
        } else if let Some(error) = answer.get("error") {
            // The API's error object explains the failure
            let part = |key: &str| {
                error.get(key).map_or_else(String::new, |v| {
                    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
                })
            };
            env.requester.add_error(&format!(
                "Error message: {}\r\nError code: {}",
                part("error_message"),
                part("error_code")
            ));
            result.errors = env.requester.errors();
        }
    }
    Ok(result)
}
