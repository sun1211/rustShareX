//! Flickr: OAuth 1.0a with the signature sent as form fields of the upload.
//!
//! Original: `ImageUploaders/FlickrUploader.cs`. Ported from: `$TS destinations/oauth1-hosts.ts` (Flickr).

use serde_json::Value;
use sx_http_codec::HttpMethod;
use sx_http_codec::forms::parse_query;
use sx_http_codec::oauth1_flow::{
    OAuth1Info, check_access_token_ready, check_oauth1, read_access_token, read_request_token,
    signed_oauth1_url,
};

use crate::destinations::common::{flag_or_on, non_empty, now_i64, oauth1_of, random_bytes, try_parse_json};
use crate::destinations::xml::xml_text;
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, FileOptions, RequestOptions};
use crate::types::ConfigSource;

/// The settings member of the account.
const MEMBER: &str = "FlickrOAuthInfo";
/// Original: `Links.Callback`: the page the user copies the verifier from.
pub const CALLBACK: &str = "https://getsharex.com/callback/";

/// Original: `CheckConfig`: a connected account.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    check_oauth1(Some(&oauth1_of(config, MEMBER)))
}

/// The signed query of a request as `(url, args)`: the signature fields come back as a list.
fn signed(
    env: &Env<'_>,
    url: &str,
    args: &[(&str, &str)],
    method: &str,
    info: &OAuth1Info,
) -> Option<(String, Vec<(String, String)>)> {
    let query = signed_oauth1_url(
        url,
        args,
        method,
        info,
        &random_bytes(env.random, 24),
        now_i64(env),
    )
    .ok()?;
    // The signer returns `url?params`
    let (base, params) = query.split_once('?')?;
    Some((base.to_owned(), parse_query(params).ok()?))
}

/// Original: `GetAuthorizationURLAsync`: the request token step, then the authorize page with write permission.
pub fn authorization_url(
    env: &Env<'_>,
    info: &OAuth1Info,
) -> Result<Option<(String, OAuth1Info)>, Cancelled> {
    let request_url = "https://www.flickr.com/services/oauth/request_token";
    // Without consumer credentials nothing can be signed
    let Ok(query) = signed_oauth1_url(
        request_url,
        &[("oauth_callback", CALLBACK)],
        "GET",
        info,
        &random_bytes(env.random, 24),
        now_i64(env),
    ) else {
        // No consumer credentials: nothing to sign, so no request token
        return Ok(None);
    };
    let answer = env
        .requester
        .send_text(HttpMethod::Get, &query, &RequestOptions::default())?;
    Ok(answer
        .and_then(|text| {
            read_request_token(
                &text,
                "https://www.flickr.com/services/oauth/authorize",
                info,
                None,
            )
        })
        .map(|(url, updated)| (format!("{url}&perms=write"), updated)))
}

/// Original: `GetAccessTokenAsync(verificationCode)`.
pub fn access_token(
    env: &Env<'_>,
    info: &OAuth1Info,
    verifier: &str,
) -> Result<Option<OAuth1Info>, Cancelled> {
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
        "https://www.flickr.com/services/oauth/access_token",
        &[],
        "GET",
        &with_verifier,
        &random_bytes(env.random, 24),
        now_i64(env),
    ) else {
        // The login stays incomplete
        return Ok(None);
    };
    let answer = env
        .requester
        .send_text(HttpMethod::Get, &query, &RequestOptions::default())?;
    Ok(answer.and_then(|text| read_access_token(&text, &with_verifier)))
}

/// Original: `ParseResponse`: `ok` gives the element, `fail` adds Flickr's message.
fn parse_flickr(env: &Env<'_>, response: &str, field: &str) -> Option<String> {
    let status = xml_text(response, "/rsp/@stat");
    // A good answer has the requested element
    if status.as_deref() == Some("ok") {
        return xml_text(response, &format!("/rsp/{field}"));
    }
    // A failed call carries its message
    if status.as_deref() == Some("fail") {
        env.requester
            .add_error(&xml_text(response, "/rsp/err/@msg").unwrap_or_default());
    }
    None
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let info = oauth1_of(env.config, MEMBER);
    let url = "https://up.flickr.com/services/upload/";
    let optional = [
        ("title", "Title"),
        ("description", "Description"),
        ("tags", "Tags"),
        ("is_public", "IsPublic"),
        ("is_friend", "IsFriend"),
        ("is_family", "IsFamily"),
        ("safety_level", "SafetyLevel"),
        ("content_type", "ContentType"),
        ("hidden", "Hidden"),
    ];
    let mut args: Vec<(&str, &str)> = Vec::new();
    // Only the options that are set go into the form
    for (name, key) in optional {
        // An unset option stays out of the signed form
        if let Some(value) = non_empty(env.config, &format!("FlickrSettings.{key}")) {
            args.push((name, value));
        }
    }
    // Without consumer credentials the upload cannot be signed
    let Some((base, fields)) = signed(env, url, &args, "POST", &info) else {
        // Unsigned means no consumer credentials
        let mut failed = crate::types::UploadResult::new();
        env.requester.add_error("Flickr login is required.");
        failed.errors = env.requester.errors();
        // Report the login problem instead of sending an unsigned upload
        return Ok(failed);
    };
    // The OAuth parameters (with the signature) travel as form fields of the upload
    let options = FileOptions {
        args: fields,
        ..FileOptions::default()
    };
    let mut result = env
        .requester
        .send_file(&base, data, file_name, "photo", &options)?;
    // Only a successful upload has a photo id
    if result.is_success {
        let photo_id = parse_flickr(env, result.response.as_deref().unwrap_or(""), "photoid");
        // Only a parsed photo id can be asked for its sizes
        if let Some(photo_id) = photo_id {
            // The query asks for the sizes; the largest is the last
            let rest = [
                ("nojsoncallback", "1"),
                ("format", "json"),
                ("method", "flickr.photos.getSizes"),
                ("photo_id", photo_id.as_str()),
            ];
            // A signing failure here only costs the URL; the upload itself succeeded
            if let Ok(query) = signed_oauth1_url(
                "https://api.flickr.com/services/rest",
                &rest,
                "POST",
                &info,
                &random_bytes(env.random, 24),
                now_i64(env),
            ) {
                let text = env
                    .requester
                    .send_text(HttpMethod::Get, &query, &RequestOptions::default())?;
                let sizes = text.as_deref().and_then(try_parse_json);
                let last = sizes
                    .as_ref()
                    .and_then(|s| s.pointer("/sizes/size"))
                    .and_then(Value::as_array)
                    .and_then(|l| l.last());
                // The last size is the largest
                if let Some(photo) = last {
                    let key = if flag_or_on(env.config, "FlickrSettings.DirectLink") {
                        "source"
                    } else {
                        "url"
                    };
                    result.url = photo.get(key).and_then(Value::as_str).map(str::to_owned);
                }
            }
        }
        result.errors = env.requester.errors();
    }
    Ok(result)
}
