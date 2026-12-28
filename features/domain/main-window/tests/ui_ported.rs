//! Ported from: `$TS packages/ui-dom/test/{main-window,menu-view-submenus,thumbnail-grid}.test.tsx` (the cases that
//! need the drawn window: title bar, grid, tiles, popups, shortcuts, drop and combine).
//!
//! Each test draws the window in a kittest harness, drives it with pointer and key events and reads the accessibility
//! tree (the `s-main-…` ids) and the actions the window returned.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use support::*;
use sx_feature_main_window::tiles::TileTask;
use sx_feature_main_window::ui::Action;
use sx_feature_main_window::ui::render::aid;
use sx_feature_main_window::ui::visible::{combine_targets, near_range};
use sx_menu_model::{MenuAction, MenuContext, MenuNode};

/// The task action commands as `(action, ids)`.
fn task_commands(rig: &Rig) -> Vec<(String, serde_json::Value)> {
    rig.actions
        .iter()
        .filter_map(|a| match a {
            Action::Command { id, params } if id == "tasks.action" => Some((
                params["action"].as_str().unwrap_or_default().to_owned(),
                params["ids"].clone(),
            )),
            Action::Command { .. }
            | Action::Menu(_)
            | Action::SetSetting { .. }
            | Action::Topmost(_)
            | Action::DropFiles(_)
            | Action::RefreshMenu(_) => None,
        })
        .collect()
}

/// The menu actions the window returned.
fn menu_actions(rig: &Rig) -> Vec<MenuAction> {
    rig.actions
        .iter()
        .filter_map(|a| match a {
            Action::Menu(m) => Some(m.clone()),
            Action::Command { .. }
            | Action::SetSetting { .. }
            | Action::Topmost(_)
            | Action::DropFiles(_)
            | Action::RefreshMenu(_) => None,
        })
        .collect()
}

/// Covers: [F-UI-10][S-SHELL-01]
/// Ports: R5-09 main-window#8
#[test]
fn the_theme_button_switches_to_light_and_the_pin_flips_always_on_top_on_the_host() {
    let mut h = harness(Rig::new(Vec::new()));
    // 1. Dark theme: the button is labelled with the current theme
    assert_eq!(label(&h, "s-main-theme-toggle").as_deref(), Some("Dark"));
    click(&mut h, "s-main-theme-toggle");
    // The click leaves "follow the system" and picks the other theme, in this order
    let sets: Vec<(String, serde_json::Value)> = h
        .state()
        .actions
        .iter()
        // Keep the setting writes only
        .filter_map(|a| match a {
            Action::SetSetting { path, value } => Some((path.clone(), value.clone())),
            Action::Command { .. }
            | Action::Menu(_)
            | Action::Topmost(_)
            | Action::DropFiles(_)
            | Action::RefreshMenu(_) => None,
        })
        .collect();
    assert_eq!(
        sets,
        vec![
            ("themeOptions.useSystemTheme".to_owned(), json!(false)),
            ("themeOptions.theme".to_owned(), json!("Light")),
        ]
    );
    // 2. The pin starts off, a click pins the window and the button shows the pressed state
    assert_eq!(selected(&h, "s-main-topmost-toggle"), Some(false));
    assert_eq!(
        label(&h, "s-main-topmost-toggle").as_deref(),
        Some("Always on top")
    );
    click(&mut h, "s-main-topmost-toggle");
    assert_eq!(selected(&h, "s-main-topmost-toggle"), Some(true));
    assert!(h.state().actions.contains(&Action::Topmost(true)));
}

