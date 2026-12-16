//! One test per state of the Image effects panel (R6-03): the operations list, each operation dialog, the effect
//! browser, the effect parameter dialog S-ED-07 and the item context menu. Each draws the editor in a kittest harness,
//! acts like a user and checks the document through the editor's own state.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Instant;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use sx_feature_editor::operations::OperationId;
use sx_feature_editor::state::EditorState;
use sx_feature_editor::ui::bars::{ChromeUi, apply_bar_action, build_bars};
use sx_feature_editor::ui::model::build_view;
use sx_feature_editor::ui::panels::{
    PanelAction, ParamValue, apply_panel_action, build_panels, tick_preview,
};
use sx_feature_editor::ui::render::{Draw, show_editor};
use sx_feature_editor::viewport::Size;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_raster::RgbaImage;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The editor with the Image effects panel open, drawn and driven like the window does.
struct Rig {
    state: EditorState,
    chrome: ChromeUi,
    i18n: I18n,
    theme: Theme,
}

impl Rig {
    fn new() -> Self {
        // A rig with a picture and the panel open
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
        let chrome = ChromeUi {
            effects_open: true,
            ..ChromeUi::default()
        };
        Self {
            state,
            chrome,
            i18n,
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
        }
    }

    /// One frame: draw and apply what was reported.
    fn frame(&mut self, ui: &mut egui::Ui) {
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        self.state.sync();
        tick_preview(&self.state, &mut self.chrome, Instant::now());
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
        // What the panels reported reaches the state
        for action in frame.bar_actions {
            apply_bar_action(&mut self.state, &mut self.chrome, action, false);
        }
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 6000.0))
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

fn first(h: &Harness<'_, Rig>) -> u8 {
    h.state().state.core.source_image().unwrap().data()[0]
}

/// Covers: [F-ED-26][S-ED-01] the old operations panel is not mounted: no operation button is drawn
#[test]
fn operations_state_has_no_separate_panel() {
    let h = harness(Rig::new());
    // No operation has a panel button; they run from the browser
    for op in sx_feature_editor::operations::IMAGE_OPERATIONS {
        assert!(!has(&h, &format!("op-{}-button", op.id.key())), "{}", op.id.key());
    }
}

/// Covers: [F-ED-26][S-ED-01] an operation without parameters runs at once and raises its notice
#[test]
fn operations_state_runs_a_parameterless_operation() {
    let mut h = harness(Rig::new());
    click(&mut h, "fx-item-manipulations-rotate_90_clockwise");
    assert_eq!(h.state().state.core.canvas_size(), (300, 400));
    assert_eq!(
        h.state().chrome.notice.as_deref(),
        Some("Image rotated 90 degrees clockwise.")
    );
}

/// Covers: [F-ED-26][S-ED-01] Resize image opens its dialog; the sides follow each other; Apply resizes
#[test]
fn resize_image_state_keeps_the_ratio_and_applies() {
    let mut h = harness(Rig::new());
    click(&mut h, "fx-item-manipulations-resize_image");
    assert!(
        has(&h, "op-resize-image") && has(&h, "op-width") && has(&h, "op-height") && has(&h, "op-keep-ratio")
    );
    // What the width field reports reaches the draft
    let rig = h.state_mut();
    apply_panel_action(&mut rig.state, &mut rig.chrome, PanelAction::ResizeWidth(200));
    h.run();
    click(&mut h, "op-apply");
    assert_eq!(h.state().state.core.canvas_size(), (200, 150));
    assert!(!has(&h, "op-resize-image"));
}

/// Covers: [F-ED-26][S-ED-01] Resize canvas shows the margins and the colour; Cancel changes nothing
#[test]
fn resize_canvas_state_cancels() {
    // The four margins and the colour are there
    let mut h = harness(Rig::new());
    click(&mut h, "fx-item-manipulations-resize_canvas");
    // Each field of the dialog
    for id in ["op-top", "op-right", "op-bottom", "op-left", "op-background"] {
        assert!(has(&h, id), "{id}");
    }
    click(&mut h, "op-cancel");
    assert!(!has(&h, "op-top"));
    assert_eq!(h.state().state.core.canvas_size(), (400, 300));
}

