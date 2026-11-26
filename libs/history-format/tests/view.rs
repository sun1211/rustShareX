//! Ported from `$TS packages/core/test/history/window-model.test.ts` (filter state, helpers, image history rows,
//! viewer neighbours) plus edge cases. Window placement and local-time dates are UI/platform concerns and not ported here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashSet;

use sx_history_format::{
    DeleteSubject, HistoryFilter, HistoryFilterState, HistoryItem, HistoryRecord, ImageHistoryOptions,
    OpenKind, Tags, delete_subject, distinct_values, filter_from_state, history_type_icon,
    image_history_is_video, image_history_load_distance, image_history_open_kind, image_history_rows,
    image_history_visible_count, preview_neighbours, search_suggestions, tags_from_text, tags_to_text,
};

/// Shorthand for an owned optional string.
fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

/// A record with an id and an item.
fn row(id: i64, item: HistoryItem) -> HistoryRecord {
    HistoryRecord { id, item }
}

/// Ids of records.
fn ids(rows: &[HistoryRecord]) -> Vec<i64> {
    rows.iter().map(|r| r.id).collect()
}

/// Covers: [F-HIST-12][FS-17-02]
#[test]
fn filter_from_state_search_box_is_the_wildcard_and_advanced_name_wins() {
    // Start from the untouched dialog state
    let base = HistoryFilterState::default();
    let search = HistoryFilterState {
        search: "shot*".into(),
        ..base.clone()
    };
    assert_eq!(
        filter_from_state(&search, None),
        HistoryFilter {
            filename: s("shot*"),
            ..HistoryFilter::default()
        }
    );
    let both = HistoryFilterState {
        search: "shot*".into(),
        file_name: "other".into(),
        ..base.clone()
    };
    assert_eq!(filter_from_state(&both, None).filename.as_deref(), Some("other"));
    assert_eq!(filter_from_state(&base, None), HistoryFilter::default());
}

/// Covers: [F-HIST-12][FS-17-02]
#[test]
fn filter_from_state_advanced_filters_need_their_box_and_a_value() {
    // Start from the untouched dialog state
    let base = HistoryFilterState::default();
    let state = HistoryFilterState {
        type_on: true,
        item_type: "Image".into(),
        host_on: true,
        host: "imgur".into(),
        date_on: true,
        from: "2024-01-01".into(),
        ..base.clone()
    };
    let f = filter_from_state(&state, Some(500));
    assert_eq!(
        f,
        HistoryFilter {
            filter_type: true,
            item_type: s("Image"),
            filter_host: true,
            host: s("imgur"),
            filter_date: true,
            from_date: s("2024-01-01"),
            max_item_count: Some(500),
            ..HistoryFilter::default()
        }
    );
    let partial = HistoryFilterState {
        type_on: true,
        host: "x".into(),
        favorites: true,
        ..base.clone()
    };
    assert_eq!(
        filter_from_state(&partial, None),
        HistoryFilter {
            filter_favorites: true,
            ..HistoryFilter::default()
        }
    );
    let url = HistoryFilterState {
        url: "imgur.com".into(),
        ..base
    };
    assert_eq!(
        filter_from_state(&url, Some(0)),
        HistoryFilter {
            url: s("imgur.com"),
            ..HistoryFilter::default()
        }
    );
}

/// Covers: [F-HIST-12]
#[test]
fn icons_follow_the_data_type() {
    let icons: Vec<_> = [Some("Image"), Some("Text"), Some("URL"), Some("File"), None]
        .map(history_type_icon)
        .to_vec();
    assert_eq!(icons, vec!["image", "file-text", "link", "file", "file"]);
}

