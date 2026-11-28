//! OAuth 2 requests the cloud providers share: the code exchange, the refresh and "use the account, refreshed when its token ran out".
//!
//! Original: the `IOAuth2` implementations of each uploader. Ported from: `$TS packages/core/src/features/oauth/oauth2.ts`.

use sx_http_codec::oauth2::{
    Authorization, OAuth2Info, OAuth2Token, REFRESH_FAILED_TEXT, check_oauth2, ensure_authorized,
    parse_token_response,
};

use crate::destinations::Env;
use crate::destinations::common::{now_i64, save_oauth2};
use crate::request::{Cancelled, Requester};

/// Original: `OAuthListener` callback page the providers redirect to.
pub const CALLBACK_URL: &str = "https://getsharex.com/callback/";

/// A refresh function: the account in, the refreshed account out (`None` when it failed).
pub type Refresh<'a> = &'a dyn Fn(&OAuth2Info) -> Result<Option<OAuth2Info>, Cancelled>;

/// A form value in `base` replaced by the provider's own, or appended.
fn merged<'a>(mut base: Vec<(&'a str, &'a str)>, extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    // The provider's argument wins over a default of the same name
    for (key, value) in extra {
        // Replace in place, otherwise append
        match base.iter_mut().find(|(name, _)| name == key) {
            Some(slot) => slot.1 = value,
            None => base.push((key, value)),
        }
    }
    base
}

/// A token request: the new token, or `None` (the requester holds the error text).
pub fn request_token(
    requester: &Requester<'_>,
    token_url: &str,
    args: &[(&str, &str)],
    now_ms: i64,
) -> Result<Option<OAuth2Token>, Cancelled> {
    let answer = requester.send_url_encoded(sx_http_codec::HttpMethod::Post, token_url, args, &[])?;
    // A failed request or an empty answer has no token
    Ok(answer
        .filter(|text| !text.is_empty())
        .and_then(|text| parse_token_response(&text, now_ms)))
}

/// Original: `GetAccessToken(code)`: `extra` carries the provider's own arguments (`redirect_uri`, `code_verifier`).
pub fn exchange_code(
    requester: &Requester<'_>,
    token_url: &str,
    info: &OAuth2Info,
    code: &str,
    extra: &[(&str, &str)],
    now_ms: i64,
) -> Result<Option<OAuth2Info>, Cancelled> {
    let base = vec![
        ("code", code),
        ("client_id", info.client_id.as_str()),
        ("client_secret", info.client_secret.as_str()),
        ("grant_type", "authorization_code"),
    ];
    let token = request_token(requester, token_url, &merged(base, extra), now_ms)?;
    Ok(token.map(|token| OAuth2Info {
        token: Some(token),
        ..info.clone()
    }))
}

/// Original: `RefreshAccessToken`: the refresh token stays when the answer carries none (Google never returns it again).
pub fn refresh_access_token(
    requester: &Requester<'_>,
    token_url: &str,
    info: &OAuth2Info,
    extra: &[(&str, &str)],
    now_ms: i64,
) -> Result<Option<OAuth2Info>, Cancelled> {
    let refresh = info
        .token
        .as_ref()
        .and_then(|t| t.refresh_token.as_deref())
        .unwrap_or("");
    // Without credentials and a refresh token there is nothing to renew
    if !check_oauth2(Some(info)) || refresh.is_empty() {
        return Ok(None);
    }
    let base = vec![
        ("refresh_token", refresh),
        ("client_id", info.client_id.as_str()),
        ("client_secret", info.client_secret.as_str()),
        ("grant_type", "refresh_token"),
    ];
    // A failed refresh leaves the account as it was
    let Some(mut token) = request_token(requester, token_url, &merged(base, extra), now_ms)? else {
        // A failed refresh leaves the account as it was
        return Ok(None);
    };
    // The old refresh token is kept when the answer has none
    if token.refresh_token.is_none() {
        token.refresh_token = Some(refresh.to_owned());
    }
    Ok(Some(OAuth2Info {
        token: Some(token),
        ..info.clone()
    }))
}

/// Original: `CheckAuthorization`: a connected account whose token expired is refreshed (and saved under `member`) first.
/// `None` means the account is unusable and the requester holds the original's error text.
pub fn use_account(
    env: &Env<'_>,
    member: &str,
    info: &OAuth2Info,
    service: Option<&str>,
    refresh: Refresh<'_>,
) -> Result<Option<OAuth2Info>, Cancelled> {
    let account = authorized(env.requester, info, now_i64(env), service, refresh)?;
    // Only a refreshed account differs from the saved one
    if let Some(refreshed) = account.as_ref().filter(|a| *a != info) {
        save_oauth2(env, member, refreshed);
    }
    Ok(account)
}

/// The account of [`use_account`] without saving (the folder pickers).
pub fn authorized(
    requester: &Requester<'_>,
    info: &OAuth2Info,
    now_ms: i64,
    service: Option<&str>,
    refresh: Refresh<'_>,
) -> Result<Option<OAuth2Info>, Cancelled> {
    // One arm per state of the account
    match ensure_authorized(Some(info), now_ms, service) {
        // A valid token is used as it is
        Authorization::Ready => Ok(Some(info.clone())),
        // Not connected: the original's text names the service
        Authorization::LoginRequired(text) => {
            requester.add_error(&text);
            Ok(None)
        }
        // An expired token is renewed first
        Authorization::NeedsRefresh => {
            let refreshed = refresh(info)?;
            // The refresh failed: the user has to connect again
            if refreshed.is_none() {
                requester.add_error(REFRESH_FAILED_TEXT);
            }
            Ok(refreshed)
        }
    }
}
