//! The task settings window as the shell's window content: reads the target and the settings, draws the pages and
//! sends each accepted edit on as a command.
//!
//! Original: `TaskSettingsForm`. Ported from: `$TS packages/ui-dom/src/settings/task/task.tsx`. The default settings are
//! saved through `settings.set` (`DefaultTaskSettings.<path>`); a workflow keeps its own copy through
//! `workflows.set_task_settings`.
use super::task_render::{TaskDraw, show_page_cards, show_task};
use super::task_state::{Overlay, TaskAction, TaskState};
use crate::state::{TaskTarget, WorkflowsState};
use crate::task::edit::{Change, Refusal, Target, get, read_doc, set, set_checked};
use crate::task::pages::{Mode, pages};
use crate::task::values::{ListEntry, time_zone_entries};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_settings_model::{Page, Support};
use sx_sharex_json::Value;
use sx_shell::intents::{Intent, Intents};
use sx_shell::kinds::ViewportKind;
use sx_shell::windows::{WindowContent, WindowCx};

/// The host's run-time lists (devices, OCR languages, time zones) by source name.
pub type ListSource = Box<dyn Fn(&str) -> Vec<ListEntry>>;

/// The window content registered for `ViewportKind::TaskSettings`.
pub struct TaskSettingsWindow {
    state: TaskState,
    cache: Option<(Mode, Vec<Page>)>,
    platform: String,
    features: Box<dyn Fn(&str) -> Support>,
    lists: ListSource,
    last_target: Option<Option<usize>>,
    dialogs: Option<Arc<dyn Dialogs>>,
}

impl TaskSettingsWindow {
    /// A window for a platform; `features` answers platform support by name and `lists` the host's devices, OCR
    /// languages and time zones by source.
    pub fn new(platform: &str, features: Box<dyn Fn(&str) -> Support>, lists: ListSource) -> Self {
        Self {
            state: TaskState::default(),
            cache: None,
            platform: platform.to_owned(),
            features,
            lists,
            last_target: None,
            dialogs: None,
        }
    }

    /// Picks the files of the Browse… buttons through `dialogs`; without them a press does nothing.
    #[must_use]
    pub fn with_dialogs(mut self, dialogs: Arc<dyn Dialogs>) -> Self {
        self.dialogs = Some(dialogs);
        self
    }

    /// Asks the file dialog for a sound file; the picked file is an ordinary edit of the setting at `path`, a
    /// cancelled dialog changes nothing.
    fn pick_file(&self, path: &str) -> Option<TaskAction> {
        let dialogs = self.dialogs.as_ref()?;
        // The sounds are WAV files (`$TS` `DIALOGS.sound`)
        let options = FileDialogOptions {
            extensions: vec!["wav".to_owned()],
            ..FileDialogOptions::default()
        };
        // A failed or cancelled dialog is "nothing chosen"
        let file = dialogs.open_files(&options).ok()?.into_iter().next()?;
        Some(TaskAction::Set {
            path: sx_settings_model::document_path(path),
            value: Value::from(file.to_string_lossy().into_owned()),
        })
    }
}

/// The mode of a target.
fn get_mode(index: Option<usize>) -> Mode {
    // Only a workflow has the Task page and the override cards
    match index {
        Some(_) => Mode::Workflow,
        None => Mode::Default,
    }
}

/// The target of the window.
fn get_target(index: Option<usize>) -> Target {
    // A workflow by its position, else the defaults
    match index {
        Some(i) => Target::Workflow(i),
        None => Target::Default,
    }
}

/// The command intent of one accepted change.
fn intent_of(change: &Change, path: &str) -> Option<Intent> {
    // The defaults save the one path; a workflow saves its whole own settings
    match change {
        Change::Defaults(next) => {
            let value = read_doc(next, path).and_then(|v| serde_json::to_value(v).ok())?;
            Some(Intent::Run(Request::new("settings.set", Origin::Ui).params(
                json!({
                    "section": "application",
                    "path": format!("DefaultTaskSettings.{path}"),
                    "value": value,
                }),
            )))
        }
        Change::Workflow { index, task } => {
            let task_settings = serde_json::to_value(task).ok()?;
            Some(Intent::Run(
                Request::new("workflows.set_task_settings", Origin::Ui).params(json!({
                    "index": index,
                    "taskSettings": task_settings,
                })),
            ))
        }
    }
}

/// The names of the programs a change adds, for the approval dialog.
fn names_of(programs: &[Value]) -> Vec<String> {
    programs
        .iter()
        .map(|p| {
            let name = read_doc(p, "Name").and_then(Value::as_str).unwrap_or("");
            let path = read_doc(p, "Path").and_then(Value::as_str).unwrap_or("");
            format!("{name}: {path}")
        })
        .collect()
}

/// The OCR documentation page (original `Links.DocsOCR`, `Docs + "/ocr"`).
const OCR_HELP_URL: &str = "https://getsharex.com/docs/ocr";

/// The command that hands `OCR_HELP_URL` to the platform launcher. `$TS` ships "OCR help…" disabled (`task-pages.ts:297`,
/// `pending: "P7-09"`); the plan owner added the original's one link instead (labelled addition over `$TS`, plan E1).
fn ocr_help() -> Intent {
    // The tasks feature's link command opens a URL through the launcher
    Intent::Run(Request::new("toast.open_url", Origin::Ui).params(json!({ "url": OCR_HELP_URL })))
}

