//! E2E: the image history window (S-HIST-02, flow 17) on seeded rows: the thumbnail grid and its count, tile headers and
//! badges, search, the item menu, keys, every setting of the overlay and the remembered search. Ported from
//! `$TS apps/desktop/e2e/history-image.test.ts`; the skipped parts are listed in `E2E-REPORT.md` (section `history-image`).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::node_in;
use sx_e2e_client::pipeline::ShellCall;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};
use sx_platform::history_db::HistoryItem;

#[path = "history_support.rs"]
mod history_support;
use history_support::{
    Content, clear_files, count, double_click, expect_rows, favorite, fill, item, key, next_shell,
    node_named, open, open_menu, press, reseed, selected, shell_count, tags, texts, value_of, wait_gone,
    wait_node, wait_tree, write_file,
};

static APP: FileSession = OnceLock::new();

/// The viewport of the image history window.
const V: &str = "image-history";

/// The app with its own personal folder.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// The date of day `n` after 2024-01-01, at noon UTC (`$TS` `day`).
fn day(n: u32) -> String {
    format!("2024-01-{:02}T12:00:00", 1 + n)
}

/// The names the default grid shows, newest first: the favourite, the missing picture, the video and the 25 pictures.
fn default_tiles() -> Vec<String> {
    let mut names = vec!["fav.png".to_owned(), "gone.png".to_owned(), "clip.mp4".to_owned()];
    // The pictures are numbered 25 down to 1
    names.extend((1..=25).rev().map(|n| format!("img-{n:02}.png")));
    names
}

/// The grid with the given names, as the borrowed slice `expect_rows` takes.
fn expect_tiles(s: &mut Session, want: &[String]) -> Result<Value, String> {
    let borrowed: Vec<&str> = want.iter().map(String::as_str).collect();
    expect_rows(s, V, "s-hist-tile-", &borrowed)
}

/// Waits until the heading reads `Image History (<count> items)`.
fn expect_heading(s: &mut Session, count: &str) -> Result<(), String> {
    let want = format!("Image History ({count} items)");
    wait_tree(s, V, &want, |t| texts(t).contains(&want)).map(|_| ())
}

/// Writes the 25 pictures, the video, the text, the missing picture, the favourite, the URL-only row and the unknown file
/// into the history (ids 1..31, newer ids are newer) and the files folder.
fn seed(s: &Session) {
    // The files of an earlier test go before this one's are written
    clear_files(s);
    let mut rows: Vec<HistoryItem> = Vec::new();
    // Rows 1..25 are pictures with a window title tag
    for n in 1..=25u32 {
        let name = format!("img-{n:02}.png");
        let path = write_file(s, &name, Content::Png);
        rows.push(HistoryItem {
            tags: tags(&[("WindowTitle", &format!("Window {n}"))]),
            ..item(&name, &path, &day(n - 1), "Image")
        });
    }
    let clip = write_file(s, "clip.mp4", Content::Mp4);
    let note = write_file(s, "note.txt", Content::Text);
    let gone = write_file(s, "gone.png", Content::Missing);
    let fav = write_file(s, "fav.png", Content::Png);
    let bin = write_file(s, "data.bin", Content::Bytes);
    rows.push(item("clip.mp4", &clip, &day(26), "File"));
    rows.push(item("note.txt", &note, &day(27), "Text"));
    rows.push(item("gone.png", &gone, &day(28), "Image"));
    rows.push(HistoryItem {
        tags: favorite(),
        ..item("fav.png", &fav, &day(29), "Image")
    });
    // The URL-only row has no name and no file
    rows.push(HistoryItem {
        url: "https://example.com/page".into(),
        file_path: String::new(),
        ..item("", std::path::Path::new(""), &day(30), "URL")
    });
    rows.push(item("data.bin", &bin, &day(31), "File"));
    reseed(s, &rows);
}

