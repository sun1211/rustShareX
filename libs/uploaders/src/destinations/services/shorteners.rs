//! URL shorteners: bit.ly, is.gd, v.gd, TinyURL, turl.ca, YOURLS, qr.net, 2.gp, vurl, Polr, Firebase, Kutt, Zero Width.
//!
//! Original: `URLShorteners/*.cs`. Ported from: `$TS destinations/shorteners.ts`.
//! Every shortener answers with a result whose `url` is the long address and `shortened_url` the short one; an empty
//! input address is returned untouched.

use serde_json::{Value, json};
use sx_http_codec::HttpMethod;
use sx_http_codec::forms::parse_query;
use sx_http_codec::oauth2::{OAuth2Info, OAuth2Token, bearer_headers, check_oauth2};

use crate::destinations::cloud::oauth::CALLBACK_URL;
use crate::destinations::common::{
    combine_url, fix_url_prefix, flag, non_empty, oauth2_of, setting, text_result, try_parse_json,
};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, RequestOptions, Requester, with_query};
use crate::types::UploadResult;

/// The bit.ly API host.
const BITLY_API: &str = "https://api-ssl.bitly.com/";
/// The settings member of the bit.ly account.
const BITLY_MEMBER: &str = "BitlyOAuth2Info";

/// FS-10-01: the owner's own callback page replaces the default only when it is https (a token never travels over http).
pub fn callback_url(custom: &str) -> String {
    // Only a secure page may receive the authorization code
    if custom.to_ascii_lowercase().starts_with("https://") {
        return custom.to_owned();
    }
    CALLBACK_URL.to_owned()
}

/// A result for `url` with the answer's errors; `shortened` is the short address (if any).
fn result_for(env: &Env<'_>, url: &str, response: Option<String>, shortened: Option<String>) -> UploadResult {
    let mut result = text_result(env.requester, response);
    result.url = Some(url.to_owned());
    result.shortened_url = shortened;
    result
}

/// A JSON member of an answer as text.
fn member(response: Option<&str>, name: &str) -> Option<String> {
    response
        .and_then(try_parse_json)
        .and_then(|answer| answer.get(name).and_then(Value::as_str).map(str::to_owned))
}

/// A JSON POST of `body` (headers on top).
fn post_json(
    requester: &Requester<'_>,
    url: &str,
    body: &Value,
    headers: Vec<(String, String)>,
) -> Result<Option<String>, Cancelled> {
    requester.send_text(
        HttpMethod::Post,
        url,
        &RequestOptions {
            body: body.to_string().into_bytes().into(),
            content_type: "application/json".to_owned(),
            headers,
            ..RequestOptions::default()
        },
    )
}

/// A GET with query arguments.
fn get_args(
    requester: &Requester<'_>,
    url: &str,
    args: &[(&str, &str)],
) -> Result<Option<String>, Cancelled> {
    requester.send_text(
        HttpMethod::Get,
        url,
        &RequestOptions {
            args: args
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            ..RequestOptions::default()
        },
    )
}

/// Original: `GetAuthorizationURLAsync` of bit.ly.
pub fn bitly_authorization_url(client_id: &str, callback: &str) -> String {
    with_query(
        "https://bitly.com/oauth/authorize",
        &[("client_id", client_id), ("redirect_uri", callback)],
        false,
    )
}

/// Original: `GetAccessTokenAsync`: the answer is a query string with the token (no expiry, no refresh).
pub fn bitly_access_token(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    code: &str,
    callback: &str,
) -> Result<Option<OAuth2Info>, Cancelled> {
    let answer = requester.send_url_encoded(
        HttpMethod::Post,
        &format!("{BITLY_API}oauth/access_token"),
        &[
            ("client_id", info.client_id.as_str()),
            ("client_secret", info.client_secret.as_str()),
            ("code", code),
            ("redirect_uri", callback),
        ],
        &[],
    )?;
    let token = parse_query(answer.as_deref().unwrap_or(""))
        .unwrap_or_default()
        .into_iter()
        .find(|(name, _)| name == "access_token")
        .map(|(_, value)| value)
        .unwrap_or_default();
    // No token in the answer: the code was refused
    if token.is_empty() {
        return Ok(None);
    }
    Ok(Some(OAuth2Info {
        token: Some(OAuth2Token {
            access_token: token,
            refresh_token: None,
            expires_in: 0,
            token_type: None,
            scope: None,
            expire_date: None,
        }),
        ..info.clone()
    }))
}

