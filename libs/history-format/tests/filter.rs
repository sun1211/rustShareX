//! Ported from `$TS packages/core/test/testing/fakes-and-contracts.test.ts` (history filter semantics) plus edge cases.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_history_format::{HistoryFilter, HistoryItem, Tags, filter_history};

/// Shorthand for an owned optional string.
fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

/// The three `$TS` items: image with tags, video, favorite text.
fn items() -> Vec<HistoryItem> {
    // Tags keep insertion order
    let mut tags = Tags::new();
    tags.insert("Tag", s("holiday"));
    tags.insert("WindowTitle", s("Chrome"));
    let mut note = HistoryItem {
        file_name: s("note.txt"),
        date_time: s("2024-01-03T00:00:00"),
        item_type: s("Text"),
        host: s("Pastebin"),
        url: s("https://p/c"),
        ..HistoryItem::default()
    };
    note.set_favorite(true);
    vec![
        HistoryItem {
            file_name: s("Shot1.png"),
            date_time: s("2024-01-01T10:00:00"),
            item_type: s("Image"),
            host: s("Imgur.com"),
            url: s("https://i.imgur.com/a"),
            tags: Some(tags),
            ..HistoryItem::default()
        },
        HistoryItem {
            file_name: s("clip.mp4"),
            date_time: s("2024-01-02T23:59:59"),
            item_type: s("Video"),
            host: s("YouTube"),
            url: s("https://youtu.be/b"),
            ..HistoryItem::default()
        },
        note,
    ]
}

/// File names of a result.
fn names(items: &[HistoryItem]) -> Vec<&str> {
    items.iter().filter_map(|i| i.file_name.as_deref()).collect()
}

/// Covers: [F-HIST-12][FS-17-08]
#[test]
fn favorites_short_circuit_every_other_filter() {
    let f = HistoryFilter {
        filter_favorites: true,
        filename: s("nomatch"),
        filter_type: true,
        item_type: s("Image"),
        ..HistoryFilter::default()
    };
    assert_eq!(names(&filter_history(&items(), &f)), vec!["note.txt"]);
}

/// Covers: [F-HIST-12]
#[test]
fn type_is_case_insensitive_equality_host_and_url_are_contains() {
    // Helper: a type filter with the given text
    let by_type = |t: &str| HistoryFilter {
        filter_type: true,
        item_type: s(t),
        ..HistoryFilter::default()
    };
    assert_eq!(filter_history(&items(), &by_type("image")).len(), 1);
    assert_eq!(filter_history(&items(), &by_type("imag")).len(), 0);
    let host = HistoryFilter {
        filter_host: true,
        host: s("IMGUR"),
        ..HistoryFilter::default()
    };
    assert_eq!(filter_history(&items(), &host).len(), 1);
    let url = HistoryFilter {
        url: s("YOUTU.BE"),
        ..HistoryFilter::default()
    };
    assert_eq!(filter_history(&items(), &url).len(), 1);
}

/// Covers: [F-HIST-12][FS-17-08]
#[test]
fn file_name_wildcards_also_match_tag_values_when_search_in_tags() {
    let name = |p: &str| HistoryFilter {
        filename: s(p),
        ..HistoryFilter::default()
    };
    assert_eq!(filter_history(&items(), &name("shot?.png")).len(), 1);
    assert_eq!(filter_history(&items(), &name("*.mp4")).len(), 1);
    assert_eq!(filter_history(&items(), &name("holi*")).len(), 1);
    let no_tags = HistoryFilter {
        search_in_tags: Some(false),
        ..name("holi*")
    };
    assert_eq!(filter_history(&items(), &no_tags).len(), 0);
    // The dot is literal, not "any character"
    assert_eq!(filter_history(&items(), &name("a.b")).len(), 0);
}

/// Covers: [F-HIST-12]
#[test]
fn date_range_is_inclusive_by_day_and_max_count_is_last() {
    // A one-day range keeps everything on that day
    let day = HistoryFilter {
        filter_date: true,
        from_date: s("2024-01-02T00:00:00"),
        to_date: s("2024-01-02T00:00:00"),
        ..HistoryFilter::default()
    };
    assert_eq!(names(&filter_history(&items(), &day)), vec!["clip.mp4"]);
    let max = HistoryFilter {
        max_item_count: Some(2),
        ..HistoryFilter::default()
    };
    assert_eq!(filter_history(&items(), &max).len(), 2);
    let all = items();
    assert!(all[2].favorite());
    let mut off = all[2].clone();
    off.set_favorite(false);
    assert!(!off.favorite());
}

/// Covers: [F-HIST-12]
#[test]
fn filter_edge_cases() {
    // An empty filter and a zero maximum return everything
    assert_eq!(filter_history(&items(), &HistoryFilter::default()).len(), 3);
    let zero = HistoryFilter {
        max_item_count: Some(0),
        ..HistoryFilter::default()
    };
    assert_eq!(filter_history(&items(), &zero).len(), 3);
    // Empty input list
    assert!(filter_history::<HistoryItem>(&[], &HistoryFilter::default()).is_empty());
    // Empty text filters are ignored
    let empty = HistoryFilter {
        filename: s(""),
        url: s(""),
        ..HistoryFilter::default()
    };
    assert_eq!(filter_history(&items(), &empty).len(), 3);
    // A date filter without a from-date has an open start; without to-date an open end
    let open_start = HistoryFilter {
        filter_date: true,
        to_date: s("2024-01-01"),
        ..HistoryFilter::default()
    };
    assert_eq!(names(&filter_history(&items(), &open_start)), vec!["Shot1.png"]);
    let open_end = HistoryFilter {
        filter_date: true,
        from_date: s("2024-01-03"),
        ..HistoryFilter::default()
    };
    assert_eq!(names(&filter_history(&items(), &open_end)), vec!["note.txt"]);
    // Rows without a date never match a date filter
    let undated = [HistoryItem::default()];
    assert!(filter_history(&undated, &open_end).is_empty());
    // A regex-looking name is literal text
    let meta = HistoryFilter {
        filename: s("(Shot1"),
        ..HistoryFilter::default()
    };
    assert!(filter_history(&items(), &meta).is_empty());
    // Unanchored: a plain word matches inside the name, case-insensitively
    let inside = HistoryFilter {
        filename: s("HOT"),
        ..HistoryFilter::default()
    };
    assert_eq!(names(&filter_history(&items(), &inside)), vec!["Shot1.png"]);
    // `?` is exactly one character
    let one = HistoryFilter {
        filename: s("Shot1.pn?"),
        ..HistoryFilter::default()
    };
    assert_eq!(filter_history(&items(), &one).len(), 1);
    let two = HistoryFilter {
        filename: s("Shot1?.png"),
        ..HistoryFilter::default()
    };
    assert!(filter_history(&items(), &two).is_empty());
}
