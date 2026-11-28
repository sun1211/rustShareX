//! Google Cloud Storage: Google OAuth (loopback), one multipart/related upload into a bucket.
//!
//! Original: `FileUploaders/GoogleCloudStorage.cs`. Ported from: `$TS destinations/google-cloud-storage.ts`.

use serde_json::Value;
use sx_http_codec::oauth2::{OAuth2Info, bearer_headers, check_oauth2};
use sx_http_codec::url_encoding::url_encode;

use super::dropbox::expand_folder_pattern;
use super::google_drive::refresh_token;
use super::oauth::use_account;
use crate::destinations::common::{
    combine_url, fix_url_prefix, flag, flag_or_on, non_empty, now_i64, oauth2_of, setting, try_parse_json,
};
use crate::destinations::{Env, Uploaded};
use crate::file_types::{
    file_name_without_extension, is_image_file_name, is_text_file_name, is_video_file_name,
};
use crate::request::FileOptions;
use crate::types::{ConfigSource, UploadResult};

/// The settings member of the account.
const MEMBER: &str = "GoogleCloudStorageOAuth2Info";
/// Original: `GoogleOAuth2.Scope` of the Cloud Storage uploader.
pub const SCOPE: &str =
    "https://www.googleapis.com/auth/devstorage.read_write https://www.googleapis.com/auth/userinfo.profile";

/// What an upload needs besides the account.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Bucket name.
    pub bucket: String,
    /// A custom domain; empty means `storage.googleapis.com/<bucket>`.
    pub domain: String,
    /// Object prefix (a name pattern).
    pub prefix: String,
    /// Drops the extension of image files.
    pub remove_extension_image: bool,
    /// Drops the extension of text files.
    pub remove_extension_text: bool,
    /// Drops the extension of video files.
    pub remove_extension_video: bool,
    /// Grants `allUsers` read access.
    pub set_public_acl: bool,
}

/// Reads the options from the settings; the ACL is on by default.
pub fn options(config: &dyn ConfigSource) -> Options {
    let text = |name: &str| setting(config, &format!("GoogleCloudStorage{name}")).to_owned();
    let on = |name: &str| flag(config, &format!("GoogleCloudStorage{name}"));
    Options {
        bucket: text("Bucket"),
        domain: text("Domain"),
        prefix: text("ObjectPrefix"),
        remove_extension_image: on("RemoveExtensionImage"),
        remove_extension_text: on("RemoveExtensionText"),
        remove_extension_video: on("RemoveExtensionVideo"),
        set_public_acl: flag_or_on(config, "GoogleCloudStorageSetPublicACL"),
    }
}

/// Original: `GetUploadPath`: the prefix as a name pattern, the file name with or without its extension.
pub fn object_path(options: &Options, file_name: &str, now_ms: i64) -> String {
    let folder = expand_folder_pattern(options.prefix.trim_matches('/'), now_ms);
    let mut name = file_name.to_owned();
    // The settings can drop the extension per kind of file
    if (options.remove_extension_image && is_image_file_name(&name))
        || (options.remove_extension_text && is_text_file_name(&name))
        || (options.remove_extension_video && is_video_file_name(&name))
    {
        name = file_name_without_extension(&name);
    }
    combine_url(&folder, &name)
}

/// Original: `GenerateURL`.
pub fn object_url(options: &Options, path: &str) -> String {
    // No bucket, no address
    if options.bucket.is_empty() {
        return String::new();
    }
    // A custom domain replaces the Google host
    let domain = if options.domain.is_empty() {
        combine_url("storage.googleapis.com", &options.bucket)
    } else {
        options.domain.clone()
    };
    fix_url_prefix(&combine_url(&domain, &url_encode(path, true)))
}

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    check_oauth2(Some(&oauth2_of(config, MEMBER))) && non_empty(config, "GoogleCloudStorageBucket").is_some()
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let requester = env.requester;
    let now = now_i64(env);
    let info = oauth2_of(env.config, MEMBER);
    let refresh = |account: &OAuth2Info| refresh_token(requester, account, now);
    // 1. A connected account, refreshed when its token ran out
    let Some(account) = use_account(env, MEMBER, &info, None, &refresh)? else {
        let mut failed = UploadResult::new();
        failed.errors = requester.errors();
        // The requester holds the reason the account is unusable
        return Ok(failed);
    };
    let options = options(env.config);
    // 2. The object name is known before the upload, so the address can be copied early
    let path = object_path(&options, file_name, now);
    // The early address goes to the pipeline when it listens
    if let Some(early) = env.on_early_url {
        early(&object_url(&options, &path));
    }
    // 3. The metadata part: the name, and "everyone can read" when asked
    let quoted = Value::String(path).to_string();
    // The ACL part is only sent when asked
    let metadata = if options.set_public_acl {
        format!("{{\"name\":{quoted},\"acl\":[{{\"entity\":\"allUsers\",\"role\":\"READER\"}}]}}")
    } else {
        format!("{{\"name\":{quoted}}}")
    };
    let file = FileOptions {
        headers: bearer_headers(&account),
        content_type: Some("multipart/related".to_owned()),
        related_data: Some(metadata),
        ..FileOptions::default()
    };
    let mut result = requester.send_file(
        &format!(
            "https://www.googleapis.com/upload/storage/v1/b/{}/o?uploadType=multipart&fields=name",
            options.bucket
        ),
        data,
        file_name,
        "",
        &file,
    )?;
    // 4. The answer names the stored object; without a name there is no address to give
    let stored = result.response.as_deref().and_then(try_parse_json);
    // The answer's object name gives the address
    if let Some(name) = stored
        .as_ref()
        .and_then(|v| v.get("name"))
        .and_then(Value::as_str)
    {
        result.url = Some(object_url(&options, name));
    }
    result.errors = requester.errors();
    Ok(result)
}
