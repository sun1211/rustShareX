//! One kittest per state of the mouse highlighter window (S-TOOL-25) and its overlay (S-TOOL-25a). Ported from
//! `$TS packages/ui-dom/test/mouse-highlighter-windows.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::{Arc, Mutex};
use sx_feature_tools_screen::TOOLS_SCREEN_EN;
use sx_feature_tools_screen::color::service::MemoryColorSettings;
use sx_feature_tools_screen::highlighter::{HighlighterEnv, MouseHighlighterService, MouseSample};
use sx_feature_tools_screen::host::ScreenToolsHost;
use sx_feature_tools_screen::screen_picker::{
    FrozenShot, PickerEnv, ScreenColorPickerService, ScreenFreezer, ScreenPickerOptions,
};
use sx_feature_tools_screen::ui::highlighter_model::{
    HighlighterAction, HighlighterWindowState, OverlayState, css_to_rgba,
};
use sx_feature_tools_screen::ui::highlighter_render::show_overlay;
use sx_feature_tools_screen::ui::widgets::{Look, render_text};
use sx_feature_tools_screen::ui::window::run_highlighter_frame;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_platform::fake::RecordingClipboard;
use sx_tools_data::mouse_highlighter::{DrawCommand, HighlighterOptions};
use sx_ui_kit::theme::{Accent, Mode, Theme};

struct Freezer;

impl ScreenFreezer for Freezer {
    fn capture(&self) -> Vec<FrozenShot> {
        Vec::new()
    }
}

struct PEnv;

impl PickerEnv for PEnv {
    fn options(&self) -> ScreenPickerOptions {
        ScreenPickerOptions::default()
    }
    fn copy_text(&self, _text: &str) {}
    fn notify(&self, _text: &str) {}
}

/// A mouse that has buttons or not and can start or not.
struct Env {
    buttons: bool,
    fail: Mutex<Option<String>>,
}

impl HighlighterEnv for Env {
    fn options(&self) -> HighlighterOptions {
        HighlighterOptions::default()
    }
    fn read_mouse(&self) -> Option<MouseSample> {
        Some(MouseSample {
            x: 0.0,
            y: 0.0,
            buttons: [false; 3],
        })
    }
    fn has_buttons(&self) -> bool {
        self.buttons
    }
    fn start_poll(&self) -> Result<(), String> {
        self.fail.lock().unwrap().clone().map_or(Ok(()), Err)
    }
    fn stop_poll(&self) {}
    fn render(&self, _commands: &[DrawCommand]) {}
    fn on_error(&self, _message: &str) {}
    fn on_change(&self) {}
}

fn host(buttons: bool) -> ScreenToolsHost {
    let picker = ScreenColorPickerService::new(Arc::new(Freezer), Arc::new(PEnv));
    let host = ScreenToolsHost::new(
        Arc::new(MemoryColorSettings::default()),
        Arc::new(RecordingClipboard::default()),
        picker,
    );
    host.with_highlighter(MouseHighlighterService::new(Arc::new(Env {
        buttons,
        fail: Mutex::new(None),
    })))
}

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "tools-screen", TOOLS_SCREEN_EN).unwrap();
    i18n
}

struct Rig {
    state: HighlighterWindowState,
    actions: Vec<HighlighterAction>,
}

fn window(host: &ScreenToolsHost) -> Harness<'static, Rig> {
    let mut h = Harness::builder().with_size(vec2(520.0, 360.0)).build_ui_state(
        |ui, r: &mut Rig| {
            // Theme and icons are installed like the real window does
            let theme = Theme::new(Mode::Dark, Accent::default_accent());
            theme.apply(ui.ctx());
            sx_ui_kit::icons::install(ui.ctx());
            let i18n = i18n();
            // Run one frame and keep what the user did; the form of the settings is a one-line probe here
            let look = Look {
                theme: &theme,
                i18n: &i18n,
            };
            let actions = run_highlighter_frame(ui, &r.state, &look, &mut |ui| {
                render_text(ui, &look, "mh-form-probe", "form probe");
            });
            r.actions.extend(actions);
        },
        Rig {
            state: HighlighterWindowState::new(host.clone()),
            actions: Vec::new(),
        },
    );
    h.input_mut().focused = true;
    h.step();
    h
}

fn has<S>(h: &Harness<'static, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn label(h: &Harness<'static, Rig>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .label()
        .unwrap_or_default()
        .to_owned()
}

/// Covers: [F-APP-12][S-TOOL-25] the window shows the start button, the tip and the settings hint
#[test]
fn the_window_offers_start_with_its_tip() {
    // Scenario: idle highlighter
    let h = window(&host(true));
    assert!(has(&h, "s-tool-25") && has(&h, "mh-tip") && has(&h, "mh-settings"));
    assert_eq!(label(&h, "mh-toggle"), "Start highlighting");
    assert!(!has(&h, "mh-no-buttons") && !has(&h, "mh-error"));
}

