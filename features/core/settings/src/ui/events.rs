//! What the user did in the settings window and the commands it becomes.
//!
//! Drawing returns [`Action`]s; [`apply_actions`] turns them into shell intents, so the frame stays "read, draw,
//! report".

use serde_json::{Value, json};
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_shell::intents::{Intent, Intents};
use sx_shell::panels::PanelEvent;

/// One thing the user asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// A page was chosen in the navigation.
    Navigate(String),
    /// A control changed the setting at the document path.
    Set {
        /// Dotted document path (`ThemeOptions.UseSystemTheme`).
        path: String,
        /// The new value.
        value: Value,
    },
    /// A button asked for the host command of the control (`export-backup`, `reset-settings`, …).
    Run(&'static str),
    /// A Browse… button asked for a folder to store at the document path; the window asks the host.
    Browse {
        /// Dotted document path of the setting the folder goes to.
        path: String,
    },
    /// The restart banner's button.
    RestartNow,
    /// The clipboard formats editor was used.
    Format(FormatAction),
    /// A page panel of another feature asked for something (the checklist's Refresh and Settings buttons).
    Panel(PanelEvent),
    /// An integration switch was flipped.
    Integration {
        /// The row id.
        id: String,
        /// The new state of the switch.
        on: bool,
    },
    /// A store button of a browser row asked the host to open its page.
    OpenUrl(&'static str),
    /// An Open… button asked the host to open this folder in the file manager.
    OpenPath(String),
}

/// What the user did in the clipboard formats editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatAction {
    /// A row was selected.
    Select(usize),
    /// Add was pressed.
    Add,
    /// Edit was pressed.
    Edit,
    /// Remove was pressed.
    Remove,
    /// The description text changed.
    Description(String),
    /// The format text changed.
    Text(String),
    /// A variable button was pressed.
    Insert(&'static str),
    /// Save was pressed.
    Save,
    /// Cancel was pressed.
    Cancel,
}

/// The intent an action becomes; `None` for the actions the window handles itself.
pub fn action_intent(action: &Action) -> Option<Intent> {
    // One command per action that leaves the window
    let (command, params) = match action {
        // The window's own actions (pages, editors) never leave it
        Action::Navigate(_) | Action::Format(_) | Action::Integration { .. } => return None,
        // A store page is opened by the window's host, not by a command
        Action::OpenUrl(_) => return None,
        // A folder is opened by the window's host too
        Action::OpenPath(_) => return None,
        // A Browse… press is answered by the window's folder dialog, not by a command
        Action::Browse { .. } => return None,
        Action::Set { path, value } => (
            "settings.set",
            json!({ "section": "application", "path": path, "value": value }),
        ),
        Action::Run(name) => command_of(name)?,
        // A panel's event is its feature's command or a window to open
        Action::Panel(event) => return Some(panel_intent(event)),
        // The shell quits and the host starts the app again
        Action::RestartNow => return Some(Intent::Restart),
    };
    Some(Intent::Run(Request::new(command, Origin::Ui).params(params)))
}

/// The intent a page panel's event becomes.
fn panel_intent(event: &PanelEvent) -> Intent {
    // One intent per kind of event
    match event {
        PanelEvent::Run { id, params } => {
            Intent::Run(Request::new(id.clone(), Origin::Ui).params(params.clone()))
        }
        PanelEvent::Open(kind) => Intent::OpenViewport(*kind),
    }
}

/// The command and parameters a button name stands for; `None` when the window owns the button.
fn command_of(name: &str) -> Option<(&'static str, Value)> {
    // The dialogs open from the store: the command sets their state and the shell shows the window
    match name {
        "export-backup" => Some(("settings.backup.open", json!({ "op": "export" }))),
        "import-backup" => Some(("settings.backup.open", json!({ "op": "import" }))),
        "reset-settings" => Some(("settings.backup.open", json!({ "op": "reset" }))),
        "change-personal-folder" => Some(("settings.backup.open", json!({ "op": "personal-folder" }))),
        "import-existing" => Some(("settings.wizard.open", json!({}))),
        // The screenshots folder's Open… is the shell job of the same name (`$TS` `openFolder({ which: "screenshots" })`)
        "open-screenshots-folder" => Some(("jobs.run", json!({ "job": "OpenScreenshotsFolder" }))),
        // Opens the quick task menu editor window (`$TS` `quickTasks.openEditor`)
        "edit-quick-task-menu" => Some(("quick_tasks.open_editor", json!({}))),
        // Opens the print options window only to edit the saved print settings (`$TS` `print.editSettings`)
        "print-settings" => Some(("print.edit_settings", json!({}))),
        // The dev feed and the usual update window; a manual check says "up to date" (`$TS` `checkNow("Dev")`)
        "install-dev-build" => Some(("update.check", json!({ "channel": "Dev", "manual": true }))),
        _ => None,
    }
}

/// Pushes the intents of `actions`, in order.
pub fn apply_actions(actions: &[Action], intents: &mut Intents) {
    // One round per action, in the order the user made them
    for action in actions {
        // Actions the window handles itself have no intent
        if let Some(intent) = action_intent(action) {
            intents.push(intent);
        }
    }
}
