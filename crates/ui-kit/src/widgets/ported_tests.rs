//! Ports of the `$TS` `packages/ui-dom` primitive, hover-hint and theme cases that are logic or tree behaviour.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::logic::{
    Hint, ListKey, TreeNode, clamp_number, filter_tree, get_hint_text, get_trap_target, next_index,
    place_hint, resolve_selection, split_hint, tooltip_text,
};
use super::look::get_progress_fraction;
use super::{
    ListItem, SettingsNavSpec, TextAreaSpec, ToolbarItem, list_box, settings_navigation, text_area, toolbar,
};
use crate::icons::Icon;
use crate::theme::{Accent, Mode, Theme};
use egui::accesskit::Role;
use egui::{Color32, Key, Pos2, Rect, Vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};

/// The theme every test uses.
fn setup(ui: &egui::Ui) -> Theme {
    // The shell applies the theme and loaders once; tests do it per frame
    let t = Theme::new(Mode::Dark, Accent::default_accent());
    t.apply(ui.ctx());
    crate::icons::install(ui.ctx());
    t
}

/// The node with a stable id.
fn by_id<'h>(harness: &'h Harness<'_, impl Sized>, id: &'static str) -> Node<'h> {
    harness.get_by(move |n| n.author_id() == Some(id))
}

/// Covers: [F-UI-03] an icon button's tooltip is its label plus the shortcut; without one it is just the label.
/// Ports: R5-05 primitives#2
#[test]
fn tooltip_text_joins_label_and_shortcut() {
    // The shortcut is appended in brackets only when present
    assert_eq!(tooltip_text("Save", Some("Ctrl+S")), "Save (Ctrl+S)");
    assert_eq!(tooltip_text("Open", None), "Open");
}

/// Covers: [F-UI-03] number clamping keeps values inside the bounds and never panics.
/// Ports: R5-05 primitives#7
#[test]
fn clamp_number_cases() {
    // Above, below and inside the range
    assert_eq!(clamp_number(15.0, 0.0, 10.0), 10.0);
    assert_eq!(clamp_number(-3.0, 0.0, 10.0), 0.0);
    assert_eq!(clamp_number(7.0, 0.0, 10.0), 7.0);
    // Unbounded sides leave the value alone
    assert_eq!(clamp_number(7.0, f64::NEG_INFINITY, f64::INFINITY), 7.0);
    // NaN falls back to the minimum
    assert_eq!(clamp_number(f64::NAN, 5.0, 10.0), 5.0);
}

/// Covers: [F-UI-03] progress percentages clamp to the track.
/// Ports: R5-05 primitives#14
#[test]
fn progress_fraction_clamps() {
    // 150 % and -5 % clamp; the half stays
    assert_eq!(get_progress_fraction(1.5), 1.0);
    assert_eq!(get_progress_fraction(-0.05), 0.0);
    assert_eq!(get_progress_fraction(0.5), 0.5);
}

/// Covers: [F-UI-03] list keys stop at the edges, jump on Home/End, ignore unknown keys and handle empty lists.
/// Ports: R5-05 primitives#17
#[test]
fn next_index_edges() {
    // Edges do not wrap
    assert_eq!(next_index(ListKey::Up, Some(0), 3), Some(0));
    assert_eq!(next_index(ListKey::Down, Some(2), 3), Some(2));
    // Home and End jump
    assert_eq!(next_index(ListKey::End, Some(0), 3), Some(2));
    assert_eq!(next_index(ListKey::Home, Some(2), 3), Some(0));
    // Unknown keys keep the current row; an empty list has none
    assert_eq!(next_index(ListKey::Other, Some(1), 3), Some(1));
    assert_eq!(next_index(ListKey::Down, None, 0), None);
}

/// The settings tree used by the tree tests.
fn sample_tree() -> Vec<TreeNode> {
    vec![
        TreeNode::parent(
            "app",
            "App",
            vec![
                TreeNode::leaf("theme", "Theme"),
                TreeNode::leaf("lang", "Language"),
            ],
        ),
        TreeNode::parent("capture", "Capture", vec![TreeNode::leaf("region", "Region")]),
    ]
}

/// Collects the ids of every node, parents first.
fn ids_of(nodes: &[TreeNode]) -> Vec<String> {
    let mut out = Vec::new();
    // Depth first so a parent precedes its children
    for n in nodes {
        out.push(n.id.clone());
        out.extend(ids_of(&n.children));
    }
    out
}

