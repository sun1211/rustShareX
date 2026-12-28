//! ownCloud / Nextcloud: a WebDAV `PUT`, then an OCS public share whose link can be a preview or a direct download.
//!
//! Original: `FileUploaders/OwnCloud.cs`. Ported from: `$TS destinations/owncloud.ts`.

use sx_http_codec::content_types::get_mime_type;
use sx_http_codec::time::format_iso_utc;
use sx_http_codec::url_encoding::url_encode;

use crate::destinations::common::{
    basic_auth_header, combine_url, fix_url_prefix, flag, flag_or_on, non_empty, now_i64, number, setting,
    try_parse_json,
};
use crate::destinations::{Env, Uploaded};
use crate::file_types::is_image_file_name;
use crate::request::{Cancelled, RequestOptions};
use crate::types::{ConfigSource, UploadResult};
use sx_http_codec::HttpMethod;

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    ["OwnCloudHost", "OwnCloudUsername", "OwnCloudPassword"]
        .iter()
        .all(|key| non_empty(config, key).is_some())
}

/// Records one failure line and returns the failed result.
fn failed(env: &Env<'_>, text: &str) -> Uploaded {
    env.requester.add_error(text);
    let mut result = UploadResult::new();
    result.errors = env.requester.errors();
    Ok(result)
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let config = env.config;
    let host = setting(config, "OwnCloudHost");
    let username = setting(config, "OwnCloudUsername");
    let password = setting(config, "OwnCloudPassword");
    // 1. The original throws for a missing host or credentials; the task shows the same text
    if host.is_empty() {
        return failed(env, "The ownCloud host is empty.");
    }
    // Both credentials are needed
    if username.is_empty() || password.is_empty() {
        return failed(env, "The ownCloud username or password is empty.");
    }
    let folder = non_empty(config, "OwnCloudPath").unwrap_or("/");
    // 2. The plain path is what the share API wants; the URL needs the file name encoded
    let path = combine_url(folder, file_name);
    let url = fix_url_prefix(&combine_url(
        &combine_url(host, "remote.php/webdav"),
        &combine_url(folder, &url_encode(file_name, false)),
    ));
    let (auth_name, auth_value) = basic_auth_header(username, password);
    let headers = vec![
        (auth_name, auth_value),
        ("OCS-APIREQUEST".to_owned(), "true".to_owned()),
    ];
    let options = RequestOptions {
        body: data.to_vec().into(),
        content_type: get_mime_type(file_name).to_owned(),
        headers: headers.clone(),
        ..RequestOptions::default()
    };
    let response = env.requester.send_text(HttpMethod::Put, &url, &options)?;
    let mut result = UploadResult::new();
    result.response = response;
    result.errors = env.requester.errors();
    // 3. A failed PUT already reported why
    if env.requester.errors().count() > 0 {
        return Ok(result);
    }
    // 4. A public share gives the address; without one no URL is expected
    if !flag_or_on(config, "OwnCloudCreateShare") {
        result.is_url_expected = false;
        return Ok(result);
    }
    result.url = share_file(env, &headers, &path, file_name)?;
    result.errors = env.requester.errors();
    Ok(result)
}

/// Original: `ShareFileAsync`: an OCS public-link share (type 3, read permission).
fn share_file(
    env: &Env<'_>,
    headers: &[(String, String)],
    share_path: &str,
    name: &str,
) -> Result<Option<String>, Cancelled> {
    let config = env.config;
    let mut args: Vec<(String, String)> = vec![
        ("path".to_owned(), share_path.to_owned()),
        ("shareType".to_owned(), "3".to_owned()),
        ("permissions".to_owned(), "1".to_owned()),
    ];
    // An expiring link needs a valid number of days
    if flag(config, "OwnCloudAutoExpire") {
        let days = number(config, "OwnCloudExpiryTime", 7);
        // A zero expiry would create a link that is already gone
        if days == 0 {
            env.requester
                .add_error("The ownCloud automatic expiration time is invalid.");
            // An expiry of zero days is invalid: the error is reported and no link is made
            return Ok(None);
        }
        let iso = format_iso_utc(now_i64(env) + days * 86_400_000);
        // The date is written as year-month-day without padding, in UTC
        let mut parts = iso.split('T').next().unwrap_or("").split('-');
        let year = parts.next().unwrap_or("");
        let month: u32 = parts.next().and_then(|m| m.parse().ok()).unwrap_or(0);
        let day: u32 = parts.next().and_then(|d| d.parse().ok()).unwrap_or(0);
        args.push(("expireDate".to_owned(), format!("{year}-{month}-{day}")));
    }
    let share_url = fix_url_prefix(&combine_url(
        setting(config, "OwnCloudHost"),
        "ocs/v1.php/apps/files_sharing/api/v1/shares?format=json",
    ));
    let pairs: Vec<(&str, &str)> = args.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let header_pairs: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let reply = env
        .requester
        .send_multipart(&share_url, &pairs, &header_pairs, HttpMethod::Post)?;
    let answer = reply.as_deref().and_then(try_parse_json);
    let ocs = answer.as_ref().and_then(|a| a.get("ocs"));
    // No answer to read
    let Some(meta) = ocs.and_then(|o| o.get("meta")) else {
        return Ok(None);
    };
    let code = meta.get("statuscode").and_then(serde_json::Value::as_i64);
    let data = ocs.and_then(|o| o.get("data"));
    // Status code 100 is OCS success
    if let (Some(data), Some(100)) = (data, code) {
        let mut link = data
            .get("url")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_owned();
        // A preview link for pictures, else the direct download forms
        if flag(config, "OwnCloudUsePreviewLinks") && is_image_file_name(share_path) {
            link.push_str("/preview");
        } else if flag(config, "OwnCloudDirectLink") {
            // The 8.1 server serves downloads under /download, older ones under /download.php
            link.push_str(if flag_or_on(config, "OwnCloud81Compatibility") {
                "/download"
            } else {
                "&download"
            });
            // Some setups want the file name behind the download link
            if flag(config, "OwnCloudAppendFileNameToURL") {
                link = combine_url(&link, &url_encode(name, false));
            }
        }
        // The finished link
        return Ok(Some(link));
    }
    let text_of = |name: &str| {
        meta.get(name)
            .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
            .unwrap_or_default()
    };
    env.requester.add_error(&format!(
        "Status: {}\nStatus code: {}\nMessage: {}",
        text_of("status"),
        text_of("statuscode"),
        text_of("message")
    ));
    Ok(None)
}
