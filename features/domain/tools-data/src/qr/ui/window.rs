//! The shell's window content of the QR code tool (S-TOOL-11): it reads the hub through its state, draws, and closes
//! through an intent.

use super::model::QrState;
use super::render::{Draw, show_qr};
use crate::data_tools::DataTools;
use crate::data_tools::ui::kit::Look;
use crate::data_tools::ui::{push_run, push_uploads};
use egui::{Ui, ViewportBuilder, ViewportCommand};
use serde_json::json;
use sx_contracts::origin::Origin;
use sx_kernel::i18n::I18n;
use sx_kernel::{ReadView, Request};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::Theme;

/// One frame of the QR window: takes over the request, draws and applies what the user asked for. Shared by the
/// window and the tests.
pub fn run_frame(ui: &mut Ui, state: &mut QrState, theme: &Theme, i18n: &I18n) {
    state.sync();
    state.poll();
    let texture = state.texture(ui.ctx()).cloned();
    let view = state.view(i18n);
    let draw = Draw {
        look: Look { theme, i18n },
        view: &view,
        texture: texture.as_ref(),
    };
    // Each asked action is applied in order
    for action in show_qr(ui, &draw) {
        state.apply(action);
    }
    // An open region overlay keeps the window polling for its answer
    if state.is_scanning() {
        ui.ctx().request_repaint_after(SCAN_POLL);
    }
}

/// How often a window that waits for the region overlay looks for its answer.
const SCAN_POLL: std::time::Duration = std::time::Duration::from_millis(50);

/// The QR code window.
pub struct QrWindow {
    tools: DataTools,
    state: QrState,
}

impl QrWindow {
    /// A window over `tools`.
    pub fn new(tools: DataTools) -> Self {
        Self {
            state: QrState::new(tools.clone()),
            tools,
        }
    }
}

impl WindowContent for QrWindow {
    /// The code's texture goes; the next frame uploads it again.
    fn on_release(&mut self, _ctx: &egui::Context) {
        self.state.release();
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("qr-title"));
        // The OS close button closes the window
        if ctx.input(|i| i.viewport().close_requested()) {
            push_run(
                &ctx,
                cx,
                Request::new("tools.qr.close", Origin::Ui).params(json!({})),
            );
            // A closing window draws nothing more
            return;
        }
        run_frame(ui, &mut self.state, cx.theme, cx.i18n);
        // Whatever the actions queued for upload starts as a task
        push_uploads(&ctx, cx, self.tools.hub().take_uploads());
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