/// bit.ly: POST of the long address with the account's bearer token.
pub fn bitly(env: &Env<'_>, url: &str) -> Uploaded {
    // An empty address has nothing to shorten
    if url.is_empty() {
        return Ok(result_for(env, url, None, None));
    }
    let info = oauth2_of(env.config, BITLY_MEMBER);
    let domain = non_empty(env.config, "BitlyDomain").unwrap_or("bit.ly");
    let body = json!({ "long_url": url, "domain": domain });
    let response = post_json(
        env.requester,
        &format!("{BITLY_API}v4/shorten"),
        &body,
        bearer_headers(&info),
    )?;
    let link = member(response.as_deref(), "link").filter(|l| !l.is_empty());
    Ok(result_for(env, url, response, link))
}

/// is.gd / v.gd: the `simple` format answers the short address as text.
fn gd(env: &Env<'_>, url: &str, api: &str) -> Uploaded {
    // An empty address has nothing to shorten
    if url.is_empty() {
        return Ok(result_for(env, url, None, None));
    }
    let response = get_args(env.requester, api, &[("format", "simple"), ("url", url)])?;
    // An answer that starts with "Error:" is the service refusing
    let short = response
        .clone()
        .filter(|text| !text.to_ascii_lowercase().starts_with("error:"));
    Ok(result_for(env, url, response, short))
}

/// is.gd over `api` (a test passes a local address).
pub fn isgd_with(env: &Env<'_>, url: &str, api: &str) -> Uploaded {
    gd(env, url, api)
}

/// is.gd (the https form; the original used http).
pub fn isgd(env: &Env<'_>, url: &str) -> Uploaded {
    gd(env, url, "https://is.gd/create.php")
}

/// v.gd (the same API as is.gd).
pub fn vgd(env: &Env<'_>, url: &str) -> Uploaded {
    gd(env, url, "https://v.gd/create.php")
}

/// TinyURL: the whole answer is the short address.
pub fn tinyurl(env: &Env<'_>, url: &str) -> Uploaded {
    // An empty address has nothing to shorten
    if url.is_empty() {
        return Ok(result_for(env, url, None, None));
    }
    let response = get_args(
        env.requester,
        "https://tinyurl.com/api-create.php",
        &[("url", url)],
    )?;
    Ok(result_for(env, url, response.clone(), response))
}

/// turl.ca: `SUCCESS:<code>` or `ERROR:<text>`.
pub fn turl(env: &Env<'_>, url: &str) -> Uploaded {
    // An empty address has nothing to shorten
    if url.is_empty() {
        return Ok(result_for(env, url, None, None));
    }
    let response = get_args(env.requester, "http://turl.ca/api.php", &[("url", url)])?;
    let mut short = None;
    // The answer's prefix says which of the two it is
    if let Some(text) = response.as_deref() {
        if let Some(code) = text.strip_prefix("SUCCESS:") {
            short = Some(format!("http://turl.ca/{code}"));
        } else if let Some(error) = text.strip_prefix("ERROR:") {
            // The service's own message becomes the error
            env.requester.add_error(error);
        }
    }
    Ok(result_for(env, url, response, short))
}

