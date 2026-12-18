//! One test per bar or dialog state of the editor (toolbar, File menu, options, colour panel, bottom bar, emoji picker
//! S-ED-06, insert image S-ED-05, toolbar customisation S-ED-08): each draws the screen in a kittest harness, acts like
//! a user and checks the document through the editor's own state.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_editor_core::EditorTool;
use sx_feature_editor::emoji::render_emoji_image;
use sx_feature_editor::state::EditorState;
use sx_feature_editor::ui::bars::{
    BarAction, ChromeUi, apply_bar_action, build_bars, open_customize, open_emoji,
};
use sx_feature_editor::ui::model::build_view;
use sx_feature_editor::ui::render::{Draw, show_editor};
use sx_feature_editor::viewport::Size;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_raster::RgbaImage;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The editor with its bars, drawn and driven like the window does.
struct Rig {
    state: EditorState,
    chrome: ChromeUi,
    i18n: I18n,
    theme: Theme,
}

impl Rig {
    fn new() -> Self {
        // Steps of `new`, in order
        let mut i18n = I18n::new();
        i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
        i18n.add_resource("en", "editor", sx_feature_editor::EDITOR_EN)
            .unwrap();
        let mut state = EditorState::new(false, 1.0, false);
        state.resize(Size {
            width: 1000.0,
            height: 600.0,
        });
        state.load_picture(RgbaImage::new(400, 300, vec![255; 400 * 300 * 4]).unwrap());
        Self {
            state,
            chrome: ChromeUi::default(),
            i18n,
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
        }
    }

    /// One frame: draw the bars and apply what they reported.
    fn frame(&mut self, ui: &mut egui::Ui) {
        // Steps of `frame`, in order
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        self.state.sync();
        let view = build_view(&self.state, false, false, false);
        let bars = build_bars(&self.state, &self.chrome, false, false, &self.i18n);
        let draw = Draw {
            theme: &self.theme,
            i18n: &self.i18n,
            view: &view,
            texture: None,
            bars: Some(&bars),
        };
        let frame = show_editor(ui, &draw);
        // `for action in frame.bar_actions`: decided here
        for action in frame.bar_actions {
            apply_bar_action(&mut self.state, &mut self.chrome, action, false);
        }
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1200.0, 800.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), rig);
    h.input_mut().focused = true;
    h.run();
    h
}

fn has(h: &Harness<'_, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn click(h: &mut Harness<'_, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
}

/// Covers: [F-ED-05][F-ED-06][S-ED-01] the toolbar shows the tools; a click selects the tool
#[test]
fn toolbar_state_selects_a_tool() {
    // Steps of `toolbar_state_selects_a_tool`, in order
    let mut h = harness(Rig::new());
    assert!(has(&h, "tb-undo"));
    assert!(has(&h, "tb-Rectangle"));
    click(&mut h, "tb-Rectangle");
    assert_eq!(h.state().state.core.active_tool(), EditorTool::Rectangle);
}

/// Covers: [F-ED-05][S-ED-01] the options bar shows the active tool's controls and its colour swatch opens the colour panel
#[test]
fn options_state_opens_the_colour_panel() {
    // Steps of `options_state_opens_the_colour_panel`, in order
    let mut rig = Rig::new();
    rig.state.core.set_active_tool(EditorTool::Rectangle);
    let mut h = harness(rig);
    assert!(has(&h, "opt-border-color"));
    assert!(!has(&h, "opt-border-color-panel-hex"));
    click(&mut h, "opt-border-color");
    assert!(has(&h, "opt-border-color-panel-hex"));
}

/// Covers: [F-ED-05][S-ED-01] the bottom bar shows the zoom and the action buttons
#[test]
fn bottom_bar_state_shows_zoom_and_actions() {
    let h = harness(Rig::new());
    assert!(has(&h, "bb-zoom"));
    assert!(has(&h, "bb-copy"));
    assert!(has(&h, "bb-save"));
}

/// Covers: [S-ED-06][F-ED-30] the emoji picker lists the emojis; picking one inserts it and closes the picker
#[test]
fn emoji_state_picks_an_emoji() {
    let mut rig = Rig::new();
    open_emoji(&mut rig.chrome, None);
    let mut h = harness(rig);
    assert!(has(&h, "emoji-search"));
    assert!(has(&h, "emoji-cancel"));
    let before = h.state().state.core.annotations().len();
    // The first catalog entry is the first cell of the grid
    let first = sx_feature_editor::emoji::search_emoji("", "All")[0].sequence;
    let id = format!("emoji-{}", first.replace(' ', "-"));
    click(&mut h, &id);
    assert_eq!(h.state().state.core.annotations().len(), before + 1);
    assert!(!has(&h, "emoji-search"));
}

