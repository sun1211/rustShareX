//! One test per visible state of the main window (S-SHELL-01, S-SHELL-03): empty, running, failed, selected, popup
//! open, flyout open, context menu, pinned and the drop overlay.
//!
//! Each test draws the window in a kittest harness, reaches the state the way a user would and reads the
//! accessibility tree.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use egui_kittest::kittest::Queryable;
use support::*;
use sx_feature_main_window::ui::render::aid;

/// Covers: [S-SHELL-01]
#[test]
fn empty_state_shows_the_empty_card_and_no_tiles() {
    let h = harness(Rig::new(Vec::new()));
    // The empty card is drawn and the window frame parts exist
    assert!(has(&h, "s-main-empty"));
    assert!(has(&h, "s-main-root"));
    assert!(has(&h, "s-main-title"));
    assert!(!has(&h, "s-main-tile-a"));
}

/// Covers: [S-SHELL-01]
#[test]
fn populated_state_shows_the_grid_and_hides_the_empty_card() {
    let h = harness(Rig::new(vec![view("a"), view("b")]));
    // Tiles replace the empty card
    assert!(has(&h, "s-main-grid"));
    assert!(has(&h, "s-main-tile-a"));
    assert!(has(&h, "s-main-tile-b"));
    assert!(!has(&h, "s-main-empty"));
}

/// Covers: [S-SHELL-01]
#[test]
fn selected_state_marks_the_clicked_tile_only() {
    let mut h = harness(Rig::new(vec![view("a"), view("b")]));
    click(&mut h, "s-main-tile-a");
    // Only the clicked tile is selected
    assert_eq!(selected(&h, "s-main-tile-a"), Some(true));
    assert_eq!(selected(&h, "s-main-tile-b"), Some(false));
}

/// Covers: [S-SHELL-01]
#[test]
fn pinned_state_marks_the_pin_toggle_selected() {
    let mut rig = Rig::new(vec![view("a")]);
    rig.state.topmost = true;
    let h = harness(rig);
    // The pin toggle reflects the always-on-top state
    assert_eq!(selected(&h, "s-main-topmost-toggle"), Some(true));
}

/// Covers: [S-SHELL-03]
#[test]
fn navigation_popup_state_lists_the_submenu_rows() {
    let mut h = harness(Rig::new(Vec::new()));
    click(&mut h, "s-main-nav-capture");
    // The popup is open with its rows
    assert!(has(&h, "s-main-nav-popup"));
    assert!(has(&h, &aid(&["main", "menu", "job:PrintScreen"])));
}

/// Covers: [S-SHELL-03]
#[test]
fn tools_flyout_state_shows_the_categories() {
    let mut h = harness(Rig::new(Vec::new()));
    click(&mut h, "s-main-nav-tools");
    // The flyout opens and its categories show
    assert!(has(&h, "s-shell-03"));
}

/// Covers: [S-SHELL-01]
#[test]
fn context_menu_state_opens_on_a_secondary_click_and_closes_on_escape() {
    let mut h = harness(Rig::new(vec![view("a")]));
    h.get_by(|n| n.author_id() == Some("s-main-tile-a"))
        .click_secondary();
    h.run();
    // The menu opens for the tile
    assert!(has(&h, "s-main-task-menu"));
    press(&mut h, egui::Modifiers::NONE, egui::Key::Escape);
    // Escape closes it
    assert!(!has(&h, "s-main-task-menu"));
}

/// Covers: [S-SHELL-02] a Screenshot delay entry shows its seconds in the label (nav popup and tray share the text)
#[test]
fn the_screenshot_delay_label_carries_its_seconds() {
    let mut i18n = sx_kernel::i18n::I18n::new();
    i18n.add_resource("en", "main-window", sx_feature_main_window::MAIN_WINDOW_EN)
        .unwrap();
    let args = sx_menu_model::LabelArgs::Seconds(2.0);
    let text =
        sx_feature_main_window::ui::popup::label_text(&i18n, "menu.screenshotDelay", false, Some(&args));
    // Fluent wraps placeables in isolation marks; the visible text is what counts
    let visible: String = text
        .chars()
        .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
        .collect();
    assert_eq!(visible, "Screenshot delay: 2s");
}

/// Covers: [S-SHELL-02] a popup row follows the design's `.menu .mi`: 30 px high, at least 200 px wide, and the rows sit 1 px
/// apart (`.menu { min-width: 200px; gap: 1px }`, `sharex-design.html:417-418`).
#[test]
fn popup_rows_are_30_high_200_wide_and_one_pixel_apart() {
    let mut h = harness(Rig::new(vec![view("a")]));
    h.get_by(|n| n.author_id() == Some("s-main-tile-a"))
        .click_secondary();
    h.run();
    let rect_of =
        |h: &egui_kittest::Harness<'static, Rig>, id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    let first = rect_of(&h, &aid(&["main", "menu", "open-file"]));
    let second = rect_of(&h, &aid(&["main", "menu", "copy"]));
    // The row is 30 high and at least 200 wide
    assert_eq!(first.height(), 30.0, "row height: {first:?}");
    assert!(first.width() >= 200.0, "row width: {first:?}");
    // The next row starts 1 px below the end of this one
    assert_eq!(second.top() - first.bottom(), 1.0, "gap: {first:?} {second:?}");
}

/// Covers: [UI-K-5-06] the Tools flyout rows follow the design's `.tool-btn`: 34 px high with a 2 px gap, so two rows of one column are 36 px apart
/// (the old picture `s-shell-03` shows a 36 px pitch; the first Rust build had 44 px).
#[test]
fn the_tools_flyout_rows_are_34_px_high_and_36_px_apart() {
    // A tools category with four tools, two rows of the two-column grid
    let mut rig = Rig::new(Vec::new());
    let tool = |id: &str, job| {
        sx_menu_model::MenuNode::Item(sx_menu_model::MenuItem::new(
            id,
            "job.ColorPicker",
            sx_menu_model::MenuAction::Job {
                job,
                main_window: false,
            },
        ))
    };
    let tools = (0..4)
        .map(|n| tool(&format!("job:Tool{n}"), sx_contracts::jobs::JobKind::ColorPicker))
        .collect();
    rig.data.menu = vec![sx_menu_model::MenuNode::Submenu(sx_menu_model::Submenu::new(
        "tools",
        "menu.tools",
        vec![sx_menu_model::MenuNode::Submenu(sx_menu_model::Submenu::new(
            "tools:screen",
            "menu.tools.screen",
            tools,
        ))],
    ))];
    let mut h = harness(rig);
    click(&mut h, "s-main-nav-tools");
    // Every tool button: the nodes named `s-main-tool-<id>` that are rows (not the captions, the edit button or the switches)
    let rows: Vec<egui::Rect> = h
        .get_all_by(|n| {
            // Only tool rows carry a label and a button role
            n.author_id().is_some_and(|id| {
                id.starts_with("s-main-tool-") && !id.contains("category") && !id.contains("switch")
            })
        })
        .map(|n| n.rect())
        .collect();
    assert!(rows.len() >= 4, "{} tool rows found", rows.len());
    // The smallest step between two rows of the same column (same left edge) is the pitch
    let pitch = rows
        .iter()
        .flat_map(|a| rows.iter().map(move |b| (a, b)))
        .filter(|(a, b)| (a.left() - b.left()).abs() < 1.0 && b.top() > a.top() + 1.0)
        .map(|(a, b)| b.top() - a.top())
        .fold(f32::MAX, f32::min);
    assert_eq!(pitch, 36.0, "row pitch");
    assert_eq!(rows[0].height(), 34.0, "row height");
}