/// YOURLS: a multipart POST with the signature, or the user name and password.
pub fn yourls(env: &Env<'_>, url: &str) -> Uploaded {
    // An empty address has nothing to shorten
    if url.is_empty() {
        return Ok(result_for(env, url, None, None));
    }
    let signature = setting(env.config, "YourlsSignature");
    let user = setting(env.config, "YourlsUsername");
    let password = setting(env.config, "YourlsPassword");
    let mut args: Vec<(&str, &str)> = Vec::new();
    // A signature wins over a login
    if !signature.is_empty() {
        args.push(("signature", signature));
    } else if !user.is_empty() && !password.is_empty() {
        args.push(("username", user));
        args.push(("password", password));
    } else {
        // Without credentials nothing is sent
        env.requester
            .add_error("The signature or username/password is missing.");
        // Nothing is sent without credentials
        return Ok(result_for(env, url, None, None));
    }
    args.extend([("action", "shorturl"), ("url", url), ("format", "simple")]);
    let response =
        env.requester
            .send_multipart(setting(env.config, "YourlsAPIURL"), &args, &[], HttpMethod::Post)?;
    Ok(result_for(env, url, response.clone(), response))
}

/// qr.net and 2.gp share an API: JSON with the short address in `url`.
fn qr_style(env: &Env<'_>, url: &str, api: &str) -> Uploaded {
    // An empty address has nothing to shorten
    if url.is_empty() {
        return Ok(result_for(env, url, None, None));
    }
    let response = get_args(env.requester, api, &[("longurl", url)])?;
    let short = member(response.as_deref(), "url");
    Ok(result_for(env, url, response, short))
}

/// qr.net over `api` (a test passes a local address).
pub fn qr_net_with(env: &Env<'_>, url: &str, api: &str) -> Uploaded {
    qr_style(env, url, api)
}

/// qr.net.
pub fn qr_net(env: &Env<'_>, url: &str) -> Uploaded {
    qr_style(env, url, "http://qr.net/api/short")
}

/// 2.gp.
pub fn two_gp(env: &Env<'_>, url: &str) -> Uploaded {
    qr_style(env, url, "http://2.gp/api/short")
}

/// vurl.com: the text "Invalid URL" is a refusal.
pub fn vurl(env: &Env<'_>, url: &str) -> Uploaded {
    // An empty address has nothing to shorten
    if url.is_empty() {
        return Ok(result_for(env, url, None, None));
    }
    let response = get_args(env.requester, "http://vurl.com/api.php", &[("url", url)])?;
    let short = response
        .clone()
        .filter(|text| !text.is_empty() && text != "Invalid URL");
    Ok(result_for(env, url, response, short))
}

/// Polr: the key goes by `apikey` in API v1 and `key` in v2; secret links exist only in v2.
pub fn polr(env: &Env<'_>, url: &str) -> Uploaded {
    // An empty address has nothing to shorten
    if url.is_empty() {
        return Ok(result_for(env, url, None, None));
    }
    let key = setting(env.config, "PolrAPIKey");
    let v1 = flag(env.config, "PolrUseAPIv1");
    let mut args: Vec<(&str, &str)> = Vec::new();
    // The key's name depends on the API version
    if !key.is_empty() {
        args.push((if v1 { "apikey" } else { "key" }, key));
    }
    // API v1 needs the action
    if v1 {
        args.push(("action", "shorten"));
    }
    args.push(("url", url));
    // Only API v2 knows secret links
    if flag(env.config, "PolrIsSecret") && !v1 {
        args.push(("is_secret", "true"));
    }
    let host = fix_url_prefix(setting(env.config, "PolrAPIHostname"));
    let response = get_args(env.requester, &host, &args)?;
    // Any non-empty answer is the short address
    let short = response.clone().filter(|text| !text.is_empty());
    Ok(result_for(env, url, response, short))
}

/// Firebase Dynamic Links (shut down by Google; kept so existing configurations load).
pub fn firebase(env: &Env<'_>, url: &str) -> Uploaded {
    // An empty address has nothing to shorten
    if url.is_empty() {
        return Ok(result_for(env, url, None, None));
    }
    let configured = setting(env.config, "FirebaseDynamicLinkDomain");
    // The domain is sent without its scheme
    let domain = ["https://", "http://", "ftps://", "ftp://", "file://", "//"]
        .iter()
        .find(|prefix| configured.to_ascii_lowercase().starts_with(**prefix))
        .map_or(configured, |prefix| &configured[prefix.len()..]);
    let mut body = json!({ "dynamicLinkInfo": { "dynamicLinkDomain": domain, "link": url } });
    // The SHORT suffix is optional
    if flag(env.config, "FirebaseIsShort") {
        body["suffix"] = json!({ "option": "SHORT" });
    }
    let key = setting(env.config, "FirebaseWebAPIKey");
    let endpoint = with_query(
        "https://firebasedynamiclinks.googleapis.com/v1/shortLinks",
        &[("key", key), ("fields", "shortLink")],
        false,
    );
    let response = post_json(env.requester, &endpoint, &body, Vec::new())?;
    let short = member(response.as_deref(), "shortLink");
    Ok(result_for(env, url, response, short))
}

