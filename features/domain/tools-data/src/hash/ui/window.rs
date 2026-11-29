//! The shell's window content of the hash checker (S-TOOL-20).

use super::model::HashState;
use super::render::show_hash;
use crate::data_tools::DataTools;
use crate::data_tools::ui::kit::Look;
use crate::data_tools::ui::push_run;
use egui::{Ui, ViewportBuilder, ViewportCommand};
use serde_json::json;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_kernel::i18n::I18n;
use sx_kernel::{ReadView, Request};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::Theme;

/// One frame of the hash window: takes over the request, draws and applies what the user asked for. Shared by the
/// window and the tests.
pub fn run_frame(ui: &mut Ui, state: &mut HashState, theme: &Theme, i18n: &I18n) {
    state.sync();
    // A file dropped on the window becomes the first file
    let dropped = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
    // Only the case that applies is handled
    if let Some(path) = dropped {
        state.drop_file(&path.to_string_lossy());
    }
    let view = state.view(i18n);
    // A running check keeps the window refreshing even without input
    if view.state.is_working {
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }
    // Every item is handled in turn
    for action in show_hash(ui, Look { theme, i18n }, &view) {
        state.apply(action);
    }
}

/// The hash checker window.
pub struct HashWindow {
    state: HashState,
}

impl HashWindow {
    /// A window over `tools`.
    pub fn new(tools: DataTools) -> Self {
        Self {
            state: HashState::new(tools),
        }
    }
}

impl WindowContent for HashWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        ctx.send_viewport_cmd(ViewportCommand::Title(cx.i18n.tr("hash-title")));
        // The OS close button closes the window
        if ctx.input(|i| i.viewport().close_requested()) {
            push_run(
                &ctx,
                cx,
                Request::new("tools.hash.close", Origin::Ui).params(json!({})),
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
