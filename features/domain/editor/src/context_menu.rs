//! The canvas context menu (Original: `EditorContextMenu`): undo / redo, delete, flatten, cut / copy / paste, duplicate,
//! z-order and the toolbar toggle.
//!
//! Ported from `$TS packages/ui-dom/src/editor/interactions/context-menu.tsx`.

use crate::keys::platform_shortcut;

/// What the menu depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContextMenuState {
    /// Undo is possible.
    pub can_undo: bool,
    /// Redo is possible.
    pub can_redo: bool,
    /// An annotation is selected.
    pub has_selection: bool,
    /// The picture has annotations.
    pub has_annotations: bool,
    /// Something can be pasted.
    pub can_paste: bool,
    /// The toolbars are hidden.
    pub toolbars_hidden: bool,
}

/// One row of the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuEntry {
    /// A command.
    Item {
        /// The command id.
        id: &'static str,
        /// The translation key of the label.
        label: &'static str,
        /// The icon name (Original: `EditorIcons`).
        icon: &'static str,
        /// The shortcut hint as this OS writes it; empty for none.
        shortcut: String,
        /// The command does not apply right now.
        disabled: bool,
    },
    /// A separator line.
    Separator {
        /// Stable id.
        id: &'static str,
    },
}

/// The icon and the shortcut hint of a command (Original: `EditorContextMenu` input gestures).
const DETAILS: [(&str, &str, &str, &str); 14] = [
    ("undo", "editor-menu-undo", "undo-2", "Ctrl+Z"),
    ("redo", "editor-menu-redo", "redo-2", "Ctrl+Y"),
    ("delete", "editor-menu-delete", "trash-2", "Delete"),
    (
        "deleteAll",
        "editor-menu-deleteAll",
        "brush-cleaning",
        "Shift+Delete",
    ),
    ("flatten", "editor-menu-flatten", "layers-2", "Ctrl+Shift+F"),
    ("cut", "editor-menu-cut", "scissors", "Ctrl+X"),
    ("copy", "editor-menu-copy", "clipboard", "Ctrl+C"),
    ("paste", "editor-menu-paste", "clipboard-paste", "Ctrl+V"),
    ("duplicate", "editor-menu-duplicate", "copy-plus", "Ctrl+D"),
    (
        "bringToFront",
        "editor-menu-bringToFront",
        "bring-to-front",
        "Home",
    ),
    ("bringForward", "editor-menu-bringForward", "move-up", "PageUp"),
    (
        "sendBackward",
        "editor-menu-sendBackward",
        "move-down",
        "PageDown",
    ),
    ("sendToBack", "editor-menu-sendToBack", "send-to-back", "End"),
    (
        "toggleToolbars",
        "editor-menu-hideToolbars",
        "chevrons-up-down",
        "Ctrl+H",
    ),
];

/// macOS writes Redo as ⇧⌘Z; ⌘H hides the app there, so the toolbars toggle on ⌃H.
fn mac_hint(id: &str) -> Option<&'static str> {
    match id {
        "redo" => Some("Ctrl+Shift+Z"),
        "toggleToolbars" => Some("Control+H"),
        _ => None,
    }
}

/// One command row.
fn item(id: &'static str, mac: bool, disabled: bool, label: Option<&'static str>) -> MenuEntry {
    // The details table has every id this file asks for
    let (_, default_label, icon, default_hint) = DETAILS
        .iter()
        .find(|(name, ..)| *name == id)
        .copied()
        .unwrap_or((id, id, "", ""));
    // macOS has its own hints for a few commands
    let hint = if mac {
        mac_hint(id).unwrap_or(default_hint)
    } else {
        default_hint
    };
    MenuEntry::Item {
        id,
        label: label.unwrap_or(default_label),
        icon,
        shortcut: platform_shortcut(hint, mac),
        disabled,
    }
}

/// The entries in the design's order, with the ones that do not apply right now disabled.
#[must_use]
pub fn context_menu_entries(state: ContextMenuState, mac: bool) -> Vec<MenuEntry> {
    // Rows in the design order; a row that does not apply right now is disabled
    let sep = |id| MenuEntry::Separator { id };
    let selection = !state.has_selection;
    let annotations = !state.has_annotations;
    // The last row names what a click does
    let toggle_label = if state.toolbars_hidden {
        "editor-menu-showToolbars"
    } else {
        "editor-menu-hideToolbars"
    };
    vec![
        item("undo", mac, !state.can_undo, None),
        item("redo", mac, !state.can_redo, None),
        sep("s1"),
        item("delete", mac, selection, None),
        item("deleteAll", mac, annotations, None),
        item("flatten", mac, annotations, None),
        sep("s2"),
        item("cut", mac, selection, None),
        item("copy", mac, selection, None),
        item("paste", mac, !state.can_paste, None),
        item("duplicate", mac, selection, None),
        sep("s3"),
        item("bringToFront", mac, selection, None),
        item("bringForward", mac, selection, None),
        item("sendBackward", mac, selection, None),
        item("sendToBack", mac, selection, None),
        sep("s4"),
        item("toggleToolbars", mac, false, Some(toggle_label)),
    ]
}
