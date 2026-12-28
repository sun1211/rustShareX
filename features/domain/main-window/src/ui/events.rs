//! What the user asked for in the main window, and the commands and intents it becomes (S-SHELL-01).
//!
//! Original: `MainWindow` event handlers + `MainFormCommand`. Ported from: `$TS main-window.tsx` callbacks and
//! `apps/desktop/src/main/main-window-commands.ts`. Drawing code only returns [`Action`]s; [`apply_actions`] turns them
//! into shell intents, so the frame stays "read, draw, report".

use super::model::{MainData, TaskView};
use crate::shortcuts::Shortcut;
use serde_json::{Value, json};
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_menu_model::{
    CatalogEntry, DebugCommand, ExtraTool, MenuAction, MenuNode, SettingsWindow, destination_in_use,
    setting_writes,
};
use sx_shell::intents::{Intent, Intents};
use sx_shell::kinds::ViewportKind;

/// One thing the user asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Run a command (`tasks.action`, `jobs.run`).
    Command {
        /// Command id.
        id: String,
        /// JSON params.
        params: Value,
    },
    /// A navigation or tools menu entry was chosen.
    Menu(MenuAction),
    /// A setting changes (`application` section, dotted path).
    SetSetting {
        /// Dotted path (`themeOptions.theme`).
        path: String,
        /// The value.
        value: Value,
    },
    /// The always-on-top pin changed.
    Topmost(bool),
    /// Files were dropped on the window.
    DropFiles(Vec<String>),
    /// A popup opened whose lists must be read fresh (only the Capture menu does).
    RefreshMenu(String),
}

/// A task id as JSON: numbers stay numbers (the command takes `u64`), anything else stays text.
fn id_json(id: &str) -> Value {
    // Real task ids are numeric
    match id.parse::<u64>() {
        Ok(n) => json!(n),
        Err(_) => json!(id),
    }
}

/// The `tasks.action` command of `action` on `ids`.
pub fn task_action(action: &str, ids: &[String]) -> Action {
    Action::Command {
        id: "tasks.action".to_owned(),
        params: json!({ "action": action, "ids": ids.iter().map(|i| id_json(i)).collect::<Vec<_>>() }),
    }
}

/// The `tasks.action` command of a thumbnail click on task `id` whose file path is `file_path`, `None` when the click does
/// nothing. Besides the clicked task it names the tasks in the order the window shows them, which the click that opens the
/// viewer pages through (`$TS` `thumbnailClick(id, order)`).
///
/// Original: `ThumbnailItemViewModel.IsClickable`: the default and viewer clicks need the task's file; whether it is still on
/// disk is checked by the command, which knows the file system.
pub fn thumbnail_click_action(
    action: &str,
    id: &str,
    order: &[String],
    file_path: Option<&str>,
) -> Option<Action> {
    // A task without a file path has nothing to open in the viewer or with the system
    if matches!(action, "thumbnail-default" | "view-image") && file_path.is_none_or(str::is_empty) {
        return None;
    }
    Some(Action::Command {
        id: "tasks.action".to_owned(),
        params: json!({
            "action": action,
            "ids": [id_json(id)],
            "order": order.iter().map(|i| id_json(i)).collect::<Vec<_>>(),
        }),
    })
}

/// The `jobs.run` command of the main window (`mainWindow` marks Upload menu entries).
pub fn job_action(job: &str) -> Action {
    Action::Command {
        id: "jobs.run".to_owned(),
        params: json!({ "job": job, "mainWindow": true }),
    }
}

/// The copy action the default copy picks for a task: short URL, then URL, then the path.
pub fn default_copy_action(task: Option<&TaskView>) -> &'static str {
    // The first selected task decides
    let Some(task) = task else {
        return "copy-file-path";
    };
    // The most specific text first
    if task.short_url.is_some() {
        "copy-shortened-url"
    } else if task.url.is_some() {
        "copy-url"
    } else {
        "copy-file-path"
    }
}

