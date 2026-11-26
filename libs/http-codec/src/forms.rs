//! `application/x-www-form-urlencoded` forms and query strings.
//!
//! Original: `RequestHelpers.CreateQuery`, `URLHelpers.ParseQueryString`. Ported from: `$TS formats/http/forms.ts`.

use crate::error::CodecError;
use crate::url_encoding::{percent_decode, url_encode, url_encode_ignore_emoji};

/// How form values are encoded.
pub enum Encoding<'a> {
    /// Plain RFC 3986 encoding.
    Standard,
    /// Emoji stay as they are; the table is the caller's.
    IgnoreEmoji(&'a dyn Fn(&str) -> bool),
}

/// `k=v&k=v` with the values encoded; insertion order is kept (the original does not sort).
pub fn build_form(args: &[(&str, &str)], encoding: &Encoding<'_>) -> String {
    args.iter()
        .map(|(key, value)| {
            // The key is written as given; the value is encoded
            let encoded = match encoding {
                Encoding::Standard => url_encode(value, false),
                Encoding::IgnoreEmoji(is_emoji) => url_encode_ignore_emoji(value, false, *is_emoji),
            };
            format!("{key}={encoded}")
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// `url` with `args` appended as a query (`&` when it already has one).
pub fn append_query(url: &str, args: &[(&str, &str)]) -> String {
    let query = build_form(args, &Encoding::Standard);
    // Nothing to add
    if query.is_empty() {
        return url.to_owned();
    }
    // Use "&" when the URL already has a query, "?" otherwise
    let joiner = if url.contains('?') { '&' } else { '?' };
    format!("{url}{joiner}{query}")
}

/// Parses a query string into pairs; a repeated key keeps its first position and the last value (a JS object).
pub fn parse_query(query: &str) -> Result<Vec<(String, String)>, CodecError> {
    let mut out: Vec<(String, String)> = Vec::new();
    // Split the query into "key=value" pairs
    for pair in query.strip_prefix('?').unwrap_or(query).split('&') {
        // Skip empty pairs ("a=1&&b=2")
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        // "+" means space in form encoding, before percent-decoding
        let key = percent_decode(&key.replace('+', " "))?;
        let value = percent_decode(&value.replace('+', " "))?;
        // A repeated key overwrites in place
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => out.push((key, value)),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
        items
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    /// Covers: [F-UP-01]
    #[test]
    fn builds_and_parses_forms_and_queries() {
        // Ported: formats-http.test.ts "builds and parses forms and queries"
        let std = Encoding::Standard;
        assert_eq!(build_form(&[("a", "1 2"), ("b", "x&y")], &std), "a=1%202&b=x%26y");
        assert_eq!(build_form(&[("k", "v"), ("k", "w")], &std), "k=v&k=w");
        assert_eq!(append_query("https://a.b/c", &[("x", "1")]), "https://a.b/c?x=1");
        assert_eq!(
            append_query("https://a.b/c?q=1", &[("x", "1")]),
            "https://a.b/c?q=1&x=1"
        );
        assert_eq!(append_query("https://a.b/c", &[]), "https://a.b/c");
        assert_eq!(
            parse_query("?a=1%202&b=&c"),
            Ok(pairs(&[("a", "1 2"), ("b", ""), ("c", "")]))
        );
    }

    /// Covers: [F-UP-01]
    #[test]
    fn parse_edge_cases() {
        // Edge: plus is a space, empty pairs are skipped, the last duplicate wins, malformed escapes error
        assert_eq!(
            parse_query("a=1+2&&b=3&a=9"),
            Ok(pairs(&[("a", "9"), ("b", "3")]))
        );
        assert_eq!(parse_query(""), Ok(Vec::new()));
        assert_eq!(parse_query("a=%zz"), Err(CodecError::BadPercentEncoding));
        // The emoji variant keeps emoji in values
        let is_emoji = |s: &str| s == "😀";
        assert_eq!(
            build_form(&[("e", "😀 x")], &Encoding::IgnoreEmoji(&is_emoji)),
            "e=😀%20x"
        );
    }
}
