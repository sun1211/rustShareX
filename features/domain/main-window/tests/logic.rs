//! Ported from: `$TS packages/ui-dom/test/main-window.test.tsx` (the pure-logic cases: selection, shortcuts, tiles,
//! hotkey tips, theme toggle, combine rule).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sx_feature_main_window::selection::{
    ClickModifiers, EMPTY_SELECTION, Selection, prune_selection, select_on_click, select_on_context,
};
use sx_feature_main_window::shortcuts::{KeyInput, Shortcut, shortcut_for};
use sx_feature_main_window::theme::{accent_rgb_of, is_dark_theme, next_theme_settings, theme_toggle_text};
use sx_feature_main_window::tiles::{
    HotkeyTip, TileKind, TileTask, can_combine_tiles, configured_tips, hotkey_tips_of, is_tile_failed,
    is_tile_working, thumbnail_size_of, tile_kind, tile_tooltip,
};

/// A key press without modifiers unless `f` changes them.
fn key(k: &str, f: impl FnOnce(&mut KeyInput)) -> KeyInput {
    let mut input = KeyInput {
        key: k.to_owned(),
        ctrl: false,
        meta: false,
        shift: false,
        alt: false,
    };
    f(&mut input);
    input
}

/// An image task named `id.png`.
fn task(id: &str) -> TileTask {
    TileTask {
        id: id.to_owned(),
        data_type: "image".to_owned(),
        file_name: format!("{id}.png"),
        file_path: None,
        status: "Completed".to_owned(),
        error_count: 0,
    }
}

fn plain() -> ClickModifiers {
    ClickModifiers {
        ctrl: false,
        shift: false,
    }
}

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// Covers: [F-UI-08][F-TASK-28][S-SHELL-01]
/// Ports: R5-09 main-window#1
#[test]
fn plain_click_selects_one_ctrl_toggles_shift_selects_the_range_from_the_anchor() {
    let order = ids(&["a", "b", "c", "d"]);
    // 1. Plain click on b, then Ctrl+click d adds it, Ctrl+click b removes it
    let b = select_on_click(&EMPTY_SELECTION, "b", &order, plain());
    let ctrl = ClickModifiers {
        ctrl: true,
        shift: false,
    };
    let bd = select_on_click(&b, "d", &order, ctrl);
    let d = select_on_click(&bd, "b", &order, ctrl);
    assert_eq!(
        (b.selected, bd.selected.clone(), d.selected),
        (ids(&["b"]), ids(&["b", "d"]), ids(&["d"]))
    );
    // 2. Shift from the anchor (d) to a selects a..d and keeps the anchor
    let range = select_on_click(
        &bd,
        "a",
        &order,
        ClickModifiers {
            ctrl: false,
            shift: true,
        },
    );
    assert_eq!(
        (range.selected, range.anchor),
        (order.clone(), Some("d".to_owned()))
    );
    // 3. Shift without an anchor behaves like a plain click
    let shift = ClickModifiers {
        ctrl: false,
        shift: true,
    };
    assert_eq!(
        select_on_click(&EMPTY_SELECTION, "c", &order, shift).selected,
        ids(&["c"])
    );
}

/// Covers: [F-UI-08][F-TASK-28][S-SHELL-01]
/// Ports: R5-09 main-window#2
#[test]
fn right_click_keeps_a_selected_tiles_selection_and_vanished_tasks_leave_the_selection() {
    let two = Selection {
        selected: ids(&["a", "b"]),
        anchor: Some("a".to_owned()),
    };
    assert_eq!(select_on_context(&two, "b").selected, ids(&["a", "b"]));
    assert_eq!(select_on_context(&two, "c").selected, ids(&["c"]));
    let pruned = prune_selection(&two, &ids(&["b"]));
    assert_eq!((pruned.selected, pruned.anchor), (ids(&["b"]), None));
    // Nothing removed: the selection is unchanged
    assert_eq!(prune_selection(&two, &ids(&["a", "b", "c", "d"])), two);
}

