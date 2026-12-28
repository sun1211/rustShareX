//! The shell's window contents of the screen tools: they read the hub through their state, draw, and close through
//! intents. Shared by the windows and the tests through the `run_*_frame` functions.

use super::color_model::{ColorState, Followup as ColorFollowup};
use super::color_render::{Draw as ColorDraw, show_color};
use super::highlighter_model::{HighlighterAction, HighlighterWindowState, OverlayState};
use super::highlighter_render::{show_highlighter, show_overlay};
use super::ruler_model::{Followup as RulerFollowup, RulerAction, RulerState};
use super::ruler_render::{Draw as RulerDraw, show_ruler};
use super::screen_model::{Followup as ScreenFollowup, ScreenAction, ScreenState};
use super::screen_render::{Draw as ScreenDraw, show_screen};
use super::widgets::Look;
use crate::host::ScreenToolsHost;
use egui::{Context, TextureHandle, Ui, ViewportBuilder, ViewportCommand};
use serde_json::json;
use std::time::{Duration, Instant};
use sx_contracts::message::MessageArg;
use sx_contracts::origin::Origin;
use sx_kernel::i18n::I18n;
use sx_kernel::{ReadView, Request};
use sx_shell::escape::ask_before_escape;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::Theme;

/// How often a running pick is looked at.
const BUSY_POLL: Duration = Duration::from_millis(50);

/// Queues a command for the shell and asks for a frame, which is where the shell runs its intents.
pub(super) fn push_run(ctx: &Context, cx: &mut WindowCx<'_>, id: &str, params: serde_json::Value) {
    cx.intents
        .push(Intent::Run(Request::new(id, Origin::Ui).params(params)));
    sx_ui_kit::repaint::for_intent(ctx);
}

/// One frame of the colour picker: takes over the session, polls the eyedropper, draws and applies the actions.
pub fn run_color_frame(ui: &mut Ui, state: &mut ColorState, theme: &Theme, i18n: &I18n) -> ColorFollowup {
    state.sync();
    state.poll();
    let view = state.view();
    let draw = ColorDraw {
        look: Look { theme, i18n },
        view: &view,
    };
    let mut followup = ColorFollowup::Stay;
    // The last action that asks for more than staying decides the follow-up
    for action in show_color(ui, &draw) {
        let next = state.apply(action);
        // Only an answer or a close replaces the default
        if next != ColorFollowup::Stay {
            followup = next;
        }
    }
    // A running pick keeps the window polling
    if state.is_busy() {
        ui.ctx().request_repaint_after(BUSY_POLL);
    }
    followup
}

/// The colour picker window (S-COM-06).
pub struct ColorWindow {
    state: ColorState,
}

impl ColorWindow {
    /// A window over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            state: ColorState::new(host),
        }
    }
}

impl WindowContent for ColorWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("cp-title"));
        // The OS close button closes the window (a dialog answers Cancel)
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_screen.color.close", json!({}));
        }
        // OK answers with the colour, Cancel closes
        match run_color_frame(ui, &mut self.state, cx.theme, cx.i18n) {
            ColorFollowup::Stay => {}
            ColorFollowup::Close => push_run(&ctx, cx, "tools_screen.color.close", json!({})),
            ColorFollowup::Accept(c) => {
                push_run(
                    &ctx,
                    cx,
                    "tools_screen.color.accept",
                    json!({ "r": c.r, "g": c.g, "b": c.b, "a": c.a }),
                );
            }
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.has_session())
    }
}

/// One frame of the screen colour picker overlay: takes over the pick, draws and applies what the user did.
pub fn run_screen_frame(
    ui: &mut Ui,
    state: &mut ScreenState,
    texture: Option<&TextureHandle>,
    look: &Look<'_>,
) -> ScreenFollowup {
    // The overlay owns the whole window, margins included
    let size = ui.ctx().content_rect().size();
    state.sync((size.x, size.y));
    let preview = state.preview();
    let draw = ScreenDraw {
        preview: preview.as_ref(),
        texture,
    };
    let mut followup = ScreenFollowup::Stay;
    // Esc is asked about first
    let actions = show_screen(ui, &draw);
    let actions = ask_before_escape(ui.ctx(), look.theme, look.i18n, actions, ScreenAction::Cancel);
    // A close decides the follow-up
    for action in actions {
        let next = state.apply(action);
        // Only a close replaces the default
        if next != ScreenFollowup::Stay {
            followup = next;
        }
    }
    followup
}

