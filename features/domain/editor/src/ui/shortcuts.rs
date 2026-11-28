//! The window-level keyboard shortcuts of the editor (copy, save, new, open, paste, pin, print, hide the toolbars) and the
//! commands the context menu shares with them.
//!
//! Original: `EditorView.OnKeyDown` and the window key bindings. Ported from: `$TS packages/ui-dom/src/editor/editor-view.tsx`
//! (`onKeyCommand`) and the editor window's key table.

use super::window::EditorWindow;
use crate::state::Mods;
use crate::toolbar::{BarKind, FileCommand};
use sx_shell::windows::WindowCx;

impl EditorWindow {
    /// Hides or shows the toolbars (Ctrl+H, context menu).
    pub(super) fn toggle_toolbars(&mut self) {
        self.state.toolbars_hidden = !self.state.toolbars_hidden;
    }

    /// Merges the annotations into the picture (Ctrl+Shift+F, context menu).
    pub(super) fn flatten(&mut self) {
        // Without a drawn picture there is nothing to merge
        let Some(composite) = self.state.composite.image() else {
            return;
        };
        // An empty annotation list leaves the picture as it is
        if self.state.core.flatten(composite) {
            self.state.session.on_changed();
        }
    }

    /// Cut, copy or paste of annotations; copy and paste fall back to the picture when no annotation applies.
    fn annotation_key(&mut self, letter: char, cx: &mut WindowCx<'_>) {
        // One command per key
        match letter {
            'X' => {
                // Ctrl+X moves the selection to the annotation clipboard
                let cut = crate::annotation_clipboard::AnnotationClipboard::cut(
                    &mut self.state.clipboard,
                    &mut self.state.core,
                );
                // A cut changes the document
                if cut {
                    self.state.session.on_changed();
                }
            }
            'C' => {
                // With nothing selected the shortcut copies the picture, like the bottom bar button
                if !crate::annotation_clipboard::AnnotationClipboard::copy(
                    &mut self.state.clipboard,
                    &self.state.core,
                ) {
                    self.run_bar(BarKind::Copy, cx);
                }
            }
            // Anything else is a paste: the annotation clipboard first, then a picture from the system
            _ => self.run_paste(),
        }
    }

    /// Ctrl+V: an annotation copy when one was stored, else the system clipboard's picture.
    fn run_paste(&mut self) {
        // The annotation clipboard has the priority (the menu's paste row does the same)
        if self.state.clipboard.has_content() {
            let id = format!("paste-{}", self.state.core.annotations().len());
            drop(self.state.clipboard.paste(&mut self.state.core, &id));
            self.state.session.on_changed();
        } else {
            self.paste_system_image();
        }
    }

    /// A key press the canvas left unused: the shortcuts of the window.
    pub(super) fn window_key(&mut self, code: &str, mods: Mods, cx: &mut WindowCx<'_>) {
        // ⌘ plays Ctrl on macOS; Alt combinations are not shortcuts
        let command = mods.ctrl || (self.mac && mods.meta);
        // Plain keys and Alt combinations are not window shortcuts
        if !command || mods.alt {
            // Nothing to do
            return;
        }
        // Ctrl+H hides the toolbars; on macOS it is the real Control key (⌘H stays the system's Hide)
        if code == "KeyH" && mods.ctrl && !mods.shift {
            self.toggle_toolbars();
            return;
        }
        // One command per key and Shift state
        match (code, mods.shift) {
            ("KeyX", false) => self.annotation_key('X', cx),
            ("KeyC", false) => self.annotation_key('C', cx),
            ("KeyV", false) => self.annotation_key('V', cx),
            ("KeyF", true) => self.flatten(),
            ("KeyS", false) => self.run_file(FileCommand::Save, cx),
            ("KeyS", true) => self.run_file(FileCommand::SaveAs, cx),
            ("KeyN", false) => self.run_file(FileCommand::New, cx),
            ("KeyO", false) => self.run_file(FileCommand::Open, cx),
            ("KeyP", false) => self.run_bar(BarKind::Pin, cx),
            ("KeyP", true) => self.run_bar(BarKind::Print, cx),
            // Other Ctrl combinations are not the editor's
            _ => {}
        }
    }
}
