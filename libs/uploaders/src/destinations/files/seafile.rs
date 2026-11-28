//! Seafile: an upload link from the API, a multipart upload to it and an optional shared link.
//!
//! Original: `FileUploaders/Seafile.cs`. Ported from: `$TS destinations/seafile.ts`.

use serde_json::Value;

use crate::destinations::common::{
    combine_url, fix_url_prefix, flag, flag_or_on, non_empty, number, setting, try_parse_json,
};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, FileOptions, RequestOptions};
use crate::types::{ConfigSource, UploadResult};
use sx_http_codec::HttpMethod;

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    ["SeafileAPIURL", "SeafileAuthToken", "SeafileRepoID"]
        .iter()
        .all(|key| non_empty(config, key).is_some())
}

/// The account data of `account/info`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountInfo {
    /// Bytes used.
    pub usage: i64,
    /// Bytes available.
    pub total: i64,
    /// The account's e-mail address.
    pub email: String,
}

/// One library of `repos`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    /// The library id.
    pub id: String,
    /// The display name.
    pub name: String,
    /// Whether it needs a password.
    pub encrypted: bool,
    /// The permission text.
    pub permission: String,
}

/// An API address below the configured base.
fn api_url(env: &Env<'_>, tail: &str) -> String {
    combine_url(&fix_url_prefix(setting(env.config, "SeafileAPIURL")), tail)
}

/// The token header of an authorized call.
fn token_headers(token: &str) -> Vec<(String, String)> {
    vec![("Authorization".to_owned(), format!("Token {token}"))]
}

/// A GET with the configured token (or another one).
fn get(env: &Env<'_>, tail: &str, token: Option<&str>) -> Result<Option<String>, Cancelled> {
    let token = token.unwrap_or_else(|| setting(env.config, "SeafileAuthToken"));
    let options = RequestOptions {
        headers: token_headers(token),
        ..RequestOptions::default()
    };
    env.requester
        .send_text(HttpMethod::Get, &api_url(env, tail), &options)
}

/// Original: `GetAuthTokenAsync`.
pub fn auth_token(env: &Env<'_>, username: &str, password: &str) -> Result<String, Cancelled> {
    let response = env.requester.send_multipart(
        &api_url(env, "auth-token/?format=json"),
        &[("username", username), ("password", password)],
        &[],
        HttpMethod::Post,
    )?;
    Ok(response
        .as_deref()
        .and_then(try_parse_json)
        .and_then(|a| a.get("token").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_default())
}

/// Original: `CheckAPIURLAsync`: the server answers `"pong"`.
pub fn check_api_url(env: &Env<'_>) -> Result<bool, Cancelled> {
    let options = RequestOptions::default();
    let answer = env
        .requester
        .send_text(HttpMethod::Get, &api_url(env, "ping/?format=json"), &options)?;
    Ok(answer.as_deref() == Some("\"pong\""))
}

/// Original: `CheckAuthTokenAsync`.
pub fn check_auth_token(env: &Env<'_>) -> Result<bool, Cancelled> {
    Ok(get(env, "auth/ping/?format=json", None)?.as_deref() == Some("\"pong\""))
}

/// Original: `GetAccountInfoAsync`.
pub fn account_info(env: &Env<'_>) -> Result<Option<AccountInfo>, Cancelled> {
    let answer = get(env, "account/info/?format=json", None)?;
    Ok(answer.as_deref().and_then(try_parse_json).map(|a| AccountInfo {
        usage: a.get("usage").and_then(Value::as_i64).unwrap_or(0),
        total: a.get("total").and_then(Value::as_i64).unwrap_or(0),
        email: a.get("email").and_then(Value::as_str).unwrap_or("").to_owned(),
    }))
}

/// Original: `GetOrMakeDefaultLibraryAsync`.
pub fn default_library(env: &Env<'_>, token: Option<&str>) -> Result<Option<String>, Cancelled> {
    let answer = get(env, "default-repo/?format=json", token)?;
    Ok(answer
        .as_deref()
        .and_then(try_parse_json)
        .and_then(|a| a.get("repo_id").and_then(Value::as_str).map(str::to_owned)))
}

/// Original: `GetLibrariesAsync`.
pub fn libraries(env: &Env<'_>) -> Result<Option<Vec<Library>>, Cancelled> {
    let answer = get(env, "repos/?format=json", None)?;
    let parsed = answer.as_deref().and_then(try_parse_json);
    // Only an array of libraries is an answer
    let Some(Value::Array(items)) = parsed else {
        return Ok(None);
    };
    let text = |item: &Value, name: &str| item.get(name).and_then(Value::as_str).unwrap_or("").to_owned();
    Ok(Some(
        items
            .iter()
            .map(|item| Library {
                id: text(item, "id"),
                name: text(item, "name"),
                encrypted: item.get("encrypted").and_then(Value::as_bool).unwrap_or(false),
                permission: text(item, "permission"),
            })
            .collect(),
    ))
}

/// Original: `ValidatePathAsync`: any answer means the folder exists.
pub fn validate_path(env: &Env<'_>, path: &str) -> Result<bool, Cancelled> {
    let tail = format!(
        "repos/{}/dir/?p={path}&format=json",
        setting(env.config, "SeafileRepoID")
    );
    Ok(!get(env, &tail, None)?.unwrap_or_default().is_empty())
}

/// Original: `DecryptLibraryAsync`: unlocks an encrypted library with its password.
// The library is unlocked by posting its password; the host answers the JSON string "success"
pub fn decrypt_library(env: &Env<'_>, library_password: &str) -> Result<bool, Cancelled> {
    let tail = format!("repos/{}/?format=json", setting(env.config, "SeafileRepoID"));
    // Only the host's literal "success" answer counts as unlocked
    let token = token_headers(setting(env.config, "SeafileAuthToken"));
    let header_pairs: Vec<(&str, &str)> = token.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let answer = env.requester.send_multipart(
        &api_url(env, &tail),
        &[("password", library_password)],
        &header_pairs,
        HttpMethod::Post,
    )?;
    Ok(answer.as_deref() == Some("\"success\""))
}

/// Original: `ShareFileAsync`: a download link; the address comes back in the `Location` header.
// The link is made by a PUT whose answer carries the address
fn share_file(env: &Env<'_>, path: &str) -> Result<Option<String>, Cancelled> {
    let config = env.config;
    let mut args: Vec<(&str, String)> = vec![("p", path.to_owned()), ("share_type", "download".to_owned())];
    let password = setting(config, "SeafileSharePassword");
    // An optional password and expiry for the link
    if !password.is_empty() {
        args.push(("password", password.to_owned()));
    }
    let days = number(config, "SeafileShareDaysToExpire", 0);
    // A positive number of days sets the link's expiry
    if days > 0 {
        args.push(("expire", days.to_string()));
    }
    let pairs: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let token = token_headers(setting(config, "SeafileAuthToken"));
    let header_pairs: Vec<(&str, &str)> = token.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let url = combine_url(
        &combine_url(
            &combine_url(&fix_url_prefix(setting(config, "SeafileAPIURL")), "repos"),
            setting(config, "SeafileRepoID"),
        ),
        "file/shared-link/",
    );
    env.requester
        .send_url_encoded(HttpMethod::Put, &url, &pairs, &header_pairs)?;
    Ok(env.requester.last().and_then(|info| {
        info.headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("location"))
            .map(|(_, value)| value.clone())
    }))
}

