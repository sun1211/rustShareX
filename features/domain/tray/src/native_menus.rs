//! The macOS menu bar and the Dock menu as the platform shows them (R-19).
//!
//! Original: none (the original is Windows-only). Ported from: `$TS apps/desktop/src/main/app-menu-mac.ts`
//! (`buildApplicationMenuTemplate`, `buildDockMenuTemplate`). The models of [`crate::app_menu`] and [`crate::dock`] hold what
//! the app decides (the labels, the order, what a row does). This file adds what the platform needs on top: the shortcuts, the
//! entries the OS supplies itself (Services, Hide, Close Window, Window), and the mapping of rows to
//! [`sx_platform::app_menus::AppMenuEntry`] with the translations applied. The action of every row stays in a side table so a
//! chosen row id can be run.

use std::collections::HashMap;

use sx_menu_model::{LabelArgs, MenuAction, MenuNode};
use sx_platform::app_menus::{AppMenuEntry, StandardEntry, SubmenuRole};

use crate::app_menu::build_application_menu;
use crate::dock::build_dock_menu;
use crate::menu::{CHECK_MARK, label_of};

/// The key combinations of the rows that have one (`muda` spelling; `CmdOrCtrl` is ⌘ on macOS), by row id.
const SHORTCUTS: [(&str, &str); 4] = [
    ("app:settings", "CmdOrCtrl+,"),
    ("app:quit", "CmdOrCtrl+Q"),
    ("file:upload", "CmdOrCtrl+U"),
    ("file:clipboard", "CmdOrCtrl+Shift+V"),
];

/// The shortcut of the row `id`, when it has one.
pub fn shortcut_of(id: &str) -> Option<&'static str> {
    SHORTCUTS
        .iter()
        .find_map(|(row, keys)| (*row == id).then_some(*keys))
}

/// Both menus, and the action each leaf row runs.
#[derive(Debug, Default)]
pub struct NativeMenus {
    /// The menu bar: ShareX, File, Capture, Tools, Window, Help (no Edit: see [`native_menus`]).
    pub application: Vec<AppMenuEntry>,
    /// The Dock menu.
    pub dock: Vec<AppMenuEntry>,
    /// Leaf row id to its menu action (the rows of Capture, Tools and Recent are the tray's own and share its ids).
    pub actions: HashMap<String, MenuAction>,
}

impl NativeMenus {
    /// The action of a chosen row id (`None` for submenus, the OS's rows and unknown ids).
    pub fn action_of(&self, id: &str) -> Option<&MenuAction> {
        self.actions.get(id)
    }
}

/// A translated label of a model row.
type Translate<'a> = &'a dyn Fn(&str, Option<&LabelArgs>) -> String;

/// Maps `nodes` to entries; leaves record their action in `actions`. Hidden rows are left out, and so are the separators
/// that would then lead, trail or double up.
fn entries_of(
    nodes: &[MenuNode],
    translate: Translate<'_>,
    actions: &mut HashMap<String, MenuAction>,
) -> Vec<AppMenuEntry> {
    let mut out: Vec<AppMenuEntry> = Vec::new();
    // Visit each node in order
    for node in nodes {
        // One arm per kind of node
        match node {
            MenuNode::Separator { .. } => {
                // A line first in a menu or right after another one shows nothing useful
                if !matches!(out.last(), None | Some(AppMenuEntry::Separator)) {
                    out.push(AppMenuEntry::Separator);
                }
            }
            MenuNode::Item(item) if item.hidden => {}
            MenuNode::Item(item) => {
                actions.insert(item.id.clone(), item.action.clone());
                // A checked entry shows the check mark in front of its label, as in the tray
                let mark = if item.checked == Some(true) {
                    CHECK_MARK
                } else {
                    ""
                };
                out.push(AppMenuEntry::Item {
                    id: item.id.clone(),
                    label: format!(
                        "{mark}{}",
                        label_of(translate, &item.label, item.literal, item.args.as_ref())
                    ),
                    enabled: !item.disabled,
                    shortcut: shortcut_of(&item.id).map(str::to_owned),
                });
            }
            MenuNode::Submenu(sub) => out.push(AppMenuEntry::Submenu {
                label: label_of(translate, &sub.label, sub.literal, sub.args.as_ref()),
                enabled: !sub.disabled,
                role: SubmenuRole::Plain,
                items: entries_of(&sub.items, translate, actions),
            }),
        }
    }
    // No line at the end either
    if matches!(out.last(), Some(AppMenuEntry::Separator)) {
        out.pop();
    }
    out
}

