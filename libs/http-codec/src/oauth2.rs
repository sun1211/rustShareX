//! OAuth 2 tokens and the token requests (sans-IO: this module builds requests and reads answers).
//!
//! Original: `OAuth2Info`, `OAuth2Token`, the `IOAuth2` implementations. Ported from:
//! `$TS packages/core/src/features/oauth/{tokens,oauth2}.ts`.

use crate::forms::append_query;
use crate::http::{HttpMethod, HttpRequest};
use crate::time::{format_iso_utc, parse_iso_utc};

/// Original: `Strings.UploaderErrors_Refresh_access_token_failed`.
pub const REFRESH_FAILED_TEXT: &str = "Refreshing the access token failed.";
/// Original: `Strings.UploaderErrors_Login_is_required`.
pub const LOGIN_REQUIRED_TEXT: &str = "Login is required.";

/// A token as the settings keep it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OAuth2Token {
    /// The bearer token.
    pub access_token: String,
    /// Refresh token, when the service gave one.
    pub refresh_token: Option<String>,
    /// Lifetime in seconds.
    pub expires_in: i64,
    /// Token type (`Bearer`).
    pub token_type: Option<String>,
    /// Granted scope.
    pub scope: Option<String>,
    /// ISO UTC expiry; `None` (or `0001-…`) means never fetched.
    pub expire_date: Option<String>,
}

/// An account: client credentials and its token.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OAuth2Info {
    /// Client id.
    pub client_id: String,
    /// Client secret.
    pub client_secret: String,
    /// Current token.
    pub token: Option<OAuth2Token>,
    /// X12: imported with the upstream client ids; the user has to sign in again.
    pub needs_reauth: bool,
}

/// `DateTime.MinValue`, an empty text or no date means "never fetched".
fn is_unset(iso: Option<&str>) -> bool {
    iso.is_none_or(|text| text.is_empty() || text.starts_with("0001-"))
}

/// `OAuth2Token.IsExpired`: no date, an unreadable date, or a date in the past.
pub fn is_token_expired(token: Option<&OAuth2Token>, now_ms: i64) -> bool {
    // A missing token counts as expired
    let Some(token) = token else { return true };
    let date = token.expire_date.as_deref();
    // An unset date counts as expired
    if is_unset(date) {
        return true;
    }
    // An unreadable date counts as expired; otherwise now must be past it
    date.and_then(parse_iso_utc)
        .is_none_or(|expires| now_ms > expires)
}

/// `UpdateExpireDate`: now plus `expires_in` minus a 10 second margin.
pub fn with_expire_date(token: OAuth2Token, now_ms: i64) -> OAuth2Token {
    let expires = now_ms.saturating_add(token.expires_in.saturating_sub(10).saturating_mul(1000));
    OAuth2Token {
        expire_date: Some(format_iso_utc(expires)),
        ..token
    }
}

/// `OAuth2Info.CheckOAuth`: client id, secret and an access token.
pub fn check_oauth2(info: Option<&OAuth2Info>) -> bool {
    info.is_some_and(|i| {
        !i.client_id.is_empty()
            && !i.client_secret.is_empty()
            && i.token.as_ref().is_some_and(|t| !t.access_token.is_empty())
    })
}

/// The `Authorization` header of a connected account.
pub fn bearer_headers(info: &OAuth2Info) -> Vec<(String, String)> {
    let token = info.token.as_ref().map_or("", |t| t.access_token.as_str());
    vec![("Authorization".to_owned(), format!("Bearer {token}"))]
}

/// A token answer (JSON text) as a token with its expire date; `None` when there is no access token.
pub fn parse_token_response(text: &str, now_ms: i64) -> Option<OAuth2Token> {
    // A body that is not JSON is no token
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let access = value.get("access_token")?.as_str().filter(|s| !s.is_empty())?;
    let string = |key: &str| value.get(key).and_then(|v| v.as_str()).map(str::to_owned);
    // `expires_in` is a number or a numeric string; anything else is 0
    let expires_in = match value.get("expires_in") {
        Some(serde_json::Value::Number(n)) => {
            n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0)
        }
        Some(serde_json::Value::String(s)) => s.trim().parse::<f64>().map_or(0, |f| f as i64),
        _ => 0,
    };
    Some(with_expire_date(
        OAuth2Token {
            access_token: access.to_owned(),
            refresh_token: string("refresh_token"),
            expires_in,
            token_type: string("token_type"),
            scope: string("scope"),
            expire_date: None,
        },
        now_ms,
    ))
}

/// `GetAuthorizationURL`: the authorize endpoint with its arguments in the query.
pub fn build_authorization_url(authorize_url: &str, args: &[(&str, &str)]) -> String {
    append_query(authorize_url, args)
}

