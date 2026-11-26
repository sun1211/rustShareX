//! Differential test over `fixtures/oracle/naming/patterns.json` (R0-09): 2112 evaluations produced by the `$TS` code.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;
use sx_name_pattern::{
    NameClock, NameParserContext, NameParserType, NamePlatform, SeededRandom, parse_name_pattern,
};

/// Reads a JSON number field as i64 (0 when absent).
fn int(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(Value::as_i64).unwrap_or(0)
}

/// Reads a JSON string field.
fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// Builds a parser context from one `contexts` entry of the corpus.
fn context(spec: &Value, clock: NameClock) -> NameParserContext<'static> {
    // Pattern type names of the corpus
    let kind = match spec.get("type").and_then(Value::as_str) {
        Some("Text") => NameParserType::Text,
        Some("FileName") => NameParserType::FileName,
        Some("FilePath") => NameParserType::FilePath,
        Some("URL") => NameParserType::Url,
        _ => NameParserType::Default,
    };
    // Platform names of the corpus
    let platform = match spec.get("platform").and_then(Value::as_str) {
        Some("windows") => Some(NamePlatform::Windows),
        Some("macos") => Some(NamePlatform::Macos),
        Some("linux") => Some(NamePlatform::Linux),
        _ => None,
    };
    NameParserContext {
        kind,
        clock,
        auto_increment_number: int(spec, "autoIncrementNumber"),
        max_title_length: usize::try_from(int(spec, "maxTitleLength")).unwrap_or(0),
        image_width: int(spec, "imageWidth"),
        image_height: int(spec, "imageHeight"),
        window_title: text(spec, "windowTitle"),
        process_name: text(spec, "processName"),
        user_name: text(spec, "userName"),
        user_domain_name: text(spec, "userDomainName"),
        machine_name: text(spec, "machineName"),
        new_line: text(spec, "newLine"),
        platform,
        ..NameParserContext::default()
    }
}

#[test]
fn oracle_corpus_is_100_percent_equal() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/oracle/naming/patterns.json");
    let raw = fs::read_to_string(&path).unwrap_or_default();
    let corpus: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
    // The corpus must exist and be the documented size, otherwise the test would pass vacuously
    let cases = corpus
        .get("cases")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert_eq!(cases.len(), 2112, "corpus missing or changed: {}", path.display());

    // Fixed clock of the export: 2024-03-09 15:04:05.007
    let c = &corpus["clock"];
    let clock = NameClock {
        year: int(c, "year") as i32,
        month: int(c, "month") as i32,
        day: int(c, "day") as i32,
        hour: int(c, "hour") as i32,
        minute: int(c, "minute") as i32,
        second: int(c, "second") as i32,
        millisecond: int(c, "millisecond") as i32,
        day_of_week: int(c, "dayOfWeek") as i32,
        week_of_year: int(c, "weekOfYear") as i32,
        unix_seconds: int(c, "unixSeconds"),
    };

    let mut mismatches = Vec::new();
    // Every case: same pattern, same context, same text and counter
    for case in &cases {
        let name = case.get("context").and_then(Value::as_str).unwrap_or_default();
        let pattern = case.get("pattern").and_then(Value::as_str).unwrap_or_default();
        let ctx = context(&corpus["contexts"][name], clock);
        let got = parse_name_pattern(pattern, &ctx, &mut SeededRandom::new(1)).unwrap_or_default();
        let want_text = case.get("text").and_then(Value::as_str).unwrap_or_default();
        let want_auto = int(case, "autoIncrementNumber");
        // Collect the mismatch instead of stopping at the first one
        if got.text != want_text || got.auto_increment_number != want_auto {
            mismatches.push(format!(
                "[{name}] {pattern:?}: want {want_text:?}/{want_auto}, got {:?}/{}",
                got.text, got.auto_increment_number
            ));
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} of {} differ:\n{}",
        mismatches.len(),
        cases.len(),
        mismatches.iter().take(25).cloned().collect::<Vec<_>>().join("\n")
    );
}