/// Puts the image history settings back to the defaults of the original, so a test never sees the last one's changes.
fn defaults(s: &mut Session) -> Result<(), String> {
    let values = [
        ("ThumbnailSize", json!("250, 150")),
        ("ThumbnailHeaderPosition", json!("Top")),
        ("MaxItemCount", json!(500)),
        ("AutoLoadMoreItems", json!(true)),
        ("FilterMissingFiles", json!(false)),
        ("ImageOnly", json!(true)),
        ("RememberSearchText", json!(false)),
        ("SearchText", json!("")),
        ("Favorites", json!(false)),
    ];
    // One edit per key, as the settings window does
    for (key, value) in values {
        let params = json!({ "section": "application", "path": format!("ImageHistorySettings.{key}"), "value": value });
        trigger_job(&mut s.client, "settings.set", params)?;
    }
    Ok(())
}

/// Starts from the defaults, seeds the rows and opens the image history on the default grid.
fn open_seeded(s: &mut Session) -> Result<Value, String> {
    defaults(s)?;
    seed(s);
    open(s, true)?;
    expect_tiles(s, &default_tiles())
}

/// The node id of the tile that shows `name`.
fn tile(s: &mut Session, name: &str) -> Result<String, String> {
    let tree = s.client.inspect(V)?;
    node_named(&tree, "s-hist-tile-", name)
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

/// Opens the settings overlay, runs `change`, then closes it with Done.
fn with_settings(
    s: &mut Session,
    change: impl FnOnce(&mut Session) -> Result<(), String>,
) -> Result<(), String> {
    // Open the overlay, change, then Done closes it
    press(s, V, "s-hist-tool-settings")?;
    wait_node(s, V, "s-hist-settings")?;
    change(s)?;
    press(s, V, "s-hist-settings-done")?;
    wait_gone(s, V, "s-hist-settings").map(|_| ())
}

/// The stored image history settings group.
fn stored_settings(s: &Session) -> Value {
    read_application_config(&s.personal_folder)
        .ok()
        .flatten()
        .map_or(Value::Null, |c| c["ImageHistorySettings"].clone())
}

/// Waits until `ready` accepts the stored settings group.
fn wait_stored(s: &Session, what: &str, ready: impl Fn(&Value) -> bool) -> Result<Value, String> {
    wait_for(Duration::from_secs(10), what, || {
        let group = stored_settings(s);
        ready(&group).then_some(group)
    })
}

/// The width and height of the node `id` in points.
fn size_of(tree: &Value, id: &str) -> Option<(f64, f64)> {
    let b = node_in(tree, id)?["bounds"].as_array()?.clone();
    Some((b[2].as_f64()? - b[0].as_f64()?, b[3].as_f64()? - b[1].as_f64()?))
}

/// The top edge of the node `id`.
fn top_of(tree: &Value, id: &str) -> Option<f64> {
    node_in(tree, id)?["bounds"].as_array()?.get(1)?.as_f64()
}

/// Covers: [F-HIST-11][FS-17-06] the grid shows pictures and videos newest first, counts them in the heading and has the toolbar
#[test]
fn the_grid_shows_pictures_and_videos_newest_first_counts_them_and_has_the_toolbar() {
    run_test(&APP, &options(), "history_image", "grid", |s| {
        // 1. Text, URL-only and unknown files are not tiles (images and videos only is on by default)
        let tree = open_seeded(s)?;
        // 2. The heading counts the 28 tiles
        expect_heading(s, "28")?;
        // 3. The toolbar has no advanced filter and every other control of the design
        assert_eq!(count(&tree, "s-hist-tool-advanced"), 0);
        // Each toolbar control is drawn once
        for control in [
            "s-hist-search",
            "s-hist-tool-favorites",
            "s-hist-tool-stats",
            "s-hist-tool-import",
            "s-hist-tool-settings",
        ] {
            assert_eq!(count(&tree, control), 1, "{control}");
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-11][FS-17-06] tiles: header on top, play badge on videos, star on favourites, placeholder for a missing file
#[test]
fn tiles_have_a_header_on_top_a_play_badge_a_star_and_a_placeholder_for_a_missing_file() {
    run_test(&APP, &options(), "history_image", "tiles", |s| {
        let tree = open_seeded(s)?;
        let (first, clip, fav, gone) = (
            node_named(&tree, "s-hist-tile-", "img-01.png")?,
            node_named(&tree, "s-hist-tile-", "clip.mp4")?,
            node_named(&tree, "s-hist-tile-", "fav.png")?,
            node_named(&tree, "s-hist-tile-", "gone.png")?,
        );
        // 1. The header (file name) is above the picture by default
        let title = format!("{first}-title");
        let picture = format!("{first}-picture");
        assert_eq!(
            value_of(&tree, &title)
                .or_else(|| node_in(&tree, &title)?["label"].as_str().map(str::to_owned))
                .as_deref(),
            Some("img-01.png")
        );
        assert!(
            top_of(&tree, &title) < top_of(&tree, &picture),
            "the header is not above the picture"
        );
        // 2. Badges: play only on the video, star only on the favourite
        assert_eq!(count(&tree, &format!("{clip}-play")), 1);
        assert_eq!(count(&tree, &format!("{first}-play")), 0);
        assert_eq!(count(&tree, &format!("{fav}-star")), 1);
        assert_eq!(count(&tree, &format!("{first}-star")), 0);
        // 3. The missing file shows the placeholder, an existing picture has none, and the picture box is 248 x 150 inside the 250 px tile
        // The file checks run in jobs: wait for the first answer, then for every other one, before reading the tree
        wait_node(s, V, &format!("{gone}-missing"))?;
        when_idle(&mut s.client)?;
        let tree = s.client.inspect(V)?;
        assert_eq!(count(&tree, &format!("{gone}-missing")), 1);
        assert_eq!(count(&tree, &format!("{first}-missing")), 0);
        // The 250 px tile loses its 1 px border on each side: the laid-out picture is 248 x 150 (S-HIST-02, measured
        // on the real Electron window; the `$TS` case read the inline `style.width` 250px instead; owner decision D10 = A)
        assert_eq!(size_of(&tree, &picture), Some((248.0, 150.0)));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-04][FS-17-02][FS-17-08] search with wildcards and tag values, suggestions, favourites and the no-match state
#[test]
fn search_with_wildcards_tag_values_suggestions_favourites_and_the_no_match_state() {
    run_test(&APP, &options(), "history_image", "search", |s| {
        open_seeded(s)?;
        // 1. A name with a wildcard: img-09 .. img-01
        fill(s, V, "s-hist-search", "img-0?.png")?;
        let nine: Vec<String> = (1..=9).rev().map(|n| format!("img-{n:02}.png")).collect();
        expect_tiles(s, &nine)?;
        expect_heading(s, "9")?;
        // 2. A tag value; the suggestions list offers it
        fill(s, V, "s-hist-search", "Window 12")?;
        expect_tiles(s, &["img-12.png".to_owned()])?;
        let tree = wait_node(s, V, "s-hist-search-opt-0")?;
        assert_eq!(
            history_support::names(&tree, "s-hist-search-opt-"),
            vec!["Window 12".to_owned()]
        );
        // 3. Picking a suggestion fills the box and closes the list
        fill(s, V, "s-hist-search", "Window 2")?;
        let tree = wait_node(s, V, "s-hist-search-opt-0")?;
        let pick = node_named(&tree, "s-hist-search-opt-", "Window 21")?;
        press(s, V, &pick)?;
        let tree = wait_gone(s, V, "s-hist-search-opt-0")?;
        assert_eq!(value_of(&tree, "s-hist-search").as_deref(), Some("Window 21"));
        expect_tiles(s, &["img-21.png".to_owned()])?;
        // 4. Nothing matches
        fill(s, V, "s-hist-search", "zzz")?;
        let tree = wait_node(s, V, "s-hist-empty")?;
        assert_eq!(
            node_in(&tree, "s-hist-empty").and_then(|n| n["label"].as_str()),
            Some("No items match the current filter")
        );
        // 5. Favourites only, then off again
        fill(s, V, "s-hist-search", "")?;
        press(s, V, "s-hist-tool-favorites")?;
        let tree = expect_tiles(s, &["fav.png".to_owned()])?;
        // The pressed state of the toolbar button is published as `selected`
        assert_eq!(
            node_in(&tree, "s-hist-tool-favorites").map(|n| n["selected"].clone()),
            Some(json!(true))
        );
        press(s, V, "s-hist-tool-favorites")?;
        expect_tiles(s, &default_tiles())?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-05][FS-17-10] the item menu: Open image first, Toggle favorite, no Show image preview
#[test]
fn the_item_menu_has_open_image_first_toggle_favorite_and_no_show_image_preview() {
    run_test(&APP, &options(), "history_image", "menu", |s| {
        open_seeded(s)?;
        // 1. Right-click a picture with a file and no URL (the last tile: scroll it into view first)
        scroll_to_end(s)?;
        let first = tile(s, "img-01.png")?;
        let entries = open_menu(s, V, &first)?;
        // The first entry opens the picture; the preview entry of the history window is not offered
        assert_eq!(
            entries.first().map(String::as_str),
            Some("openimage"),
            "{entries:?}"
        );
        assert!(!entries.contains(&"showimagepreview".to_owned()), "{entries:?}");
        // The other top-level entries that apply to a picture; Open and Copy are lists
        for want in [
            "menu-open",
            "menu-copy",
            "favorite",
            "edittag",
            "edititem",
            "rename",
            "delete",
            "deletefile",
            "upload",
            "editimage",
            "pin",
            "analyzeimage",
        ] {
            assert!(
                entries.contains(&want.to_owned()),
                "{want} missing in {entries:?}"
            );
        }
        // The lists hold the file and the picture entries
        let opens = history_support::open_list(s, V, &first, "open")?;
        assert_eq!(opens, ["openfile", "openfolder"]);
        let copies = history_support::open_list(s, V, &first, "copy")?;
        // Every entry of the original's Copy list is there
        for want in [
            "copypath",
            "copyfile",
            "copyimage",
            "copyname",
            "copynameext",
            "copyfolder",
        ] {
            assert!(copies.contains(&want.to_owned()), "{want} missing in {copies:?}");
        }
        // Back to the top level for the labels below
        open_menu(s, V, &first)?;
        // 2. The labels
        let tree = s.client.inspect(V)?;
        assert!(
            node_in(&tree, "s-hist-act-openimage")
                .and_then(|n| n["label"].as_str())
                .is_some_and(|l| l.contains("Open image"))
        );
        assert_eq!(
            node_in(&tree, "s-hist-act-favorite").and_then(|n| n["label"].as_str()),
            Some("Toggle favorite")
        );
        // 3. The right click selected the tile alone
        assert!(selected(&tree, &first));
        // 4. Open image opens the viewer
        press(s, V, "s-hist-act-openimage")?;
        history_support::wait_viewer(s, "img-01.png")?;
        history_support::close_viewer(s)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-05][F-HIST-11][FS-17-07] Enter opens a video at once; arrows move the selection; double-click opens the viewer
#[test]
fn enter_opens_a_video_arrows_move_the_selection_and_double_click_opens_the_viewer() {
    run_test(&APP, &options(), "history_image", "keys", |s| {
        open_seeded(s)?;
        let (clip, gone, newest) = (tile(s, "clip.mp4")?, tile(s, "gone.png")?, tile(s, "img-25.png")?);
        // 1. Arrow keys move the single selection through the grid order
        press(s, V, &clip)?;
        key(s, V, "ArrowRight", &[])?;
        let tree = s.client.inspect(V)?;
        assert!(selected(&tree, &newest) && !selected(&tree, &clip), "ArrowRight");
        key(s, V, "ArrowLeft", &[])?;
        key(s, V, "ArrowLeft", &[])?;
        assert!(selected(&s.client.inspect(V)?, &gone), "ArrowLeft twice");
        // 2. Enter on a video opens the file without asking (the arrow reaches the video: a second click on it so soon after
        // the first could count as a double click, which opens it before the Enter)
        key(s, V, "ArrowRight", &[])?;
        assert!(selected(&s.client.inspect(V)?, &clip), "ArrowRight to the video");
        let before = shell_count(s);
        key(s, V, "Enter", &[])?;
        assert_eq!(next_shell(s, before)?, call("path", &file(s, "clip.mp4")));
        assert_eq!(count(&s.client.inspect(V)?, "s-hist-prompt-open"), 0);
        // 3. Double-click on a picture opens the viewer (a late tile: scroll it into view first)
        scroll_to_end(s)?;
        let third = tile(s, "img-03.png")?;
        double_click(s, V, &third)?;
        history_support::wait_viewer(s, "img-03.png")?;
        history_support::close_viewer(s)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-11][FS-17-06] settings: images only off shows other files, which ask before opening; hide missing drops the picture
#[test]
fn images_only_off_shows_other_files_that_ask_first_and_hide_missing_drops_the_missing_picture() {
    run_test(&APP, &options(), "history_image", "image_only", |s| {
        open_seeded(s)?;
        // 1. Images only off: the text and the unknown file join (a URL-only row never has a tile)
        with_settings(s, |s| press(s, V, "s-hist-settings-imageonly"))?;
        let mut all = vec!["data.bin", "fav.png", "gone.png", "note.txt"];
        let rest = default_tiles();
        all.extend(rest[2..].iter().map(String::as_str));
        let all: Vec<String> = all.into_iter().map(str::to_owned).collect();
        expect_tiles(s, &all)?;
        expect_heading(s, "30")?;
        // 2. Enter on the unknown file asks first; Open opens it
        let bin = tile(s, "data.bin")?;
        press(s, V, &bin)?;
        key(s, V, "Enter", &[])?;
        let tree = wait_node(s, V, "s-hist-prompt-open")?;
        assert!(
            texts(&tree)
                .iter()
                .any(|t| t.contains("Would you like to open this file?"))
        );
        let before = shell_count(s);
        press(s, V, "s-hist-prompt-open-ok")?;
        assert_eq!(next_shell(s, before)?, call("path", &file(s, "data.bin")));
        // 3. Hide missing files, images only on again
        with_settings(s, |s| {
            press(s, V, "s-hist-settings-imageonly")?;
            press(s, V, "s-hist-settings-hidemissing")
        })?;
        let without_gone: Vec<String> = default_tiles().into_iter().filter(|n| n != "gone.png").collect();
        expect_tiles(s, &without_gone)?;
        expect_heading(s, "27")?;
        // 4. The switches are stored in the image history settings
        wait_stored(s, "the stored switches", |g| {
            g["FilterMissingFiles"] == true && g["ImageOnly"] == true
        })?;
        with_settings(s, |s| press(s, V, "s-hist-settings-hidemissing"))?;
        expect_tiles(s, &default_tiles())?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-11] settings: thumbnail size and header position change the tiles at once and are stored
#[test]
fn thumbnail_size_and_header_position_change_the_tiles_and_are_stored() {
    run_test(&APP, &options(), "history_image", "size_header", |s| {
        open_seeded(s)?;
        // 1. Size 320 x 200 and the header at the bottom
        with_settings(s, |s| {
            fill(s, V, "s-hist-settings-width", "320")?;
            fill(s, V, "s-hist-settings-height", "200")?;
            press(s, V, "s-hist-settings-header")?;
            let tree = wait_node(s, V, "s-hist-settings-header-opt-0")?;
            press(s, V, &node_named(&tree, "s-hist-settings-header-opt-", "Bottom")?)
        })?;
        let first = tile(s, "img-01.png")?;
        let picture = format!("{first}-picture");
        // A 320 px tile loses its 1 px border on each side, so its laid-out picture is 318 x 200 (the same rule as the
        // default 250 px tile with its 248 px picture, S-HIST-02; owner decision D10 = A)
        let tree = wait_tree(s, V, "the new tile size", |t| {
            size_of(t, &picture) == Some((318.0, 200.0))
        })?;
        assert!(
            top_of(&tree, &format!("{first}-title")) > top_of(&tree, &picture),
            "the header is not below the picture"
        );
        let group = wait_stored(s, "the stored size", |g| g["ThumbnailHeaderPosition"] == "Bottom")?;
        assert_eq!(group["ThumbnailSize"], json!("320, 200"));
        // 2. No header: the tile has no title node
        with_settings(s, |s| {
            press(s, V, "s-hist-settings-header")?;
            let tree = wait_node(s, V, "s-hist-settings-header-opt-0")?;
            press(s, V, &node_named(&tree, "s-hist-settings-header-opt-", "None")?)
        })?;
        wait_tree(s, V, "no header", |t| count(t, &format!("{first}-title")) == 0)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-11][FS-17-04] a reopened image history window starts at the top of the grid (a new window per open)
/// Derived from the original (a new form per open) and the `$TS` page lifetime, not a `$TS` case.
#[test]
fn a_reopened_grid_starts_at_the_top() {
    run_test(&APP, &options(), "history_image", "reopen_top", |s| {
        open_seeded(s)?;
        // 1. Scroll to the end: the first tile leaves the grid (it lies above the grid's top edge)
        scroll_to_end(s)?;
        let tree = s.client.inspect(V)?;
        let grid_top = top_of(&tree, "s-hist-grid").unwrap_or_default();
        let first = tile(s, "fav.png")?;
        assert!(
            top_of(&tree, &first).unwrap_or_default() < grid_top,
            "the grid did not scroll"
        );
        // 2. Close and open the window again: the newest tile (fav.png) sits at the grid's top
        open(s, true)?;
        let tree = wait_tree(s, V, "the first tile back in view", |t| {
            let grid_top = top_of(t, "s-hist-grid").unwrap_or_default();
            node_named(t, "s-hist-tile-", "fav.png")
                .ok()
                .and_then(|id| top_of(t, &id))
                .is_some_and(|top| top >= grid_top)
        })?;
        // The tile is the first of the grid, so nothing is above it
        let first = node_named(&tree, "s-hist-tile-", "fav.png")?;
        assert_eq!(first, "s-hist-tile-0");
        Ok(())
    })
    .unwrap();
}

/// Scrolls the grid to its end by exactly the distance between the last tile's bottom and the grid's bottom (a huge wheel
/// delta would keep scrolling into the batch it loads, since the wheel is smoothed over many frames).
fn scroll_to_end(s: &mut Session) -> Result<(), String> {
    let tree = s.client.inspect(V)?;
    let (x, y) = sx_e2e_client::main_window::center_of(&tree, "s-hist-grid")?;
    let grid_bottom = node_in(&tree, "s-hist-grid")
        .and_then(|n| n["bounds"][3].as_f64())
        .unwrap_or_default();
    // The lowest bottom edge of any tile node (only the tiles, not their parts)
    let last_bottom = tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| {
            n["id"].as_str().is_some_and(|id| {
                id.strip_prefix("s-hist-tile-")
                    .is_some_and(|rest| rest.parse::<usize>().is_ok())
            })
        })
        .filter_map(|n| n["bounds"][3].as_f64())
        .fold(0.0_f64, f64::max);
    // Nothing to scroll when the whole grid is in view
    let distance = (last_bottom - grid_bottom).max(0.0);
    s.client.call(
        "ui.wheel",
        json!({ "x": x, "y": y, "dx": 0.0, "dy": -distance, "viewport": V }),
    )?;
    s.client.settle(Duration::from_secs(5))
}

/// How many tiles the grid draws now.
fn tile_count(s: &mut Session) -> usize {
    s.client
        .inspect(V)
        .map_or(0, |t| history_support::names(&t, "s-hist-tile-").len())
}

/// Waits until the grid draws `want` tiles.
fn expect_tile_count(s: &mut Session, want: usize) -> Result<(), String> {
    let mut last = 0;
    // Poll until the grid has the wanted number of tiles
    wait_for(Duration::from_secs(10), &format!("{want} tiles"), || {
        last = tile_count(s);
        (last == want).then_some(())
    })
    .map_err(|e| format!("{e}; the grid has {last}"))
}

/// Covers: [F-HIST-11][FS-17-06] batches: one batch at first, the next near the end of the grid, all when the grid does not fill the window
#[test]
fn batches_load_near_the_end_of_the_grid_and_all_at_once_when_it_does_not_fill_the_window() {
    run_test(&APP, &options(), "history_image", "batches", |s| {
        open_seeded(s)?;
        // 1. Batches of 10 with tall tiles: the grid overflows, so one batch shows; the heading still counts every item
        with_settings(s, |s| {
            fill(s, V, "s-hist-settings-height", "400")?;
            fill(s, V, "s-hist-settings-batch", "10")
        })?;
        expect_tile_count(s, 10)?;
        expect_heading(s, "28")?;
        // 2. Scrolling to the end loads the next batch, twice
        scroll_to_end(s)?;
        expect_tile_count(s, 20)?;
        scroll_to_end(s)?;
        expect_tile_count(s, 28)?;
        // 3. Auto-load off: a new filter starts at one batch and scrolling loads nothing more
        with_settings(s, |s| press(s, V, "s-hist-settings-autoload"))?;
        expect_tile_count(s, 10)?;
        scroll_to_end(s)?;
        // The count must stay at one batch after the scroll was handled
        assert_eq!(tile_count(s), 10);
        // 4. Small tiles with auto-load on: the first batch does not fill the window, so batches load until none is left
        with_settings(s, |s| {
            press(s, V, "s-hist-settings-autoload")?;
            fill(s, V, "s-hist-settings-width", "40")?;
            fill(s, V, "s-hist-settings-height", "40")
        })?;
        expect_tile_count(s, 28)?;
        // 5. The batch size is stored
        with_settings(s, |s| fill(s, V, "s-hist-settings-batch", "500"))?;
        wait_stored(s, "the stored batch size", |g| g["MaxItemCount"] == 500)?;
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-HIST-10] remember search text keeps the search for the next window
#[test]
fn remember_search_text_keeps_the_search_for_the_next_window() {
    run_test(&APP, &options(), "history_image", "remember", |s| {
        open_seeded(s)?;
        // 1. Switch on remembering; typing is then stored
        with_settings(s, |s| press(s, V, "s-hist-settings-remember"))?;
        fill(s, V, "s-hist-search", "img-1*")?;
        expect_tile_count(s, 10)?;
        wait_stored(s, "the stored search", |g| g["SearchText"] == "img-1*")?;
        // 2. Close the window; a new one starts with the search
        trigger_job(
            &mut s.client,
            "history.open_window",
            json!({ "image": true, "open": false }),
        )?;
        wait_for(Duration::from_secs(10), "the window closes", || {
            s.client.inspect(V).is_err().then_some(())
        })?;
        open(s, true)?;
        let tree = wait_tree(s, V, "the restored search", |t| {
            value_of(t, "s-hist-search").as_deref() == Some("img-1*")
        })?;
        assert_eq!(value_of(&tree, "s-hist-search").as_deref(), Some("img-1*"));
        expect_tile_count(s, 10)?;
        // 3. Switching it off forgets the text
        with_settings(s, |s| press(s, V, "s-hist-settings-remember"))?;
        wait_stored(s, "the cleared search", |g| g["SearchText"] == "")?;
        Ok(())
    })
    .unwrap();
}
