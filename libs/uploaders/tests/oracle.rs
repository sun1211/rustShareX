//! Replays the `$TS` uploader corpora (`fixtures/oracle/uploaders/*.json`, generator `oracle-export-uploaders.test.ts`).
//! Each row is one `$TS` call and its result; the Rust function must answer the same.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use serde_json::Value;
use sx_uploaders::destinations::common::{
    basic_auth_header, combine_url, force_prefix, has_url_prefix, last_segment_of,
};
use sx_uploaders::destinations::text::pastebin_syntax;
use sx_uploaders::destinations::xml::xml_text;
use sx_uploaders::file_types::{
    extension_of, file_name_without_extension, is_image_file_name, is_text_file_name, is_video_file_name,
};
use sx_uploaders::filters::{
    UploaderFilter, format_filter_extensions, is_valid_filter, match_uploader_filter, parse_filter_extensions,
};
use sx_uploaders::registry::{UPLOADER_META, UploaderStatus, resolve_filter_destination};

const REGISTRY: &str = include_str!("../../../fixtures/oracle/uploaders/registry.json");
const FILES: &str = include_str!("../../../fixtures/oracle/uploaders/files.json");
const HELPERS: &str = include_str!("../../../fixtures/oracle/uploaders/helpers.json");

/// The text of a JSON string.
fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}

/// The strings of a JSON array.
fn strings(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|x| s(x).to_owned()).collect()
}

/// A filter from its parts.
fn filter(uploader: &str, extensions: Vec<String>) -> UploaderFilter {
    UploaderFilter {
        uploader: uploader.to_owned(),
        extensions,
    }
}

/// Covers: [F-DST-001]
#[test]
fn registry_table_matches_ts() {
    let corpus: Value = serde_json::from_str(REGISTRY).unwrap();
    let rows = corpus["rows"].as_array().unwrap();
    // Same number of destinations
    assert_eq!(rows.len(), UPLOADER_META.len());
    // Every row equals the Rust record at the same position
    // Every row equals the Rust record at the same position
    for (row, meta) in rows.iter().zip(UPLOADER_META.iter()) {
        let r = row.as_array().unwrap();
        // The status word of the Rust enum
        let status = match meta.status {
            UploaderStatus::Live => "live",
            UploaderStatus::Dead => "dead",
            UploaderStatus::Unknown => "unknown",
        };
        let needs = serde_json::to_value(meta.needs).unwrap();
        assert_eq!(s(&r[0]), meta.id);
        assert_eq!(s(&r[1]), meta.kind.name(), "{}", meta.id);
        assert_eq!(s(&r[2]), meta.name, "{}", meta.id);
        assert_eq!(s(&r[3]), meta.label, "{}", meta.id);
        assert_eq!(s(&r[4]), meta.feature, "{}", meta.id);
        assert_eq!(s(&r[5]), meta.card, "{}", meta.id);
        assert_eq!(s(&r[6]), status, "{}", meta.id);
        assert_eq!(r[7], needs, "{}", meta.id);
        assert_eq!(r[8].as_i64().unwrap() == 1, meta.https, "{}", meta.id);
        assert_eq!(r[9].as_i64().unwrap() == 1, meta.redirect, "{}", meta.id);
        assert_eq!(r[10].as_i64().unwrap() == 1, meta.custom, "{}", meta.id);
    }
    // Filter destination names resolve the same
    for row in corpus["filterNames"].as_array().unwrap() {
        let found = resolve_filter_destination(Some(s(&row[0]))).map(|m| m.id);
        assert_eq!(found, row[1].as_str(), "{}", row[0]);
    }
    // An absent name resolves to nothing, like `$TS`
    assert_eq!(
        resolve_filter_destination(None).map(|m| m.id),
        corpus["emptyFilter"].as_str()
    );
}