/// Covers: [UI-F-10-03][S-TOOL-25] the settings form sits in the card under the title, above the start button and the tip,
/// and the one sentence that pointed to Task settings is gone
/// Spec: `$TS mouse-highlighter-windows.tsx:40`: a card titled "Mouse highlighter" holds `TaskPageControls`
/// (`testId="mh-settings"`), then the failure line, the toggle button and the tip.
#[test]
fn the_form_is_drawn_inside_the_card_between_the_title_and_the_toggle() {
    // Scenario: idle highlighter; the window's own nodes and the form's probe are placed top to bottom
    let h = window(&host(true));
    let top = |id: &str| {
        h.get_by(|n| n.author_id() == Some(id))
            .accesskit_node()
            .raw_bounds()
            .map(|b| b.y0)
            .unwrap_or_default()
    };
    // Title, then the form, then the button, then the tip
    assert!(
        top("mh-title") < top("mh-form-probe"),
        "title is not above the form"
    );
    assert!(
        top("mh-form-probe") < top("mh-toggle"),
        "form is not above the toggle"
    );
    assert!(top("mh-toggle") < top("mh-tip"), "toggle is not above the tip");
    // The container the form sits in has the id of `$TS`
    assert!(has(&h, "mh-settings"));
    // The old pointer to Task settings is not a node any more
    assert_eq!(
        h.query_all_by_label_contains("The highlighter options are in Task settings")
            .count(),
        0
    );
}

/// Covers: [UI-S-10-54][S-TOOL-25] the tip under the button wraps inside the window's 20 px of padding (old picture: two lines, the
/// second one starting with "→ Screen recorder.") instead of running out of the window on one line
#[test]
fn the_tip_wraps_inside_the_window() {
    // Scenario: the window as the old one opens, 620 x 820 (the harness keeps 8 px at every side)
    let mut h = window(&host(true));
    h.set_size(vec2(636.0, 836.0));
    // A few frames settle the new size
    for _ in 0..4 {
        h.step();
    }
    let tip = h.get_by(|n| n.author_id() == Some("mh-tip")).rect();
    // The text ends before the right padding (x 600 in the window) and is more than one 16 px line high
    assert!(
        tip.right() <= 8.0 + 600.0 + 1.0,
        "the tip runs out of the window: {tip:?}"
    );
    assert!(tip.height() >= 28.0, "the tip is one line high: {tip:?}");
}

/// Covers: [F-APP-12][S-TOOL-25] clicking the toggle reports the action
#[test]
fn clicking_the_toggle_reports_it() {
    // Scenario: one click
    let mut h = window(&host(true));
    h.get_by(|n| n.author_id() == Some("mh-toggle")).click();
    // Give the click a few frames to reach the state
    for _ in 0..4 {
        h.step();
    }
    assert_eq!(h.state().actions, [HighlighterAction::Toggle]);
}

/// Covers: [F-APP-12][S-TOOL-25] the wording follows the manual and recording states
#[test]
fn the_toggle_wording_follows_the_state() {
    // Scenario: manual on, then a recording on top, then manual off during the recording
    let host = host(true);
    let svc = host.highlighter().unwrap().clone();
    // A fresh window offers to switch on
    assert!(window(&host).state().state.toggle_target());
    svc.set_active(true);
    let mut h = window(&host);
    assert_eq!(label(&h, "mh-toggle"), "Stop highlighting");
    // A recording holds the highlighting on
    let lease = svc.begin_recording();
    h.step();
    assert_eq!(label(&h, "mh-toggle"), "Stop highlighting when recording stops");
    svc.set_active(false);
    h.step();
    assert_eq!(label(&h, "mh-toggle"), "Keep highlighting after recording");
    svc.end_recording(lease);
}

/// Covers: [F-APP-12][S-TOOL-25] a system without button state says so
#[test]
fn a_system_without_buttons_says_so() {
    // Scenario: no button state
    let h = window(&host(false));
    assert!(has(&h, "mh-no-buttons"));
}

/// Covers: [F-APP-12][S-TOOL-25] a refused start shows the reason after the original's sentence
#[test]
fn a_refused_start_shows_the_reason() {
    // Scenario: the hub holds an error
    let host = host(true);
    host.hub().set_highlighter_error(Some("no access".to_owned()));
    let h = window(&host);
    assert_eq!(
        label(&h, "mh-error"),
        "Could not start mouse highlighting. no access"
    );
}

/// Covers: [F-APP-12][S-TOOL-25a] the overlay paints the latest frame and shows only while active
#[test]
fn the_overlay_paints_the_frame_while_active() {
    // Scenario: inactive, then active with a frame and a display at (100, 50)
    let host = host(true);
    let state = OverlayState::new(host.clone());
    assert!(!state.is_active());
    host.highlighter().unwrap().set_active(true);
    assert!(state.is_active());
    host.hub().set_highlights(vec![DrawCommand::Circle {
        x: 120.0,
        y: 70.0,
        radius: 10.0,
        fill: "rgba(255, 0, 0, 0.5)".to_owned(),
    }]);
    host.hub().set_overlay_area((100.0, 50.0, 300.0, 200.0));
    assert_eq!(state.area(), (100.0, 50.0, 300.0, 200.0));
    let commands = state.commands();
    let mut h = Harness::builder()
        .with_size(vec2(300.0, 200.0))
        .build_ui(move |ui| show_overlay(ui, egui::pos2(100.0, 50.0), &commands));
    h.step();
    assert!(has(&h, "mouse-overlay"));
}

/// Covers: [F-APP-12][S-TOOL-25a] colours come from the library's `rgba(...)` strings
#[test]
fn css_colours_are_read() {
    // Scenario: a good colour, a bad one
    assert_eq!(css_to_rgba("rgba(255, 0, 10, 0.5)"), Some([255, 0, 10, 128]));
    assert_eq!(css_to_rgba("red"), None);
}
