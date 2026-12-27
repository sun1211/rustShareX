//! Google Drive: Google OAuth (loopback), one multipart/related upload, optional public permission.
//!
//! Original: `FileUploaders/GoogleDrive.cs`, `GoogleOAuth2`. Ported from: `$TS destinations/google-drive.ts`, `oauth/google.ts`.

use serde_json::{Value, json};
use sx_http_codec::HttpMethod;
use sx_http_codec::forms::parse_query;
use sx_http_codec::oauth2::{OAuth2Info, bearer_headers, check_oauth2};

use super::oauth::{authorized, refresh_access_token, use_account};
use crate::destinations::common::{flag, non_empty, now_i64, oauth2_of, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, FileOptions, RequestOptions, Requester, create_query_string};
use crate::types::{ConfigSource, UploadResult};

/// The settings member of the account.
const MEMBER: &str = "GoogleDriveOAuth2Info";
/// Original: `GoogleOAuth2.TokenEndpoint`.
pub const TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
/// Original: `GoogleOAuth2.Scope` of the Drive uploader.
pub const SCOPE: &str =
    "https://www.googleapis.com/auth/drive.file https://www.googleapis.com/auth/userinfo.profile";

/// A folder or shared drive in a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveItem {
    /// Drive id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Description (folders only).
    pub description: String,
}

/// Original: `RefreshAccessToken` of `GoogleOAuth2`.
pub fn refresh_token(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    now_ms: i64,
) -> Result<Option<OAuth2Info>, Cancelled> {
    refresh_access_token(requester, TOKEN_ENDPOINT, info, &[], now_ms)
}

/// Original: `GetMetadata`: a file inside a folder; the drive acts as the parent when no folder is chosen.
pub fn metadata(name: &str, parent_id: &str, drive_id: &str) -> String {
    // The drive stands in for a missing folder
    let parent = if parent_id.is_empty() { drive_id } else { parent_id };
    let quoted = |text: &str| Value::String(text.to_owned()).to_string();
    // Without any parent only the name is sent
    if parent.is_empty() {
        return format!("{{\"name\":{}}}", quoted(name));
    }
    format!(
        "{{\"name\":{},\"driveId\":{},\"parents\":[{}]}}",
        quoted(name),
        quoted(drive_id),
        quoted(parent)
    )
}

/// Original: the direct link: the content link without its `export` parameter.
pub fn direct_link(web_content_link: &str) -> String {
    let (base, query) = web_content_link.split_once('?').unwrap_or((web_content_link, ""));
    // Every parameter except `export` stays
    let kept: Vec<(String, String)> = parse_query(query)
        .unwrap_or_default()
        .into_iter()
        .filter(|(key, _)| key != "export")
        .collect();
    let args: Vec<(&str, &str)> = kept.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    format!("{base}?{}", create_query_string(&args, false))
}

/// Original: `SetPermissionsAsync`; note the original sends `allowFileDiscovery` as .NET's bool text ("False").
pub fn set_permission(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    file_id: &str,
    role: &str,
    kind: &str,
    allow_file_discovery: bool,
) -> Result<(), Cancelled> {
    let options = RequestOptions {
        body: json!({
            "role": role,
            "type": kind,
            "allowFileDiscovery": if allow_file_discovery { "True" } else { "False" },
        })
        .to_string()
        .into_bytes()
        .into(),
        content_type: "application/json".to_owned(),
        headers: bearer_headers(info),
        ..RequestOptions::default()
    };
    requester.send_text(
        HttpMethod::Post,
        &format!("https://www.googleapis.com/drive/v3/files/{file_id}/permissions?supportsAllDrives=true"),
        &options,
    )?;
    Ok(())
}

/// Pages of a Drive list until no `nextPageToken` is left; `member` names the array of the answer.
fn list_all(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    url: &str,
    args: &[(String, String)],
    member: &str,
) -> Result<Vec<DriveItem>, Cancelled> {
    let mut all = Vec::new();
    let mut page_token = String::new();
    // Make sure we get all the pages of results
    loop {
        let mut page_args = args.to_vec();
        page_args.push(("pageToken".to_owned(), page_token.clone()));
        let options = RequestOptions {
            args: page_args,
            headers: bearer_headers(info),
            ..RequestOptions::default()
        };
        let page = requester
            .send_text(HttpMethod::Get, url, &options)?
            .as_deref()
            .and_then(try_parse_json);
        let text = |item: &Value, key: &str| item.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
        // Each entry of the page
        for item in page
            .as_ref()
            .and_then(|p| p.get(member))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            all.push(DriveItem {
                id: text(item, "id"),
                name: text(item, "name"),
                description: text(item, "description"),
            });
        }
        page_token = page
            .as_ref()
            .map(|p| text(p, "nextPageToken"))
            .unwrap_or_default();
        // No next page ends the listing
        if page_token.is_empty() {
            break;
        }
    }
    Ok(all)
}