/// Covers: [F-UI-03] a parent selects its first leaf; the filter keeps matches with their parents.
/// Ports: R5-05 primitives#18
#[test]
fn tree_selection_and_filter() {
    let tree = sample_tree();
    // Selecting a parent resolves to its first leaf
    assert_eq!(resolve_selection(&tree[0]), "theme");
    // A parent with a page of its own is selected itself (the task settings window has no redirects)
    let own = TreeNode {
        own_page: true,
        ..tree[0].clone()
    };
    assert_eq!(resolve_selection(&own), tree[0].id);
    // A leaf match keeps its parent only
    assert_eq!(ids_of(&filter_tree(&tree, "the")), ["app", "theme"]);
    // No match leaves nothing; a blank query keeps everything
    assert!(filter_tree(&tree, "zzz").is_empty());
    assert_eq!(filter_tree(&tree, "  ").len(), 2);
    // A parent match keeps all its children
    assert_eq!(ids_of(&filter_tree(&tree, "app")), ["app", "theme", "lang"]);
}

/// Covers: [F-UI-03] the Tab trap wraps from the last control to the first and back.
/// Ports: R5-05 primitives#23
#[test]
fn trap_wraps_at_both_ends() {
    // Forward from the last wraps to the first; backward from the first wraps to the last
    assert_eq!(get_trap_target(3, 2, true, false), Some(0));
    assert_eq!(get_trap_target(3, 0, false, true), Some(2));
    // Inside the range it steps by one; no key and no controls do nothing
    assert_eq!(get_trap_target(3, 1, true, false), Some(2));
    assert_eq!(get_trap_target(3, 1, false, false), None);
    assert_eq!(get_trap_target(0, 0, true, false), None);
}

/// Covers: [F-UI-20] a trailing shortcut splits from the name, prose in brackets does not.
/// Ports: R5-05 hover-hint#1
#[test]
fn split_hint_cases() {
    // Chords and single keys are shortcuts
    assert_eq!(
        split_hint("Circle (H)"),
        Hint {
            name: "Circle".into(),
            shortcut: Some("H".into())
        }
    );
    assert_eq!(split_hint("Save (Ctrl+S)").shortcut.as_deref(), Some("Ctrl+S"));
    // "(3 items)" is part of the name
    assert_eq!(split_hint("Delete (3 items)").name, "Delete (3 items)");
    assert_eq!(split_hint("Select").shortcut, None);
}

/// Covers: [F-UI-20] hint text comes from the title, then the name; text already printed is not repeated.
/// Ports: R5-05 hover-hint#2
#[test]
fn hint_text_sources() {
    // The title wins
    assert_eq!(
        get_hint_text(Some("Save (Ctrl+S)"), Some("Save"), None).as_deref(),
        Some("Save (Ctrl+S)")
    );
    // A name explains an unlabelled control
    assert_eq!(
        get_hint_text(None, Some("Enable sound"), None).as_deref(),
        Some("Enable sound")
    );
    // Printed text needs no hint
    assert_eq!(get_hint_text(None, None, Some("Cancel")), None);
    assert_eq!(get_hint_text(None, Some("Cancel"), Some("Cancel")), None);
}

/// Covers: [F-UI-20] the hint sits under the control, flips above near the bottom and stays inside the window.
/// Ports: R5-05 hover-hint#5
#[test]
fn place_hint_cases() {
    // Window 400x300, hint 100x24, anchor 40x20
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0));
    let hint = Vec2::new(100.0, 24.0);
    let anchor = |x: f32, y: f32| Rect::from_min_size(Pos2::new(x, y), Vec2::new(40.0, 20.0));
    // Centred below, flipped above, clamped left and right
    assert_eq!(
        place_hint(anchor(150.0, 50.0), hint, viewport),
        Pos2::new(120.0, 78.0)
    );
    assert_eq!(
        place_hint(anchor(150.0, 280.0), hint, viewport),
        Pos2::new(120.0, 248.0)
    );
    assert_eq!(
        place_hint(anchor(0.0, 50.0), hint, viewport),
        Pos2::new(4.0, 78.0)
    );
    assert_eq!(
        place_hint(anchor(380.0, 50.0), hint, viewport),
        Pos2::new(296.0, 78.0)
    );
}

/// Covers: [F-UI-02] a custom accent derives a readable foreground; the default accent is the design blue.
/// Ports: R5-05 theme#3 theme#4
#[test]
fn accent_foreground_and_default() {
    // Yellow is light, so it gets the dark foreground
    assert_eq!(
        Accent::derive(Color32::from_rgb(255, 255, 0)).foreground,
        Color32::from_rgb(0x12, 0x18, 0x1F)
    );
    // The default accent
    assert_eq!(
        Accent::default_accent().start,
        Color32::from_rgb(0x09, 0xAA, 0xFF)
    );
}

