//! Shared test kit of the main-window UI tests: a rig that draws the window in a kittest harness and records actions.
//!
//! Ported from: the `makeClient` / `mount` helpers of `$TS packages/ui-dom/test/main-window.test.tsx`.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use std::cell::RefCell;
use sx_contracts::jobs::JobKind;
use sx_feature_main_window::tiles::TileTask;
use sx_feature_main_window::ui::render::{Draw, show_main};
use sx_feature_main_window::ui::{Action, MainData, MainState, TaskMenuNode, TaskView};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_menu_model::{MenuAction, MenuItem, MenuNode, Submenu};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// What a test draws and what the window reported.
pub struct Rig {
    pub state: MainState,
    pub data: MainData,
    pub i18n: I18n,
    pub theme: Theme,
    /// The task menu the "host" answers with.
    pub task_menu: Vec<TaskMenuNode>,
    /// The ids the host was asked a task menu for, as `a,b`.
    pub menu_calls: RefCell<Vec<String>>,
    /// Every action the window returned, in order.
    pub actions: Vec<Action>,
}

impl Rig {
    /// A rig over `tasks` with the original's navigation menu and the canned task menu.
    pub fn new(tasks: Vec<TaskView>) -> Self {
        let mut i18n = I18n::new();
        // The kernel and window catalogs, as the shell loads them
        for (feature, ftl) in [
            ("kernel", KERNEL_EN),
            ("shell", sx_shell::SHELL_EN),
            ("main-window", sx_feature_main_window::MAIN_WINDOW_EN),
        ] {
            i18n.add_resource("en", feature, ftl).unwrap();
        }
        let data = MainData {
            tasks,
            application: Some(json!({
                "showThumbnailTitle": true,
                "themeOptions": { "theme": "Dark", "useSystemTheme": false }
            })),
            workflows: vec![json!({
                "hotkeyInfo": { "hotkey": "Control, PrintScreen" },
                "taskSettings": { "job": "PrintScreen" }
            })],
            statuses: vec!["registered".to_owned()],
            menu: nav_menu(),
            thumbnail_size: (200, 150),
            show_title: true,
            title_at_bottom: false,
            mac: false,
            system_dark: true,
        };
        Self {
            state: MainState::default(),
            data,
            i18n,
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            task_menu: canned_task_menu(),
            menu_calls: RefCell::new(Vec::new()),
            actions: Vec::new(),
        }
    }

    /// Draws one frame and keeps its actions.
    pub fn frame(&mut self, ui: &mut egui::Ui) {
        // Icons and fonts, as the shell installs them
        sx_ui_kit::icons::install(ui.ctx());
        sx_ui_kit::fonts::install(ui.ctx());
        let menu = self.task_menu.clone();
        let calls = &self.menu_calls;
        let provider = |ids: &[String]| {
            calls.borrow_mut().push(ids.join(","));
            menu.clone()
        };
        let draw = Draw {
            theme: &self.theme,
            i18n: &self.i18n,
            data: &self.data,
            task_menu: &provider,
        };
        let out = show_main(ui, &draw, &mut self.state);
        self.actions.extend(out);
    }
}

/// A harness drawing `rig` in a 1000x700 window.
pub fn harness(rig: Rig) -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        // Short frames keep two clicks inside the double-click delay
        .with_step_dt(0.01)
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), rig);
    // The window has the focus (a blurred window closes popups)
    h.input_mut().focused = true;
    h.run();
    h
}

/// A completed image task `id.png`.
pub fn view(id: &str) -> TaskView {
    TaskView {
        tile: TileTask {
            id: id.to_owned(),
            data_type: "image".to_owned(),
            file_name: format!("{id}.png"),
            file_path: None,
            status: "Completed".to_owned(),
            error_count: 0,
        },
        status_text: "Completed".to_owned(),
        url: None,
        short_url: None,
        thumbnail_path: None,
        thumbnail_url: None,
        deletion_url: None,
        progress: None,
    }
}

/// `view` with a local file.
pub fn view_with_file(id: &str) -> TaskView {
    let mut v = view(id);
    v.tile.file_path = Some(format!("/c/{id}.png"));
    v
}

