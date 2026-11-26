//! OAuth 1.0a request signing (HMAC-SHA1).
//!
//! Original: `OAuthManager`. Ported from: `$TS packages/core/src/formats/http/oauth1.ts`.

use crate::base64::to_base64;
use crate::hash::hmac_sha1;
use crate::url_encoding::url_encode;

/// Consumer and (optional) token credentials.
#[derive(Clone, Debug, Default)]
pub struct Credentials<'a> {
    /// Consumer key.
    pub consumer_key: &'a str,
    /// Consumer secret.
    pub consumer_secret: &'a str,
    /// Token (empty when none).
    pub token: &'a str,
    /// Token secret (empty when none).
    pub token_secret: &'a str,
}

/// Lower-cases scheme and host, drops default ports (80, 443, 20), the query and the fragment; empty path is `/`.
pub fn normalize_oauth_url(url: &str) -> String {
    // Cut the fragment, then the query
    let no_fragment = url.split('#').next().unwrap_or(url);
    let no_query = no_fragment.split('?').next().unwrap_or(no_fragment);
    let (scheme, rest) = no_query.split_once("://").unwrap_or(("", no_query));
    let (authority, path) = rest.find('/').map_or((rest, ""), |i| rest.split_at(i));
    let authority = authority.to_lowercase();
    // Drop a default port
    let authority = match authority.rsplit_once(':') {
        Some((host, "80" | "443" | "20")) => host.to_owned(),
        _ => authority,
    };
    // An empty path is the root
    let path = if path.is_empty() { "/" } else { path };
    format!("{}://{authority}{path}", scheme.to_lowercase())
}

/// Parameters sorted by key then value, values encoded: `k=v&k=v`.
pub fn normalize_parameters(params: &[(String, String)]) -> String {
    let mut sorted: Vec<&(String, String)> = params.iter().collect();
    // Sort by key, then value (on the raw text, as the original)
    sorted.sort();
    sorted
        .iter()
        .map(|(k, v)| format!("{k}={}", url_encode(v, false)))
        .collect::<Vec<_>>()
        .join("&")
}

/// `METHOD&enc(url)&enc(params)`.
pub fn signature_base(method: &str, url: &str, params: &[(String, String)]) -> String {
    format!(
        "{}&{}&{}",
        method.to_uppercase(),
        url_encode(&normalize_oauth_url(url), false),
        url_encode(&normalize_parameters(params), false)
    )
}

/// HMAC-SHA1 over the base string; the key is `enc(consumerSecret)&enc(tokenSecret)`; base64 result.
pub fn sign_hmac_sha1(base: &str, consumer_secret: &str, token_secret: &str) -> String {
    let key = format!(
        "{}&{}",
        url_encode(consumer_secret, false),
        url_encode(token_secret, false)
    );
    to_base64(&hmac_sha1(key.as_bytes(), base.as_bytes()))
}