/// Covers: [F-TASK-29][FS-19-04][S-SHELL-01]
/// Ports: R5-09 main-window#10
#[test]
fn dragging_a_tile_starts_the_drag_hovering_another_image_shows_the_zones_and_a_drop_combines_both() {
    let mut rig = Rig::new(vec![view_with_file("a"), view_with_file("b"), view("n")]);
    // 1. Dragging a: another image tile with a file becomes the target; the source itself shows no zones
    rig.state.drag = Some("a".to_owned());
    rig.state.combine_over = Some("a".to_owned());
    let mut h = harness(rig);
    assert!(!has(&h, &aid(&["main", "combine", "a"])));
    // A tile without a file is no target either
    h.state_mut().state.combine_over = Some("n".to_owned());
    h.run();
    assert!(!has(&h, &aid(&["main", "combine", "n"])));
    // 2. Hovering b shows Combine images with Horizontal and Vertical zones
    h.state_mut().state.combine_over = Some("b".to_owned());
    h.run();
    assert_eq!(label(&h, "s-main-combine-b").as_deref(), Some("Combine images"));
    assert_eq!(
        label(&h, "s-main-combine-zone-horizontal").as_deref(),
        Some("Horizontal")
    );
    assert_eq!(
        label(&h, "s-main-combine-zone-vertical").as_deref(),
        Some("Vertical")
    );
    // 3. A drop on Vertical runs the combine of source then target; nothing is uploaded and the overlay closes
    // The drop is the zone's click action (a pointer move without a button would end the drag first)
    h.get_by(|n| n.author_id() == Some("s-main-combine-zone-vertical"))
        .click_accesskit();
    h.run();
    assert_eq!(
        task_commands(h.state()),
        vec![("combine-vertical".to_owned(), json!(["a", "b"]))]
    );
    assert!(
        !h.state()
            .actions
            .iter()
            .any(|a| matches!(a, Action::DropFiles(_)))
    );
    assert!(!has(&h, "s-main-combine-b"));
    assert_eq!(h.state().state.drag, None);
}

/// Covers: [F-TASK-29][FS-19-04][S-SHELL-01]
/// Ports: R5-09 main-window#11
#[test]
fn a_drop_of_the_own_tile_outside_a_zone_uploads_nothing_and_the_next_plain_mouse_move_ends_the_drag() {
    let mut rig = Rig::new(vec![view_with_file("a"), view_with_file("b")]);
    rig.state.drag = Some("a".to_owned());
    let mut h = harness(rig);
    // 1. Dragging the own tile shows no upload overlay and uploads nothing
    assert!(!has(&h, "s-main-drop-overlay"));
    assert!(
        !h.state()
            .actions
            .iter()
            .any(|a| matches!(a, Action::DropFiles(_)))
    );
    // 2. A mouse move with no button down ends a drag that finished outside the window
    h.event(egui::Event::PointerMoved(egui::pos2(500.0, 400.0)));
    h.run();
    assert_eq!(h.state().state.drag, None);
    // 3. Files dragged over the window now show the overlay again
    h.input_mut().hovered_files.push(egui::HoveredFile::default());
    h.run_steps(2);
    assert!(has(&h, "s-main-drop-overlay"));
}

/// Covers: [S-SHELL-01][F-UI-08]
/// Ports: R5-09 main-window#12
#[test]
fn shows_the_hotkey_tips_when_there_are_no_tasks_and_the_navigation_entries() {
    let mut h = harness(Rig::new(Vec::new()));
    // 1. Empty state with the registered hotkey: one key cap per key, then the job description
    assert_eq!(
        label(&h, "s-main-hotkey-tip-0").as_deref(),
        Some("Ctrl+PrintScreen Capture entire screen")
    );
    let tip = h.get_by(|n| n.author_id() == Some("s-main-hotkey-tip-0"));
    assert_eq!(tip.accesskit_node().value().as_deref(), Some("registered"));
    assert!(!has(&h, "s-main-grid"));
    // 2. Navigation: a submenu opens its items
    click(&mut h, "s-main-nav-capture");
    assert!(has(&h, &aid(&["main", "menu", "job:PrintScreen"])));
}