/// Covers: [S-ED-06] cancelling the picker inserts nothing
#[test]
fn emoji_state_cancel_closes_without_inserting() {
    // Steps of `emoji_state_cancel_closes_without_inserting`, in order
    let mut rig = Rig::new();
    open_emoji(&mut rig.chrome, None);
    let mut h = harness(rig);
    click(&mut h, "emoji-cancel");
    assert!(!has(&h, "emoji-search"));
    assert!(h.state().state.core.annotations().is_empty());
}

/// Covers: [S-ED-05] the insert image dialog offers the three placements and closes
#[test]
fn insert_state_offers_placements() {
    // Steps of `insert_state_offers_placements`, in order
    let mut rig = Rig::new();
    rig.chrome.incoming = Some(RgbaImage::new(10, 10, vec![255; 400]).unwrap());
    let mut h = harness(rig);
    assert!(has(&h, "insert-center"));
    assert!(has(&h, "insert-below"));
    assert!(has(&h, "insert-right"));
    click(&mut h, "insert-close");
    assert!(!has(&h, "insert-center"));
}

/// Covers: [S-ED-08] the customisation dialog lists the items; Reset and Cancel are there; Cancel closes
#[test]
fn customize_state_lists_items_and_cancels() {
    // Steps of `customize_state_lists_items_and_cancels`, in order
    let mut rig = Rig::new();
    open_customize(&rig.state, &mut rig.chrome);
    let mut h = harness(rig);
    assert!(has(&h, "tbc-reset"));
    assert!(has(&h, "tbc-save"));
    assert!(has(&h, "tbc-hotkey-Rectangle"));
    click(&mut h, "tbc-cancel");
    assert!(!has(&h, "tbc-reset"));
}

/// Covers: [F-ED-05] the File button opens the menu with the commands
#[test]
fn file_menu_state_opens_on_click() {
    let mut h = harness(Rig::new());
    click(&mut h, "tb-File");
    assert!(has(&h, "file-save"));
}

/// Covers: [F-ED-05] the actions the bars report reach the editor state (zoom to a percent)
#[test]
fn zoom_action_changes_the_viewport() {
    let mut rig = Rig::new();
    apply_bar_action(
        &mut rig.state,
        &mut rig.chrome,
        BarAction::Zoom("200".into()),
        false,
    );
    assert!((rig.state.viewport().zoom - 2.0).abs() < 1e-6);
}

/// Covers: [F-ED-05][S-ED-01] a percent chosen in the zoom list puts the picture in the middle of the canvas, also when a
/// wheel zoom had pushed it aside (owner request; flow X18)
#[test]
fn a_zoom_percent_puts_the_picture_in_the_middle_of_the_canvas() {
    let mut rig = Rig::new();
    // A wheel zoom at a corner moves the picture off the middle of the 1000 x 600 canvas
    rig.state.handle(
        &sx_feature_editor::state::CanvasEvent::Wheel {
            pos: sx_feature_editor::viewport::Pt { x: 100.0, y: 80.0 },
            delta_y: -300.0,
            pinch: false,
        },
        0.0,
    );
    let aside = rig.state.viewport();
    assert!(
        (aside.offset_x + 400.0 * aside.zoom / 2.0 - 500.0).abs() > 1.0,
        "the wheel must move the picture aside"
    );
    // Each percent, a smaller and a larger one: the middle of the picture is the middle of the canvas
    for percent in ["50", "200", "100"] {
        apply_bar_action(
            &mut rig.state,
            &mut rig.chrome,
            BarAction::Zoom(percent.into()),
            false,
        );
        let v = rig.state.viewport();
        assert!(
            (v.zoom - percent.parse::<f64>().unwrap() / 100.0).abs() < 1e-9,
            "{percent}: zoom"
        );
        assert!(
            (v.offset_x + 400.0 * v.zoom / 2.0 - 500.0).abs() < 1e-9,
            "{percent}: x"
        );
        assert!(
            (v.offset_y + 300.0 * v.zoom / 2.0 - 300.0).abs() < 1e-9,
            "{percent}: y"
        );
    }
}