/// Covers: [F-HIST-12]
#[test]
fn tags_round_trip_as_key_value_lines() {
    let tags = tags_from_text("WindowTitle=Notepad\n\n Favorite \nTag = work ");
    assert_eq!(tags.get("WindowTitle"), Some(Some("Notepad")));
    assert_eq!(tags.get("Favorite"), Some(None));
    assert_eq!(tags.get("Tag"), Some(Some("work")));
    assert_eq!(
        tags_to_text(Some(&tags)),
        "WindowTitle=Notepad\nFavorite\nTag=work"
    );
    assert_eq!(tags_to_text(None), "");
    // CRLF lines, a value containing "=", and an empty value
    let more = tags_from_text("a=b=c\r\nd=\r\n");
    assert_eq!(more.get("a"), Some(Some("b=c")));
    assert_eq!(more.get("d"), Some(Some("")));
    assert!(tags_from_text("").is_empty());
}

/// Covers: [F-HIST-12]
#[test]
fn suggestions_are_names_and_tag_values_deduplicated_and_limited() {
    // One row carries a tag value that also matches
    let mut tags = Tags::new();
    tags.insert("WindowTitle", s("Notepad - shot"));
    let rows = [
        row(
            1,
            HistoryItem {
                file_name: s("Shot one.png"),
                tags: Some(tags),
                ..HistoryItem::default()
            },
        ),
        row(
            2,
            HistoryItem {
                file_name: s("Shot one.png"),
                ..HistoryItem::default()
            },
        ),
        row(
            3,
            HistoryItem {
                file_name: s("other.png"),
                ..HistoryItem::default()
            },
        ),
    ];
    assert_eq!(
        search_suggestions(&rows, "SHOT", 8),
        vec!["Shot one.png", "Notepad - shot"]
    );
    assert!(search_suggestions(&rows, "", 8).is_empty());
    assert!(search_suggestions(&rows, "   ", 8).is_empty());
    assert_eq!(search_suggestions(&rows, "o", 2).len(), 2);
    assert!(search_suggestions(&rows, "o", 0).is_empty());
}

/// Covers: [F-HIST-12]
#[test]
fn combo_values_are_distinct_non_empty_sorted_case_insensitively() {
    let host = |h: Option<&str>| HistoryItem {
        host: h.map(str::to_owned),
        ..HistoryItem::default()
    };
    let rows = [
        row(1, host(Some("imgur"))),
        row(2, host(Some("Dropbox"))),
        row(3, host(None)),
        row(4, host(Some("imgur"))),
        row(5, host(Some(""))),
    ];
    assert_eq!(
        distinct_values(&rows, |i| i.host.as_deref()),
        vec!["Dropbox", "imgur"]
    );
}

/// Covers: [F-HIST-07][F-HIST-12]
#[test]
fn delete_prompt_names_the_subject() {
    // One or many items, with or without their files
    assert_eq!(delete_subject(1, false), DeleteSubject::ThisItem);
    assert_eq!(delete_subject(1, true), DeleteSubject::ThisFile);
    assert_eq!(delete_subject(3, false), DeleteSubject::TheseItems);
    assert_eq!(delete_subject(3, true), DeleteSubject::TheseFiles);
    assert_eq!(delete_subject(0, false), DeleteSubject::TheseItems);
}

/// Six rows: png, mp4, txt, jpg, URL-only, webp.
fn image_rows() -> Vec<HistoryRecord> {
    let file = |t: &str, p: &str| HistoryItem {
        item_type: s(t),
        file_path: s(p),
        ..HistoryItem::default()
    };
    vec![
        row(1, file("Image", "/p/a.png")),
        row(2, file("File", "/p/clip.MP4")),
        row(3, file("Text", "/p/n.txt")),
        row(4, file("Image", "/p/b.jpg")),
        row(
            5,
            HistoryItem {
                item_type: s("URL"),
                url: s("https://x"),
                ..HistoryItem::default()
            },
        ),
        row(6, file("Image", "/p/c.webp")),
    ]
}

