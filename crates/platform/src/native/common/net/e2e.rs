//! The e2e base-URL rewrite hook: with `SHAREX_E2E_UPLOAD_SERVER` set (e2e build only), a request to any host that is
//! not loopback goes to the mock host as `/__host/<host><path>`, so a suite can script each provider.
//!
//! Original: none (test infrastructure). Ported from `$TS apps/desktop/src/main/e2e-http.ts`.
//!
//! Loopback requests (custom uploaders aimed at the mock, the OAuth receiver) are left alone. A normal build never
//! reads the variable: [`mock_host_from_env`] answers `None` unless the crate is built with the `e2e` feature.

use crate::error::PlatformResult;
use crate::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};

/// Name of the variable that carries the mock host.
pub const E2E_UPLOAD_SERVER_VAR: &str = "SHAREX_E2E_UPLOAD_SERVER";

/// Hosts a request may reach directly in an e2e run.
const LOOPBACK: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];

/// The mock host of this run: the variable in an e2e build (empty counts as unset), always `None` otherwise.
pub fn mock_host_from_env() -> Option<String> {
    #[cfg(feature = "e2e")]
    {
        std::env::var(E2E_UPLOAD_SERVER_VAR)
            .ok()
            .filter(|v| !v.trim().is_empty())
    }
    #[cfg(not(feature = "e2e"))]
    {
        None
    }
}

/// The URL the mock host receives for a request to `url`; loopback and unparsable URLs stay as they are.
pub fn mock_url_of(url: &str, mock_host: &str) -> String {
    // Only absolute http(s) URLs have a host to rewrite
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    // Other schemes (ftp, file, ...) have nothing the mock could answer
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        // Returned unchanged so the caller still sees the original
        return url.to_owned();
    }
    // The authority ends at the first `/`, `?` or `#`; credentials in front of `@` are dropped
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = host_port_host(host_port);
    // Loopback targets are already local
    if LOOPBACK.iter().any(|l| l.eq_ignore_ascii_case(host)) {
        return url.to_owned();
    }
    // The path defaults to `/`, the fragment never reaches a server
    let tail = tail.split('#').next().unwrap_or_default();
    // Split the query off the path; no `?` means an empty query
    let (path, query) = match tail.split_once('?') {
        Some((p, q)) => (p, format!("?{q}")),
        None => (tail, String::new()),
    };
    // An empty path is normalised to the root
    let path = if path.is_empty() { "/" } else { path };
    format!(
        "{}/__host/{host_port}{path}{query}",
        mock_host.trim_end_matches('/')
    )
}

/// The host of `host[:port]` (an IPv6 literal keeps its brackets).
fn host_port_host(host_port: &str) -> &str {
    // `[::1]:8080` keeps everything up to the closing bracket
    if host_port.starts_with('[') {
        return host_port
            .split_once(']')
            .map_or(host_port, |(h, _)| &host_port[..=h.len()]);
    }
    host_port.split(':').next().unwrap_or(host_port)
}

/// Wraps an HTTP client so provider hosts reach the mock host; without a mock host it forwards unchanged.
pub struct MockHostHttpClient<C> {
    inner: C,
    mock_host: Option<String>,
}

impl<C: HttpClient> MockHostHttpClient<C> {
    /// Wraps `inner`; `None` forwards every request as it is.
    pub fn new(inner: C, mock_host: Option<String>) -> Self {
        Self { inner, mock_host }
    }
}

impl<C: HttpClient> HttpClient for MockHostHttpClient<C> {
    fn request(&self, request: &HttpRequest, options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        // Normal runs (and e2e runs that did not ask for it) talk to the real hosts
        let Some(mock) = &self.mock_host else {
            return self.inner.request(request, options);
        };
        let rewritten = HttpRequest {
            url: mock_url_of(&request.url, mock),
            ..request.clone()
        };
        self.inner.request(&rewritten, options)
    }
}
