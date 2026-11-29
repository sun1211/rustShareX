//! Kittests of the scrolling capture window (S-CAP-03), ported from `$TS packages/ui-dom/test/scrolling-capture-window.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::Arc;
use sx_feature_scrolling::SCROLLING_EN;
use sx_feature_scrolling::hub::ScrollSnapshot;
use sx_feature_scrolling::ui::model::build_view;
use sx_feature_scrolling::ui::render::{Look, ScrollAction, WindowState, render_window};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_stitching::{ScrollMethod, ScrollingMessage, ScrollingOptions, ScrollingState};
use sx_ui_kit::theme::{Accent, Mode, Theme};

fn rig() -> (I18n, Theme) {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "scrolling", SCROLLING_EN).unwrap();
    (i18n, Theme::new(Mode::Dark, Accent::default_accent()))
}

fn text<S>(h: &Harness<'_, S>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let node = node.accesskit_node();
    node.label().or_else(|| node.value()).unwrap_or_default()
}

fn has<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn disabled<S>(h: &Harness<'_, S>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

struct Rig {
    snapshot: ScrollSnapshot,
    state: WindowState,
    actions: Vec<ScrollAction>,
}

fn snapshot() -> ScrollSnapshot {
    ScrollSnapshot {
        state: ScrollingState::Ready,
        message: ScrollingMessage::Ready,
        size: None,
        preview: None,
        options: ScrollingOptions::default(),
        border: None,
    }
}

fn window(snapshot: ScrollSnapshot) -> Harness<'static, Rig> {
    // The steps of window, in order
    let mut h = Harness::builder()
        .with_size(egui::vec2(520.0, 620.0))
        .build_ui_state(
            |ui, s: &mut Rig| {
                let (i18n, theme) = rig();
                theme.apply(ui.ctx());
                let look = Look {
                    theme: &theme,
                    i18n: &i18n,
                };
                let view = build_view(&s.snapshot);
                // A picture exists as a texture of the same size
                let texture = s.snapshot.preview.as_ref().map(|_| {
                    ui.ctx().load_texture(
                        "t",
                        egui::ColorImage::filled([8, 8], egui::Color32::WHITE),
                        egui::TextureOptions::LINEAR,
                    )
                });
                let options = s.snapshot.options;
                let actions = render_window(ui, &look, &view, options, texture.as_ref(), &mut s.state);
                s.actions.extend(actions);
            },
            Rig {
                snapshot,
                state: WindowState::default(),
                actions: Vec::new(),
            },
        );
    h.step();
    h.step();
    h
}

fn click<S>(h: &mut Harness<'_, S>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    // A spinner keeps repainting, so the frames are stepped, not settled
    h.step();
    h.step();
    h.step();
}

/// Covers: [F-SCR-01] [F-SCR-06] starts empty and ready: Upload and Copy are disabled, Capture asks the host to start
#[test]
fn starts_empty_and_ready_upload_and_copy_disabled_capture_asks_the_host_to_start() {
    // The steps of starts empty and ready upload and copy disabled capture asks the host to start, in order
    let mut h = window(snapshot());
    assert_eq!(text(&h, "sc-empty"), "Select a scrollable window to begin");
    assert!(text(&h, "sc-status").contains("Ready"));
    assert!(disabled(&h, "sc-upload"));
    assert!(disabled(&h, "sc-copy"));
    click(&mut h, "sc-capture");
    assert_eq!(h.state().actions, vec![ScrollAction::StartStop]);
}

/// Covers: [F-SCR-06] follows the capture: Stop while capturing, Stopping disables it, a finished capture shows the picture and size
#[test]
fn follows_the_capture_from_stop_to_a_finished_picture() {
    // The steps of follows the capture from stop to a finished picture, in order
    let mut s = snapshot();
    s.state = ScrollingState::Capturing;
    s.message = ScrollingMessage::Capturing;
    s.size = Some((800, 1500));
    let mut h = window(s.clone());
    assert_eq!(text(&h, "sc-capture"), "Stop");
    assert!(text(&h, "sc-status").contains("Capturing..."));
    assert!(disabled(&h, "sc-options"));
    // Stopping disables the button
    s.state = ScrollingState::Stopping;
    s.message = ScrollingMessage::Stopping;
    h.state_mut().snapshot = s.clone();
    h.step();
    h.step();
    assert!(disabled(&h, "sc-capture"));
    assert!(text(&h, "sc-status").contains("Stopping capture..."));
    // A finished capture shows the picture, its size and the enabled buttons
    s.state = ScrollingState::Ready;
    s.message = ScrollingMessage::Successful;
    s.preview = Some(Arc::new(vec![1, 2, 3]));
    h.state_mut().snapshot = s;
    h.step();
    h.step();
    assert!(has(&h, "sc-preview"));
    assert!(text(&h, "sc-status").contains("Capture successful"));
    assert_eq!(text(&h, "sc-size"), "800 × 1500");
    assert!(!disabled(&h, "sc-upload"));
    click(&mut h, "sc-upload");
    click(&mut h, "sc-copy");
    assert_eq!(h.state().actions, vec![ScrollAction::Upload, ScrollAction::Copy]);
}