/// Covers: [F-HIST-11][FS-17-06][F-HIST-12]
#[test]
fn image_history_rows_filter_by_file_extension_and_existence() {
    let all: HashSet<i64> = (1..=6).collect();
    let run = |image_only, hide_missing, existing: &HashSet<i64>| {
        ids(&image_history_rows(
            &image_rows(),
            ImageHistoryOptions {
                image_only,
                hide_missing,
                existing,
            },
        ))
    };
    // .webp is not in the original's image list; the URL row has no file
    assert_eq!(run(true, false, &all), vec![1, 2, 4]);
    assert_eq!(run(false, false, &all), vec![1, 2, 3, 4, 6]);
    let some: HashSet<i64> = [2, 4].into();
    assert_eq!(run(true, true, &some), vec![2, 4]);
    // Nothing exists: everything is hidden; a blank path never shows
    assert!(run(false, true, &HashSet::new()).is_empty());
    let blank = [row(
        9,
        HistoryItem {
            file_path: s("   "),
            ..HistoryItem::default()
        },
    )];
    let opts = ImageHistoryOptions {
        image_only: false,
        hide_missing: false,
        existing: &all,
    };
    assert!(image_history_rows(&blank, opts).is_empty());
}

/// Covers: [F-HIST-11][F-HIST-12]
#[test]
fn image_history_batches_and_load_distance() {
    let counts: Vec<_> = [1, 2, 3, 4]
        .map(|pages| image_history_visible_count(25, 10, pages))
        .to_vec();
    assert_eq!(counts, vec![10, 20, 25, 25]);
    assert_eq!(image_history_visible_count(25, 0, 1), 25);
    // Boundary: no pages, no rows, and a huge page count that must not overflow
    assert_eq!(image_history_visible_count(25, 10, 0), 0);
    assert_eq!(image_history_visible_count(0, 10, 3), 0);
    assert_eq!(image_history_visible_count(25, usize::MAX, usize::MAX), 25);
    assert_eq!(
        [image_history_load_distance(80), image_history_load_distance(300)],
        [120, 300]
    );
}

/// Covers: [F-HIST-11][F-HIST-12]
#[test]
fn image_history_video_badge_follows_the_original_extension_list() {
    let flags: Vec<_> = image_rows()
        .iter()
        .map(|r| image_history_is_video(&r.item))
        .collect();
    assert_eq!(flags, vec![false, true, false, false, false, false]);
    let ogv = HistoryItem {
        file_path: s("/p/x.ogv"),
        ..HistoryItem::default()
    };
    assert!(image_history_is_video(&ogv));
    // The file name is used when there is no path
    let by_name = HistoryItem {
        file_name: s("y.webm"),
        ..HistoryItem::default()
    };
    assert!(image_history_is_video(&by_name));
    assert!(!image_history_is_video(&HistoryItem::default()));
}

/// Covers: [F-HIST-03][F-HIST-11][F-HIST-12]
#[test]
fn viewer_neighbours_are_a_window_of_201_clipped_at_the_ends() {
    let rows: Vec<i64> = (0..300).collect();
    assert_eq!(preview_neighbours(&rows, 5), (0..201).collect::<Vec<i64>>());
    let middle = preview_neighbours(&rows, 150);
    assert_eq!((middle[0], *middle.last().unwrap(), middle.len()), (50, 250, 201));
    // Original: start = index - 100, end = min(length, start + 201)
    let end = preview_neighbours(&rows, 299);
    assert_eq!((end[0], *end.last().unwrap(), end.len()), (199, 299, 101));
    // Out-of-range index and empty list do not panic
    assert!(preview_neighbours(&[], 0).is_empty());
    assert_eq!(preview_neighbours(&rows, 10_000).len(), 0);
}

/// Covers: [F-HIST-11][F-HIST-12]
#[test]
fn open_rule_pictures_viewer_text_and_video_open_others_ask() {
    let kinds: Vec<_> = [
        Some("/a/b.PNG"),
        Some("/a/n.txt"),
        Some("/a/v.mp4"),
        Some("/a/z.zip"),
        None,
        Some("/a.b/noext"),
        Some("C:\\a.b\\c"),
    ]
    .map(image_history_open_kind)
    .to_vec();
    assert_eq!(
        kinds,
        vec![
            OpenKind::Viewer,
            OpenKind::Open,
            OpenKind::Open,
            OpenKind::Ask,
            OpenKind::Ask,
            OpenKind::Ask,
            OpenKind::Ask
        ]
    );
}
