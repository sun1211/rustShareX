//! Box: paste-code OAuth with refresh, one multipart upload into a folder, optional shared link.
//!
//! Original: `FileUploaders/Box.cs`. Ported from: `$TS destinations/box.ts`.

use serde_json::Value;
use sx_http_codec::HttpMethod;
use sx_http_codec::oauth2::{OAuth2Info, bearer_headers, check_oauth2, parse_token_response};

use super::oauth::{authorized, use_account};
use crate::destinations::common::{flag, non_empty, now_i64, oauth2_of, setting, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, FileOptions, RequestOptions, Requester, with_query};
use crate::types::{ConfigSource, UploadResult};

/// The settings member of the account.
const MEMBER: &str = "BoxOAuth2Info";
/// Original: `TokenURL`.
const TOKEN_URL: &str = "https://www.box.com/api/oauth2/token";

/// Original: `GetAuthorizationURLAsync`.
pub fn authorization_url(client_id: &str) -> String {
    with_query(
        "https://www.box.com/api/oauth2/authorize",
        &[("response_type", "code"), ("client_id", client_id)],
        false,
    )
}

/// Box's token calls are multipart forms.
fn request_token(
    requester: &Requester<'_>,
    args: &[(&str, &str)],
    now_ms: i64,
) -> Result<Option<sx_http_codec::oauth2::OAuth2Token>, Cancelled> {
    let response = requester.send_multipart(TOKEN_URL, args, &[], HttpMethod::Post)?;
    // A failed request or an empty answer has no token
    Ok(response
        .filter(|text| !text.is_empty())
        .and_then(|text| parse_token_response(&text, now_ms)))
}

/// Original: `GetAccessTokenAsync(pin)`.
pub fn access_token(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    code: &str,
    now_ms: i64,
) -> Result<Option<OAuth2Info>, Cancelled> {
    let args = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("client_id", info.client_id.as_str()),
        ("client_secret", info.client_secret.as_str()),
    ];
    Ok(request_token(requester, &args, now_ms)?.map(|token| OAuth2Info {
        token: Some(token),
        ..info.clone()
    }))
}

/// Original: `RefreshAccessTokenAsync`: Box rotates the refresh token, so the answer replaces the whole token.
pub fn refresh_token(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    now_ms: i64,
) -> Result<Option<OAuth2Info>, Cancelled> {
    let refresh = info
        .token
        .as_ref()
        .and_then(|t| t.refresh_token.as_deref())
        .unwrap_or("");
    // Needs credentials and a refresh token
    if !check_oauth2(Some(info)) || refresh.is_empty() {
        return Ok(None);
    }
    let args = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh),
        ("client_id", info.client_id.as_str()),
        ("client_secret", info.client_secret.as_str()),
    ];
    Ok(request_token(requester, &args, now_ms)?.map(|token| OAuth2Info {
        token: Some(token),
        ..info.clone()
    }))
}

/// Original: `CreateSharedLinkAsync`: the access level in lower case.
pub fn create_shared_link(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    id: &str,
    access_level: &str,
) -> Result<Option<String>, Cancelled> {
    let options = RequestOptions {
        body: format!(
            "{{\"shared_link\": {{\"access\": \"{}\"}}}}",
            access_level.to_lowercase()
        )
        .into_bytes()
        .into(),
        headers: bearer_headers(info),
        ..RequestOptions::default()
    };
    let response = requester.send_text(
        HttpMethod::Put,
        &format!("https://api.box.com/2.0/files/{id}"),
        &options,
    )?;
    Ok(response.as_deref().and_then(try_parse_json).and_then(|v| {
        v.pointer("/shared_link/url")
            .and_then(Value::as_str)
            .map(str::to_owned)
    }))
}

/// Original: `GetFilesAsync`: the items of a folder (the folder picker).
pub fn folder_items(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    id: &str,
    now_ms: i64,
) -> Result<Option<Value>, Cancelled> {
    let refresh = |account: &OAuth2Info| refresh_token(requester, account, now_ms);
    // No usable account
    let Some(account) = authorized(requester, info, now_ms, Some("Box"), &refresh)? else {
        return Ok(None);
    };
    let options = RequestOptions {
        headers: bearer_headers(&account),
        ..RequestOptions::default()
    };
    let response = requester.send_text(
        HttpMethod::Get,
        &format!("https://api.box.com/2.0/folders/{id}/items"),
        &options,
    )?;
    Ok(response.as_deref().and_then(try_parse_json))
}

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    check_oauth2(Some(&oauth2_of(config, MEMBER)))
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let requester = env.requester;
    let now = now_i64(env);
    let info = oauth2_of(env.config, MEMBER);
    let refresh = |account: &OAuth2Info| refresh_token(requester, account, now);
    // 1. A connected account, refreshed when its token ran out
    let Some(account) = use_account(env, MEMBER, &info, Some("Box"), &refresh)? else {
        // No usable account: the requester holds the reason
        let mut failed = UploadResult::new();
        failed.errors = requester.errors();
        // The requester holds the reason the account is unusable
        return Ok(failed);
    };
    // 2. The folder defaults to the root ("0")
    let folder = non_empty(env.config, "BoxSelectedFolder.id").unwrap_or("0");
    let options = FileOptions {
        args: vec![("parent_id".to_owned(), folder.to_owned())],
        headers: bearer_headers(&account),
        ..FileOptions::default()
    };
    let mut result = requester.send_file(
        "https://upload.box.com/api/2.0/files/content",
        data,
        file_name,
        "filename",
        &options,
    )?;
    // 3. The first entry of the answer is the new file
    if result.is_success {
        let entry = result
            .response
            .as_deref()
            .and_then(try_parse_json)
            .and_then(|v| v.pointer("/entries/0").cloned());
        // An answer without an entry has no file to link
        if let Some(entry) = entry {
            let id = entry.get("id").and_then(Value::as_str).unwrap_or("");
            // A shared link, or the file's page in the web app
            result.url = if flag(env.config, "BoxShare") {
                create_shared_link(
                    requester,
                    &account,
                    id,
                    setting(env.config, "BoxShareAccessLevel"),
                )?
            } else {
                let parent = entry.pointer("/parent/id").and_then(Value::as_str).unwrap_or("");
                Some(format!("https://app.box.com/files/0/f/{parent}/1/f_{id}"))
            };
        }
    }
    result.errors = requester.errors();
    Ok(result)
}
