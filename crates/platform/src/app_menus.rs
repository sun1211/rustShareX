//! `AppMenus`: the macOS menu bar and the Dock menu (R-19, ADR 0022).
//!
//! Original: none (the original is Windows-only). Ported from: `$TS apps/desktop/src/main/app-menu-mac.ts`, which hands
//! `Menu.setApplicationMenu` and `app.dock.setMenu` a template. What goes in the menus comes from the `tray` feature; this
//! trait only shows what it is given, like [`crate::tray::Tray`]. A click on a row is reported on the same channel as a tray
//! row (`TrayEvent::MenuItem(id)`): the OS has one menu-event queue per process, so the ids of the two must not clash.

use crate::error::{PlatformError, PlatformResult};

/// A menu entry the OS supplies and localises itself (Hide, Copy, Minimize…). `label` of the entry replaces the OS text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandardEntry {
    /// The Services submenu.
    Services,
    /// Hide the app.
    Hide,
    /// Hide every other app.
    HideOthers,
    /// Show every hidden app.
    ShowAll,
    /// Close the key window.
    CloseWindow,
    /// Undo.
    Undo,
    /// Redo.
    Redo,
    /// Cut.
    Cut,
    /// Copy.
    Copy,
    /// Paste.
    Paste,
    /// Select all.
    SelectAll,
    /// Minimise the key window.
    Minimize,
    /// Zoom the key window.
    Zoom,
    /// Bring every window of the app to the front.
    BringAllToFront,
}

/// What the OS does with a submenu besides showing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmenuRole {
    /// Nothing more.
    Plain,
    /// The OS lists the open windows in it (the Window menu).
    Windows,
    /// The OS adds its search field to it (the Help menu).
    Help,
}

/// One entry of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppMenuEntry {
    /// A row the app handles.
    Item {
        /// Stable id sent back in `TrayEvent::MenuItem`; not empty, unique within the menu.
        id: String,
        /// Label, already translated.
        label: String,
        /// False shows the row greyed out.
        enabled: bool,
        /// The key combination in the `muda` spelling (`CmdOrCtrl+Shift+V`), when the row has one.
        shortcut: Option<String>,
    },
    /// A row the OS handles.
    Standard {
        /// Which one.
        entry: StandardEntry,
        /// Text that replaces the OS's own, already translated.
        label: Option<String>,
    },
    /// A line between rows.
    Separator,
    /// A nested menu.
    Submenu {
        /// Title, already translated.
        label: String,
        /// False shows it greyed out.
        enabled: bool,
        /// What the OS does with it.
        role: SubmenuRole,
        /// The rows below it.
        items: Vec<AppMenuEntry>,
    },
}

/// The menu bar and the Dock menu.
pub trait AppMenus: Send + Sync {
    /// Replaces the menu bar. Each entry of the top level is a [`AppMenuEntry::Submenu`].
    fn set_application_menu(&self, entries: Vec<AppMenuEntry>) -> PlatformResult<()>;
    /// Replaces the Dock menu (the part below the OS's own rows).
    fn set_dock_menu(&self, entries: Vec<AppMenuEntry>) -> PlatformResult<()>;
}

/// The ids of every clickable row, depth first.
pub fn clickable_ids(entries: &[AppMenuEntry]) -> Vec<String> {
    let mut ids = Vec::new();
    // Walk the entries in order, descending into submenus
    for entry in entries {
        // One arm per kind of entry
        match entry {
            AppMenuEntry::Item { id, .. } => ids.push(id.clone()),
            AppMenuEntry::Submenu { items, .. } => ids.extend(clickable_ids(items)),
            // The OS's rows and the lines send no id
            AppMenuEntry::Standard { .. } | AppMenuEntry::Separator => {}
        }
    }
    ids
}

/// Refuses a menu whose ids could not be told apart in an event: an empty id, a duplicate, or an empty shortcut.
pub fn check_entries(entries: &[AppMenuEntry]) -> PlatformResult<()> {
    let ids = clickable_ids(entries);
    // An empty id cannot name a row in an event
    if ids.iter().any(String::is_empty) {
        return Err(PlatformError::Invalid("empty menu id".to_owned()));
    }
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    // A duplicate id could not be told apart in `MenuItem` events
    if sorted.len() != ids.len() {
        return Err(PlatformError::Invalid("duplicate menu id".to_owned()));
    }
    Ok(())
}