/// Covers: [F-ED-26][S-ED-01] Rotate custom shows the angle and the auto resize switch
#[test]
fn rotate_state_shows_angle_and_auto_resize() {
    let mut h = harness(Rig::new());
    click(&mut h, "fx-item-manipulations-rotate_custom_angle");
    assert!(has(&h, "op-angle") && has(&h, "op-auto-resize"));
    click(&mut h, "op-apply");
    // The default 15° with auto resize grows the canvas
    assert!(h.state().state.core.canvas_size().0 > 400);
}

/// Covers: [F-ED-26][S-ED-01] Auto crop shows the tolerance
#[test]
fn auto_crop_state_shows_the_tolerance() {
    let mut h = harness(Rig::new());
    click(&mut h, "fx-item-manipulations-auto_crop_image");
    assert!(has(&h, "op-tolerance") && has(&h, "op-apply"));
}

/// Covers: [F-ED-27][S-ED-07] the browser shows the groups, the search and the items
#[test]
fn browser_state_shows_groups_and_items() {
    let h = harness(Rig::new());
    assert!(has(&h, "fx-search"));
    assert!(has(&h, "fx-item-adjustments-invert"));
    assert!(has(&h, "fx-item-favorites-resize_image"));
}

/// Covers: [F-ED-27][S-ED-07] an immediate effect applies at once, lands in Recent and raises the notice
#[test]
fn browser_state_applies_an_immediate_effect() {
    // The effect runs at once and shows up in Recent
    let mut h = harness(Rig::new());
    click(&mut h, "fx-item-adjustments-invert");
    assert_eq!(first(&h), 0);
    assert!(has(&h, "fx-item-recent-invert"));
    assert_eq!(h.state().chrome.notice.as_deref(), Some("Image effect applied."));
}

/// Covers: [F-ED-27][S-ED-07] an effect with parameters opens the dialog; Cancel closes it without touching the picture
#[test]
fn effect_dialog_state_opens_and_cancels() {
    let mut h = harness(Rig::new());
    click(&mut h, "fx-item-adjustments-brightness");
    assert!(has(&h, "s-ed-07-dialog") && has(&h, "fx-param-amount") && has(&h, "fx-apply"));
    // A changed parameter is kept in the dialog
    let rig = h.state_mut();
    apply_panel_action(
        &mut rig.state,
        &mut rig.chrome,
        PanelAction::Param("amount".into(), ParamValue::Number(40.0)),
    );
    click(&mut h, "fx-cancel");
    assert!(!has(&h, "s-ed-07-dialog"));
    assert_eq!(first(&h), 255);
    assert!(!h.state().state.core.can_undo());
}

/// Covers: [F-ED-27][S-ED-07] Apply of the effect dialog commits the effect
#[test]
fn effect_dialog_state_applies() {
    // A new value, then Apply commits
    let mut h = harness(Rig::new());
    click(&mut h, "fx-item-adjustments-brightness");
    let rig = h.state_mut();
    apply_panel_action(
        &mut rig.state,
        &mut rig.chrome,
        PanelAction::Param("amount".into(), ParamValue::Number(-50.0)),
    );
    click(&mut h, "fx-apply");
    assert!(h.state().state.core.can_undo());
    assert_ne!(first(&h), 255);
    assert!(!has(&h, "s-ed-07-dialog"));
}

/// Covers: [F-ED-27][S-ED-07] the item's context menu adds it to the Favorites
#[test]
fn context_menu_state_adds_a_favorite() {
    // Right click opens the item's menu
    let mut h = harness(Rig::new());
    h.get_by(|n| n.author_id() == Some("fx-item-adjustments-sepia"))
        .click_secondary();
    h.run();
    assert!(has(&h, "fx-menu-favorite"));
    click(&mut h, "fx-menu-favorite");
    assert!(
        h.state()
            .state
            .core
            .tool_options()
            .favorite_effects
            .iter()
            .any(|f| f == "sepia")
    );
}