/// A row the OS supplies, with its own text.
fn standard(entry: StandardEntry) -> AppMenuEntry {
    AppMenuEntry::Standard { entry, label: None }
}

/// The Window menu: the standard window commands; the OS lists the open windows in it.
fn window_menu(translate: Translate<'_>) -> AppMenuEntry {
    AppMenuEntry::Submenu {
        label: translate("appMenu.window", None),
        enabled: true,
        role: SubmenuRole::Windows,
        items: vec![
            standard(StandardEntry::Minimize),
            standard(StandardEntry::Zoom),
            AppMenuEntry::Separator,
            standard(StandardEntry::BringAllToFront),
        ],
    }
}

/// The entries the OS supplies for the app menu, in front of Quit: Services, then Hide, Hide Others and Show All.
fn app_standard_group(translate: Translate<'_>) -> Vec<AppMenuEntry> {
    vec![
        standard(StandardEntry::Services),
        AppMenuEntry::Separator,
        AppMenuEntry::Standard {
            entry: StandardEntry::Hide,
            label: Some(translate("appMenu.hide", None)),
        },
        standard(StandardEntry::HideOthers),
        standard(StandardEntry::ShowAll),
        AppMenuEntry::Separator,
    ]
}

/// Both menus for the tray tree `tray_nodes`; `translate` turns a label key (and its placeholder values) into text.
pub fn native_menus(tray_nodes: &[MenuNode], translate: Translate<'_>) -> NativeMenus {
    let mut actions = HashMap::new();
    let mut application = Vec::new();
    // The top-level menus of the model, each wrapped with what the OS adds to it
    for node in &build_application_menu(tray_nodes) {
        // The model's top level holds only submenus
        let MenuNode::Submenu(sub) = node else {
            continue;
        };
        let mut items = entries_of(&sub.items, translate, &mut actions);
        let mut role = SubmenuRole::Plain;
        // Which menu this is decides what goes around its rows
        match sub.id.as_str() {
            "app" => {
                // Services, Hide, Hide Others and Show All sit in front of Quit
                let quit = items
                    .iter()
                    .position(|e| matches!(e, AppMenuEntry::Item { id, .. } if id == "app:quit"))
                    .unwrap_or(items.len());
                items.splice(quit..quit, app_standard_group(translate));
            }
            "file" => {
                // Close Window closes the key window, as in every Mac app
                items.push(AppMenuEntry::Separator);
                items.push(standard(StandardEntry::CloseWindow));
            }
            // The OS adds its search field to the Help menu
            "help" => role = SubmenuRole::Help,
            // Capture and Tools are the tray's trees as they are
            _ => {}
        }
        application.push(AppMenuEntry::Submenu {
            label: label_of(translate, &sub.label, sub.literal, sub.args.as_ref()),
            enabled: !sub.disabled,
            role,
            items,
        });
        // Window follows Tools (design 13 §S-NEW-05). The Edit menu of the spec is left out on purpose: the window toolkit
        // (`winit`) has no `copy:` / `paste:` responder, so a menu with Cut, Copy and Paste on ⌘X, ⌘C and ⌘V would take the
        // key presses before the text fields see them and copy and paste would stop working (see ADR 0022)
        if sub.id == "tools" {
            application.push(window_menu(translate));
        }
    }
    let dock = entries_of(&build_dock_menu(tray_nodes), translate, &mut actions);
    NativeMenus {
        application,
        dock,
        actions,
    }
}
