//! `AppMenus`: the state of the menu bar and the Dock menu lives in [`NativeAppMenus`], which is `Send + Sync` and needs no
//! display. [`AppMenusHost`] turns that state into the real `muda` menus; it must be created and used on the main thread
//! (a macOS rule of AppKit, which `muda` enforces). Only macOS has a menu bar and a Dock: on the other systems the host keeps
//! the state and shows nothing. Original: none (R-19, ADR 0022).
//!
//! Clicks need no code here: `muda` has one process-wide menu-event handler, which `TrayHost::new` installs and which
//! turns every chosen row, of any menu, into `TrayEvent::MenuItem(id)`.

use crate::app_menus::{AppMenuEntry, AppMenus, check_entries};
use crate::error::PlatformResult;
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Default)]
struct Model {
    application: Vec<AppMenuEntry>,
    dock: Vec<AppMenuEntry>,
    // Set by a `set_*` call, cleared when the host built the menu from it
    application_changed: bool,
    dock_changed: bool,
}

/// The menu state shared between the app and the host.
#[derive(Clone, Default)]
pub struct NativeAppMenus {
    model: Arc<Mutex<Model>>,
}

fn lock(model: &Mutex<Model>) -> MutexGuard<'_, Model> {
    // Plain data; a poisoned lock is still usable
    model.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl NativeAppMenus {
    /// No menus yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The menu bar set last.
    pub fn application(&self) -> Vec<AppMenuEntry> {
        lock(&self.model).application.clone()
    }

    /// The Dock menu set last.
    pub fn dock(&self) -> Vec<AppMenuEntry> {
        lock(&self.model).dock.clone()
    }

    /// Takes the menus set since the last call (`None` for one that did not change); the host calls it on the UI thread.
    pub fn take_changes(&self) -> (Option<Vec<AppMenuEntry>>, Option<Vec<AppMenuEntry>>) {
        let mut model = lock(&self.model);
        let application = std::mem::take(&mut model.application_changed).then(|| model.application.clone());
        let dock = std::mem::take(&mut model.dock_changed).then(|| model.dock.clone());
        (application, dock)
    }
}

impl AppMenus for NativeAppMenus {
    fn set_application_menu(&self, entries: Vec<AppMenuEntry>) -> PlatformResult<()> {
        // A menu whose ids cannot be told apart is refused and the old one stays
        check_entries(&entries)?;
        let mut model = lock(&self.model);
        model.application = entries;
        model.application_changed = true;
        Ok(())
    }

