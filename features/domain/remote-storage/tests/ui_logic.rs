//! The decisions of the browser window: menu entries, sorting clicks, navigation, name checks, delete wording, status.
//! Ported from: `$TS packages/ui-dom/test/remote-storage-browser.test.tsx` (menu, sort header, up, prompts, status bar).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_feature_remote_storage::model::{BrowserColumn, RemoteItem};
use sx_feature_remote_storage::ui::logic::{
    Action, NameError, Status, actions_for, can_go_up, date_text, delete_key, get_item_icon, is_enabled,
    next_sort, status_of, up_path, valid_name,
};
use sx_ui_kit::icons::Icon;

fn file(name: &str) -> RemoteItem {
    RemoteItem {
        name: name.into(),
        path: format!("/pics/{name}"),
        is_directory: false,
        size: Some(10),
        modified_ms: None,
    }
}

fn folder(name: &str) -> RemoteItem {
    RemoteItem {
        is_directory: true,
        size: None,
        ..file(name)
    }
}

/// Covers: [F-T-31]
#[test]
fn the_menu_offers_what_the_clicked_row_allows() {
    // A file can be downloaded and opened, a folder cannot
    let on_file = actions_for(Some(&file("a.png")));
    assert!(
        on_file.contains(&Action::Download)
            && on_file.contains(&Action::CopyUrl)
            && on_file.contains(&Action::OpenUrl)
    );
    let on_folder = actions_for(Some(&folder("old")));
    assert!(!on_folder.contains(&Action::Download) && !on_folder.contains(&Action::CopyUrl));
    assert!(on_folder.contains(&Action::Rename) && on_folder.contains(&Action::Delete));
    // The empty area only creates and uploads
    assert_eq!(actions_for(None), vec![Action::Upload, Action::CreateFolder]);
}

/// Covers: [F-T-31]
/// Ports: `$TS` `renderMenu`: View is enabled for `!isDirectory && isImageName(name)`, every other entry listed is enabled
#[test]
fn view_is_enabled_for_pictures_only() {
    // The six picture extensions, in any case, enable View
    for name in ["a.png", "a.JPG", "a.jpeg", "a.gif", "a.bmp", "A.WebP"] {
        assert!(is_enabled(Action::View, Some(&file(name))), "{name}");
    }
    // A text file, a name without an extension and a folder named like a picture do not
    for item in [file("a.txt"), file("png"), file("a.png.bak"), folder("x.png")] {
        assert!(!is_enabled(Action::View, Some(&item)), "{}", item.name);
    }
    // The empty area has no file to view
    assert!(!is_enabled(Action::View, None));
    // The other entries do not depend on the file's name
    assert!(is_enabled(Action::Download, Some(&file("a.txt"))));
    assert!(is_enabled(Action::CopyUrl, Some(&file("a.txt"))));
}

/// Covers: [F-T-31]
#[test]
fn a_header_click_sorts_by_it_and_a_second_click_flips_the_direction() {
    assert_eq!(
        next_sort((BrowserColumn::Name, true), BrowserColumn::Name),
        (BrowserColumn::Name, false)
    );
    assert_eq!(
        next_sort((BrowserColumn::Name, false), BrowserColumn::Size),
        (BrowserColumn::Size, true)
    );
}

/// Covers: [F-T-31]
#[test]
fn up_stops_at_the_providers_root_and_never_leaves_the_server_root() {
    assert!(can_go_up("/pics", "/pics/old"));
    assert_eq!(up_path("/pics", "/pics/old"), "/pics");
    // At the root of the account there is nothing above to show
    assert!(!can_go_up("/pics", "/pics"));
    // A bucket root is the empty path
    assert!(can_go_up("", "a/b"));
    assert_eq!(up_path("", "a/b"), "a");
    assert!(!can_go_up("", ""));
    assert!(!can_go_up("/", "/"));
}

/// Covers: [F-T-31]
#[test]
fn a_new_name_must_be_filled_without_slashes_and_not_taken() {
    // Empty, slash and taken names are refused; a free name is kept
    let items = [file("a.png"), folder("old")];
    assert_eq!(valid_name("  ", &items), Err(NameError::Empty));
    assert_eq!(valid_name("x/y", &items), Err(NameError::Slash));
    assert_eq!(valid_name("A.PNG", &items), Err(NameError::Exists));
    assert_eq!(valid_name("b.png", &items), Ok("b.png".to_owned()));
}

/// Covers: [F-T-31]
#[test]
fn the_delete_prompt_wording_follows_the_kind_and_the_content() {
    assert_eq!(delete_key(&file("a"), None), "rs-delete-file");
    assert_eq!(delete_key(&folder("d"), Some(false)), "rs-delete-folder");
    assert_eq!(delete_key(&folder("d"), Some(true)), "rs-delete-folder-full");
}

/// Covers: [F-T-31]
#[test]
fn the_status_bar_shows_loading_then_the_error_then_the_note_then_the_count() {
    // The text follows the order busy, error, note, count
    let items = [file("a"), folder("d")];
    assert_eq!(status_of(true, Some("x"), Some("n"), &items), Status::Loading);
    assert_eq!(
        status_of(false, Some("x"), Some("n"), &items),
        Status::Error("x".into())
    );
    assert_eq!(
        status_of(false, None, Some("n"), &items),
        Status::Note("n".into())
    );
    assert_eq!(
        status_of(false, None, None, &items),
        Status::Summary {
            files: 1,
            folders: 1,
            total: "10 B".into()
        }
    );
}

/// Covers: [F-T-31]
#[test]
fn the_modified_column_shows_the_utc_date_and_nothing_without_one() {
    // 2024-05-02 12:31:00 UTC
    assert_eq!(date_text(Some(1_714_653_060_000)), "2024-05-02 12:31");
    assert_eq!(date_text(Some(0)), "1970-01-01 00:00");
    assert_eq!(date_text(None), "");
}

/// Covers: [UI-S-06-04] a row's glyph says what it is: a folder, a picture by its name, or any other file
#[test]
fn a_row_shows_a_folder_a_picture_or_a_file_glyph() {
    assert_eq!(get_item_icon(&folder("old")), Icon::Folder);
    assert_eq!(get_item_icon(&file("b.PNG")), Icon::Image);
    assert_eq!(get_item_icon(&file("notes.txt")), Icon::File);
    // A folder named like a picture is still a folder
    assert_eq!(get_item_icon(&folder("x.png")), Icon::Folder);
}
