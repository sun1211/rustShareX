//! The shell's window contents of the toolbar windows. Shared by the windows and the tests through the `run_*_frame`
//! functions.

use super::editor_model::EditorState;
use super::editor_render::{Draw as EditorDraw, show_editor};
use super::quick_model::{Followup as QuickFollowup, QuickState};
use super::quick_render::{Draw as QuickDraw, show_quick};
use super::strip_model::{Followup, StripState};
use super::strip_render::{Draw as StripDraw, show_strip};
use super::widgets::Look;
use crate::controller::{OpenSpec, TOOLBAR_HEIGHT, toolbar_width};
use crate::services::ToolbarHub;
use egui::{Ui, ViewportCommand, WindowLevel};
use std::cell::Cell;
use std::sync::Arc;
use sx_kernel::ReadView;
use sx_kernel::i18n::I18n;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::Theme;

/// One frame of the strip: draws and applies what the user asked.
pub fn run_strip_frame(ui: &mut Ui, state: &mut StripState, theme: &Theme, i18n: &I18n) -> Followup {
    let view = state.view(i18n);
    let draw = StripDraw {
        look: Look { theme, i18n },
        view: &view,
    };
    let mut followup = Followup::Stay;
    // Each asked action is applied in order
    for action in show_strip(ui, &draw) {
        let next = state.apply(action);
        // Only a drag replaces the default
        if next != Followup::Stay {
            followup = next;
        }
    }
    followup
}

/// One frame of the toolbar editor.
pub fn run_editor_frame(ui: &mut Ui, state: &mut EditorState, theme: &Theme, i18n: &I18n) {
    let view = state.view(i18n);
    let draw = EditorDraw {
        look: Look { theme, i18n },
        view: &view,
    };
    // Each asked action is applied in order
    for action in show_editor(ui, &draw) {
        state.apply(action);
    }
}

/// One frame of the quick task editor; `true` when it closed.
pub fn run_quick_frame(ui: &mut Ui, state: &mut QuickState, theme: &Theme, i18n: &I18n) -> bool {
    let view = state.view(i18n);
    let draw = QuickDraw {
        look: Look { theme, i18n },
        view: &view,
    };
    let mut closed = false;
    // Each asked action is applied in order
    for action in show_quick(ui, &draw) {
        closed |= state.apply(action) == QuickFollowup::Close;
    }
    closed
}

/// Height of the strip window while the handle's menu is open, in points: the five entries and two dividers of the menu
/// are drawn inside the window, and the 48-point strip alone would clip them (the original's context menu is a window of
/// its own).
const MENU_OPEN_HEIGHT: f32 = 240.0;

/// The actions toolbar strip (S-SHELL-09).
pub struct ActionsToolbarWindow {
    hub: Arc<ToolbarHub>,
    state: StripState,
    last_pos: Option<(f64, f64)>,
    /// Whether the window is currently grown to hold the open menu.
    menu_open: bool,
}

impl ActionsToolbarWindow {
    /// A window over `hub`.
    pub fn new(hub: Arc<ToolbarHub>) -> Self {
        Self {
            state: StripState::new(Arc::clone(&hub)),
            hub,
            last_pos: None,
            menu_open: false,
        }
    }

    /// Grows the window while the handle's menu is open and shrinks it back when the menu closes.
    fn follow_menu(&mut self, ctx: &egui::Context) {
        let open = egui::Popup::is_any_open(ctx);
        // Only a change of the menu's state resizes the window
        if open == self.menu_open {
            return;
        }
        self.menu_open = open;
        // The strip keeps its width; only the height changes
        let height = if open {
            MENU_OPEN_HEIGHT
        } else {
            TOOLBAR_HEIGHT as f32
        };
        let width = toolbar_width(&self.hub.strip_state().list) as f32;
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(width, height)));
    }

    /// Applies what the controller asked of the OS window.
    fn place(&self, ctx: &egui::Context) {
        // A new size, once
        if let Some((w, h)) = self.hub.take_size() {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(w as f32, h as f32)));
        }
        // How it was opened, once
        if let Some(spec) = self.hub.take_placement() {
            Self::open_at(ctx, &spec);
        }
        // stay-on-top picks the window level
        let level = if self.hub.always_on_top() {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        };
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
    }

    /// Sizes and positions a freshly opened strip.
    fn open_at(ctx: &egui::Context, spec: &OpenSpec) {
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(
            spec.width as f32,
            spec.height as f32,
        )));
        // The saved position, when there is one
        spec.at.iter().for_each(|(x, y)| {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::pos2(*x as f32, *y as f32)))
        });
    }

    /// Saves the position after a drag.
    fn track_position(&mut self, ctx: &egui::Context) {
        let pos = ctx
            .input(|i| i.viewport().outer_rect)
            .map(|r| (f64::from(r.min.x), f64::from(r.min.y)));
        // Only a moved window is saved
        if pos.is_some() && pos != self.last_pos {
            self.learn(pos);
        }
    }

    /// Reports a move, except on the first frame that only learns where the window is.
    fn learn(&mut self, pos: Option<(f64, f64)>) {
        // A previous position makes it a move
        if let (Some(_), Some((x, y))) = (self.last_pos, pos) {
            self.hub.moved(x, y);
        }
        self.last_pos = pos;
    }

    /// True once the OS asked to close the strip (and the hub is told).
    fn closing(&self, ctx: &egui::Context) -> bool {
        let closing = ctx.input(|i| i.viewport().close_requested());
        // The hub learns of the close
        if closing {
            self.hub.close_strip();
        }
        closing
    }
}

