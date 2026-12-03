//! What the user did on the toast and the commands it becomes (flow 16 §1).
//!
//! Drawing returns [`Action`]s; [`apply_actions`] turns them into shell intents, so the frame stays "read, draw, report".

use super::logic::asks_first;
use crate::state::Toast;
use serde_json::json;
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_kernel::i18n::I18n;
use sx_shell::intents::{Intent, Intents};
use sx_shell::prompts::{MessageBoxButtons, MessageBoxIcon, MessageBoxRequest, PromptKind};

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

/// The question before the file of `toast` is deleted: the original's message box (Yes or No, titled
/// "ShareX - File delete confirmation"). Only a Yes runs `toast.delete_file`; No and Esc run nothing, so the file stays.
fn ask_to_delete(toast: &Toast, i18n: &I18n) -> Intent {
    let kind = PromptKind::Message(MessageBoxRequest {
        caption: Some(format!(
            "{} - {}",
            i18n.tr("app.name"),
            i18n.tr("toast.confirm.delete_file.title")
        )),
        message: i18n.tr("toast.confirm.delete_file.message"),
        buttons: MessageBoxButtons::YesNo,
        icon: MessageBoxIcon::Question,
        // The shell's own confirmation (`NeedsForce`) also starts on No, so Enter never deletes
        default_button: 1,
    });
    // The delete gets the file and the link the toast shows, as every toast action does
    let delete = Request::new("toast.delete_file", Origin::Ui)
        .params(json!({ "filePath": toast.file_path, "url": toast.url }));
    Intent::ShowPrompt {
        kind,
        force_on_yes: Some(delete),
    }
}

/// The intent of `action` on `toast`: the command request of the action, or the question a delete asks first.
pub fn action_intent(toast: &Toast, action: &Action, i18n: &I18n) -> Intent {
    let id = toast.id;
    // One command per action; a click on DeleteFile becomes the question
    let (command, params) = match action {
        Action::Click(name) if asks_first(name, toast) => return ask_to_delete(toast, i18n),
        Action::Click(name) => ("notifications.click", json!({ "id": id, "action": name })),
        Action::Close => ("notifications.close", json!({ "id": id })),
        Action::Hover(hovered) => ("notifications.hover", json!({ "id": id, "hovered": hovered })),
    };
    Intent::Run(Request::new(command, Origin::Ui).params(params))
}

/// Pushes the intents of `actions` on `toast`, in order.
pub fn apply_actions(toast: &Toast, actions: &[Action], intents: &mut Intents, i18n: &I18n) {
    for action in actions {
        intents.push(action_intent(toast, action, i18n));
    }
}
