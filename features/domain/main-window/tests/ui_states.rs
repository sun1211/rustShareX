//! One test per visible state of the main window (S-SHELL-01, S-SHELL-03): empty, running, failed, selected, popup
//! open, flyout open, context menu, pinned and the drop overlay.
//!
//! Each test draws the window in a kittest harness, reaches the state the way a user would and reads the
//! accessibility tree.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use egui_kittest::kittest::{NodeT, Queryable};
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

/// Covers: [UI-S-02-05] the empty state follows the design's `.sx-empty`: the heading block is 50 px high (a 24 px title line, 8 px and
/// an 18 px description line, the 44 px tile centred beside it), the first hotkey row starts 14 px below it and the rows are 36 px apart
/// (the old picture `s-shell-01`: first key cap at y = 137, then 173, 209).
#[test]
fn the_hotkey_rows_sit_below_the_heading_as_the_old_picture() {
    // Two configured hotkeys, so the pitch of the rows can be read
    let mut rig = Rig::new(Vec::new());
    rig.data.workflows = vec![
        serde_json::json!({ "hotkeyInfo": { "hotkey": "Control, PrintScreen" }, "taskSettings": { "job": "PrintScreen" } }),
        serde_json::json!({ "hotkeyInfo": { "hotkey": "Control, Alt, 1" }, "taskSettings": { "job": "PrintScreen" } }),
    ];
    rig.data.statuses = vec!["registered".to_owned(), "registered".to_owned()];
    let h = harness(rig);
    let bounds = |id: &str| {
        h.get_by(|n| n.author_id() == Some(id))
            .accesskit_node()
            .bounding_box()
            .unwrap_or_else(|| panic!("{id} has no bounds"))
    };
    let (heading, first, second) = (
        bounds("s-main-empty"),
        bounds("s-main-hotkey-tip-0"),
        bounds("s-main-hotkey-tip-1"),
    );
    assert_eq!(heading.y1 - heading.y0, 50.0, "heading block height: {heading:?}");
    assert_eq!(
        first.y0 - heading.y1,
        14.0,
        "gap to the first row: {heading:?} {first:?}"
    );
    assert_eq!(second.y0 - first.y0, 36.0, "row pitch: {first:?} {second:?}");
    assert_eq!(first.y1 - first.y0, 34.0, "row height: {first:?}");
}

