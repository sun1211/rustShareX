//! OneDrive: Microsoft identity OAuth (optional PKCE), an upload session, 64 MiB segments, optional link.
//!
//! Original: `FileUploaders/OneDrive.cs`. Ported from: `$TS destinations/onedrive.ts`.

use serde_json::{Value, json};
use sx_http_codec::HttpMethod;
use sx_http_codec::oauth2::{OAuth2Info, bearer_headers, check_oauth2};

use super::oauth::{CALLBACK_URL, authorized, exchange_code, refresh_access_token, use_account};
use crate::destinations::common::{combine_url, flag, non_empty, now_i64, oauth2_of, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, FileOptions, RangeError, RequestOptions, Requester, with_query};
use crate::types::{ConfigSource, UploadResult};

/// The settings member of the account.
const MEMBER: &str = "OneDriveV2OAuth2Info";
/// Original: `AuthorizeURL`.
const AUTHORIZE: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/authorize";
/// Original: `TokenURL`.
const TOKEN: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/token";
/// The Graph API.
const GRAPH: &str = "https://graph.microsoft.com/v1.0";
/// Original: `MaxSegmentSize`.
pub const SEGMENT_SIZE: usize = 64 * 1024 * 1024;

/// A PKCE proof key (verifier for the token request, challenge for the authorize URL).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofKey {
    /// The secret the token request proves.
    pub code_verifier: String,
    /// The hash of it the authorize URL carries.
    pub code_challenge: String,
    /// `S256` or `plain`.
    pub challenge_method: String,
}

/// Original: `GetAuthorizationURLAsync`: a proof key, when the account has one, turns on PKCE.
pub fn authorization_url(client_id: &str, proof: Option<&ProofKey>) -> String {
    let mut args = vec![
        ("client_id", client_id),
        ("scope", "offline_access files.readwrite"),
        ("response_type", "code"),
        ("redirect_uri", CALLBACK_URL),
    ];
    // PKCE adds the challenge
    if let Some(proof) = proof {
        args.push(("code_challenge", proof.code_challenge.as_str()));
        args.push(("code_challenge_method", proof.challenge_method.as_str()));
    }
    with_query(AUTHORIZE, &args, false)
}

/// Original: `GetAccessTokenAsync`.
pub fn access_token(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    code: &str,
    now_ms: i64,
    proof: Option<&ProofKey>,
) -> Result<Option<OAuth2Info>, Cancelled> {
    let mut extra = vec![("redirect_uri", CALLBACK_URL)];
    // The verifier proves the PKCE challenge
    if let Some(proof) = proof {
        extra.push(("code_verifier", proof.code_verifier.as_str()));
    }
    exchange_code(requester, TOKEN, info, code, &extra, now_ms)
}

/// Original: `RefreshAccessTokenAsync`: the old refresh token stays (the answer carries none).
pub fn refresh_token(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    now_ms: i64,
) -> Result<Option<OAuth2Info>, Cancelled> {
    refresh_access_token(requester, TOKEN, info, &[], now_ms)
}

/// Original: `GetFolderUrl`: a folder id, or the drive root.
fn folder_path_of(folder_id: &str) -> String {
    // A chosen folder, or the root
    if folder_id.is_empty() {
        "me/drive/root".to_owned()
    } else {
        combine_url("me/drive/items", folder_id)
    }
}

/// Original: `CreateShareableLinkAsync`: an anonymous link of the given kind (`embed`, `view`, `edit`).
pub fn create_link(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    id: &str,
    kind: &str,
) -> Result<Option<String>, Cancelled> {
    let options = RequestOptions {
        body: json!({ "type": kind, "scope": "anonymous" })
            .to_string()
            .into_bytes()
            .into(),
        content_type: "application/json".to_owned(),
        headers: bearer_headers(info),
        ..RequestOptions::default()
    };
    let response = requester.send_text(
        HttpMethod::Post,
        &format!("{GRAPH}/me/drive/items/{id}/createLink"),
        &options,
    )?;
    Ok(response.as_deref().and_then(try_parse_json).and_then(|v| {
        v.pointer("/link/webUrl")
            .and_then(Value::as_str)
            .map(str::to_owned)
    }))
}