/// Covers: [F-UI-08]
/// Ports: R5-09 main-window#13
#[test]
fn hovering_another_entry_switches_the_open_popup_a_plain_row_window_blur_and_escape_close_it() {
    let mut h = harness(Rig::new(Vec::new()));
    let print = aid(&["main", "menu", "job:PrintScreen"]);
    // Hover alone opens nothing
    hover(&mut h, "s-main-nav-capture");
    assert!(!has(&h, &print));
    click(&mut h, "s-main-nav-capture");
    assert!(has(&h, &print));
    // Hovering Tools moves the popup: Capture's items are gone and the flyout is there
    hover(&mut h, "s-main-nav-tools");
    assert!(!has(&h, &print));
    assert!(has(&h, "s-shell-03"));
    // Hovering a plain row closes it
    hover(&mut h, "s-main-nav-about");
    assert!(!has(&h, "s-shell-03"));
    // Window blur closes
    click(&mut h, "s-main-nav-capture");
    h.input_mut().focused = false;
    h.run();
    assert!(!has(&h, &print));
    // Escape closes too (the DOM "focus leaves the rail" case has no egui counterpart: there is one focus owner)
    h.input_mut().focused = true;
    click(&mut h, "s-main-nav-capture");
    assert!(has(&h, &print));
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!has(&h, &print));
}

/// Covers: [F-UI-08]
/// Ports: R5-09 main-window#14
#[test]
fn only_the_capture_submenu_re_reads_the_window_lists_and_choosing_an_entry_closes_its_popup_at_once() {
    let mut h = harness(Rig::new(Vec::new()));
    // Tools: no fresh read
    click(&mut h, "s-main-nav-tools");
    assert!(
        !h.state()
            .actions
            .iter()
            .any(|a| matches!(a, Action::RefreshMenu(_)))
    );
    // Capture: a fresh read of the lists
    click(&mut h, "s-main-nav-capture");
    assert!(
        h.state()
            .actions
            .contains(&Action::RefreshMenu("capture".to_owned()))
    );
    // Choosing PrintScreen closes the popup at once and runs the job
    click(&mut h, &aid(&["main", "menu", "job:PrintScreen"]));
    assert!(!has(&h, &aid(&["main", "menu", "job:PrintScreen"])));
    assert!(matches!(
        menu_actions(h.state()).as_slice(),
        [MenuAction::Job { .. }]
    ));
}

/// Covers: [S-SHELL-01][F-UI-08]
/// Ports: R5-09 main-window#15
#[test]
fn an_item_of_the_navigation_runs_its_menu_action_on_the_host() {
    let mut h = harness(Rig::new(Vec::new()));
    click(&mut h, "s-main-nav-about");
    assert_eq!(menu_actions(h.state()), vec![MenuAction::ShowAbout]);
}

/// Covers: [FS-19-10]
/// Ports: R5-09 main-window#16
#[test]
fn tools_opens_as_a_grid_by_category_and_a_tool_runs_its_job() {
    let mut h = harness(Rig::new(Vec::new()));
    click(&mut h, "s-main-nav-tools");
    assert!(has(&h, &aid(&["main", "tool", "category", "tools:screen"])));
    click(&mut h, &aid(&["main", "tool", "job:ColorPicker"]));
    assert!(matches!(
        menu_actions(h.state()).as_slice(),
        [MenuAction::Job { .. }]
    ));
    // Choosing a tool closes the flyout
    assert!(!has(&h, "s-shell-03"));
}

/// Covers: [S-SHELL-01][F-UI-08]
/// Ports: R5-09 main-window#17
#[test]
fn tiles_show_title_progress_while_working_the_failed_badge_and_the_play_badge_for_videos() {
    let mut working = view("a");
    working.tile.status = "Working".to_owned();
    working.progress = Some(40);
    let mut failed = view("b");
    failed.tile.error_count = 1;
    let mut video = view("v");
    video.tile = TileTask {
        data_type: "file".to_owned(),
        file_name: "v.mp4".to_owned(),
        ..video.tile
    };
    let h = harness(Rig::new(vec![working, failed, video]));
    let part = |name: &str, id: &str| has(&h, &aid(&["main", "tile", name, id]));
    // Progress only while working, failed only when failed, play only for videos, a title on every tile
    assert_eq!(
        [
            part("progress", "a"),
            part("progress", "b"),
            part("failed", "b"),
            part("failed", "a"),
            part("play", "v"),
            part("title", "a")
        ],
        [true, false, true, false, true, true]
    );
    let bar = h.get_by(|n| n.author_id() == Some("s-main-tile-progress-a"));
    assert_eq!(bar.accesskit_node().numeric_value().map(f64::round), Some(40.0));
}

