//! Popup menu rows and the open/close rules of nested popups (S-SHELL-02, menu-view).
//!
//! Original: `MenuView`. Ported from: `$TS packages/ui-dom/src/main-window/menu-view.tsx`. Pure: the rows are built
//! from the menu tree or the task menu, and the open path follows hover and click without touching egui.

use super::model::TaskMenuNode;
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_menu_model::{LabelArgs, MenuNode};

/// One row of a popup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopupRow {
    /// Stable id (the menu node id).
    pub id: String,
    /// Translated label.
    pub label: String,
    /// False greys the row out.
    pub enabled: bool,
    /// A divider.
    pub separator: bool,
    /// `Some(state)` for a check mark row.
    pub checked: Option<bool>,
    /// The row is one of a radio set.
    pub radio: bool,
    /// Nested rows; empty for a plain row.
    pub children: Vec<PopupRow>,
}

impl PopupRow {
    /// Whether the row opens a nested popup.
    pub fn is_submenu(&self) -> bool {
        !self.children.is_empty()
    }
}

/// The text of a menu label: literal text as is, else its translation with the placeholder values of the entry.
pub fn label_text(i18n: &I18n, label: &str, literal: bool, args: Option<&LabelArgs>) -> String {
    // Window titles and monitor names are already text
    if literal {
        return label.to_owned();
    }
    // Choose by the placeholder values of the label
    match args {
        // The Screenshot delay entries carry their seconds ("0", "0.5", "3")
        Some(LabelArgs::Seconds(seconds)) => i18n.tr_args(
            label,
            &[("seconds", MessageArg::Text(format!("{seconds}")))],
            None,
        ),
        None => i18n.tr(label),
    }
}

/// A row for one menu node; `None` for hidden items.
fn row_of_node(node: &MenuNode, i18n: &I18n) -> Option<PopupRow> {
    // One arm per node kind
    match node {
        MenuNode::Item(item) if item.hidden => None,
        MenuNode::Item(item) => Some(PopupRow {
            id: item.id.clone(),
            label: label_text(i18n, &item.label, item.literal, item.args.as_ref()),
            enabled: !item.disabled,
            separator: false,
            checked: item.checked,
            radio: item.radio,
            children: Vec::new(),
        }),
        MenuNode::Submenu(sub) => Some(PopupRow {
            id: sub.id.clone(),
            label: label_text(i18n, &sub.label, sub.literal, sub.args.as_ref()),
            enabled: !sub.disabled,
            separator: false,
            checked: None,
            radio: false,
            children: rows_of_menu(&sub.items, i18n),
        }),
        MenuNode::Separator { id } => Some(PopupRow {
            id: id.clone(),
            label: String::new(),
            enabled: false,
            separator: true,
            checked: None,
            radio: false,
            children: Vec::new(),
        }),
    }
}

/// The popup rows of menu nodes, hidden items left out.
pub fn rows_of_menu(nodes: &[MenuNode], i18n: &I18n) -> Vec<PopupRow> {
    nodes.iter().filter_map(|n| row_of_node(n, i18n)).collect()
}

/// The popup rows of a task menu.
pub fn rows_of_task_menu(nodes: &[TaskMenuNode]) -> Vec<PopupRow> {
    nodes
        .iter()
        .map(|n| PopupRow {
            id: n.id.clone(),
            label: n.label.clone(),
            enabled: n.enabled,
            separator: n.separator,
            checked: None,
            radio: false,
            children: rows_of_task_menu(&n.children),
        })
        .collect()
}

/// The rows at the end of an open path (`path` names the submenus entered from the root).
pub fn rows_at<'a>(root: &'a [PopupRow], path: &[String]) -> &'a [PopupRow] {
    let mut rows = root;
    // Enter one submenu per path step; an unknown step ends the walk
    for step in path {
        // One arm per case for rows at
        match rows.iter().find(|r| &r.id == step) {
            Some(row) => rows = &row.children,
            // Nothing to do for rows at
            None => return &[],
        }
    }
    rows
}

/// A hover or click on a popup row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowHover {
    /// The popup level of the row (0 = the first popup).
    pub depth: usize,
    /// The row id.
    pub id: String,
    /// Whether the row opens a nested popup.
    pub submenu: bool,
}

/// The opening a popup level is in, with the pass it was last drawn on: the same opening while the level was drawn on
/// the pass before, a new one after a gap (it closed and opens again). A level that was scrolled starts at its top
/// again on every new opening.
pub fn opening_after(previous: Option<(u64, u64)>, pass: u64) -> (u64, u64) {
    // Choose by what the last drawing was
    match previous {
        // Drawn on this pass or the one before: the opening goes on
        Some((opening, drawn)) if drawn + 1 >= pass => (opening, pass),
        // Drawn before a gap: it closed in between, so this is the next opening
        Some((opening, _)) => (opening + 1, pass),
        // Never drawn: the first opening
        None => (0, pass),
    }
}

/// The open path after the pointer entered a row: the deeper popups close, a submenu row opens its popup.
pub fn path_after_hover(path: &[String], hover: &RowHover) -> Vec<String> {
    // Everything deeper than the hovered row's own level closes
    let mut next: Vec<String> = path.iter().take(hover.depth).cloned().collect();
    // A submenu row opens its popup; a plain row leaves the path closed
    if hover.submenu {
        next.push(hover.id.clone());
    }
    next
}

/// Which navigation popup is open after the pointer entered navigation entry `hovered`.
pub fn nav_after_hover(open: Option<&str>, hovered: &str, has_popup: bool) -> Option<String> {
    // Hover alone opens nothing
    open?;
    // While a popup is open, a popup entry switches to its popup and a plain entry closes it
    has_popup.then(|| hovered.to_owned())
}
