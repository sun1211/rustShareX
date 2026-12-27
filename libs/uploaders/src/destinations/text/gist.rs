//! GitHub Gist: paste-code OAuth with the `gist` scope, then one POST to the gists API.
//!
//! Original: `TextUploaders/GitHubGist.cs`. Ported from: `$TS destinations/gist.ts`.

use serde_json::{Value, json};
use sx_http_codec::HttpMethod;
use sx_http_codec::oauth2::{OAuth2Info, check_oauth2, parse_token_response};

use super::pastebin::empty_result;
use crate::destinations::common::{
    combine_url, flag, non_empty, oauth2_of, text_result, try_parse_json, upload_text,
};
use crate::destinations::image::flickr::CALLBACK;
use crate::destinations::{Env, Uploaded};
use crate::request::{CONTENT_TYPE_JSON, Cancelled, RequestOptions, Requester, with_query};
use crate::types::ConfigSource;

/// Original: `APIURL`.
const API_URL: &str = "https://github.com";
/// The REST API host.
const REST_URL: &str = "https://api.github.com";
/// The settings member of the account.
const MEMBER: &str = "GistOAuth2Info";

/// Original: `CheckConfig`: a connected account.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    check_oauth2(Some(&oauth2_of(config, MEMBER)))
}

/// Original: `GetAuthorizationURL`.
pub fn authorization_url(client_id: &str) -> String {
    // The query is written the way the original's requester writes it (lower-case hex)
    with_query(
        &format!("{API_URL}/login/oauth/authorize"),
        &[
            ("client_id", client_id),
            ("redirect_uri", CALLBACK),
            ("scope", "gist"),
        ],
        false,
    )
}

/// Original: `GetAccessTokenAsync`: the code from the callback page for a token (GitHub answers JSON when asked to).
pub fn access_token(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    code: &str,
    now_ms: i64,
) -> Result<Option<OAuth2Info>, Cancelled> {
    let response = requester.send_multipart(
        &format!("{API_URL}/login/oauth/access_token"),
        &[
            ("client_id", info.client_id.as_str()),
            ("client_secret", info.client_secret.as_str()),
            ("code", code),
        ],
        &[("Accept", "application/json")],
        HttpMethod::Post,
    )?;
    // A failed request or an empty answer has no token
    Ok(response
        .filter(|text| !text.is_empty())
        .and_then(|text| parse_token_response(&text, now_ms))
        .map(|token| OAuth2Info {
            token: Some(token),
            ..info.clone()
        }))
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let text = upload_text(data);
    // A gist needs content and a file name
    if text.is_empty() || file_name.is_empty() {
        return Ok(empty_result(env));
    }
    let info = oauth2_of(env.config, MEMBER);
    // A custom API address serves GitHub Enterprise
    let url = combine_url(
        non_empty(env.config, "GistCustomURL").unwrap_or(REST_URL),
        "gists",
    );
    let body = json!({
        "description": "",
        "public": flag(env.config, "GistPublishPublic"),
        "files": { file_name: { "content": text } },
    });
    let token = info.token.as_ref().map(|t| t.access_token.as_str()).unwrap_or("");
    let options = RequestOptions {
        body: body.to_string().into_bytes().into(),
        content_type: CONTENT_TYPE_JSON.to_owned(),
        headers: vec![("Authorization".to_owned(), format!("token {token}"))],
        ..RequestOptions::default()
    };
    let response = env.requester.send_text(HttpMethod::Post, &url, &options)?;
    let mut result = text_result(env.requester, response.clone());
    // A parsed answer holds the page and the raw file
    if let Some(gist) = response.as_deref().and_then(try_parse_json) {
        let text_at = |pointer: &str| gist.pointer(pointer).and_then(Value::as_str).map(str::to_owned);
        // The raw option takes the first file's raw address, otherwise the page
        result.url = if flag(env.config, "GistRawURL") {
            gist.get("files")
                .and_then(Value::as_object)
                .and_then(|f| f.values().next())
                .and_then(|f| f.get("raw_url"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        } else {
            text_at("/html_url")
        };
    }
    Ok(result)
}