/// The host command of a button.
fn run_command(command: &str, intents: &mut Intents) {
    // One window or link per button name; the other buttons are not wired here
    match command {
        "ffmpeg-options" => intents.push(Intent::OpenViewport(ViewportKind::FfmpegOptions)),
        "image-effects-config" => intents.push(Intent::OpenViewport(ViewportKind::ImageEffects)),
        "ocr-help" => intents.push(ocr_help()),
        _ => {}
    }
}

impl TaskSettingsWindow {
    /// Forgets the state of the previous target.
    fn reset_target(&mut self, index: Option<usize>) {
        self.last_target = Some(index);
        self.state = TaskState::default();
        self.cache = None;
    }

    /// Applies one action against the current settings.
    fn apply(
        &mut self,
        action: TaskAction,
        (target, defaults, list): (Target, &Value, &[Value]),
        intents: &mut Intents,
    ) {
        // 1. Which path and how it is checked
        let (path, value, approved) = match action {
            TaskAction::Set { path, value } => (path, value, false),
            TaskAction::Approved { path, value } => (path, value, true),
            // Run asks the host, not the settings
            TaskAction::Run(command) => return run_command(command, intents),
        };
        let mut asked: Vec<Value> = Vec::new();
        // 2. An approved list skips the question; a new or changed program is asked about first
        let result = match approved {
            true => set(target, &path, &value, defaults, list),
            false => set_checked(target, &path, &value, defaults, list, &mut |changed| {
                asked = changed.to_vec();
                false
            }),
        };
        // 3. Accepted edits go on as commands; a program waits for the user's answer; the rest is refused silently
        match result {
            Ok(change) => {
                // A change that cannot be serialised is dropped
                if let Some(intent) = intent_of(&change, &sx_settings_model::document_path(&path)) {
                    intents.push(intent);
                }
            }
            Err(Refusal::Declined) => {
                self.state.overlay = Some(Overlay::Approve {
                    path,
                    list: value,
                    names: names_of(&asked),
                });
            }
            Err(
                Refusal::UnknownPath
                | Refusal::InvalidValue
                | Refusal::UnknownWorkflow
                | Refusal::NotOverridden,
            ) => {}
        }
    }
}

/// What one frame draws of the settings.
#[derive(Clone, Copy)]
enum Shown<'a> {
    /// The whole window: the page tree, the title and the cards of the chosen page.
    Window,
    /// The cards of one page alone (the form another window holds, `$TS` `TaskPageControls`).
    Page(&'a str),
}

impl TaskSettingsWindow {
    /// Draws the cards of the page `page` of the default task settings inside another window: no title, no page tree.
    /// An edit is the same checked `settings.set` the Task settings window sends.
    pub fn show_page(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>, page: &str) {
        self.show_in(ui, cx, None, Shown::Page(page));
    }

    /// One frame of `shown` for the target `index` (a workflow, or the defaults when `None`).
    fn show_in(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>, index: Option<usize>, shown: Shown<'_>) {
        // Without a store or a target there is nothing to draw
        let Some(store) = cx.view.get::<WorkflowsState>() else {
            // No store
            return;
        };
        let target = get_target(index);
        // A workflow that is gone draws nothing
        let Some(config) = get(target, &store.defaults, &store.workflows) else {
            // No such workflow
            return;
        };
        // A new target starts at its first page with no overlay
        let mode = get_mode(index);
        // The target changed since the last frame
        if self.last_target != Some(index) {
            self.reset_target(index);
        }
        let all = &self.cache.get_or_insert_with(|| (mode, pages(mode))).1;
        // The first page opens when none is chosen
        if !all.iter().any(|p| p.id == self.state.selected) {
            self.state.selected = all.first().map(|p| p.id.to_owned()).unwrap_or_default();
        }
        let lists = &self.lists;
        let zones = |source: &str| {
            // The zone list is static; the host lists the rest
            if source == "time-zones" {
                return time_zone_entries();
            }
            lists(source)
        };
        let draw = TaskDraw {
            theme: cx.theme,
            i18n: cx.i18n,
            pages: all,
            config: &config,
            features: &*self.features,
            platform: &self.platform,
            lists: &zones,
        };
        // Draw what this frame shows, then apply the actions to the settings
        let actions = match shown {
            Shown::Window => show_task(ui, &draw, &mut self.state),
            Shown::Page(page) => show_page_cards(ui, &draw, &mut self.state, page),
        };
        let defaults = store.defaults.clone();
        let workflows = store.workflows.clone();
        // A Browse… press is answered by the file dialog; the picked file goes through the same checked edit
        let picked = self.state.pick.take().and_then(|path| self.pick_file(&path));
        // Each action goes through the checked edit
        for action in actions.into_iter().chain(picked) {
            self.apply(action, (target, &defaults, &workflows), cx.intents);
        }
    }
}

impl WindowContent for TaskSettingsWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // The window shows the target the store points at: a workflow, or the defaults
        let index = cx.view.get::<TaskTarget>().and_then(|t| t.index);
        self.show_in(ui, cx, index, Shown::Window);
    }
}
