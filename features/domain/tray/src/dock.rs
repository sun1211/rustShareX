//! The macOS Dock menu model (S-NEW-05): five commands, then the recent items when the tray shows them.

use sx_contracts::jobs::JobKind;
use sx_menu_model::{MenuAction, MenuItem, MenuNode, Submenu};

/// The commands in Dock order with their i18n label keys.
const DOCK_JOBS: [(JobKind, &str); 5] = [
    (JobKind::RectangleRegion, "appMenu.captureRegion"),
    (JobKind::PrintScreen, "appMenu.captureScreen"),
    // ScreenRecorder toggles: the first run starts, the next one stops
    (JobKind::ScreenRecorder, "appMenu.toggleRecording"),
    (JobKind::ClipboardUpload, "appMenu.uploadClipboard"),
    (JobKind::OpenHistory, "appMenu.openHistory"),
];

/// The children of the top-level submenu `id` in the tray tree (empty when missing).
pub fn submenu_items<'a>(nodes: &'a [MenuNode], id: &str) -> &'a [MenuNode] {
    nodes
        .iter()
        .find_map(|node| match node {
            MenuNode::Submenu(sub) if sub.id == id => Some(sub.items.as_slice()),
            // Items and separators have no children
            MenuNode::Submenu(_) | MenuNode::Item(_) | MenuNode::Separator { .. } => None,
        })
        .unwrap_or(&[])
}

/// The Dock menu for the tray tree `tray_nodes`.
pub fn build_dock_menu(tray_nodes: &[MenuNode]) -> Vec<MenuNode> {
    // One job entry per command
    let mut items: Vec<MenuNode> = DOCK_JOBS
        .iter()
        .map(|(job, label)| {
            MenuNode::Item(MenuItem {
                id: format!("dock:{job:?}"),
                label: (*label).to_owned(),
                literal: false,
                args: None,
                action: MenuAction::Job {
                    job: *job,
                    main_window: false,
                },
                checked: None,
                radio: false,
                disabled: false,
                disabled_reason: None,
                hidden: false,
            })
        })
        .collect();
    let recent = submenu_items(tray_nodes, "recent");
    // Recent items follow only when the tray shows them and there is at least one
    if !recent.is_empty() {
        items.push(MenuNode::Separator {
            id: "dock:sep".to_owned(),
        });
        items.push(MenuNode::Submenu(Submenu::new(
            "dock:recent",
            "menu.recentItems",
            recent.to_vec(),
        )));
    }
    items
}