/// Covers: [S-SHELL-01][F-UI-08]
/// Ports: R5-09 main-window#18
#[test]
fn click_selects_ctrl_click_extends_the_right_click_asks_for_the_menu_of_the_selection_and_runs_a_chosen_entry()
 {
    let mut h = harness(Rig::new(vec![view("a"), view("b")]));
    click(&mut h, "s-main-tile-a");
    h.get_by(|n| n.author_id() == Some("s-main-tile-b"))
        .click_modifiers(Modifiers::CTRL);
    h.run();
    assert_eq!(selected(&h, "s-main-tile-a"), Some(true));
    assert_eq!(selected(&h, "s-main-tile-b"), Some(true));
    // A right click on a selected tile keeps both selected and asks the host for the menu of both
    h.get_by(|n| n.author_id() == Some("s-main-tile-b"))
        .click_secondary();
    h.run();
    assert!(has(&h, "s-main-task-menu"));
    assert!(h.state().menu_calls.borrow().contains(&"a,b".to_owned()));
    // Opening a submenu keeps the menu open and lists its entries
    click(&mut h, &aid(&["main", "menu", "copy"]));
    assert!(has(&h, "s-main-task-menu"));
    assert!(has(&h, &aid(&["main", "menu", "copy-file-path"])));
    // A disabled entry cannot be chosen
    let upload = aid(&["main", "menu", "upload"]);
    assert!(
        h.get_by(|n| n.author_id() == Some(upload.as_str()))
            .accesskit_node()
            .is_disabled()
    );
    click(&mut h, &upload);
    assert!(task_commands(h.state()).is_empty());
    // An enabled one runs on both tasks and closes the menu
    click(&mut h, &aid(&["main", "menu", "open-file"]));
    assert_eq!(
        task_commands(h.state()),
        vec![("open-file".to_owned(), json!(["a", "b"]))]
    );
    assert!(!has(&h, "s-main-task-menu"));
}

/// Covers: [FS-19-07]
/// Ports: R5-09 main-window#19
#[test]
fn the_grids_shortcuts_call_the_host_enter_ctrl_c_delete_ctrl_v_a_click_runs_the_thumbnail_action() {
    let mut rig = Rig::new(vec![view("a")]);
    rig.data.application = Some(json!({ "ThumbnailClickAction": "OpenFile" }));
    let mut h = harness(rig);
    // A click selects and runs the configured thumbnail action once
    click(&mut h, "s-main-tile-a");
    press(&mut h, Modifiers::NONE, Key::Enter);
    press(&mut h, Modifiers::CTRL, Key::C);
    press(&mut h, Modifiers::NONE, Key::Delete);
    press(&mut h, Modifiers::CTRL, Key::V);
    // Ctrl+click only changes the selection
    h.get_by(|n| n.author_id() == Some("s-main-tile-a"))
        .click_modifiers(Modifiers::CTRL);
    h.run();
    let actions: Vec<String> = task_commands(h.state()).into_iter().map(|(a, _)| a).collect();
    assert_eq!(
        actions,
        ["open-file", "open-default", "copy-file-path", "delete-item"]
    );
    assert!(h.state().actions.iter().any(|a| matches!(
        a,
        Action::Command { id, params } if id == "jobs.run" && params["job"] == "ClipboardUpload" && params["mainWindow"] == true
    )));
    assert_eq!(actions.iter().filter(|a| *a == "open-file").count(), 1);
}

