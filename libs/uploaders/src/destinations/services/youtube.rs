//! YouTube: Google OAuth with the upload scope and one multipart/related upload carrying the video's metadata.
//!
//! Original: `FileUploaders/YouTube.cs`. Ported from: `$TS destinations/youtube.ts`.

use serde_json::Value;
use sx_http_codec::oauth2::{OAuth2Info, bearer_headers, check_oauth2};

use crate::destinations::cloud::google_drive::refresh_token;
use crate::destinations::cloud::oauth::use_account;
use crate::destinations::common::{flag, non_empty, now_i64, oauth2_of, try_parse_json};
use crate::destinations::ports::{Asked, VideoDetails};
use crate::destinations::{Env, Uploaded};
use crate::file_types::file_name_without_extension;
use crate::request::{Cancelled, FileOptions};
use crate::types::{ConfigSource, UploadResult};

/// The settings member of the account.
const MEMBER: &str = "YouTubeOAuth2Info";
/// Original: `GoogleOAuth2.Scope` of the YouTube uploader.
pub const SCOPE: &str =
    "https://www.googleapis.com/auth/youtube.upload https://www.googleapis.com/auth/userinfo.profile";

/// Original: `CheckConfig`: a connected account.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    check_oauth2(Some(&oauth2_of(config, MEMBER)))
}

/// The metadata part: `snippet` (title, description) then `status` (privacy), as the original serializes it.
fn metadata(details: &VideoDetails) -> String {
    let text = |value: &str| Value::String(value.to_owned()).to_string();
    format!(
        r#"{{"snippet":{{"title":{},"description":{}}},"status":{{"privacyStatus":{}}}}}"#,
        text(&details.title),
        text(&details.description),
        text(&details.visibility)
    )
}

/// Title, description and privacy: the defaults, or what the user enters in the options window.
fn resolve_details(env: &Env<'_>, file_name: &str) -> Result<VideoDetails, Cancelled> {
    let defaults = VideoDetails {
        title: file_name_without_extension(file_name),
        description: String::new(),
        visibility: non_empty(env.config, "YouTubePrivacyType")
            .unwrap_or("Public")
            .to_owned(),
    };
    // The options window is optional in the settings
    if !flag(env.config, "YouTubeShowDialog") {
        return Ok(defaults);
    }
    // Without a window the defaults are used
    let Some(prompts) = env.ports.prompts else {
        return Ok(defaults);
    };
    // The window may change the details or cancel the upload
    match prompts.youtube_options(&defaults) {
        // A host without this window uses the defaults
        Asked::Unavailable => Ok(defaults),
        // Closing the window cancels the upload
        Asked::Closed => Err(Cancelled),
        Asked::Given(answer) => Ok(answer),
    }
}

/// Original: `YouTube.Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let requester = env.requester;
    let now = now_i64(env);
    let info = oauth2_of(env.config, MEMBER);
    let refresh = |account: &OAuth2Info| refresh_token(requester, account, now);
    // 1. A connected account, refreshed when its token ran out
    let Some(account) = use_account(env, MEMBER, &info, None, &refresh)? else {
        // The requester holds the reason the account is unusable
        let mut failed = UploadResult::new();
        failed.errors = requester.errors();
        // The failed result carries the requester errors
        return Ok(failed);
    };
    // 2. The window may change the details or cancel
    let details = resolve_details(env, file_name)?;
    // 3. One multipart/related request: the metadata JSON, then the video
    let options = FileOptions {
        headers: bearer_headers(&account),
        content_type: Some("multipart/related".to_owned()),
        related_data: Some(metadata(&details)),
        ..FileOptions::default()
    };
    let mut result = requester.send_file(
        "https://www.googleapis.com/upload/youtube/v3/videos?part=id,snippet,status",
        data,
        file_name,
        "file",
        &options,
    )?;
    // 4. The video's address, and the failure texts of a video YouTube refused
    if let Some(video) = result.response.as_deref().and_then(try_parse_json) {
        let id = video.get("id").and_then(Value::as_str).unwrap_or("");
        // The short link form replaces the watch page address on request
        result.url = Some(if flag(env.config, "YouTubeUseShortenedLink") {
            format!("https://youtu.be/{id}")
        } else {
            format!("https://www.youtube.com/watch?v={id}")
        });
        let status = video.get("status");
        let reason = |name: &str| {
            status
                .and_then(|s| s.get(name))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let state = status.and_then(|s| s.get("uploadStatus")).and_then(Value::as_str);
        // One text per refused state
        if state == Some("failed") {
            requester.add_error(&format!("Upload failed: {}", reason("failureReason")));
        } else if state == Some("rejected") {
            requester.add_error(&format!("Upload rejected: {}", reason("rejectionReason")));
        }
    }
    result.errors = requester.errors();
    Ok(result)
}
