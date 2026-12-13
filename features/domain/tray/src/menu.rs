//! The tray menu rows: the menu-model tree mapped to what the OS tray shows (S-SHELL-04).
//!
//! Original: `TrayIconService` builds a `ContextMenuStrip` from the same menus. Ported from:
//! `$TS apps/desktop/src/main/tray-menu.ts` (`toTemplate`). The platform tray has no separator or checkbox row, so
//! separators are dropped and a checked entry gets a check-mark prefix; the action of every row stays in a side table
//! so a chosen row id can be run.

use std::collections::HashMap;

use sx_menu_model::{LabelArgs, MenuAction, MenuNode};
use sx_platform::tray::TrayMenuItem;

/// Prefix of a checked entry (the tray rows have no check state).
pub(crate) const CHECK_MARK: &str = "\u{2713} ";

/// The rows to show and the action each leaf row runs.
#[derive(Debug, Default)]
pub struct TrayRows {
    /// The rows for `Tray::set_menu`.
    pub items: Vec<TrayMenuItem>,
    /// Leaf row id to its menu action.
    pub actions: HashMap<String, MenuAction>,
}

impl TrayRows {
    /// The action of a chosen row id (`None` for submenus and unknown ids).
    pub fn action_of(&self, id: &str) -> Option<&MenuAction> {
        self.actions.get(id)
    }
}

/// Maps `nodes` to tray rows; `translate` turns a label key (and its placeholder values) into text.
pub fn to_tray_rows(nodes: &[MenuNode], translate: &dyn Fn(&str, Option<&LabelArgs>) -> String) -> TrayRows {
    let mut rows = TrayRows::default();
    rows.items = map_nodes(nodes, translate, &mut rows.actions);
    rows
}

/// The rows of one level; leaves record their action in `actions`.
fn map_nodes(
    nodes: &[MenuNode],
    translate: &dyn Fn(&str, Option<&LabelArgs>) -> String,
    actions: &mut HashMap<String, MenuAction>,
) -> Vec<TrayMenuItem> {
    let mut out = Vec::new();
    // Visit each node in order
    for node in nodes {
        // One row per visible item or submenu; separators have no tray row
        match node {
            MenuNode::Separator { .. } => {}
            MenuNode::Item(item) if item.hidden => {}
            MenuNode::Item(item) => {
                actions.insert(item.id.clone(), item.action.clone());
                // A checked entry shows the check mark in front of its label
                let mark = if item.checked == Some(true) {
                    CHECK_MARK
                } else {
                    ""
                };
                out.push(TrayMenuItem {
                    id: item.id.clone(),
                    label: format!(
                        "{mark}{}",
                        label_of(translate, &item.label, item.literal, item.args.as_ref())
                    ),
                    enabled: !item.disabled,
                    children: Vec::new(),
                });
            }
            MenuNode::Submenu(sub) => out.push(TrayMenuItem {
                id: sub.id.clone(),
                label: label_of(translate, &sub.label, sub.literal, sub.args.as_ref()),
                enabled: !sub.disabled,
                children: map_nodes(&sub.items, translate, actions),
            }),
        }
    }
    out
}

/// A label: literal text as given, otherwise translated.
pub(crate) fn label_of(
    translate: &dyn Fn(&str, Option<&LabelArgs>) -> String,
    label: &str,
    literal: bool,
    args: Option<&LabelArgs>,
) -> String {
    // Literal labels are text already
    if literal {
        return label.to_owned();
    }
    translate(label, args)
}