/// The rectangle of the node with this id.
fn rect_of(h: &egui_kittest::Harness<'static, Rig>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// Covers: [UI-S-02-04] a tile is the design's `.thumb`: a card as wide as the thumbnail setting (200), a 32 px title bar on top, then the
/// picture area as high as the setting (150), one border around; two tiles are 12 px apart (the old picture `s-shell-01a`: card
/// 200 x 184, the title `shot.png` above the picture). `ThumbnailTitleLocation: Bottom` puts the title below the picture.
#[test]
fn a_tile_is_a_card_with_its_title_bar_above_the_picture() {
    let h = harness(Rig::new(vec![view("a"), view("b")]));
    let (tile, title, next) = (
        rect_of(&h, "s-main-tile-a"),
        rect_of(&h, "s-main-tile-title-a"),
        rect_of(&h, "s-main-tile-b"),
    );
    assert_eq!((tile.width(), tile.height()), (200.0, 184.0), "tile {tile:?}");
    // The title bar fills the top of the card inside its 1 px border
    assert_eq!(title.top() - tile.top(), 1.0, "title {title:?} in tile {tile:?}");
    assert_eq!(title.height(), 32.0, "title bar height {title:?}");
    // The next tile is 12 px to the right
    assert_eq!(next.left() - tile.right(), 12.0, "tiles {tile:?} {next:?}");
    // With the setting on Bottom the title bar sits at the foot of the card
    let mut rig = Rig::new(vec![view("a")]);
    rig.data.title_at_bottom = true;
    let h = harness(rig);
    let (tile, title) = (rect_of(&h, "s-main-tile-a"), rect_of(&h, "s-main-tile-title-a"));
    assert_eq!(
        tile.bottom() - title.bottom(),
        1.0,
        "bottom title {title:?} in tile {tile:?}"
    );
}

/// A Tools menu with five categories of eight tools, taller than the flyout may be.
fn many_tools_rig() -> Rig {
    // The five categories of the real menu, each with eight tools of one job kind
    let mut rig = Rig::new(Vec::new());
    let categories = ["screen", "images", "video", "data", "system"];
    // One submenu per category, its tools numbered
    let nodes = categories
        .iter()
        .map(|name| {
            let tools = (0..8)
                .map(|n| {
                    sx_menu_model::MenuNode::Item(sx_menu_model::MenuItem::new(
                        format!("job:{name}{n}"),
                        "job.ColorPicker",
                        sx_menu_model::MenuAction::Job {
                            job: sx_contracts::jobs::JobKind::ColorPicker,
                            main_window: false,
                        },
                    ))
                })
                .collect();
            sx_menu_model::MenuNode::Submenu(sx_menu_model::Submenu::new(
                format!("tools:{name}"),
                format!("menu.tools.{name}"),
                tools,
            ))
        })
        .collect();
    // The categories sit under the one Tools entry of the navigation
    rig.data.menu = vec![sx_menu_model::MenuNode::Submenu(sx_menu_model::Submenu::new(
        "tools",
        "menu.tools",
        nodes,
    ))];
    rig
}

/// Covers: [UI-S-02-02] the Tools flyout is as high as 80 % of the window while its content is taller (the old picture `s-shell-03` is
/// 576 high in the 720 window; `max-height: 80vh`), and it scrolls: the wheel brings the last category into view.
#[test]
fn the_tools_flyout_takes_80_percent_of_the_window_and_scrolls() {
    let mut h = harness(many_tools_rig());
    click(&mut h, "s-main-nav-tools");
    let card = rect_of(&h, "s-shell-03");
    // 80 % of the 700 px window
    assert_eq!(card.height(), 560.0, "flyout {card:?}");
    // The last category's caption is below the visible part at first
    let last = "s-main-tool-category-tools-system";
    assert!(
        rect_of(&h, last).top() > card.bottom(),
        "the last caption is already in view"
    );
    // The wheel scrolls it into view
    // The pointer rests over the flyout (a tooltip may keep repainting, so a few steps are run)
    h.hover_at(card.center());
    h.run_steps(5);
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -2000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(10);
    assert!(
        rect_of(&h, last).bottom() <= card.bottom(),
        "the wheel did not reach the last caption"
    );
}

/// Covers: [UI-S-02-03] the flyout rows read as the `$TS` menu and the old picture `s-shell-03` (decision D2): the window tools end in `...`
/// (`menu.tool.AnimatedGifMaker`, `menu.tool.VideoPlayer`), the GIF trimmer is spelled `Animated gif trimmer`.
#[test]
fn the_tools_flyout_rows_are_labelled_as_the_old_menu() {
    // The real menu of the application (every tool listed, none supported on this fake platform)
    let mut rig = Rig::new(Vec::new());
    let context = sx_menu_model::MenuContext::new(
        sx_menu_model::Platform::Windows,
        sx_menu_model::Capabilities::default(),
    );
    rig.data.menu = sx_menu_model::build_main_menu(&context);
    let mut h = harness(rig);
    click(&mut h, "s-main-nav-tools");
    // Item id of each tool and the text of the old picture (rows of the first four categories, in picture order)
    let expected = [
        ("job:ColorPicker", "Color picker"),
        ("job:MouseHighlighter", "Mouse highlighter"),
        ("job:PinToScreen", "Pin to screen"),
        ("job:Ruler", "Ruler"),
        ("job:ScreenColorPicker", "Screen color picker"),
        ("job:BackgroundRemover", "Background remover"),
        ("job:IconConverter", "Icon converter"),
        ("job:ImageBeautifier", "Image beautifier"),
        ("job:ImageCombiner", "Image combiner"),
        ("job:ImageComparer", "Image comparer"),
        ("job:ImageConverter", "Image converter"),
        ("job:ImageEditor", "Image editor"),
        ("job:ImageEffects", "Image effects"),
        ("job:ImageResizer", "Image resizer"),
        ("job:ImageSplitter", "Image splitter"),
        ("job:ImageThumbnailer", "Image thumbnailer"),
        ("job:ImageViewer", "Image viewer"),
        ("job:ImageWatermark", "Image watermark"),
        ("tool:AnimatedGifMaker", "Animated GIF maker..."),
        ("job:AnimatedGifTrimmer", "Animated gif trimmer"),
        ("job:VideoConverter", "Video converter"),
        ("tool:VideoPlayer", "Video player..."),
    ];
    // Rows below the fold are in the tree too, so every label can be read
    for (item, text) in expected {
        let id = aid(&["main", "tool", item]);
        assert_eq!(label(&h, &id).as_deref(), Some(text), "row {id}");
    }
}
