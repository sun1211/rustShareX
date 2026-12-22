//! `show_immediate` never asks eframe to create an OS window inside a pass (egui 0.37 / eframe 0.37, capture from the tray).
//!
//! eframe creates the window of an immediate viewport only while its winit event loop is entered, which a hidden main
//! window's pass is not; the call then ends without running the content and egui panics ("the user callback was never
//! called", `context.rs:4714`). The renderer below stands in for eframe: it runs the content of an immediate viewport,
//! and the test passes eframe's own input (`RawInput::viewports`) the way eframe builds it: a window shows up there, with
//! `native_pixels_per_point` set, only once eframe has created it. The tests FAIL when `show_immediate` draws a window that
//! eframe has not created.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{
    Context, OrderedViewportIdMap, RawInput, ViewportBuilder, ViewportCommand, ViewportId, ViewportIdMap,
    ViewportInfo, ViewportOutput,
};
use std::cell::Cell;
use std::rc::Rc;
use sx_ui_kit::viewport::{create_hidden, show_immediate};

/// What the pretend eframe saw and what the content did.
struct Run {
    /// The context, with the pretend renderer installed.
    ctx: Context,
    /// How many times the renderer was asked to draw an immediate viewport.
    rendered: Rc<Cell<u32>>,
    /// How many times the content closure ran.
    drawn: Rc<Cell<u32>>,
}

impl Run {
    /// A desktop context (`embed_viewports` off, as eframe sets it) whose renderer runs the content like eframe does.
    fn new() -> Self {
        let ctx = Context::default();
        ctx.set_embed_viewports(false);
        let rendered = Rc::new(Cell::new(0));
        let counter = Rc::clone(&rendered);
        // The pretend eframe: one pass of the viewport, which runs the content
        Context::set_immediate_viewport_renderer(move |ctx, viewport| {
            counter.set(counter.get() + 1);
            let (mut content, id) = (viewport.viewport_ui_cb, viewport.ids.this);
            // The window exists (eframe only gets here with one), and egui looks its state up in the input
            let mut viewports = ViewportIdMap::default();
            viewports.insert(id, created_info());
            let input = RawInput {
                viewport_id: id,
                viewports,
                ..RawInput::default()
            };
            ctx.run_ui(input, |ui| content(ui)).drop_without_applying_deltas();
        });
        Self {
            ctx,
            rendered,
            drawn: Rc::new(Cell::new(0)),
        }
    }

    /// One pass of the root window in which `id` is shown; `created` lists the windows eframe already created. Returns
    /// what egui reports to eframe for every viewport.
    fn pass(&self, id: ViewportId, created: &[ViewportId]) -> OrderedViewportIdMap<ViewportOutput> {
        // eframe lists every window it knows; one it created has its scale set (`update_viewport_info` at creation)
        let mut viewports: ViewportIdMap<ViewportInfo> = ViewportIdMap::default();
        viewports.insert(ViewportId::ROOT, ViewportInfo::default());
        // The windows that exist
        for window in created {
            viewports.insert(*window, created_info());
        }
        let input = RawInput {
            viewport_id: ViewportId::ROOT,
            viewports,
            ..RawInput::default()
        };
        let drawn = Rc::clone(&self.drawn);
        let mut output = self.ctx.run_ui(input, |_ui| {
            let drawn = Rc::clone(&drawn);
            show_immediate(&self.ctx, id, ViewportBuilder::default(), move |_ui, _class| {
                drawn.set(drawn.get() + 1);
            });
        });
        // The textures are not painted here
        output.textures_delta.clear();
        output.viewport_output
    }
}

impl Run {
    /// Like `pass`, but the window is only kept made: its content is not known yet.
    fn pass_hidden(&self, id: ViewportId, created: &[ViewportId]) -> OrderedViewportIdMap<ViewportOutput> {
        let mut viewports: ViewportIdMap<ViewportInfo> = ViewportIdMap::default();
        viewports.insert(ViewportId::ROOT, ViewportInfo::default());
        // The windows that exist
        for window in created {
            viewports.insert(*window, created_info());
        }
        let input = RawInput {
            viewport_id: ViewportId::ROOT,
            viewports,
            ..RawInput::default()
        };
        let mut output = self.ctx.run_ui(input, |_ui| {
            create_hidden(&self.ctx, id, ViewportBuilder::default());
        });
        // The textures are not painted here
        output.textures_delta.clear();
        output.viewport_output
    }
}

/// What eframe knows of a window it created: the scale is set when the window is made.
fn created_info() -> ViewportInfo {
    ViewportInfo {
        native_pixels_per_point: Some(1.0),
        ..ViewportInfo::default()
    }
}