/// Kutt: POST to the host's v2 API with the API key header.
pub fn kutt(env: &Env<'_>, url: &str) -> Uploaded {
    // An empty address has nothing to shorten
    if url.is_empty() {
        return Ok(result_for(env, url, None, None));
    }
    let host = non_empty(env.config, "KuttSettings.Host")
        .map_or_else(|| "https://kutt.it".to_owned(), fix_url_prefix);
    let mut body = json!({ "target": url, "reuse": flag(env.config, "KuttSettings.Reuse") });
    // The password and the domain are sent only when set
    if let Some(password) = non_empty(env.config, "KuttSettings.Password") {
        body["password"] = json!(password);
    }
    // The custom domain is only sent when set
    if let Some(domain) = non_empty(env.config, "KuttSettings.Domain") {
        body["domain"] = json!(domain);
    }
    let headers = vec![(
        "X-API-KEY".to_owned(),
        setting(env.config, "KuttSettings.APIKey").to_owned(),
    )];
    let response = post_json(
        env.requester,
        &combine_url(&host, "/api/v2/links"),
        &body,
        headers,
    )?;
    let short = member(response.as_deref(), "link");
    Ok(result_for(env, url, response, short))
}

/// Zero Width Shortener: the answer carries the whole address or just the short code of the default host.
pub fn zero_width(env: &Env<'_>, url: &str) -> Uploaded {
    // An empty address has nothing to shorten
    if url.is_empty() {
        return Ok(result_for(env, url, None, None));
    }
    let api = non_empty(env.config, "ZeroWidthShortenerURL").unwrap_or("https://api.zws.im");
    let mut headers = Vec::new();
    // The token is optional
    if let Some(token) = non_empty(env.config, "ZeroWidthShortenerToken") {
        headers.push(("Authorization".to_owned(), format!("Bearer {token}")));
    }
    let response = post_json(env.requester, api, &json!({ "url": url }), headers)?;
    let short = response.as_deref().and_then(try_parse_json).map(|answer| {
        let text = |name: &str| answer.get(name).and_then(Value::as_str).unwrap_or("").to_owned();
        let full = [text("url"), text("URL")].into_iter().find(|t| !t.is_empty());
        // A full address wins over the short code
        full.unwrap_or_else(|| combine_url("https://zws.im", &text("short")))
    });
    Ok(result_for(env, url, response, short))
}

/// Whether the YOURLS settings are complete.
pub fn yourls_check(config: &dyn crate::types::ConfigSource) -> bool {
    !setting(config, "YourlsAPIURL").is_empty()
        && (!setting(config, "YourlsSignature").is_empty()
            || (!setting(config, "YourlsUsername").is_empty()
                && !setting(config, "YourlsPassword").is_empty()))
}

/// Whether the bit.ly account is connected.
pub fn bitly_check(config: &dyn crate::types::ConfigSource) -> bool {
    check_oauth2(Some(&oauth2_of(config, BITLY_MEMBER)))
}

/// Whether the Polr settings are complete: the host and the key.
pub fn polr_check(config: &dyn crate::types::ConfigSource) -> bool {
    !setting(config, "PolrAPIHostname").is_empty() && !setting(config, "PolrAPIKey").is_empty()
}

/// Whether Kutt has an API key.
pub fn kutt_check(config: &dyn crate::types::ConfigSource) -> bool {
    !setting(config, "KuttSettings.APIKey").is_empty()
}
