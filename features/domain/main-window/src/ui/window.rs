//! The main window as the shell's window content: reads the store, draws, and turns actions into intents.
//!
//! Original: `MainWindow` code-behind. Ported from: `$TS packages/ui-dom/src/main-window/main-window.tsx` host wiring.
//! The decisions are in `events`, `state`, `popup`; this file only connects them to the shell.

use super::events::{Action, apply_actions};
use super::model::{MainData, TaskMenuNode, TaskView};
use super::render::{Draw, show_main};
use super::state::MainState;
use crate::tiles::TileTask;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_contracts::shared::task_list::{TaskList, TaskPhase, TaskRow};
use sx_kernel::ReadView;
use sx_kernel::i18n::I18n;
use sx_menu_model::{Capabilities, MenuContext, Platform, build_main_menu};
use sx_shell::windows::{WindowContent, WindowCx};

/// Reads this frame's data from the store.
pub type DataProvider = Box<dyn Fn(&ReadView) -> MainData>;

/// Reads the workflows and the registration status of each (`registered`, `failed`, `not-configured`) for the hotkey tips.
pub type HotkeySource = Box<dyn Fn(&ReadView) -> (Vec<serde_json::Value>, Vec<String>)>;

/// The window content registered for `ViewportKind::Main`.
pub struct MainWindow {
    state: MainState,
    provider: DataProvider,
    last_topmost: Option<bool>,
}

impl MainWindow {
    /// A window reading the default data (task list and application config) with every platform feature missing.
    pub fn new() -> Self {
        Self::with_capabilities(Capabilities::default())
    }

    /// A window reading the default data; the navigation enables the entries `capabilities` supports.
    pub fn with_capabilities(capabilities: Capabilities) -> Self {
        // The provider keeps the host's table, so the menu is built from what the platform really offers
        Self::with_provider(Box::new(move |view| default_data(view, &capabilities)))
    }

    /// Like [`Self::with_capabilities`], and the empty state lists the hotkeys `source` reads.
    pub fn with_hotkeys(capabilities: Capabilities, source: HotkeySource) -> Self {
        Self::with_provider(Box::new(move |view| {
            let (workflows, statuses) = source(view);
            MainData {
                workflows,
                statuses,
                ..default_data(view, &capabilities)
            }
        }))
    }

    /// A window reading `provider` (tests and hosts with richer data).
    pub fn with_provider(provider: DataProvider) -> Self {
        Self {
            state: MainState::default(),
            provider,
            last_topmost: None,
        }
    }
}

impl Default for MainWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowContent for MainWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // The parts of show, in order
        let data = (self.provider)(cx.view);
        let menu = |ids: &[String]| default_task_menu(&data, ids, cx.i18n);
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
            data: &data,
            task_menu: &menu,
        };
        let actions = show_main(ui, &draw, &mut self.state);
        send_viewport_commands(ui.ctx(), &actions, &mut self.last_topmost);
        apply_actions(&actions, cx.intents);
    }
}

/// Applies the pin toggle to the OS window.
fn send_viewport_commands(ctx: &egui::Context, actions: &[Action], last: &mut Option<bool>) {
    // The last pin request of the frame wins
    let Some(on) = pin_request(actions) else {
        return;
    };
    *last = Some(on);
    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(window_level(on)));
}

/// The last pin state the actions ask for.
fn pin_request(actions: &[Action]) -> Option<bool> {
    actions.iter().rev().find_map(|a| match a {
        Action::Topmost(on) => Some(*on),
        Action::Command { .. }
        | Action::Menu(_)
        | Action::SetSetting { .. }
        | Action::DropFiles(_)
        | Action::RefreshMenu(_) => None,
    })
}

/// The window level of the pin state.
fn window_level(on: bool) -> egui::WindowLevel {
    // Choose by the condition for window level
    if on {
        egui::WindowLevel::AlwaysOnTop
    } else {
        egui::WindowLevel::Normal
    }
}

/// The data of the default provider: tasks, config and the main menu.
fn default_data(view: &ReadView, capabilities: &Capabilities) -> MainData {
    // The parts of default data, in order
    let list = view.get::<TaskList>().cloned().unwrap_or_default();
    let config = view.get::<AppConfigView>().cloned();
    let platform = platform();
    let menu = build_main_menu(&MenuContext::new(platform, capabilities.clone()));
    let _ = config;
    MainData {
        tasks: list.rows.iter().map(task_view).collect(),
        menu,
        thumbnail_size: (200, 150),
        show_title: true,
        mac: platform == Platform::Macos,
        ..MainData::default()
    }
}

/// The platform this build runs on.
pub fn platform() -> Platform {
    // One arm per OS the menu model knows
    if cfg!(target_os = "macos") {
        Platform::Macos
    } else if cfg!(target_os = "windows") {
        Platform::Windows
    } else {
        Platform::Linux
    }
}

/// One task row as a tile.
fn task_view(row: &TaskRow) -> TaskView {
    let id = row.id.0.to_string();
    TaskView {
        tile: TileTask {
            id,
            data_type: "file".to_owned(),
            file_name: row.name.clone(),
            file_path: None,
            status: status_name(row.phase).to_owned(),
            error_count: usize::from(row.phase == TaskPhase::Failed),
        },
        status_text: status_name(row.phase).to_owned(),
        url: None,
        short_url: None,
        progress: progress_of(row),
    }
}

/// The progress while the task runs.
fn progress_of(row: &TaskRow) -> Option<u8> {
    (row.phase == TaskPhase::Running).then_some(row.percent)
}

/// The original status name of a phase.
fn status_name(phase: TaskPhase) -> &'static str {
    // One name per phase
    match phase {
        TaskPhase::Queued => "InQueue",
        TaskPhase::Running => "Working",
        TaskPhase::Completed => "Completed",
        TaskPhase::Failed => "Failed",
        TaskPhase::Cancelled => "Stopped",
    }
}

/// The default task menu: nothing selected offers "clear", otherwise open, copy and delete entries.
fn default_task_menu(data: &MainData, ids: &[String], i18n: &I18n) -> Vec<TaskMenuNode> {
    // No tasks: the empty-area menu
    if ids.is_empty() {
        return vec![TaskMenuNode::item("clear", &i18n.tr("main.menu.clear"))];
    }
    let first = ids
        .first()
        .and_then(|id| data.tasks.iter().find(|t| &t.tile.id == id));
    let has_url = first.is_some_and(|t| t.url.is_some());
    vec![
        TaskMenuNode::submenu(
            "open",
            &i18n.tr("main.menu.open"),
            vec![
                TaskMenuNode::item("open-file", &i18n.tr("main.menu.open-file")),
                TaskMenuNode::item("open-folder", &i18n.tr("main.menu.open-folder")),
            ],
        ),
        TaskMenuNode::submenu(
            "copy",
            &i18n.tr("main.menu.copy"),
            vec![
                TaskMenuNode::item("copy-file-path", &i18n.tr("main.menu.copy-file-path")),
                enabled_if(
                    TaskMenuNode::item("copy-url", &i18n.tr("main.menu.copy-url")),
                    has_url,
                ),
            ],
        ),
        TaskMenuNode::divider(),
        TaskMenuNode::item("delete-item", &i18n.tr("main.menu.delete-item")),
    ]
}

/// `node`, greyed out unless `on`.
fn enabled_if(mut node: TaskMenuNode, on: bool) -> TaskMenuNode {
    node.enabled = on;
    node
}