/// Covers: [FS-19-07]
#[test]
fn a_double_click_runs_the_double_click_rule() {
    let mut h = harness(Rig::new(vec![view("a")]));
    let tile = h.get_by(|n| n.author_id() == Some("s-main-tile-a"));
    // Two presses in quick succession make the double click
    tile.click();
    tile.click();
    h.run();
    let actions: Vec<String> = task_commands(h.state()).into_iter().map(|(a, _)| a).collect();
    // The default rule opens on a click, so the double click adds no action of its own; only the `Select` rule opens the file
    // on a double click (original `MainWindow.axaml.cs:1423-1432`, `$TS` `task-actions-service.ts:188`). The tile has no file,
    // so the clicks themselves run nothing either
    assert!(actions.is_empty(), "the double click ran {actions:?}");
}

/// Covers: [FS-19-07]
/// Ports: R5-09 main-window#20
#[test]
fn ctrl_a_selects_every_tile_and_on_macos_the_command_key_replaces_ctrl() {
    // 1. On macOS the command key does what Ctrl does
    let mut rig = Rig::new(vec![view("a"), view("b")]);
    rig.data.mac = true;
    let mut h = harness(rig);
    press(&mut h, cmd(), Key::A);
    assert_eq!(h.state().state.selection.selected, ["a", "b"]);
    // 2. The edit shortcut acts on the whole selection
    press(&mut h, cmd(), Key::E);
    assert_eq!(
        task_commands(h.state()),
        vec![("edit-image".to_owned(), json!(["a", "b"]))]
    );
}

/// Covers: [S-SHELL-01][F-UI-08]
/// Ports: R5-09 main-window#21
#[test]
fn the_empty_area_has_the_background_menu_and_dragging_files_over_the_window_shows_the_drop_overlay() {
    let mut rig = Rig::new(vec![view("a")]);
    rig.task_menu = vec![sx_feature_main_window::ui::TaskMenuNode::item(
        "clear",
        "Clear thumbnail view",
    )];
    let mut h = harness(rig);
    // 1. A right click on the empty area asks the host for the background menu (no ids)
    h.get_by(|n| n.author_id() == Some("s-main-background"))
        .click_secondary();
    h.run();
    assert_eq!(
        label(&h, &aid(&["main", "menu", "clear"])).as_deref(),
        Some("Clear thumbnail view")
    );
    assert!(h.state().menu_calls.borrow().contains(&String::new()));
    // Files hovering show the overlay with its text; the drop hides it and returns the paths
    h.input_mut().hovered_files.push(egui::HoveredFile::default());
    h.run_steps(2);
    // 2. The card carries the drop text
    assert_eq!(
        label(&h, "s-main-drop-overlay").as_deref(),
        Some("Release to upload files")
    );
    // 3. The drop closes the card and reports the path
    h.input_mut().hovered_files.clear();
    h.input_mut()
        .dropped_files
        .push(std::sync::Arc::new(Dropped("/c/a.png".into())));
    h.run_steps(2);
    assert!(!has(&h, "s-main-drop-overlay"));
    assert!(
        h.state()
            .actions
            .contains(&Action::DropFiles(vec!["/c/a.png".to_owned()]))
    );
}

/// Covers: [F-UI-08]
/// Ports: R5-09 menu-view-submenus#1
#[test]
fn opening_a_sibling_or_hovering_a_plain_row_closes_the_open_popup_and_its_nested_popups_window_blur_closes_too()
 {
    let mut rig = Rig::new(Vec::new());
    rig.data.menu = nested_menu();
    let mut h = harness(rig);
    // Open A, then A1 (nested)
    click(&mut h, "s-main-nav-a");
    hover(&mut h, &aid(&["main", "menu", "a1"]));
    assert!(has(&h, &aid(&["main", "menu", "deep"])));
    // Hovering the sibling B removes A's popup, including the nested one
    hover(&mut h, "s-main-nav-b");
    assert!(!has(&h, &aid(&["main", "menu", "a1"])));
    assert!(!has(&h, &aid(&["main", "menu", "deep"])));
    assert!(has(&h, &aid(&["main", "menu", "b-item"])));
    // A plain row closes the open popup
    hover(&mut h, "s-main-nav-plain");
    assert!(!has(&h, &aid(&["main", "menu", "b-item"])));
    // Window blur closes it as well
    click(&mut h, "s-main-nav-b");
    assert!(has(&h, &aid(&["main", "menu", "b-item"])));
    h.input_mut().focused = false;
    h.run();
    assert!(!has(&h, &aid(&["main", "menu", "b-item"])));
}

