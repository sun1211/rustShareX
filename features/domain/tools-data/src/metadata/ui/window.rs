//! The shell's window content of the metadata viewer (S-TOOL-12).

use super::model::MetadataState;
use super::render::show_metadata;
use crate::data_tools::DataTools;
use crate::data_tools::ui::kit::Look;
use crate::data_tools::ui::push_run;
use egui::{Ui, ViewportBuilder, ViewportCommand};
use serde_json::json;
use sx_contracts::origin::Origin;
use sx_kernel::i18n::I18n;
use sx_kernel::{ReadView, Request};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::Theme;

/// One frame of the metadata window: takes over the request, reads what was queued, draws and applies what the user
/// asked for. Shared by the window and the tests.
pub fn run_frame(ui: &mut Ui, state: &mut MetadataState, theme: &Theme, i18n: &I18n) {
    state.sync();
    // A read queued by the last frame runs now, after its "Reading" text was drawn
    state.step();
    // A file dropped on the window is read on the next frame
    let dropped = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
    // Only the case that applies is handled
    if let Some(path) = dropped {
        state.drop_file(&path.to_string_lossy());
    }
    let view = state.view(i18n);
    // A queued read needs one more frame without input
    if state.is_pending() {
        sx_ui_kit::repaint::for_change(ui.ctx());
    }
    // Every item is handled in turn
    for action in show_metadata(ui, Look { theme, i18n }, &view) {
        state.apply(action);
    }
}

/// The metadata viewer window.
pub struct MetadataWindow {
    state: MetadataState,
}

impl MetadataWindow {
    /// A window over `tools`.
    pub fn new(tools: DataTools) -> Self {
        Self {
            state: MetadataState::new(tools),
        }
    }
}

impl WindowContent for MetadataWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("metadata-title"));
        // The OS close button closes the window
        if ctx.input(|i| i.viewport().close_requested()) {
            push_run(
                &ctx,
                cx,
                Request::new("tools.metadata.close", Origin::Ui).params(json!({})),
            );
            // A closed window draws nothing more
            return;
        }
        run_frame(ui, &mut self.state, cx.theme, cx.i18n);
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.is_open())
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        builder
    }
}

/// Sends the window title only when the OS window does not show it yet: every viewport command asks egui for another
/// frame, so a title sent on every frame would keep the window from ever going idle.
fn send_title(ctx: &egui::Context, title: String) {
    // The title the OS window had when this pass began (also right after a window was reopened)
    let shown = ctx.input(|i| i.viewport().title.clone());
    // A window that already shows the title needs no command
    if shown.as_deref() == Some(title.as_str()) {
        return;
    }
    ctx.send_viewport_cmd(ViewportCommand::Title(title));
}
