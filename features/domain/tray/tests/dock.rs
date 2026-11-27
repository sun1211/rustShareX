//! Ported from: `$TS apps/desktop/test/app-menu-mac.test.ts` (the Dock menu cases).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_contracts::jobs::JobKind;
use sx_feature_tray::dock::{build_dock_menu, submenu_items};
use sx_menu_model::{MenuAction, MenuItem, MenuNode, Submenu};

/// A leaf node with a job action.
fn job(id: &str) -> MenuNode {
    MenuNode::Item(MenuItem {
        id: id.into(),
        label: id.into(),
        literal: false,
        args: None,
        action: MenuAction::Job {
            job: JobKind::PrintScreen,
            main_window: false,
        },
        checked: None,
        radio: false,
        disabled: false,
        disabled_reason: None,
        hidden: false,
    })
}

/// A tray tree with Capture and Tools, plus a Recent submenu when `recent` is given.
fn tray(recent: Option<Vec<MenuNode>>) -> Vec<MenuNode> {
    let mut nodes = vec![
        MenuNode::Submenu(Submenu::new(
            "capture",
            "menu.capture",
            vec![job("job:PrintScreen")],
        )),
        MenuNode::Submenu(Submenu::new("tools", "menu.tools", vec![])),
    ];
    // The Recent submenu exists only when asked for
    if let Some(items) = recent {
        nodes.push(MenuNode::Submenu(Submenu::new(
            "recent",
            "menu.recentItems",
            items,
        )));
    }
    nodes
}

/// Covers: [FS-19-12][S-NEW-05]
#[test]
fn lists_the_five_commands_then_the_recent_items_and_runs_their_jobs() {
    let dock = build_dock_menu(&tray(Some(vec![job("recent:0")])));
    // 1. Five commands, a separator and the Recent items submenu
    assert_eq!(dock.len(), 7);
    assert!(matches!(dock[5], MenuNode::Separator { .. }));
    assert!(matches!(&dock[6], MenuNode::Submenu(s) if s.label == "menu.recentItems"));
    // 2. Each command carries its job in order
    let jobs: Vec<JobKind> = dock[..5]
        .iter()
        // Only job entries are expected
        .map(|n| match n {
            MenuNode::Item(MenuItem {
                action: MenuAction::Job { job, .. },
                ..
            }) => *job,
            other @ (MenuNode::Item(_) | MenuNode::Submenu(_) | MenuNode::Separator { .. }) => {
                panic!("not a job: {other:?}")
            }
        })
        .collect();
    assert_eq!(
        jobs,
        [
            JobKind::RectangleRegion,
            JobKind::PrintScreen,
            JobKind::ScreenRecorder,
            JobKind::ClipboardUpload,
            JobKind::OpenHistory
        ]
    );
}

/// Covers: [FS-19-12][S-NEW-05]
#[test]
fn leaves_the_recent_items_out_when_the_tray_has_none() {
    // Scenario: no Recent submenu, then an empty one
    let (without, empty) = (build_dock_menu(&tray(None)), build_dock_menu(&tray(Some(vec![]))));
    assert_eq!(
        (
            without.len(),
            empty.len(),
            submenu_items(&tray(None), "missing").len()
        ),
        (5, 5, 0)
    );
}