/// Original: `GetPathInfoAsync`: the sub-folders of a folder (the folder picker) as id and name.
pub fn folders(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    id: &str,
    now_ms: i64,
) -> Result<Option<Vec<(String, String)>>, Cancelled> {
    let refresh = |account: &OAuth2Info| refresh_token(requester, account, now_ms);
    // No usable account
    let Some(account) = authorized(requester, info, now_ms, None, &refresh)? else {
        return Ok(None);
    };
    let options = RequestOptions {
        args: vec![
            ("select".to_owned(), "id,name".to_owned()),
            ("filter".to_owned(), "folder ne null".to_owned()),
        ],
        headers: bearer_headers(&account),
        ..RequestOptions::default()
    };
    let response = requester.send_text(
        HttpMethod::Get,
        &format!("{GRAPH}/{}/children", folder_path_of(id)),
        &options,
    )?;
    let items = response
        .as_deref()
        .and_then(try_parse_json)
        .and_then(|v| v.get("value").and_then(Value::as_array).cloned());
    // Each item is an id and a name
    Ok(items.map(|list| {
        list.iter()
            .map(|item| {
                let text = |key: &str| item.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
                (text("id"), text("name"))
            })
            .collect()
    }))
}

/// JavaScript's `encodeURI`: everything but letters, digits and the reserved/mark characters is percent-encoded.
fn encode_uri(text: &str) -> String {
    let keep = b";,/?:@&=+$-_.!~*'()#";
    let mut out = String::new();
    // One UTF-8 byte at a time
    for &byte in text.as_bytes() {
        // Letters, digits and the allowed punctuation stay
        if byte.is_ascii_alphanumeric() || keep.contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    check_oauth2(Some(&oauth2_of(config, MEMBER)))
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    upload_with(env, file_name, data, SEGMENT_SIZE)
}

/// The upload with a chosen segment size (tests force a small one to exercise the segmented path).
pub fn upload_with(env: &Env<'_>, file_name: &str, data: &[u8], segment: usize) -> Uploaded {
    let requester = env.requester;
    let now = now_i64(env);
    let info = oauth2_of(env.config, MEMBER);
    let refresh = |account: &OAuth2Info| refresh_token(requester, account, now);
    // 1. A connected account, refreshed when its token ran out
    let Some(account) = use_account(env, MEMBER, &info, None, &refresh)? else {
        // No usable account: the requester holds the reason
        let mut failed = UploadResult::new();
        failed.errors = requester.errors();
        // The requester holds the reason the account is unusable
        return Ok(failed);
    };
    // 2. The upload session replaces a file of the same name
    let name = encode_uri(file_name).replace('?', "%3F").replace('#', "%23");
    let folder = non_empty(env.config, "OneDriveV2SelectedFolder.id").unwrap_or("");
    let session_options = RequestOptions {
        body: json!({ "item": { "@microsoft.graph.conflictBehavior": "replace" } })
            .to_string()
            .into_bytes()
            .into(),
        content_type: "application/json".to_owned(),
        headers: bearer_headers(&account),
        ..RequestOptions::default()
    };
    let session = requester.send_text(
        HttpMethod::Post,
        &format!("{GRAPH}/{}:/{name}:/createUploadSession", folder_path_of(folder)),
        &session_options,
    )?;
    let session_url = session
        .as_deref()
        .and_then(try_parse_json)
        .and_then(|v| v.get("uploadUrl").and_then(Value::as_str).map(str::to_owned));
    // Without a session there is nowhere to send the bytes
    let Some(session_url) = session_url else {
        let mut failed = UploadResult::new();
        failed.response = session;
        failed.errors = requester.errors();
        // The session answer is the whole result
        return Ok(failed);
    };
    // 3. The segments, in order; a failed one cancels the session
    let mut position = 0_u64;
    let mut result;
    // At least one request, also for an empty file
    loop {
        // One segment per turn; a stopped upload ends the operation
        result = match requester.send_file_range(
            &session_url,
            data,
            file_name,
            position,
            i64::try_from(segment).unwrap_or(i64::MAX),
            &FileOptions::default(),
        ) {
            Ok(done) => done,
            // The user stopped the upload
            Err(RangeError::Cancelled) => return Err(Cancelled),
            // The position never leaves the data here; a failure is reported as one
            Err(RangeError::Outside) => {
                requester.add_error("The segment lies outside the file.");
                UploadResult::new()
            }
        };
        // A failed segment: tell OneDrive to drop the session and stop
        if !result.is_success {
            requester.send_text(HttpMethod::Delete, &session_url, &RequestOptions::default())?;
            break;
        }
        position += segment as u64;
        // The last segment ends the loop
        if position >= data.len() as u64 {
            break;
        }
    }
    // 4. The last answer describes the new file
    if result.is_success {
        let item = result.response.as_deref().and_then(try_parse_json);
        let text = |key: &str| {
            item.as_ref()
                .and_then(|i| i.get(key))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        // A link of the kind the options ask for, or the file's own page
        result.url = if flag(env.config, "OneDriveAutoCreateShareableLink") {
            let kind = if flag(env.config, "OneDriveUseDirectLink") {
                "embed"
            } else {
                "view"
            };
            create_link(requester, &account, &text("id"), kind)?
        } else {
            Some(text("webUrl")).filter(|u| !u.is_empty())
        };
    }
    result.errors = requester.errors();
    Ok(result)
}
