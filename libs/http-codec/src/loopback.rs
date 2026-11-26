//! OAuth 2 loopback redirect helpers, the PKCE proof key and the Google endpoints (sans-IO).
//!
//! Original: `OAuthListener.ConnectAsync`, `OAuth2ProofKey`, `GoogleOAuth2`. Ported from:
//! `$TS packages/core/src/features/oauth/{loopback,proof-key,google}.ts`.

use crate::error::CodecError;
use crate::http::HttpRequest;
use crate::oauth2::{OAuth2Info, build_authorization_url, exchange_code_request, refresh_request};
use crate::pkce::{code_challenge_s256, create_code_verifier};

/// Google authorization endpoint.
pub const GOOGLE_AUTHORIZATION_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
/// Google token endpoint.
pub const GOOGLE_TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
/// Google user info endpoint.
pub const GOOGLE_USER_INFO_ENDPOINT: &str = "https://www.googleapis.com/oauth2/v3/userinfo";

const ALPHANUMERIC: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// Why a loopback authorization ended without an account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopbackFailure {
    /// The redirect carried a different state (forged or stale).
    State,
    /// The user refused or the provider reported an error.
    Denied,
    /// The code exchange failed.
    Exchange,
    /// The attempt was stopped.
    Cancelled,
    /// The provider could not build an authorization address.
    NoUrl,
    /// The browser never came back.
    Timeout,
}

/// `Helpers.GetRandomAlphanumeric`: one character per accepted random byte; bytes of 248 and above are rejected
/// so every character is equally likely. `None` when `random` runs out before `length` characters.
pub fn random_alphanumeric(random: &[u8], length: usize) -> Option<String> {
    // Keep the unbiased bytes only
    let out: String = random
        .iter()
        .filter(|b| **b < 248)
        .filter_map(|b| {
            ALPHANUMERIC
                .get(usize::from(*b) % ALPHANUMERIC.len())
                .copied()
                .map(char::from)
        })
        .take(length)
        .collect();
    // Not enough usable bytes
    (out.len() == length).then_some(out)
}

/// Checks the redirect: the state must match and a code must be present; returns the code.
pub fn evaluate_callback<'a>(
    expected_state: &str,
    state: &str,
    code: Option<&'a str>,
) -> Result<&'a str, LoopbackFailure> {
    // A different state is a forged or stale redirect
    if state != expected_state {
        return Err(LoopbackFailure::State);
    }
    // No code means the user refused
    match code {
        Some(code) if !code.is_empty() => Ok(code),
        _ => Err(LoopbackFailure::Denied),
    }
}

/// PKCE proof key (`OAuth2ProofKey`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofKey {
    /// The verifier.
    pub code_verifier: String,
    /// The challenge: the verifier itself (`plain`) or its SHA-256 (`S256`).
    pub code_challenge: String,
    /// `plain` or `S256`.
    pub challenge_method: &'static str,
}

/// Builds a proof key from 43–128 random bytes (the original draws 64).
pub fn create_proof_key(s256: bool, random: &[u8]) -> Result<ProofKey, CodecError> {
    let code_verifier = create_code_verifier(random)?;
    // S256 hashes the verifier, plain sends it as is
    let code_challenge = if s256 {
        code_challenge_s256(&code_verifier)
    } else {
        code_verifier.clone()
    };
    Ok(ProofKey {
        code_verifier,
        code_challenge,
        // The method name follows the challenge kind
        challenge_method: if s256 { "S256" } else { "plain" },
    })
}

/// A Google authorization in progress: the PKCE verifier lives here for the one exchange.
#[derive(Clone, Debug)]
pub struct GoogleSession {
    verifier: String,
    challenge: String,
    client_id: String,
    scope: String,
}

impl GoogleSession {
    /// Starts an authorization for `scope` with 43–128 random bytes for the verifier.
    pub fn start(info: &OAuth2Info, scope: &str, random: &[u8]) -> Result<Self, CodecError> {
        let verifier = create_code_verifier(random)?;
        Ok(Self {
            challenge: code_challenge_s256(&verifier),
            verifier,
            client_id: info.client_id.clone(),
            scope: scope.to_owned(),
        })
    }

    /// The address to open in the browser.
    pub fn authorization_url(&self, redirect_uri: &str, state: &str) -> String {
        build_authorization_url(
            GOOGLE_AUTHORIZATION_ENDPOINT,
            &[
                ("response_type", "code"),
                ("client_id", &self.client_id),
                ("redirect_uri", redirect_uri),
                ("state", state),
                ("scope", &self.scope),
                ("code_challenge", &self.challenge),
                ("code_challenge_method", "S256"),
            ],
        )
    }

