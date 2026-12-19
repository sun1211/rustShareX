//! What the shell core asks of egui during the logic phase of a frame (plan v6 card B2): the keys pressed, the clipboard, the
//! windows whose content wants to be open, and the release of a closed window's textures.
//!
//! Original: none. Ported from: the same steps of the old `Shell::logic`, which did them inline.

use crate::menus;
use crate::windows::WindowRegistry;
use eframe::egui::Context;
use sx_kernel::{ReadView, Request};
use sx_shell_core::menus::MenuRow;
use sx_shell_core::{UiSide, ViewportKind};

/// The toolkit side of one frame: the frame's own context and the registry of window contents.
pub struct EguiSide<'a> {
    ctx: &'a Context,
    windows: &'a mut WindowRegistry,
}

impl<'a> EguiSide<'a> {
    /// The side of the frame that runs on `ctx`.
    pub fn new(ctx: &'a Context, windows: &'a mut WindowRegistry) -> Self {
        Self { ctx, windows }
    }
}

impl UiSide for EguiSide<'_> {
    fn shortcuts(&mut self, rows: &dyn Fn() -> Vec<MenuRow>) -> Vec<Request> {
        // Rows are built only when a key went down
        if !menus::has_key_press(self.ctx) {
            return Vec::new();
        }
        let rows = rows();
        let typing = self.ctx.egui_wants_keyboard_input();
        menus::shortcut_requests(self.ctx, &rows, typing)
    }

    fn copy_text(&mut self, text: String) {
        self.ctx.copy_text(text);
    }

    fn wishes(&mut self, view: &ReadView) -> Vec<(ViewportKind, bool)> {
        self.windows.wishes(view)
    }

    fn release(&mut self, kind: ViewportKind) {
        self.windows.release(kind, self.ctx);
    }
}