/// Covers: [F-DST-001]
#[test]
fn file_types_and_filters_match_ts() {
    let corpus: Value = serde_json::from_str(FILES).unwrap();
    // File name classification
    for row in corpus["names"].as_array().unwrap() {
        let name = s(&row[0]);
        assert_eq!(extension_of(name), s(&row[1]), "ext {name:?}");
        assert_eq!(is_image_file_name(name) as i64, row[2], "image {name:?}");
        assert_eq!(is_text_file_name(name) as i64, row[3], "text {name:?}");
        assert_eq!(is_video_file_name(name) as i64, row[4], "video {name:?}");
        assert_eq!(file_name_without_extension(name), s(&row[5]), "stem {name:?}");
    }
    // Extension list parsing and formatting
    for row in corpus["filters"].as_array().unwrap() {
        let text = s(&row["text"]);
        let parsed = parse_filter_extensions(text);
        assert_eq!(parsed, strings(&row["parsed"]), "parse {text:?}");
        assert_eq!(
            format_filter_extensions(&filter("Imgur", parsed)),
            s(&row["formatted"]),
            "format {text:?}"
        );
    }
    // Every extension list against every file name
    for row in corpus["valid"].as_array().unwrap() {
        let f = filter("Imgur", strings(&row[0]));
        let name = s(&row[1]);
        assert_eq!(
            is_valid_filter(&f, name) as i64,
            row[2],
            "valid {:?} {name:?}",
            row[0]
        );
    }
    // The first matching filter names the destination
    let table: Vec<UploaderFilter> = corpus["table"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| filter(s(&f["uploader"]), strings(&f["extensions"])))
        .collect();
    // Each name resolves to the same destination
    for row in corpus["matched"].as_array().unwrap() {
        let name = s(&row[0]);
        let found = match_uploader_filter(&table, name).map(|(_, d)| d.id);
        assert_eq!(found, row[1].as_str(), "match {name:?}");
    }
}

/// Covers: [F-DST-001]
#[test]
fn url_helpers_match_ts() {
    let corpus: Value = serde_json::from_str(HELPERS).unwrap();
    // URL prefix checks
    for row in corpus["hasPrefix"].as_array().unwrap() {
        assert_eq!(has_url_prefix(s(&row[0])) as i64, row[1], "has {:?}", row[0]);
    }
    // Forced prefixes
    for row in corpus["forcePrefix"].as_array().unwrap() {
        assert_eq!(
            force_prefix(s(&row[0]), s(&row[1])),
            s(&row[2]),
            "force {:?} {:?}",
            row[0],
            row[1]
        );
    }
    // Last path segments
    for row in corpus["lastSegment"].as_array().unwrap() {
        assert_eq!(last_segment_of(s(&row[0])), s(&row[1]), "last {:?}", row[0]);
    }
    // Joined URLs
    for row in corpus["combine"].as_array().unwrap() {
        assert_eq!(
            combine_url(s(&row[0]), s(&row[1])),
            s(&row[2]),
            "combine {:?}",
            (&row[0], &row[1])
        );
    }
    // Basic authentication headers
    for row in corpus["basicAuth"].as_array().unwrap() {
        let (name, value) = basic_auth_header(s(&row[0]), s(&row[1]));
        assert_eq!(name, "Authorization");
        assert_eq!(value, s(&row[2]), "auth {:?}", (&row[0], &row[1]));
    }
}

/// Covers: [F-DST-001]
#[test]
fn base58_xml_and_syntaxes_match_ts() {
    let corpus: Value = serde_json::from_str(HELPERS).unwrap();
    // Base58 of byte strings
    for row in corpus["base58"].as_array().unwrap() {
        let bytes: Vec<u8> = row[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b.as_u64().unwrap() as u8)
            .collect();
        assert_eq!(sx_http_codec::base58::encode(&bytes), s(&row[1]), "{bytes:?}");
    }
    let xml = "<root><a>1</a><b x=\"y\"><c>deep</c><c>second</c></b><e/><t>  spaced  </t></root>";
    // XPath text; a `$TS` throw (bad expression) is "no value" in Rust
    for row in corpus["xml"].as_array().unwrap() {
        // A `$TS` throw is a marker object; anything else is the text or null
        let expected = if row[1].is_object() { None } else { row[1].as_str() };
        assert_eq!(
            xml_text(xml, s(&row[0])).as_deref(),
            expected,
            "xpath {:?}",
            row[0]
        );
    }
    // Broken XML gives nothing
    for row in corpus["xmlBroken"].as_array().unwrap() {
        assert_eq!(xml_text(s(&row[0]), "/a"), None, "broken {:?}", row[0]);
    }
    // The Pastebin syntax list
    let expected = corpus["syntaxes"].as_array().unwrap();
    let actual = pastebin_syntax::list();
    assert_eq!(actual.len(), expected.len());
    // Name and value of every entry
    for (a, e) in actual.iter().zip(expected) {
        assert_eq!((a.name.as_str(), a.value.as_str()), (s(&e[0]), s(&e[1])));
    }
}
