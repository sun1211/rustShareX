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
use crate::viewport::{Size, is_smoothed};
use egui::{ColorImage, TextureHandle, TextureOptions, Ui};
use std::time::{Duration, Instant};
use sx_editor_core::EditorEvent;
use sx_shell::escape::{confirm_escape, is_escape_asked};
use sx_shell::windows::{WindowContent, WindowCx};

/// How the picture texture is sampled: smoothed while it is shrunk or near 100 %, crisp pixels when it is magnified.
const fn picture_options(smooth: bool) -> TextureOptions {
    // The filter is a property of the texture, so the caller makes the texture again when the choice changes
    if smooth {
        TextureOptions::LINEAR
    } else {
        TextureOptions::NEAREST
    }
}

/// A preview version no real preview has: the next `upload_preview` makes the preview texture again.
const STALE_PREVIEW: u64 = u64::MAX;

/// Patches the part of the texture the region covers.
fn patch_texture(
    texture: &mut TextureHandle,
    state: &EditorState,
    rect: sx_annotations::PixelRect,
    smooth: bool,
) {
    // A region outside the picture has nothing to upload
    let Some(bytes) = state.composite.region_rgba(rect) else {
        return;
    };
    let patch = ColorImage::from_rgba_unmultiplied([rect.width as usize, rect.height as usize], &bytes);
    texture.set_partial([rect.x as usize, rect.y as usize], patch, picture_options(smooth));
}