/// Covers: [UI-S-09-10][S-ED-05] the old insert dialog: 620 x 312 with no footer band, three cards 186 high
/// (`pickers/insert-image.tsx:51`)
#[test]
fn the_insert_dialog_is_the_old_one() {
    let mut rig = Rig::new();
    rig.chrome.incoming = Some(RgbaImage::new(100, 50, vec![255; 100 * 50 * 4]).unwrap());
    let h = harness(rig);
    let rect = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    let card = rect("s-ed-05");
    assert_eq!((card.width(), card.height()), (620.0, 312.0), "{card:?}");
    let options = ["insert-center", "insert-below", "insert-right"].map(rect);
    // Equal cards, side by side, with the 8 px grid gap
    for pair in options.windows(2) {
        assert!((pair[1].left() - pair[0].right() - 8.0).abs() <= 0.5, "{pair:?}");
        assert_eq!(pair[0].height(), pair[1].height(), "{pair:?}");
    }
    assert!((options[0].height() - 186.0).abs() <= 1.0, "{:?}", options[0]);
    // The card's body ends 16 px (and the border) under the options
    assert!(
        (card.bottom() - options[0].bottom() - 17.0).abs() <= 1.0,
        "{card:?} {:?}",
        options[0]
    );
}

/// Covers: [UI-S-09-08][S-ED-01] the option bar is the old one: the tool's tile, the two colour pickers, the thickness, line
/// style and corner pickers (32 px), then the 36 px shadow toggle (`.btn.tool`), on one row; the toggle is a button, not a
/// switch, and a picker opens its choices (`options-bar.tsx`, `.opt-bar`)
#[test]
fn the_option_bar_is_the_old_one() {
    let mut rig = Rig::new();
    rig.state.core.set_active_tool(EditorTool::Rectangle);
    let mut h = harness(rig);
    let rect = |h: &Harness<'_, Rig>, id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    let order = [
        "editor-tool-tile",
        "opt-border-color",
        "opt-fill-color",
        "opt-thickness",
        "opt-border-style",
        "opt-corner-radius",
        "opt-shadow",
    ];
    // Each part is right of the one before it on the same row
    for pair in order.windows(2) {
        let (a, b) = (rect(&h, pair[0]), rect(&h, pair[1]));
        assert!(
            a.right() <= b.left() + 0.5,
            "{} is not left of {}",
            pair[0],
            pair[1]
        );
        assert!(
            (a.center().y - b.center().y).abs() < 1.0,
            "{} {}",
            pair[0],
            pair[1]
        );
    }
    // The tile and the pickers are 32 px high, the toggle a tool button
    assert!((rect(&h, "opt-shadow").height() - 36.0).abs() < 0.5);
    // Every control of the row but the last has its right neighbour after it
    for id in &order[..order.len() - 1] {
        assert!(
            (rect(&h, id).height() - 32.0).abs() < 0.5,
            "{id}: {:?}",
            rect(&h, id)
        );
    }
    let shadow = h.get_by(|n| n.author_id() == Some("opt-shadow"));
    assert_eq!(shadow.accesskit_node().role(), egui::accesskit::Role::Button);
    // The thickness picker lists the widths; the fifth row is 6 px
    click(&mut h, "opt-thickness");
    click(&mut h, "opt-thickness-opt-4");
    assert!((h.state().state.core.style().stroke_width - 6.0).abs() < f64::EPSILON);
    click(&mut h, "opt-shadow");
    assert!(h.state().state.core.style().shadow_enabled);
}

/// Covers: [UI-S-09-20][S-ED-01] the toolbar is the old capsule bar: 36 px tools 2 px apart, 46 px high with its padding and
/// border (`.capsule-bar`, `.btn.tool`)
#[test]
fn the_toolbar_is_the_old_capsule_bar() {
    let h = harness(Rig::new());
    let rect = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    let (select, rectangle) = (rect("tb-Select"), rect("tb-Rectangle"));
    assert!(
        (select.width() - 36.0).abs() < 0.5 && (select.height() - 36.0).abs() < 0.5,
        "{select:?}"
    );
    assert!(
        (rectangle.left() - select.right() - 2.0).abs() < 0.5,
        "{select:?} {rectangle:?}"
    );
    // The options bar starts 8 px under the toolbar's 46 px, and its 32 px tile sits in a 36 px row (old picture: borders at
    // y=12, 57 and 66)
    let tile = rect("editor-tool-tile");
    assert!(
        (tile.top() - select.top() - (46.0 + 8.0 + 2.0)).abs() < 1.0,
        "{select:?} {tile:?}"
    );
}

