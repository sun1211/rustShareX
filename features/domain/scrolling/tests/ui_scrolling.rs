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
                // The window's content fills the whole window, as its margin-less central panel does
                let mut whole = ui.new_child(egui::UiBuilder::new().max_rect(ui.ctx().content_rect()));
                let actions =
                    render_window(&mut whole, &look, &view, options, texture.as_ref(), &mut s.state);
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

/// The rectangle of the widget with this id.
fn rect_of<S>(h: &Harness<'_, S>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// Covers: [UI-F-13-01] the help is an icon-only button: 28 px square, at the right edge of the toolbar after Options, named by its
/// tooltip text; no visible text "Scrolling screenshot help" and Options sits right of Upload and Copy, not beside them
/// (`$TS scrolling-capture-window.tsx:96-98`: `<span className="grow" />`, Options, ghost icon button)
#[test]
fn the_help_is_an_icon_button_at_the_right_end_of_the_toolbar() {
    let h = window(snapshot());
    let (help, options, copy) = (
        rect_of(&h, "sc-help"),
        rect_of(&h, "sc-options"),
        rect_of(&h, "sc-copy"),
    );
    // 1. An icon button: as wide as it is high, small size
    assert!(
        (help.width() - 28.0).abs() < 0.5 && (help.height() - 28.0).abs() < 0.5,
        "help {help:?}"
    );
    // 2. Only one thing carries the words: the button's name
    assert_eq!(h.query_all_by_label("Scrolling screenshot help").count(), 1);
    // 3. Options and help are at the right edge, away from Copy
    assert!(help.max.x > 520.0 - 20.0, "help ends at {}", help.max.x);
    assert!(options.max.x <= help.min.x, "options {options:?} help {help:?}");
    assert!(
        options.min.x > copy.max.x + 40.0,
        "options {options:?} copy {copy:?}"
    );
    // 4. The band is the 28 px buttons with 6 px above and below, its line included: 41 px, so the body starts at 41
    assert!(
        (help.min.y - 6.0).abs() < 0.5 && (help.max.y + 6.0 - 40.0).abs() < 0.5,
        "help {help:?}"
    );
    // 5. Every toolbar button is the small 28 px one
    for id in ["sc-capture", "sc-upload", "sc-copy", "sc-options"] {
        assert!((rect_of(&h, id).height() - 28.0).abs() < 0.5, "{id} height");
    }
}

/// Covers: [UI-F-13-02] the window ends in a 32 px status bar across its whole width (`StatusBar`: info glyph + "Ready"), and a
/// finished capture puts its size at the bar's right end
#[test]
fn the_status_bar_is_the_32_px_bar_at_the_bottom_and_the_size_is_at_its_right_end() {
    // 1. At rest: the bar is 32 px high, spans the window and ends at its bottom edge
    let mut s = snapshot();
    let ready = window(s.clone());
    let bar = rect_of(&ready, "sc-status");
    assert!((bar.height() - 32.0).abs() < 0.5, "bar {bar:?}");
    assert!(
        (bar.max.y - 620.0).abs() < 1.5 && bar.width() >= 519.0,
        "bar {bar:?}"
    );
    assert_eq!(text(&ready, "sc-status"), "Ready");
    // A finished capture: the size is on the right, inside the bar
    s.state = ScrollingState::Ready;
    s.message = ScrollingMessage::Successful;
    s.size = Some((800, 1500));
    s.preview = Some(Arc::new(vec![1]));
    let done = window(s);
    let (bar, size) = (rect_of(&done, "sc-status"), rect_of(&done, "sc-size"));
    assert_eq!(text(&done, "sc-size"), "800 × 1500");
    assert!(
        size.max.x > bar.max.x - 20.0 && size.min.y >= bar.min.y,
        "size {size:?} bar {bar:?}"
    );
}

/// Covers: [UI-F-13-03] the empty state is a centred block with a glyph above the title, and while a capture works "Capturing..."
/// stands under the title as well as in the status bar (`EmptyBlock icon="scan-line" title subtitle`)
#[test]
fn the_empty_state_is_a_centred_block_with_a_glyph() {
    // 1. At rest: the title is centred in the 520 px window and a 36 px glyph sits above it, under the toolbar (41 px high)
    let ready = window(snapshot());
    let title = ready
        .query_all_by_label("Select a scrollable window to begin")
        .find_map(|n| n.accesskit_node().bounding_box())
        .expect("the title is drawn");
    assert!(
        ((title.x0 + title.x1) / 2.0 - 260.0).abs() < 4.0,
        "title {title:?}"
    );
    assert!(
        title.y0 > 41.0 + 16.0 + 40.0,
        "no room for the glyph above the title: {title:?}"
    );
    // The kit block starts right under the 40 px band and its 1 px line: 32 of padding, the glyph and a gap of 8 (picture
    // `s-cap-03`: the glyph starts at y = 76)
    assert!(
        (title.y0 - (41.0 + 76.0)).abs() < 1.0,
        "the block is not under the toolbar: {title:?}"
    );
    // 2. At rest the status bar is the only place that says "Ready"; no hint under the title
    assert_eq!(ready.query_all_by_label("Capturing...").count(), 0);
    // 3. While capturing the block says so under the title, and so does the bar at the bottom
    let mut s = snapshot();
    s.state = ScrollingState::Capturing;
    s.message = ScrollingMessage::Capturing;
    let busy = window(s);
    let heights: Vec<f64> = busy
        .query_all_by_label("Capturing...")
        .filter_map(|n| n.accesskit_node().bounding_box())
        .map(|b| b.y0)
        .collect();
    assert!(
        heights.iter().any(|y| *y > title.y0 && *y < 400.0),
        "no hint under the title: {heights:?}"
    );
    assert!(
        heights.iter().any(|y| *y > 580.0),
        "no text in the bar: {heights:?}"
    );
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
