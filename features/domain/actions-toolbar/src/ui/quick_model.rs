//! What the quick task menu editor shows and does (S-SHELL-13). Ported from `$TS quick-task-editor.tsx`. Every change is
//! saved at once.

use crate::services::ToolbarHub;
use std::sync::Arc;
use sx_contracts::flags::{AFTER_CAPTURE_NAMES, AFTER_UPLOAD_NAMES, AfterCaptureTasks, AfterUploadTasks};
use sx_kernel::i18n::I18n;
use sx_menu_model::{
    QUICK_TASK_CAPTURE_CHOICES, QuickTask, build_quick_task, job_title, move_quick_task,
    quick_task_row_title, quick_task_summary, remove_quick_task, replace_quick_task,
};

/// What the user asked for in the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickAction {
    /// Add a task.
    Add,
    /// Edit the selected task.
    Edit,
    /// Remove the selected task.
    Remove,
    /// Move up.
    Up,
    /// Move down.
    Down,
    /// Ask to reset.
    Reset,
    /// A row was selected.
    Select(usize),
    /// Close the window.
    Close,
    /// The menu text of the draft changed.
    Name(String),
    /// An after-capture box of the draft changed.
    Capture(u32, bool),
    /// An after-upload box of the draft changed.
    Upload(u32, bool),
    /// Save the draft.
    Save,
    /// Drop the draft.
    Cancel,
    /// Reset confirmed.
    ConfirmReset,
    /// Reset declined.
    DeclineReset,
}

impl QuickAction {
    /// The answer of the reset confirmation: button 1 resets, anything else declines.
    pub fn from_confirm(button: usize) -> Self {
        // Only the second button resets
        if button == 1 {
            Self::ConfirmReset
        } else {
            Self::DeclineReset
        }
    }
}

/// What a frame does after applying the actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Followup {
    /// The window stays.
    Stay,
    /// The window closes.
    Close,
}

/// A row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowView {
    /// Stable id.
    pub id: String,
    /// The title line.
    pub label: String,
    /// The summary line under it.
    pub detail: String,
}

/// A checkbox of the draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxView {
    /// Stable id.
    pub id: String,
    /// Readable task name.
    pub label: String,
    /// Ticked.
    pub on: bool,
    /// The flag bit.
    pub bits: u32,
}

/// The item editor overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftView {
    /// "Add quick task" or "Edit quick task".
    pub title: String,
    /// What to choose.
    pub subtitle: String,
    /// The menu text field label.
    pub name_label: String,
    /// The menu text hint.
    pub name_hint: String,
    /// The menu text.
    pub name: String,
    /// Column titles.
    pub column_titles: [String; 2],
    /// After-capture boxes.
    pub captures: Vec<BoxView>,
    /// After-upload boxes.
    pub uploads: Vec<BoxView>,
    /// Cancel and Save texts.
    pub buttons: [String; 2],
}

/// The reset confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmView {
    /// Title.
    pub title: String,
    /// Text.
    pub text: String,
    /// Cancel and Reset texts.
    pub buttons: [String; 2],
}

/// What the editor shows.
#[derive(Debug, Clone, PartialEq)]
pub struct QuickView {
    /// Window title.
    pub title: String,
    /// Texts: Add, Edit, Remove, Up, Down, Reset, list name, hint, Close.
    pub texts: [String; 9],
    /// The rows.
    pub rows: Vec<RowView>,
    /// The selected row.
    pub selected: Option<usize>,
    /// Edit and Remove need a selection.
    pub selection_enabled: bool,
    /// Up needs a selected row that is not the first.
    pub up_enabled: bool,
    /// Down needs a selected row that is not the last.
    pub down_enabled: bool,
    /// The item editor, while adding or editing.
    pub draft: Option<DraftView>,
    /// The reset confirmation, once Reset was pressed.
    pub confirm: Option<ConfirmView>,
}

/// The task being added or edited.
struct Draft {
    index: i64,
    name: String,
    capture: AfterCaptureTasks,
    upload: AfterUploadTasks,
}

/// The editor's state.
pub struct QuickState {
    hub: Arc<ToolbarHub>,
    items: Vec<QuickTask>,
    selected: i64,
    draft: Option<Draft>,
    confirm: bool,
}

impl QuickState {
    /// An editor over the saved tasks.
    pub fn new(hub: Arc<ToolbarHub>) -> Self {
        let items = hub.quick.list();
        Self {
            hub,
            items,
            selected: -1,
            draft: None,
            confirm: false,
        }
    }

    /// Reads the saved tasks again (the window was opened anew).
    pub fn reload(&mut self) {
        self.items = self.hub.quick.list();
        self.selected = -1;
        self.draft = None;
        self.confirm = false;
    }

    /// Closes the window.
    pub fn close(&self) {
        self.hub.set_quick_editor(false);
    }

    /// The last index of the list.
    fn last(&self) -> i64 {
        i64::try_from(self.items.len()).unwrap_or(i64::MAX) - 1
    }

    /// Saves `next` and selects `select`.
    fn commit(&mut self, next: Vec<QuickTask>, select: i64) {
        self.items = next.clone();
        self.selected = select;
        self.hub.quick.save(next);
    }

