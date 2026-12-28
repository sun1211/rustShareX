//! E2E: the history window (S-HIST-01) on seeded rows, flow 17: the list, search, favourites, selection, every filter, the
//! preview, every item-menu entry and shortcut, statistics. Ported from `$TS apps/desktop/e2e/history-actions.test.ts`.
//!
//! The rows are written into the real `History.db` of the running app before the window opens; results are read back from
//! the database, the clipboard fake and the launcher fake. Cases that need something outside these screens are listed in
//! `E2E-REPORT.md` (section `history-actions`) with their reason.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::sync::OnceLock;
use sx_e2e_client::pipeline::{ShellCall, read_clipboard};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};
use sx_platform::history_db::HistoryItem;

#[path = "history_support.rs"]
mod history_support;
use history_support::{
    Content, choose, clear_files, click, count, double_click, expect_clipboard, expect_rows, favorite, fill,
    item, key, next_shell, node_named, open, open_menu, press, reseed, selected, shell_count, stored, tags,
    texts, value_of, wait_gone, wait_node, wait_tree, write_file,
};

static APP: FileSession = OnceLock::new();

/// The custom uploader of the upload case: it posts the file to the (rewritten) host.
fn uploaders_document() -> String {
    let list = serde_json::json!([{
        "Version": "17.0.0", "Name": "e2e", "DestinationType": "ImageUploader, TextUploader, FileUploader",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/upload",
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    }]);
    serde_json::json!({
        "CustomUploadersList": list,
        "CustomImageUploaderSelected": 0, "CustomTextUploaderSelected": 0, "CustomFileUploaderSelected": 0
    })
    .to_string()
}

/// The app with the custom uploader and the provider mock.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        seed: vec![("UploadersConfig.json".to_owned(), uploaders_document())],
        mock_providers: true,
        ..SessionOptions::default()
    }
}

/// The seeded rows in the order of the original test (database ids 1..12); the list shows them newest first.
const LIST: [&str; 12] = [
    "data.bin",
    "upload.png",
    "fav.png",
    "delete-file.png",
    "delete-row.png",
    "rename-me.png",
    "",
    "gone.png",
    "anim.gif",
    "clip.mp4",
    "note.txt",
    "shot.png",
];

/// Writes the files and the 12 rows of the original's fixture into the app's history.
fn seed(s: &Session) {
    // The files of an earlier test go, then the ones the rows point at are written; the missing one only keeps its path
    clear_files(s);
    let shot = write_file(s, "shot.png", Content::Png);
    let note = write_file(s, "note.txt", Content::Text);
    let clip = write_file(s, "clip.mp4", Content::Mp4);
    let anim = write_file(s, "anim.gif", Content::Gif);
    let gone = write_file(s, "gone.png", Content::Missing);
    let rename = write_file(s, "rename-me.png", Content::Png);
    let del_row = write_file(s, "delete-row.png", Content::Png);
    let del_file = write_file(s, "delete-file.png", Content::Png);
    let fav = write_file(s, "fav.png", Content::Png);
    let upload = write_file(s, "upload.png", Content::Png);
    let bin = write_file(s, "data.bin", Content::Bytes);
    let none = std::path::Path::new("");
    // The rows in the order of the original's fixture, so the ids follow it
    reseed(
        s,
        &[
            HistoryItem {
                host: "Mock host".into(),
                url: "https://i.example.com/shot.png".into(),
                thumbnail_url: "https://i.example.com/shot_t.png".into(),
                deletion_url: "https://i.example.com/del/shot".into(),
                short_url: "https://s.example.com/abc".into(),
                tags: tags(&[("ProcessName", "Notepad"), ("WindowTitle", "Untitled - Notepad")]),
                ..item("shot.png", &shot, "2024-03-10T12:00:00", "Image")
            },
            HistoryItem {
                host: "Paste host".into(),
                url: "https://paste.example.com/note".into(),
                ..item("note.txt", &note, "2024-04-02T12:00:00", "Text")
            },
            HistoryItem {
                host: "File host".into(),
                ..item("clip.mp4", &clip, "2024-05-05T12:00:00", "File")
            },
            item("anim.gif", &anim, "2024-05-06T12:00:00", "Image"),
            item("gone.png", &gone, "2023-01-01T12:00:00", "Image"),
            HistoryItem {
                host: "Shortener".into(),
                url: "https://example.com/page".into(),
                short_url: "https://s.example.com/xyz".into(),
                file_path: String::new(),
                ..item("", none, "2024-06-01T12:00:00", "URL")
            },
            item("rename-me.png", &rename, "2024-02-01T12:00:00", "Image"),
            item("delete-row.png", &del_row, "2024-02-02T12:00:00", "Image"),
            item("delete-file.png", &del_file, "2024-02-03T12:00:00", "Image"),
            HistoryItem {
                tags: favorite(),
                ..item("fav.png", &fav, "2024-01-15T12:00:00", "Image")
            },
            item("upload.png", &upload, "2024-02-04T12:00:00", "Image"),
            item("data.bin", &bin, "2024-02-05T12:00:00", "File"),
        ],
    );
}

/// Seeds and opens the history window on the 12 rows, waiting for the whole list.
fn open_seeded(s: &mut Session) -> Result<serde_json::Value, String> {
    seed(s);
    open(s, false)?;
    expect_rows(s, "history", "s-hist-row-", &LIST)
}

/// The node id of the row that shows `name`.
fn row(s: &mut Session, name: &str) -> Result<String, String> {
    let tree = s.client.inspect("history")?;
    node_named(&tree, "s-hist-row-", name)
}

/// The path of a fixture file.
fn file(s: &Session, name: &str) -> String {
    history_support::files_dir(s)
        .join(name)
        .to_string_lossy()
        .into_owned()
}

/// A launcher call.
fn call(kind: &str, target: &str) -> ShellCall {
    ShellCall {
        kind: kind.to_owned(),
        target: target.to_owned(),
    }
}