/// Args in order; a provider's `extra` entry overrides a default in place, new keys are appended.
fn merge<'a>(mut base: Vec<(&'a str, &'a str)>, extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    // Override in place or append
    for (key, value) in extra {
        // Replace in place or append
        match base.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = value,
            None => base.push((key, value)),
        }
    }
    base
}

/// The POST that exchanges an authorization code (`GetAccessToken`).
pub fn exchange_code_request(
    token_url: &str,
    info: &OAuth2Info,
    code: &str,
    extra: &[(&str, &str)],
) -> HttpRequest {
    let base = vec![
        ("code", code),
        ("client_id", info.client_id.as_str()),
        ("client_secret", info.client_secret.as_str()),
        ("grant_type", "authorization_code"),
    ];
    HttpRequest::form(HttpMethod::Post, token_url, &merge(base, extra))
}

/// The POST that renews the token (`RefreshAccessToken`); `None` without credentials or a refresh token.
pub fn refresh_request(token_url: &str, info: &OAuth2Info, extra: &[(&str, &str)]) -> Option<HttpRequest> {
    let refresh = info
        .token
        .as_ref()?
        .refresh_token
        .as_deref()
        .filter(|r| !r.is_empty())?;
    // Nothing to renew without valid credentials
    if !check_oauth2(Some(info)) {
        return None;
    }
    let base = vec![
        ("refresh_token", refresh),
        ("client_id", info.client_id.as_str()),
        ("client_secret", info.client_secret.as_str()),
        ("grant_type", "refresh_token"),
    ];
    Some(HttpRequest::form(
        HttpMethod::Post,
        token_url,
        &merge(base, extra),
    ))
}

/// The account after a code exchange answer; `None` when the answer has no token.
pub fn apply_exchange_response(info: &OAuth2Info, answer: &str, now_ms: i64) -> Option<OAuth2Info> {
    // An empty answer has no token
    if answer.is_empty() {
        return None;
    }
    Some(OAuth2Info {
        token: Some(parse_token_response(answer, now_ms)?),
        ..info.clone()
    })
}

/// The account after a refresh answer; the old refresh token stays when the answer carries none.
pub fn apply_refresh_response(info: &OAuth2Info, answer: &str, now_ms: i64) -> Option<OAuth2Info> {
    let old = info.token.as_ref()?.refresh_token.clone();
    let mut token = parse_token_response(answer, now_ms)?;
    // Google never returns the refresh token again
    if token.refresh_token.is_none() {
        token.refresh_token = old;
    }
    Some(OAuth2Info {
        token: Some(token),
        ..info.clone()
    })
}

/// `X12`: remember the account must sign in again.
pub fn mark_needs_reauth(info: OAuth2Info) -> OAuth2Info {
    OAuth2Info {
        needs_reauth: true,
        ..info
    }
}

/// `X12`: the user signed in again.
pub fn clear_needs_reauth(info: OAuth2Info) -> OAuth2Info {
    OAuth2Info {
        needs_reauth: false,
        ..info
    }
}

/// `X12`: whether the account must sign in again.
pub fn needs_reauth(info: Option<&OAuth2Info>) -> bool {
    info.is_some_and(|i| i.needs_reauth)
}

/// What to do before using an account (`CheckAuthorization`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Authorization {
    /// The token is valid.
    Ready,
    /// The token expired: send the refresh request, then apply its answer.
    NeedsRefresh,
    /// Not connected; the text is the error to show.
    LoginRequired(String),
}

