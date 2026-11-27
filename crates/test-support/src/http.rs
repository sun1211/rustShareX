//! Recorded HTTP exchanges for destination tests: `fixtures/http/<destination>/<case>.json` (plan App. C §I6).
//!
//! Original: none. Ported from: the inline exchanges of `$TS packages/core/test/uploaders/destinations/*.test.ts`.

use serde_json::Value;

use crate::fixtures::{fixture_bytes, fixtures_dir};

/// One recorded exchange with what the destination is expected to answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Exchange {
    /// The `$TS` test the case was copied from.
    pub source: String,
    /// The request the destination must send.
    pub request: Value,
    /// What the server answers.
    pub response: Value,
    /// What the destination must report (`url`, `deletion_url`, …); `Null` when the case only checks the request.
    pub expect: Value,
    /// The file the case was read from, relative to `fixtures/http/<destination>/`.
    pub case: String,
}

/// The text of a JSON member, or `""`.
pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Every case of `destination`, sorted by file name; a missing folder is an empty list.
///
/// # Errors
/// A case that is not valid JSON or lacks `source`, `request` or `response` is an error naming the file.
pub fn exchanges(destination: &str) -> Result<Vec<Exchange>, String> {
    let dir = fixtures_dir().join("http").join(destination);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                // Only JSON files are cases
                .filter(|n| n.ends_with(".json"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let mut out = Vec::new();
    // One exchange per file
    for name in names {
        let bytes = fixture_bytes(&format!("http/{destination}/{name}")).map_err(|e| e.to_string())?;
        let value: Value =
            serde_json::from_slice(&bytes).map_err(|e| format!("{destination}/{name}: {e}"))?;
        let part = |key: &str| value.get(key).cloned().unwrap_or(Value::Null);
        // The three members every case needs
        for required in ["source", "request", "response"] {
            // A missing member is a broken fixture
            assert!(
                value.get(required).is_some(),
                "{destination}/{name}: missing `{required}`"
            );
        }
        out.push(Exchange {
            source: text(&value, "source").to_owned(),
            request: part("request"),
            response: part("response"),
            expect: part("expect"),
            case: name,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-UP-03]
    #[test]
    fn a_missing_destination_has_no_cases() {
        assert_eq!(exchanges("no-such-destination").map(|e| e.len()), Ok(0));
    }

    /// Covers: [F-UP-03]
    #[test]
    fn the_framework_fixture_loads_with_its_request_response_and_expectation() {
        let cases = exchanges("framework").unwrap_or_default();
        let form = cases.iter().find(|c| c.case == "form-post.json");
        // The case keeps its `$TS` source, the request verb and url, the answer and what the caller expects
        assert!(form.is_some_and(|c| {
            c.source
                .starts_with("$TS packages/core/test/uploaders/framework.test.ts")
        }));
        assert_eq!(form.map(|c| text(&c.request, "method")), Some("POST"));
        assert_eq!(form.map(|c| text(&c.request, "url")), Some("https://h/f"));
        assert_eq!(
            form.and_then(|c| c.response.get("status"))
                .and_then(Value::as_i64),
            Some(200)
        );
        assert_eq!(form.map(|c| text(&c.expect, "text")), Some("ok"));
        // Cases come back sorted by file name
        let names: Vec<&str> = cases.iter().map(|c| c.case.as_str()).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted);
    }

    /// Covers: [F-UP-03]
    #[test]
    fn a_json_member_that_is_missing_reads_as_empty_text() {
        // Edge: an absent key and a non-text value both give ""
        let value = serde_json::json!({ "n": 1 });
        assert_eq!(text(&value, "absent"), "");
        assert_eq!(text(&value, "n"), "");
    }
}
