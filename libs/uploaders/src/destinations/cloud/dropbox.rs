//! Dropbox: paste-code OAuth, one `files/upload` call (150 MB limit), shared link or direct link.
//! The original never refreshes the token (Dropbox's long-lived tokens), so neither does this port.
//!
//! Original: `FileUploaders/Dropbox.cs`. Ported from: `$TS destinations/dropbox.ts`.

use serde_json::{Value, json};
use sx_http_codec::HttpMethod;
use sx_http_codec::oauth2::{OAuth2Info, bearer_headers, check_oauth2, parse_token_response};
use sx_http_codec::time::format_iso_utc;

use crate::destinations::common::{combine_url, flag, now_i64, oauth2_of, setting, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, RequestOptions, Requester, with_query};
use crate::types::{ConfigSource, UploadResult};

/// The settings member of the account.
const MEMBER: &str = "DropboxOAuth2Info";
/// The API host.
const API: &str = "https://api.dropboxapi.com/2";
/// The content host.
const CONTENT: &str = "https://content.dropboxapi.com/2";
/// Where direct links of new-style shared links live.
const DIRECT_BASE: &str = "https://dl.dropboxusercontent.com/scl/fi/";
/// Original: the API's single-call upload limit.
pub const UPLOAD_LIMIT: usize = 150_000_000;

/// Original: `VerifyPath`: forward slashes, one leading slash, the file name appended when given.
pub fn verify_path(path: &str, file_name: &str) -> String {
    // A path: trimmed, slashes normalised, exactly one leading slash
    if !path.is_empty() {
        let clean = format!("/{}", path.trim().replace('\\', "/").trim_matches('/'));
        // The file name goes after the folder
        return if file_name.is_empty() {
            clean
        } else {
            combine_url(&clean, file_name)
        };
    }
    // No path: the file name alone, or nothing
    file_name.to_owned()
}

/// Original: `GetAuthorizationURLAsync`.
pub fn authorization_url(client_id: &str) -> String {
    with_query(
        "https://www.dropbox.com/oauth2/authorize",
        &[("response_type", "code"), ("client_id", client_id)],
        false,
    )
}

/// Original: `GetAccessTokenAsync`: the pasted code for a token.
pub fn access_token(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    code: &str,
    now_ms: i64,
) -> Result<Option<OAuth2Info>, Cancelled> {
    let args = [
        ("client_id", info.client_id.as_str()),
        ("client_secret", info.client_secret.as_str()),
        ("grant_type", "authorization_code"),
        ("code", code),
    ];
    let response = requester.send_multipart(
        "https://api.dropboxapi.com/oauth2/token",
        &args,
        &[],
        HttpMethod::Post,
    )?;
    // A failed request or an empty answer has no token
    let Some(text) = response.filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    Ok(parse_token_response(&text, now_ms).map(|token| OAuth2Info {
        token: Some(token),
        ..info.clone()
    }))
}

/// One JSON call of the API (bearer header); the parsed answer, if any.
fn call(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    url: &str,
    payload: &Value,
) -> Result<Option<Value>, Cancelled> {
    let options = RequestOptions {
        body: payload.to_string().into_bytes().into(),
        content_type: "application/json".to_owned(),
        headers: bearer_headers(info),
        ..RequestOptions::default()
    };
    let response = requester.send_text(HttpMethod::Post, url, &options)?;
    Ok(response.as_deref().and_then(try_parse_json))
}

/// Original: `GetDirectShareableURL`: the shared link's tail moves to Dropbox's download host.
fn direct_link_of(url: &str) -> Option<String> {
    let marker = "dropbox.com/scl/fi/";
    // Only the new-style shared links have a direct form
    let at = url.find(marker)?;
    let tail = &url[at + marker.len()..];
    // A link without a tail has nothing to move
    if tail.is_empty() {
        return None;
    }
    Some(combine_url(DIRECT_BASE, tail))
}

/// Original: `ListSharedLinksAsync`.
pub fn list_shared_links(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    path: &str,
    direct_only: bool,
) -> Result<Option<Value>, Cancelled> {
    // Needs a connected account
    if !check_oauth2(Some(info)) {
        return Ok(None);
    }
    let payload = json!({ "path": verify_path(path, ""), "direct_only": direct_only });
    call(
        requester,
        info,
        &format!("{API}/sharing/list_shared_links"),
        &payload,
    )
}

