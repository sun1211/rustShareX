//! Imgur: anonymous uploads with the client id, or an account connected with the PIN grant; albums; the access token is
//! refreshed once when Imgur says it is invalid.
//!
//! Original: `ImageUploaders/Imgur.cs`. Ported from: `$TS destinations/imgur.ts`.

use serde_json::Value;
use sx_http_codec::HttpMethod;
use sx_http_codec::oauth2::{
    OAuth2Info, bearer_headers, check_oauth2, clear_needs_reauth, is_token_expired, mark_needs_reauth,
    needs_reauth, parse_token_response,
};

use crate::destinations::api_keys::ApiKeys;
use crate::destinations::common::{
    flag, flag_or_on, non_empty, now_i64, oauth2_of, save_oauth2, setting, try_parse_json,
};
use crate::destinations::{Env, Uploaded};
use crate::file_types::is_video_file_name;
use crate::request::{Cancelled, FileOptions, RequestOptions, Requester, with_query};
use crate::types::{ConfigSource, UploadResult};

/// The settings member of the account.
const MEMBER: &str = "ImgurOAuth2Info";
/// Original: `TokenURL`.
const TOKEN_URL: &str = "https://api.imgur.com/oauth2/token";
/// Original: `AuthorizeURL`.
pub const AUTHORIZE_URL: &str = "https://api.imgur.com/oauth2/authorize";

/// Original: `ImgurThumbnailType`: the size letter appended to the image id.
fn thumbnail_suffix(kind: &str) -> &'static str {
    // One letter per thumbnail size
    match kind {
        "Small_Square" => "s",
        "Big_Square" => "b",
        "Small_Thumbnail" => "t",
        "Medium_Thumbnail" => "m",
        "Large_Thumbnail" => "l",
        "Huge_Thumbnail" => "h",
        _ => "",
    }
}

/// Original: `GetAuthorizationURLAsync`: the PIN page.
pub fn authorization_url(client_id: &str) -> String {
    with_query(
        AUTHORIZE_URL,
        &[("client_id", client_id), ("response_type", "pin")],
        false,
    )
}

/// The account with the application's registration filled in where the settings have none.
fn with_client(mut info: OAuth2Info, keys: &ApiKeys) -> OAuth2Info {
    // The registration of the build stands in for a blank client id and secret
    if info.client_id.is_empty() {
        info.client_id = keys.imgur_client_id.clone();
    }
    // Same fallback for the secret
    if info.client_secret.is_empty() {
        info.client_secret = keys.imgur_client_secret.clone();
    }
    info
}

/// Imgur's token requests are multipart forms, not url-encoded.
fn request_token(
    requester: &Requester<'_>,
    args: &[(&str, &str)],
    now_ms: i64,
) -> Result<Option<sx_http_codec::oauth2::OAuth2Token>, Cancelled> {
    let response = requester.send_multipart(TOKEN_URL, args, &[], HttpMethod::Post)?;
    // An empty or failed answer has no token
    Ok(response
        .filter(|text| !text.is_empty())
        .and_then(|text| parse_token_response(&text, now_ms)))
}

/// Original: `GetAccessTokenAsync`: the PIN from the Imgur page for tokens.
pub fn exchange_pin(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    pin: &str,
    now_ms: i64,
) -> Result<Option<OAuth2Info>, Cancelled> {
    let args = [
        ("client_id", info.client_id.as_str()),
        ("client_secret", info.client_secret.as_str()),
        ("grant_type", "pin"),
        ("pin", pin),
    ];
    Ok(request_token(requester, &args, now_ms)?.map(|token| OAuth2Info {
        token: Some(token),
        ..info.clone()
    }))
}

/// Original: `RefreshAccessTokenAsync` (the new token replaces the old one entirely, as the original assigns it).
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
        ("refresh_token", refresh),
        ("client_id", info.client_id.as_str()),
        ("client_secret", info.client_secret.as_str()),
        ("grant_type", "refresh_token"),
    ];
    Ok(request_token(requester, &args, now_ms)?.map(|token| OAuth2Info {
        token: Some(token),
        ..info.clone()
    }))
}

