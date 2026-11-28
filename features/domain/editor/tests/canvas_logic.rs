//! Click counting, key names, view shortcuts and text measuring. Ported from `$TS packages/ui-dom/test/editor-canvas.test.tsx`
//! and `editor-interactions.test.tsx`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::float_cmp)]

use sx_editor_core::KeyModifiers;
use sx_feature_editor::canvas::{ClickPress, LastPress, next_click_count, view_shortcut};
use sx_feature_editor::keys::{KeyEvent, editor_key_name, editor_modifiers, platform_shortcut};
use sx_feature_editor::text_measure::{TextStyle, css_font, measure_text_box};
use sx_feature_editor::viewport::{Pt, Size, Viewport};

const ORIGIN: Viewport = Viewport {
    zoom: 1.0,
    offset_x: 0.0,
    offset_y: 0.0,
};

/// Covers: [F-ED-28] counts a double click itself when the system reports detail 0 on press
#[test]
fn counts_a_double_click_itself_when_the_system_reports_no_count() {
    let press = |time: f64, x: f64, y: f64, detail: u32| ClickPress { time, x, y, detail };
    // 1. The first press starts a series.
    let first = next_click_count(None, press(1000.0, 50.0, 50.0, 0));
    assert_eq!(first, 1);
    // 2. A press soon after, at about the same place, continues it.
    let last = LastPress {
        time: 1000.0,
        x: 50.0,
        y: 50.0,
        count: first,
    };
    assert_eq!(next_click_count(Some(last), press(1200.0, 52.0, 49.0, 0)), 2);
    // 3. Too late, or too far away: a new series.
    let last = LastPress {
        time: 1000.0,
        x: 50.0,
        y: 50.0,
        count: 1,
    };
    assert_eq!(next_click_count(Some(last), press(1600.0, 50.0, 50.0, 0)), 1);
    assert_eq!(next_click_count(Some(last), press(1100.0, 60.0, 50.0, 0)), 1);
    // 4. A system that does count is trusted.
    assert_eq!(next_click_count(None, press(0.0, 0.0, 0.0, 2)), 2);
}

/// Covers: [F-ED-28] DOM codes become Avalonia key names; modifiers follow the platform
#[test]
fn key_codes_become_editor_key_names_and_modifiers_follow_the_platform() {
    let names: Vec<Option<String>> = [
        "KeyV",
        "Digit5",
        "Delete",
        "ArrowLeft",
        "Equal",
        "Comma",
        "F5",
        "ShiftLeft",
    ]
    .iter()
    .map(|code| editor_key_name(code, false))
    .collect();
    let expected = ["V", "D5", "Delete", "Left", "OemPlus", "OemComma", "F5"].map(|s| Some(s.to_owned()));
    // 1. The seven named keys, then a lone modifier that has no name.
    assert_eq!(names[..7], expected);
    assert_eq!(names[7], None);
    // 2. macOS: the delete key deletes; elsewhere Backspace stays Back.
    assert_eq!(editor_key_name("Backspace", true).as_deref(), Some("Delete"));
    assert_eq!(editor_key_name("Backspace", false).as_deref(), Some("Back"));
    // 3. Command plays Ctrl on macOS only.
    let e = KeyEvent {
        code: "KeyZ",
        ctrl: false,
        shift: true,
        alt: false,
        meta: true,
    };
    assert_eq!(
        editor_modifiers(&e, true),
        KeyModifiers {
            ctrl: true,
            shift: true,
            alt: false,
            meta: false
        }
    );
    assert_eq!(
        editor_modifiers(&e, false),
        KeyModifiers {
            ctrl: false,
            shift: true,
            alt: false,
            meta: false
        }
    );
}

/// Covers: [F-ED-28] shortcut hints are written as each OS writes them
#[test]
fn shortcut_hints_follow_the_platform() {
    // Each OS writes the same hint its own way
    assert_eq!(platform_shortcut("Ctrl+Shift+F", false), "Ctrl+Shift+F");
    assert_eq!(platform_shortcut("Ctrl+Z", true), "⌘Z");
    assert_eq!(platform_shortcut("Ctrl+Shift+Z", true), "⇧⌘Z");
    assert_eq!(platform_shortcut("Shift+Delete", true), "⇧⌫");
    assert_eq!(platform_shortcut("Control+H", true), "⌃H");
    assert_eq!(platform_shortcut("Home", true), "↖");
    assert_eq!(platform_shortcut("PageUp", true), "⇞");
}

/// Covers: [F-ED-28] view shortcuts act on the viewport, other keys are ignored
#[test]
fn view_shortcuts_act_on_the_viewport_and_ignore_other_keys() {
    let view = Size {
        width: 800.0,
        height: 600.0,
    };
    let image = Size {
        width: 400.0,
        height: 300.0,
    };
    let center = Pt { x: 400.0, y: 300.0 };
    let run = |code: &str, alt: bool| view_shortcut(code, alt, ORIGIN, view, image, center, 1.0);
    // 1. Ctrl+0 and Ctrl+1 are 100% centered; Ctrl+Alt+0 fits (a small picture stays at 100%).
    let hundred = run("Digit0", false).unwrap();
    assert_eq!(
        (hundred.zoom, hundred.offset_x, hundred.offset_y),
        (1.0, 200.0, 150.0)
    );
    assert_eq!(run("Digit1", false), Some(hundred));
    assert_eq!(run("Digit0", true).unwrap().zoom, 1.0);
    // 2. Ctrl+= zooms in by 1.1 around the center, Ctrl+- out.
    assert!((run("Equal", false).unwrap().zoom - 1.1).abs() < 1e-12);
    assert!((run("Minus", false).unwrap().zoom - 1.0 / 1.1).abs() < 1e-12);
    // 3. Any other key is not a view command.
    assert_eq!(run("KeyA", false), None);
}

/// Covers: [F-ED-08][S-ED-01] the text box is the widest line by the line count, wrapped at a width limit
#[test]
fn the_text_box_is_the_widest_line_by_the_line_count() {
    let style = TextStyle {
        font_family: "Arial".to_owned(),
        font_size: 20.0,
        bold: true,
        italic: false,
    };
    let width_of = |line: &str, _font: &str| line.chars().count() as f64 * 10.0;
    // 1. "ab", "abcd" and an empty line: 40 wide, 3 lines of 25.
    assert_eq!(
        measure_text_box("ab\nabcd\n", &style, &width_of, None),
        (40.0, 75.0)
    );
    // 2. At 50 px the words wrap: "ab cd" + "ef".
    assert_eq!(
        measure_text_box("ab cd ef", &style, &width_of, Some(50.0)),
        (50.0, 50.0)
    );
    // 3. The renderer's fallback families follow so the box is measured in the face the text is drawn with.
    let italic = TextStyle {
        italic: true,
        ..style
    };
    assert_eq!(
        css_font(&italic),
        r#"italic bold 20px "Arial", "Segoe UI", "Arial", "Helvetica Neue", "Helvetica", "Liberation Sans", "DejaVu Sans", "Noto Sans", "Ubuntu", sans-serif"#
    );
}
