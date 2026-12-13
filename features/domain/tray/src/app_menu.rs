//! The macOS application menu bar model (S-NEW-05): ShareX, File, Capture, Tools, Help. The standard entries around it (Services,
//! Hide, Close Window, Edit, Window) and the shortcuts are added by [`crate::native_menus`].
//!
//! Original: none (the original is Windows-only). Ported from: `$TS apps/desktop/src/main/app-menu-mac.ts`
//! (`buildApplicationMenuTemplate`). It reuses the tray tree's `capture` and `tools` submenus so no menu logic is
//! duplicated. The standard native entries (Services, Hide, Edit, Window) come from the OS and are not modelled here.

use sx_contracts::jobs::JobKind;
use sx_menu_model::{MenuAction, MenuItem, MenuNode, SettingsWindow, Submenu};

use crate::dock::submenu_items;

/// A translated-by-key entry with an action.
fn entry(id: &str, label: &str, action: MenuAction) -> MenuNode {
    MenuNode::Item(MenuItem::new(id, label, action))
}

/// A job entry of the File menu.
fn job_entry(id: &str, label: &str, job: JobKind) -> MenuNode {
    entry(
        id,
        label,
        MenuAction::Job {
            job,
            main_window: false,
        },
    )
}

/// A top-level submenu.
fn submenu(id: &str, label: &str, items: Vec<MenuNode>) -> MenuNode {
    MenuNode::Submenu(Submenu::new(id, label, items))
}

/// The menu bar for the tray tree `tray_nodes`.
pub fn build_application_menu(tray_nodes: &[MenuNode]) -> Vec<MenuNode> {
    // 1. The app menu: About, updates, settings, then Quit through the menu action so the close sequence runs
    let app = submenu(
        "app",
        "appMenu.app",
        vec![
            entry("app:about", "appMenu.about", MenuAction::ShowAbout),
            // A manual check: it says "up to date" or the failure
            entry(
                "app:updates",
                "appMenu.checkForUpdates",
                MenuAction::CheckForUpdates,
            ),
            MenuNode::Separator {
                id: "app:sep".to_owned(),
            },
            entry(
                "app:settings",
                "appMenu.settings",
                MenuAction::OpenWindow {
                    window: SettingsWindow::ApplicationSettings,
                    workflow: None,
                },
            ),
            // The OS's own entries (Services, Hide…) go between this line and Quit
            MenuNode::Separator {
                id: "app:sep2".to_owned(),
            },
            entry("app:quit", "appMenu.quit", MenuAction::Exit),
        ],
    );
    // 2. File: the two upload commands
    let file = submenu(
        "file",
        "appMenu.file",
        vec![
            job_entry("file:upload", "appMenu.uploadFile", JobKind::FileUpload),
            job_entry(
                "file:clipboard",
                "appMenu.uploadClipboard",
                JobKind::ClipboardUpload,
            ),
        ],
    );
    // 3. Capture and Tools are the S-SHELL-02 and S-SHELL-03 trees of the tray
    let capture = submenu(
        "capture",
        "menu.capture",
        submenu_items(tray_nodes, "capture").to_vec(),
    );
    let tools = submenu("tools", "menu.tools", submenu_items(tray_nodes, "tools").to_vec());
    // 4. Help: the documentation and the issue tracker
    let help = submenu(
        "help",
        "appMenu.help",
        vec![
            entry(
                "help:docs",
                "appMenu.docs",
                MenuAction::OpenLink {
                    link: sx_menu_model::ExternalLink::Docs,
                },
            ),
            entry(
                "help:issues",
                "appMenu.reportIssue",
                MenuAction::OpenLink {
                    link: sx_menu_model::ExternalLink::Issues,
                },
            ),
        ],
    );
    vec![app, file, capture, tools, help]
}
