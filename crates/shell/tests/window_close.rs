//! The close button of a window (the X of its title bar): a window that is open because the user asked for it closes, a window
//! that stays open while the store says so is left to its own content.
//!
//! Spec: "Except the main window, which closes with its X button, no other window closes with it" (owner report). The pretend
//! eframe of `window_background.rs` runs each viewport as a root ui; here it also reports the OS close request of the windows
//! in `CLOSING`, which is what eframe puts in the viewport's input when the X is pressed.
//!
//! Covers: [F-APP-01]

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod support;

use eframe::egui::{
    Context, Pos2, RawInput, Rect, Ui, Vec2, ViewportEvent, ViewportId, ViewportIdMap, ViewportInfo,
};
use std::cell::RefCell;
use std::collections::HashSet;
use support::shell_with;
use sx_kernel::ReadView;
use sx_kernel::scheduler::FakeClock;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_shell::{Shell, ViewportKind};

thread_local! {
    /// The windows whose close button is pressed in the frame that runs now.
    static CLOSING: RefCell<HashSet<ViewportId>> = RefCell::new(HashSet::new());
}

/// A window the user opened: the store has no wish for it, so only the user's own requests open and close it.
struct UserWindow;

impl WindowContent for UserWindow {
    fn show(&mut self, ui: &mut Ui, _cx: &mut WindowCx<'_>) {
        ui.label("user window");
    }
}

/// A window the store keeps open: its wish is always "open", so the shell must not close it behind the store's back.
struct StoreWindow;

impl WindowContent for StoreWindow {
    fn show(&mut self, ui: &mut Ui, _cx: &mut WindowCx<'_>) {
        ui.label("store window");
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(true)
    }
}

/// A desktop context whose pretend eframe runs an immediate viewport as an OS window and reports a pressed close button.
fn desktop_context() -> Context {
    let ctx = Context::default();
    ctx.set_embed_viewports(false);
    Context::set_immediate_viewport_renderer(move |ctx, viewport| {
        let (mut content, id) = (viewport.viewport_ui_cb, viewport.ids.this);
        let mut viewports = ViewportIdMap::default();
        // The close button was pressed: eframe lists the event in the window's info
        let events = if CLOSING.with(|c| c.borrow().contains(&id)) {
            vec![ViewportEvent::Close]
        } else {
            Vec::new()
        };
        viewports.insert(
            id,
            ViewportInfo {
                native_pixels_per_point: Some(1.0),
                events,
                ..ViewportInfo::default()
            },
        );
        let input = RawInput {
            viewport_id: id,
            viewports,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
            ..RawInput::default()
        };
        ctx.run_ui(input, |ui| content(ui)).drop_without_applying_deltas();
    });
    ctx
}

/// One frame of `shell` in the root window; `created` lists the windows eframe has made by now.
fn frame(ctx: &Context, shell: &mut Shell, created: &[ViewportId]) {
    // eframe lists every window it knows; the root first, then the ones it made (their scale is set)
    let mut viewports = ViewportIdMap::default();
    viewports.insert(ViewportId::ROOT, ViewportInfo::default());
    // One entry per window that exists
    for window in created {
        viewports.insert(
            *window,
            ViewportInfo {
                native_pixels_per_point: Some(1.0),
                ..ViewportInfo::default()
            },
        );
    }
    let input = RawInput {
        viewport_id: ViewportId::ROOT,
        viewports,
        ..RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| shell.ui_frame(ui));
    output.textures_delta.clear();
}

/// A shell with `content` registered for `kind`, opened and drawn once; returns the context and the window's id.
fn opened(kind: ViewportKind, content: Box<dyn WindowContent>) -> (Context, Shell, ViewportId) {
    CLOSING.with(|c| c.borrow_mut().clear());
    let ctx = desktop_context();
    let mut shell = shell_with(&ctx, &FakeClock::new());
    shell
        .windows_mut()
        .register(kind, content)
        .expect("first registration of the kind");
    shell.push_intent(Intent::OpenViewport(kind));
    let window = ViewportId::from_hash_of(kind.id());
    // 1. The shell declares the window hidden, 2. eframe made it and the content is drawn
    frame(&ctx, &mut shell, &[]);
    frame(&ctx, &mut shell, &[window]);
    assert!(shell.viewports().is_open(kind), "{} is open", kind.id());
    (ctx, shell, window)
}

/// Presses the close button of `window` for one frame, then lets the shell run `after` more frames.
fn press_close(ctx: &Context, shell: &mut Shell, window: ViewportId, after: usize) {
    CLOSING.with(|c| c.borrow_mut().insert(window));
    frame(ctx, shell, &[window]);
    CLOSING.with(|c| c.borrow_mut().clear());
    // The intent the draw queued is applied by the next logic phase; more frames show it does not come back
    for _ in 0..after {
        frame(ctx, shell, &[window]);
    }
}

/// Covers: [F-APP-01] the X button closes a window the user opened, and the window does not come back by itself.
#[test]
fn the_close_button_closes_a_window_the_user_opened() {
    // One kind of each class of the table: a normal window and a tool window
    for kind in [ViewportKind::About, ViewportKind::Tools, ViewportKind::DebugLog] {
        let (ctx, mut shell, window) = opened(kind, Box::new(UserWindow));
        press_close(&ctx, &mut shell, window, 3);
        assert!(
            !shell.viewports().is_open(kind),
            "{}: still open after the X button",
            kind.id()
        );
    }
}

/// Covers: [F-APP-01] a window the store keeps open stays open when the shell sees the X: its content answers the request,
/// as the shell would otherwise open it again at the next frame.
#[test]
fn the_shell_leaves_a_window_the_store_keeps_open_to_its_content() {
    let (ctx, mut shell, window) = opened(ViewportKind::BackupDialog, Box::new(StoreWindow));
    press_close(&ctx, &mut shell, window, 3);
    assert!(shell.viewports().is_open(ViewportKind::BackupDialog));
}