/// Original: `CreateShareableLinkAsync`: a public link; a link that exists already is looked up instead.
pub fn create_shareable_link(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    path: &str,
    direct_link: bool,
) -> Result<Option<String>, Cancelled> {
    // Needs a path and a connected account
    if path.is_empty() || !check_oauth2(Some(info)) {
        return Ok(None);
    }
    let payload = json!({ "path": verify_path(path, ""), "settings": { "requested_visibility": "public" } });
    let options = RequestOptions {
        body: payload.to_string().into_bytes().into(),
        content_type: "application/json".to_owned(),
        headers: bearer_headers(info),
        ..RequestOptions::default()
    };
    let response = requester.send_text(
        HttpMethod::Post,
        &format!("{API}/sharing/create_shared_link_with_settings"),
        &options,
    )?;
    let mut link = response.as_deref().and_then(try_parse_json);
    // The original's workaround: Dropbox refuses a second link for the same file, so its error leads to the existing one
    let refused = requester
        .errors()
        .list()
        .last()
        .is_some_and(|e| e.text.contains("\"shared_link_already_exists\""));
    // Only an empty answer to a refused request leads to the existing link
    if link.is_none() && response.as_deref().unwrap_or("").is_empty() && refused {
        link = list_shared_links(requester, info, path, true)?
            .and_then(|list| list.pointer("/links/0").cloned());
    }
    let url = link.as_ref().and_then(|l| l.get("url")).and_then(Value::as_str);
    // No link to give
    let Some(url) = url else {
        return Ok(None);
    };
    // The direct form, or the link as Dropbox gave it
    Ok(if direct_link {
        direct_link_of(url)
    } else {
        Some(url.to_owned())
    })
}

/// Original: `GetMetadataAsync`.
pub fn metadata(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    path: &str,
) -> Result<Option<Value>, Cancelled> {
    // Needs a connected account
    if !check_oauth2(Some(info)) {
        return Ok(None);
    }
    let payload = json!({
        "path": verify_path(path, ""),
        "include_media_info": false,
        "include_deleted": false,
        "include_has_explicit_shared_members": false,
    });
    call(requester, info, &format!("{API}/files/get_metadata"), &payload)
}

/// Original: `IsExistsAsync`.
pub fn exists(requester: &Requester<'_>, info: &OAuth2Info, path: &str) -> Result<bool, Cancelled> {
    let entry = metadata(requester, info, path)?;
    // Present when the answer is not a deleted entry
    Ok(entry.is_some_and(|m| {
        !m.get(".tag")
            .and_then(Value::as_str)
            .unwrap_or("")
            .eq_ignore_ascii_case("deleted")
    }))
}

/// Original: `CreateFolderAsync`.
pub fn create_folder(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    path: &str,
) -> Result<Option<Value>, Cancelled> {
    // Needs a path and a connected account
    if path.is_empty() || !check_oauth2(Some(info)) {
        return Ok(None);
    }
    call(
        requester,
        info,
        &format!("{API}/files/create_folder"),
        &json!({ "path": verify_path(path, "") }),
    )
}

/// Original: `DeleteAsync`.
pub fn delete(requester: &Requester<'_>, info: &OAuth2Info, path: &str) -> Result<Option<Value>, Cancelled> {
    // Needs a path and a connected account
    if path.is_empty() || !check_oauth2(Some(info)) {
        return Ok(None);
    }
    call(
        requester,
        info,
        &format!("{API}/files/delete"),
        &json!({ "path": verify_path(path, "") }),
    )
}

/// `CopyAsync` and `MoveAsync`: two paths in, the metadata out.
fn two_paths(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    endpoint: &str,
    from: &str,
    to: &str,
) -> Result<Option<Value>, Cancelled> {
    // Needs both paths and a connected account
    if from.is_empty() || to.is_empty() || !check_oauth2(Some(info)) {
        return Ok(None);
    }
    let payload = json!({ "from_path": verify_path(from, ""), "to_path": verify_path(to, "") });
    call(requester, info, &format!("{API}/files/{endpoint}"), &payload)
}

/// Original: `CopyAsync`.
pub fn copy(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    from: &str,
    to: &str,
) -> Result<Option<Value>, Cancelled> {
    two_paths(requester, info, "copy", from, to)
}

/// Original: `MoveAsync`.
pub fn move_to(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    from: &str,
    to: &str,
) -> Result<Option<Value>, Cancelled> {
    two_paths(requester, info, "move", from, to)
}

