//! Copy, cut and paste of annotations inside the editor (Original: the context menu and Ctrl+X / Ctrl+C / Ctrl+V on annotations).
//!
//! Ported from `$TS packages/ui-dom/src/editor/interactions/annotation-clipboard.ts`.

use sx_annotations::{Annotation, move_by};
use sx_editor_core::EditorCore;

/// How far a pasted annotation is moved from the original so it does not hide it.
pub const PASTE_OFFSET: f64 = 10.0;

/// A clipboard for one editor; the stored annotation is the copy made at copy time (later edits do not change it).
#[derive(Clone, Debug, Default)]
pub struct AnnotationClipboard {
    stored: Option<Annotation>,
}

impl AnnotationClipboard {
    /// Something was copied.
    #[must_use]
    pub const fn has_content(&self) -> bool {
        self.stored.is_some()
    }

    /// Stores the selected annotation; `false` when nothing is selected.
    pub fn copy(&mut self, core: &EditorCore) -> bool {
        // Nothing selected
        let Some(selected) = core.selected_annotation() else {
            return false;
        };
        self.stored = Some(selected.clone());
        true
    }

    /// Stores the selected annotation and deletes it; `false` when nothing is selected.
    pub fn cut(&mut self, core: &mut EditorCore) -> bool {
        // Copy first: the delete needs the selection
        if !self.copy(core) {
            return false;
        }
        core.delete_selected();
        true
    }

    /// Adds a copy of the stored annotation under `new_id` and selects it; `None` when nothing was copied.
    pub fn paste(&mut self, core: &mut EditorCore, new_id: &str) -> Option<Annotation> {
        // Nothing copied yet
        let stored = self.stored.as_ref()?;
        // The core's move handles every kind (freehand paths, lines with curve points, balloon tails)
        let mut source = stored.clone();
        source.id = new_id.to_owned();
        let copy = move_by(&source, PASTE_OFFSET, PASTE_OFFSET);
        core.add_annotation(copy.clone());
        core.select(Some(new_id));
        // Each paste moves further, like repeated duplicates
        self.stored = Some(copy.clone());
        Some(copy)
    }
}