/// Moves the pointer from `from` to `to` in a straight line, as a hand does: a frame for every small step.
fn glide(h: &mut egui_kittest::Harness<'static, Rig>, from: egui::Pos2, to: egui::Pos2) {
    // Fifteen steps of 10 ms cross every row on the way
    for step in 1..=15u8 {
        h.hover_at(from.lerp(to, f32::from(step) / 15.0));
        h.step();
    }
}

/// The middle of the node `id`.
fn middle(h: &egui_kittest::Harness<'static, Rig>, id: &str) -> egui::Pos2 {
    h.get_by(|n| n.author_id() == Some(id)).rect().center()
}

/// The Destinations menu over two lists of uploaders, with plain entries below it as in the real navigation.
fn destinations_menu() -> Vec<MenuNode> {
    let entry = |kind, name: &str| sx_menu_model::CatalogEntry {
        kind,
        name: name.to_owned(),
        label: name.to_owned(),
    };
    // Eight uploaders of each kind, so a row of the list is far below the row that opened it
    let catalog: Vec<_> = (0..8)
        .flat_map(|i| {
            [
                entry(sx_menu_model::DestinationKind::Image, &format!("Image{i}")),
                entry(sx_menu_model::DestinationKind::Text, &format!("Text{i}")),
            ]
        })
        .collect();
    let mut context = MenuContext::new(
        sx_menu_model::Platform::Macos,
        sx_menu_model::Capabilities::default(),
    );
    context.destinations =
        sx_menu_model::build_destination_lists(&catalog, &sx_menu_model::DestinationDefaults::default());
    let mut menu = vec![sx_menu_model::build_destinations_menu(&context)];
    menu.extend(nested_menu());
    menu
}

/// Covers: [F-UI-06][F-UI-08] owner review 2026-12-28 #10: a slanted way to an uploader crosses the other lists' rows; the list that is
/// open stays and the click picks the uploader under the pointer
#[test]
fn a_slanted_way_to_an_uploader_keeps_its_list_open_and_picks_it() {
    let mut rig = Rig::new(Vec::new());
    rig.data.menu = destinations_menu();
    let mut h = harness(rig);
    click(&mut h, "s-main-nav-destinations");
    let images = aid(&["main", "menu", "destinations:image"]);
    let wanted = aid(&["main", "menu", "destination:image:Image5"]);
    hover(&mut h, &images);
    // The straight line to the sixth uploader crosses the row of the text list
    let (from, to) = (middle(&h, &images), middle(&h, &wanted));
    glide(&mut h, from, to);
    click(&mut h, &wanted);
    assert!(
        h.state().actions.iter().any(
            |a| matches!(a, Action::Menu(MenuAction::Destination { category, id })
            if category == "image" && id == "Image5")
        ),
        "{:?}",
        h.state().actions
    );
}

/// Covers: [F-UI-08] owner review 2026-12-28 #10: a slanted way from the navigation into its popup crosses the entries below; the popup
/// stays open. A pointer that stops on another entry still switches to it
#[test]
fn a_slanted_way_into_a_popup_keeps_it_open_and_a_stop_on_another_entry_switches() {
    let mut rig = Rig::new(Vec::new());
    rig.data.menu = destinations_menu();
    let mut h = harness(rig);
    let texts = aid(&["main", "menu", "destinations:text"]);
    click(&mut h, "s-main-nav-destinations");
    let (nav, row) = (middle(&h, "s-main-nav-destinations"), middle(&h, &texts));
    // 1. Straight to the second row, over the entries below Destinations
    glide(&mut h, nav, row);
    h.run();
    assert!(has(&h, &aid(&["main", "menu", "destination:text:Text0"])));
    // 2. The same way, but the pointer stops on the entry below: its popup opens
    click(&mut h, "s-main-nav-destinations");
    click(&mut h, "s-main-nav-destinations");
    let below = middle(&h, "s-main-nav-a");
    glide(&mut h, nav, below + egui::vec2(40.0, 0.0));
    // The window draws only when it asked for a frame, so a missing request shows here; the pointer counts as moving for 0.1 s
    for _ in 0..40 {
        h.run_ok();
    }
    assert!(!has(&h, &texts));
    assert!(has(&h, &aid(&["main", "menu", "a1"])));
}