    fn set_dock_menu(&self, entries: Vec<AppMenuEntry>) -> PlatformResult<()> {
        // The same refusal as the menu bar: ids that cannot be told apart keep the old menu
        check_entries(&entries)?;
        let mut model = lock(&self.model);
        model.dock = entries;
        model.dock_changed = true;
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod mac {
    //! The `muda` side: entries to NSMenu items.

    use super::NativeAppMenus;
    use crate::app_menus::{AppMenuEntry, StandardEntry, SubmenuRole};
    use crate::error::{PlatformError, PlatformResult};
    use muda::accelerator::Accelerator;
    use muda::{ContextMenu, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
    use std::cell::RefCell;

    /// The real menus (main thread only).
    pub struct AppMenusHost {
        state: NativeAppMenus,
        // The installed menus, kept so the OS keeps showing them; a new one replaces the old one after it is installed
        application: RefCell<Option<Menu>>,
        dock: RefCell<Option<Menu>>,
    }

    /// Where entries are appended (the menu bar or a submenu).
    trait Append {
        fn add(&self, item: &dyn IsMenuItem) -> PlatformResult<()>;
    }

    impl Append for Menu {
        fn add(&self, item: &dyn IsMenuItem) -> PlatformResult<()> {
            self.append(item)
                .map_err(|e| PlatformError::Io(format!("app menu: {e}")))
        }
    }

    impl Append for Submenu {
        fn add(&self, item: &dyn IsMenuItem) -> PlatformResult<()> {
            self.append(item)
                .map_err(|e| PlatformError::Io(format!("app menu: {e}")))
        }
    }

    /// The OS's own row for a standard entry; `label` replaces its text.
    fn standard(entry: StandardEntry, label: Option<&str>) -> PredefinedMenuItem {
        // One arm per entry
        match entry {
            StandardEntry::Services => PredefinedMenuItem::services(label),
            StandardEntry::Hide => PredefinedMenuItem::hide(label),
            StandardEntry::HideOthers => PredefinedMenuItem::hide_others(label),
            StandardEntry::ShowAll => PredefinedMenuItem::show_all(label),
            StandardEntry::CloseWindow => PredefinedMenuItem::close_window(label),
            StandardEntry::Undo => PredefinedMenuItem::undo(label),
            StandardEntry::Redo => PredefinedMenuItem::redo(label),
            StandardEntry::Cut => PredefinedMenuItem::cut(label),
            StandardEntry::Copy => PredefinedMenuItem::copy(label),
            StandardEntry::Paste => PredefinedMenuItem::paste(label),
            StandardEntry::SelectAll => PredefinedMenuItem::select_all(label),
            StandardEntry::Minimize => PredefinedMenuItem::minimize(label),
            StandardEntry::Zoom => PredefinedMenuItem::zoom(label),
            StandardEntry::BringAllToFront => PredefinedMenuItem::bring_all_to_front(label),
        }
    }

    /// Appends `entries` to `target`; the submenus that need an OS role are collected in `roles` (the OS accepts a role only
    /// after the menu is installed).
    fn append_entries(
        target: &dyn Append,
        entries: &[AppMenuEntry],
        roles: &mut Vec<(SubmenuRole, Submenu)>,
    ) -> PlatformResult<()> {
        // One muda item per entry, submenus recursively
        for entry in entries {
            // One arm per kind of entry
            match entry {
                AppMenuEntry::Item {
                    id,
                    label,
                    enabled,
                    shortcut,
                } => {
                    // A shortcut that does not parse is a mistake in the table: say so rather than drop it
                    let accelerator = match shortcut {
                        Some(text) => Some(text.parse::<Accelerator>().map_err(|e| {
                            PlatformError::Invalid(format!("shortcut {text:?} of {id}: {e}"))
                        })?),
                        None => None,
                    };
                    let item = MenuItem::with_id(id.as_str(), label, *enabled, accelerator);
                    target.add(&item)?;
                }
                AppMenuEntry::Standard { entry, label } => {
                    target.add(&standard(*entry, label.as_deref()))?;
                }
                AppMenuEntry::Separator => target.add(&PredefinedMenuItem::separator())?,
                AppMenuEntry::Submenu {
                    label,
                    enabled,
                    role,
                    items,
                } => {
                    let sub = Submenu::new(label, *enabled);
                    append_entries(&sub, items, roles)?;
                    target.add(&sub)?;
                    // The role is applied once the menu bar is installed
                    if *role != SubmenuRole::Plain {
                        roles.push((*role, sub));
                    }
                }
            }
        }
        Ok(())
    }

    impl AppMenusHost {
        /// A host for `state`; nothing is shown until [`AppMenusHost::sync`].
        pub fn new(state: &NativeAppMenus) -> Self {
            Self {
                state: state.clone(),
                application: RefCell::new(None),
                dock: RefCell::new(None),
            }
        }

        /// Builds and installs the menus that changed since the last call.
        pub fn sync(&self) -> PlatformResult<()> {
            let (application, dock) = self.state.take_changes();
            // The menu bar first: the Dock menu does not depend on it
            let bar = application.map(|entries| self.install_application(&entries));
            let dock = dock.map(|entries| self.install_dock(&entries));
            // Both are tried; the first failure is reported
            bar.unwrap_or(Ok(())).and(dock.unwrap_or(Ok(())))
        }

        fn install_application(&self, entries: &[AppMenuEntry]) -> PlatformResult<()> {
            let menu = Menu::new();
            let mut roles = Vec::new();
            append_entries(&menu, entries, &mut roles)?;
            // The new bar goes in before the old one is dropped, so the bar is never empty
            menu.init_for_nsapp();
            // The Window and Help roles need the menu to be installed
            for (role, sub) in roles {
                // One arm per role
                match role {
                    SubmenuRole::Windows => sub.set_as_windows_menu_for_nsapp(),
                    SubmenuRole::Help => sub.set_as_help_menu_for_nsapp(),
                    SubmenuRole::Plain => {}
                }
            }
            *self.application.borrow_mut() = Some(menu);
            Ok(())
        }

        fn install_dock(&self, entries: &[AppMenuEntry]) -> PlatformResult<()> {
            let menu = Menu::new();
            let mut roles = Vec::new();
            append_entries(&menu, entries, &mut roles)?;
            // AppKit asks the application delegate for this menu when the Dock icon is opened
            crate::native::macos::dock_menu::set_dock_menu(menu.ns_menu())
                .map_err(|e| PlatformError::Io(format!("dock menu: {e}")))?;
            *self.dock.borrow_mut() = Some(menu);
            Ok(())
        }
    }
}

#[cfg(target_os = "macos")]
pub use mac::AppMenusHost;

/// Without a menu bar and a Dock the host only keeps the state.
#[cfg(not(target_os = "macos"))]
pub struct AppMenusHost {
    state: NativeAppMenus,
}

#[cfg(not(target_os = "macos"))]
impl AppMenusHost {
    /// A host for `state`.
    pub fn new(state: &NativeAppMenus) -> Self {
        Self { state: state.clone() }
    }

    /// Takes the changes and shows nothing: this system has no menu bar of the app and no Dock.
    pub fn sync(&self) -> PlatformResult<()> {
        let _ = self.state.take_changes();
        Ok(())
    }
}