/// The address with its `raw` query argument set to 1.
fn with_raw(url: &str) -> String {
    let (base, query) = url.split_once('?').unwrap_or((url, ""));
    // Any earlier `raw` argument is replaced
    let mut pairs: Vec<&str> = query
        .split('&')
        .filter(|pair| !pair.is_empty() && !pair.starts_with("raw="))
        .collect();
    pairs.push("raw=1");
    format!("{base}?{}", pairs.join("&"))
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
    // 1. The original throws for a missing address or token; the task shows the same text
    if setting(config, "SeafileAPIURL").is_empty() {
        return failed(env, "The Seafile API URL is empty.");
    }
    // The token authorizes every call
    if setting(config, "SeafileAuthToken").is_empty() {
        return failed(env, "The Seafile authentication token is empty.");
    }
    // 2. The target folder ends with a slash; the library root is the default
    let configured = setting(config, "SeafilePath");
    // A configured folder must end with a slash
    let path = if configured.is_empty() {
        "/".to_owned()
    } else if configured.ends_with('/') {
        configured.to_owned()
    } else {
        format!("{configured}/")
    };
    // 3. The API hands out a one-time upload address (a JSON string)
    let tail = format!(
        "repos/{}/upload-link/?format=json",
        setting(config, "SeafileRepoID")
    );
    // The upload link is a JSON string, anything else is a failure
    let Some(link) = get(env, &tail, None)? else {
        // No link, no upload
        let mut result = UploadResult::new();
        result.errors = env.requester.errors();
        // The result carries the collected errors only
        return Ok(result);
    };
    let options = FileOptions {
        args: vec![
            ("filename".to_owned(), file_name.to_owned()),
            ("parent_dir".to_owned(), path.clone()),
        ],
        headers: token_headers(setting(config, "SeafileAuthToken")),
        ..FileOptions::default()
    };
    let mut result = env
        .requester
        .send_file(link.trim_matches('"'), data, file_name, "file", &options)?;
    // 4. A failed upload already reported why
    if env.requester.errors().count() > 0 {
        return Ok(result);
    }
    // A shared link is not possible for an encrypted library
    if flag_or_on(config, "SeafileCreateShareableURL") && !flag(config, "SeafileIsLibraryEncrypted") {
        let shared = share_file(env, &format!("{path}{file_name}"))?;
        // The raw option asks the viewer page for the file itself
        result.url = match shared {
            Some(url) if flag(config, "SeafileCreateShareableURLRaw") => Some(with_raw(&url)),
            other => other,
        };
        result.errors = env.requester.errors();
    } else {
        result.is_url_expected = false;
    }
    Ok(result)
}