/// The navigation of the TS `makeClient`: Capture, Tools by category, a divider and About.
pub fn nav_menu() -> Vec<MenuNode> {
    vec![
        MenuNode::Submenu(Submenu::new(
            "capture",
            "menu.capture",
            vec![MenuNode::Item(MenuItem::new(
                "job:PrintScreen",
                "job.PrintScreen",
                MenuAction::Job {
                    job: JobKind::PrintScreen,
                    main_window: false,
                },
            ))],
        )),
        MenuNode::Submenu(Submenu::new(
            "tools",
            "menu.tools",
            vec![MenuNode::Submenu(Submenu::new(
                "tools:screen",
                "menu.tools.screen",
                vec![MenuNode::Item(MenuItem::new(
                    "job:ColorPicker",
                    "job.ColorPicker",
                    MenuAction::Job {
                        job: JobKind::ColorPicker,
                        main_window: false,
                    },
                ))],
            ))],
        )),
        MenuNode::Separator { id: "sep".to_owned() },
        MenuNode::Item(MenuItem::new("about", "menu.about", MenuAction::ShowAbout)),
    ]
}

/// The task menu of the TS `makeClient`: a file entry, a copy submenu and a disabled upload.
pub fn canned_task_menu() -> Vec<TaskMenuNode> {
    vec![
        TaskMenuNode::item("open-file", "File"),
        TaskMenuNode::submenu(
            "copy",
            "Copy",
            vec![TaskMenuNode::item("copy-file-path", "File path")],
        ),
        TaskMenuNode::item("upload", "Upload").disabled(),
    ]
}

/// The node with the stable id `id`, if drawn.
pub fn has(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

/// Clicks the node with id `id`.
pub fn click(h: &mut Harness<'static, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
}

/// The commands among the recorded actions, as `id:action:ids` text for easy comparison.
pub fn commands(rig: &Rig) -> Vec<String> {
    rig.actions
        .iter()
        .filter_map(|a| match a {
            Action::Command { id, params } => {
                Some(format!("{id}:{}", params["action"].as_str().unwrap_or_default()))
            }
            Action::Menu(_)
            | Action::SetSetting { .. }
            | Action::Topmost(_)
            | Action::DropFiles(_)
            | Action::RefreshMenu(_) => None,
        })
        .collect()
}

/// Moves the pointer onto the node `id` and draws.
pub fn hover(h: &mut Harness<'static, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).hover();
    h.run();
}

/// The label of the node `id`.
pub fn label(h: &Harness<'static, Rig>, id: &str) -> Option<String> {
    h.query_by(|n| n.author_id() == Some(id))
        .and_then(|n| n.accesskit_node().label())
}

/// Whether the node `id` is selected (pressed).
pub fn selected(h: &Harness<'static, Rig>, id: &str) -> Option<bool> {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_selected()
}

/// Draws one more frame with the given modifiers held while `key` is pressed.
pub fn press(h: &mut Harness<'static, Rig>, modifiers: egui::Modifiers, key: egui::Key) {
    h.key_press_modifiers(modifiers, key);
    h.run();
}

/// The Cmd key of macOS.
pub fn cmd() -> egui::Modifiers {
    egui::Modifiers {
        mac_cmd: true,
        command: true,
        ..egui::Modifiers::NONE
    }
}

/// A navigation tree with the literal entries of the TS `menu-view-submenus` test.
pub fn nested_menu() -> Vec<MenuNode> {
    // A literal leaf entry (its label is shown as given)
    let literal = |id: &str, label: &str| {
        let mut item = MenuItem::new(id, label, MenuAction::ShowAbout);
        item.literal = true;
        MenuNode::Item(item)
    };
    // A literal submenu around the given rows
    let submenu = |id: &str, label: &str, items: Vec<MenuNode>| {
        let mut sub = Submenu::new(id, label, items);
        sub.literal = true;
        MenuNode::Submenu(sub)
    };
    // Two submenus (one nested) and a plain entry
    vec![
        submenu("a", "A", vec![submenu("a1", "A1", vec![literal("deep", "Deep")])]),
        submenu("b", "B", vec![literal("b-item", "B item")]),
        literal("plain", "Plain"),
    ]
}

/// A dropped file the way the OS reports it.
#[derive(Debug)]
pub struct Dropped(pub std::path::PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }
}
