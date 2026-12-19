//! The main window as the shell's window content: reads the store, draws, and turns actions into intents.
//!
//! Original: `MainWindow` code-behind. Ported from: `$TS packages/ui-dom/src/main-window/main-window.tsx` host wiring.
//! The decisions are in `events`, `state`, `popup`; this file only connects them to the shell.

use super::events::{Action, apply_actions_with};
use super::model::{MainData, TaskMenuNode, TaskView};
use super::pictures::Files;
use super::render::{Draw, show_main, window_title};
use super::state::MainState;
use crate::task_menu::{
    TaskFacts, TaskMenuContext, TaskMenuEntry, UNAVAILABLE_ACTIONS, build_task_context_menu, status_of,
};
use crate::tiles::{TileTask, thumbnail_size_of};
use serde_json::Value;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_contracts::shared::task_list::{TaskList, TaskPhase, TaskRow};
use sx_kernel::ReadView;
use sx_kernel::i18n::I18n;
use sx_menu_model::{Capabilities, CatalogEntry, MenuContext, Platform, apply_settings, build_main_menu};
use sx_shell::windows::{WindowContent, WindowCx};

/// Reads this frame's data from the store.
pub type DataProvider = Box<dyn Fn(&ReadView) -> MainData>;

/// Reads the workflows and the registration status of each (`registered`, `failed`, `not-configured`) for the hotkey tips.
pub type HotkeySource = Box<dyn Fn(&ReadView) -> (Vec<serde_json::Value>, Vec<String>)>;

/// What the host gives the window beyond the store.
#[derive(Default)]
pub struct HostParts {
    /// What the platform supports; the navigation enables the entries it can run.
    pub capabilities: Capabilities,
    /// Where the empty state reads the hotkeys.
    pub hotkeys: Option<HotkeySource>,
    /// The uploaders the Destinations lists offer.
    pub catalog: Vec<CatalogEntry>,
    /// The file system the tiles read their pictures from and the task menu checks files on.
    pub files: Option<Files>,
}

/// The window content registered for `ViewportKind::Main`.
pub struct MainWindow {
    state: MainState,
    provider: DataProvider,
    catalog: Vec<CatalogEntry>,
    files: Option<Files>,
    last_topmost: Option<bool>,
    last_title: Option<String>,
}

impl MainWindow {
    /// A window reading the default data (task list and application config) with every platform feature missing.
    pub fn new() -> Self {
        Self::with_parts(HostParts::default())
    }

    /// A window reading the default data; the navigation enables the entries `capabilities` supports.
    pub fn with_capabilities(capabilities: Capabilities) -> Self {
        Self::with_parts(HostParts {
            capabilities,
            ..HostParts::default()
        })
    }

    /// Like [`Self::with_capabilities`], and the empty state lists the hotkeys `source` reads.
    pub fn with_hotkeys(capabilities: Capabilities, source: HotkeySource) -> Self {
        Self::with_parts(HostParts {
            capabilities,
            hotkeys: Some(source),
            ..HostParts::default()
        })
    }

    /// A window over everything the host provides.
    pub fn with_parts(parts: HostParts) -> Self {
        let HostParts {
            capabilities,
            hotkeys,
            catalog,
            files,
        } = parts;
        let provider_catalog = catalog.clone();
        // The provider keeps the host's tables, so the menu is built from what the platform really offers
        let mut window = Self::with_provider(Box::new(move |view| {
            let mut data = default_data(view, &capabilities, &provider_catalog);
            // The empty state lists the hotkeys the host reads
            if let Some(source) = &hotkeys {
                let (workflows, statuses) = source(view);
                data.workflows = workflows;
                data.statuses = statuses;
            }
            data
        }));
        window.catalog = catalog;
        // The tiles load their pictures through the host's file system
        if let Some(files) = files {
            window.state.pictures.set_reader(files.read.clone());
            window.files = Some(files);
        }
        window
    }

    /// A window reading `provider` (tests and hosts with richer data).
    pub fn with_provider(provider: DataProvider) -> Self {
        Self {
            state: MainState::default(),
            provider,
            catalog: Vec::new(),
            files: None,
            last_topmost: None,
            last_title: None,
        }
    }
}

impl Default for MainWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowContent for MainWindow {
    /// The tile pictures go from the graphics card (the window shows them again when it opens).
    fn on_release(&mut self, _ctx: &egui::Context) {
        self.state.pictures.release();
    }

    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // The parts of show, in order
        let mut data = (self.provider)(cx.view);
        data.system_dark = ui.ctx().system_theme() == Some(egui::Theme::Dark);
        let files = self.files.clone();
        let menu = |ids: &[String]| default_task_menu(&data, ids, cx.i18n, files.as_ref());
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
            data: &data,
            task_menu: &menu,
        };
        let actions = show_main(ui, &draw, &mut self.state);
        send_viewport_commands(ui.ctx(), &actions, &mut self.last_topmost);
        send_title(ui.ctx(), &data, &mut self.last_title);
        // The checkbox and radio entries compute their edit from the settings the frame read
        let settings = data.application.clone().unwrap_or(Value::Null);
        apply_actions_with(&actions, cx.intents, &settings, &self.catalog);
    }
}

