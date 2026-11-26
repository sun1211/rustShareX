//! Pure rules of the history feature. Ported from: `$TS packages/core/test/services/history-service.test.ts` (statistics,
//! import planning) and `history-notification-clipboard.test.ts` (itemFor, favourites, tags), plus edge cases.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashSet;
use sx_feature_history::import::{ImportFile, iso_from_ms, plan_folder_import};
use sx_feature_history::model::{CompletionParams, DataType, RecordParams};
use sx_feature_history::rules::{item_for, set_tag, should_save, toggle_favorite, valid_file_name};
use sx_feature_history::stats::{file_extension, statistics};
use sx_platform::history_db::HistoryItem;

/// A history item with the fields the statistics read.
fn item(name: &str, date: &str, kind: &str, host: &str, process: &str) -> HistoryItem {
    let mut tags = std::collections::BTreeMap::new();
    // A blank process name is an absent tag.
    if !process.is_empty() {
        tags.insert("ProcessName".to_owned(), Some(process.to_owned()));
    }
    HistoryItem {
        file_name: name.into(),
        date_time: date.into(),
        item_type: kind.into(),
        host: host.into(),
        tags,
        ..HistoryItem::default()
    }
}

/// A finished task with a URL and capture context.
fn record() -> RecordParams {
    RecordParams {
        file_name: "shot.png".into(),
        file_path: Some("/pics/shot.png".into()),
        data_type: DataType::Image,
        date_time: "2024-03-09T12:00:00".into(),
        host: Some("example.com".into()),
        url: Some("https://i.example/shot.png".into()),
        thumbnail_url: None,
        deletion_url: None,
        shortened_url: None,
        window_title: Some("Chrome".into()),
        process_name: Some("chrome".into()),
        completion: CompletionParams {
            has_result: true,
            history_save_tasks: true,
            history_check_url: false,
            has_url: true,
        },
    }
}

/// Covers: [F-HIST-08][FS-17-04]
#[test]
fn statistics_count_by_type_year_extension_host_and_process() {
    // Five items; names ending in ")" are left out of the extensions; blanks are "(empty)".
    let items = [
        item("a.png", "2023-03-01T10:00:00.000Z", "Image", "Imgur", "chrome"),
        item("b.png", "2023-04-01T10:00:00.000Z", "Image", "Imgur", "chrome"),
        item("c.txt", "2024-01-01T10:00:00.000Z", "Text", "Pastebin", ""),
        item("d.tar.gz", "2024-02-01T10:00:00.000Z", "File", "", ""),
        item("e (1)", "2024-02-02T10:00:00.000Z", "File", "", "explorer"),
    ];
    let expected = [
        "History item counts:",
        "Total: 5",
        "Image: 2 (40%)",
        "File: 2 (40%)",
        "Text: 1 (20%)",
        "",
        "Yearly usages:",
        "2024: 3 (60%)",
        "2023: 2 (40%)",
        "",
        "File extensions:",
        "[2] png",
        "[1] txt",
        "[1] tar.gz",
        "",
        "Hosts:",
        "[2] Imgur",
        "[2] (empty)",
        "[1] Pastebin",
        "",
        "Process names:",
        "[2] chrome",
        "[2] (empty)",
        "[1] explorer",
    ]
    .join("\n");
    assert_eq!(statistics(&items), expected);
}

/// Covers: [F-HIST-08]
#[test]
fn extensions_follow_the_original_rule() {
    // Plain, double (tar joins the next part), none, hidden file.
    let got: Vec<String> = ["a.png", "a.tar.gz", "a.b.gz", "noext", ".hidden"]
        .iter()
        .map(|n| file_extension(n))
        .collect();
    assert_eq!(got, ["png", "tar.gz", "gz", "", "hidden"]);
}

/// Covers: [F-HIST-08]
#[test]
fn statistics_of_nothing_and_of_odd_dates() {
    // No items: only the headers and a zero total.
    assert!(statistics(&[]).starts_with("History item counts:\nTotal: 0\n"));
    // An item with no valid date counts as year 1, a zone offset moves it to the UTC year.
    let odd = [
        item("a.png", "", "Image", "", ""),
        item("b.png", "2023-12-31T23:30:00-05:00", "Image", "", ""),
    ];
    let text = statistics(&odd);
    assert!(text.contains("\n2024: 1 (50%)\n1: 1 (50%)\n"), "{text}");
}

