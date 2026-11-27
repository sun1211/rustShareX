//! Tests of the tray row mapping and the application menu bar model (S-SHELL-04, S-NEW-05).
//!
//! Original: none. Ported from: `$TS apps/desktop/test/{tray,app-menu-mac}.test.ts` (the template mapping cases).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_feature_tray::app_menu::build_application_menu;
use sx_feature_tray::menu::to_tray_rows;
use sx_menu_model::{MenuAction, MenuItem, MenuNode, Submenu};

/// A leaf with a label key and the show-about action.
fn leaf(id: &str) -> MenuItem {
    MenuItem::new(id, format!("key.{id}"), MenuAction::ShowAbout)
}

/// The translator of the tests: `[label]`.
fn tr(label: &str, _args: Option<&sx_menu_model::LabelArgs>) -> String {
    format!("[{label}]")
}

/// Covers: [S-SHELL-04]
#[test]
fn rows_translate_labels_keep_literals_and_drop_separators_and_hidden_items() {
    let mut literal = leaf("lit");
    literal.literal = true;
    literal.label = "Plain".to_owned();
    let mut hidden = leaf("gone");
    hidden.hidden = true;
    let nodes = vec![
        MenuNode::Item(leaf("a")),
        MenuNode::Separator { id: "s".into() },
        MenuNode::Item(literal),
        MenuNode::Item(hidden),
    ];
    let rows = to_tray_rows(&nodes, &tr);
    let labels: Vec<&str> = rows.items.iter().map(|r| r.label.as_str()).collect();
    // The separator and the hidden entry are gone; the literal label is untranslated
    assert_eq!(labels, ["[key.a]", "Plain"]);
}

/// Covers: [S-SHELL-04]
#[test]
fn rows_nest_submenus_mark_checked_and_grey_disabled_and_remember_the_action() {
    let mut checked = leaf("c");
    checked.checked = Some(true);
    let mut off = leaf("d");
    off.disabled = true;
    let nodes = vec![MenuNode::Submenu(Submenu::new(
        "sub",
        "key.sub",
        vec![MenuNode::Item(checked), MenuNode::Item(off)],
    ))];
    let rows = to_tray_rows(&nodes, &tr);
    let sub = &rows.items[0];
    // Children sit under the submenu row, the checked one carries the mark, the disabled one is greyed
    assert_eq!(sub.children[0].label, "\u{2713} [key.c]");
    assert!(!sub.children[1].enabled);
    // A leaf id resolves to its action; a submenu id has none
    assert_eq!(rows.action_of("c"), Some(&MenuAction::ShowAbout));
    assert_eq!(rows.action_of("sub"), None);
}

/// Covers: [S-NEW-05]
#[test]
fn the_application_menu_has_the_five_menus_and_reuses_the_capture_and_tools_trees() {
    let tray = vec![
        MenuNode::Submenu(Submenu::new(
            "capture",
            "menu.capture",
            vec![MenuNode::Item(leaf("cap1"))],
        )),
        MenuNode::Submenu(Submenu::new(
            "tools",
            "menu.tools",
            vec![MenuNode::Item(leaf("tool1"))],
        )),
    ];
    let menu = build_application_menu(&tray);
    let ids: Vec<String> = menu
        .iter()
        // The id of each top-level node
        .map(|n| match n {
            MenuNode::Submenu(s) => s.id.clone(),
            MenuNode::Item(i) => i.id.clone(),
            MenuNode::Separator { id } => id.clone(),
        })
        .collect();
    // The bar order, and the quit entry runs the exit action
    assert_eq!(ids, ["app", "file", "capture", "tools", "help"]);
    let rows = to_tray_rows(&menu, &tr);
    assert_eq!(rows.action_of("app:quit"), Some(&MenuAction::Exit));
    // The reused trees keep the tray entries
    assert!(rows.action_of("cap1").is_some() && rows.action_of("tool1").is_some());
}