/// The frozen screen as a texture, kept while the freeze stays the same.
#[derive(Default)]
struct Frozen {
    rgba: Option<std::sync::Arc<Vec<u8>>>,
    texture: Option<TextureHandle>,
}

impl Frozen {
    /// Keeps the texture in step with the state's picture.
    fn sync(&mut self, ctx: &Context, state: &ScreenState) {
        let current = state.frame();
        // Equal pictures share one allocation
        let same = match (&self.rgba, current) {
            (Some(a), Some(f)) => std::sync::Arc::ptr_eq(a, &f.rgba),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        // The same picture is already uploaded
        if same {
            return;
        }
        self.rgba = current.map(|f| f.rgba.clone());
        self.texture = current.map(|f| {
            let image =
                egui::ColorImage::from_rgba_unmultiplied([f.width as usize, f.height as usize], &f.rgba);
            ctx.load_texture("screen-picker-frame", image, egui::TextureOptions::NEAREST)
        });
    }
}

/// The screen colour picker overlay (S-CAP-02).
pub struct ScreenPickerWindow {
    state: ScreenState,
    frozen: Frozen,
    host: ScreenToolsHost,
}

impl ScreenPickerWindow {
    /// An overlay over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            state: ScreenState::new(host.picker().clone()),
            frozen: Frozen::default(),
            host,
        }
    }
}

impl WindowContent for ScreenPickerWindow {
    /// The frozen screen's texture goes; `sync` uploads the state's frame again.
    fn on_release(&mut self, _ctx: &Context) {
        self.frozen = Frozen::default();
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        // The OS close cancels the pick
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_screen.screen_picker.cancel", json!({}));
        }
        let size = ui.ctx().content_rect().size();
        self.state.sync((size.x, size.y));
        self.frozen.sync(&ctx, &self.state);
        // A finished pick closes the window by ending the pick
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // A finished or cancelled pick closes the window
        if run_screen_frame(ui, &mut self.state, self.frozen.texture.as_ref(), &look) == ScreenFollowup::Close
        {
            sx_ui_kit::repaint::for_change(&ctx);
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.is_active())
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        cover_display(builder, &self.host)
    }
}

/// One frame of the ruler: takes over the session, draws and applies what the user did.
pub fn run_ruler_frame(
    ui: &mut Ui,
    state: &mut RulerState,
    texture: Option<&TextureHandle>,
    look: &Look<'_>,
) -> RulerFollowup {
    // The window owns the whole display, margins included
    let size = ui.ctx().content_rect().size();
    state.sync((size.x, size.y));
    let now = Instant::now();
    let pill = state.pill(now, |percent| {
        look.i18n.tr_args(
            "ruler-tolerance",
            &[("percent", MessageArg::Int(i64::from(percent)))],
            None,
        )
    });
    let draw = RulerDraw {
        view: state.view(),
        texture,
        unit: 1.0 / state.scale(),
        pill: pill.as_deref(),
        pointer: state.pointer(),
    };
    // Esc is asked about first
    let actions = show_ruler(ui, &draw);
    let actions = ask_before_escape(ui.ctx(), look.theme, look.i18n, actions, RulerAction::Escape);
    let mut followup = RulerFollowup::Stay;
    // A close decides the follow-up
    for action in actions {
        let next = state.apply(action, now);
        // Only a close replaces the default
        if next != RulerFollowup::Stay {
            followup = next;
        }
    }
    // The pill hides by itself, so the window looks again when it is due
    if state.pill_pending(now) {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    followup
}

/// The ruler's frozen screen as a texture, kept while the freeze stays the same.
#[derive(Default)]
struct RulerFrozen {
    rgba: Option<std::sync::Arc<Vec<u8>>>,
    texture: Option<TextureHandle>,
}

impl RulerFrozen {
    /// Keeps the texture in step with the state's picture.
    fn sync(&mut self, ctx: &Context, state: &RulerState) {
        let current = state.frame();
        // Equal pictures share one allocation
        let same = match (&self.rgba, current) {
            (Some(a), Some(f)) => std::sync::Arc::ptr_eq(a, &f.rgba),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        // The same picture is already uploaded
        if same {
            return;
        }
        self.rgba = current.map(|f| f.rgba.clone());
        self.texture = current.map(|f| {
            let image =
                egui::ColorImage::from_rgba_unmultiplied([f.width as usize, f.height as usize], &f.rgba);
            ctx.load_texture("ruler-frame", image, egui::TextureOptions::NEAREST)
        });
    }
}

/// The ruler window (S-TOOL-24).
pub struct RulerWindow {
    state: RulerState,
    frozen: RulerFrozen,
    host: ScreenToolsHost,
}

impl RulerWindow {
    /// A window over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            state: RulerState::new(host.ruler().clone()),
            frozen: RulerFrozen::default(),
            host,
        }
    }
}