/// Covers: [F-UI-09][S-SHELL-01][FS-19-07]
/// Ports: R5-09 main-window#3
#[test]
fn maps_the_documented_keys_ctrl_on_windows_and_linux() {
    let ctrl = |i: &mut KeyInput| i.ctrl = true;
    let shift = |i: &mut KeyInput| i.shift = true;
    let act = |a: &str| Some(Shortcut::Action(a.to_owned()));
    let table: Vec<(KeyInput, Option<Shortcut>)> = vec![
        (key("Enter", |_| {}), Some(Shortcut::DefaultOpen)),
        (key("Enter", ctrl), act("open-file")),
        (key("Enter", shift), act("open-folder")),
        (key("c", ctrl), Some(Shortcut::DefaultCopy)),
        (key("C", shift), act("copy-file")),
        (key("c", |i| i.alt = true), act("copy-image")),
        (
            key("C", |i| {
                i.ctrl = true;
                i.shift = true;
            }),
            act("copy-file-path"),
        ),
        (key("v", ctrl), Some(Shortcut::ClipboardUpload)),
        (key("u", ctrl), act("upload")),
        (key("d", ctrl), act("download")),
        (key("e", ctrl), act("edit-image")),
        (key("p", ctrl), act("pin")),
        (key("Delete", |_| {}), act("delete-item")),
        (key("Delete", shift), act("delete-file")),
        (key("a", ctrl), Some(Shortcut::SelectAll)),
    ];
    // Each key press gives the documented command
    for (input, expected) in table {
        assert_eq!(shortcut_for(&input, false), expected, "{input:?}");
    }
}

/// Covers: [F-UI-09][S-SHELL-01][FS-19-07]
/// Ports: R5-09 main-window#4
#[test]
fn macos_uses_the_command_key_and_plain_letters_are_not_shortcuts() {
    // Cmd copies on macOS, Ctrl does not; plain letters and Ctrl+Shift+U on Linux are not shortcuts
    assert_eq!(
        shortcut_for(&key("c", |i| i.meta = true), true),
        Some(Shortcut::DefaultCopy)
    );
    assert_eq!(shortcut_for(&key("c", |i| i.ctrl = true), true), None);
    assert_eq!(shortcut_for(&key("x", |_| {}), false), None);
    assert_eq!(
        shortcut_for(
            &key("u", |i| {
                i.ctrl = true;
                i.shift = true;
            }),
            false
        ),
        None
    );
    assert_eq!(shortcut_for(&key("c", |_| {}), false), None);
}

/// Covers: [F-UI-08][F-TASK-28][S-SHELL-01]
/// Ports: R5-09 main-window#5
#[test]
fn tile_rules_kind_failed_working_size_and_tooltip() {
    // Variants of one image task
    let t = task("a");
    let with = |f: &dyn Fn(&mut TileTask)| {
        let mut x = t.clone();
        f(&mut x);
        x
    };
    let video = with(&|x| {
        x.data_type = "file".into();
        x.file_name = "v.MP4".into();
    });
    let text = with(&|x| {
        x.data_type = "text".into();
        x.file_name = "n.txt".into();
    });
    assert_eq!(
        (tile_kind(&t), tile_kind(&video), tile_kind(&text)),
        (TileKind::Image, TileKind::Video, TileKind::Text)
    );
    assert_eq!(
        (
            is_tile_failed(&with(&|x| x.error_count = 1)),
            is_tile_failed(&with(&|x| x.status = "Failed".into())),
            is_tile_failed(&t)
        ),
        (true, true, false)
    );
    assert_eq!(
        (
            is_tile_working(&with(&|x| x.status = "Working".into())),
            is_tile_working(&with(&|x| x.status = "InQueue".into())),
            is_tile_working(&t)
        ),
        (true, true, false)
    );
    // Valid size, malformed value, zero side
    assert_eq!(thumbnail_size_of(&json!({"width": 100, "height": 80})), (100, 80));
    assert_eq!(thumbnail_size_of(&json!("x")), (200, 150));
    assert_eq!(thumbnail_size_of(&json!({"width": 0, "height": 1})), (200, 150));
    assert_eq!(
        tile_tooltip(&t, "Done", Some("https://x/a.png")),
        "a.png\nDone\nhttps://x/a.png"
    );
}

