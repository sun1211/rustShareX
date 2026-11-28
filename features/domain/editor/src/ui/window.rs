//! The editor as the shell's window content: reads input, keeps the picture texture current, draws, and turns actions
//! into state changes and intents.

use super::events::{answer_exit, canvas_events, run_menu_command};
use super::model::build_view;
use super::render::{Action, Draw, show_editor};
use crate::composite::SyncOutcome;
use crate::session::{BlankImage, CancelStep, ExitAnswer, make_blank_image};
use crate::state::{CanvasEvent, EditorState, Mods};
use crate::viewport::Size;
use egui::{ColorImage, TextureHandle, TextureOptions, Ui};
use sx_shell::ViewportKind;
use sx_shell::intents::Intent;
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
    state: EditorState,
    texture: Option<TextureHandle>,
    exit_dialog: bool,
    show_exit_confirmation: bool,
    mac: bool,
}

impl EditorWindow {
    /// An editor on this platform; `mac` makes ⌘ play Ctrl.
    #[must_use]
    pub fn new(mac: bool) -> Self {
        Self {
            state: EditorState::new(mac, 1.0, false),
            texture: None,
            exit_dialog: false,
            show_exit_confirmation: true,
            mac,
        }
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
    fn apply(&mut self, actions: Vec<Action>, cx: &mut WindowCx<'_>) {
        // One effect per action
        for action in actions {
            // One effect per action
            match action {
                Action::NewImage => self.state.load_picture(make_blank_image(&BlankImage {
                    width: 1920.0,
                    height: 1080.0,
                    background: "Transparent".to_owned(),
                })),
                Action::Menu(id) => run_menu_command(&mut self.state, id),
                Action::Exit(ExitAnswer::Cancel) => self.exit_dialog = false,
                Action::Exit(answer) => {
                    self.exit_dialog = false;
                    // Leaving closes the window
                    if answer_exit(answer) {
                        cx.intents.push(Intent::CloseViewport(ViewportKind::Editor));
                    }
                }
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
        // Any input may change what the next frame shows (a fitted viewport, a stroke)
        ui.ctx().request_repaint();
    }

    /// Escape leaves: at once, or after the confirmation when there are unsaved changes.
    fn escape(&mut self, cx: &mut WindowCx<'_>) {
        // Cancel asks first only when something would be lost
        match self
            .state
            .session
            .request_cancel(&self.state.core, self.show_exit_confirmation)
        {
            CancelStep::AskExit => self.exit_dialog = true,
            CancelStep::Finish => cx.intents.push(Intent::CloseViewport(ViewportKind::Editor)),
        }
    }
}

impl WindowContent for EditorWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        self.upload(ui.ctx());
        let view = build_view(&self.state, false, self.mac, self.exit_dialog, 1.0);
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
            view: &view,
            texture: self.texture.as_ref(),
        };
        let frame = show_editor(ui, &draw);
        // The canvas decides what the input means; its size decides the viewport
        if let Some((rect, response)) = &frame.canvas {
            self.drive_input(ui, *rect, response.hovered(), cx);
        }
        self.apply(frame.actions, cx);
    }
}
