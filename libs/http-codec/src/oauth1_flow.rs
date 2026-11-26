//! OAuth 1.0a account flow (sans-IO): request token → authorize page → verifier → access token.
//!
//! Original: `OAuthManager`, `OAuthInfo`. Ported from: `$TS packages/core/src/features/oauth/oauth1.ts`.

use crate::error::CodecError;
use crate::forms::parse_query;
use crate::loopback::random_alphanumeric;
use crate::oauth1::{Credentials, sign_oauth1};
use crate::url_encoding::url_encode;

/// An OAuth 1 account (`OAuthInfo`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OAuth1Info {
    /// Consumer key.
    pub consumer_key: String,
    /// Consumer secret.
    pub consumer_secret: String,
    /// Request token from the first step.
    pub auth_token: String,
    /// Request token secret.
    pub auth_secret: String,
    /// Verifier the user pasted.
    pub auth_verifier: String,
    /// User token.
    pub user_token: String,
    /// User token secret.
    pub user_secret: String,
}

/// `OAuthInfo.CheckOAuth`: consumer credentials and a user token and secret.
pub fn check_oauth1(info: Option<&OAuth1Info>) -> bool {
    info.is_some_and(|i| {
        !i.consumer_key.is_empty()
            && !i.consumer_secret.is_empty()
            && !i.user_token.is_empty()
            && !i.user_secret.is_empty()
    })
}

/// `GenerateQuery`: the URL with the signed OAuth parameters. The user token signs once connected; before that
/// the request token (and the verifier, once pasted) does. `random` needs at least 24 bytes.
pub fn signed_oauth1_url(
    url: &str,
    args: &[(&str, &str)],
    method: &str,
    info: &OAuth1Info,
    random: &[u8],
    now_ms: i64,
) -> Result<String, CodecError> {
    // The original refuses to sign without consumer credentials
    if info.consumer_key.is_empty() || info.consumer_secret.is_empty() {
        return Err(CodecError::ConsumerCredentialsEmpty);
    }
    let has_user = !info.user_token.is_empty() && !info.user_secret.is_empty();
    let has_auth = !info.auth_token.is_empty() && !info.auth_secret.is_empty();
    // The verifier only counts while signing with the request token
    let mut all: Vec<(&str, &str)> = Vec::new();
    // Before the user token exists, the pasted verifier rides along
    if !has_user && has_auth && !info.auth_verifier.is_empty() {
        all.push(("oauth_verifier", &info.auth_verifier));
    }
    all.extend_from_slice(args);
    // Sign with the user token, else the request token, else none
    let (token, token_secret) = if has_user {
        (info.user_token.as_str(), info.user_secret.as_str())
    } else if has_auth {
        (info.auth_token.as_str(), info.auth_secret.as_str())
    } else {
        ("", "")
    };
    let credentials = Credentials {
        consumer_key: &info.consumer_key,
        consumer_secret: &info.consumer_secret,
        token,
        token_secret,
    };
    // 12 character nonce; the timestamp is in whole seconds
    let nonce = random_alphanumeric(random, 12).unwrap_or_default();
    Ok(sign_oauth1(
        method,
        url,
        &all,
        &credentials,
        &nonce,
        &now_ms.div_euclid(1000).to_string(),
    ))
}

/// Reads the request-token answer: the authorize address and the account with the request token and secret.
pub fn read_request_token(
    answer: &str,
    authorize_url: &str,
    info: &OAuth1Info,
    callback: Option<&str>,
) -> Option<(String, OAuth1Info)> {
    // An empty answer has no request token
    if answer.is_empty() {
        return None;
    }
    let args = parse_query(answer).ok()?;
    let get = |key: &str| args.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    let token = get("oauth_token")?;
    // The callback is appended only when given
    let callback = callback.filter(|c| !c.is_empty()).map_or_else(String::new, |c| {
        format!("&oauth_callback={}", url_encode(c, false))
    });
    let mut updated = info.clone();
    updated.auth_token = token.to_owned();
    // The secret is optional in the answer
    if let Some(secret) = get("oauth_token_secret") {
        updated.auth_secret = secret.to_owned();
    }
    Some((format!("{authorize_url}?oauth_token={token}{callback}"), updated))
}