/// Covers: [F-UI-08][F-TASK-28][S-SHELL-01]
/// Ports: R5-09 main-window#6
#[test]
fn only_configured_hotkeys_are_listed_with_the_workflow_description_and_status() {
    // One workflow with a hotkey, one without but with a description
    let workflows = vec![
        json!({"hotkeyInfo": {"hotkey": "Control, PrintScreen"}, "taskSettings": {"job": "PrintScreen"}}),
        json!({"hotkeyInfo": {"hotkey": ""}, "taskSettings": {"job": "OCR", "description": "Text"}}),
    ];
    let tips = hotkey_tips_of(&workflows, &["registered".to_owned()], &|job| job.to_owned());
    let want = vec![
        HotkeyTip {
            hotkey: "Control, PrintScreen".into(),
            description: "PrintScreen".into(),
            status: "registered".into(),
        },
        HotkeyTip {
            hotkey: String::new(),
            description: "Text".into(),
            status: "not-configured".into(),
        },
    ];
    assert_eq!(tips, want);
    assert_eq!(configured_tips(&tips).len(), 1);
}

/// Covers: [F-UI-10][S-SHELL-01]
/// Ports: R5-09 main-window#7
#[test]
fn theme_shown_follows_the_system_or_the_choice_and_the_toggle_picks_the_other_explicitly() {
    let system = json!({"themeOptions": {"useSystemTheme": true, "theme": "Dark"}});
    let light = json!({"themeOptions": {"theme": "Light"}});
    // Following the system the OS decides; unset is the original default Dark
    assert_eq!(
        (
            is_dark_theme(Some(&system), false),
            is_dark_theme(Some(&light), true),
            is_dark_theme(None, false)
        ),
        (false, false, true)
    );
    assert_eq!(
        (theme_toggle_text(true), theme_toggle_text(false)),
        ("Dark", "Light")
    );
    assert_eq!(
        next_theme_settings(true),
        vec![
            ("themeOptions.useSystemTheme", json!(false)),
            ("themeOptions.theme", json!("Light"))
        ]
    );
}

/// Covers: [F-TASK-29][FS-19-04][S-SHELL-01]
/// Ports: R5-09 main-window#9
#[test]
fn only_two_different_image_tiles_with_files_can_be_combined() {
    let file = |id: &str| TileTask {
        file_path: Some(format!("/c/{id}.png")),
        ..task(id)
    };
    let a = file("a");
    let text = TileTask {
        data_type: "text".into(),
        file_name: "t.txt".into(),
        file_path: Some("/c/t.txt".into()),
        ..task("t")
    };
    // Itself, no source, a text tile and a tile without a file are not combine targets
    assert_eq!(
        [
            can_combine_tiles(Some(&a), &file("b")),
            can_combine_tiles(Some(&a), &a),
            can_combine_tiles(None, &a),
            can_combine_tiles(Some(&a), &text),
            can_combine_tiles(Some(&a), &task("n")),
        ],
        [true, false, false, false, false]
    );
}

/// Covers: [F-THEME-01] the accent colour of the theme options is `#RRGGBB` or `RRGGBB`; anything else is the default accent
/// Ported: $TS packages/tokens/src/accent.ts `parseHex` (six hex digits, optional leading hash, surrounding blanks)
#[test]
fn the_accent_colour_is_six_hex_digits_and_anything_else_is_the_default() {
    let with = |hex: serde_json::Value| json!({ "ThemeOptions": { "AccentColorHex": hex } });
    // 1. Both spellings of one colour, with blanks around, and the lower-case key of the ported tests
    assert_eq!(
        accent_rgb_of(Some(&with(json!("#E91E63")))),
        Some([0xE9, 0x1E, 0x63])
    );
    assert_eq!(
        accent_rgb_of(Some(&with(json!(" 09aaff ")))),
        Some([0x09, 0xAA, 0xFF])
    );
    assert_eq!(
        accent_rgb_of(Some(&json!({ "themeOptions": { "accentColorHex": "#000000" } }))),
        Some([0, 0, 0])
    );
    // 2. Short, long, non-hex, not a text, no member and no document are the default accent
    for bad in [
        json!("#FFF"),
        json!("#E91E6300"),
        json!("#GGGGGG"),
        json!(""),
        json!(5),
        json!(null),
    ] {
        assert_eq!(accent_rgb_of(Some(&with(bad.clone()))), None, "{bad}");
    }
    assert_eq!(accent_rgb_of(Some(&json!({ "ThemeOptions": {} }))), None);
    assert_eq!(accent_rgb_of(None), None);
}
