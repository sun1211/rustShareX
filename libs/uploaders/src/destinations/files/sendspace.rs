//! SendSpace: token and tokened-password login (cached for 30 minutes), upload information, then the upload.
//!
//! Original: `FileUploaders/SendSpace.cs`, `SendSpaceManager.cs`. Ported from: `$TS destinations/account-hosts.ts` (SendSpace).

use std::sync::{Mutex, PoisonError};

use sx_http_codec::HttpMethod;
use sx_http_codec::hash::{DigestAlgorithm, digest_hex};

use crate::destinations::api_keys::ApiKeys;
use crate::destinations::common::{non_empty, now_i64, setting};
use crate::destinations::xml::xml_text;
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, FileOptions, RequestOptions};
use crate::types::{ConfigSource, UploadResult};

const API: &str = "http://api.sendspace.com/rest/";
const VERSION: &str = "1.0";

/// Original: `CheckConfig`: anonymous, or an account with both credentials.
pub fn check_config(config: &dyn ConfigSource, _keys: &ApiKeys) -> bool {
    // An unset account type is the anonymous one
    let anonymous = matches!(setting(config, "SendSpaceAccountType"), "" | "Anonymous");
    anonymous
        || (non_empty(config, "SendSpaceUsername").is_some()
            && non_empty(config, "SendSpacePassword").is_some())
}

/// Original: `SendSpaceManager`: the token and session key are reused for 30 minutes.
#[derive(Debug, Default)]
pub struct Sessions {
    /// The auth token.
    pub token: Option<String>,
    /// The session key of the login.
    pub session_key: Option<String>,
    /// When the session was created, in epoch milliseconds.
    pub logged_in_at: i64,
}

/// The sessions of the running app.
static SESSIONS: Mutex<Sessions> = Mutex::new(Sessions {
    token: None,
    session_key: None,
    logged_in_at: 0,
});

/// The upload information of an upload slot.
struct UploadInfo {
    url: String,
    max_file_size: String,
    upload_identifier: String,
    extra_info: String,
}

/// Reads one answer packet; a failed call reports its code, method and text and gives `None`.
fn packet(env: &Env<'_>, response: &str) -> bool {
    let failed = xml_text(response, "/result/@status").as_deref() == Some("fail");
    // A failed call carries its code, method and text
    if failed {
        env.requester.add_error(&format!(
            "Code: {}, Method: {}\r\nText: {}",
            xml_text(response, "/result/error/@code").unwrap_or_default(),
            xml_text(response, "/result/@method").unwrap_or_default(),
            xml_text(response, "/result/error/@text").unwrap_or_default()
        ));
    }
    !failed
}

/// Original: `AuthCreateTokenAsync`.
pub fn create_token(env: &Env<'_>, api_key: &str) -> Result<Option<String>, Cancelled> {
    let response = env.requester.send_multipart(
        API,
        &[
            ("method", "auth.createToken"),
            ("api_key", api_key),
            ("api_version", VERSION),
            ("app_version", "1.0"),
            ("response_format", "xml"),
        ],
        &[],
        HttpMethod::Post,
    )?;
    // A failed request or an empty answer has no token
    let Some(text) = response.filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    Ok(packet(env, &text)
        .then(|| xml_text(&text, "/result/token"))
        .flatten())
}

/// Original: `AuthLoginAsync`: `md5(token + md5(password))` as the tokened password; the session key.
pub fn login(
    env: &Env<'_>,
    token: &str,
    username: &str,
    password: &str,
) -> Result<Option<String>, Cancelled> {
    let password_hash = digest_hex(DigestAlgorithm::Md5, password.as_bytes());
    let tokened = digest_hex(DigestAlgorithm::Md5, format!("{token}{password_hash}").as_bytes());
    let response = env.requester.send_multipart(
        API,
        &[
            ("method", "auth.login"),
            ("token", token),
            ("user_name", username),
            ("tokened_password", &tokened),
        ],
        &[],
        HttpMethod::Post,
    )?;
    // A failed request or an empty answer has no session
    let Some(text) = response.filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    Ok(packet(env, &text)
        .then(|| xml_text(&text, "/result/session_key"))
        .flatten())
}