/// Covers: [F-SCR-06] each status has its own text
#[test]
fn each_status_has_its_own_text() {
    let mut h = window(snapshot());
    // Visit each `(message, expected) in [`
    for (message, expected) in [
        (ScrollingMessage::Cancelled, "Window selection cancelled"),
        (ScrollingMessage::Partial, "Capture partially successful"),
        (ScrollingMessage::Failed, "Capture failed"),
    ] {
        let mut s = snapshot();
        s.message = message;
        h.state_mut().snapshot = s;
        h.step();
        h.step();
        assert!(text(&h, "sc-status").contains(expected));
    }
}

/// Covers: [F-SCR-03] [F-SCR-06] the options overlay edits a draft, Cancel drops it and OK saves it; the amount label follows the method
#[test]
fn the_options_overlay_cancel_drops_the_draft_and_ok_saves_it() {
    let mut h = window(snapshot());
    click(&mut h, "sc-options");
    assert!(has(&h, "sc-options-dialog"));
    assert!(has(&h, "sc-start-delay"));
    click(&mut h, "sc-options-cancel");
    assert!(!has(&h, "sc-options-dialog"));
    assert!(h.state().actions.is_empty());
    // A second draft: another method, the label follows, OK saves
    click(&mut h, "sc-options");
    click(&mut h, "sc-method");
    click(&mut h, "sc-method-opt-2");
    assert_eq!(text(&h, "sc-amount-label"), "Page down presses:");
    click(&mut h, "sc-auto-top");
    click(&mut h, "sc-options-ok");
    assert!(!has(&h, "sc-options-dialog"));
    // One arm per case of `let saved = h.state().actions.iter().find_map(|a| `
    let saved = h.state().actions.iter().find_map(|a| match a {
        ScrollAction::SaveOptions(o) => Some(*o),
        ScrollAction::StartStop | ScrollAction::Upload | ScrollAction::Copy | ScrollAction::Help => None,
    });
    let saved = saved.unwrap();
    assert_eq!(saved.scroll_method, ScrollMethod::PageDown);
    assert!(saved.auto_scroll_top);
}

/// Covers: [F-SCR-06] Help opens the scrolling screenshot docs
#[test]
fn help_opens_the_scrolling_screenshot_docs() {
    let mut h = window(snapshot());
    assert_eq!(text(&h, "sc-help"), "Scrolling screenshot help");
    click(&mut h, "sc-help");
    assert_eq!(h.state().actions, vec![ScrollAction::Help]);
}

/// Covers: [F-SCR-04] the border window exists exactly while the loop shows a border.
#[test]
fn the_border_window_follows_the_hub_border() {
    use sx_feature_scrolling::ui::window::ScrollBorderWindow;
    use sx_shell::windows::WindowContent;
    let hub = hub_for_border();
    let window = ScrollBorderWindow::new(std::sync::Arc::clone(&hub));
    let view = sx_kernel::ReadView::default();
    // No border yet: closed
    assert_eq!(window.wants_open(&view), Some(false));
    hub.set_border(Some((10, 20, 300, 400)));
    // A border shows: open
    assert_eq!(window.wants_open(&view), Some(true));
    hub.set_border(None);
    // Hidden again: closed
    assert_eq!(window.wants_open(&view), Some(false));
}

/// A hub whose backend does nothing.
fn hub_for_border() -> Arc<sx_feature_scrolling::hub::ScrollingHub> {
    struct Null;
    impl sx_feature_scrolling::hub::ScrollingBackend for Null {
        fn start_stop(&self) {}
        fn upload(&self) {}
        fn copy(&self) {}
        fn save_options(&self, _o: ScrollingOptions) {}
        fn open_url(&self, _u: &str) {}
    }
    sx_feature_scrolling::hub::ScrollingHub::new(Arc::new(Null), ScrollingOptions::default())
}