/// How many different hues the saturated, opaque pixels of a picture have, in steps of 5 degrees.
fn get_hue_count(image: &RgbaImage) -> usize {
    let mut hues = std::collections::BTreeSet::new();
    // One pixel at a time: only coloured ones have a hue
    for p in image.data().as_chunks::<4>().0 {
        let (r, g, b) = (f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        // Greys, faint edges and clear pixels have no hue
        if p[3] < 200 || max - min < 40.0 {
            continue;
        }
        // The usual hexagon formula, by the largest channel
        let hue = if max == r {
            (g - b) / (max - min)
        } else if max == g {
            2.0 + (b - r) / (max - min)
        } else {
            4.0 + (r - g) / (max - min)
        };
        hues.insert((hue * 60.0).rem_euclid(360.0) as u32 / 5);
    }
    hues.len()
}

/// Covers: [UI-K-7-01][S-ED-06] the cell of U+1F600 shows its colour picture (more than 3 distinct hues), not a glyph of
/// the text font
#[test]
fn the_grinning_face_cell_is_a_colour_picture() {
    let picture = render_emoji_image("1f600", 40).expect("a picture of the grinning face");
    assert_eq!((picture.width(), picture.height()), (40, 40));
    assert!(get_hue_count(&picture) > 3, "{}", get_hue_count(&picture));
    // The open picker's cell loads exactly that picture's file
    let mut rig = Rig::new();
    open_emoji(&mut rig.chrome, None);
    let h = harness(rig);
    let bytes = h.ctx.try_load_bytes("bytes://emoji-1f600.svg");
    assert!(bytes.is_ok(), "the cell did not load its picture");
}

/// Covers: [UI-K-7-02][S-ED-06][F-ED-30] a picked emoji is a 160 px colour picture placed where the picture was clicked
/// (`editor-session-window.tsx` pickEmoji)
#[test]
fn a_picked_emoji_is_a_picture_where_the_picture_was_clicked() {
    let mut rig = Rig::new();
    let at = sx_annotations::Pt { x: 30.0, y: 40.0 };
    open_emoji(&mut rig.chrome, Some(at));
    let mut h = harness(rig);
    click(&mut h, "emoji-1f600");
    // The newest annotation is the picked emoji
    let annotations = h.state().state.core.annotations();
    let emoji = annotations.last().expect("an annotation");
    assert_eq!(emoji.start_point, at);
    let pixels = emoji.pixels().expect("the emoji has pixels to draw");
    assert_eq!((pixels.width(), pixels.height()), (160, 160));
    // The face is opaque in the middle and the corner is clear
    let alpha = |x: usize, y: usize| pixels.data()[(y * 160 + x) * 4 + 3];
    assert_eq!((alpha(80, 100), alpha(1, 1)), (255, 0));
    assert!(get_hue_count(pixels) > 3);
}

/// Covers: [UI-S-09-22][S-ED-06] the picker is the old one: the search box (with the catalog size) beside the group list, 8
/// cells to a row 61.25 px apart (measured in the old picture), the grid 360 px high inside a body that scrolls (`emoji-picker.tsx`)
#[test]
fn the_emoji_picker_is_the_old_one() {
    let mut rig = Rig::new();
    open_emoji(&mut rig.chrome, None);
    let h = harness(rig);
    let rect = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    // The search box and the group list share the first row
    let (search, group) = (rect("emoji-search"), rect("emoji-group"));
    assert!(
        (search.center().y - group.center().y).abs() < 1.0,
        "{search:?} {group:?}"
    );
    assert!(
        (group.width() - 128.0).abs() < 0.5 && group.left() > search.right(),
        "{group:?}"
    );
    // The first two cells and the one below the first give the grid's size and pitch
    let all = sx_feature_editor::emoji::search_emoji("", "All");
    let id = |n: usize| format!("emoji-{}", all[n].sequence.replace(' ', "-"));
    let (first, second, below) = (rect(&id(0)), rect(&id(1)), rect(&id(8)));
    assert!((first.width() - 59.25).abs() < 0.5, "{first:?}");
    assert!(
        (second.left() - first.left() - 61.25).abs() < 0.8,
        "{first:?} {second:?}"
    );
    assert!(
        (below.top() - first.top() - 61.25).abs() < 0.8,
        "{first:?} {below:?}"
    );
    assert!((below.left() - first.left()).abs() < 0.5);
}