    /// The code exchange request (with the PKCE verifier).
    pub fn exchange_request(&self, info: &OAuth2Info, code: &str, redirect_uri: &str) -> HttpRequest {
        exchange_code_request(
            GOOGLE_TOKEN_ENDPOINT,
            info,
            code,
            &[("redirect_uri", redirect_uri), ("code_verifier", &self.verifier)],
        )
    }
}

/// `RefreshAccessToken` of Google.
pub fn google_refresh_request(info: &OAuth2Info) -> Option<HttpRequest> {
    refresh_request(GOOGLE_TOKEN_ENDPOINT, info, &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::Body;

    /// Covers: [F-UP-01]
    #[test]
    fn random_alphanumeric_rejects_the_biased_tail() {
        // Ported: oauth.test.ts "loopback › randomAlphanumeric"
        assert_eq!(
            random_alphanumeric(&[0, 25, 26, 61, 62], 5).as_deref(),
            Some("AZa9A")
        );
        // Bytes ≥ 248 are skipped, not wrapped
        assert_eq!(random_alphanumeric(&[255, 248, 1], 1).as_deref(), Some("B"));
        // Edge: too few usable bytes, zero length
        assert_eq!(random_alphanumeric(&[255, 255], 1), None);
        assert_eq!(random_alphanumeric(&[], 0).as_deref(), Some(""));
        assert_eq!(random_alphanumeric(&[7; 64], 32).map(|s| s.len()), Some(32));
    }

    /// Covers: [F-UP-01]
    #[test]
    fn evaluates_callbacks() {
        assert_eq!(evaluate_callback("s", "s", Some("c")), Ok("c"));
        assert_eq!(
            evaluate_callback("s", "x", Some("c")),
            Err(LoopbackFailure::State)
        );
        assert_eq!(evaluate_callback("s", "s", None), Err(LoopbackFailure::Denied));
        assert_eq!(
            evaluate_callback("s", "s", Some("")),
            Err(LoopbackFailure::Denied)
        );
    }

    /// Covers: [F-UP-01]
    #[test]
    fn proof_keys() {
        // Plain: the challenge is the verifier itself
        let plain = create_proof_key(false, &[1; 64]).unwrap_or_else(|_| unreachable_key());
        assert_eq!(plain.code_challenge, plain.code_verifier);
        assert_eq!(plain.challenge_method, "plain");
        // S256: the challenge is the hash of the verifier
        let s256 = create_proof_key(true, &[1; 64]).unwrap_or_else(|_| unreachable_key());
        assert_eq!(s256.code_challenge, code_challenge_s256(&s256.code_verifier));
        assert_eq!(create_proof_key(true, &[1; 10]), Err(CodecError::PkceLength));
    }

    fn unreachable_key() -> ProofKey {
        ProofKey {
            code_verifier: String::new(),
            code_challenge: String::new(),
            challenge_method: "",
        }
    }

    /// Covers: [F-UP-01]
    #[test]
    fn google_session_builds_authorization_and_exchange() {
        let info = OAuth2Info {
            client_id: "cid".into(),
            client_secret: "sec".into(),
            ..OAuth2Info::default()
        };
        let session =
            GoogleSession::start(&info, "scope1 scope2", &[9; 64]).unwrap_or_else(|_| GoogleSession {
                verifier: String::new(),
                challenge: String::new(),
                client_id: String::new(),
                scope: String::new(),
            });
        let url = session.authorization_url("http://127.0.0.1:1/", "st");
        assert!(url.starts_with(
            "https://accounts.google.com/o/oauth2/v2/auth?response_type=code&client_id=cid&redirect_uri=http%3A%2F%2F127.0.0.1%3A1%2F&state=st&scope=scope1%20scope2&code_challenge="
        ));
        assert!(url.ends_with("&code_challenge_method=S256"));
        let request = session.exchange_request(&info, "code", "http://127.0.0.1:1/");
        // The body is bytes or nothing
        let body = match request.body {
            Body::Bytes(b) => String::from_utf8_lossy(&b).into_owned(),
            Body::Empty => String::new(),
        };
        assert!(body.contains("code_verifier=") && body.contains("grant_type=authorization_code"));
        assert_eq!(request.url, GOOGLE_TOKEN_ENDPOINT);
        // Invalid: a verifier source that is too short
        assert!(GoogleSession::start(&info, "s", &[1; 5]).is_err());
        assert!(google_refresh_request(&info).is_none());
    }
}