/// Covers: [F-TASK-28][F-UI-08][PS-19]
/// Ports: R5-09 thumbnail-grid#1
#[test]
fn the_grid_draws_only_the_tiles_in_view_so_a_frame_does_not_pay_for_the_whole_list() {
    let tasks = (0..500).map(|i| view(&format!("t{i}"))).collect();
    let h = harness(Rig::new(tasks));
    // 500 tiles exist; far fewer are drawn
    let drawn = h.state().state.drawn.clone();
    assert!(!drawn.is_empty() && drawn.len() < 100, "drawn {drawn:?}");
    assert!(has(&h, "s-main-tile-t0"));
    assert!(!has(&h, "s-main-tile-t499"));
}

/// Covers: [F-TASK-28][F-UI-08][PS-19]
/// Ports: R5-09 thumbnail-grid#2
#[test]
fn a_click_reaches_the_latest_data_of_the_window_not_the_one_the_tile_was_first_drawn_with() {
    let mut rig = Rig::new(vec![view("a")]);
    rig.data.application = Some(json!({ "ThumbnailClickAction": "OpenFile" }));
    let mut h = harness(rig);
    // The next frame carries a different click action; the click uses it
    h.state_mut().data.application = Some(json!({ "ThumbnailClickAction": "OpenFolder" }));
    h.run();
    click(&mut h, "s-main-tile-a");
    assert_eq!(
        task_commands(h.state()),
        vec![("open-folder".to_owned(), json!(["a"]))]
    );
}

/// Covers: [F-TASK-28][F-UI-08][PS-19]
/// Ports: R5-09 thumbnail-grid#3
#[test]
fn a_drag_offers_only_the_tiles_the_dragged_one_can_be_combined_with() {
    let image = |id: &str| TileTask {
        id: id.to_owned(),
        data_type: "image".to_owned(),
        file_name: format!("{id}.png"),
        file_path: Some(format!("/shots/{id}.png")),
        status: "Completed".to_owned(),
        error_count: 0,
    };
    let text = |i: usize| TileTask {
        id: format!("t{i}"),
        data_type: "text".to_owned(),
        file_name: format!("n{i}.txt"),
        file_path: None,
        status: "Completed".to_owned(),
        error_count: 0,
    };
    // 3 pictures among 47 text tiles; the first picture is dragged
    let mut tasks = vec![image("i0"), image("i1"), image("i2")];
    tasks.extend((0..47).map(text));
    let source = tasks.first().cloned();
    assert_eq!(combine_targets(source.as_ref(), &tasks), ["i1", "i2"]);
    // No drag, no target
    assert!(combine_targets(None, &tasks).is_empty());
}

/// Covers: [F-TASK-28][PS-19]
/// Ports: R5-09 thumbnail-grid#4
#[test]
fn a_picture_loads_when_its_tile_is_near_the_screen_and_a_screens_height_is_the_margin() {
    // 30 picture tiles in rows of 1, 100 points high: rows 0..2 are visible on a 200 point screen
    let near = near_range(&(0..2), 1, 30, 100.0, 200.0);
    // The margin is the larger of 300 and the screen: 3 rows below the visible ones
    assert_eq!(near, 0..5);
    // A taller screen widens the margin
    assert_eq!(near_range(&(0..2), 1, 30, 100.0, 800.0), 0..10);
    // Far rows stay unloaded
    assert!(!near.contains(&29));
}

/// The bottom edge of the node `id`, or none while it is not drawn.
fn bottom_of(h: &egui_kittest::Harness<'static, Rig>, id: &str) -> Option<f32> {
    h.query_by(|n| n.author_id() == Some(id))
        .map(|n| n.rect().bottom())
}

