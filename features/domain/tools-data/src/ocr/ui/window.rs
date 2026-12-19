//! The shell's window contents of OCR (S-TOOL-10) and its language pack manager (S-NEW-09): they read the hub through
//! their state, draw, and close through intents.

use super::model::{Followup, OcrWindowState};
use super::packs_model::PacksState;
use super::packs_render::{PacksDraw, show_packs};
use super::render::{Draw, show_ocr};
use crate::ocr::host::OcrHost;
use egui::{ColorImage, Context, TextureHandle, TextureOptions, Ui, ViewportBuilder, ViewportCommand};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_kernel::i18n::I18n;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::Theme;

/// Queues a command for the shell and asks for a frame, which is where the shell runs its intents.
fn push_run(ctx: &Context, cx: &mut WindowCx<'_>, request: Request) {
    cx.intents.push(Intent::Run(request));
    sx_ui_kit::repaint::for_intent(ctx);
}

/// How often a busy window looks for a finished background job.
const BUSY_POLL: Duration = Duration::from_millis(50);

/// One frame of the OCR window: takes over the session, polls the recognition, draws and applies what the user
/// asked for. Shared by the window and the tests.
pub fn run_frame(
    ui: &mut Ui,
    state: &mut OcrWindowState,
    theme: &Theme,
    i18n: &I18n,
    texture: Option<&TextureHandle>,
) -> Followup {
    state.sync();
    state.poll();
    // Regaining focus reads the installed languages again (the pack manager may have changed them)
    let regained = ui.input(|i| {
        i.events
            .iter()
            .any(|e| matches!(e, egui::Event::WindowFocused(true)))
    });
    // The window got focus back: packs may have changed meanwhile
    if regained {
        state.refresh_languages();
    }
    let view = state.view();
    let draw = Draw {
        theme,
        i18n,
        view: &view,
        texture,
    };
    let actions = show_ocr(ui, &draw, &mut state.text);
    let mut followup = Followup::Stay;
    // The last non-trivial follow-up of the frame wins
    for action in actions {
        let next = state.apply(action);
        // The last action that asks for more than staying decides the follow-up
        if next != Followup::Stay {
            followup = next;
        }
    }
    // A running recognition or an open region overlay keeps the window polling
    if state.needs_polling() {
        ui.ctx().request_repaint_after(BUSY_POLL);
    }
    followup
}

/// The picture on screen as a texture.
struct Shown {
    png: Arc<Vec<u8>>,
    texture: TextureHandle,
}

/// The OCR window (S-TOOL-10).
pub struct OcrWindow {
    state: OcrWindowState,
    shown: Option<Shown>,
}

impl OcrWindow {
    /// A window over `host`.
    pub fn new(host: OcrHost) -> Self {
        Self {
            state: OcrWindowState::new(host),
            shown: None,
        }
    }

    /// Keeps the texture in step with the picture of the state.
    fn sync_texture(&mut self, ctx: &Context) {
        let current = self.state.picture().cloned();
        // The same picture is already uploaded
        if let (Some(shown), Some(png)) = (self.shown.as_ref(), current.as_ref())
            && Arc::ptr_eq(&shown.png, png)
        {
            // The texture already shows this picture
            return;
        }
        self.shown = current.and_then(|png| {
            let image = sx_codecs::decode_image(&png, true).ok()?;
            let size = [image.width() as usize, image.height() as usize];
            let color = ColorImage::from_rgba_unmultiplied(size, image.data());
            let texture = ctx.load_texture("ocr-picture", color, TextureOptions::LINEAR);
            Some(Shown { png, texture })
        });
    }

    /// The close intent with the text of the result box.
    fn close(&self, ctx: &Context, cx: &mut WindowCx<'_>) {
        let request = Request::new("ocr.close", Origin::Ui).params(json!({ "text": self.state.text }));
        push_run(ctx, cx, request);
    }
}

impl WindowContent for OcrWindow {
    /// The picture's texture goes; `sync_texture` decodes the state's PNG again.
    fn on_release(&mut self, _ctx: &Context) {
        self.shown = None;
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("ocr-title"));
        // The OS close button saves the text and closes
        if ctx.input(|i| i.viewport().close_requested()) {
            return self.close(&ctx, cx);
        }
        self.state.sync();
        self.sync_texture(&ctx);
        let texture = self.shown.as_ref().map(|s| &s.texture);
        let followup = run_frame(ui, &mut self.state, cx.theme, cx.i18n, texture);
        // The follow-up closes the window or opens the manager
        match followup {
            Followup::Stay => {}
            Followup::Close => self.close(&ctx, cx),
            Followup::OpenPacks => push_run(
                &ctx,
                cx,
                Request::new("ocr.packs.open", Origin::Ui).params(json!({})),
            ),
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.has_session())
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        builder
    }
}

/// One frame of the pack manager.
pub fn run_packs_frame(ui: &mut Ui, state: &mut PacksState, theme: &Theme, i18n: &I18n) {
    state.poll();
    let view = state.view();
    let draw = PacksDraw {
        theme,
        i18n,
        view: &view,
    };
    // Each asked action is applied in order
    for action in show_packs(ui, &draw) {
        state.apply(action);
    }
    // A running download keeps the window polling
    if state.is_busy() {
        ui.ctx().request_repaint_after(BUSY_POLL);
    }
}

/// The language pack manager window (S-NEW-09).
pub struct OcrPacksWindow {
    host: OcrHost,
    state: PacksState,
}

impl OcrPacksWindow {
    /// A window over `host`.
    pub fn new(host: OcrHost) -> Self {
        Self {
            state: PacksState::new(host.clone()),
            host,
        }
    }
}

impl WindowContent for OcrPacksWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("ocr-packs-title"));
        // The OS close button closes the manager
        if ctx.input(|i| i.viewport().close_requested()) {
            push_run(
                &ctx,
                cx,
                Request::new("ocr.packs.close", Origin::Ui).params(json!({})),
            );
            // A closing manager draws nothing more
            return;
        }
        self.state.sync(true);
        run_packs_frame(ui, &mut self.state, cx.theme, cx.i18n);
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.host.hub().packs_open())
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