/// Signs a request: protocol parameters, then the caller's `args` (which override), then `oauth_signature`.
/// Returns `normalizedUrl?params` ready to send.
pub fn sign_oauth1(
    method: &str,
    url: &str,
    args: &[(&str, &str)],
    credentials: &Credentials<'_>,
    nonce: &str,
    timestamp: &str,
) -> String {
    let mut params: Vec<(String, String)> = vec![
        ("oauth_consumer_key".into(), credentials.consumer_key.into()),
        ("oauth_nonce".into(), nonce.into()),
        ("oauth_signature_method".into(), "HMAC-SHA1".into()),
        ("oauth_timestamp".into(), timestamp.into()),
        ("oauth_version".into(), "1.0".into()),
    ];
    // A token joins the protocol parameters when there is one
    if !credentials.token.is_empty() {
        params.push(("oauth_token".into(), credentials.token.into()));
    }
    // Caller arguments override a protocol parameter of the same name
    for (key, value) in args {
        // Replace in place or append
        match params.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = (*value).into(),
            None => params.push(((*key).into(), (*value).into())),
        }
    }
    let signature = sign_hmac_sha1(
        &signature_base(method, url, &params),
        credentials.consumer_secret,
        credentials.token_secret,
    );
    params.push(("oauth_signature".into(), signature));
    // The signature goes last; the rest is sorted
    let (sig, rest) = params
        .split_last()
        .map_or((None, &params[..]), |(s, r)| (Some(s), r));
    let mut sorted: Vec<&(String, String)> = rest.iter().collect();
    sorted.sort();
    let mut query: Vec<String> = sorted
        .iter()
        .map(|(k, v)| format!("{k}={}", url_encode(v, false)))
        .collect();
    // Append the signature without re-sorting
    if let Some((k, v)) = sig {
        query.push(format!("{k}={}", url_encode(v, false)));
    }
    format!("{}?{}", normalize_oauth_url(url), query.join("&"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(items: &[(&str, &str)]) -> Vec<(String, String)> {
        items
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    /// Covers: [F-UP-01]
    #[test]
    fn signs_the_twitter_documentation_example() {
        // Ported: formats-http.test.ts "oauth1 › signs the Twitter documentation example"
        let params = p(&[
            ("include_entities", "true"),
            ("oauth_consumer_key", "xvz1evFS4wEEPTGEFPHBog"),
            ("oauth_nonce", "kYjzVBB8Y0ZFabxSWbWovY3uYSQ2pTgmZeNu2VS4cg"),
            ("oauth_signature_method", "HMAC-SHA1"),
            ("oauth_timestamp", "1318622958"),
            (
                "oauth_token",
                "370773112-GmHxMAgYyLbNEtIKZeRNFsMKPR9EyMZeS9weJAEb",
            ),
            ("oauth_version", "1.0"),
            ("status", "Hello Ladies + Gentlemen, a signed OAuth request!"),
        ]);
        let base = signature_base(
            "POST",
            "https://api.twitter.com/1.1/statuses/update.json",
            &params,
        );
        assert_eq!(
            sign_hmac_sha1(
                &base,
                "kAcSOqF21Fu85e7zjz7ZN2U4ZRhfV3WpwPAoE3Z7kBw",
                "LswwdoUaIvS8ltyTt5jkRh4J50vUPVVHtR2YPi5kE"
            ),
            "hCtSmYh+iHYCEqBWrE7C7hYmtUk="
        );
    }

    /// Covers: [F-UP-01]
    #[test]
    fn normalizes_urls() {
        assert_eq!(
            normalize_oauth_url("HTTP://Example.com:80/r?x=1#f"),
            "http://example.com/r"
        );
        assert_eq!(
            normalize_oauth_url("https://example.com:8443/r"),
            "https://example.com:8443/r"
        );
        // Edge: empty path, default https port
        assert_eq!(
            normalize_oauth_url("https://Example.com:443"),
            "https://example.com/"
        );
    }

    /// Covers: [F-UP-01]
    #[test]
    fn sign_oauth1_builds_the_query() {
        let credentials = Credentials {
            consumer_key: "ck",
            consumer_secret: "cs",
            ..Credentials::default()
        };
        let query = sign_oauth1("GET", "https://x.y/z", &[("q", "1")], &credentials, "n", "1");
        assert!(query.starts_with("https://x.y/z?oauth_consumer_key=ck&oauth_nonce=n&"));
        assert!(query.contains("&oauth_signature="));
        // Signature is last and a caller argument overrides a protocol one
        let overridden = sign_oauth1(
            "GET",
            "https://x.y/z",
            &[("oauth_version", "2")],
            &credentials,
            "n",
            "1",
        );
        assert!(overridden.contains("oauth_version=2"));
        assert!(!overridden.contains("oauth_version=1.0"));
        assert!(
            overridden
                .rsplit('&')
                .next()
                .is_some_and(|last| last.starts_with("oauth_signature="))
        );
    }
}
