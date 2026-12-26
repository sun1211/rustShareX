//! Helpers every destination shares.
//!
//! Original: `URLHelpers`, `RequestHelpers`. Ported from: `$TS destinations/define.ts`.

use serde_json::Value;
use sx_http_codec::base64::to_base64;
use sx_http_codec::oauth1_flow::OAuth1Info;
use sx_http_codec::oauth2::{OAuth2Info, OAuth2Token};

use crate::request::Requester;
use crate::types::{ConfigSource, UploadResult};

use super::api_keys::ApiKeys;
use super::ports::Ports;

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
    /// Reports progress that is not a request body (a polled transcoding): position and total.
    pub on_progress: Option<&'a dyn Fn(u64, u64)>,
    /// The browser, FTP, SMTP, files and windows of the host (absent where the host lacks them).
    pub ports: Ports<'a>,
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
    // One trailing slash of the first and one leading slash of the second are dropped, like the original and `$TS`
    let first = first.strip_suffix('/').unwrap_or(first);
    let second = second.strip_prefix('/').unwrap_or(second);
    format!("{first}/{second}")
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

/// Original: `URLHelpers.FixPrefix`: an address without a scheme gets `https://`.
pub fn fix_url_prefix(url: &str) -> String {
    // A known scheme stays as it is
    if has_url_prefix(url) {
        return url.to_owned();
    }
    format!("https://{url}")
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

/// The text of a settings key, `None` when it is empty or absent.
pub fn non_empty<'a>(config: &'a dyn ConfigSource, key: &str) -> Option<&'a str> {
    config.text(key).filter(|text| !text.is_empty())
}

/// A boolean setting: `true` in any letter case is on, anything else (or no key) is off.
pub fn flag(config: &dyn ConfigSource, key: &str) -> bool {
    config
        .text(key)
        .is_some_and(|text| text.eq_ignore_ascii_case("true"))
}

/// A whole-number setting; `default` when the key is absent or not a number.
pub fn number(config: &dyn ConfigSource, key: &str, default: i64) -> i64 {
    config
        .text(key)
        .and_then(|text| text.trim().parse::<i64>().ok())
        .unwrap_or(default)
}

/// A setting that is on by default: only an explicit `false` turns it off.
pub fn flag_or_on(config: &dyn ConfigSource, key: &str) -> bool {
    !config
        .text(key)
        .is_some_and(|text| text.eq_ignore_ascii_case("false"))
}

/// `count` bytes from the unit-float source. Keys are made of them, so the source must be a secure generator.
pub fn random_bytes(random: &dyn Fn() -> f64, count: usize) -> Vec<u8> {
    (0..count)
        .map(|_| (random() * 256.0).floor().clamp(0.0, 255.0) as u8)
        .collect()
}

/// The OAuth 2 account stored under `member` (`Client_ID`, `Client_Secret`, `Token.*`, `NeedsReauth`).
pub fn oauth2_of(config: &dyn ConfigSource, member: &str) -> OAuth2Info {
    let key = |name: &str| format!("{member}.{name}");
    let token_text = |name: &str| config.text(&format!("{member}.Token.{name}")).map(str::to_owned);
    let access = token_text("access_token");
    // A token exists when any of its members is stored
    let token = (access.is_some() || token_text("refresh_token").is_some()).then(|| OAuth2Token {
        access_token: access.unwrap_or_default(),
        refresh_token: token_text("refresh_token").filter(|t| !t.is_empty()),
        expires_in: token_text("expires_in")
            .and_then(|t| t.trim().parse::<f64>().ok())
            .map_or(0, |n| n as i64),
        token_type: token_text("token_type").filter(|t| !t.is_empty()),
        scope: token_text("scope").filter(|t| !t.is_empty()),
        expire_date: token_text("ExpireDate").filter(|t| !t.is_empty()),
    });
    OAuth2Info {
        client_id: setting(config, &key("Client_ID")).to_owned(),
        client_secret: setting(config, &key("Client_Secret")).to_owned(),
        token,
        needs_reauth: flag(config, &key("NeedsReauth")),
    }
}

/// Saves every member of an OAuth 2 account through `env.save` (secrets are routed by the feature layer).
pub fn save_oauth2(env: &Env<'_>, member: &str, info: &OAuth2Info) {
    (env.save)(&format!("{member}.Client_ID"), &info.client_id);
    (env.save)(&format!("{member}.Client_Secret"), &info.client_secret);
    // A token is written member by member; no token clears the access token
    match &info.token {
        Some(token) => {
            (env.save)(&format!("{member}.Token.access_token"), &token.access_token);
            (env.save)(
                &format!("{member}.Token.refresh_token"),
                token.refresh_token.as_deref().unwrap_or(""),
            );
            (env.save)(
                &format!("{member}.Token.expires_in"),
                &token.expires_in.to_string(),
            );
            (env.save)(
                &format!("{member}.Token.token_type"),
                token.token_type.as_deref().unwrap_or(""),
            );
            (env.save)(
                &format!("{member}.Token.scope"),
                token.scope.as_deref().unwrap_or(""),
            );
            (env.save)(
                &format!("{member}.Token.ExpireDate"),
                token.expire_date.as_deref().unwrap_or(""),
            );
        }
        None => (env.save)(&format!("{member}.Token.access_token"), ""),
    }
    (env.save)(
        &format!("{member}.NeedsReauth"),
        // The flag is stored as text
        if info.needs_reauth { "true" } else { "false" },
    );
}

/// The OAuth 1 account stored under `member`.
pub fn oauth1_of(config: &dyn ConfigSource, member: &str) -> OAuth1Info {
    let text = |name: &str| setting(config, &format!("{member}.{name}")).to_owned();
    OAuth1Info {
        consumer_key: text("ConsumerKey"),
        consumer_secret: text("ConsumerSecret"),
        auth_token: text("AuthToken"),
        auth_secret: text("AuthSecret"),
        auth_verifier: text("AuthVerifier"),
        user_token: text("UserToken"),
        user_secret: text("UserSecret"),
    }
}

/// The ISO-8601 now of the upload clock as milliseconds.
pub fn now_i64(env: &Env<'_>) -> i64 {
    i64::try_from(env.now_ms).unwrap_or(i64::MAX)
}

/// Original: `StreamReader.ReadToEnd`: the upload's bytes as UTF-8 text (invalid bytes become U+FFFD).
pub fn upload_text(data: &[u8]) -> String {
    String::from_utf8_lossy(data).into_owned()
}

/// Original: `URLHelpers.IsValidURL`: an address (a missing scheme counts as https) whose host has a dot or is localhost.
pub fn is_valid_url(url: &str) -> bool {
    // A scheme-less address counts as https
    let fixed = if has_url_prefix(url) {
        url.to_owned()
    } else {
        format!("https://{url}")
    };
    // Cut the scheme, then the path, query, fragment and port
    let rest = fixed.split_once("://").map_or("", |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or("");
    let host = host.rsplit_once(':').map_or(host, |(h, _)| h);
    // A host without a dot (and not localhost) is almost always a typo; spaces never belong to an address
    !host.contains(char::is_whitespace) && (host.contains('.') || host == "localhost")
}
