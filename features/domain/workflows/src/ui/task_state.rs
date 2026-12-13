//! Memory of the task settings window: the chosen page, the chosen list rows and the overlay on show.
//!
//! The overlays edit a draft, so nothing reaches the settings before Save (S-SET-02a/b/c). Ported from:
//! `$TS packages/ui-dom/src/settings/task/task.tsx` and `editors.tsx` (component state).

use crate::task::programs::ProgramError;
use sx_sharex_json::Value;

/// The overlay on show.
#[derive(Clone, Debug, PartialEq)]
pub enum Overlay {
    /// S-SET-02a: add (`index` is `None`) or edit an action.
    Program {
        /// The document path of the list.
        path: String,
        /// The row edited.
        index: Option<usize>,
        /// The draft.
        program: Value,
        /// What Save found wrong.
        error: Option<ProgramError>,
    },
    /// S-SET-02b: add or edit a watch folder.
    Watch {
        /// The document path of the list.
        path: String,
        /// The row edited.
        index: Option<usize>,
        /// The draft.
        watch: Value,
    },
    /// S-SET-02c: the toast buttons as a draft list of actions.
    Buttons {
        /// The document path of the list.
        path: String,
        /// The draft actions in order.
        draft: Vec<String>,
        /// The chosen row.
        selected: Option<usize>,
        /// The add menu is open.
        adding: bool,
    },
    /// S-SET-02d: the toolbar customisation dialog on a draft of the stored toolbar.
    Toolbar {
        /// The document path of the toolbar list.
        path: String,
        /// The draft items.
        draft: sx_editor_core::Draft,
    },
    /// Review RF-24: a new or changed program waits for the user's approval.
    Approve {
        /// The document path of the list.
        path: String,
        /// The whole list to save when approved.
        list: Value,
        /// The names of the new or changed programs.
        names: Vec<String>,
    },
}

/// What the window remembers between frames.
#[derive(Clone, Debug, Default)]
pub struct TaskState {
    /// The page on show (`t-…`); empty until the first frame picks the first page.
    pub selected: String,
    /// The overlay on show.
    pub overlay: Option<Overlay>,
    /// The chosen row of the list editor on the page.
    pub row: Option<usize>,
    /// The uploader box of the filters editor.
    pub filter_uploader: String,
    /// The extensions box of the filters editor.
    pub filter_extensions: String,
    /// The path of the setting whose Browse… button was pressed; the window answers it with a file dialog.
    pub pick: Option<String>,
}

impl TaskState {
    /// Shows a page; the list selection of the previous page is forgotten.
    pub fn go_to(&mut self, page: String) {
        self.selected = page;
        self.row = None;
    }
}

/// One thing the user asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum TaskAction {
    /// The setting at the document path takes the value.
    Set {
        /// The document path.
        path: String,
        /// The new value.
        value: Value,
    },
    /// The user approved a new or changed program (review RF-24): the list is saved without asking again.
    Approved {
        /// The document path.
        path: String,
        /// The list.
        value: Value,
    },
    /// A button asked for a host command (`ffmpeg-options`, …).
    Run(&'static str),
}
