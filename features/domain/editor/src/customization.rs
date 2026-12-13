//! The toolbar customisation draft (S-ED-08): show or hide items, start groups, record hotkeys, reorder, reset.
//!
//! Original: `ToolbarCustomization` of the image editor. Ported from
//! `$TS packages/ui-dom/src/editor/toolbar/toolbar-customization.tsx`. The draft itself is `sx_editor_core::Draft`
//! (the task settings window edits the same one); this wrapper adds the translated error line.

use std::ops::{Deref, DerefMut};
use sx_editor_core::ToolbarItem;
use sx_kernel::i18n::I18n;

pub use sx_editor_core::hotkey_from_key_down;

/// The items being edited; nothing reaches the editor until `save`.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft(sx_editor_core::Draft);

impl Draft {
    /// A draft of the current items.
    #[must_use]
    pub const fn new(items: Vec<ToolbarItem>) -> Self {
        Self(sx_editor_core::Draft::new(items))
    }

    /// The line for the first problem, naming the items; `None` when all is well.
    #[must_use]
    pub fn error_text(&self, i18n: &I18n) -> Option<String> {
        let name = |id: &str| i18n.tr_or(&format!("editor-tool-{id}"), id);
        self.0.error_with(
            &name,
            (
                &i18n.tr_or(
                    "editor-hotkey-invalid",
                    "Invalid hotkey for %name%. Use formats like R, Ctrl+R, or Ctrl+Shift+R.",
                ),
                &i18n.tr_or(
                    "editor-hotkey-duplicate",
                    "%name% and %other% use the same hotkey (%hotkey%).",
                ),
            ),
        )
    }
}

impl Deref for Draft {
    type Target = sx_editor_core::Draft;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Draft {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