/// The action of a shortcut; `SelectAll` has none (it only changes the selection).
pub fn shortcut_action(shortcut: &Shortcut, selected: &[String], data: &MainData) -> Option<Action> {
    // Only the clipboard upload works without a selection
    if selected.is_empty() && *shortcut != Shortcut::ClipboardUpload {
        return None;
    }
    // One arm per shortcut
    match shortcut {
        Shortcut::DefaultOpen => Some(task_action("open-default", selected)),
        Shortcut::DefaultCopy => {
            let first = data
                .tasks
                .iter()
                .find(|t| selected.first().is_some_and(|id| *id == t.tile.id));
            Some(task_action(default_copy_action(first), selected))
        }
        Shortcut::ClipboardUpload => Some(job_action("ClipboardUpload")),
        Shortcut::SelectAll => None,
        Shortcut::Action(id) => Some(task_action(id, selected)),
    }
}

/// A setting read in either casing (`ThumbnailClickAction` or `thumbnailClickAction`).
fn setting<'a>(application: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    let doc = application?;
    // The key as given, then with a lower-case first letter
    doc.get(key).or_else(|| {
        let mut chars = key.chars();
        let first = chars.next()?.to_lowercase().collect::<String>();
        doc.get(format!("{first}{}", chars.as_str()))
    })
}

/// The task action a thumbnail click or double click runs, from `ThumbnailClickAction` (flow 16 section 2): `Default` opens
/// a picture in the viewer on the shown pictures (any other file with the system) on a click, `Select` only selects on a
/// click, every other value is the action of a click. A double click opens the file only with `Select` and does nothing with
/// any other rule or without the setting (the rule's own action already ran on the click).
///
/// Original: `MainWindow.ExecuteThumbnailClick` and `OnThumbnailDoubleTapped` (`MainWindow.axaml.cs:1423-1432`). Ported from:
/// `$TS` `task-actions-service.ts` `thumbnailClick` and `thumbnailDoubleClick` (`:188`).
pub fn thumbnail_action(application: Option<&Value>, double: bool) -> Option<&'static str> {
    let name = setting(application, "ThumbnailClickAction")
        .and_then(Value::as_str)
        .unwrap_or("Default");
    // One case per member of the original's `ThumbnailViewClickAction`, by single or double click
    match (name, double) {
        // `Select` only selects on a click, so the double click is the way to open the file
        ("Select", true) => Some("open-file"),
        // Any other rule (and a missing setting) ran its action on the click; the double click adds nothing to it
        (_, true) => None,
        // The default click: the viewer on the shown pictures for a picture, the system for another file
        ("Default", false) => Some("thumbnail-default"),
        // The viewer on that one picture
        ("OpenImageViewer", false) => Some("view-image"),
        ("OpenFile", false) => Some("open-file"),
        ("OpenFolder", false) => Some("open-folder"),
        // The result text of the task: the short link, else the link
        ("OpenURL", false) => Some("open-result-url"),
        ("EditImage", false) => Some("edit-image"),
        // `Select` and anything unknown only select
        _ => None,
    }
}

/// The action of the menu node `id` (items only; submenus and dividers have none).
pub fn menu_action_of(nodes: &[MenuNode], id: &str) -> Option<Action> {
    // Depth-first over the tree
    for node in nodes {
        // One arm per node kind
        match node {
            MenuNode::Item(item) if item.id == id => return Some(Action::Menu(item.action.clone())),
            MenuNode::Item(_) | MenuNode::Separator { .. } => {}
            MenuNode::Submenu(sub) => {
                // A match deeper in the tree wins
                if let Some(found) = menu_action_of(&sub.items, id) {
                    return Some(found);
                }
            }
        }
    }
    None
}

