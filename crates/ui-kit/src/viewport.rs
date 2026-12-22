//! Opening a native window while the main window is hidden (convention §8; egui 0.37 and eframe 0.37).
//!
//! Original: none (WinForms forms are created on the UI thread whether or not the main form is shown). Ported from:
//! none; the `$TS` Electron main process creates a `BrowserWindow` at any time.
//!
//! Why this exists: eframe creates the OS window of an *immediate* viewport inside `render_immediate_viewport`, and only
//! while the winit event loop is entered (`with_current_event_loop`, `eframe-0.37.0/src/native/wgpu_integration.rs:1235`).
//! When there is no window and no entered loop, that call returns at `:1246` without running the content, and egui
//! panics with "egui backend is implemented incorrectly - the user callback was never called"
//! (`egui-0.37.0/src/context.rs:4714`). A hidden root window is painted by `check_redraw_requests`
//! (`eframe-0.37.0/src/native/run.rs:249`), which `new_events` (`run.rs:401-406`) calls outside the entered loop; a
//! visible root window is painted from `RedrawRequested` (`run.rs:418-423`), inside it. A *deferred* viewport has no
//! such limit: its window is created by `initialized_all_windows(event_loop)` at the start of the next pass
//! (`wgpu_integration.rs:158` and `:450`), with the event loop passed in. So a window that does not exist yet is first
//! created as an empty, hidden, deferred viewport, and drawn as an immediate one from the next pass on.

use egui::{Context, Id, Ui, ViewportBuilder, ViewportClass, ViewportCommand, ViewportId};
use std::collections::HashSet;

/// Where egui's temporary memory keeps the windows that were created hidden and are not shown yet.
const CREATED_HIDDEN: &str = "sx-ui-kit-viewport-created-hidden";

/// Shows `id` as an immediate viewport the way `Context::show_viewport_immediate` does, but never asks eframe to create
/// the OS window inside a pass: when eframe has no window for `id` yet, this call creates it hidden (no content is
/// drawn) and the next pass draws it and shows it. Whether the main window is hidden is not asked: egui's own view of
/// it (`ViewportInfo::visible`) lags behind `Visible(false)` (measured: `Some(true)` for the whole run of a capture
/// from the tray), so a rule that depended on it would still panic now and then.
pub fn show_immediate(
    ctx: &Context,
    id: ViewportId,
    builder: ViewportBuilder,
    content: impl FnMut(&mut Ui, ViewportClass),
) {
    // A window eframe cannot create inside this pass is created by a pass of its own
    if is_creation_pass(ctx, id) {
        return render_creation_pass(ctx, id, builder);
    }
    render_content_pass(ctx, id, builder, content);
}

/// Keeps the OS window of `id` made, hidden and empty, in a pass in which its content is not known yet (F7-02: an overlay
/// window is made while the screen is still being grabbed). Call it in every such pass: a window that a pass does not declare
/// is closed. The first `show_immediate` after it draws the content and shows the window, as for a window made by its own pass.
pub fn create_hidden(ctx: &Context, id: ViewportId, builder: ViewportBuilder) {
    // No window yet: the creation pass makes it and asks for the pass that lets eframe create it
    if is_creation_pass(ctx, id) {
        return render_creation_pass(ctx, id, builder);
    }
    // The window exists: it is declared again, hidden and empty, so it stays; no further pass is asked for
    ctx.show_viewport_deferred(id, builder.with_visible(false), |_ui, _class| {});
}

/// Whether eframe would have to create the OS window of `id` in this pass.
fn is_creation_pass(ctx: &Context, id: ViewportId) -> bool {
    // An embedded viewport is a panel inside the root: there is no OS window to create
    !ctx.embed_viewports() && !has_native_window(ctx, id)
}

/// Whether eframe already holds an OS window for `id` (it fills `native_pixels_per_point` when it creates one).
fn has_native_window(ctx: &Context, id: ViewportId) -> bool {
    // `raw.viewports` lists every window eframe knows, as of the start of this pass
    ctx.input(|i| {
        i.raw
            .viewports
            .get(&id)
            .is_some_and(|info| info.native_pixels_per_point.is_some())
    })
}

/// Declares `id` as an empty deferred viewport, hidden: eframe creates its window at the start of the next pass.
fn render_creation_pass(ctx: &Context, id: ViewportId, builder: ViewportBuilder) {
    // 1. Hidden and with no content: the user sees nothing until the content is drawn by the next pass
    ctx.show_viewport_deferred(id, builder.with_visible(false), |_ui, _class| {});
    // 2. The next pass shows the window once its content is drawn
    remember_created_hidden(ctx, id);
    // 3. A hidden main window runs no ui pass by itself: ask for the one that draws the new window
    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
}

/// Draws the content of `id`; a window that was created hidden is shown right after its first content is drawn.
fn render_content_pass(
    ctx: &Context,
    id: ViewportId,
    builder: ViewportBuilder,
    content: impl FnMut(&mut Ui, ViewportClass),
) {
    // Taken before the draw, so the answer is for this pass only
    let created_hidden = take_created_hidden(ctx, id);
    ctx.show_viewport_immediate(id, builder, content);
    // The window exists and holds its first content: show it
    if created_hidden {
        render_reveal(ctx, id);
    }
}

/// Shows the hidden window of `id`.
fn render_reveal(ctx: &Context, id: ViewportId) {
    ctx.send_viewport_cmd_to(id, ViewportCommand::Visible(true));
}

/// Remembers that the window of `id` was created hidden.
fn remember_created_hidden(ctx: &Context, id: ViewportId) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<HashSet<ViewportId>>(Id::unique(CREATED_HIDDEN))
            .insert(id);
    });
}

/// Whether the window of `id` was created hidden and not shown yet; the answer is given once.
fn take_created_hidden(ctx: &Context, id: ViewportId) -> bool {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<HashSet<ViewportId>>(Id::unique(CREATED_HIDDEN))
            .remove(&id)
    })
}
