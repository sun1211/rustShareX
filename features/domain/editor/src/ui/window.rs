//! The editor as the shell's window content: reads input, keeps the picture texture current, draws, and turns actions
//! into state changes and intents.

use super::bars::{BarAction, ChromeUi, HostCall, apply_bar_action, build_bars, open_emoji};
use super::events::{canvas_events, run_menu_command};
use super::model::build_view;
use super::panels::tick_preview;
use super::render::{Action, Draw, show_editor};
use super::start::build_start;
use crate::composite::SyncOutcome;
use crate::session::CancelStep;
use crate::state::{CanvasEvent, EditorState, Mods};
use crate::viewport::Size;
use egui::{ColorImage, TextureHandle, TextureOptions, Ui};
use std::time::{Duration, Instant};
use sx_editor_core::EditorEvent;
use sx_shell::windows::{WindowContent, WindowCx};

/// Patches the part of the texture the region covers.
fn patch_texture(texture: &mut TextureHandle, state: &EditorState, rect: sx_annotations::PixelRect) {
    // A region outside the picture has nothing to upload
    let Some(bytes) = state.composite.region_rgba(rect) else {
        return;
    };
    let patch = ColorImage::from_rgba_unmultiplied([rect.width as usize, rect.height as usize], &bytes);
    texture.set_partial([rect.x as usize, rect.y as usize], patch, TextureOptions::NEAREST);
}

/// The window content registered for `ViewportKind::Editor`.
pub struct EditorWindow {
    pub(super) state: EditorState,
    pub(super) texture: Option<TextureHandle>,
    preview_texture: Option<TextureHandle>,
    preview_version: u64,
    pub(super) exit_dialog: bool,
    show_exit_confirmation: bool,
    pub(super) mac: bool,
    pub(super) chrome: ChromeUi,
    saved_toolbar: Option<Vec<sx_editor_core::ToolbarItemOptions>>,
    pub(super) link: Option<super::window_host::Link>,
    pub(super) path: Option<String>,
    pub(super) start: crate::start::StartScreen,
    pub(super) new_image: Option<crate::start::NewImageDraft>,
}

impl EditorWindow {
    /// An editor on this platform; `mac` makes ⌘ play Ctrl.
    #[must_use]
    pub fn new(mac: bool) -> Self {
        Self {
            state: EditorState::new(mac, 1.0, false),
            texture: None,
            preview_texture: None,
            preview_version: 0,
            exit_dialog: false,
            show_exit_confirmation: true,
            mac,
            chrome: ChromeUi::default(),
            saved_toolbar: None,
            link: None,
            path: None,
            start: crate::start::StartScreen::default(),
            new_image: None,
        }
    }

    /// The toolbar options the user saved last (the host stores them in settings).
    #[must_use]
    pub fn saved_toolbar(&self) -> Option<&[sx_editor_core::ToolbarItemOptions]> {
        self.saved_toolbar.as_deref()
    }

    /// The state (tests and hosts that load a picture).
    pub fn state_mut(&mut self) -> &mut EditorState {
        &mut self.state
    }

    /// Brings the texture up to date with what the composite shows.
    fn upload(&mut self, ctx: &egui::Context) {
        let outcome = self.state.sync();
        // No picture: drop the texture
        let Some((width, height)) = self.state.composite.size() else {
            self.texture = None;
            return;
        };
        let size = [width as usize, height as usize];
        // A region patches the texture in place, anything else (or a missing texture) uploads it whole
        match (outcome, self.texture.as_mut()) {
            (SyncOutcome::Region(rect), Some(texture)) => patch_texture(texture, &self.state, rect),
            (_, None) | (SyncOutcome::Full, _) => self.upload_full(ctx, size),
            _ => {}
        }
    }

    /// Keeps the preview texture of an open effect dialog current; it replaces the picture while it exists.
    fn upload_preview(&mut self, ctx: &egui::Context) {
        // Nothing new since the last upload
        if self.preview_version == self.chrome.fx.preview_version() {
            return;
        }
        self.preview_version = self.chrome.fx.preview_version();
        // A cleared preview shows the editor's own picture again
        self.preview_texture = self.chrome.fx.preview().map(|image| {
            let size = [image.width() as usize, image.height() as usize];
            let pixels = ColorImage::from_rgba_unmultiplied(size, image.data());
            ctx.load_texture("editor-preview", pixels, TextureOptions::NEAREST)
        });
    }

    /// Uploads the whole composite.
    fn upload_full(&mut self, ctx: &egui::Context, size: [usize; 2]) {
        // Nothing rendered yet: nothing to upload
        let Some(pixels) = self.state.composite.pixels() else {
            return;
        };
        let image = ColorImage::from_rgba_unmultiplied(size, pixels);
        self.texture = Some(ctx.load_texture("editor-picture", image, TextureOptions::NEAREST));
    }

    /// Carries out what the user asked for.
    fn apply(&mut self, actions: Vec<Action>, ctx: &egui::Context, cx: &mut WindowCx<'_>) {
        // One effect per action
        for action in actions {
            // One effect per action
            match action {
                Action::Start(action) => self.run_start(action, ctx, cx),
                Action::Menu(id) => run_menu_command(&mut self.state, id),
                Action::Exit(answer) => self.answer_exit(answer, cx),
            }
        }
    }