/// A window whose empty-area menu has a Copy submenu of forty entries ("c0".."c39"), taller than the 700 point window.
fn tall_submenu_harness() -> egui_kittest::Harness<'static, Rig> {
    let mut rig = Rig::new(vec![view("a")]);
    // Forty entries of 30 points are taller than the 700 point window
    let entries = (0..40)
        .map(|n| sx_feature_main_window::ui::TaskMenuNode::item(&format!("c{n}"), &format!("Entry {n}")))
        .collect();
    rig.task_menu = vec![sx_feature_main_window::ui::TaskMenuNode::submenu(
        "copy", "Copy", entries,
    )];
    harness(rig)
}

/// Opens the menu of the empty area and its Copy submenu.
fn open_copy_submenu(h: &mut egui_kittest::Harness<'static, Rig>) {
    h.get_by(|n| n.author_id() == Some("s-main-background"))
        .click_secondary();
    h.run_steps(3);
    // The popup is placed within a few frames (the area measures itself first), and a scroll may still be moving
    h.get_by(|n| n.author_id() == Some(aid(&["main", "menu", "copy"]).as_str()))
        .hover();
    h.run_steps(3);
}

/// Turns the wheel over the entry `over` far enough to reach the end of the submenu.
fn scroll_submenu_to_its_end(h: &mut egui_kittest::Harness<'static, Rig>, over: &str) {
    h.get_by(|n| n.author_id() == Some(over)).hover();
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -2000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(3);
}

/// Ported: the owner's rule for menus ("for too height, should have max height and use scroll, not display fully height").
/// Covers: [S-SHELL-01][F-UI-08] a submenu taller than the window shows its first entries and scrolls: the wheel brings
/// the last entry inside the window (so the menu is no taller than the window) and a click on it runs it.
#[test]
fn a_submenu_taller_than_the_window_ends_inside_it_and_scrolls_to_its_last_entry() {
    let mut h = tall_submenu_harness();
    open_copy_submenu(&mut h);
    let first = aid(&["main", "menu", "c0"]);
    let last = aid(&["main", "menu", "c39"]);
    // 1. The first entry is in view and the last one is not
    assert!(bottom_of(&h, &first).is_some_and(|b| b <= 700.0));
    assert!(
        bottom_of(&h, &last).is_none_or(|b| b > 700.0),
        "the last entry is in view before any scrolling"
    );
    // 2. The wheel over the submenu scrolls it until the last entry is in view
    scroll_submenu_to_its_end(&mut h, &first);
    let seen = bottom_of(&h, &last);
    assert!(
        seen.is_some_and(|b| b <= 700.0),
        "the last entry is at {seen:?} after the wheel"
    );
    // 3. A click on it runs it
    h.get_by(|n| n.author_id() == Some(last.as_str())).click();
    h.run_steps(3);
    assert_eq!(task_commands(h.state()), vec![("c39".to_owned(), json!([]))]);
}

/// Covers: [S-SHELL-01][F-UI-08] a menu that was scrolled starts at its top again the next time it opens
#[test]
fn a_submenu_that_was_scrolled_starts_at_its_first_entry_when_it_opens_again() {
    let mut h = tall_submenu_harness();
    let first = aid(&["main", "menu", "c0"]);
    // 1. Open the submenu and scroll it to its end: the first entry is above the window
    open_copy_submenu(&mut h);
    scroll_submenu_to_its_end(&mut h, &first);
    assert!(
        bottom_of(&h, &first).is_some_and(|b| b < 0.0),
        "the first entry is still in view after the wheel"
    );
    // 2. Escape closes the menu
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(
        bottom_of(&h, &first).is_none(),
        "the menu is still open after Escape"
    );
    // 3. Opening it again shows the first entry, not the place where the menu was left
    open_copy_submenu(&mut h);
    let seen = bottom_of(&h, &first);
    assert!(
        seen.is_some_and(|b| (0.0..=700.0).contains(&b)),
        "the first entry is at {seen:?} when the menu opens again"
    );
}