/// Sets the native window title (the app name, with the average upload progress while tasks run) when it changed.
fn send_title(ctx: &egui::Context, data: &MainData, last: &mut Option<String>) {
    let title = window_title(data);
    // Only a new title is sent
    if last.as_deref() == Some(title.as_str()) {
        return;
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
    *last = Some(title);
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

/// The data of the default provider: tasks, settings and the main menu.
fn default_data(view: &ReadView, capabilities: &Capabilities, catalog: &[CatalogEntry]) -> MainData {
    // The parts of default data, in order
    let list = view.get::<TaskList>().cloned().unwrap_or_default();
    let settings = view
        .get::<AppConfigView>()
        .map(|c| c.menu_settings.clone())
        .unwrap_or(Value::Null);
    let platform = platform();
    // The menu follows the settings: the upload policy, the checked flags, the destinations, the capture options
    let mut context = MenuContext::new(platform, capabilities.clone());
    apply_settings(&mut context, &settings, catalog);
    let menu = build_main_menu(&context);
    let mut tasks: Vec<TaskView> = list.rows.iter().map(task_view).collect();
    // `ShowMostRecentTaskFirst` shows the newest tile first; the list itself is in the order the tasks ran
    if settings
        .get("ShowMostRecentTaskFirst")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        tasks.reverse();
    }
    MainData {
        tasks,
        menu,
        thumbnail_size: thumbnail_size_of(settings.get("ThumbnailSize").unwrap_or(&Value::Null)),
        // Titles show unless the setting turns them off
        show_title: settings
            .get("ShowThumbnailTitle")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        // The title is on top unless the setting says Bottom
        title_at_bottom: settings.get("ThumbnailTitleLocation").and_then(Value::as_str) == Some("Bottom"),
        application: Some(settings),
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
    let status = status_name(row.phase).to_owned();
    TaskView {
        tile: TileTask {
            id,
            // A row without a kind is a plain file
            data_type: if row.data_type.is_empty() {
                "file".to_owned()
            } else {
                row.data_type.clone()
            },
            file_name: row.name.clone(),
            file_path: row.file_path.clone(),
            status: status.clone(),
            error_count: row.error_count,
        },
        // The tooltip says what the task reports, else the phase
        status_text: if row.status_text.is_empty() {
            status
        } else {
            row.status_text.clone()
        },
        url: row.url.clone(),
        short_url: row.short_url.clone(),
        thumbnail_path: row.thumbnail_path.clone(),
        thumbnail_url: row.thumbnail_url.clone(),
        deletion_url: row.deletion_url.clone(),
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

/// The task menu for `ids`: the entries that apply to those tasks (`$TS` `buildTaskContextMenu`), none selected gives the
/// empty-area menu. Files are checked now, so a deleted file drops its entries.
fn default_task_menu(
    data: &MainData,
    ids: &[String],
    i18n: &I18n,
    files: Option<&Files>,
) -> Vec<TaskMenuNode> {
    // Without a file system no file exists, as in a host that cannot read
    let exists = |path: &str| files.is_some_and(|f| (f.exists)(path));
    // The selected tasks that are still on the list, in selection order
    let statuses: Vec<_> = ids
        .iter()
        .filter_map(|id| data.tasks.iter().find(|t| &t.tile.id == id))
        .map(|task| status_of(&facts_of(task), &exists))
        .collect();
    let context = TaskMenuContext {
        action_names: action_names_of(data.application.as_ref()),
        unavailable: UNAVAILABLE_ACTIONS.iter().map(|a| (*a).to_owned()).collect(),
    };
    build_task_context_menu(&statuses, &context)
        .iter()
        .map(|entry| node_of(entry, i18n))
        .collect()
}

/// The names of the Actions list: the shared settings view keeps them as labels (`DefaultTaskSettings.ExternalProgramNames`,
/// `$TS` `task-actions-service.ts` `p.name ?? p.path ?? ""`). A document without the list has no actions.
fn action_names_of(application: Option<&Value>) -> Vec<String> {
    // The list is where the view keeps it; anything else than a list of texts is no action
    let names = application
        .and_then(|doc| doc.get("DefaultTaskSettings"))
        .and_then(|task| task.get("ExternalProgramNames"))
        .and_then(Value::as_array);
    names
        .into_iter()
        .flatten()
        .map(|name| name.as_str().unwrap_or_default().to_owned())
        .collect()
}

/// What the menu model reads of a task.
fn facts_of(task: &TaskView) -> TaskFacts {
    TaskFacts {
        file_path: task.tile.file_path.clone(),
        thumbnail_path: task.thumbnail_path.clone(),
        url: task.url.clone(),
        shortened_url: task.short_url.clone(),
        thumbnail_url: task.thumbnail_url.clone(),
        deletion_url: task.deletion_url.clone(),
        status: task.tile.status.clone(),
        error_count: task.tile.error_count,
    }
}

/// One menu entry as a popup node: labels are keys (`taskMenu.open`) except the names of external programs.
fn node_of(entry: &TaskMenuEntry, i18n: &I18n) -> TaskMenuNode {
    // One arm per entry kind
    match entry {
        TaskMenuEntry::Item {
            id,
            label,
            disabled,
            literal,
        } => {
            // Program names are text, every other label a key
            let text = if *literal { label.clone() } else { i18n.tr(label) };
            let node = TaskMenuNode::item(id, &text);
            // A listed but unavailable action is greyed out
            if *disabled { node.disabled() } else { node }
        }
        TaskMenuEntry::Submenu { id, label, items } => TaskMenuNode::submenu(
            id,
            &i18n.tr(label),
            items.iter().map(|item| node_of(item, i18n)).collect(),
        ),
        TaskMenuEntry::Separator { id } => TaskMenuNode {
            id: id.clone(),
            ..TaskMenuNode::divider()
        },
    }
}