/// Original: `ParseError`: the error is a string or an object with a message; with the request it came from.
fn parse_error(response: &Value) -> Option<(String, String)> {
    let data = response.get("data").filter(|d| d.is_object())?;
    // The error is plain text or an object with a message
    let error = match data.get("error") {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        None => String::new(),
    };
    let request = data
        .get("request")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    Some((error, request))
}

/// Whether the answer's own envelope reports success (`success` true and `status` 200).
fn succeeded(response: &Value) -> bool {
    response.get("success").and_then(Value::as_bool) == Some(true)
        && response.get("status").and_then(Value::as_i64) == Some(200)
}

/// Original: `GetAlbumsAsync`: up to `max_page` pages of `per_page`.
pub fn get_albums(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    max_page: u32,
    per_page: usize,
) -> Result<Option<Vec<Value>>, Cancelled> {
    let mut albums: Vec<Value> = Vec::new();
    // Page by page until a short page
    for page in 0..max_page {
        let options = RequestOptions {
            args: vec![
                ("page".into(), page.to_string()),
                ("perPage".into(), per_page.to_string()),
            ],
            headers: bearer_headers(info),
            ..RequestOptions::default()
        };
        let text = requester.send_text(
            HttpMethod::Get,
            "https://api.imgur.com/3/account/me/albums",
            &options,
        )?;
        let response = text.as_deref().and_then(try_parse_json);
        // A failed request or an unreadable body ends the listing
        let Some(response) = response else {
            // The first page failing is a failure; later pages keep what was read
            return Ok(if page == 0 { None } else { Some(albums) });
        };
        // Imgur reports failure in the body even when the HTTP status was fine
        if !succeeded(&response) {
            // An error object explains the failure
            if let Some((error, request)) = parse_error(&response) {
                let status = response.get("status").map_or("null".to_owned(), Value::to_string);
                requester.add_error(&format!("Status: {status}, Request: {request}, Error: {error}"));
            }
            break;
        }
        let batch = response
            .get("data")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let count = batch.len();
        albums.extend(batch);
        // A short page is the last one
        if count < per_page {
            break;
        }
    }
    Ok(Some(albums))
}

/// What the settings say about this upload.
struct Settings {
    user_account: bool,
    direct_link: bool,
    thumbnail_type: String,
    use_gifv: bool,
    album_id: Option<String>,
}

/// Reads the Imgur settings (the schema's defaults apply to a missing key).
fn settings_of(config: &dyn ConfigSource) -> Settings {
    let album =
        flag(config, "ImgurUploadSelectedAlbum").then(|| setting(config, "ImgurSelectedAlbum.id").to_owned());
    Settings {
        user_account: setting(config, "ImgurAccountType") == "User",
        direct_link: flag_or_on(config, "ImgurDirectLink"),
        thumbnail_type: non_empty(config, "ImgurThumbnailType")
            .unwrap_or("Medium_Thumbnail")
            .to_owned(),
        use_gifv: flag_or_on(config, "ImgurUseGIFV"),
        album_id: album,
    }
}

/// Original: `CheckConfig`: anonymous always, an account only when connected.
pub fn check_config(config: &dyn ConfigSource, keys: &ApiKeys) -> bool {
    setting(config, "ImgurAccountType") != "User"
        || check_oauth2(Some(&with_client(oauth2_of(config, MEMBER), keys)))
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let settings = settings_of(env.config);
    let auth = with_client(oauth2_of(env.config, MEMBER), env.keys);
    // The upload may run twice: the second time after refreshing an invalid token
    let result = internal_upload(env, file_name, data, &settings, auth, true)?;
    Ok(result.unwrap_or_else(|| {
        let mut failed = UploadResult::new();
        failed.errors = env.requester.errors();
        failed
    }))
}

