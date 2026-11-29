//! The browser model. Ported from: `$TS packages/core/test/features/remote-storage-model.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_feature_remote_storage::model::{
    child_path, filter_items, format_size, parent_folder, sort_items, summary_of,
};
use sx_feature_remote_storage::{BrowserColumn, RemoteItem};

fn item(name: &str, is_directory: bool, size: Option<u64>, modified_ms: Option<u64>) -> RemoteItem {
    RemoteItem {
        name: name.into(),
        path: format!("/{name}"),
        is_directory,
        size,
        modified_ms,
    }
}

fn items() -> Vec<RemoteItem> {
    vec![
        item("b.txt", false, Some(500), Some(30)),
        item("Docs", true, None, Some(10)),
        item("a.png", false, Some(3000), Some(20)),
        item("archive", true, None, Some(40)),
    ]
}

fn names(list: &[RemoteItem]) -> Vec<&str> {
    list.iter().map(|i| i.name.as_str()).collect()
}

/// Covers: [F-T-31][S-DEST-07]
/// Ports: remote-storage-model#1
#[test]
fn sorts_folders_before_files_and_by_the_chosen_column_in_either_direction() {
    // Name ascending and descending: the direction applies inside each group
    assert_eq!(
        names(&sort_items(&items(), BrowserColumn::Name, true)),
        ["archive", "Docs", "a.png", "b.txt"]
    );
    assert_eq!(
        names(&sort_items(&items(), BrowserColumn::Name, false)),
        ["Docs", "archive", "b.txt", "a.png"]
    );
    // Size: folders count as 0 and fall back to the name
    assert_eq!(
        names(&sort_items(&items(), BrowserColumn::Size, true)),
        ["archive", "Docs", "b.txt", "a.png"]
    );
    // Modified date
    assert_eq!(
        names(&sort_items(&items(), BrowserColumn::Modified, true)),
        ["Docs", "archive", "a.png", "b.txt"]
    );
}

/// Covers: [F-T-31][S-DEST-07]
/// Ports: remote-storage-model#2
#[test]
fn filters_by_name_without_regard_to_case_and_an_empty_text_keeps_everything() {
    assert_eq!(names(&filter_items(&items(), "DOC")), ["Docs"]);
    // Blank text keeps all four
    assert_eq!(filter_items(&items(), "  ").len(), 4);
    assert!(filter_items(&items(), "zzz").is_empty());
}

/// Covers: [F-T-31][S-DEST-07]
/// Ports: remote-storage-model#3
#[test]
fn formats_sizes_in_binary_steps() {
    let k = 1024_u64;
    let got: Vec<String> = [0, 1023, 1024, 1536, 5 * k * k, 3 * k * k * k, 5 * k.pow(5)]
        .map(format_size)
        .to_vec();
    assert_eq!(
        got,
        [
            "0 B",
            "1023 B",
            "1.0 KB",
            "1.5 KB",
            "5.0 MB",
            "3.0 GB",
            "5120.0 TB"
        ]
    );
}

/// Covers: [F-T-31][S-DEST-07]
/// Ports: remote-storage-model#4
#[test]
fn finds_the_parent_folder_and_builds_child_paths_for_server_paths_and_bucket_keys() {
    let parents: Vec<String> = ["/a/b/c", "/a", "/", "a/b", "a", ""].map(parent_folder).to_vec();
    assert_eq!(parents, ["/a/b", "/", "/", "a", "", ""]);
    let children = [
        child_path("/", "x"),
        child_path("/a/", "x"),
        child_path("", "x"),
        child_path("a/b", "x"),
    ];
    assert_eq!(children, ["/x", "/a/x", "x", "a/b/x"]);
}

/// Covers: [F-T-31][S-DEST-07]
/// Ports: remote-storage-model#5
#[test]
fn summarises_files_folders_and_the_total_size_of_the_files() {
    let s = summary_of(&items());
    assert_eq!((s.files, s.folders, s.total_bytes), (2, 2, 3500));
}
