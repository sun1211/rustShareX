//! What the user did in the settings window and the commands it becomes.
//!
//! Drawing returns [`Action`]s; [`apply_actions`] turns them into shell intents, so the frame stays "read, draw,
//! report".

use serde_json::{Value, json};
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_shell::intents::{Intent, Intents};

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
    /// The restart banner's button.
    RestartNow,
}

/// The intent an action becomes; `None` for the actions the window handles itself.
pub fn action_intent(action: &Action) -> Option<Intent> {
    // One command per action that leaves the window
    let (command, params) = match action {
        Action::Navigate(_) => return None,
        Action::Set { path, value } => (
            "settings.set",
            json!({ "section": "application", "path": path, "value": value }),
        ),
        Action::Run(name) => (command_of(name)?, json!({})),
        Action::RestartNow => ("app.restart", json!({})),
    };
    Some(Intent::Run(Request::new(command, Origin::Ui).params(params)))
}

/// The kernel command a button name stands for; `None` when the button opens a dialog the window owns.
fn command_of(name: &str) -> Option<&'static str> {
    // Only the buttons that run a command by themselves are listed
    match name {
        "reset-settings" => Some("settings.reset"),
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