impl WindowContent for RulerWindow {
    /// The frozen screen's texture goes; `sync` uploads the state's frame again.
    fn on_release(&mut self, _ctx: &Context) {
        self.frozen = RulerFrozen::default();
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        // The OS close ends the session
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_screen.ruler.close", json!({}));
        }
        let size = ctx.content_rect().size();
        self.state.sync((size.x, size.y));
        self.frozen.sync(&ctx, &self.state);
        // Esc or an empty right click ends the session, which closes the window
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // A confirmed Esc or an empty right click ends the session
        if run_ruler_frame(ui, &mut self.state, self.frozen.texture.as_ref(), &look) == RulerFollowup::Close {
            push_run(&ctx, cx, "tools_screen.ruler.close", json!({}));
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.is_active())
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        cover_display(builder, &self.host)
    }
}

/// One frame of the mouse highlighter window: draws and applies what the user did.
pub fn run_highlighter_frame(
    ui: &mut Ui,
    state: &HighlighterWindowState,
    look: &Look<'_>,
    form: &mut dyn FnMut(&mut Ui),
) -> Vec<HighlighterAction> {
    let view = state.view();
    show_highlighter(ui, look, view.as_ref(), form)
}

/// Asks the host to switch the highlighting on or off.
fn push_toggle(ctx: &Context, cx: &mut WindowCx<'_>, on: bool) {
    // The command carries the wanted state
    push_run(ctx, cx, "tools_screen.highlighter.toggle", json!({ "on": on }));
}

/// Draws the settings form inside the window: the host knows where the settings pages live.
pub type FormFn = Box<dyn FnMut(&mut Ui, &mut WindowCx<'_>)>;

/// The mouse highlighter window (S-TOOL-25).
pub struct MouseHighlighterWindow {
    state: HighlighterWindowState,
    form: Option<FormFn>,
}

impl MouseHighlighterWindow {
    /// A window over `host`, with no settings form.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            state: HighlighterWindowState::new(host),
            form: None,
        }
    }

    /// The settings form the window holds (the Task settings page of the highlighter); a feature may not reach another
    /// feature's page, so the host hands the drawing in.
    #[must_use]
    pub fn with_form(mut self, form: FormFn) -> Self {
        self.form = Some(form);
        self
    }
}

impl WindowContent for MouseHighlighterWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("mh-window-title"));
        // The OS close only closes the window; the highlighting keeps running
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_screen.highlighter.close", json!({}));
        }
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let form = &mut self.form;
        let actions = run_highlighter_frame(ui, &self.state, &look, &mut |ui| {
            // Without a form the card holds only its heading
            if let Some(draw) = form.as_mut() {
                draw(ui, cx);
            }
        });
        // The toggle asks for the opposite of the manual state
        for action in actions {
            // Toggle is the only action the window offers
            match action {
                HighlighterAction::Toggle => push_toggle(&ctx, cx, self.state.toggle_target()),
            }
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.is_open())
    }
}

/// The click-through overlay that paints the highlights (S-TOOL-25a).
pub struct MouseOverlayWindow {
    state: OverlayState,
}

impl MouseOverlayWindow {
    /// An overlay over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            state: OverlayState::new(host),
        }
    }
}

impl WindowContent for MouseOverlayWindow {
    fn show(&mut self, ui: &mut Ui, _cx: &mut WindowCx<'_>) {
        let (left, top, _, _) = self.state.area();
        show_overlay(ui, egui::pos2(left, top), &self.state.commands());
        // Frames arrive about 60 times a second
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.is_active())
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        let (left, top, width, height) = self.state.area();
        builder
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_mouse_passthrough(true)
            .with_position(egui::pos2(left, top))
            .with_inner_size(egui::vec2(width, height))
    }
}

/// A borderless always-on-top window over the primary display (a fullscreen request would switch macOS Spaces).
fn cover_display(builder: ViewportBuilder, host: &ScreenToolsHost) -> ViewportBuilder {
    let (left, top, width, height) = host.hub().overlay_area();
    builder
        .with_decorations(false)
        .with_always_on_top()
        .with_resizable(false)
        .with_position(egui::pos2(left, top))
        .with_inner_size(egui::vec2(width, height))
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