    /// What to draw now.
    pub fn view(&self, i18n: &I18n) -> QuickView {
        let t = |key: &str| i18n.tr(key);
        let rows = self.items.iter().enumerate().map(|(i, q)| row(i, q)).collect();
        QuickView {
            title: t("quick-title"),
            texts: [
                t("quick-add"),
                t("quick-edit"),
                t("quick-remove"),
                t("quick-up"),
                t("quick-down"),
                t("quick-reset"),
                t("quick-list"),
                t("quick-hint"),
                t("quick-close"),
            ],
            rows,
            selected: usize::try_from(self.selected).ok(),
            selection_enabled: self.selected >= 0,
            up_enabled: self.selected >= 1,
            down_enabled: self.selected >= 0 && self.selected < self.last(),
            draft: self.draft.as_ref().map(|d| draft_view(d, i18n)),
            confirm: self.confirm.then(|| ConfirmView {
                title: t("quick-reset-title"),
                text: t("quick-reset-text"),
                buttons: [t("quick-cancel"), t("quick-reset-button")],
            }),
        }
    }

    /// Applies one action.
    pub fn apply(&mut self, action: QuickAction) -> Followup {
        // Each action edits the list, the draft or the confirmation
        match action {
            QuickAction::Add => self.edit(-1),
            QuickAction::Edit => self.edit(self.selected),
            QuickAction::Remove => self.commit(remove_quick_task(&self.items, self.selected), -1),
            QuickAction::Up => self.shift(-1),
            QuickAction::Down => self.shift(1),
            QuickAction::Reset => self.confirm = true,
            QuickAction::Select(index) => self.selected = i64::try_from(index).unwrap_or(-1),
            QuickAction::Close => return Followup::Close, // Close needs no state change
            QuickAction::Name(name) => self.change(|d| d.name = name),
            QuickAction::Capture(bits, on) => {
                self.change(|d| d.capture.set(AfterCaptureTasks::from_bits_truncate(bits), on))
            }
            QuickAction::Upload(bits, on) => {
                self.change(|d| d.upload.set(AfterUploadTasks::from_bits_truncate(bits), on))
            }
            QuickAction::Save => self.save(),
            QuickAction::Cancel => self.draft = None,
            QuickAction::ConfirmReset => self.reset(),
            QuickAction::DeclineReset => self.confirm = false,
        }
        Followup::Stay
    }

    /// Changes the open draft.
    fn change(&mut self, f: impl FnOnce(&mut Draft)) {
        // Nothing to change without a draft
        if let Some(draft) = self.draft.as_mut() {
            f(draft);
        }
    }

    /// Opens the item editor for row `index`; an index outside the list starts a new task.
    fn edit(&mut self, index: i64) {
        let task = usize::try_from(index).ok().and_then(|i| self.items.get(i));
        self.draft = Some(match task {
            Some(q) => Draft {
                index,
                name: q.name.clone().unwrap_or_default(),
                capture: q.after_capture,
                upload: q.after_upload,
            },
            None => Draft {
                index: -1,
                name: String::new(),
                capture: AfterCaptureTasks::empty(),
                upload: AfterUploadTasks::empty(),
            },
        });
    }

    /// Saves the draft: appended when new, replacing its row when edited.
    fn save(&mut self) {
        // Nothing to save without a draft
        let Some(draft) = self.draft.take() else {
            return;
        };
        let item = build_quick_task(&draft.name, draft.capture, draft.upload);
        // a new draft selects the appended row, an edit keeps its row
        let select = if draft.index < 0 {
            self.last() + 1
        } else {
            draft.index
        };
        self.commit(replace_quick_task(&self.items, draft.index, item), select);
    }

    /// Restores the defaults.
    fn reset(&mut self) {
        self.confirm = false;
        self.items = self.hub.quick.reset();
        self.selected = -1;
    }

    /// Moves the selected row by `delta` when the move is allowed.
    fn shift(&mut self, delta: i64) {
        let target = self.selected + delta;
        // The first row cannot go up, the last cannot go down
        if self.selected < 0 || target < 0 || target > self.last() {
            return;
        }
        self.commit(move_quick_task(&self.items, self.selected, delta), target);
    }
}

/// The row of one task: its title and summary.
fn row(index: usize, q: &QuickTask) -> RowView {
    RowView {
        id: format!("s-qt-row-{index}"),
        label: quick_task_row_title(q),
        detail: quick_task_summary(q),
    }
}

/// The item editor of a draft.
fn draft_view(d: &Draft, i18n: &I18n) -> DraftView {
    // Every checkbox and the texts of the draft
    let t = |key: &str| i18n.tr(key);
    let captures = QUICK_TASK_CAPTURE_CHOICES
        .iter()
        .map(|c| {
            boxed(
                "capture",
                AFTER_CAPTURE_NAMES.as_slice(),
                c.bits(),
                d.capture.bits(),
            )
        })
        .collect();
    let uploads = (0..AFTER_UPLOAD_NAMES.len())
        .map(|bit| boxed("upload", AFTER_UPLOAD_NAMES.as_slice(), 1 << bit, d.upload.bits()))
        .collect();
    DraftView {
        // the title follows add or edit mode
        title: t(if d.index < 0 {
            "quick-add-title"
        } else {
            "quick-edit-title"
        }),
        subtitle: t("quick-choose"),
        name_label: t("quick-menu-text"),
        name_hint: t("quick-menu-hint"),
        name: d.name.clone(),
        column_titles: [t("quick-after-capture"), t("quick-after-upload")],
        captures,
        uploads,
        buttons: [t("quick-cancel"), t("quick-save")],
    }
}

/// The checkbox of the flag `bits`, ticked when `current` holds it.
fn boxed(kind: &str, names: &[&str], bits: u32, current: u32) -> BoxView {
    let name = names
        .get(bits.trailing_zeros() as usize)
        .copied()
        .unwrap_or_default();
    BoxView {
        id: format!("s-qt-{kind}-{name}"),
        label: job_title(name),
        on: current & bits != 0,
        bits,
    }
}
