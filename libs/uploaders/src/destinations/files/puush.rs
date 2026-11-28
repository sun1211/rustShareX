//! puush: a file post with the account key; the answer is `status,url,id,usage`.
//!
//! Original: `FileUploaders/Puush.cs`. Ported from: `$TS destinations/account-hosts.ts` (puush).

use sx_http_codec::HttpMethod;

use crate::destinations::common::{non_empty, setting};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, FileOptions};
use crate::types::ConfigSource;

const API: &str = "https://puush.me/api";

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    non_empty(config, "PuushAPIKey").is_some()
}

/// The user agent the host sees (`$TS ctx.userAgent`, config key `UserAgent`).
fn user_agent(env: &Env<'_>) -> String {
    non_empty(env.config, "UserAgent").unwrap_or("ShareX").to_owned()
}

/// The leading integer of a text like `parseInt`: `None` when it does not start with one.
fn parse_int(text: &str) -> Option<i64> {
    let trimmed = text.trim_start();
    // An optional sign, then digits
    let digits_end = trimmed
        .char_indices()
        .find(|(i, c)| !(c.is_ascii_digit() || (*i == 0 && (*c == '-' || *c == '+'))))
        .map_or(trimmed.len(), |(i, _)| i);
    trimmed[..digits_end].parse().ok()
}

/// Original: `LoginAsync`: `status,apikey,expire,usage`; a negative status is a refusal.
pub fn login(env: &Env<'_>, email: &str, password: &str) -> Result<Option<String>, Cancelled> {
    let agent = user_agent(env);
    let response = env.requester.send_multipart(
        &format!("{API}/auth"),
        &[("e", email), ("p", password), ("z", &agent)],
        &[],
        HttpMethod::Post,
    )?;
    // A failed request or an empty answer has no key
    let Some(text) = response.filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    let values: Vec<&str> = text.split(',').collect();
    // The key follows a non-negative status
    if values.len() > 1 && parse_int(values[0]).is_some_and(|status| status >= 0) {
        return Ok(Some(values[1].to_owned()));
    }
    Ok(None)
}

/// Original: `DeleteFileAsync`: the first line of the answer is the status.
pub fn delete_file(env: &Env<'_>, api_key: &str, id: &str) -> Result<bool, Cancelled> {
    let agent = user_agent(env);
    let response = env.requester.send_multipart(
        &format!("{API}/del"),
        &[("k", api_key), ("i", id), ("z", &agent)],
        &[],
        HttpMethod::Post,
    )?;
    // A failed request or an empty answer did not delete
    let Some(text) = response.filter(|t| !t.is_empty()) else {
        return Ok(false);
    };
    let first_line = text.split(['\r', '\n']).next().unwrap_or("");
    Ok(parse_int(first_line).is_some_and(|status| status >= 0))
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let options = FileOptions {
        args: vec![
            ("k".to_owned(), setting(env.config, "PuushAPIKey").to_owned()),
            ("z".to_owned(), user_agent(env)),
        ],
        ..FileOptions::default()
    };
    let mut result = env
        .requester
        .send_file(&format!("{API}/up"), data, file_name, "f", &options)?;
    // A successful request: `status,url,id,usage` or a negative status
    if result.is_success {
        let text = result.response.clone().unwrap_or_default();
        let values: Vec<&str> = text.split(',').collect();
        let status = parse_int(values[0]).unwrap_or(-2);
        // A negative status is puush's refusal
        if status < 0 {
            // Each negative status has its own text; anything unknown is a connection error
            env.requester.add_error(match status {
                -1 => "Authentication failed.",
                -3 => "Checksum error.",
                -4 => "The account does not have enough storage remaining.",
                _ => "Connection error.",
            });
            result.errors = env.requester.errors();
        } else if values.len() > 1 {
            result.url = Some(values[1].to_owned());
        }
    }
    Ok(result)
}