/// Refuses an access-token step without the request token and secret from the first step.
pub fn check_access_token_ready(info: &OAuth1Info) -> Result<(), CodecError> {
    // The original needs the request token and secret
    if info.auth_token.is_empty() || info.auth_secret.is_empty() {
        return Err(CodecError::AuthorizationInformationMissing);
    }
    Ok(())
}

/// Reads the access-token answer; both parts must come back.
pub fn read_access_token(answer: &str, info: &OAuth1Info) -> Option<OAuth1Info> {
    // An empty answer has no token
    if answer.is_empty() {
        return None;
    }
    let args = parse_query(answer).ok()?;
    let get = |key: &str| args.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    let (token, secret) = (get("oauth_token")?, get("oauth_token_secret")?);
    Some(OAuth1Info {
        user_token: token,
        user_secret: secret,
        ..info.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> OAuth1Info {
        OAuth1Info {
            consumer_key: "ck".into(),
            consumer_secret: "cs".into(),
            ..OAuth1Info::default()
        }
    }

    /// Covers: [F-UP-01]
    #[test]
    fn signs_and_checks_accounts() {
        assert!(!check_oauth1(Some(&info())));
        assert!(!check_oauth1(None));
        let connected = OAuth1Info {
            user_token: "t".into(),
            user_secret: "s".into(),
            ..info()
        };
        assert!(check_oauth1(Some(&connected)));
        // Signing uses the user token when connected, the timestamp in seconds, and a 12 char nonce
        let url = signed_oauth1_url("https://x.y/z", &[], "GET", &connected, &[1; 24], 1_700_000_999)
            .unwrap_or_default();
        assert!(url.contains("oauth_token=t&"));
        assert!(url.contains("oauth_timestamp=1700000&"));
        assert!(url.contains("oauth_nonce=BBBBBBBBBBBB&"));
        // Invalid: no consumer credentials
        assert_eq!(
            signed_oauth1_url("https://x.y/z", &[], "GET", &OAuth1Info::default(), &[1; 24], 0),
            Err(CodecError::ConsumerCredentialsEmpty)
        );
    }

    /// Covers: [F-UP-01]
    #[test]
    fn request_and_access_token_steps() {
        // The request token step: authorize address with the optional callback, account updated
        let (url, updated) = read_request_token(
            "oauth_token=rt&oauth_token_secret=rs",
            "https://a/auth",
            &info(),
            Some("http://cb/x"),
        )
        .unwrap_or_default();
        assert_eq!(
            url,
            "https://a/auth?oauth_token=rt&oauth_callback=http%3A%2F%2Fcb%2Fx"
        );
        assert_eq!(
            (updated.auth_token.as_str(), updated.auth_secret.as_str()),
            ("rt", "rs")
        );
        assert!(read_request_token("", "u", &info(), None).is_none());
        assert!(read_request_token("x=1", "u", &info(), None).is_none());
        // While signing with the request token the verifier is included
        let pending = OAuth1Info {
            auth_verifier: "v".into(),
            ..updated
        };
        let signed =
            signed_oauth1_url("https://x.y/a", &[], "GET", &pending, &[1; 24], 0).unwrap_or_default();
        assert!(signed.contains("oauth_verifier=v") && signed.contains("oauth_token=rt"));
        // The access token step needs both parts
        assert_eq!(
            check_access_token_ready(&info()),
            Err(CodecError::AuthorizationInformationMissing)
        );
        assert_eq!(check_access_token_ready(&pending), Ok(()));
        let done = read_access_token("oauth_token=ut&oauth_token_secret=us", &pending).unwrap_or_default();
        assert_eq!(
            (done.user_token.as_str(), done.user_secret.as_str()),
            ("ut", "us")
        );
        assert!(read_access_token("oauth_token=ut", &pending).is_none());
    }
}
