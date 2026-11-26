//! Secret and user-path redaction for text that may reach logs, error excerpts or `state.inspect` (convention §13).
//!
//! Original: none. Ported from: `$TS log/redact.ts` (same pattern order) with its test cases.

use regex::Regex;
use std::sync::LazyLock;

/// Replacement for a removed secret.
const REPLACEMENT: &str = "[redacted]";

/// Pattern and replacement pairs. Order matters: structural patterns (PEM, URL userinfo) run before generic
/// key/value ones. Replacements use `${n}` so a following `[` is never read as part of the group name.
const PATTERNS: &[(&str, &str)] = &[
    // PEM blocks (private keys, certificates)
    (
        r"-----BEGIN [A-Z ]+-----[\s\S]*?-----END [A-Z ]+-----",
        "[redacted]",
    ),
    // userinfo in URLs: scheme://user:pass@host
    (
        r"([a-zA-Z][a-zA-Z0-9+.-]*://)[^/\s:@]+(?::[^/\s@]*)?@",
        "${1}[redacted]@",
    ),
    // Authorization / Cookie / Set-Cookie header lines
    (
        r"(?i)\b(authorization|proxy-authorization|cookie|set-cookie|x-api-key)\s*[:=]\s*[^\r\n]+",
        "${1}: [redacted]",
    ),
    // bearer / basic tokens appearing outside of a header line
    (
        r"(?i)\b(bearer|basic)\s+[A-Za-z0-9._~+/=-]{8,}",
        "${1} [redacted]",
    ),
    // AWS Signature V4 pieces
    (
        r#"(?i)(X-Amz-(?:Signature|Credential|Security-Token))=[^&\s"']+"#,
        "${1}=[redacted]",
    ),
    (r"Credential=[^,\s]+", "Credential=[redacted]"),
    (r"Signature=[0-9a-fA-F]{16,}", "Signature=[redacted]"),
    // OAuth / form secrets in queries, forms and JSON
    (
        r#"(?i)\b(access_token|refresh_token|id_token|client_secret|password|api_key|apikey|secret|token)=[^&\s"']+"#,
        "${1}=[redacted]",
    ),
    (
        r#"(?i)"(access_token|refresh_token|id_token|client_secret|password|api_key|secret|token)"\s*:\s*"[^"]*""#,
        r#""${1}":"[redacted]""#,
    ),
    // well-known key prefixes
    (r"\bsk-[A-Za-z0-9_-]{16,}", "[redacted]"),
    (r"\bAIza[0-9A-Za-z_-]{20,}", "[redacted]"),
    (r"\bgh[pousr]_[A-Za-z0-9]{20,}", "[redacted]"),
    (r"\bxox[abprs]-[A-Za-z0-9-]{10,}", "[redacted]"),
    // absolute user paths keep the shape but lose the account name
    (r"/Users/[^/\s]+/", "/Users/[user]/"),
    (r"/home/[^/\s]+/", "/home/[user]/"),
    (r"([A-Za-z]:\\Users\\)[^\\\s]+\\", r"${1}[user]\"),
];

/// The compiled patterns, built once.
static COMPILED: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    // A pattern that failed to compile would be skipped; the unit test pins the count so that cannot go unnoticed.
    PATTERNS
        .iter()
        .filter_map(|(pattern, with)| Regex::new(pattern).ok().map(|re| (re, *with)))
        .collect()
});

/// Removes secrets and account names from `text`.
pub fn redact(text: &str) -> String {
    let mut out = text.to_owned();
    // Apply every pattern in order; each sees the output of the previous one.
    for (re, with) in COMPILED.iter() {
        out = re.replace_all(&out, *with).into_owned();
    }
    out
}

/// The replacement text, for callers that assert on it.
pub const REDACTED: &str = REPLACEMENT;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_compiles() {
        // Criterion: no pattern is silently dropped.
        assert_eq!(COMPILED.len(), PATTERNS.len());
    }

    #[test]
    fn ts_cases_produce_the_same_text() {
        // Criterion: the 18 `$TS` redact cases give identical output.
        let cases: [(&str, &str, &str); 18] = [
            (
                "url userinfo",
                "ftp://bob:hunter2@host/x",
                "ftp://[redacted]@host/x",
            ),
            (
                "authorization header",
                "Authorization: Bearer abcdef123456",
                "Authorization: [redacted]",
            ),
            ("cookie header", "cookie: sid=1; a=2", "cookie: [redacted]"),
            (
                "bearer token",
                "got bearer abcdefgh12345 back",
                "got bearer [redacted] back",
            ),
            (
                "access_token query",
                "?access_token=abc&x=1",
                "?access_token=[redacted]&x=1",
            ),
            ("refresh_token", "refresh_token=zzz", "refresh_token=[redacted]"),
            (
                "client_secret",
                "client_secret=s3cr3t",
                "client_secret=[redacted]",
            ),
            (
                "amz signature",
                "X-Amz-Signature=deadbeef01&a=b",
                "X-Amz-Signature=[redacted]&a=b",
            ),
            (
                "amz credential",
                "Credential=AKIA/2020/us/s3/aws4_request,",
                "Credential=[redacted],",
            ),
            ("openai key", "key sk-abcdefghijklmnopqrstu", "key [redacted]"),
            ("google key", "AIzaSyA1234567890abcdefghijk", "[redacted]"),
            ("github token", "ghp_abcdefghijklmnopqrstuvwx", "[redacted]"),
            ("slack token", "xoxb-1234567890-abcdef", "[redacted]"),
            (
                "pem",
                "-----BEGIN PRIVATE KEY-----\nabc\n-----END PRIVATE KEY-----",
                "[redacted]",
            ),
            (
                "mac path",
                "/Users/alice/Pictures/a.png",
                "/Users/[user]/Pictures/a.png",
            ),
            ("linux path", "/home/alice/a.png", "/home/[user]/a.png"),
            (
                "windows path",
                "C:\\Users\\alice\\a.png",
                "C:\\Users\\[user]\\a.png",
            ),
            (
                "json token",
                r#"{"access_token":"abc","x":1}"#,
                r#"{"access_token":"[redacted]","x":1}"#,
            ),
        ];
        // Compare each case, naming it on failure.
        for (name, input, expected) in cases {
            assert_eq!(redact(input), expected, "{name}");
        }
    }

    #[test]
    fn harmless_text_is_untouched() {
        assert_eq!(redact("Uploaded 3 files"), "Uploaded 3 files");
    }
}