/// Original: `UploadGetInfoAsync` / `AnonymousUploadGetInfoAsync`.
fn upload_info(
    env: &Env<'_>,
    api_key: &str,
    session_key: Option<&str>,
) -> Result<Option<UploadInfo>, Cancelled> {
    // A logged in account asks with its session key; an anonymous upload with the API key
    let args: Vec<(String, String)> = match session_key {
        // An account asks with its session
        Some(session) => vec![
            ("method".into(), "upload.getInfo".into()),
            ("session_key".into(), session.to_owned()),
            ("speed_limit".into(), "0".into()),
        ],
        // Anonymous uploads ask with the API key
        None => vec![
            ("method".into(), "anonymous.uploadGetInfo".into()),
            ("speed_limit".into(), "0".into()),
            ("api_key".into(), api_key.to_owned()),
            ("api_version".into(), VERSION.into()),
            ("app_version".into(), "1.0".into()),
        ],
    };
    let options = RequestOptions {
        args,
        ..RequestOptions::default()
    };
    let response = env.requester.send_text(HttpMethod::Get, API, &options)?;
    // A failed request or an empty answer has no upload information
    let Some(text) = response.filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    // A failed packet has no information either
    if !packet(env, &text) {
        return Ok(None);
    }
    let attribute = |name: &str| xml_text(&text, &format!("/result/upload/@{name}")).unwrap_or_default();
    Ok(Some(UploadInfo {
        url: attribute("url"),
        max_file_size: attribute("max_file_size"),
        upload_identifier: attribute("upload_identifier"),
        extra_info: attribute("extra_info"),
    }))
}

/// Records one failure line and returns the failed result.
fn failed(env: &Env<'_>, text: &str) -> Uploaded {
    env.requester.add_error(text);
    let mut result = UploadResult::new();
    result.errors = env.requester.errors();
    Ok(result)
}

/// Original: `Upload` over the app's sessions.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    upload_with(env, file_name, data, &SESSIONS)
}

/// `Upload` over explicit sessions (the app's own are a static; tests pass theirs).
pub fn upload_with(env: &Env<'_>, file_name: &str, data: &[u8], sessions: &Mutex<Sessions>) -> Uploaded {
    let config = env.config;
    let api_key = env.keys.send_space_key.as_str();
    let (username, password) = (
        setting(config, "SendSpaceUsername"),
        setting(config, "SendSpacePassword"),
    );
    let is_user = setting(config, "SendSpaceAccountType") == "User";
    // 1. Anonymous uploads ask for the upload information directly; accounts sign in first (the token and session are cached)
    let info = if !is_user || username.is_empty() || password.is_empty() {
        upload_info(env, api_key, None)?
    } else {
        // The lock is only held between requests, never across one
        let cached = |read: &dyn Fn(&Sessions) -> Option<String>| {
            read(&sessions.lock().unwrap_or_else(PoisonError::into_inner)).filter(|s| !s.is_empty())
        };
        let mut token = cached(&|s| s.token.clone());
        // A new token on first use
        if token.is_none() {
            token = create_token(env, api_key)?.filter(|t| !t.is_empty());
            // Without a token the login cannot start
            let Some(fresh) = token.clone() else {
                return failed(env, "The token is missing.");
            };
            sessions.lock().unwrap_or_else(PoisonError::into_inner).token = Some(fresh);
        }
        let mut session = cached(&|s| s.session_key.clone());
        let logged_in_at = sessions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .logged_in_at;
        // A session lasts 30 minutes
        if session.is_none() || now_i64(env) - logged_in_at > 30 * 60_000 {
            session =
                login(env, token.as_deref().unwrap_or(""), username, password)?.filter(|s| !s.is_empty());
            // A login that returns no session key cannot continue
            let Some(fresh) = session.clone() else {
                return failed(env, "The session key is missing.");
            };
            let mut guard = sessions.lock().unwrap_or_else(PoisonError::into_inner);
            guard.session_key = Some(fresh);
            guard.logged_in_at = now_i64(env);
        }
        upload_info(env, api_key, session.as_deref())?
    };
    // 2. Without upload information there is nowhere to send the file
    let Some(info) = info else {
        return failed(env, "Upload information is missing.");
    };
    let options = FileOptions {
        args: vec![
            ("MAX_FILE_SIZE".to_owned(), info.max_file_size),
            ("UPLOAD_IDENTIFIER".to_owned(), info.upload_identifier),
            ("extra_info".to_owned(), info.extra_info),
        ],
        ..FileOptions::default()
    };
    let mut result = env
        .requester
        .send_file(&info.url, data, file_name, "userfile", &options)?;
    // 3. A successful request: accounts get a plain `upload_status=ok&file_id=…`, anonymous uploads an XML answer
    if result.is_success {
        let text = result.response.clone().unwrap_or_default();
        // Accounts get a plain status line; anonymous uploads an XML answer
        if text.starts_with("upload_status=ok") {
            // The file id is the word characters after `file_id=`
            let id: String = text
                .split_once("file_id=")
                .map(|(_, rest)| {
                    rest.chars()
                        .take_while(|c| c.is_alphanumeric() || *c == '_')
                        .collect()
                })
                .unwrap_or_default();
            result.url = Some(format!("http://www.sendspace.com/file/{id}"));
        } else if xml_text(&text, "/*/status").as_deref() == Some("ok") {
            // Only an "ok" status has the download and delete addresses
            result.url = xml_text(&text, "/*/download_url");
            result.deletion_url = xml_text(&text, "/*/delete_url");
        }
    }
    Ok(result)
}