/// One attempt; `None` means the attempt stopped before sending and the requester holds why.
fn internal_upload(
    env: &Env<'_>,
    file_name: &str,
    data: &[u8],
    settings: &Settings,
    auth: OAuth2Info,
    refresh_on_error: bool,
) -> Result<Option<UploadResult>, Cancelled> {
    let requester = env.requester;
    let now = now_i64(env);
    let mut info = auth;
    let mut args: Vec<(String, String)> = Vec::new();
    // Only a user account needs a token
    let headers = if settings.user_account {
        // 1. A connected account: a valid token, refreshed when it expired
        if !check_oauth2(Some(&info)) {
            requester.add_error("Imgur login is required.");
            return Ok(None);
        }
        // An expired token is refreshed before the upload
        if is_token_expired(info.token.as_ref(), now) {
            // The token cannot be refreshed
            let Some(refreshed) = refresh_token(requester, &info, now)? else {
                // The account cannot refresh any more: flag it so the settings ask the user to connect again (FS-10-07)
                save_oauth2(env, MEMBER, &mark_needs_reauth(info.clone()));
                // Name the reconnect step when the account was already flagged
                requester.add_error(if needs_reauth(Some(&info)) {
                    "Refreshing the access token failed. Connect the Imgur account again."
                } else {
                    "Refreshing the access token failed."
                });
                // The upload is not attempted without a token
                return Ok(None);
            };
            // A working refresh clears an earlier flag
            info = clear_needs_reauth(refreshed);
            save_oauth2(env, MEMBER, &info);
        }
        // The selected album receives the upload
        if let Some(album) = settings.album_id.as_deref().filter(|a| !a.is_empty()) {
            args.push(("album".into(), album.to_owned()));
        }
        bearer_headers(&info)
    } else {
        // 2. Anonymous: the application's client id
        vec![(
            "Authorization".to_owned(),
            format!("Client-ID {}", info.client_id),
        )]
    };
    requester.set_return_response_on_error(true);
    // Imgur takes videos under another field name
    let form_name = if is_video_file_name(file_name) {
        "video"
    } else {
        "image"
    };
    let options = FileOptions {
        args,
        headers,
        ..FileOptions::default()
    };
    let mut result = requester.send_file(
        "https://api.imgur.com/3/upload",
        data,
        file_name,
        form_name,
        &options,
    )?;
    // The answer: Imgur always answers JSON, also for failures
    let Some(imgur) = result.response.as_deref().and_then(try_parse_json) else {
        // No answer to map
        return Ok(Some(result));
    };
    // A good answer maps the links
    if succeeded(&imgur) {
        let image = imgur.get("data");
        let text = |key: &str| {
            image
                .and_then(|d| d.get(key))
                .and_then(Value::as_str)
                .unwrap_or("")
        };
        // Without a link there is nothing to report
        if !text("link").is_empty() {
            // A direct link is the file itself (or its gifv); otherwise the page of the image
            result.url = Some(if settings.direct_link {
                if settings.use_gifv && !text("gifv").is_empty() {
                    text("gifv").to_owned()
                } else {
                    text("link").trim_end_matches('.').to_owned()
                }
            } else {
                format!("https://imgur.com/{}", text("id"))
            });
            result.thumbnail_url = Some(format!(
                "https://i.imgur.com/{}{}.jpg",
                text("id"),
                thumbnail_suffix(&settings.thumbnail_type)
            ));
            result.deletion_url = Some(format!("https://imgur.com/delete/{}", text("deletehash")));
        }
        // The failure is reported as the upload result
        return Ok(Some(result));
    }
    // Without an error object there is nothing to explain
    let Some((error, _)) = parse_error(&imgur) else {
        // No error object to explain the failure
        return Ok(Some(result));
    };
    // An invalid token is refreshed once and the upload repeated
    if settings.user_account
        && refresh_on_error
        && error.to_lowercase() == "the access token provided is invalid."
    {
        // A good refresh clears any flag and retries the upload once
        if let Some(refreshed) = refresh_token(requester, &info, now)? {
            let cleared = clear_needs_reauth(refreshed);
            save_oauth2(env, MEMBER, &cleared);
            // Repeat with the fresh token, without allowing another refresh
            return internal_upload(env, file_name, data, settings, cleared, false);
        }
        // The one refresh failed: flag the account (FS-10-07); the error below still reports the upload failure
        save_oauth2(env, MEMBER, &mark_needs_reauth(info));
    }
    let status = imgur.get("status").map_or("null".to_owned(), Value::to_string);
    requester.add_error_first(&format!("Imgur upload failed: ({status}) {error}"));
    result.errors = requester.errors();
    Ok(Some(result))
}