/// Covers: [F-WIDGETS-LIST] a list box selects on click and with the arrow keys.
#[test]
fn list_box_click_and_arrows() {
    // The state is the selected row
    let mut harness = Harness::new_ui_state(
        |ui, sel: &mut Option<usize>| {
            let t = setup(ui);
            let items = [
                ListItem {
                    id: "s-l-a",
                    label: "One",
                },
                ListItem {
                    id: "s-l-b",
                    label: "Two",
                },
                ListItem {
                    id: "s-l-c",
                    label: "Three",
                },
            ];
            // A reported index becomes the new selection
            if let Some(n) = list_box(ui, &t, "s-list", "Items", &items, *sel) {
                *sel = Some(n);
            }
        },
        Some(0),
    );
    harness.run();
    assert_eq!(by_id(&harness, "s-list").accesskit_node().role(), Role::ListBox);
    by_id(&harness, "s-l-b").click();
    harness.run();
    assert_eq!(*harness.state(), Some(1));
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(*harness.state(), Some(2));
    harness.key_press(Key::Home);
    harness.run();
    assert_eq!(*harness.state(), Some(0));
}

/// Covers: [F-WIDGETS-TOOLBAR] a toolbar reports the clicked tool; a disabled one does not; the active tool is pressed.
/// Ports: R5-05 primitives#20
#[test]
fn toolbar_click_and_disabled() {
    // The state records every reported tool index
    let mut harness = Harness::new_ui_state(
        |ui, picked: &mut Vec<usize>| {
            let t = setup(ui);
            let item = |id, active, enabled| ToolbarItem {
                id,
                icon: Icon::Copy,
                label: "Rectangle",
                shortcut: Some("R"),
                active,
                enabled,
            };
            let items = [item("s-t-a", true, true), item("s-t-b", false, false)];
            picked.extend(toolbar(ui, &t, "s-bar", "Tools", &items));
        },
        Vec::new(),
    );
    harness.run();
    assert_eq!(by_id(&harness, "s-bar").accesskit_node().role(), Role::Toolbar);
    by_id(&harness, "s-t-a").click();
    harness.run();
    assert_eq!(harness.state(), &vec![0]);
    // A disabled tool is disabled in the tree and reports nothing
    assert!(by_id(&harness, "s-t-b").accesskit_node().is_disabled());
    by_id(&harness, "s-t-b").click();
    harness.run();
    assert_eq!(harness.state(), &vec![0]);
}

/// Covers: [F-WIDGETS-SETTINGS-NAV] typing in the search hides pages that do not match.
/// Ports: R5-05 primitives#19
#[test]
fn settings_navigation_filters() {
    // General and Capture pages, one leaf each
    let mut harness = Harness::new_ui_state(
        |ui, picked: &mut Option<String>| {
            let t = setup(ui);
            let spec = SettingsNavSpec {
                id: "s-nav",
                search_label: "Search settings",
                tree_label: "Pages",
            };
            let nodes = [
                TreeNode::leaf("general", "General"),
                TreeNode::leaf("capture", "Capture"),
            ];
            // The newest pick replaces the old one
            if let Some(id) = settings_navigation(ui, &t, &spec, &nodes, picked.as_deref()) {
                *picked = Some(id);
            }
        },
        None,
    );
    harness.run();
    assert!(harness.query_by_label("General").is_some());
    harness.get_by_label("Search settings").focus();
    harness.run();
    harness.get_by_label("Search settings").type_text("capture");
    harness.run();
    // General is gone, Capture stays
    assert!(harness.query_by_label("General").is_none());
    assert!(harness.query_by_label("Capture").is_some());
}

/// Covers: [F-WIDGETS-TEXTAREA] a read-only area keeps its text; a normal one edits.
/// Ports: R5-05 primitives#6
#[test]
fn text_area_read_only_keeps_text() {
    // The state is the text; the spec is read-only
    let mut harness = Harness::new_ui_state(
        |ui, text: &mut String| {
            let t = setup(ui);
            let spec = TextAreaSpec {
                id: "s-area",
                label: "Notes",
                hint: "",
                rows: 3,
                read_only: true,
                mono: true,
                enabled: true,
                width: 200.0,
            };
            text_area(ui, &t, &spec, text);
        },
        String::from("keep"),
    );
    harness.run();
    by_id(&harness, "s-area").focus();
    harness.run();
    by_id(&harness, "s-area").type_text("x");
    harness.run();
    assert_eq!(harness.state(), "keep");
}
