//! Connecting uploader accounts (S-DEST-01, flow 10): the five OAuth flavours, refresh and disconnect support.
//!
//! Ported from: `$TS account-service.ts` and the provider functions of `imgur.ts`, `dropbox.ts`, `box.ts`, `gist.ts`, `shorteners.ts`
//! (bit.ly), `onedrive.ts`, `oauth1-hosts.ts` and `google.ts`. Original: the `OAuth2Info` / `OAuthInfo` flows of the uploader classes.
//! The service is the real code: it sends through an injected [`Transport`] and opens the browser through the platform launcher.

use crate::config::UploadersStore;
use crate::doc::{read_oauth1, read_oauth2, write_oauth1, write_oauth2, write_user_info};
use crate::providers::{Flavour, authorization_url, flavour_of, google_account};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_http_codec::loopback::{GoogleSession, LoopbackFailure, evaluate_callback, random_alphanumeric};
use sx_http_codec::oauth1_flow::{
    OAuth1Info, check_access_token_ready, read_access_token, read_request_token, signed_oauth1_url,
};
use sx_http_codec::oauth2::{
    Authorization, OAuth2Info, REFRESH_FAILED_TEXT, apply_exchange_response, apply_refresh_response,
    bearer_headers, clear_needs_reauth, ensure_authorized, mark_needs_reauth, needs_reauth,
};
use sx_http_codec::pkce::{code_challenge_s256, create_code_verifier};
use sx_http_codec::registrations::registration_for;
use sx_http_codec::{Body, HttpMethod, HttpRequest};
use sx_platform::error::PlatformError;
use sx_platform::launcher::Launcher;
use sx_platform::net::OAuthRedirectReceiver;
use sx_platform::time::{Clock, Random};
use sx_sharex_json::Value;
use sx_uploaders::request::{Cancelled, RequestOptions, Requester, Transport};

/// What the window shows when the build has no client id for the service.
pub const NO_KEY_MESSAGE: &str = "This build has no application key for this service yet.";
/// What the window shows when a step failed without a better text.
pub const FAILED_MESSAGE: &str = "The authorization failed.";
/// The callback page the user copies the verifier / code from (X12, review RF-12).
pub const CALLBACK_URL: &str = "https://getsharex.com/callback/";

/// The pieces the service works with.
#[derive(Clone)]
pub struct AccountDeps {
    /// The uploaders settings.
    pub store: Arc<dyn UploadersStore>,
    /// The HTTP transport of the requests.
    pub transport: Arc<dyn Transport + Send + Sync>,
    /// Opens the authorization page.
    pub launcher: Arc<dyn Launcher>,
    /// Token expiry and signing time.
    pub clock: Arc<dyn Clock>,
    /// Verifiers, states and nonces.
    pub random: Arc<dyn Random>,
    /// The loopback listener of the Google flows.
    pub receiver: Arc<dyn OAuthRedirectReceiver>,
}

/// What a step keeps between calls.
#[derive(Default)]
struct Pending {
    /// OAuth 1 request tokens, by member, until the verifier arrives.
    request_tokens: HashMap<String, OAuth1Info>,
    /// PKCE verifiers, by member, until the code arrives.
    proofs: HashMap<String, String>,
    /// The loopback wait that `cancel` stops.
    running: Option<CancelToken>,
}

/// The account service: `Err` carries the message the window shows.
pub struct AccountService {
    deps: AccountDeps,
    pending: Mutex<Pending>,
}

/// `Ok(())` or the message to show.
pub type Outcome = Result<(), String>;

/// The requester's first error text, else the generic failure.
fn failed(http: &Requester<'_>) -> String {
    http.errors()
        .list()
        .first()
        .map_or_else(|| FAILED_MESSAGE.to_owned(), |e| e.text.clone())
}

/// A stopped request ends the step quietly with the "cancelled" reason.
fn cancelled(_: Cancelled) -> String {
    "cancelled".to_owned()
}