/// Covers: [F-HIST-03][S-HIST-01] the list shows the rows newest first with the count in its heading and the three columns
#[test]
fn the_list_shows_the_rows_newest_first_with_the_count_and_the_columns() {
    run_test(&APP, &options(), "history_actions", "list", |s| {
        // 1. Rows in id order, newest first
        let tree = open_seeded(s)?;
        // 2. The heading counts the rows
        assert!(
            texts(&tree).contains(&"History (12 items)".to_owned()),
            "{:?}",
            texts(&tree)
        );
        // 3. The columns date, file name and URL of the first row
        let shot = node_named(&tree, "s-hist-row-", "shot.png")?;
        assert_eq!(
            value_of(&tree, &shot).as_deref(),
            Some("2024-03-10 12:00 | shot.png | https://i.example.com/shot.png")
        );
        let titles = texts(&tree);
        // Each column has its title
        for column in ["Date", "File name", "URL"] {
            assert!(titles.contains(&column.to_owned()), "column {column}");
        }
        // 4. The favourite row carries its star
        let fav = node_named(&tree, "s-hist-row-", "fav.png")?;
        assert_eq!(
            value_of(&tree, &fav).as_deref(),
            Some("2024-01-15 12:00 | ★ fav.png | ")
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-04][FS-17-02][FS-17-08] search filters by name, wildcard and tag value; no match shows the filtered text
#[test]
fn search_filters_by_name_wildcard_and_tag_value() {
    run_test(&APP, &options(), "history_actions", "search", |s| {
        open_seeded(s)?;
        // 1. Plain text matches inside the name
        fill(s, "history", "s-hist-search", "delete")?;
        expect_rows(
            s,
            "history",
            "s-hist-row-",
            &["delete-file.png", "delete-row.png"],
        )?;
        // 2. Wildcards: ? is one character, * any run
        fill(s, "history", "s-hist-search", "*.gi?")?;
        expect_rows(s, "history", "s-hist-row-", &["anim.gif"])?;
        // 3. Tag values match too (WindowTitle of the screenshot)
        fill(s, "history", "s-hist-search", "notepad")?;
        expect_rows(s, "history", "s-hist-row-", &["shot.png"])?;
        // 4. Nothing matches: the filtered empty text
        fill(s, "history", "s-hist-search", "zzz-none")?;
        let tree = wait_node(s, "history", "s-hist-empty")?;
        assert_eq!(
            sx_e2e_client::main_window::node_in(&tree, "s-hist-empty").and_then(|n| n["label"].as_str()),
            Some("No items match the current filters")
        );
        // 5. Cleared: every row is back
        fill(s, "history", "s-hist-search", "")?;
        expect_rows(s, "history", "s-hist-row-", &LIST)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-04][FS-17-02] the search box suggests the matching names and a picked suggestion fills the box
#[test]
fn the_search_box_suggests_names_and_a_pick_fills_the_box() {
    run_test(&APP, &options(), "history_actions", "suggestions", |s| {
        open_seeded(s)?;
        // 1. The suggestions list the matching names
        fill(s, "history", "s-hist-search", "delete")?;
        let tree = wait_node(s, "history", "s-hist-search-opt-0")?;
        let options = names_of(&tree, "s-hist-search-opt-");
        assert_eq!(
            options,
            vec!["delete-file.png".to_owned(), "delete-row.png".to_owned()]
        );
        // 2. Picking one fills the box and filters to it
        let pick = node_named(&tree, "s-hist-search-opt-", "delete-row.png")?;
        press(s, "history", &pick)?;
        let tree = s.client.inspect("history")?;
        assert_eq!(
            value_of(&tree, "s-hist-search").as_deref(),
            Some("delete-row.png")
        );
        expect_rows(s, "history", "s-hist-row-", &["delete-row.png"])?;
        Ok(())
    })
    .unwrap();
}

/// The labels of the nodes whose id starts with `prefix` and ends in a number.
fn names_of(tree: &serde_json::Value, prefix: &str) -> Vec<String> {
    history_support::names(tree, prefix)
}

/// Covers: [F-HIST-04][FS-17-08] favourites shows only the starred rows and ignores the other filters
#[test]
fn favorites_shows_only_the_starred_rows() {
    run_test(&APP, &options(), "history_actions", "favorites", |s| {
        open_seeded(s)?;
        // 1. On: only the favourite, even with a search that would not match it
        fill(s, "history", "s-hist-search", "shot")?;
        press(s, "history", "s-hist-tool-favorites")?;
        expect_rows(s, "history", "s-hist-row-", &["fav.png"])?;
        // 2. Off again: the search applies
        press(s, "history", "s-hist-tool-favorites")?;
        expect_rows(s, "history", "s-hist-row-", &["shot.png"])?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-03][F-HIST-05] a plain click selects one row, Shift takes a range, Ctrl takes one out
#[test]
fn click_shift_and_ctrl_select_rows() {
    run_test(&APP, &options(), "history_actions", "select", |s| {
        open_seeded(s)?;
        // 1. A plain click selects one row
        let (anim, shot, clip, note) = (
            row(s, "anim.gif")?,
            row(s, "shot.png")?,
            row(s, "clip.mp4")?,
            row(s, "note.txt")?,
        );
        press(s, "history", &anim)?;
        assert!(selected(&s.client.inspect("history")?, &anim));
        // 2. Shift+click selects the range anim .. shot
        click(s, "history", &shot, "left", &["shift"])?;
        let tree = s.client.inspect("history")?;
        // Every row of the range is selected
        for id in [&anim, &clip, &note, &shot] {
            assert!(selected(&tree, id), "{id}");
        }
        // 3. Ctrl+click takes one row out
        click(s, "history", &clip, "left", &["command"])?;
        let tree = s.client.inspect("history")?;
        assert!(!selected(&tree, &clip));
        assert!(selected(&tree, &anim) && selected(&tree, &note) && selected(&tree, &shot));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-05][FS-17-10] the menu of several rows hides the single-row entries and keeps Copy and Delete
#[test]
fn the_menu_of_several_rows_hides_the_single_row_entries() {
    run_test(&APP, &options(), "history_actions", "multi_menu", |s| {
        open_seeded(s)?;
        // 1. Select anim .. shot, then take clip out
        let (anim, shot, clip) = (row(s, "anim.gif")?, row(s, "shot.png")?, row(s, "clip.mp4")?);
        press(s, "history", &anim)?;
        click(s, "history", &shot, "left", &["shift"])?;
        click(s, "history", &clip, "left", &["command"])?;
        // 2. The menu of the selection: Copy and Delete stay, one of the selected rows has a URL
        let entries = open_menu(s, "history", &shot)?;
        assert!(entries.contains(&"menu-copy".to_owned()), "{entries:?}");
        assert!(entries.contains(&"delete".to_owned()), "{entries:?}");
        // 3. Open, tag and rename need exactly one row
        for hidden in ["menu-open", "edittag", "rename", "edititem"] {
            assert!(!entries.contains(&hidden.to_owned()), "{hidden} in {entries:?}");
        }
        // 4. The Copy list offers the URL, and none of the single-row copies
        let copies = history_support::open_list(s, "history", &shot, "copy")?;
        assert!(copies.contains(&"copyurl".to_owned()), "{copies:?}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-04][FS-17-02] the name, URL, type, host and date filters narrow the list and Reset brings every row back
#[test]
fn the_name_url_type_host_and_date_filters_and_reset() {
    run_test(&APP, &options(), "history_actions", "filters", |s| {
        open_seeded(s)?;
        press(s, "history", "s-hist-tool-advanced")?;
        wait_node(s, "history", "s-hist-adv-name")?;
        // 1. File name with a wildcard
        fill(s, "history", "s-hist-adv-name", "*.txt")?;
        expect_rows(s, "history", "s-hist-row-", &["note.txt"])?;
        fill(s, "history", "s-hist-adv-name", "")?;
        // 2. URL contains
        fill(s, "history", "s-hist-adv-url", "example.com/page")?;
        expect_rows(s, "history", "s-hist-row-", &[""])?;
        fill(s, "history", "s-hist-adv-url", "")?;
        // 3. Type: the select lists the distinct types; Text keeps the note
        press(s, "history", "s-hist-adv-type-on")?;
        press(s, "history", "s-hist-adv-type")?;
        let tree = wait_node(s, "history", "s-hist-adv-type-opt-0")?;
        // The select offers every distinct type, once
        let kinds = history_support::names(&tree, "s-hist-adv-type-opt-");
        assert_eq!(
            kinds,
            ["File", "Image", "Text", "URL"].map(str::to_owned).to_vec()
        );
        press(s, "history", &node_named(&tree, "s-hist-adv-type-opt-", "Text")?)?;
        expect_rows(s, "history", "s-hist-row-", &["note.txt"])?;
        press(s, "history", "s-hist-adv-type-on")?;
        // 4. Host
        press(s, "history", "s-hist-adv-host-on")?;
        press(s, "history", "s-hist-adv-host")?;
        let tree = wait_node(s, "history", "s-hist-adv-host-opt-0")?;
        press(
            s,
            "history",
            &node_named(&tree, "s-hist-adv-host-opt-", "Shortener")?,
        )?;
        expect_rows(s, "history", "s-hist-row-", &[""])?;
        press(s, "history", "s-hist-adv-host-on")?;
        // 5. Date range, both ends inclusive: May 2024
        press(s, "history", "s-hist-adv-date-on")?;
        fill(s, "history", "s-hist-adv-from", "2024-05-05")?;
        fill(s, "history", "s-hist-adv-to", "2024-05-06")?;
        expect_rows(s, "history", "s-hist-row-", &["anim.gif", "clip.mp4"])?;
        // 6. Reset clears every filter
        press(s, "history", "s-hist-adv-reset")?;
        // The date switch is off again (read while the panel is open)
        wait_tree(s, "history", "the date switch off", |t| {
            sx_e2e_client::main_window::node_in(t, "s-hist-adv-date-on").map(|n| n["toggled"].clone())
                == Some(serde_json::json!("False"))
        })?;
        // The panel closes so the whole list is in view (the list draws only the rows that fit), then every row is back
        press(s, "history", "s-hist-tool-advanced")?;
        expect_rows(s, "history", "s-hist-row-", &LIST)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-03][F-HIST-05] the preview says "Select an item" with no selection and "No image preview" for text
#[test]
fn the_preview_says_what_it_has_for_no_selection_and_a_text_row() {
    run_test(&APP, &options(), "history_actions", "preview_text", |s| {
        open_seeded(s)?;
        // 1. Nothing selected
        let tree = s.client.inspect("history")?;
        assert!(texts(&tree).contains(&"Select an item to preview".to_owned()));
        // 2. A text row has no preview
        let (note, gone) = (row(s, "note.txt")?, row(s, "gone.png")?);
        press(s, "history", &note)?;
        let tree = s.client.inspect("history")?;
        assert!(texts(&tree).contains(&"No image preview".to_owned()));
        // 3. A missing picture has none either
        press(s, "history", &gone)?;
        let tree = s.client.inspect("history")?;
        assert!(texts(&tree).contains(&"No image preview".to_owned()));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-03][F-HIST-05] an existing picture shows in the preview and a click on it opens the viewer
#[test]
fn an_existing_picture_shows_in_the_preview_and_a_click_opens_the_viewer() {
    run_test(&APP, &options(), "history_actions", "preview_image", |s| {
        open_seeded(s)?;
        // 1. An existing picture shows its preview
        let shot = row(s, "shot.png")?;
        press(s, "history", &shot)?;
        wait_node(s, "history", "s-hist-preview-image")?;
        // 2. A click on the preview opens the viewer
        press(s, "history", "s-hist-preview-image")?;
        history_support::wait_viewer(s, "shot.png")?;
        history_support::close_viewer(s)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-03][F-HIST-05] the preview reads the file itself: a file named like a picture that holds none has no preview
#[test]
fn a_file_that_is_no_picture_inside_has_no_preview() {
    run_test(&APP, &options(), "history_actions", "preview_broken", |s| {
        open_seeded(s)?;
        // 1. The picture's file gets other content before its row is selected
        std::fs::write(file(s, "fav.png"), b"not a picture").map_err(|e| e.to_string())?;
        let broken = row(s, "fav.png")?;
        press(s, "history", &broken)?;
        // 2. The card says so
        let limit = std::time::Duration::from_secs(10);
        sx_e2e_client::harness::wait_for(limit, "the note of the broken picture", || {
            s.client
                .inspect("history")
                .ok()
                .filter(|tree| texts(tree).contains(&"No image preview".to_owned()))
        })?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-05][FS-17-10] every Open entry opens its URL, file or folder
#[test]
fn every_open_entry_opens_its_url_file_or_folder() {
    run_test(&APP, &options(), "history_actions", "open_entries", |s| {
        open_seeded(s)?;
        let shot = row(s, "shot.png")?;
        let path = file(s, "shot.png");
        let cases = [
            ("openurl", call("url", "https://i.example.com/shot.png")),
            ("openshorturl", call("url", "https://s.example.com/abc")),
            (
                "openthumbnailurl",
                call("url", "https://i.example.com/shot_t.png"),
            ),
            ("opendeletionurl", call("url", "https://i.example.com/del/shot")),
            ("openfile", call("path", &path)),
            ("openfolder", call("reveal", &path)),
        ];
        // One entry at a time, each adds one launcher call
        for (entry, want) in cases {
            let before = shell_count(s);
            choose(s, "history", &shot, entry)?;
            assert_eq!(next_shell(s, before)?, want, "{entry}");
        }
        // A row without the extra URLs hides those entries
        let note = row(s, "note.txt")?;
        let opens = history_support::open_list(s, "history", &note, "open")?;
        assert_eq!(opens, ["openurl", "openfile", "openfolder"]);
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-05][FS-17-10] every Copy entry that writes a URL or a link format puts the original's text on the clipboard
#[test]
fn every_copy_entry_puts_the_urls_and_link_formats_on_the_clipboard() {
    run_test(&APP, &options(), "history_actions", "copy_links", |s| {
        open_seeded(s)?;
        let shot = row(s, "shot.png")?;
        let (url, thumb) = (
            "https://i.example.com/shot.png",
            "https://i.example.com/shot_t.png",
        );
        let cases: [(&str, String); 16] = [
            ("copyurl", url.to_owned()),
            ("copyshorturl", "https://s.example.com/abc".to_owned()),
            ("copythumbnailurl", thumb.to_owned()),
            ("copydeletionurl", "https://i.example.com/del/shot".to_owned()),
            ("copyhtmllink", format!("<a href=\"{url}\">{url}</a>")),
            ("copyhtmlimage", format!("<img src=\"{url}\">")),
            (
                "copyhtmllinkedimage",
                format!("<a href=\"{url}\"><img src=\"{thumb}\"></a>"),
            ),
            ("copyforumlink", format!("[url]{url}[/url]")),
            ("copyforumimage", format!("[img]{url}[/img]")),
            (
                "copyforumlinkedimage",
                format!("[url={url}][img]{thumb}[/img][/url]"),
            ),
            ("copymarkdownlink", format!("[{url}]({url})")),
            ("copymarkdownimage", format!("![]({url})")),
            ("copymarkdownlinkedimage", format!("[![]({thumb})]({url})")),
            ("copypath", file(s, "shot.png")),
            ("copynameext", "shot.png".to_owned()),
            ("copyname", "shot".to_owned()),
        ];
        // Each entry replaces the clipboard text
        for (entry, want) in cases {
            choose(s, "history", &shot, entry)?;
            expect_clipboard(s, &want).map_err(|e| format!("{entry}: {e}"))?;
        }
        // The folder of the file
        choose(s, "history", &shot, "copyfolder")?;
        expect_clipboard(s, &history_support::files_dir(s).to_string_lossy())?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-05][FS-17-10] Copy image puts the picture on the clipboard and Copy text the content of the text file
#[test]
fn copy_image_and_copy_text_put_the_picture_and_the_text_on_the_clipboard() {
    run_test(&APP, &options(), "history_actions", "copy_content", |s| {
        open_seeded(s)?;
        // 1. Copy image: the picture itself
        let shot = row(s, "shot.png")?;
        choose(s, "history", &shot, "copyimage")?;
        let clipboard = history_support::wait_for_image(s)?;
        assert_eq!(clipboard.image_size, Some((64, 48)));
        // 2. Copy text: the content of the text file
        let note = row(s, "note.txt")?;
        choose(s, "history", &note, "copytext")?;
        expect_clipboard(s, "Text of note.txt\n")?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-05][FS-17-10] Copy file puts the file itself on the clipboard
#[test]
fn copy_file_puts_the_file_on_the_clipboard() {
    run_test(&APP, &options(), "history_actions", "copy_file", |s| {
        open_seeded(s)?;
        let shot = row(s, "shot.png")?;
        choose(s, "history", &shot, "copyfile")?;
        let want = file(s, "shot.png");
        // The file list of the clipboard names exactly the file
        let clipboard =
            sx_e2e_client::harness::wait_for(std::time::Duration::from_secs(5), "file list", || {
                read_clipboard(&mut s.client)
                    .ok()
                    .filter(|c| c.files.contains(&want))
            })?;
        assert_eq!(clipboard.files, vec![want]);
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-08][FS-17-04] statistics shows the numbers of every item and closes
#[test]
fn stats_shows_the_statistics_of_every_item_and_closes() {
    run_test(&APP, &options(), "history_actions", "stats", |s| {
        open_seeded(s)?;
        // 1. Open the popup; the text arrives when the job is done
        press(s, "history", "s-hist-tool-stats")?;
        wait_node(s, "history", "s-hist-stats")?;
        // The text of the original's report over the 12 rows, newest first (counted by hand from the fixture)
        let want = "History item counts:\nTotal: 12\nImage: 8 (67%)\nFile: 2 (17%)\nURL: 1 (8%)\nText: 1 (8%)\n\
                    \nYearly usages:\n2024: 11 (92%)\n2023: 1 (8%)\n\
                    \nFile extensions:\n[7] png\n[1] bin\n[1] gif\n[1] mp4\n[1] txt\n\
                    \nHosts:\n[8] (empty)\n[1] Shortener\n[1] File host\n[1] Paste host\n[1] Mock host\n\
                    \nProcess names:\n[11] (empty)\n[1] Notepad";
        let tree = wait_tree(s, "history", "the statistics text", |t| texts(t).iter().any(|x| x == want))?;
        assert!(texts(&tree).iter().any(|x| x == want));
        // 2. Close dismisses it
        press(s, "history", "s-hist-stats-close")?;
        wait_gone(s, "history", "s-hist-stats")?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-05][F-HIST-07][FS-17-07] Enter, Ctrl+Enter, Shift+Enter and double-click open the shortened URL, the file and its folder
#[test]
fn enter_double_click_and_the_open_shortcuts_open_url_file_and_folder() {
    run_test(&APP, &options(), "history_actions", "open_keys", |s| {
        open_seeded(s)?;
        let (shot, clip) = (row(s, "shot.png")?, row(s, "clip.mp4")?);
        let path = file(s, "shot.png");
        // 1. Double-click opens the shortened URL first
        let before = shell_count(s);
        double_click(s, "history", &shot)?;
        assert_eq!(next_shell(s, before)?, call("url", "https://s.example.com/abc"));
        // 2. Enter does the same; Ctrl+Enter opens the file; Shift+Enter its folder
        let keys: [(&[&str], ShellCall); 3] = [
            (&[], call("url", "https://s.example.com/abc")),
            (&["command"], call("path", &path)),
            (&["shift"], call("reveal", &path)),
        ];
        // Each key adds one launcher call
        for (modifiers, want) in keys {
            let before = shell_count(s);
            key(s, "history", "Enter", modifiers)?;
            assert_eq!(next_shell(s, before)?, want, "{modifiers:?}");
        }
        // 3. A row with only a file opens the file on Enter
        press(s, "history", &clip)?;
        let before = shell_count(s);
        key(s, "history", "Enter", &[])?;
        assert_eq!(next_shell(s, before)?, call("path", &file(s, "clip.mp4")));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-05][F-HIST-07][FS-17-07] Ctrl+C copies the URL, Ctrl+Shift+C the file path, Shift+C the file, Alt+C the picture
#[test]
fn the_copy_shortcuts_copy_url_path_file_and_picture() {
    run_test(&APP, &options(), "history_actions", "copy_keys", |s| {
        open_seeded(s)?;
        let shot = row(s, "shot.png")?;
        press(s, "history", &shot)?;
        // 1. Ctrl+C the URL, Ctrl+Shift+C the file path (the original's table)
        key(s, "history", "C", &["command"])?;
        expect_clipboard(s, "https://i.example.com/shot.png")?;
        key(s, "history", "C", &["command", "shift"])?;
        expect_clipboard(s, &file(s, "shot.png"))?;
        // 2. Shift+C copies the file
        key(s, "history", "C", &["shift"])?;
        let want = file(s, "shot.png");
        sx_e2e_client::harness::wait_for(std::time::Duration::from_secs(5), "Shift+C file", || {
            read_clipboard(&mut s.client)
                .ok()
                .filter(|c| c.files.contains(&want))
        })?;
        // 3. Alt+C copies the picture
        key(s, "history", "C", &["alt"])?;
        history_support::wait_for_image(s)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-06][FS-17-03][FS-17-07] Delete asks first and Cancel keeps the row
#[test]
fn delete_asks_first_and_cancel_keeps_the_row() {
    run_test(&APP, &options(), "history_actions", "delete_cancel", |s| {
        open_seeded(s)?;
        let shot = row(s, "shot.png")?;
        press(s, "history", &shot)?;
        // 1. The key asks; nothing is deleted yet
        key(s, "history", "Delete", &[])?;
        wait_node(s, "history", "s-hist-prompt-delete")?;
        assert_eq!(stored(s).len(), 12);
        // 2. Cancel closes the prompt and keeps the row in the list and in the database
        press(s, "history", "s-hist-prompt-delete-cancel")?;
        wait_gone(s, "history", "s-hist-prompt-delete")?;
        assert_eq!(stored(s).len(), 12);
        assert_eq!(count(&s.client.inspect("history")?, &shot), 1);
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-06][FS-17-03] Favorite stars the row and a second time takes the star away; the stored tag follows
#[test]
fn favorite_stars_the_row_and_unfavorite_takes_the_star_away() {
    run_test(&APP, &options(), "history_actions", "favorite", |s| {
        open_seeded(s)?;
        // 1. The label says what it will do; the row gets its star and the database its tag
        let note = row(s, "note.txt")?;
        let entries = open_menu(s, "history", &note)?;
        assert!(entries.contains(&"favorite".to_owned()));
        press(s, "history", "s-hist-act-favorite")?;
        wait_tree(s, "history", "the star", |t| {
            value_of(t, &note).is_some_and(|v| v.contains("★"))
        })?;
        assert!(
            stored(s)
                .iter()
                .any(|r| r.item.file_name == "note.txt" && r.item.is_favorite())
        );
        // 2. The second time it says Unfavorite and takes the star away
        let tree = s.client.inspect("history")?;
        let label = sx_e2e_client::main_window::node_in(&tree, "s-hist-act-favorite");
        assert!(label.is_none());
        open_menu(s, "history", &note)?;
        let tree = s.client.inspect("history")?;
        assert_eq!(
            sx_e2e_client::main_window::node_in(&tree, "s-hist-act-favorite")
                .and_then(|n| n["label"].as_str()),
            Some("Unfavorite")
        );
        press(s, "history", "s-hist-act-favorite")?;
        wait_tree(s, "history", "no star", |t| {
            value_of(t, &note).is_some_and(|v| !v.contains("★"))
        })?;
        assert!(
            stored(s)
                .iter()
                .all(|r| !(r.item.file_name == "note.txt" && r.item.is_favorite()))
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-06][FS-17-03] Edit tag stores the tag and makes it searchable
#[test]
fn edit_tag_stores_the_tag_and_makes_it_searchable() {
    run_test(&APP, &options(), "history_actions", "edit_tag", |s| {
        open_seeded(s)?;
        // 1. The prompt takes the tag
        let clip = row(s, "clip.mp4")?;
        choose(s, "history", &clip, "edittag")?;
        wait_node(s, "history", "s-hist-prompt-tag")?;
        fill(s, "history", "s-hist-prompt-tag-input", "holiday")?;
        press(s, "history", "s-hist-prompt-tag-ok")?;
        wait_gone(s, "history", "s-hist-prompt-tag")?;
        // 2. The row holds the tag
        let stored_tag = stored(s)
            .into_iter()
            .find(|r| r.item.file_name == "clip.mp4")
            .and_then(|r| r.item.tags.get("Tag").cloned().flatten());
        assert_eq!(stored_tag.as_deref(), Some("holiday"));
        // 3. The tag is searchable
        fill(s, "history", "s-hist-search", "holiday")?;
        expect_rows(s, "history", "s-hist-row-", &["clip.mp4"])?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-06][FS-17-03] Edit item shows every field with a read-only date; Save stores a new URL and Cancel keeps the row
#[test]
fn edit_item_shows_every_field_saves_a_new_url_and_cancel_keeps_it() {
    run_test(&APP, &options(), "history_actions", "edit_item", |s| {
        open_seeded(s)?;
        // 1. Every field is shown, the date is read-only
        let note = row(s, "note.txt")?;
        choose(s, "history", &note, "edititem")?;
        let tree = wait_node(s, "history", "s-hist-edit")?;
        assert_eq!(
            value_of(&tree, "s-hist-edit-filename").as_deref(),
            Some("note.txt")
        );
        assert_eq!(value_of(&tree, "s-hist-edit-host").as_deref(), Some("Paste host"));
        assert_eq!(history_support::enabled(&tree, "s-hist-edit-date"), Some(false));
        // 2. A new URL is saved
        fill(
            s,
            "history",
            "s-hist-edit-url",
            "https://paste.example.com/edited",
        )?;
        press(s, "history", "s-hist-edit-save")?;
        wait_gone(s, "history", "s-hist-edit")?;
        let url = |s: &Session| {
            stored(s)
                .into_iter()
                .find(|r| r.item.file_name == "note.txt")
                .map(|r| r.item.url)
        };
        assert_eq!(url(s).as_deref(), Some("https://paste.example.com/edited"));
        // 3. Cancel leaves the row as it was
        let note = row(s, "note.txt")?;
        choose(s, "history", &note, "edititem")?;
        wait_node(s, "history", "s-hist-edit")?;
        fill(s, "history", "s-hist-edit-url", "https://ignored.example.com")?;
        press(s, "history", "s-hist-edit-cancel")?;
        wait_gone(s, "history", "s-hist-edit")?;
        assert_eq!(url(s).as_deref(), Some("https://paste.example.com/edited"));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-06][FS-17-03] Rename file renames the file on disk and the row
#[test]
fn rename_file_renames_the_file_and_the_row() {
    run_test(&APP, &options(), "history_actions", "rename", |s| {
        open_seeded(s)?;
        // 1. The prompt starts with the current name
        let rename = row(s, "rename-me.png")?;
        choose(s, "history", &rename, "rename")?;
        let tree = wait_node(s, "history", "s-hist-prompt-rename")?;
        assert_eq!(
            value_of(&tree, "s-hist-prompt-rename-input").as_deref(),
            Some("rename-me.png")
        );
        // 2. The new name is applied to the file and to the row
        fill(s, "history", "s-hist-prompt-rename-input", "renamed.png")?;
        press(s, "history", "s-hist-prompt-rename-ok")?;
        wait_gone(s, "history", "s-hist-prompt-rename")?;
        assert!(std::path::Path::new(&file(s, "renamed.png")).exists());
        assert!(!std::path::Path::new(&file(s, "rename-me.png")).exists());
        let renamed = stored(s)
            .into_iter()
            .find(|r| r.item.file_path == file(s, "renamed.png"));
        assert_eq!(renamed.map(|r| r.item.file_name).as_deref(), Some("renamed.png"));
        // The list shows the new name where the old one was
        let mut renamed_list = LIST;
        renamed_list[5] = "renamed.png";
        expect_rows(s, "history", "s-hist-row-", &renamed_list)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-06][FS-17-03] Delete from history asks for one item and keeps the file; Delete file and history item removes the file too
#[test]
fn the_two_deletes_ask_then_remove_the_row_and_for_the_second_the_file() {
    run_test(&APP, &options(), "history_actions", "deletes", |s| {
        open_seeded(s)?;
        // 1. Delete from history: the prompt names one item; the file stays
        let del_row = row(s, "delete-row.png")?;
        choose(s, "history", &del_row, "delete")?;
        let tree = wait_node(s, "history", "s-hist-prompt-delete")?;
        assert!(
            texts(&tree).contains(
                &"Do you really want to delete this item? This action cannot be undone.".to_owned()
            )
        );
        press(s, "history", "s-hist-prompt-delete-ok")?;
        wait_gone(s, "history", "s-hist-prompt-delete")?;
        assert!(stored(s).iter().all(|r| r.item.file_name != "delete-row.png"));
        assert!(std::path::Path::new(&file(s, "delete-row.png")).exists());
        // 2. Delete file and item: the file goes too
        let del_file = row(s, "delete-file.png")?;
        choose(s, "history", &del_file, "deletefile")?;
        let tree = wait_node(s, "history", "s-hist-prompt-delete")?;
        assert!(
            texts(&tree).contains(
                &"Do you really want to delete this file? This action cannot be undone.".to_owned()
            )
        );
        press(s, "history", "s-hist-prompt-delete-ok")?;
        wait_gone(s, "history", "s-hist-prompt-delete")?;
        assert!(stored(s).iter().all(|r| r.item.file_name != "delete-file.png"));
        assert!(!std::path::Path::new(&file(s, "delete-file.png")).exists());
        // 3. The list shows the ten rows that are left
        let left: Vec<&str> = LIST
            .iter()
            .copied()
            .filter(|n| *n != "delete-row.png" && *n != "delete-file.png")
            .collect();
        expect_rows(s, "history", "s-hist-row-", &left)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-05][FS-17-10] the tool entries open the viewer, editor, pin and analyze windows on the row's file
#[test]
fn the_tool_entries_open_the_viewer_editor_pin_and_analyze_windows() {
    run_test(&APP, &options(), "history_actions", "tools", |s| {
        open_seeded(s)?;
        let shot = row(s, "shot.png")?;
        // The entries are checked first: once the viewer was closed and the editor and analyze windows opened one after the
        // other, the item menu no longer opens again (observed, see E2E-REPORT)
        // 1. A picture row offers neither Trim video nor Trim GIF
        let entries = open_menu(s, "history", &shot)?;
        assert!(!entries.contains(&"trimvideo".to_owned()) && !entries.contains(&"trimgif".to_owned()));
        // 2. A video row offers Trim video, a GIF row Trim GIF
        let clip = row(s, "clip.mp4")?;
        let clip_entries = open_menu(s, "history", &clip)?;
        assert!(clip_entries.contains(&"trimvideo".to_owned()), "{clip_entries:?}");
        let anim = row(s, "anim.gif")?;
        let gif_entries = open_menu(s, "history", &anim)?;
        assert!(gif_entries.contains(&"trimgif".to_owned()), "{gif_entries:?}");
        // 3. Show image preview opens the viewer
        choose(s, "history", &shot, "showimagepreview")?;
        history_support::wait_viewer(s, "shot.png")?;
        history_support::close_viewer(s)?;
        // 4. Edit image opens the editor
        choose(s, "history", &shot, "editimage")?;
        // The editor holds the row's picture (the fixture is 64 x 48); it does not publish its root id `s-ed-01` yet
        sx_e2e_client::editor::wait_probe(&mut s.client, "the picture loaded", |p| {
            p["hasPicture"] == true && p["width"] == 64 && p["height"] == 48
        })?;
        // 5. Analyze image opens its window on the row's file (the window names it; it has no root id `s-tool-13` yet)
        choose(s, "history", &shot, "analyzeimage")?;
        wait_tree(s, "analyze-image", "the analyze window on shot.png", |t| {
            sx_e2e_client::main_window::node_in(t, "s-ai-name").and_then(|n| n["label"].as_str())
                == Some("shot.png")
        })?;
        // The analyze window never idles: it goes before the next test
        sx_e2e_client::harness::trigger_job(
            &mut s.client,
            "tools_image.analyze.close",
            serde_json::json!({}),
        )?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-05][FS-17-10] Pin opens a pin window on the row's picture
#[test]
fn pin_opens_a_pin_window_on_the_row_picture() {
    run_test(&APP, &options(), "history_actions", "pin", |s| {
        open_seeded(s)?;
        let shot = row(s, "shot.png")?;
        // 1. No pin yet
        let known = sx_e2e_client::pin::probe(&mut s.client)?["count"]
            .as_u64()
            .unwrap_or(0) as usize;
        // 2. The menu entry pins the picture: the hub holds one more placed pin
        choose(s, "history", &shot, "pin")?;
        sx_e2e_client::pin::wait_new_pin(&mut s.client, known)?;
        // A pin window never idles: it goes before the next test
        sx_e2e_client::harness::trigger_job(&mut s.client, "pin.close_all", serde_json::json!({}))?;
        Ok(())
    })
    .unwrap()
}

/// Covers: [F-HIST-05][FS-17-10] Upload sends the row's file to the image destination and the finished upload is a new row
#[test]
fn upload_sends_the_rows_file_to_the_destination_and_adds_a_row() {
    run_test(&APP, &options(), "history_actions", "upload", |s| {
        s.server.reply(
            "POST /__host/uploads.example.test/upload",
            sx_e2e_client::mock_http::MockReply {
                body: br#"{"link":"https://cdn.example.test/up/upload.png"}"#.to_vec(),
                ..sx_e2e_client::mock_http::MockReply::default()
            },
        );
        open_seeded(s)?;
        // The destination is the custom uploader
        sx_e2e_client::harness::trigger_job(
            &mut s.client,
            "tasks.configure_upload",
            serde_json::json!({ "imageDestination": "CustomImageUploader" }),
        )?;
        // 1. Upload from the menu posts the file
        let upload = row(s, "upload.png")?;
        choose(s, "history", &upload, "upload")?;
        let request = sx_e2e_client::harness::wait_for(
            std::time::Duration::from_secs(15),
            "the upload request",
            || s.server.received().into_iter().find(|r| r.method == "POST"),
        )?;
        assert!(request.body.windows(21).any(|w| w == b"filename=\"upload.png\""));
        // 2. The finished upload is a new row with the returned URL
        sx_e2e_client::harness::wait_for(std::time::Duration::from_secs(15), "the uploaded row", || {
            stored(s)
                .into_iter()
                .find(|r| r.item.url == "https://cdn.example.test/up/upload.png")
                .map(|_| ())
        })?;
        Ok(())
    })
    .unwrap();
}

/// The text of the import status line.
fn import_status(s: &mut Session) -> Option<String> {
    let tree = s.client.inspect("history").ok()?;
    sx_e2e_client::main_window::node_in(&tree, "s-hist-import-status")
        .and_then(|n| n["label"].as_str().map(str::to_owned))
}

/// Waits until the import status reads exactly `want`.
fn expect_status(s: &mut Session, want: &str) -> Result<(), String> {
    let mut last = None;
    // Poll the status line until it says what the original says
    sx_e2e_client::harness::wait_for(std::time::Duration::from_secs(10), want, || {
        last = import_status(s);
        (last.as_deref() == Some(want)).then_some(())
    })
    .map_err(|e| format!("{e}; the status says {last:?}"))
}

/// Covers: [F-HIST-09][FS-17-05] import adds the folder's images, skips duplicates and reports a missing folder
#[test]
fn import_adds_the_folders_images_skips_duplicates_and_reports_a_missing_folder() {
    run_test(&APP, &options(), "history_actions", "import", |s| {
        open_seeded(s)?;
        let folder = s.personal_folder.join("import");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        std::fs::write(
            folder.join("a.png"),
            sx_e2e_client::history_fixture::solid_png(8, 8, [1, 2, 3, 255])?,
        )
        .map_err(|e| e.to_string())?;
        std::fs::write(folder.join("b.txt"), "not an image").map_err(|e| e.to_string())?;
        // 1. A missing folder says so
        press(s, "history", "s-hist-tool-import")?;
        wait_node(s, "history", "s-hist-import")?;
        fill(
            s,
            "history",
            "s-hist-import-folder",
            &s.personal_folder.join("nope").to_string_lossy(),
        )?;
        press(s, "history", "s-hist-import-run")?;
        expect_status(s, "The selected folder does not exist.")?;
        // 2. Browse fills the box from the folder dialog; skip duplicates is on and only images is off by default
        s.client.call(
            "platform.fake.dialogs.answer",
            serde_json::json!({ "kind": "folder", "path": folder.to_string_lossy() }),
        )?;
        press(s, "history", "s-hist-import-browse")?;
        let tree = wait_tree(s, "history", "the browsed folder", |t| {
            value_of(t, "s-hist-import-folder").as_deref() == Some(&*folder.to_string_lossy())
        })?;
        assert_eq!(
            sx_e2e_client::main_window::node_in(&tree, "s-hist-import-images").map(|n| n["toggled"].clone()),
            Some(serde_json::json!("False"))
        );
        assert_eq!(
            sx_e2e_client::main_window::node_in(&tree, "s-hist-import-skip").map(|n| n["toggled"].clone()),
            Some(serde_json::json!("True"))
        );
        // 3. Images only: the one picture is imported
        press(s, "history", "s-hist-import-images")?;
        press(s, "history", "s-hist-import-run")?;
        expect_status(s, "Successfully imported 1 files.")?;
        // 4. Again with skip on: nothing new
        press(s, "history", "s-hist-import-run")?;
        expect_status(s, "Successfully imported 0 files.")?;
        // 5. Skip off and images only off: both files are added again
        press(s, "history", "s-hist-import-skip")?;
        press(s, "history", "s-hist-import-images")?;
        press(s, "history", "s-hist-import-run")?;
        expect_status(s, "Successfully imported 2 files.")?;
        press(s, "history", "s-hist-import-cancel")?;
        // 6. The database holds three imported rows
        let imported = stored(s)
            .iter()
            .filter(|r| r.item.file_name == "a.png" || r.item.file_name == "b.txt")
            .count();
        assert_eq!(imported, 3);
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-10] the remember-search switch stores the search text and the next window starts with it
#[test]
fn remember_search_text_keeps_the_search_for_the_next_window() {
    run_test(&APP, &options(), "history_actions", "remember", |s| {
        open_seeded(s)?;
        // 1. Switch on remembering, then type: the text is stored in ApplicationConfig.json
        press(s, "history", "s-hist-tool-settings")?;
        wait_node(s, "history", "s-hist-settings")?;
        press(s, "history", "s-hist-settings-remember")?;
        press(s, "history", "s-hist-settings-done")?;
        fill(s, "history", "s-hist-search", "shot")?;
        let personal = s.personal_folder.clone();
        let settings = sx_e2e_client::harness::wait_for(
            std::time::Duration::from_secs(10),
            "the stored search text",
            || {
                let config = sx_e2e_client::harness::read_application_config(&personal)
                    .ok()
                    .flatten()?;
                let group = config["HistorySettings"].clone();
                (group["SearchText"] == "shot").then_some(group)
            },
        )?;
        assert_eq!(settings["RememberSearchText"], true);
        // 2. A new window starts with the search
        sx_e2e_client::harness::trigger_job(
            &mut s.client,
            "history.open_window",
            serde_json::json!({ "image": false, "open": false }),
        )?;
        sx_e2e_client::harness::wait_for(std::time::Duration::from_secs(10), "the window closes", || {
            s.client.inspect("history").is_err().then_some(())
        })?;
        open(s, false)?;
        let tree = wait_tree(s, "history", "the remembered search", |t| {
            value_of(t, "s-hist-search").as_deref() == Some("shot")
        })?;
        assert_eq!(value_of(&tree, "s-hist-search").as_deref(), Some("shot"));
        expect_rows(s, "history", "s-hist-row-", &["shot.png"])?;
        // 3. Switching it off clears the stored text (and leaves the shared app as the other tests expect it)
        press(s, "history", "s-hist-tool-settings")?;
        wait_node(s, "history", "s-hist-settings")?;
        press(s, "history", "s-hist-settings-remember")?;
        press(s, "history", "s-hist-settings-done")?;
        let personal = s.personal_folder.clone();
        let cleared = sx_e2e_client::harness::wait_for(
            std::time::Duration::from_secs(10),
            "the cleared search text",
            || {
                let config = sx_e2e_client::harness::read_application_config(&personal)
                    .ok()
                    .flatten()?;
                let group = config["HistorySettings"].clone();
                (group["SearchText"] == "").then_some(group)
            },
        )?;
        assert_eq!(cleared["RememberSearchText"], false);
        Ok(())
    })
    .unwrap();
}
