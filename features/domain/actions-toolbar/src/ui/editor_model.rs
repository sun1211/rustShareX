//! What the toolbar editor shows and does (S-SHELL-10). Ported from `$TS actions-toolbar-editor.tsx`. Every edit is saved
//! at once, like the original.

use super::strip_model::icon_of_job;
use crate::services::ToolbarHub;
use std::sync::Arc;
use sx_kernel::i18n::I18n;
use sx_menu_model::{
    add_toolbar_job, move_toolbar_job, remove_toolbar_job, toolbar_add_choices, toolbar_row_label,
};
use sx_ui_kit::icons::Icon;

/// What the user asked for in the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorAction {
    /// The Add menu was opened or closed.
    ToggleAdd,
    /// A job (or the separator) was picked from the Add menu.
    Add(String),
    /// Remove.
    Remove,
    /// Move up.
    Up,
    /// Move down.
    Down,
    /// A row was selected.
    Select(usize),
    /// The Delete key.
    Delete,
}

/// A row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowView {
    /// Stable id.
    pub id: String,
    /// Text of the row.
    pub label: String,
    /// The glyph (a separator has none).
    pub icon: Option<Icon>,
}

/// An entry of the Add menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceView {
    /// Stable id.
    pub id: String,
    /// The job name.
    pub job: String,
    /// Readable name.
    pub label: String,
}

/// What the editor shows.
#[derive(Debug, Clone, PartialEq)]
pub struct EditorView {
    /// Window title.
    pub title: String,
    /// Texts of the toolbar buttons: Add, Remove, Up, Down and the list name.
    pub texts: [String; 5],
    /// The rows.
    pub rows: Vec<RowView>,
    /// The selected row.
    pub selected: Option<usize>,
    /// Remove needs a selection.
    pub remove_enabled: bool,
    /// Up needs a selected row that is not the first.
    pub up_enabled: bool,
    /// Down needs a selected row that is not the last.
    pub down_enabled: bool,
    /// The Add menu, shown only while open.
    pub add_menu: Option<Vec<ChoiceView>>,
}

/// The editor's state.
pub struct EditorState {
    hub: Arc<ToolbarHub>,
    list: Vec<String>,
    selected: i64,
    adding: bool,
}

impl EditorState {
    /// An editor over the saved list.
    pub fn new(hub: Arc<ToolbarHub>) -> Self {
        let list = hub.services.state().list;
        Self {
            hub,
            list,
            selected: -1,
            adding: false,
        }
    }

    /// Reads the saved list again (the window was opened anew).
    pub fn reload(&mut self) {
        self.list = self.hub.services.state().list;
        self.selected = -1;
        self.adding = false;
    }

    /// Closes the window.
    pub fn close(&self) {
        self.hub.set_editor(false);
    }

    /// Saves `next` and selects `select`.
    fn commit(&mut self, next: Vec<String>, select: i64) {
        self.list = next.clone();
        self.selected = select;
        self.hub.services.set_list(next);
    }

    /// The last index of the list.
    fn last(&self) -> i64 {
        i64::try_from(self.list.len()).unwrap_or(i64::MAX) - 1
    }

    /// What to draw now.
    pub fn view(&self, i18n: &I18n) -> EditorView {
        let rows = self.list.iter().enumerate().map(|(i, job)| row(i, job)).collect();
        EditorView {
            title: i18n.tr("toolbar-editor-title"),
            texts: [
                i18n.tr("toolbar-editor-add"),
                i18n.tr("toolbar-editor-remove"),
                i18n.tr("toolbar-editor-up"),
                i18n.tr("toolbar-editor-down"),
                i18n.tr("toolbar-editor-list"),
            ],
            rows,
            selected: usize::try_from(self.selected).ok(),
            remove_enabled: self.selected >= 0,
            up_enabled: self.selected >= 1,
            down_enabled: self.selected >= 0 && self.selected < self.last(),
            add_menu: self.adding.then(choices),
        }
    }

    /// Applies one action.
    pub fn apply(&mut self, action: EditorAction) {
        // Each action edits the list or the selection
        match action {
            EditorAction::ToggleAdd => self.adding = !self.adding,
            EditorAction::Add(job) => self.add(&job),
            EditorAction::Remove | EditorAction::Delete => self.remove(),
            EditorAction::Up => self.shift(-1),
            EditorAction::Down => self.shift(1),
            EditorAction::Select(index) => self.selected = i64::try_from(index).unwrap_or(-1),
        }
    }

    /// Adds after the selected row, or at the end.
    fn add(&mut self, job: &str) {
        self.adding = false;
        let after = usize::try_from(self.selected).ok();
        let select = after.map_or(self.last() + 1, |at| i64::try_from(at).unwrap_or(0) + 1);
        self.commit(add_toolbar_job(&self.list, job, after), select);
    }

    /// Removes the selected row; Delete does the same.
    fn remove(&mut self) {
        // Nothing selected, nothing to remove
        if self.selected < 0 {
            return;
        }
        let select = self.selected.min(self.last() - 1);
        self.commit(remove_toolbar_job(&self.list, self.selected), select);
    }

    /// Moves the selected row by `delta` when the move is allowed.
    fn shift(&mut self, delta: i64) {
        let target = self.selected + delta;
        // The first row cannot go up, the last cannot go down
        if self.selected < 0 || target < 0 || target > self.last() {
            return;
        }
        self.commit(move_toolbar_job(&self.list, self.selected, delta), target);
    }
}

/// The row of one job; a separator is the labelled rule.
fn row(index: usize, job: &str) -> RowView {
    let icon = (job != "None").then(|| icon_of_job(job));
    RowView {
        id: format!("s-te-row-{index}"),
        label: toolbar_row_label(job),
        icon,
    }
}

/// The Add menu: the separator first, then every job.
fn choices() -> Vec<ChoiceView> {
    toolbar_add_choices()
        .into_iter()
        .map(|c| ChoiceView {
            id: format!("s-te-choice-{}", c.job.row().name),
            job: c.job.row().name.to_owned(),
            label: c.label,
        })
        .collect()
}