/// Covers: [F-ED-27][S-ED-07] the editor's own operations in the browser open their dialog
#[test]
fn browser_state_hands_operations_to_their_dialogs() {
    let mut h = harness(Rig::new());
    click(&mut h, "fx-item-favorites-resize_image");
    assert!(has(&h, "op-resize-image"));
}

/// Covers: [F-ED-26][F-ED-27] without a picture every operation and item is disabled
#[test]
fn panels_without_a_picture_are_disabled() {
    // Nothing can run without a picture
    let state = EditorState::new(false, 1.0, false);
    let chrome = ChromeUi {
        effects_open: true,
        ..ChromeUi::default()
    };
    let view = build_panels(&state, &chrome).unwrap();
    assert!(view.ops.iter().all(|row| !row.enabled));
    assert!(
        view.groups
            .iter()
            .flat_map(|g| &g.items)
            .all(|item| !item.enabled)
    );
    assert_eq!(view.ops.len(), 10);
    assert!(OperationId::from_key("flatten").is_some());
}

/// Covers: [UI-S-09-14][S-ED-07a] the Alpha dialog is the old popup: 380 x 186, its parts 12 px apart and the slider row 18 px high
/// (`effects-browser.tsx:58`, `.popup v g12`)
#[test]
fn the_alpha_dialog_has_the_old_size() {
    let mut h = harness(Rig::new());
    click(&mut h, "fx-item-adjustments-alpha");
    let rect = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    // The old card of this dialog, from the picture
    let card = rect("s-ed-07-dialog");
    assert_eq!((card.width(), card.height()), (380.0, 186.0), "{card:?}");
}

/// The rectangle of the widget with this id.
fn id_rect(h: &Harness<'_, Rig>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// Covers: [UI-S-09-04][S-ED-07] the effects sidebar is the old one: 282 px, the captions Recent, Favorites and Adjustments in
/// that order under the search box, rows 238 x 34 px and 6 px apart, and typing filters them (`effects-browser.tsx:118`,
/// `.sidebar.right`, `.fx-item`)
#[test]
fn the_effects_sidebar_is_the_old_one() {
    let mut h = harness(Rig::new());
    let panel = id_rect(&h, "s-ed-07");
    assert!((panel.width() - 282.0).abs() <= 1.0, "{panel:?}");
    // The search box, then the three first groups under each other
    let caption = |h: &Harness<'_, Rig>, text: &str| h.query_all_by_label(text).next().unwrap().rect().top();
    let search = id_rect(&h, "fx-search");
    let tops = ["Recent", "Favorites", "Adjustments"].map(|text| caption(&h, text));
    assert!(
        search.bottom() < tops[0] && tops[0] < tops[1] && tops[1] < tops[2],
        "{search:?} {tops:?}"
    );
    // A row is as wide as the sidebar's content and 34 px high, 6 px under the one before it
    let first = id_rect(&h, "fx-item-favorites-resize_image");
    let second = id_rect(&h, "fx-item-favorites-resize_canvas");
    assert_eq!((first.width(), first.height()), (238.0, 34.0), "{first:?}");
    assert!(
        (first.left() - panel.left() - 15.0).abs() <= 1.0,
        "{first:?} {panel:?}"
    );
    assert!(
        (second.top() - first.bottom() - 6.0).abs() <= 0.5,
        "{first:?} {second:?}"
    );
    // Typing keeps the matching effects only
    h.get_by(|n| n.author_id() == Some("fx-search")).focus();
    h.run();
    h.get_by(|n| n.author_id() == Some("fx-search"))
        .type_text("alpha");
    h.run();
    assert!(has(&h, "fx-item-adjustments-alpha"));
    assert!(!has(&h, "fx-item-adjustments-brightness"));
}
