//! Pushbullet: an upload slot (an S3 form), the file to the slot, then a push to the selected device.
//!
//! Original: `FileUploaders/Pushbullet.cs`. Ported from: `$TS destinations/account-hosts.ts` (Pushbullet).

use serde_json::Value;
use sx_http_codec::HttpMethod;

use crate::destinations::common::{basic_auth_header, number, setting, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, FileOptions, RequestOptions};
use crate::types::{ConfigSource, UploadResult};

const API: &str = "https://api.pushbullet.com/v2";
const PUSHES: &str = "https://www.pushbullet.com/pushes";

/// One device of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// The device id.
    pub key: String,
    /// The nickname.
    pub name: String,
}

/// The device list saved in the settings (a JSON array of `{Key, Name}`).
// The list is stored as JSON text in the settings
fn device_list(config: &dyn ConfigSource) -> Vec<Device> {
    let parsed = try_parse_json(setting(config, "PushbulletSettings.DeviceList"));
    // Anything but an array means no devices
    let Some(Value::Array(items)) = parsed else {
        // No usable list: no devices
        return Vec::new();
    };
    let text = |item: &Value, name: &str| item.get(name).and_then(Value::as_str).unwrap_or("").to_owned();
    items
        .iter()
        .map(|item| Device {
            key: text(item, "Key"),
            name: text(item, "Name"),
        })
        .collect()
}

/// The selected device; `None` when the index is outside the list.
fn current_device(config: &dyn ConfigSource) -> Option<Device> {
    let index = usize::try_from(number(config, "PushbulletSettings.SelectedDevice", 0)).ok()?;
    device_list(config).into_iter().nth(index)
}

/// Original: `CheckConfig`: a key and a selected device.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    !setting(config, "PushbulletSettings.UserAPIKey").is_empty() && current_device(config).is_some()
}

/// The basic-authentication header of the API key (the password is empty).
fn headers(env: &Env<'_>) -> Vec<(String, String)> {
    vec![basic_auth_header(
        setting(env.config, "PushbulletSettings.UserAPIKey"),
        "",
    )]
}

/// A header list as borrowed pairs.
fn pairs(list: &[(String, String)]) -> Vec<(&str, &str)> {
    list.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect()
}

/// The push page of an answer's `iden`.
fn push_page(answer: Option<&str>) -> Option<String> {
    let iden = answer
        .and_then(try_parse_json)
        .and_then(|a| a.get("iden").and_then(Value::as_str).map(str::to_owned))?;
    Some(format!("{PUSHES}?push_iden={iden}"))
}

/// Original: `PushAsync`: a note or a link push to the selected device; the push's page address.
fn push(
    env: &Env<'_>,
    push_type: &str,
    value_type: &str,
    value: &str,
    title: &str,
) -> Result<Option<String>, Cancelled> {
    let device = current_device(env.config).map(|d| d.key).unwrap_or_default();
    let mut args: Vec<(&str, &str)> = vec![
        ("device_iden", &device),
        ("type", push_type),
        ("title", title),
        (value_type, value),
    ];
    // Links repeat their address as the body; other pushes get the ShareX line
    if value_type != "body" {
        args.push((
            "body",
            // A link push sends the value as the URL, a note as the body
            if push_type == "link" {
                value
            } else {
                "Sent via ShareX"
            },
        ));
    }
    let header_list = headers(env);
    let answer = env.requester.send_multipart(
        &format!("{API}/pushes"),
        &args,
        &pairs(&header_list),
        HttpMethod::Post,
    )?;
    Ok(push_page(answer.as_deref()))
}

/// Original: `PushNoteAsync`.
pub fn push_note(env: &Env<'_>, note: &str, title: &str) -> Result<Option<String>, Cancelled> {
    push(env, "note", "body", note, title)
}

/// Original: `PushLinkAsync`.
pub fn push_link(env: &Env<'_>, link: &str, title: &str) -> Result<Option<String>, Cancelled> {
    push(env, "link", "url", link, title)
}

/// Original: `GetDeviceListAsync`: the devices that have a nickname.
pub fn devices(env: &Env<'_>) -> Result<Vec<Device>, Cancelled> {
    let options = RequestOptions {
        headers: headers(env),
        ..RequestOptions::default()
    };
    let answer = env
        .requester
        .send_text(HttpMethod::Get, &format!("{API}/devices"), &options)?;
    let parsed = answer.as_deref().and_then(try_parse_json);
    let list = parsed
        .as_ref()
        .and_then(|a| a.get("devices"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(list
        .iter()
        .filter_map(|device| {
            let nickname = device.get("nickname").and_then(Value::as_str).unwrap_or("");
            // A device without a nickname is not offered
            (!nickname.is_empty()).then(|| Device {
                key: device
                    .get("iden")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                name: nickname.to_owned(),
            })
        })
        .collect())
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
    // 1. The original throws for these; the task shows the same texts
    if setting(env.config, "PushbulletSettings.UserAPIKey").is_empty() {
        return failed(env, "API key is missing.");
    }
    // The selected device must exist in the list
    let Some(device) = current_device(env.config) else {
        return failed(env, "No device is selected for the push.");
    };
    // A device without a key cannot receive pushes
    if device.key.is_empty() {
        return failed(env, "The device key is missing.");
    }
    let header_list = headers(env);
    // 2. Ask for an upload slot (an S3 form) for the file name
    let request = env.requester.send_multipart(
        &format!("{API}/upload-request"),
        &[("file_name", file_name)],
        &pairs(&header_list),
        HttpMethod::Post,
    )?;
    // The upload request answers JSON describing the upload slot
    let Some(slot) = request.as_deref().and_then(try_parse_json) else {
        // No slot, no upload
        let mut result = UploadResult::new();
        result.errors = env.requester.errors();
        // Without a slot there is nothing to upload to
        return Ok(result);
    };
    let text = |value: &Value, name: &str| value.get(name).and_then(Value::as_str).unwrap_or("").to_owned();
    let form = slot.get("data").cloned().unwrap_or(Value::Null);
    // 3. Send the file to the slot with the form fields it demanded
    let options = FileOptions {
        args: [
            "awsaccesskeyid",
            "acl",
            "key",
            "signature",
            "policy",
            "content-type",
        ]
        .iter()
        .map(|name| ((*name).to_owned(), text(&form, name)))
        .collect(),
        ..FileOptions::default()
    };
    let mut result =
        env.requester
            .send_file(&text(&slot, "upload_url"), data, file_name, "file", &options)?;
    // 4. Push the file to the device
    let pushed = env.requester.send_multipart(
        &format!("{API}/pushes"),
        &[
            ("file_name", file_name),
            ("device_iden", &device.key),
            ("type", "file"),
            ("file_url", &text(&slot, "file_url")),
            ("body", "Sent via ShareX"),
            ("file_type", &text(&slot, "file_type")),
        ],
        &pairs(&header_list),
        HttpMethod::Post,
    )?;
    // The push's page is the address of the result
    if let Some(page) = push_page(pushed.as_deref()) {
        result.url = Some(page);
    }
    Ok(result)
}
