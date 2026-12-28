//! Immich: an asset upload with the API key, optionally a shared link for the asset.
//!
//! Original: `FileUploaders/Immich.cs`. Ported from: `$TS destinations/immich.ts`.

use serde_json::{Value, json};
use sx_http_codec::base64::to_hex;
use sx_http_codec::time::format_iso_utc;

use crate::destinations::common::{
    combine_url, flag, flag_or_on, now_i64, random_bytes, setting, try_parse_json,
};
use crate::destinations::{Env, Uploaded};
use crate::request::{FileOptions, RequestOptions};
use crate::types::ConfigSource;
use sx_http_codec::HttpMethod;

/// The address without trailing slashes.
fn trimmed(url: &str) -> &str {
    url.trim_end_matches('/')
}

/// Whether `text` ends with `suffix` ignoring case.
fn ends_with_ignore_case(text: &str, suffix: &str) -> bool {
    text.len() >= suffix.len()
        && text.is_char_boundary(text.len() - suffix.len())
        && text[text.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

/// Original: `GetUploadURL`: `<server>/api/assets`, whichever of the three forms the user typed.
pub fn upload_url(url: &str) -> String {
    let normalized = trimmed(url);
    // Already the assets endpoint
    if ends_with_ignore_case(normalized, "/api/assets") {
        return normalized.to_owned();
    }
    // The API root
    if ends_with_ignore_case(normalized, "/api") {
        return combine_url(normalized, "assets");
    }
    combine_url(&combine_url(normalized, "api"), "assets")
}

/// Original: `GetWebURL`: the server address without the API part.
pub fn web_url(url: &str) -> String {
    let normalized = trimmed(url);
    // A trailing /api/assets or /api in any case is cut off
    if ends_with_ignore_case(normalized, "/api/assets") {
        return normalized[..normalized.len() - 11].to_owned();
    }
    // The API root
    if ends_with_ignore_case(normalized, "/api") {
        return normalized[..normalized.len() - 4].to_owned();
    }
    normalized.to_owned()
}

/// Original: `GetSharedLinksURL`.
pub fn shared_links_url(url: &str) -> String {
    combine_url(&combine_url(&web_url(url), "api"), "shared-links")
}

/// Original: `CheckConfig`: an http(s) address and an API key.
pub fn is_configured(url: &str, api_key: &str) -> bool {
    let lower = url.to_lowercase();
    // The address must have an http(s) scheme and a host
    let has_host = ["http://", "https://"]
        .iter()
        .any(|scheme| lower.strip_prefix(scheme).is_some_and(|rest| !rest.is_empty()));
    has_host && !api_key.trim().is_empty()
}

/// Original: `CheckConfig` over the settings.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    is_configured(setting(config, "ImmichURL"), setting(config, "ImmichAPIKey"))
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let config = env.config;
    let server = setting(config, "ImmichURL");
    // 1. The asset's identity: a random device asset id and the time in .NET's "O" form (seven fraction digits, +00:00)
    let iso = format_iso_utc(now_i64(env));
    let timestamp = format!("{}0000+00:00", iso.trim_end_matches('Z'));
    let headers = vec![
        ("Accept".to_owned(), "application/json".to_owned()),
        ("x-api-key".to_owned(), setting(config, "ImmichAPIKey").to_owned()),
    ];
    let options = FileOptions {
        args: vec![
            (
                "deviceAssetId".to_owned(),
                format!("ShareX-{}", to_hex(&random_bytes(env.random, 16))),
            ),
            ("deviceId".to_owned(), "ShareX".to_owned()),
            ("fileCreatedAt".to_owned(), timestamp.clone()),
            ("fileModifiedAt".to_owned(), timestamp),
            ("isFavorite".to_owned(), "false".to_owned()),
            ("filename".to_owned(), file_name.to_owned()),
        ],
        headers: headers.clone(),
        ..FileOptions::default()
    };
    let mut result = env
        .requester
        .send_file(&upload_url(server), data, file_name, "assetData", &options)?;
    // 2. A successful request: the answer names the asset
    if result.is_success {
        let id = result
            .response
            .as_deref()
            .and_then(try_parse_json)
            .and_then(|a| a.get("id").and_then(Value::as_str).map(str::to_owned))
            .unwrap_or_default();
        // No asset id means the upload did not work
        if id.trim().is_empty() {
            result.is_success = false;
        } else if flag_or_on(config, "ImmichAutoCreateShareableLink") {
            // 3. A shared link for the single asset
            let body = json!({
                "type": "INDIVIDUAL",
                "assetIds": [id],
                "allowUpload": false,
                "allowDownload": true,
                "showMetadata": flag(config, "ImmichShowMetadata"),
            });
            let link_options = RequestOptions {
                body: body.to_string().into_bytes().into(),
                content_type: "application/json".to_owned(),
                headers,
                ..RequestOptions::default()
            };
            let answer =
                env.requester
                    .send_text(HttpMethod::Post, &shared_links_url(server), &link_options)?;
            let key = answer
                .as_deref()
                .and_then(try_parse_json)
                .and_then(|a| a.get("key").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_default();
            // Without a key the shared link failed
            result.url = if key.trim().is_empty() {
                None
            } else {
                Some(combine_url(&combine_url(&web_url(server), "share"), &key))
            };
            result.is_success = result.url.is_some();
        } else {
            result.url = Some(combine_url(&combine_url(&web_url(server), "photos"), &id));
        }
    }
    Ok(result)
}
