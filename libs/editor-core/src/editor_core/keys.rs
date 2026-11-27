//! Keyboard shortcuts of the editor.
//!
//! Original: `EditorView.OnKeyDown / OnKeyUp` for the editing keys. Ported from: `$TS editor-core.ts` (`keyDown`).

use super::EditorCore;
use crate::events::{EditorEvent, KeyModifiers};
use crate::tools::{ToolbarItem, find_toolbar_item_for_hotkey};

/// The arrow keys by their Avalonia names.
const ARROWS: [&str; 4] = ["Up", "Down", "Left", "Right"];

/// The (dx, dy) of an arrow key for a step.
fn arrow_delta(key: &str, step: f64) -> (f64, f64) {
    (
        match key {
            "Left" => -step,
            "Right" => step,
            _ => 0.0,
        },
        match key {
            "Up" => -step,
            "Down" => step,
            _ => 0.0,
        },
    )
}

impl EditorCore {
    /// The toolbar item whose hotkey this key press matches.
    fn toolbar_item_for(&self, key: &str, modifiers: KeyModifiers) -> Option<ToolbarItem> {
        find_toolbar_item_for_hotkey(&self.toolbar, key, modifiers, |hotkey, k, m| {
            (self.hotkey_matcher)(hotkey, k, m)
        })
        .cloned()
    }

    /// A tool item switches the active tool, any other item is the host's to open.
    fn activate_toolbar_item(&mut self, item: &ToolbarItem) -> bool {
        match item.tool {
            Some(tool) => self.set_active_tool(tool),
            None => self.emit(EditorEvent::ToolbarItemRequested(item.id.clone())),
        }
        true
    }

    /// A key press; true when the editor used the key. Keys are Avalonia names ("Delete", "Z", "Up", "Home", "Return", "Escape").
    /// Typing in a text field is the host's to filter out.
    pub fn key_down(&mut self, key: &str, modifiers: KeyModifiers) -> bool {
        let (ctrl, shift) = (modifiers.ctrl, modifiers.shift);
        // Delete removes the selection; Shift+Delete clears all annotations (undoable)
        if key == "Delete" {
            if shift {
                // Nothing to clear
                if self.annotations.is_empty() {
                    return false;
                }
                self.clear_all(false);
            } else {
                self.delete_selected();
            }
            // The key was consumed
            return true;
        }
        let is_arrow = ARROWS.contains(&key);
        // Shift makes arrow steps coarse
        let step = if shift { 10.0 } else { 1.0 };
        // Ctrl+Arrow resizes from the bottom-right corner, Alt+Arrow from the top-left (Shift = 10 px)
        if is_arrow && (ctrl || modifiers.alt) && !modifiers.meta && self.selected_id.is_some() {
            let (dx, dy) = arrow_delta(key, step);
            self.resize_selected_from_corner(ctrl, dx, dy);
            // Handled: stop further hotkey lookup
            return true;
        }
        // Ctrl combinations: tool hotkeys first, then the editing shortcuts
        if ctrl {
            // A customised hotkey wins
            if let Some(item) = self.toolbar_item_for(key, modifiers) {
                return self.activate_toolbar_item(&item);
            }
            // Plain Ctrl shortcuts (without Shift)
            if !shift {
                // Undo, redo and duplicate; any other Ctrl key is left unhandled
                return match key {
                    "Z" => {
                        self.undo();
                        true
                    }
                    "Y" => {
                        self.redo();
                        true
                    }
                    "D" => {
                        self.duplicate_selected();
                        true
                    }
                    _ => false,
                };
            }
            // Ctrl+Shift+Z redoes
            if key == "Z" {
                self.redo();
                // Handled
                return true;
            }
            // Unknown Ctrl+Shift combination
            return false;
        }
        // Arrow keys nudge the selection when there is one (Shift = 10 px); otherwise a hotkey may use them
        if is_arrow && !modifiers.alt && !modifiers.meta && self.selected_id.is_some() {
            let (dx, dy) = arrow_delta(key, step);
            self.nudge_selected(dx, dy);
            // Nudge consumed the arrow key
            return true;
        }
        // A matching toolbar hotkey
        if let Some(item) = self.toolbar_item_for(key, modifiers) {
            return self.activate_toolbar_item(&item);
        }
        // The z-order, confirm and cancel keys have no modifiers
        if shift || modifiers.alt || modifiers.meta {
            // Modified keys are not bound beyond this point
            return false;
        }
        // Dispatch the unmodified keys
        match key {
            "Home" => self.bring_to_front(),
            "End" => self.send_to_back(),
            "PageUp" => self.bring_forward(),
            "PageDown" => self.send_backward(),
            // Enter reports whether a crop was actually confirmed
            "Return" | "Enter" => return self.confirm_crop(),
            "Escape" => {
                // Escape cancels a crop first, then clears the selection
                if self.cancel_crop() {
                    return true;
                }
                // No crop was open: Escape clears the selection
                if self.selected_id.is_some() {
                    self.deselect();
                    return true;
                }
                return false;
            }
            _ => return false,
        }
        true
    }
}