/// The output of viewport `id` in `output`.
fn output_of(output: &OrderedViewportIdMap<ViewportOutput>, id: ViewportId) -> &ViewportOutput {
    output.get(&id).expect("the viewport is in the output")
}

/// Whether `output` carries `command` for viewport `id`.
fn has_command(
    output: &OrderedViewportIdMap<ViewportOutput>,
    id: ViewportId,
    command: &ViewportCommand,
) -> bool {
    output_of(output, id).commands.iter().any(|c| c == command)
}

/// Covers: [F-APP-01] [F-APP-20] a window eframe has not created is created hidden by a pass of its own, drawn and shown by
/// the next one, and never drawn without a window
#[test]
fn a_window_that_does_not_exist_is_created_hidden_and_drawn_by_the_next_pass() {
    let run = Run::new();
    let window = ViewportId::from_hash_of("after-capture");
    // 1. No window yet: nothing is drawn, the window is declared hidden and empty, and the hidden main window is asked to paint
    let first = run.pass(window, &[]);
    assert_eq!(
        run.rendered.get(),
        0,
        "an immediate viewport was asked for without a window"
    );
    assert_eq!(run.drawn.get(), 0);
    let declared = output_of(&first, window);
    assert!(
        declared.viewport_ui_cb.is_some(),
        "the window is declared as a deferred viewport"
    );
    assert_eq!(declared.builder.visible, Some(false));
    assert!(has_command(
        &first,
        ViewportId::ROOT,
        &ViewportCommand::RequestPaintWhileHidden
    ));
    // 2. eframe created the window: the content is drawn, and the hidden window is shown once
    let second = run.pass(window, &[window]);
    assert_eq!((run.rendered.get(), run.drawn.get()), (1, 1));
    assert!(
        output_of(&second, window).viewport_ui_cb.is_none(),
        "now it is an immediate viewport"
    );
    assert!(has_command(&second, window, &ViewportCommand::Visible(true)));
    // 3. Later passes only draw
    let third = run.pass(window, &[window]);
    assert_eq!((run.rendered.get(), run.drawn.get()), (2, 2));
    assert!(!has_command(&third, window, &ViewportCommand::Visible(true)));
}

/// Covers: [F-APP-01] an embedded viewport (no OS window) is drawn at once, with nothing declared or shown
#[test]
fn an_embedded_viewport_is_drawn_at_once() {
    let run = Run::new();
    // egui's default: viewports are embedded as windows inside the root
    run.ctx.set_embed_viewports(true);
    let window = ViewportId::from_hash_of("dialog");
    let output = run.pass(window, &[]);
    assert_eq!(run.drawn.get(), 1);
    assert!(!has_command(
        &output,
        ViewportId::ROOT,
        &ViewportCommand::RequestPaintWhileHidden
    ));
}

/// Covers: [F7-02] a window made before its content is known is declared hidden and empty in every pass it is wanted, asks
/// for the creating pass once, never draws, and the first content pass after it draws and shows it
#[test]
fn a_window_made_before_its_content_is_kept_hidden_until_the_content_pass_shows_it() {
    let run = Run::new();
    let window = ViewportId::from_hash_of("overlay");
    // 1. No window yet: declared hidden and empty, and the hidden main window is asked to paint once
    let first = run.pass_hidden(window, &[]);
    assert_eq!(output_of(&first, window).builder.visible, Some(false));
    assert!(has_command(
        &first,
        ViewportId::ROOT,
        &ViewportCommand::RequestPaintWhileHidden
    ));
    // 2. eframe made the window; the content is still unknown: declared again (so it is not closed), no new paint request,
    // nothing drawn and nothing shown
    let second = run.pass_hidden(window, &[window]);
    let again = output_of(&second, window);
    assert_eq!(again.builder.visible, Some(false));
    assert!(
        again.viewport_ui_cb.is_some(),
        "still declared, so egui keeps the window"
    );
    assert!(!has_command(
        &second,
        ViewportId::ROOT,
        &ViewportCommand::RequestPaintWhileHidden
    ));
    assert_eq!((run.rendered.get(), run.drawn.get()), (0, 0));
    assert!(!has_command(&second, window, &ViewportCommand::Visible(true)));
    // 3. The content arrives: drawn at once, and the window is shown
    let third = run.pass(window, &[window]);
    assert_eq!((run.rendered.get(), run.drawn.get()), (1, 1));
    assert!(has_command(&third, window, &ViewportCommand::Visible(true)));
}
