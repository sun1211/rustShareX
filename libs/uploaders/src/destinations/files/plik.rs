//! Plik: create an upload (metadata and lifetime), then send the file to its slot.
//!
//! Original: `FileUploaders/Plik.cs`. Ported from: `$TS destinations/plik.ts`.

use serde_json::{Value, json};
use sx_http_codec::content_types::get_mime_type;
use sx_http_codec::url_encoding::url_encode;

use crate::destinations::common::{flag, non_empty, number, setting, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::request::{FileOptions, RequestOptions};
use crate::types::{ConfigSource, UploadResult};
use sx_http_codec::HttpMethod;

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    non_empty(config, "PlikSettings.URL").is_some() && non_empty(config, "PlikSettings.APIKey").is_some()
}

/// Original: `GetMultiplyIndex`: how many `new_unit`s one `old_unit` is (0 days, 1 hours, 2 minutes).
pub fn multiply_index(new_unit: i64, old_unit: i64) -> f64 {
    // The same unit, or a pair the original does not convert, is 1
    match (new_unit, old_unit) {
        (0, 1) => 1.0 / 24.0,
        (0, 2) => 1.0 / 24.0 / 60.0,
        (1, 0) => 24.0,
        (1, 2) => 1.0 / 60.0,
        (2, 0) => 60.0 * 24.0,
        (2, 1) => 60.0,
        _ => 1.0,
    }
}

/// .NET's `Convert.ToInt32(decimal)`: halves go to the even neighbour.
fn to_int32(value: f64) -> i64 {
    // The decimal arithmetic of .NET is exact to far more digits than a double shows
    let value = (value * 1e9).round() / 1e9;
    let floor = value.floor();
    // A half goes to the even integer
    if (value - floor - 0.5).abs() < 1e-12 {
        let floor = floor as i64;
        // Even integers win on a tie (banker's rounding of the original's double to int conversion)
        return if floor % 2 == 0 { floor } else { floor + 1 };
    }
    value.round() as i64
}

/// The upload's time to live in seconds; -1 (unit 3) never expires.
pub fn ttl_seconds(ttl: f64, unit: i64) -> i64 {
    // Unit 3 is "never"
    if unit == 3 {
        return -1;
    }
    to_int32(multiply_index(2, unit) * ttl * 60.0)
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
    let host = setting(config, "PlikSettings.URL");
    // 1. The original throws for a missing host; the task shows the same text
    if host.is_empty() {
        return failed(env, "The Plik host is empty.");
    }
    let api_key = setting(config, "PlikSettings.APIKey");
    let unit = number(config, "PlikSettings.TTLUnit", 2);
    let ttl = setting(config, "PlikSettings.TTL").parse::<f64>().unwrap_or(30.0);
    // 2. The upload's metadata: the one file, its lifetime and options
    let mut request = json!({
        "ttl": ttl_seconds(ttl, unit),
        "removable": flag(config, "PlikSettings.Removable"),
        "oneShot": flag(config, "PlikSettings.OneShot"),
        "files": { "0": { "fileName": file_name, "fileType": get_mime_type(file_name), "fileSize": data.len() } },
    });
    // The comment and the login only go in when switched on
    if let Some(map) = request.as_object_mut() {
        if flag(config, "PlikSettings.HasComment") {
            map.insert(
                "comments".to_owned(),
                json!(setting(config, "PlikSettings.Comment")),
            );
        }
        // A secured upload carries its login and password
        if flag(config, "PlikSettings.IsSecured") {
            map.insert("login".to_owned(), json!(setting(config, "PlikSettings.Login")));
            map.insert(
                "password".to_owned(),
                json!(setting(config, "PlikSettings.Password")),
            );
        }
    }
    let options = RequestOptions {
        body: request.to_string().into_bytes().into(),
        content_type: "application/json".to_owned(),
        headers: vec![("X-PlikToken".to_owned(), api_key.to_owned())],
        ..RequestOptions::default()
    };
    let meta_text = env
        .requester
        .send_text(HttpMethod::Post, &format!("{host}/upload"), &options)?;
    let metadata = meta_text.as_deref().and_then(try_parse_json);
    let file = metadata
        .as_ref()
        .and_then(|m| m.get("files"))
        .and_then(Value::as_object)
        .and_then(|files| files.values().next());
    // 3. Without the created upload there is nothing to send the file to
    let (Some(metadata), Some(file)) = (&metadata, file) else {
        let mut result = UploadResult::new();
        result.response = meta_text;
        result.errors = env.requester.errors();
        // The upload could not be created: the result carries the collected errors only
        return Ok(result);
    };
    let text = |value: &Value, name: &str| value.get(name).and_then(Value::as_str).unwrap_or("").to_owned();
    let (upload_id, file_id) = (text(metadata, "id"), text(file, "id"));
    // 4. The file goes to its slot, authorised by the upload token
    let file_options = FileOptions {
        headers: vec![
            ("X-PlikToken".to_owned(), api_key.to_owned()),
            ("x-uploadtoken".to_owned(), text(metadata, "uploadToken")),
        ],
        ..FileOptions::default()
    };
    let mut result = env.requester.send_file(
        &format!("{host}/file/{upload_id}/{file_id}/{file_name}"),
        data,
        file_name,
        "file",
        &file_options,
    )?;
    result.url = Some(format!(
        "{host}/file/{upload_id}/{file_id}/{}",
        url_encode(&text(file, "fileName"), false)
    ));
    Ok(result)
}