/// Original: `GetCurrentAccountAsync`.
pub fn current_account(requester: &Requester<'_>, info: &OAuth2Info) -> Result<Option<Value>, Cancelled> {
    // Needs a connected account
    if !check_oauth2(Some(info)) {
        return Ok(None);
    }
    // The API wants the JSON text "null" as the body
    let options = RequestOptions {
        body: b"null".to_vec().into(),
        content_type: "application/json".to_owned(),
        headers: bearer_headers(info),
        ..RequestOptions::default()
    };
    let response = requester.send_text(
        HttpMethod::Post,
        &format!("{API}/users/get_current_account"),
        &options,
    )?;
    Ok(response.as_deref().and_then(try_parse_json))
}

/// Original: `DownloadFileAsync`: the file's bytes.
pub fn download(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    path: &str,
) -> Result<Option<Vec<u8>>, Cancelled> {
    // Needs a path and a connected account
    if path.is_empty() || !check_oauth2(Some(info)) {
        return Ok(None);
    }
    let arg = json!({ "path": verify_path(path, "") }).to_string();
    let options = RequestOptions {
        args: vec![("arg".to_owned(), arg)],
        headers: bearer_headers(info),
        content_type: "application/json".to_owned(),
        ..RequestOptions::default()
    };
    requester.download(HttpMethod::Post, &format!("{CONTENT}/files/download"), &options)
}

/// The date codes of the original's name pattern that a folder name uses (`%y`, `%yy`, `%mo`, `%d`, `%h`, `%mi`, `%s`).
/// The full pattern engine lives above this layer, so the feature layer may expand richer patterns before the upload.
pub fn expand_folder_pattern(pattern: &str, now_ms: i64) -> String {
    // "YYYY-MM-DDTHH:MM:SS.mmmZ"
    let iso = format_iso_utc(now_ms);
    let part = |from: usize, to: usize| iso.get(from..to).unwrap_or("").to_owned();
    let codes = [
        // Longest codes first so "%mo" is not read as "%m" + "o"
        ("%yy", part(2, 4)),
        ("%mo", part(5, 7)),
        ("%mi", part(14, 16)),
        ("%y", part(0, 4)),
        ("%d", part(8, 10)),
        ("%h", part(11, 13)),
        ("%s", part(17, 19)),
    ];
    let mut out = pattern.to_owned();
    // Replace each code by its value
    for (code, value) in &codes {
        out = out.replace(code, value);
    }
    out
}

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    check_oauth2(Some(&oauth2_of(config, MEMBER)))
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let requester = env.requester;
    let info = oauth2_of(env.config, MEMBER);
    // 1. The API takes one request up to its limit
    if data.len() > UPLOAD_LIMIT {
        requester.add_error("Uploads through the API have a 150 MB limit.");
        let mut failed = UploadResult::new();
        failed.errors = requester.errors();
        // The limit error is the whole result
        return Ok(failed);
    }
    // 2. The folder is a name pattern ("ShareX/%y/%mo")
    let folder = expand_folder_pattern(
        &verify_path(setting(env.config, "DropboxUploadPath"), ""),
        now_i64(env),
    );
    let arg = json!({
        "path": verify_path(&folder, file_name),
        "mode": "overwrite",
        "autorename": false,
        "mute": true,
    })
    .to_string();
    let options = RequestOptions {
        body: data.to_vec().into(),
        content_type: "application/octet-stream".to_owned(),
        args: vec![("arg".to_owned(), arg)],
        headers: bearer_headers(&info),
        ..RequestOptions::default()
    };
    let response = requester.send_text(HttpMethod::Post, &format!("{CONTENT}/files/upload"), &options)?;
    let mut result = UploadResult::new();
    result.is_success = response.as_deref().is_some_and(|text| !text.is_empty());
    result.response.clone_from(&response);
    result.errors = requester.errors();
    let parsed = response.as_deref().and_then(try_parse_json);
    // 3. A parsed answer: the shared link, or no URL at all when links are off
    if let Some(entry) = parsed {
        // The settings choose between a link and none
        if flag(env.config, "DropboxAutoCreateShareableLink") {
            let path = entry.get("path_display").and_then(Value::as_str).unwrap_or("");
            result.url =
                create_shareable_link(requester, &info, path, flag(env.config, "DropboxUseDirectLink"))?;
            result.errors = requester.errors();
        } else {
            result.is_url_expected = false;
        }
    }
    Ok(result)
}