/// Decides whether the account can be used as is, needs a refresh, or the user must sign in.
pub fn ensure_authorized(info: Option<&OAuth2Info>, now_ms: i64, service: Option<&str>) -> Authorization {
    // Not connected at all; services name themselves in the message
    if !check_oauth2(info) {
        let text = service.map_or_else(
            || LOGIN_REQUIRED_TEXT.to_owned(),
            |s| format!("{s} login is required."),
        );
        // The caller shows the text and stops
        return Authorization::LoginRequired(text);
    }
    // A valid token is used as is; an expired one is refreshed first
    if is_token_expired(info.and_then(|i| i.token.as_ref()), now_ms) {
        Authorization::NeedsRefresh
    } else {
        Authorization::Ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::Body;

    const NOW: i64 = 1_700_000_000_000;

    fn info() -> OAuth2Info {
        OAuth2Info {
            client_id: "id".into(),
            client_secret: "sec".into(),
            token: Some(OAuth2Token {
                access_token: "at".into(),
                refresh_token: Some("rt".into()),
                ..OAuth2Token::default()
            }),
            needs_reauth: false,
        }
    }

    fn body(request: &HttpRequest) -> String {
        match &request.body {
            Body::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
            Body::Empty => String::new(),
        }
    }

    /// Covers: [F-UP-01]
    #[test]
    fn expiry_rules() {
        // Ported: oauth.test.ts "tokens › expiry"
        assert!(is_token_expired(None, NOW));
        let mut token = OAuth2Token::default();
        assert!(is_token_expired(Some(&token), NOW));
        token.expire_date = Some("0001-01-01T00:00:00Z".into());
        assert!(is_token_expired(Some(&token), NOW));
        token.expire_date = Some("garbage".into());
        assert!(is_token_expired(Some(&token), NOW));
        // Boundary: exactly at the date is still valid, one ms later is expired
        token.expire_date = Some(format_iso_utc(NOW));
        assert!(!is_token_expired(Some(&token), NOW));
        assert!(is_token_expired(Some(&token), NOW + 1));
    }

    /// Covers: [F-UP-01]
    #[test]
    fn parses_token_answers() {
        let token = parse_token_response(
            r#"{"access_token":"a","expires_in":3600,"refresh_token":"r","scope":"s"}"#,
            NOW,
        );
        let token = token.unwrap_or_default();
        assert_eq!(token.access_token, "a");
        assert_eq!(token.expire_date, Some(format_iso_utc(NOW + 3590 * 1000)));
        // A numeric string is accepted
        let text = parse_token_response(r#"{"access_token":"a","expires_in":"60"}"#, NOW).unwrap_or_default();
        assert_eq!(text.expires_in, 60);
        // Invalid: not JSON, no token, empty token, wrong type
        for bad in [
            "",
            "nope",
            "{}",
            r#"{"error":"x"}"#,
            r#"{"access_token":""}"#,
            r#"{"access_token":5}"#,
            "[]",
        ] {
            assert_eq!(parse_token_response(bad, NOW), None, "{bad}");
        }
    }

    /// Covers: [F-UP-01]
    #[test]
    fn builds_requests_and_applies_answers() {
        let request = exchange_code_request(
            "https://t/token",
            &info(),
            "c",
            &[("redirect_uri", "http://l"), ("grant_type", "x")],
        );
        assert_eq!(
            body(&request),
            "code=c&client_id=id&client_secret=sec&grant_type=x&redirect_uri=http%3A%2F%2Fl"
        );
        let refresh = refresh_request("https://t/token", &info(), &[]).map(|r| body(&r));
        assert_eq!(
            refresh.as_deref(),
            Some("refresh_token=rt&client_id=id&client_secret=sec&grant_type=refresh_token")
        );
        // The old refresh token survives an answer without one
        let renewed = apply_refresh_response(&info(), r#"{"access_token":"new","expires_in":1}"#, NOW)
            .unwrap_or_default();
        assert_eq!(renewed.token.and_then(|t| t.refresh_token), Some("rt".to_owned()));
        // Failed answers leave nothing
        assert_eq!(apply_exchange_response(&info(), "", NOW), None);
        assert_eq!(apply_refresh_response(&info(), "{}", NOW), None);
        // No refresh token or no credentials: no request
        assert_eq!(refresh_request("u", &OAuth2Info::default(), &[]), None);
        assert_eq!(
            build_authorization_url("https://a/auth", &[("x", "1 2")]),
            "https://a/auth?x=1%202"
        );
    }

    /// Covers: [F-UP-01]
    #[test]
    fn authorization_decisions_and_reauth_flag() {
        assert_eq!(
            ensure_authorized(None, NOW, None),
            Authorization::LoginRequired(LOGIN_REQUIRED_TEXT.into())
        );
        assert_eq!(
            ensure_authorized(None, NOW, Some("Imgur")),
            Authorization::LoginRequired("Imgur login is required.".into())
        );
        // Connected, but no expire date: refresh first
        assert_eq!(
            ensure_authorized(Some(&info()), NOW, None),
            Authorization::NeedsRefresh
        );
        let mut fresh = info();
        fresh.token = fresh.token.map(|t| {
            with_expire_date(
                OAuth2Token {
                    expires_in: 3600,
                    ..t
                },
                NOW,
            )
        });
        assert_eq!(ensure_authorized(Some(&fresh), NOW, None), Authorization::Ready);
        assert_eq!(
            bearer_headers(&fresh),
            [("Authorization".to_owned(), "Bearer at".to_owned())]
        );
        // The re-auth flag round-trips
        let marked = mark_needs_reauth(fresh);
        assert!(needs_reauth(Some(&marked)));
        assert!(!needs_reauth(Some(&clear_needs_reauth(marked))));
        assert!(!needs_reauth(None));
    }
}