impl WindowContent for ActionsToolbarWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        // The OS close button closes the strip
        if self.closing(&ctx) {
            return;
        }
        self.place(&ctx);
        self.track_position(&ctx);
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().display().to_string())
                .collect()
        });
        self.state.hover(hovering);
        // Dropped files are uploaded
        if !dropped.is_empty() {
            self.state.drop_files(dropped);
        }
        // The window manager moves the strip while the handle is dragged
        if run_strip_frame(ui, &mut self.state, cx.theme, cx.i18n) == Followup::StartDrag {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        // The menu opened or closed in this frame: the window changes height to fit it
        self.follow_menu(&ctx);
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.hub.strip_open())
    }
}

/// The toolbar editor (S-SHELL-10).
pub struct ActionsToolbarEditorWindow {
    hub: Arc<ToolbarHub>,
    state: EditorState,
    // Whether the list on show is the saved one; cleared while the window is closed, whoever closed it
    fresh: Cell<bool>,
}

impl ActionsToolbarEditorWindow {
    /// Shows the saved list again after a close.
    fn refresh(&mut self) {
        self.state.reload();
        self.fresh.set(true);
    }

    /// Closes the editor and marks the next show as a reopen.
    fn finish(&mut self) {
        self.state.close();
        self.fresh.set(false);
    }

    /// A window over `hub`.
    pub fn new(hub: Arc<ToolbarHub>) -> Self {
        Self {
            state: EditorState::new(Arc::clone(&hub)),
            hub,
            // The list read here is the one before the settings document loaded: the first opening reads it again
            fresh: Cell::new(false),
        }
    }
}

impl WindowContent for ActionsToolbarEditorWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("toolbar-editor-title"));
        // A window opened anew shows the saved list
        if !self.fresh.get() {
            self.refresh();
        }
        // The OS close button closes the editor
        if ctx.input(|i| i.viewport().close_requested()) {
            return self.finish();
        }
        run_editor_frame(ui, &mut self.state, cx.theme, cx.i18n);
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        let open = self.hub.editor_open();
        // A closed editor forgets its list, so the next opening reads the saved one whoever closed this one (the
        // Close button, the title bar or a command)
        if !open {
            self.fresh.set(false);
        }
        Some(open)
    }
}

/// The quick task menu editor (S-SHELL-13).
pub struct QuickTaskEditorWindow {
    hub: Arc<ToolbarHub>,
    state: QuickState,
    fresh: bool,
}

impl QuickTaskEditorWindow {
    /// Shows the saved tasks again after a close.
    fn refresh(&mut self) {
        self.state.reload();
        self.fresh = true;
    }

    /// Closes the editor and marks the next show as a reopen.
    fn finish(&mut self) {
        self.state.close();
        self.fresh = false;
    }

    /// A window over `hub`.
    pub fn new(hub: Arc<ToolbarHub>) -> Self {
        Self {
            state: QuickState::new(Arc::clone(&hub)),
            hub,
            fresh: true,
        }
    }
}

impl WindowContent for QuickTaskEditorWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("quick-title"));
        // A window opened anew shows the saved tasks
        if !self.fresh {
            self.refresh();
        }
        // The OS close button and Close both close the editor
        let closed = ctx.input(|i| i.viewport().close_requested())
            || run_quick_frame(ui, &mut self.state, cx.theme, cx.i18n);
        // A closed editor shows the saved tasks next time
        if closed {
            self.finish();
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.hub.quick_editor_open())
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
