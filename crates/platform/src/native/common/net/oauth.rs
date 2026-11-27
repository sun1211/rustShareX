//! The OAuth loopback redirect receiver: a one-shot HTTP listener on 127.0.0.1 and a random port (`tiny_http`).
//!
//! Original: `OAuthListener` (`HttpListener`) and `Resources.OAuthCallbackPage`. Ported from
//! `$TS packages/node/src/loopback-oauth-receiver.ts`.
//!
//! Only the redirect (a request with `code`, `error` or `state`) counts; the browser's `/favicon.ico` and any other
//! request get an empty 204. The query holds the authorisation code, so it is never logged or put in an error.

use crate::error::{PlatformError, PlatformResult};
use crate::net::{OAuthCallback, OAuthRedirectReceiver, RedirectListener};
use std::time::{Duration, Instant};
use sx_contracts::cancel::Cancel;
use tiny_http::{Header, Response, Server};

/// How often the token and the deadline are looked at while no request arrives.
const POLL: Duration = Duration::from_millis(50);

/// Settings of the native receiver.
#[derive(Clone, Copy, Debug)]
pub struct NativeOAuthConfig {
    /// How long to wait for the browser (the original waits 5 minutes).
    pub timeout: Duration,
}

impl Default for NativeOAuthConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(5 * 60),
        }
    }
}

/// Starts loopback listeners.
#[derive(Default)]
pub struct NativeOAuthReceiver {
    config: NativeOAuthConfig,
}

impl NativeOAuthReceiver {
    /// A receiver with `config`.
    pub fn new(config: NativeOAuthConfig) -> Self {
        Self { config }
    }
}

impl OAuthRedirectReceiver for NativeOAuthReceiver {
    fn start(&self) -> PlatformResult<Box<dyn RedirectListener>> {
        // Port 0 asks the OS for a free port; only the loopback interface listens
        let server = Server::http("127.0.0.1:0")
            .map_err(|_| PlatformError::Io("cannot listen on 127.0.0.1".into()))?;
        let port = server
            .server_addr()
            .to_ip()
            .map(|a| a.port())
            .ok_or_else(|| PlatformError::Io("listener has no port".into()))?;
        Ok(Box::new(Listener {
            server: Some(server),
            port,
            timeout: self.config.timeout,
        }))
    }
}

struct Listener {
    server: Option<Server>,
    port: u16,
    timeout: Duration,
}

/// The small page the browser shows (the text is one of three constants, never provider input).
fn page(status: &str) -> String {
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>ShareX</title><style>body{{font-family:sans-serif;\
         background:#1f1f1f;color:#eee;display:flex;align-items:center;justify-content:center;height:100vh;margin:0}}\
         </style></head><body><p>{status}</p></body></html>"
    )
}

/// Decodes `%XX` and `+` of a query component; a malformed escape stays as typed.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    // One iteration per input byte (an escape consumes three)
    while let Some(&b) = bytes.get(i) {
        // Plus, percent escape or plain byte
        match b {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' => {
                let hex = bytes
                    .get(i + 1..i + 3)
                    .and_then(|h| std::str::from_utf8(h).ok())
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                // A valid escape becomes its byte, anything else is kept literally
                if let Some(v) = hex {
                    out.push(v);
                    i += 3;
                } else {
                    out.push(b'%');
                    i += 1;
                }
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The query pairs of a request URL such as `/?code=a&state=b`.
fn query_of(url: &str) -> Vec<(String, String)> {
    // Pairs are split on `&`, then on the first `=`, and both sides are decoded
    // A URL without a query has no pairs
    let Some((_, query)) = url.split_once('?') else {
        // Empty result rather than an error: the caller treats it as a stray request
        return Vec::new();
    };
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            (percent_decode(k), percent_decode(v))
        })
        .collect()
}

/// Answers with an HTML page.
fn reply(request: tiny_http::Request, status: u16, body: String) {
    let mut response = Response::from_string(body).with_status_code(status);
    // A header that cannot be built only costs the charset hint
    if let Ok(h) = Header::from_bytes("Content-Type", "text/html; charset=utf-8") {
        response = response.with_header(h);
    }
    // The browser may have gone away: nothing to do about it
    let _ = request.respond(response);
}

impl RedirectListener for Listener {
    fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }

    fn wait_for_callback(&mut self, state: &str, cancel: &dyn Cancel) -> PlatformResult<OAuthCallback> {
        // Without a server there is nothing to wait on
        let Some(server) = &self.server else {
            // Already closed or never opened
            return Err(PlatformError::Invalid("listener closed".into()));
        };
        let deadline = Instant::now() + self.timeout;
        // One iteration per poll slice or per request until the redirect arrives
        loop {
            // The user cancelled the sign-in
            if cancel.is_cancelled() {
                // Stop waiting at once
                return Err(PlatformError::Cancelled);
            }
            // The user never came back from the browser
            if Instant::now() >= deadline {
                // Give up with a timeout error
                return Err(PlatformError::Io("authorization timed out".into()));
            }
            // Wait one slice for a request so cancel and deadline are rechecked
            let request = match server.recv_timeout(POLL) {
                Ok(Some(r)) => r,
                // No request in this slice
                Ok(None) => continue,
                // The listener itself broke
                Err(_) => return Err(PlatformError::Io("loopback listener failed".into())),
            };
            let params = query_of(request.url());
            let find = |key: &str| params.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
            // Only the redirect carries these keys; the favicon and probes get an empty answer
            if find("code").is_none() && find("error").is_none() && find("state").is_none() {
                let _ = request.respond(Response::empty(204));
                continue;
            }
            let got_state = find("state").unwrap_or_default();
            // Another page (or a forged request) must not complete the flow
            if got_state != state {
                reply(request, 400, page("Invalid state parameter."));
                // Refuse the forged callback
                return Err(PlatformError::Permission("OAuth state mismatch".into()));
            }
            let code = find("code").filter(|c| !c.is_empty());
            // A code means success; a missing one is reported as a failed authorization
            let status = if code.is_some() {
                "Authorization completed successfully. You can close this page."
            } else {
                "Authorization did not succeed."
            };
            reply(request, 200, page(status));
            // Hand the callback parameters to the caller
            return Ok(OAuthCallback {
                code,
                state: got_state,
                error: find("error"),
                params,
            });
        }
    }

    fn close(&mut self) {
        // Dropping the server stops the listener; closing twice is fine
        self.server = None;
    }
}
