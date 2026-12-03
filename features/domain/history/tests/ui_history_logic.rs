//! The decisions of the history windows without a screen: selection, filters, suggestions, item actions and keys.
//! Ported from `$TS packages/core` `selectRows`, `filterFromState`, `searchSuggestions`, `distinctValues`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::Key;
use sx_feature_history::model::{ItemDto, RowDto};
use sx_feature_history::ui::logic::{
    Action, Filters, Selection, action_for_key, actions_for, copy_text, date_text, distinct, grouped,
    launch_of, suggestion_pool,
};

fn row(id: i64, name: &str, url: &str) -> RowDto {
    RowDto {
        id,
        item: ItemDto {
            file_name: name.into(),
            file_path: format!("/pics/{name}"),
            url: url.into(),
            ..ItemDto::default()
        },
    }
}

/// Covers: [F-HIST-01] Ctrl toggles one row, Shift selects the range from the anchor, a plain click selects only it
#[test]
fn selection_follows_ctrl_and_shift() {
    let mut s = Selection::default();
    s.click(1, false, false, false);
    s.click(3, true, false, false);
    assert_eq!(s.items.iter().copied().collect::<Vec<_>>(), vec![1, 3]);
    // Ctrl on a selected row removes it
    s.click(1, true, false, false);
    assert_eq!(s.items.iter().copied().collect::<Vec<_>>(), vec![3]);
    // Shift ranges from the anchor (the last Ctrl-click, row 1)
    s.click(5, false, true, false);
    assert_eq!(s.items.iter().copied().collect::<Vec<_>>(), vec![1, 2, 3, 4, 5]);
    // A single-selection list ignores the modifiers
    s.click(0, true, true, true);
    assert_eq!(s.items.len(), 1);
}

/// Covers: [F-HIST-01] arrows stay inside the list; an empty list selects nothing
#[test]
fn arrows_stay_inside_the_list() {
    // An empty list selects nothing; steps are clamped to the first and last row
    let mut s = Selection::default();
    s.step(1, 0);
    assert!(s.items.is_empty());
    s.step(1, 3);
    assert_eq!(s.items.iter().next(), Some(&0));
    s.step(5, 3);
    assert_eq!(s.items.iter().next(), Some(&2));
    s.step(-9, 3);
    assert_eq!(s.items.iter().next(), Some(&0));
}

/// Covers: [F-HIST-01] a plain search word matches anywhere and in tags; wildcards stay as typed; dates need the switch
#[test]
fn filters_turn_into_query_params() {
    // A plain word becomes a wildcard search in names and tags; wildcards and the date switch are honoured
    let mut f = Filters {
        search: "shot".into(),
        ..Filters::default()
    };
    let p = f.params();
    assert_eq!(p.filename, "*shot*");
    assert!(p.search_in_tags);
    f.search = "a?c*".into();
    assert_eq!(f.params().filename, "a?c*");
    f.date_on = true;
    f.from = "2026-01-01".into();
    assert_eq!(f.params().from_date.as_deref(), Some("2026-01-01"));
    f.date_on = false;
    assert_eq!(f.params().from_date, None);
    // Reset keeps the search and the favourites switch
    f.favorites = true;
    f.url = "x".into();
    f.reset_advanced();
    assert_eq!(
        (f.search.as_str(), f.favorites, f.url.as_str()),
        ("a?c*", true, "")
    );
}

/// Covers: [F-HIST-04] the search box draws its suggestions from the file names and the tag values, once each, blanks left out
#[test]
fn the_suggestion_pool_lists_names_then_tag_values_once() {
    let mut tagged = row(1, "shot_1.png", "");
    tagged
        .item
        .tags
        .insert("WindowTitle".into(), Some("Notes".into()));
    tagged.item.tags.insert("Favorite".into(), None);
    let rows = [
        tagged,
        row(2, "shot_2.png", ""),
        // A repeated name and a nameless row add nothing
        row(3, "shot_1.png", ""),
        row(4, "", ""),
    ];
    assert_eq!(suggestion_pool(&rows), vec!["shot_1.png", "Notes", "shot_2.png"]);
    assert!(suggestion_pool(&[]).is_empty());
}

/// Covers: [F-HIST-05] the menu offers only what the row has; tag and rename need one row
#[test]
fn actions_follow_the_row() {
    // One row with a URL, one without; the menu follows what each row has
    // A selection of two rows loses the single-row actions
    let with_url = row(1, "a.png", "https://x/a.png");
    let bare = row(2, "b.png", "");
    let one = actions_for(&[&with_url], false);
    assert!(one.contains(&Action::OpenUrl) && one.contains(&Action::Rename));
    let none = actions_for(&[&bare], false);
    assert!(!none.contains(&Action::OpenUrl) && !none.contains(&Action::CopyUrl));
    let two = actions_for(&[&with_url, &bare], false);
    assert!(!two.contains(&Action::Rename) && !two.contains(&Action::EditTag));
    assert!(actions_for(&[], false).is_empty());
    // "Copy file name" has no extension, "with extension" keeps it, the folder is the parent path
    assert_eq!(copy_text(Action::CopyName, &[&with_url]).as_deref(), Some("a"));
    assert_eq!(
        copy_text(Action::CopyNameExt, &[&with_url]).as_deref(),
        Some("a.png")
    );
    assert_eq!(
        copy_text(Action::CopyFolder, &[&with_url]).as_deref(),
        Some("/pics")
    );
    assert_eq!(
        launch_of(Action::OpenFolder, &with_url),
        Some(("reveal", "/pics/a.png".to_owned()))
    );
    assert_eq!(launch_of(Action::OpenUrl, &bare), None);
}

/// Covers: [F-HIST-05] the shortcuts of the menu
#[test]
fn keys_map_to_actions() {
    // The shortcuts of the menu; an unmapped key does nothing
    assert_eq!(
        action_for_key(Key::Enter, false, false, false),
        Some(Action::OpenUrl)
    );
    assert_eq!(
        action_for_key(Key::Enter, true, false, false),
        Some(Action::OpenFile)
    );
    assert_eq!(
        action_for_key(Key::Enter, false, true, false),
        Some(Action::OpenFolder)
    );
    // Alt+Enter is not a shortcut
    assert_eq!(action_for_key(Key::Enter, false, false, true), None);
    assert_eq!(action_for_key(Key::C, true, true, false), Some(Action::CopyPath));
    assert_eq!(action_for_key(Key::C, true, false, false), Some(Action::CopyUrl));
    assert_eq!(action_for_key(Key::C, false, true, false), Some(Action::CopyFile));
    assert_eq!(
        action_for_key(Key::C, false, false, true),
        Some(Action::CopyImage)
    );
    assert_eq!(
        action_for_key(Key::Delete, false, false, false),
        Some(Action::Delete)
    );
    assert_eq!(
        action_for_key(Key::Delete, false, true, false),
        Some(Action::DeleteFile)
    );
    assert_eq!(action_for_key(Key::A, false, false, false), None);
}

/// Covers: [F-HIST-01] the title counts with thousands separators; the date column shows minutes
#[test]
fn text_helpers() {
    // Number grouping, the date column and the distinct values
    assert_eq!(grouped(1234567), "1,234,567");
    assert_eq!(grouped(12), "12");
    assert_eq!(date_text("2026-10-01T10:31:45"), "2026-10-01 10:31");
    let rows = [row(1, "a.png", ""), row(2, "b.png", "")];
    assert_eq!(distinct(&rows, |r| &r.item.file_name), vec!["a.png", "b.png"]);
}
