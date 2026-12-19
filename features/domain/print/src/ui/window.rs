//! The shell's window contents of the print windows. Shared by the windows and the tests through the `run_*_frame`
//! functions.

use super::options_model::{Followup, OptionsState};
use super::options_render::{Draw as OptionsDraw, show_options};
use super::preview_model::PreviewState;
use super::preview_render::{Draw as PreviewDraw, show_preview};
use super::widgets::Look;
use crate::hub::PrintUiHost;
use egui::{TextureHandle, Ui, ViewportCommand};
use sx_kernel::ReadView;
use sx_kernel::i18n::I18n;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::Theme;

/// One frame of the options window: draws and applies what the user asked.
pub fn run_options_frame(ui: &mut Ui, state: &mut OptionsState, theme: &Theme, i18n: &I18n) -> Followup {
    // Nothing to edit until the session exists
    let Some(view) = state.view(i18n) else {
        return Followup::Stay;
    };
    let draw = OptionsDraw {
        look: Look { theme, i18n },
        view: &view,
    };
    let mut followup = Followup::Stay;
    // Each asked action is applied in order
    for action in show_options(ui, &draw) {
        let next = state.apply(action);
        // Only a close replaces the default
        if next != Followup::Stay {
            followup = next;
        }
    }
    followup
}

/// One frame of the preview window; `true` when it closed.
pub fn run_preview_frame(
    ui: &mut Ui,
    state: &mut PreviewState,
    theme: &Theme,
    i18n: &I18n,
    texture: Option<&TextureHandle>,
) -> bool {
    let view = state.view();
    let draw = PreviewDraw {
        look: Look { theme, i18n },
        view: &view,
        texture,
    };
    let mut closed = false;
    // Each asked action is applied in order
    for action in show_preview(ui, &draw) {
        closed |= state.apply(action);
    }
    closed
}

/// The print options window (S-COM-07).
pub struct PrintOptionsWindow {
    host: PrintUiHost,
    state: OptionsState,
}

impl PrintOptionsWindow {
    /// A window over `host`.
    pub fn new(host: PrintUiHost) -> Self {
        Self {
            state: OptionsState::new(host.clone()),
            host,
        }
    }
}

impl PrintOptionsWindow {
    /// Ends the session.
    fn finish(&mut self) {
        self.state.close();
    }
}

impl WindowContent for PrintOptionsWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("print-options-title"));
        // The OS close button ends the session
        if ctx.input(|i| i.viewport().close_requested()) {
            return self.finish();
        }
        run_options_frame(ui, &mut self.state, cx.theme, cx.i18n);
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.host.hub.options_open() && self.host.service.session().is_some())
    }
}

/// The print preview window (S-COM-07a).
pub struct PrintPreviewWindow {
    host: PrintUiHost,
    state: PreviewState,
    shown: Option<(usize, TextureHandle)>,
}

impl PrintPreviewWindow {
    /// A window over `host`.
    pub fn new(host: PrintUiHost) -> Self {
        Self {
            state: PreviewState::new(host.clone()),
            host,
            shown: None,
        }
    }

    /// The texture of the previewed picture, decoded once per picture.
    fn texture(&mut self, ctx: &egui::Context) -> Option<&TextureHandle> {
        let png = self.host.service.preview()?.png;
        // A new picture is decoded again; the same one keeps its texture
        if self.shown.as_ref().map(|(n, _)| *n) != Some(png.len()) {
            self.shown = Some(Self::decode(ctx, &png)?);
        }
        self.shown.as_ref().map(|(_, t)| t)
    }

    /// Decodes a PNG into an upload-ready texture, keyed by its length.
    fn decode(ctx: &egui::Context, png: &[u8]) -> Option<(usize, TextureHandle)> {
        let image = sx_codecs::decode_image(png, true).ok()?;
        let size = [image.width() as usize, image.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, image.data());
        Some((
            png.len(),
            ctx.load_texture("print-preview", color, egui::TextureOptions::LINEAR),
        ))
    }

    /// Closes only the preview.
    fn finish(&mut self) {
        self.state.apply(super::preview_model::PreviewAction::Close);
    }
}

impl WindowContent for PrintPreviewWindow {
    /// The preview texture goes; `texture` decodes the service's picture again.
    fn on_release(&mut self, _ctx: &egui::Context) {
        self.shown = None;
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("print-preview-title"));
        // The OS close button closes only the preview
        if ctx.input(|i| i.viewport().close_requested()) {
            return self.finish();
        }
        let texture = self.texture(&ctx).cloned();
        run_preview_frame(ui, &mut self.state, cx.theme, cx.i18n, texture.as_ref());
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.host.hub.preview_open() && self.host.service.session().is_some())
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
