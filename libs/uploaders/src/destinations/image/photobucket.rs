//! Photobucket: OAuth 1.0a with POST-signed tokens and an account sub-domain.
//!
//! Original: `ImageUploaders/Photobucket.cs`. Ported from: `$TS destinations/oauth1-hosts.ts` (Photobucket).

use sx_http_codec::HttpMethod;
use sx_http_codec::forms::parse_query;
use sx_http_codec::oauth1_flow::{
    OAuth1Info, check_access_token_ready, check_oauth1, read_access_token, read_request_token,
    signed_oauth1_url,
};

use crate::destinations::common::{non_empty, now_i64, number, oauth1_of, random_bytes, setting};
use crate::destinations::xml::xml_text;
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, FileOptions, RequestOptions};
use crate::types::ConfigSource;

/// Original: `URLRequestToken`.
const REQUEST: &str = "http://api.photobucket.com/login/request";
/// Original: `URLAuthorize`.
const AUTHORIZE: &str = "http://photobucket.com/apilogin/login";
/// Original: `URLAccessToken`.
const ACCESS: &str = "http://api.photobucket.com/login/access";
/// The API host the account's sub-domain replaces.
const API_HOST: &str = "api.photobucket.com";

/// The account facts the access step reports.
pub struct Account {
    /// Original: `PhotobucketAccountInfo.Subdomain`.
    pub subdomain: String,
}

/// What the access step returns: the connected account, its sub-domain and the user name (the first album).
pub struct Access {
    /// The account with the user token.
    pub info: OAuth1Info,
    /// The sub-domain of the account's API host.
    pub subdomain: String,
    /// Original: `AlbumID` = the `username` of the answer.
    pub album_id: Option<String>,
}

/// Original: `CheckConfig`: a sub-domain and a connected account.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    non_empty(config, "PhotobucketAccountInfo.Subdomain").is_some()
        && check_oauth1(Some(&oauth1_of(config, "PhotobucketOAuthInfo")))
}

/// Original: `GetAuthorizationURLAsync`: a POST-signed request token.
pub fn authorization_url(
    env: &Env<'_>,
    info: &OAuth1Info,
) -> Result<Option<(String, OAuth1Info)>, Cancelled> {
    // Without consumer credentials nothing can be signed
    let Ok(query) = signed_oauth1_url(
        REQUEST,
        &[],
        "POST",
        info,
        &random_bytes(env.random, 24),
        now_i64(env),
    ) else {
        // Nothing to sign without consumer credentials
        return Ok(None);
    };
    let answer = env
        .requester
        .send_text(HttpMethod::Post, &query, &RequestOptions::default())?;
    Ok(answer.and_then(|text| read_request_token(&text, AUTHORIZE, info, None)))
}

/// Original: `GetAccessTokenAsync`: the answer also names the account's sub-domain and user name.
pub fn access_token(env: &Env<'_>, info: &OAuth1Info, verifier: &str) -> Result<Option<Access>, Cancelled> {
    // The first step must have run
    if check_access_token_ready(info).is_err() {
        return Ok(None);
    }
    let with_verifier = OAuth1Info {
        auth_verifier: verifier.to_owned(),
        ..info.clone()
    };
    // Without consumer credentials the access request cannot be signed
    let Ok(query) = signed_oauth1_url(
        ACCESS,
        &[],
        "POST",
        &with_verifier,
        &random_bytes(env.random, 24),
        now_i64(env),
    ) else {
        // The login stays incomplete
        return Ok(None);
    };
    let answer = env
        .requester
        .send_text(HttpMethod::Post, &query, &RequestOptions::default())?;
    // The service gave no answer to read
    let Some(text) = answer else {
        // No answer, no account
        return Ok(None);
    };
    let fields = parse_query(&text).unwrap_or_default();
    let get = |key: &str| fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    let connected = read_access_token(&text, &with_verifier);
    // Without the token or the sub-domain the login is incomplete
    Ok(match (connected, get("subdomain").filter(|s| !s.is_empty())) {
        (Some(info), Some(subdomain)) => Some(Access {
            info,
            subdomain,
            album_id: get("username"),
        }),
        _ => None,
    })
}

/// Original: `FixURL`: the API host is replaced by the account's sub-domain.
fn fix_url(url: &str, subdomain: &str) -> String {
    // An account without a sub-domain keeps the API host
    url.replace(API_HOST, if subdomain.is_empty() { API_HOST } else { subdomain })
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let info = oauth1_of(env.config, "PhotobucketOAuthInfo");
    let index = number(env.config, "PhotobucketAccountInfo.ActiveAlbumID", 0);
    let album = setting(env.config, &format!("PhotobucketAccountInfo.AlbumList.{index}"));
    let url = signed_oauth1_url(
        "http://api.photobucket.com/album/!/upload",
        &[("id", album), ("type", "image")],
        "POST",
        &info,
        &random_bytes(env.random, 24),
        now_i64(env),
    );
    // Without consumer credentials the upload cannot be signed
    let Ok(url) = url else {
        // Unsigned means no consumer credentials
        let mut failed = crate::types::UploadResult::new();
        env.requester.add_error("Photobucket login is required.");
        failed.errors = env.requester.errors();
        // Report the login problem instead of sending an unsigned upload
        return Ok(failed);
    };
    let query = fix_url(&url, setting(env.config, "PhotobucketAccountInfo.Subdomain"));
    let mut result =
        env.requester
            .send_file(&query, data, file_name, "uploadfile", &FileOptions::default())?;
    // Only a successful upload has an answer to map
    if result.is_success {
        let body = result.response.clone().unwrap_or_default();
        // The answer names the image and its thumbnail
        if let Some(url) = xml_text(&body, "/response/content/url") {
            result.url = Some(url);
            result.thumbnail_url = xml_text(&body, "/response/content/thumb");
        }
    }
    Ok(result)
}

/// Original: `CreateAlbumAsync`.
pub fn create_album(
    env: &Env<'_>,
    info: &OAuth1Info,
    account: &Account,
    album_id: &str,
    name: &str,
) -> Result<bool, Cancelled> {
    let args = [("id", album_id), ("name", name)];
    // Without consumer credentials the album request cannot be signed
    let Ok(signed) = signed_oauth1_url(
        "http://api.photobucket.com/album/!",
        &args,
        "POST",
        info,
        &random_bytes(env.random, 24),
        now_i64(env),
    ) else {
        // No album can be created unsigned
        return Ok(false);
    };
    let query = fix_url(&signed, &account.subdomain);
    let response = env
        .requester
        .send_multipart(&query, &args, &[], HttpMethod::Post)?;
    Ok(response.is_some_and(|text| xml_text(&text, "/response/status").as_deref() == Some("OK")))
}