    /// Applies what happened on the bars; File and bottom bar commands go to the host.
    fn apply_bars(&mut self, actions: Vec<BarAction>, cx: &mut WindowCx<'_>) {
        // One effect per action
        for action in actions {
            // Only the host-owned results need more than the state
            match apply_bar_action(&mut self.state, &mut self.chrome, action, self.mac) {
                Some(HostCall::ToolbarSaved(options)) => self.saved_toolbar = Some(options),
                Some(HostCall::File(command)) => self.run_file(command, cx),
                Some(HostCall::Bar(kind)) => self.run_bar(kind, cx),
                Some(HostCall::Background(control)) => self.run_background(control),
                None => {}
            }
        }
        // The panel's pixels live only while it is open
        if !self.chrome.background_open {
            self.chrome.background.close();
        } else if !self.chrome.background.is_open() {
            self.chrome.background.open();
        }
    }

    /// Opens the emoji picker when the emoji tool asked for it.
    fn drain_host_events(&mut self) {
        let events = std::mem::take(&mut self.state.host_events);
        // Keep what this window does not handle for the next consumer
        for event in events {
            // The emoji tool opens the picker
            if matches!(event, EditorEvent::EmojiRequested { .. }) {
                open_emoji(&mut self.chrome);
            } else {
                self.state.host_events.push(event);
            }
        }
    }

    /// Feeds this frame's input to the editor and sizes the viewport to the canvas.
    fn drive_input(&mut self, ui: &mut Ui, rect: egui::Rect, hovered: bool, cx: &mut WindowCx<'_>) {
        let now = ui.input(|i| i.time) * 1000.0;
        let keys = !self.exit_dialog && !ui.ctx().egui_wants_keyboard_input();
        let events = ui.input(|i| canvas_events(&i.events, rect, hovered, keys, now));
        let is_escape = |e: &CanvasEvent| matches!(e, CanvasEvent::KeyDown { code, mods } if code == "Escape" && *mods == Mods::default());
        let mut leave = false;
        // An Escape the editor did not use (no crop or text to cancel) leaves the editor
        for event in &events {
            leave |= !self.state.handle(event, now) && is_escape(event);
        }
        // Escape asks when something is unsaved
        if leave {
            self.escape(cx);
        }
        self.state.resize(Size {
            width: f64::from(rect.width()),
            height: f64::from(rect.height()),
        });
        // Input may change what the next frame shows (a fitted viewport, a stroke); an idle canvas asks for nothing
        if !events.is_empty() {
            ui.ctx().request_repaint();
        }
    }

    /// Escape leaves: at once, or after the confirmation when there are unsaved changes.
    pub(super) fn escape(&mut self, cx: &mut WindowCx<'_>) {
        // Cancel asks first only when something would be lost
        match self
            .state
            .session
            .request_cancel(&self.state.core, self.show_exit_confirmation)
        {
            CancelStep::AskExit => self.exit_dialog = true,
            CancelStep::Finish => self.leave(false, cx),
        }
    }
}

impl EditorWindow {
    /// The OS close button asks first when unsaved changes would be lost.
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        let requested = ctx.input(|i| i.viewport().close_requested());
        // Only a connected window reports its session on close
        if !requested || self.link.is_none() {
            return;
        }
        // Unsaved changes keep the window open behind the confirmation
        match self
            .state
            .session
            .request_cancel(&self.state.core, self.show_exit_confirmation)
        {
            CancelStep::AskExit => self.ask_exit_on_close(ctx),
            CancelStep::Finish => self.end_session(false),
        }
    }

    /// Keeps the window open and shows the exit confirmation.
    fn ask_exit_on_close(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        self.exit_dialog = true;
    }
}

impl WindowContent for EditorWindow {
    fn wants_open(&self, _view: &sx_kernel::ReadView) -> Option<bool> {
        self.hub_wants_open()
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        self.sync_link(ui.ctx());
        self.handle_close_request(ui.ctx());
        self.upload(ui.ctx());
        // The effect dialog's preview is requested after its pause and replaces the picture while open
        tick_preview(&self.state, &mut self.chrome, Instant::now());
        self.upload_preview(ui.ctx());
        // A pending preview needs frames even without input
        if self.chrome.fx.is_busy() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        let task = self.is_task();
        let mut view = build_view(&self.state, task, self.mac, self.exit_dialog, 1.0);
        view.start = build_start(&self.start, self.new_image.as_ref(), &self.chrome.recent_files);
        let bars = build_bars(&self.state, &self.chrome, self.mac, task, cx.i18n);
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
            view: &view,
            texture: self.preview_texture.as_ref().or(self.texture.as_ref()),
            bars: Some(&bars),
        };
        let frame = show_editor(ui, &draw);
        // The canvas decides what the input means; its size decides the viewport
        if let Some((rect, response)) = &frame.canvas {
            self.drive_input(ui, *rect, response.hovered(), cx);
        }
        self.apply(frame.actions, ui.ctx(), cx);
        self.apply_bars(frame.bar_actions, cx);
        self.drain_host_events();
    }
}
