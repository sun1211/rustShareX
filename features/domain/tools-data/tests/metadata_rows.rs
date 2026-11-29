//! The row helpers of the metadata window.
//! Ported from: `$TS packages/ui-dom/test/metadata-window.test.tsx` (helper case).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_feature_tools_data::metadata::rows::{filter_rows, group_rows, is_url, rows_as_text};
use sx_metadata::MetadataValue;

/// The fixture rows of the `$TS` test.
fn rows() -> Vec<MetadataValue> {
    let row = |g: &str, t: &str, v: &str| MetadataValue {
        group: g.into(),
        tag: t.into(),
        value: v.into(),
    };
    vec![
        row("File", "File Name", "a.jpg"),
        row("File", "File Size", "12 KB"),
        row("EXIF", "Make", "ACME"),
        row("XMP", "Source", "https://example.com/x"),
    ]
}

/// Covers: [F-T-06][S-TOOL-12]
#[test]
fn filters_groups_and_formats_rows() {
    // Scenario: search by tag, blank search, search by value, grouping, copy text and URL detection
    let all = rows();
    let by_tag = filter_rows(&all, "make");
    assert_eq!(by_tag.len(), 1);
    assert_eq!(by_tag[0].tag, "Make");
    assert_eq!(filter_rows(&all, "  ").len(), 4);
    assert_eq!(filter_rows(&all, "example.com").len(), 1);
    let groups: Vec<(String, usize)> = group_rows(&all).into_iter().map(|(g, r)| (g, r.len())).collect();
    assert_eq!(
        groups,
        vec![("File".into(), 2), ("EXIF".into(), 1), ("XMP".into(), 1)]
    );
    assert_eq!(
        rows_as_text(&all[..2]),
        "File\tFile Name\ta.jpg\nFile\tFile Size\t12 KB"
    );
    assert!(is_url("https://a.b/c"));
    assert!(!is_url("see https://a.b"));
    assert!(!is_url("ftp://x"));
}
