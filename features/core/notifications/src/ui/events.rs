//! What the user did on the toast and the commands it becomes (flow 16 §1).
//!
//! Drawing returns [`Action`]s; [`apply_actions`] turns them into shell intents, so the frame stays "read, draw, report".

use serde_json::json;
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_shell::intents::{Intent, Intents};

/// One thing the user asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// A click or button press that runs the named `ToastClickAction`.
    Click(String),
    /// The toast closes itself (a dismissing button).
    Close,
    /// The pointer entered or left the toast.
    Hover(bool),
}

/// The command request of `action` on toast `id`.
pub fn action_intent(id: u64, action: &Action) -> Intent {
    // One command per action
    let (command, params) = match action {
        Action::Click(name) => ("notifications.click", json!({ "id": id, "action": name })),
        Action::Close => ("notifications.close", json!({ "id": id })),
        Action::Hover(hovered) => ("notifications.hover", json!({ "id": id, "hovered": hovered })),
    };
    Intent::Run(Request::new(command, Origin::Ui).params(params))
}

/// Pushes the intents of `actions`, in order.
pub fn apply_actions(id: u64, actions: &[Action], intents: &mut Intents) {
    for action in actions {
        intents.push(action_intent(id, action));
    }
}
