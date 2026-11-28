//! Pastebin: the developer API with an optional logged-in user key.
//!
//! Original: `TextUploaders/Pastebin.cs`. Ported from: `$TS destinations/text-hosts.ts` (Pastebin).

use super::task_format;
use crate::destinations::common::{
    flag, is_valid_url, last_segment_of, non_empty, setting, text_result, upload_text,
};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, Requester};
use crate::types::UploadResult;
use sx_http_codec::HttpMethod;

/// Original: `GetPrivacy`: Public 0, Unlisted 1 (also the default), Private 2.
fn privacy(exposure: &str) -> &'static str {
    // One code per exposure
    match exposure {
        "Public" => "0",
        "Private" => "2",
        _ => "1",
    }
}

/// Original: `GetExpiration`: never by default.
fn expiration(code: &str) -> &'static str {
    // The API's own codes
    match code {
        "M10" => "10M",
        "H1" => "1H",
        "D1" => "1D",
        "W1" => "1W",
        "W2" => "2W",
        "M1" => "1M",
        _ => "N",
    }
}

/// Original: `LoginAsync`: a user key from the saved user name and password; `None` (with the error) when the login fails.
pub fn login(
    requester: &Requester<'_>,
    api_key: &str,
    user: &str,
    password: &str,
) -> Result<Option<String>, Cancelled> {
    // Both the user name and the password are needed
    if !user.is_empty() && !password.is_empty() {
        let response = requester.send_multipart(
            "https://pastebin.com/api/api_login.php",
            &[
                ("api_dev_key", api_key),
                ("api_user_name", user),
                ("api_user_password", password),
            ],
            &[],
            HttpMethod::Post,
        )?;
        // Pastebin answers a failed login with a text that starts with "Bad API request"
        if let Some(key) = response.filter(|r| !r.is_empty() && !r.starts_with("Bad API request")) {
            return Ok(Some(key));
        }
    }
    requester.add_error("Pastebin login failed.");
    Ok(None)
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, _file_name: &str, data: &[u8]) -> Uploaded {
    let text = upload_text(data);
    // Nothing to send for an empty text
    if text.is_empty() {
        return Ok(empty_result(env));
    }
    // The task's format fills in when the settings have none
    let mut format = env.config.text("PastebinSettings.TextFormat").unwrap_or("text");
    // An explicitly empty format is filled from the task
    if format.is_empty() {
        format = task_format(env.config).unwrap_or(format);
    }
    let title = setting(env.config, "PastebinSettings.Title");
    let private = privacy(setting(env.config, "PastebinSettings.Exposure"));
    let expire = expiration(setting(env.config, "PastebinSettings.Expiration"));
    let mut args = vec![
        ("api_dev_key", env.keys.pastebin_key.as_str()),
        ("api_option", "paste"),
        ("api_paste_code", text.as_str()),
        ("api_paste_name", title),
        ("api_paste_format", format),
        ("api_paste_private", private),
        ("api_paste_expire_date", expire),
    ];
    // A logged-in user's pastes belong to the account
    if let Some(user_key) = non_empty(env.config, "PastebinSettings.UserKey") {
        args.push(("api_user_key", user_key));
    }
    let response = env.requester.send_multipart(
        "https://pastebin.com/api/api_post.php",
        &args,
        &[],
        HttpMethod::Post,
    )?;
    let mut result = text_result(env.requester, response.clone());
    // The answer is the paste's address, or an error text
    match response {
        Some(answer) if is_valid_url(&answer) => {
            // The raw option rewrites the paste id into the raw address
            result.url = Some(if flag(env.config, "PastebinSettings.RawURL") {
                format!("https://pastebin.com/raw/{}", last_segment_of(&answer))
            } else {
                answer
            });
        }
        Some(answer) => {
            env.requester.add_error(&answer);
            result.errors = env.requester.errors();
        }
        None => {}
    }
    Ok(result)
}

/// A result with only the requester's errors: what an empty text yields.
pub(crate) fn empty_result(env: &Env<'_>) -> UploadResult {
    let mut result = UploadResult::new();
    result.errors = env.requester.errors();
    result
}
