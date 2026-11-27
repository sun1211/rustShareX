//! Helpers every destination shares.
//!
//! Original: `URLHelpers`, `RequestHelpers`. Ported from: `$TS destinations/define.ts`.

use serde_json::Value;
use sx_http_codec::base64::to_base64;

use crate::request::Requester;
use crate::types::{ConfigSource, UploadResult};

use super::api_keys::ApiKeys;

/// What a destination gets for one operation (Original: `UploadContext`).
pub struct Env<'a> {
    /// The request helpers of this operation.
    pub requester: &'a Requester<'a>,
    /// The uploaders settings by `UploadersConfig` member name.
    pub config: &'a dyn ConfigSource,
    /// The application's API registrations.
    pub keys: &'a ApiKeys,
    /// The clock, as milliseconds since the Unix epoch.
    pub now_ms: u64,
    /// A unit-float source for boundaries, nonces and salts.
    pub random: &'a dyn Fn() -> f64,
    /// Waits for `ms` milliseconds (a test passes an instant one).
    pub sleep: &'a dyn Fn(u64),
    /// Saves a changed setting (a refreshed token): key and new text.
    pub save: &'a dyn Fn(&str, &str),
    /// Tells the pipeline a URL that is known before the upload ends (`EarlyURLCopyRequested`).
    pub on_early_url: Option<&'a dyn Fn(&str)>,
}

/// Reads a JSON text; `None` when it is not JSON (the original's deserializer returns null).
pub fn try_parse_json(text: &str) -> Option<Value> {
    // Nothing to parse
    if text.is_empty() {
        return None;
    }
    // A body that is not JSON (an HTML error page) is `None`
    serde_json::from_str(text).ok()
}

/// Original: `URLHelpers.CombineURL`: exactly one slash between the parts; an empty part gives the other.
pub fn combine_url(first: &str, second: &str) -> String {
    // An empty side leaves the other as it is
    if first.is_empty() {
        return second.to_owned();
    }
    // The second side is empty: the first stays
    if second.is_empty() {
        return first.to_owned();
    }
    format!(
        "{}/{}",
        first.trim_end_matches('/'),
        second.trim_start_matches('/')
    )
}

/// Original: `URLHelpers.GetFileName`: the last path segment of an address (query and fragment cut).
pub fn last_segment_of(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or("");
    path.rsplit('/').next().unwrap_or("").to_owned()
}

/// Original: `URLHelpers.URLPrefixes`: the schemes an address may already start with.
const URL_PREFIXES: [&str; 6] = ["http://", "https://", "ftp://", "ftps://", "file://", "//"];

/// Original: `URLHelpers.HasPrefix`.
pub fn has_url_prefix(url: &str) -> bool {
    let lower = url.to_lowercase();
    URL_PREFIXES.iter().any(|prefix| lower.starts_with(prefix))
}

/// Original: `URLHelpers.ForcePrefix`: the address with its scheme replaced by `prefix` (`https://` by default).
pub fn force_prefix(url: &str, prefix: &str) -> String {
    // Nothing to force on an empty address
    if url.is_empty() {
        return String::new();
    }
    let lower = url.to_lowercase();
    // The first known scheme the address starts with is cut off
    let rest = URL_PREFIXES
        .iter()
        .find(|candidate| lower.starts_with(**candidate))
        .map_or(url, |found| &url[found.len()..]);
    format!("{prefix}{rest}")
}

/// Original: `RequestHelpers.CreateAuthenticationHeader`: HTTP basic authentication.
pub fn basic_auth_header(user_name: &str, password: &str) -> (String, String) {
    (
        "Authorization".to_owned(),
        format!(
            "Basic {}",
            to_base64(format!("{user_name}:{password}").as_bytes())
        ),
    )
}

/// The result of a request-driven text upload: the requester's errors and the answer text; the caller sets the URL.
pub fn text_result(requester: &Requester<'_>, response: Option<String>) -> UploadResult {
    // Success means the service answered with a non-empty body
    let mut result = UploadResult::new();
    result.errors = requester.errors();
    result.is_success = response.as_deref().is_some_and(|r| !r.is_empty());
    result.response = response;
    result
}

/// The text of a settings key, or `""`.
pub fn setting<'a>(config: &'a dyn ConfigSource, key: &str) -> &'a str {
    config.text(key).unwrap_or("")
}