/// Sends a codec request through the requester: body, content type and the other headers carry over.
fn send_http(http: &Requester<'_>, request: &HttpRequest) -> Result<Option<String>, Cancelled> {
    // One arm per case
    let body = match &request.body {
        // Bytes in memory
        Body::Bytes(bytes) => Arc::clone(bytes),
        // Nothing to send
        Body::Empty => Arc::default(),
    };
    let options = RequestOptions {
        body,
        content_type: request.header("Content-Type").unwrap_or("").to_owned(),
        headers: request
            .headers
            .iter()
            // The content type rides in its own option
            .filter(|(name, _)| !name.eq_ignore_ascii_case("Content-Type"))
            .cloned()
            .collect(),
        ..RequestOptions::default()
    };
    http.send_text(request.method, &request.url, &options)
}

impl AccountService {
    /// A service over `deps`.
    pub fn new(deps: AccountDeps) -> Self {
        Self {
            deps,
            pending: Mutex::new(Pending::default()),
        }
    }

    /// The flavour of an account member; `None` for anything that is no account.
    pub fn flavour_of(&self, member: &str) -> Option<Flavour> {
        flavour_of(member)
    }

    /// A requester over the transport.
    fn requester(&self) -> Requester<'_> {
        let random = Arc::clone(&self.deps.random);
        Requester::new(self.deps.transport.as_ref(), move || {
            let mut bytes = [0_u8; 8];
            random.fill(&mut bytes);
            // A fraction in [0, 1) from 53 random bits
            (u64::from_le_bytes(bytes) >> 11) as f64 / (1_u64 << 53) as f64
        })
    }

    /// The clock in whole milliseconds.
    fn now(&self) -> i64 {
        i64::try_from(self.deps.clock.now_ms()).unwrap_or(i64::MAX)
    }

    /// `len` random bytes.
    fn random_bytes(&self, len: usize) -> Vec<u8> {
        let mut bytes = vec![0_u8; len];
        self.deps.random.fill(&mut bytes);
        bytes
    }

    /// The account with the registered client credentials filling blanks (the settings' own values win).
    fn oauth2_of(&self, member: &str) -> OAuth2Info {
        let stored = read_oauth2(&self.deps.store.get(), member);
        let reg = registration_for(member, Some(&stored.client_id), Some(&stored.client_secret));
        OAuth2Info {
            client_id: reg.client_id,
            client_secret: reg.client_secret,
            ..stored
        }
    }

    /// The OAuth 1 account with the registered consumer credentials filling blanks.
    fn oauth1_of(&self, member: &str) -> OAuth1Info {
        let stored = read_oauth1(&self.deps.store.get(), member);
        let reg = registration_for(member, Some(&stored.consumer_key), Some(&stored.consumer_secret));
        OAuth1Info {
            consumer_key: reg.client_id,
            consumer_secret: reg.client_secret,
            ..stored
        }
    }

    /// Writes an OAuth 2 account and schedules the save.
    fn store2(&self, member: &str, info: &OAuth2Info) {
        let mut doc = self.deps.store.get();
        write_oauth2(&mut doc, member, info);
        self.deps.store.replace(doc);
        self.deps.store.save_soon();
    }

    /// Opens the provider's authorization page (code flavours) or fetches the request token first (OAuth 1).
    pub fn start(&self, member: &str) -> Outcome {
        // Only code, pin and OAuth 1 accounts start this way
        let flavour = match flavour_of(member) {
            Some(Flavour::Loopback) | None => return Err(FAILED_MESSAGE.to_owned()),
            Some(f) => f,
        };
        // OAuth 1 asks for a request token first
        if flavour == Flavour::Oauth1 {
            return self.start_oauth1(member);
        }
        let info = self.oauth2_of(member);
        // Without an application key the provider cannot be asked
        if info.client_id.is_empty() {
            return Err(NO_KEY_MESSAGE.to_owned());
        }
        // PKCE keeps the verifier until the code arrives
        let challenge = if flavour == Flavour::PkceCode {
            let verifier =
                create_code_verifier(&self.random_bytes(64)).map_err(|_| FAILED_MESSAGE.to_owned())?;
            let challenge = code_challenge_s256(&verifier);
            self.lock().proofs.insert(member.to_owned(), verifier);
            Some(challenge)
        } else {
            None
        };
        let url = authorization_url(member, &info.client_id, challenge.as_deref())
            .ok_or(FAILED_MESSAGE.to_owned())?;
        self.deps
            .launcher
            .open_url(&url)
            .map_err(|_| FAILED_MESSAGE.to_owned())
    }

    /// The pending state, tolerating a poisoned lock (the data stays consistent: each step writes whole entries).
    fn lock(&self) -> std::sync::MutexGuard<'_, Pending> {
        self.pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// OAuth 1, step one: the signed request-token call, then the authorize page.
    fn start_oauth1(&self, member: &str) -> Outcome {
        let info = self.oauth1_of(member);
        // Without a consumer key the provider cannot be asked
        if info.consumer_key.is_empty() {
            return Err(NO_KEY_MESSAGE.to_owned());
        }
        let http = self.requester();
        let photobucket = member == "PhotobucketOAuthInfo";
        let (token_url, authorize_url, method, args): (&str, &str, HttpMethod, Vec<(&str, &str)>) =
            // Only this case takes the branch
            if photobucket {
                (
                    "http://api.photobucket.com/login/request",
                    "http://photobucket.com/apilogin/login",
                    HttpMethod::Post,
                    Vec::new(),
                )
            } else {
                (
                    "https://www.flickr.com/services/oauth/request_token",
                    "https://www.flickr.com/services/oauth/authorize",
                    HttpMethod::Get,
                    vec![("oauth_callback", CALLBACK_URL)],
                )
            };
        let signed = signed_oauth1_url(
            token_url,
            &args,
            method.as_str(),
            &info,
            &self.random_bytes(48),
            self.now(),
        )
        .map_err(|_| FAILED_MESSAGE.to_owned())?;
        let answer = http
            .send_text(method, &signed, &RequestOptions::default())
            .map_err(cancelled)?
            .ok_or_else(|| failed(&http))?;
        let (url, with_token) =
            read_request_token(&answer, authorize_url, &info, None).ok_or_else(|| failed(&http))?;
        // Flickr asks for write permission
        let url = if photobucket {
            url
        } else {
            format!("{url}&perms=write")
        };
        self.lock().request_tokens.insert(member.to_owned(), with_token);
        self.deps
            .launcher
            .open_url(&url)
            .map_err(|_| FAILED_MESSAGE.to_owned())
    }

    /// Finishes a code, pin or OAuth 1 account with the text the user pasted.
    pub fn complete(&self, member: &str, code: &str) -> Outcome {
        let trimmed = code.trim();
        let flavour = flavour_of(member);
        // Not a code flavour, or nothing pasted
        if flavour.is_none() || flavour == Some(Flavour::Loopback) || trimmed.is_empty() {
            return Err(FAILED_MESSAGE.to_owned());
        }
        // OAuth 1 trades the verifier for the access token
        if flavour == Some(Flavour::Oauth1) {
            return self.complete_oauth1(member, trimmed);
        }
        let http = self.requester();
        let info = self.oauth2_of(member);
        let verifier = self.lock().proofs.get(member).cloned();
        let answer = crate::providers::exchange(&http, member, &info, trimmed, verifier.as_deref())
            .map_err(cancelled)?
            .ok_or_else(|| failed(&http))?;
        // bit.ly answers a query string without an expiry; the others answer JSON tokens
        let next = if member == "BitlyOAuth2Info" {
            crate::providers::bitly_token(&info, &answer)
        } else {
            apply_exchange_response(&info, &answer, self.now())
        };
        // The provider refused the code
        let next = next.ok_or_else(|| failed(&http))?;
        self.lock().proofs.remove(member);
        self.store2(member, &next);
        Ok(())
    }

    /// OAuth 1, step two: the verifier for the access token.
    fn complete_oauth1(&self, member: &str, verifier: &str) -> Outcome {
        let started = self.lock().request_tokens.get(member).cloned();
        // The verifier needs the request token of the start
        let Some(started) = started else {
            return Err(FAILED_MESSAGE.to_owned());
        };
        let own = self.oauth1_of(member);
        let info = OAuth1Info {
            consumer_key: own.consumer_key,
            consumer_secret: own.consumer_secret,
            auth_verifier: verifier.to_owned(),
            ..started
        };
        check_access_token_ready(&info).map_err(|_| FAILED_MESSAGE.to_owned())?;
        let http = self.requester();
        let photobucket = member == "PhotobucketOAuthInfo";
        // Only this case takes the branch
        let (url, method) = if photobucket {
            ("http://api.photobucket.com/login/access", HttpMethod::Post)
        } else {
            (
                "https://www.flickr.com/services/oauth/access_token",
                HttpMethod::Get,
            )
        };
        let signed = signed_oauth1_url(
            url,
            &[],
            method.as_str(),
            &info,
            &self.random_bytes(48),
            self.now(),
        )
        .map_err(|_| FAILED_MESSAGE.to_owned())?;
        let answer = http
            .send_text(method, &signed, &RequestOptions::default())
            .map_err(cancelled)?
            .ok_or_else(|| failed(&http))?;
        let connected = read_access_token(&answer, &info).ok_or_else(|| failed(&http))?;
        let mut doc = self.deps.store.get();
        // Photobucket's answer also names the account's sub-domain and user name
        if photobucket {
            let query: Vec<(String, String)> = sx_http_codec::forms::parse_query(&answer).unwrap_or_default();
            let get = |k: &str| query.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
            let subdomain = get("subdomain").unwrap_or_default();
            // Without the sub-domain the login is incomplete
            if subdomain.is_empty() {
                return Err(FAILED_MESSAGE.to_owned());
            }
            crate::doc::write_photobucket_account(&mut doc, &subdomain, &get("username").unwrap_or_default());
        }
        write_oauth1(&mut doc, member, &connected);
        self.deps.store.replace(doc);
        self.deps.store.save_soon();
        self.lock().request_tokens.remove(member);
        Ok(())
    }

    /// Renews the token of an account that has a refresh token.
    pub fn refresh(&self, member: &str) -> Outcome {
        let http = self.requester();
        let info = self.oauth2_of(member);
        // Only providers with a refresh flow and a refresh token have a request
        let request =
            crate::providers::refresh_request_for(member, &info).ok_or_else(|| FAILED_MESSAGE.to_owned())?;
        // A refused refresh keeps the old token
        let answer = request
            .send(&http)
            .map_err(cancelled)?
            .ok_or_else(|| failed(&http))?;
        let next = apply_refresh_response(&info, &answer, self.now()).ok_or_else(|| failed(&http))?;
        self.store2(member, &next);
        Ok(())
    }

    /// Before an upload: a usable account, refreshed when the token expired (FS-10-03, FS-10-07).
    pub fn authorize_for_upload(&self, member: &str, service: &str) -> Result<OAuth2Info, String> {
        let info = self.oauth2_of(member);
        // Decide whether the account can be used as it is
        match ensure_authorized(Some(&info), self.now(), Some(service)) {
            // A valid token is used as it is
            Authorization::Ready => Ok(info),
            // Not connected: the service-named login message
            Authorization::LoginRequired(text) => Err(text),
            // An expired token is renewed first
            Authorization::NeedsRefresh => {
                let http = self.requester();
                let renewed = crate::providers::refresh_request_for(member, &info)
                    .and_then(|r| r.send(&http).ok().flatten())
                    .and_then(|answer| apply_refresh_response(&info, &answer, self.now()));
                // A refused refresh flags the account so the settings ask for a new sign-in
                let Some(renewed) = renewed else {
                    let was_flagged = needs_reauth(Some(&info));
                    self.store2(member, &mark_needs_reauth(info));
                    // Stop here: the rest does not apply
                    return Err(if was_flagged {
                        format!("{REFRESH_FAILED_TEXT} Connect the {service} account again.")
                    } else {
                        REFRESH_FAILED_TEXT.to_owned()
                    });
                };
                let renewed = clear_needs_reauth(renewed);
                self.store2(member, &renewed);
                Ok(renewed)
            }
        }
    }

    /// Google: the browser flow with a loopback redirect (blocks until the redirect, a cancel or the receiver's timeout).
    pub fn connect(&self, member: &str) -> Outcome {
        // Only the Google accounts connect by loopback
        let Some((scope, profile_member)) = google_account(member) else {
            return Err(FAILED_MESSAGE.to_owned());
        };
        let info = self.oauth2_of(member);
        // Without an application key the provider cannot be asked
        if info.client_id.is_empty() {
            return Err(NO_KEY_MESSAGE.to_owned());
        }
        let session = GoogleSession::start(&info, scope, &self.random_bytes(64))
            .map_err(|_| FAILED_MESSAGE.to_owned())?;
        let state =
            random_alphanumeric(&self.random_bytes(64), 32).ok_or_else(|| FAILED_MESSAGE.to_owned())?;
        let mut listener = self
            .deps
            .receiver
            .start()
            .map_err(|_| FAILED_MESSAGE.to_owned())?;
        let redirect = listener.redirect_uri();
        let cancel = CancelToken::default();
        self.lock().running = Some(cancel.clone());
        // The browser comes up before the wait, as the redirect can only follow
        if self
            .deps
            .launcher
            .open_url(&session.authorization_url(&redirect, &state))
            .is_err()
        {
            // Nothing is listening for a page that never opened
            listener.close();
            self.lock().running = None;
            // Stop here: the rest does not apply
            return Err(FAILED_MESSAGE.to_owned());
        }
        let waited = listener.wait_for_callback(&state, &cancel);
        listener.close();
        self.lock().running = None;
        // One arm per way the wait can end
        let callback = match waited {
            Ok(c) => c,
            // A redirect for another request is the CSRF check failing
            Err(PlatformError::Permission(_)) => return Err(reason(LoopbackFailure::State)),
            // The window's cancel
            Err(PlatformError::Cancelled) => return Err(reason(LoopbackFailure::Cancelled)),
            // Anything else: the browser never came back
            Err(_) => return Err(reason(LoopbackFailure::Timeout)),
        };
        // The provider's own refusal
        if callback.error.is_some() {
            return Err(reason(LoopbackFailure::Denied));
        }
        let code = evaluate_callback(&state, &callback.state, callback.code.as_deref()).map_err(reason)?;
        let http = self.requester();
        let answer = send_http(&http, &session.exchange_request(&info, code, &redirect))
            .map_err(cancelled)?
            .ok_or_else(|| failed(&http))?;
        let connected = apply_exchange_response(&info, &answer, self.now()).ok_or_else(|| failed(&http))?;
        self.store2(member, &connected);
        // The profile shows who is connected; a failed lookup does not undo the connection
        let options = RequestOptions {
            headers: bearer_headers(&connected),
            ..RequestOptions::default()
        };
        let profile = http
            .send_text(
                HttpMethod::Get,
                sx_http_codec::loopback::GOOGLE_USER_INFO_ENDPOINT,
                &options,
            )
            .ok()
            .flatten()
            .and_then(|text| sx_sharex_json::read_json(&text).ok());
        // A profile that arrived replaces the old one
        if let Some(Value::Object(profile)) = profile {
            let mut doc = self.deps.store.get();
            write_user_info(&mut doc, profile_member, &profile);
            self.deps.store.replace(doc);
            self.deps.store.save_soon();
        }
        Ok(())
    }

    /// Stops a running loopback wait.
    pub fn cancel(&self) {
        // A wait in progress sees the flag at its next poll
        if let Some(token) = self.lock().running.as_ref() {
            token.cancel();
        }
    }
}

/// The window's short reason text of a loopback failure.
fn reason(failure: LoopbackFailure) -> String {
    match failure {
        LoopbackFailure::State => "state",
        LoopbackFailure::Denied => "denied",
        LoopbackFailure::Cancelled => "cancelled",
        LoopbackFailure::Timeout => "timeout",
        LoopbackFailure::Exchange | LoopbackFailure::NoUrl => FAILED_MESSAGE,
    }
    .to_owned()
}