/// Covers: [F-HIST-09][FS-17-05]
#[test]
fn import_plan_orders_by_write_time_and_types_by_extension() {
    let files = [
        ImportFile {
            path: "/p/z.png".into(),
            name: "z.png".into(),
            modified_ms: 3000,
        },
        ImportFile {
            path: "/p/a.txt".into(),
            name: "a.txt".into(),
            modified_ms: 1000,
        },
        ImportFile {
            path: "/p/sub/m.jpg".into(),
            name: "m.jpg".into(),
            modified_ms: 2000,
        },
        ImportFile {
            path: "/p/data.bin".into(),
            name: "data.bin".into(),
            modified_ms: 500,
        },
    ];
    let none = HashSet::new();
    let all: Vec<(String, String)> = plan_folder_import(&files, &none, false)
        .into_iter()
        .map(|i| (i.file_name, i.item_type))
        .collect();
    let expect: Vec<(String, String)> = [
        ("data.bin", "File"),
        ("a.txt", "Text"),
        ("m.jpg", "Image"),
        ("z.png", "Image"),
    ]
    .iter()
    .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
    .collect();
    assert_eq!(all, expect);
    // Images only.
    let images: Vec<String> = plan_folder_import(&files, &none, true)
        .into_iter()
        .map(|i| i.file_name)
        .collect();
    assert_eq!(images, ["m.jpg", "z.png"]);
    // A known path is skipped whatever its case.
    let known: HashSet<String> = ["/P/A.TXT".to_owned()].into_iter().collect();
    let rest: Vec<String> = plan_folder_import(&files, &known, false)
        .into_iter()
        .map(|i| i.file_name)
        .collect();
    assert_eq!(rest, ["data.bin", "m.jpg", "z.png"]);
    // The row carries the path and the write time as ISO text.
    let second = plan_folder_import(&files, &none, false);
    assert_eq!(
        second
            .get(1)
            .map(|i| (i.file_path.as_str(), i.date_time.as_str())),
        Some(("/p/a.txt", "1970-01-01T00:00:01.000Z"))
    );
}

/// Covers: [F-HIST-09]
#[test]
fn iso_text_of_epoch_milliseconds() {
    assert_eq!(iso_from_ms(0), "1970-01-01T00:00:00.000Z");
    // A leap day and a fraction.
    assert_eq!(iso_from_ms(1_709_210_096_789), "2024-02-29T12:34:56.789Z");
    // Century rule: 2100 is not a leap year, so 1 March follows 28 February.
    assert_eq!(iso_from_ms(4_107_542_400_000), "2100-03-01T00:00:00.000Z");
}

/// Covers: [F-TASK-04][FS-17-01]
#[test]
fn save_decision_needs_a_result_the_setting_and_with_check_url_a_url() {
    let on = CompletionParams {
        has_result: true,
        history_save_tasks: true,
        history_check_url: false,
        has_url: true,
    };
    assert!(should_save(&on));
    // Each refusal on its own.
    assert!(!should_save(&CompletionParams {
        history_save_tasks: false,
        ..on
    }));
    assert!(!should_save(&CompletionParams {
        has_result: false,
        ..on
    }));
    assert!(!should_save(&CompletionParams {
        history_check_url: true,
        has_url: false,
        ..on
    }));
    // With the check on and a URL present the row is saved.
    assert!(should_save(&CompletionParams {
        history_check_url: true,
        ..on
    }));
}

/// Covers: [F-TASK-04][F-HIST-02]
#[test]
fn item_for_maps_type_context_tags_and_omits_missing_urls() {
    let image = item_for(&record());
    assert_eq!(image.item_type, "Image");
    assert_eq!(image.file_path, "/pics/shot.png");
    assert_eq!(image.tags.get("WindowTitle"), Some(&Some("Chrome".to_owned())));
    assert_eq!(image.tags.get("ProcessName"), Some(&Some("chrome".to_owned())));
    // Absent URLs stay empty, and empty context strings add no tag.
    assert_eq!(image.deletion_url, "");
    let text = item_for(&RecordParams {
        data_type: DataType::Text,
        window_title: Some(String::new()),
        ..record()
    });
    assert_eq!(text.item_type, "Text");
    assert!(!text.tags.contains_key("WindowTitle"));
    assert_eq!(
        item_for(&RecordParams {
            data_type: DataType::File,
            ..record()
        })
        .item_type,
        "File"
    );
}

/// Covers: [F-HIST-06][F-HIST-02]
#[test]
fn favourite_and_tag_edits_keep_the_other_tags() {
    let mut row = item_for(&record());
    toggle_favorite(&mut row);
    // The favourite tag has no value.
    assert_eq!(row.tags.get("Favorite"), Some(&None));
    toggle_favorite(&mut row);
    assert!(!row.tags.contains_key("Favorite"));
    // A custom tag is set, replaced and cleared; WindowTitle stays.
    set_tag(&mut row, Some("holiday"));
    assert_eq!(row.tags.get("Tag"), Some(&Some("holiday".to_owned())));
    set_tag(&mut row, Some("work"));
    assert_eq!(row.tags.get("Tag"), Some(&Some("work".to_owned())));
    set_tag(&mut row, Some(""));
    assert!(!row.tags.contains_key("Tag"));
    set_tag(&mut row, Some("x"));
    set_tag(&mut row, None);
    assert!(!row.tags.contains_key("Tag"));
    assert!(row.tags.contains_key("WindowTitle"));
}

/// Covers: [F-HIST-06]
#[test]
fn a_new_file_name_is_one_plain_name() {
    assert!(valid_file_name("c.png"));
    assert!(valid_file_name("a b (1).png"));
    // Empty, dot names, separators and NUL are refused.
    for bad in ["", ".", "..", "a/b.png", "..\\x.png", "../x", "a\0b"] {
        assert!(!valid_file_name(bad), "{bad:?}");
    }
}