/// Original: `GetFoldersAsync`: folders the user can write to (or every folder of a shared drive).
pub fn folders(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    now_ms: i64,
    drive_id: &str,
    trashed: bool,
    writer: bool,
) -> Result<Option<Vec<DriveItem>>, Cancelled> {
    let refresh = |account: &OAuth2Info| refresh_token(requester, account, now_ms);
    // No usable account
    let Some(account) = authorized(requester, info, now_ms, None, &refresh)? else {
        return Ok(None);
    };
    let mut query = "mimeType = 'application/vnd.google-apps.folder'".to_owned();
    // Trashed folders are hidden unless asked for
    if !trashed {
        query.push_str(" and trashed = false");
    }
    // Without a shared drive only folders the user can write to
    if writer && drive_id.is_empty() {
        query.push_str(" and 'me' in writers");
    }
    let mut args = vec![
        ("q".to_owned(), query),
        (
            "fields".to_owned(),
            "nextPageToken,files(id,name,description)".to_owned(),
        ),
    ];
    // A shared drive needs its own corpus
    if !drive_id.is_empty() {
        args.push(("driveId".to_owned(), drive_id.to_owned()));
        args.push(("corpora".to_owned(), "drive".to_owned()));
        args.push(("supportsAllDrives".to_owned(), "true".to_owned()));
        args.push(("includeItemsFromAllDrives".to_owned(), "true".to_owned()));
    }
    list_all(
        requester,
        &account,
        "https://www.googleapis.com/drive/v3/files",
        &args,
        "files",
    )
    .map(Some)
}

/// Original: `GetDrivesAsync`.
pub fn drives(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    now_ms: i64,
) -> Result<Option<Vec<DriveItem>>, Cancelled> {
    let refresh = |account: &OAuth2Info| refresh_token(requester, account, now_ms);
    // No usable account
    let Some(account) = authorized(requester, info, now_ms, None, &refresh)? else {
        return Ok(None);
    };
    list_all(
        requester,
        &account,
        "https://www.googleapis.com/drive/v3/drives",
        &[],
        "drives",
    )
    .map(Some)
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
    let Some(account) = use_account(env, MEMBER, &info, None, &refresh)? else {
        // No usable account: the requester holds the reason
        let mut failed = UploadResult::new();
        failed.errors = requester.errors();
        // The requester holds the reason the account is unusable
        return Ok(failed);
    };
    // The folder only counts when the settings turn it on
    let folder = if flag(env.config, "GoogleDriveUseFolder") {
        non_empty(env.config, "GoogleDriveFolderID").unwrap_or("")
    } else {
        ""
    };
    let drive = non_empty(env.config, "GoogleDriveSelectedDrive.id").unwrap_or("");
    // 2. One multipart/related request: the metadata JSON, then the file
    let options = FileOptions {
        headers: bearer_headers(&account),
        content_type: Some("multipart/related".to_owned()),
        related_data: Some(metadata(file_name, folder, drive)),
        ..FileOptions::default()
    };
    let mut result = requester.send_file(
        "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id,webViewLink,webContentLink&supportsAllDrives=true",
        data,
        file_name,
        "file",
        &options,
    )?;
    let file = result.response.as_deref().and_then(try_parse_json);
    // 3. A parsed answer: share it, then pick the address
    if let Some(file) = file {
        let text = |key: &str| file.get(key).and_then(Value::as_str);
        // A public file gets the "anyone with the link can read" permission
        if flag(env.config, "GoogleDriveIsPublic") {
            set_permission(
                requester,
                &account,
                text("id").unwrap_or(""),
                "reader",
                "anyone",
                false,
            )?;
        }
        // The direct link needs the content link; otherwise the view page
        result.url = match text("webContentLink") {
            Some(content) if flag(env.config, "GoogleDriveDirectLink") => Some(direct_link(content)),
            _ => text("webViewLink").map(str::to_owned),
        };
    }
    result.errors = requester.errors();
    Ok(result)
}