/// The window content registered for `ViewportKind::Editor`.
pub struct EditorWindow {
    pub(super) state: EditorState,
    pub(super) texture: Option<TextureHandle>,
    preview_texture: Option<TextureHandle>,
    preview_version: u64,
    /// Whether the textures are sampled smoothed (see `is_smoothed`).
    smooth: bool,
    pub(super) exit_dialog: bool,
    pub(super) show_exit_confirmation: bool,
    pub(super) settings: crate::hub::EditorSettings,
    pub(super) mac: bool,
    pub(super) chrome: ChromeUi,
    saved_toolbar: Option<Vec<sx_editor_core::ToolbarItemOptions>>,
    pub(super) link: Option<super::window_host::Link>,
    pub(super) path: Option<String>,
    pub(super) start: crate::start::StartScreen,
    pub(super) new_image: Option<crate::start::NewImageDraft>,
    pub(super) history_mark: (usize, usize),
    pub(super) inline: Option<super::inline_text::InlineEdit>,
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
            smooth: true,
            exit_dialog: false,
            show_exit_confirmation: true,
            settings: crate::hub::EditorSettings::default(),
            mac,
            chrome: ChromeUi::default(),
            saved_toolbar: None,
            link: None,
            path: None,
            start: crate::start::StartScreen::default(),
            new_image: None,
            history_mark: (0, 0),
            inline: None,
        }
    }

    /// The toolbar options the user saved last (the host stores them in settings).
    #[must_use]
    pub fn saved_toolbar(&self) -> Option<&[sx_editor_core::ToolbarItemOptions]> {
        self.saved_toolbar.as_deref()
    }

    /// The customisation dialog's OK: the saved options hold the toolbar from now on and the host is told to store them.
    fn save_toolbar(&mut self, items: Vec<sx_editor_core::ToolbarItemOptions>) {
        let mut options = self.state.core.tool_options().clone();
        options.toolbar_items.clone_from(&items);
        // The next session of this run starts from the options, so it shows the toolbar too
        self.state.core.set_tool_options(options.clone());
        // The host writes the announced options to the settings; an unconnected window has no host
        if let Some(link) = self.link.as_ref() {
            link.hub.publish_options(options);
        }
        self.saved_toolbar = Some(items);
    }

    /// The state (tests and hosts that load a picture).
    pub fn state_mut(&mut self) -> &mut EditorState {
        &mut self.state
    }

    /// Makes the textures again when the zoom crossed the point where the picture goes from smoothed to crisp.
    fn sync_filter(&mut self, ctx: &egui::Context) {
        let smooth = is_smoothed(self.state.viewport().zoom, f64::from(ctx.pixels_per_point()));
        // The same filter keeps the textures as they are
        if smooth == self.smooth {
            return;
        }
        self.smooth = smooth;
        // `upload` and `upload_preview` make them again with the new filter
        self.texture = None;
        self.preview_texture = None;
        self.preview_version = STALE_PREVIEW;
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
            (SyncOutcome::Region(rect), Some(texture)) => {
                patch_texture(texture, &self.state, rect, self.smooth)
            }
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
        let smooth = self.smooth;
        // A cleared preview shows the editor's own picture again
        self.preview_texture = self.chrome.fx.preview().map(|image| {
            let size = [image.width() as usize, image.height() as usize];
            let pixels = ColorImage::from_rgba_unmultiplied(size, image.data());
            ctx.load_texture("editor-preview", pixels, picture_options(smooth))
        });
    }

    /// Uploads the whole composite.
    fn upload_full(&mut self, ctx: &egui::Context, size: [usize; 2]) {
        // Nothing rendered yet: nothing to upload
        let Some(pixels) = self.state.composite.pixels() else {
            return;
        };
        let image = ColorImage::from_rgba_unmultiplied(size, pixels);
        self.texture = Some(ctx.load_texture("editor-picture", image, picture_options(self.smooth)));
    }

    /// Carries out what the user asked for.
    fn apply(&mut self, actions: Vec<Action>, ctx: &egui::Context, cx: &mut WindowCx<'_>) {
        // One effect per action
        for action in actions {
            // One effect per action
            match action {
                Action::Start(action) => self.run_start(action, ctx, cx),
                Action::Menu("flatten") => self.flatten(),
                Action::Menu("toggleToolbars") => self.toggle_toolbars(),
                Action::Menu("paste") if !self.state.clipboard.has_content() => self.paste_system_image(),
                Action::Menu(id) => run_menu_command(&mut self.state, id),
                Action::Exit(answer) => self.answer_exit(answer, cx),
            }
        }
    }

    /// Applies what happened on the bars; File and bottom bar commands go to the host.
    fn apply_bars(&mut self, actions: Vec<BarAction>, cx: &mut WindowCx<'_>) {
        // One effect per action
        for action in actions {
            // An insert that adds an annotation raises the "inserted" notice
            let inserting = matches!(action, BarAction::Insert(_)) && self.chrome.incoming.is_some();
            let before = self.state.core.annotations().len();
            // Only the host-owned results need more than the state
            let host_call = apply_bar_action(&mut self.state, &mut self.chrome, action, self.mac);
            // One effect per host call
            match host_call {
                Some(HostCall::ToolbarSaved(options)) => self.save_toolbar(options),
                Some(HostCall::File(command)) => self.run_file(command, cx),
                Some(HostCall::Bar(kind)) => self.run_bar(kind, cx),
                Some(HostCall::Background(control)) => self.run_background(control),
                None => {}
            }
            // The picture went in: say so
            if inserting && self.state.core.annotations().len() > before {
                self.chrome.notice = Some(cx.i18n.tr_or("editor-notice-inserted", "Image inserted."));
            }
        }
        // The panel's pixels live only while it is open
        if !self.chrome.background_open {
            self.chrome.background.close();
        } else if !self.chrome.background.is_open() {
            self.chrome.background.open();
            // The panel just opened: its type list needs to know whether the wallpaper is offered, in this very frame
            self.ask_wallpaper();
        }
    }

    /// Opens the emoji picker when the emoji tool asked for it.
    fn drain_host_events(&mut self, ctx: &egui::Context, cx: &mut WindowCx<'_>) {
        let events = std::mem::take(&mut self.state.host_events);
        // Keep what this window does not handle for the next consumer
        for event in events {
            // The emoji tool opens the picker, the Image tool asks for its file
            if let EditorEvent::EmojiRequested { point } = event {
                open_emoji(&mut self.chrome, Some(point));
            } else if matches!(event, EditorEvent::ImageRequested { .. }) {
                self.request_image(cx);
            } else if let EditorEvent::TextCreationRequested { draft, point } = event {
                self.open_text_creation(ctx, draft, point);
            } else if let EditorEvent::EditAnnotation(annotation) = event {
                self.open_text_edit(ctx, &annotation);
            } else if let EditorEvent::ToolOptionsChanged(options) = event {
                // The host saves the options the user just changed
                if let Some(link) = self.link.as_ref() {
                    link.hub.publish_options(*options);
                }
            } else {
                self.state.host_events.push(event);
            }
        }
    }

    /// Feeds this frame's input to the editor and sizes the viewport to the canvas.
    fn drive_input(&mut self, ui: &mut Ui, rect: egui::Rect, hovered: bool, cx: &mut WindowCx<'_>) {
        let now = ui.input(|i| i.time) * 1000.0;
        // An open text input has every key, also in the frame in which it is still waiting for the focus
        let keys = !self.exit_dialog
            && !is_escape_asked(ui.ctx())
            && self.inline.is_none()
            && !ui.ctx().egui_wants_keyboard_input();
        let events = ui.input(|i| canvas_events(&i.events, rect, hovered, keys, now));
        let is_escape = |e: &CanvasEvent| matches!(e, CanvasEvent::KeyDown { code, mods } if code == "Escape" && *mods == Mods::default());
        let (mut leave, mut ask) = (false, false);
        // An Escape the editor did not use (no selection to clear) leaves the editor
        for event in &events {
            // An open crop is cancelled only after the question
            let ends_crop = is_escape(event) && self.state.core.has_crop();
            ask |= ends_crop;
            // The canvas does not see that key
            if ends_crop {
                continue;
            }
            let used = self.state.handle(event, now);
            leave |= !used && is_escape(event);
            // A key the canvas did not use may be a window shortcut (copy, save, hide the toolbars)
            if let (false, CanvasEvent::KeyDown { code, mods }) = (used, event) {
                self.window_key(code, *mods, cx);
            }
        }
        // Escape always asks: unsaved changes have their own question, everything else the common one
        ask |= leave && self.escape_asks_nothing();
        // Yes cancels the crop, or leaves the editor
        if confirm_escape(ui.ctx(), cx.theme, cx.i18n, ask) {
            self.escape_confirmed(cx);
        }
        self.state.resize(Size {
            width: f64::from(rect.width()),
            height: f64::from(rect.height()),
        });
        // Input may change what the next frame shows (a fitted viewport, a stroke); an idle canvas asks for nothing
        if !events.is_empty() {
            sx_ui_kit::repaint::for_change(ui.ctx());
        }
        // A press, release or key changes what the bars enable (Delete, Undo): draw this frame again at once, so a click
        // that follows never meets the buttons as they were before
        if events
            .iter()
            .any(|e| !matches!(e, CanvasEvent::Move { .. } | CanvasEvent::Wheel { .. }))
        {
            ui.ctx().request_discard("editor input changed the bars");
        }
    }

    /// Opens the question about unsaved changes; true when there is nothing for it to ask.
    fn escape_asks_nothing(&mut self) -> bool {
        let step = self
            .state
            .session
            .request_cancel(&self.state.core, self.show_exit_confirmation);
        self.exit_dialog = step == CancelStep::AskExit;
        !self.exit_dialog
    }

    /// The user confirmed Escape: an open crop ends, else the editor closes without the changes.
    fn escape_confirmed(&mut self, cx: &mut WindowCx<'_>) {
        // The crop is the current action while it is open
        if !self.state.core.cancel_crop() {
            self.leave(false, cx);
        }
    }

    /// Cancel and Exit leave: at once, or after the confirmation when there are unsaved changes.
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

    /// The window was closed for a minute: the two pictures on the graphics card go; the document, the history and the
    /// tool options stay, and the next frame uploads the canvas again (`upload` sees no texture).
    fn on_release(&mut self, _ctx: &egui::Context) {
        self.texture = None;
        self.preview_texture = None;
        // The preview of an effect dialog that is still open is made again: a version nobody has ever had differs from it
        self.preview_version = u64::MAX;
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        self.sync_link(ui.ctx());
        self.apply_probe_commands();
        self.take_dropped_pictures(ui.ctx(), cx);
        self.handle_close_request(ui.ctx());
        self.sync_filter(ui.ctx());
        self.upload(ui.ctx());
        // The effect dialog's preview is requested after its pause and replaces the picture while open
        tick_preview(&self.state, &mut self.chrome, Instant::now());
        self.upload_preview(ui.ctx());
        // A pending preview needs frames even without input
        if self.chrome.fx.is_busy() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        let task = self.is_task();
        let mut view = build_view(&self.state, task, self.mac, self.exit_dialog);
        view.start = build_start(&self.start, self.new_image.as_ref(), &self.chrome.recent_files);
        let bars = build_bars(&self.state, &self.chrome, self.mac, task, cx.i18n);
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
            view: &view,
            texture: self.preview_texture.as_ref().or(self.texture.as_ref()),
            // Hidden toolbars take their dialogs with them: the canvas is drawn alone
            bars: (!self.state.toolbars_hidden).then_some(&bars),
        };
        let frame = show_editor(ui, &draw);
        // The canvas decides what the input means; its size decides the viewport
        if let Some((rect, response)) = &frame.canvas {
            self.drive_input(ui, *rect, response.hovered(), cx);
        }
        // A bar or menu action changes what the next frame shows (a notice, a panel): draw it without waiting for input
        if !frame.actions.is_empty() || !frame.bar_actions.is_empty() {
            ui.ctx().request_discard("a bar action changed the bars");
        }
        self.apply(frame.actions, ui.ctx(), cx);
        self.apply_bars(frame.bar_actions, cx);
        self.finish_text_of_other_tool(ui.ctx());
        self.show_inline_text(ui.ctx(), frame.canvas.as_ref().map(|(rect, _)| *rect));
        self.drain_host_events(ui.ctx(), cx);
        self.auto_copy_on_history();
        // Notices off: what this frame raised is not told
        self.drop_notice_when_off();
        // The e2e probe sees the state after this frame's input
        self.publish_probe(frame.canvas.as_ref().map(|(rect, _)| *rect));
    }
}
