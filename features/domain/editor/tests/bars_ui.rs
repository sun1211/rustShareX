//! One test per bar or dialog state of the editor (toolbar, File menu, options, colour panel, bottom bar, emoji picker
//! S-ED-06, insert image S-ED-05, toolbar customisation S-ED-08): each draws the screen in a kittest harness, acts like
//! a user and checks the document through the editor's own state.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sx_editor_core::EditorTool;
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
        let view = build_view(&self.state, false, false, false, 1.0);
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
    open_emoji(&mut rig.chrome);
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
    open_emoji(&mut rig.chrome);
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