/// `themeOptions.useSystemTheme` → `ThemeOptions.UseSystemTheme` (the stored documents use the original's casing).
fn pascal_path(path: &str) -> String {
    path.split('.')
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// The request a command action becomes.
fn run_request(id: &str, params: &Value) -> Intent {
    Intent::Run(sx_kernel::Request::new(id, Origin::Ui).params(params.clone()))
}

/// The intents of a menu action chosen outside the window (the tray), none for those another piece owns. Entries that
/// edit the default task settings need the current settings: see [`menu_intents_with`].
pub fn menu_intents(action: &MenuAction) -> Vec<Intent> {
    menu_intents_with(action, &Value::Null, &[])
}

/// Like [`menu_intents`], and the checkbox, radio and tool entries become `settings.set` edits computed from
/// `settings` (the application document's menu members) and the destination `catalog`.
pub fn menu_intents_with(action: &MenuAction, settings: &Value, catalog: &[CatalogEntry]) -> Vec<Intent> {
    // A settings window row may need a command before the window opens
    if let MenuAction::OpenWindow { window, workflow } = action {
        return window_intents(*window, *workflow);
    }
    let mut intents: Vec<Intent> = menu_intent(action).into_iter().collect();
    // An entry that edits the settings writes each changed member
    for write in setting_writes(action, settings, catalog) {
        intents.push(run_request(
            "settings.set",
            &json!({ "section": "application", "path": write.path, "value": write.value }),
        ));
    }
    // A chosen destination that is not set up is told to the user now, not at the first upload
    if let MenuAction::Destination { category, id } = action {
        intents.push(run_request(
            "upload.dest.check",
            &json!({ "id": destination_in_use(settings, category, id) }),
        ));
    }
    intents
}

/// The intents that open a settings window: the workflow to edit is chosen first, then the window opens.
fn window_intents(window: SettingsWindow, workflow: Option<usize>) -> Vec<Intent> {
    let mut intents = Vec::new();
    // Task settings of one workflow name it before the window reads which one to show
    if window == SettingsWindow::TaskSettings {
        intents.push(run_request("workflows.edit_task", &json!({ "index": workflow })));
    }
    // One window kind per settings screen
    let kind = match window {
        SettingsWindow::TaskSettings => ViewportKind::TaskSettings,
        SettingsWindow::HotkeySettings => ViewportKind::HotkeySettings,
        SettingsWindow::DestinationSettings => ViewportKind::DestinationSettings,
        SettingsWindow::CustomUploaderSettings => ViewportKind::CustomUploaderSettings,
        SettingsWindow::ApplicationSettings => ViewportKind::Settings,
    };
    intents.push(Intent::OpenViewport(kind));
    intents
}

/// The intent of a menu action, `None` for those another piece owns (listed in the R5-09 handoff).
fn menu_intent(action: &MenuAction) -> Option<Intent> {
    // One arm per action the window can run itself
    match action {
        // Tools ▸ Index folder opens the Directory indexer window; only the job path (hotkey, tray click) asks for a folder
        // (`$TS apps/desktop/src/main/menu-actions.ts:35`, original `MainMenuBuilder` → `TaskHelpers.OpenDirectoryIndexer`)
        MenuAction::Job {
            job: JobKind::IndexFolder,
            ..
        } => Some(run_request("tools.indexer.open", &json!({}))),
        MenuAction::Job { job, main_window } => Some(run_request(
            "jobs.run",
            &json!({ "job": serde_json::to_value(job).unwrap_or(Value::Null), "mainWindow": main_window }),
        )),
        MenuAction::Workflow { index } => Some(run_request(
            "jobs.run",
            &json!({ "workflow": index, "mainWindow": true }),
        )),
        MenuAction::ShowAbout => Some(Intent::OpenViewport(ViewportKind::About)),
        // Settings windows go through `menu_intents`, which can add a command before the window
        MenuAction::OpenWindow { .. } => None,
        MenuAction::Debug { command } => Some(debug_intent(*command)),
        MenuAction::ShowMainWindow => Some(Intent::OpenViewport(ViewportKind::Main)),
        // A window or monitor picked from the Capture menu; the capture feature supplies the default settings.
        MenuAction::CaptureWindow { window_id } => Some(run_request(
            "capture.window",
            &json!({ "windowId": window_id, "autoHideForm": true }),
        )),
        MenuAction::CaptureMonitor { index } => Some(run_request(
            "capture.monitor",
            &json!({ "monitorIndex": index, "autoHideForm": true }),
        )),
        // The hotkeys feature owns the toggle; a null parameter means "no workflow settings" (the tray item)
        MenuAction::ToggleHotkeys => Some(run_request("hotkeys.toggle_disabled", &Value::Null)),
        // A recent item copies or opens the task at its tray position
        MenuAction::Recent { index, open } => {
            // Open launches the file, Copy puts its path on the clipboard
            let command = if *open { "recent.open" } else { "recent.copy" };
            Some(run_request(command, &json!({ "index": index })))
        }
        // The remote storage browser asks its own feature to open
        MenuAction::OpenTool {
            tool: ExtraTool::RemoteStorageBrowser,
        } => Some(run_request(
            "remote_storage.open_window",
            &json!({ "open": true }),
        )),
        // The two video tools are plain windows: `$TS` opens them with no file (`openWindow("gif-maker", undefined)`).
        // Named one by one so a new `ExtraTool` is a compile error here, not a dead menu entry.
        MenuAction::OpenTool {
            tool: ExtraTool::AnimatedGifMaker,
        } => Some(Intent::OpenViewport(ViewportKind::GifMaker)),
        MenuAction::OpenTool {
            tool: ExtraTool::VideoPlayer,
        } => Some(Intent::OpenViewport(ViewportKind::VideoPlayer)),
        // The toolbar feature owns the strip: the entry toggles it like the `ToggleActionsToolbar` job
        MenuAction::ToggleActionsToolbar => Some(run_request("actions_toolbar.toggle", &json!({}))),
        // The update feature owns the check; a manual one says "up to date" or the failure (macOS application menu)
        MenuAction::CheckForUpdates => Some(run_request("update.check", &json!({ "manual": true }))),
        MenuAction::ToggleAfterCapture { .. }
        | MenuAction::ToggleAfterUpload { .. }
        | MenuAction::Destination { .. }
        | MenuAction::Restart { .. }
        | MenuAction::ToggleShowCursor
        | MenuAction::SetScreenshotDelay { .. }
        | MenuAction::OpenLink { .. }
        | MenuAction::SetImageEffectPreset { .. }
        | MenuAction::SetToolVisible { .. }
        | MenuAction::Exit => None,
    }
}

/// The intent of a Debug entry: the log opens its window, every test sends through the tasks feature's own command.
fn debug_intent(command: DebugCommand) -> Intent {
    // One arm per entry of the Debug menu
    match command {
        DebugCommand::ShowLog => Intent::OpenViewport(ViewportKind::DebugLog),
        // Original: `MainWindowIntegration.Execute` TestImageUpload ... TestUrlSharing, named as the menu names them
        DebugCommand::TestImageUpload
        | DebugCommand::TestTextUpload
        | DebugCommand::TestFileUpload
        | DebugCommand::TestUrlShortener
        | DebugCommand::TestUrlSharing => {
            run_request("tasks.debug_test", &json!({ "command": command.name() }))
        }
    }
}

/// The intents of one action.
fn action_intents(action: &Action, settings: &Value, catalog: &[CatalogEntry]) -> Vec<Intent> {
    // One arm per action
    match action {
        Action::Command { id, params } => vec![run_request(id, params)],
        Action::Menu(menu) => menu_intents_with(menu, settings, catalog),
        Action::SetSetting { path, value } => vec![run_request(
            "settings.set",
            &json!({ "section": "application", "path": pascal_path(path), "value": value }),
        )],
        Action::DropFiles(paths) => paths
            .iter()
            .map(|p| {
                run_request(
                    "jobs.run",
                    &json!({ "job": "FileUpload", "file": p, "mainWindow": true }),
                )
            })
            .collect(),
        Action::Topmost(_) | Action::RefreshMenu(_) => Vec::new(),
    }
}

/// Pushes the intents of `actions`; the menu entries that edit settings see no settings here.
pub fn apply_actions(actions: &[Action], intents: &mut Intents) {
    apply_actions_with(actions, intents, &Value::Null, &[]);
}

/// Pushes the intents of `actions`; `settings` and `catalog` give the checkbox and radio entries their current state.
pub fn apply_actions_with(
    actions: &[Action],
    intents: &mut Intents,
    settings: &Value,
    catalog: &[CatalogEntry],
) {
    // Actions keep their order
    for action in actions {
        for intent in action_intents(action, settings, catalog) {
            intents.push(intent);
        }
    }
}
