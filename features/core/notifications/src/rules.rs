//! Pure rules of the notification feature: which toast actions are available, which sound plays, the hotkey texts.
//!
//! Original: `NotificationWindow.CanExecute`, `TaskHelpers.PlayNotificationSoundAsync`, `TaskHelpers.ToggleHotkeys`,
//! `HotkeyManager.ShowFailedHotkeys`. Ported from: `$TS services/{notification-service,hotkey-notices}.ts`.

use crate::settings::{NotificationSettings, ToastButton};
use serde::{Deserialize, Serialize};
use sx_contracts::flags::ToastClickAction;

/// The action a tip's own click reports. It is not a `ToastClickAction` of the original: a tip has no file or URL, so
/// its click runs the command the caller attached (rebuild-only: a permission toast opens the checklist).
pub const TIP_CLICK: &str = "ShareX.TipClick";

/// What a toast is about; decides which actions are available.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ToastContext {
    /// Bold first line.
    pub title: String,
    /// Body text.
    pub text: String,
    /// Result URL, if the task made one.
    pub url: Option<String>,
    /// File the task wrote, if any.
    pub file_path: Option<String>,
    /// The file is an image (annotate, copy image and pin need one).
    pub is_image_file: bool,
    /// Picture shown in the toast.
    pub image_path: Option<String>,
}

/// True when `value` holds a non-empty string.
fn present(value: &Option<String>) -> bool {
    // An empty string counts as absent, as in the original.
    value.as_deref().is_some_and(|v| !v.is_empty())
}

/// `NotificationWindow.CanExecute`: whether `action` has something to act on.
pub fn can_execute(action: ToastClickAction, ctx: &ToastContext) -> bool {
    let has_file = present(&ctx.file_path);
    let has_url = present(&ctx.url);
    // Each action needs a different part of the context.
    match action {
        // Closing needs nothing.
        ToastClickAction::CloseNotification => true,
        // Image actions need an image file.
        ToastClickAction::AnnotateImage
        | ToastClickAction::CopyImageToClipboard
        | ToastClickAction::PinToScreen => has_file && ctx.is_image_file,
        // File actions need a file.
        ToastClickAction::CopyFile
        | ToastClickAction::CopyFilePath
        | ToastClickAction::OpenFile
        | ToastClickAction::OpenFolder
        | ToastClickAction::Upload
        | ToastClickAction::DeleteFile => has_file,
        // URL actions accept a URL or fall back to the file.
        ToastClickAction::CopyUrl | ToastClickAction::OpenUrl => has_url || has_file,
    }
}

/// Buttons whose action is unavailable are hidden.
pub fn available_buttons(buttons: &[ToastButton], ctx: &ToastContext) -> Vec<ToastButton> {
    buttons
        .iter()
        .filter(|b| can_execute(b.action, ctx))
        .cloned()
        .collect()
}

/// The command a click on `action` runs (`None` for closing, which this feature does itself). The owning features
/// register these ids; the toast window (R5-12) never calls them directly.
pub fn action_command(action: ToastClickAction) -> Option<&'static str> {
    // Closing is handled by the feature itself.
    if action == ToastClickAction::CloseNotification {
        return None;
    }
    // Every other action has one row in the table.
    TOAST_ACTIONS
        .iter()
        .find(|(a, _, _)| *a == action)
        .map(|(_, command, _)| *command)
}

/// Every toast action with its command id and label key, in the order of the enum (the contribution table).
pub const TOAST_ACTIONS: [(ToastClickAction, &str, &str); 12] = [
    (
        ToastClickAction::CloseNotification,
        "toast.close",
        "toast.action.close",
    ),
    (
        ToastClickAction::AnnotateImage,
        "toast.annotate_image",
        "toast.action.annotate_image",
    ),
    (
        ToastClickAction::CopyImageToClipboard,
        "toast.copy_image",
        "toast.action.copy_image",
    ),
    (
        ToastClickAction::CopyFile,
        "toast.copy_file",
        "toast.action.copy_file",
    ),
    (
        ToastClickAction::CopyFilePath,
        "toast.copy_file_path",
        "toast.action.copy_file_path",
    ),
    (
        ToastClickAction::CopyUrl,
        "toast.copy_url",
        "toast.action.copy_url",
    ),
    (
        ToastClickAction::OpenFile,
        "toast.open_file",
        "toast.action.open_file",
    ),
    (
        ToastClickAction::OpenFolder,
        "toast.open_folder",
        "toast.action.open_folder",
    ),
    (
        ToastClickAction::OpenUrl,
        "toast.open_url",
        "toast.action.open_url",
    ),
    (ToastClickAction::Upload, "toast.upload", "toast.action.upload"),
    (ToastClickAction::PinToScreen, "toast.pin", "toast.action.pin"),
    (
        ToastClickAction::DeleteFile,
        "toast.delete_file",
        "toast.action.delete_file",
    ),
];

/// The four notification sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotificationSound {
    /// After a capture.
    Capture,
    /// After a task finished.
    TaskCompleted,
    /// After a tool action (hotkeys toggled…).
    ActionCompleted,
    /// After a failure.
    Error,
}

/// What to play for one event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundPlan {
    /// The settings allow the sound.
    pub enabled: bool,
    /// Custom file that replaces the built-in sound.
    pub custom: Option<String>,
    /// Name of the built-in sound (`SoundPlayer` names).
    pub builtin: &'static str,
}

/// A custom file is used only when its switch is on and the path is not empty.
fn custom(on: bool, path: &str) -> Option<String> {
    // The switch and a non-empty path are both required.
    (on && !path.is_empty()).then(|| path.to_owned())
}

/// Which setting enables each sound and which custom file replaces it (flow 07 §6).
pub fn sound_plan(sound: NotificationSound, g: &NotificationSettings) -> SoundPlan {
    // Each sound reads its own switch and custom file.
    match sound {
        NotificationSound::Capture => SoundPlan {
            enabled: g.play_sound_after_capture,
            custom: custom(g.use_custom_capture_sound, &g.custom_capture_sound_path),
            builtin: "capture",
        },
        NotificationSound::TaskCompleted => SoundPlan {
            enabled: g.play_sound_after_upload,
            custom: custom(
                g.use_custom_task_completed_sound,
                &g.custom_task_completed_sound_path,
            ),
            builtin: "taskCompleted",
        },
        NotificationSound::ActionCompleted => SoundPlan {
            enabled: g.play_sound_after_action,
            custom: custom(
                g.use_custom_action_completed_sound,
                &g.custom_action_completed_sound_path,
            ),
            builtin: "actionCompleted",
        },
        // The error sound shares `PlaySoundAfterUpload`.
        NotificationSound::Error => SoundPlan {
            enabled: g.play_sound_after_upload,
            custom: custom(g.use_custom_error_sound, &g.custom_error_sound_path),
            builtin: "error",
        },
    }
}

/// The toast text of the hotkey toggle (`Strings.TaskHelpers_ToggleHotkeys_Hotkeys_disabled_/_enabled_`).
pub fn hotkeys_toggled_text(disabled: bool) -> &'static str {
    // One text per state.
    if disabled {
        "Hotkeys disabled."
    } else {
        "Hotkeys enabled."
    }
}

/// Title and text of the failed-registration warning.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailedHotkeysMessage {
    /// Dialog title.
    pub title: String,
    /// Dialog text.
    pub text: String,
}

/// The warning after start-up registration, listing only the hotkeys that failed (`HotkeyManager.ShowFailedHotkeys`);
/// names the Snipping Tool when Windows 11 holds PrtSc (flow 03 §5) and, on macOS, the system shortcuts and Accessibility.
pub fn failed_hotkeys_message(
    labels: &[String],
    snipping_tool_hint: bool,
    macos_hint: bool,
) -> FailedHotkeysMessage {
    // "hotkey" or "hotkeys".
    let noun = if labels.len() > 1 { "hotkeys" } else { "hotkey" };
    // One "[Ctrl + PrtSc] Region capture" line per failure.
    let lines = labels.join("\n");
    let mut text = format!(
        "Unable to register {noun}:\n\n{lines}\n\nPlease select a different hotkey or quit the conflicting application and reopen ShareX."
    );
    // Windows 11 gives PrtSc to the Snipping Tool unless the setting is off.
    if snipping_tool_hint {
        text.push_str("\n\nWindows uses the Print Screen key to open the Snipping Tool. Turn off \"Use the Print screen key to open screen capture\" in the Windows keyboard settings to give it to ShareX.");
    }
    // macOS refuses combinations that a system shortcut or another app holds; media keys also need Accessibility.
    if macos_hint {
        text.push_str("\n\nmacOS keeps shortcuts used by the system or by another app (System Settings > Keyboard > Keyboard Shortcuts). Media-key hotkeys also need ShareX turned on in System Settings > Privacy & Security > Accessibility.");
    }
    FailedHotkeysMessage {
        title: "ShareX - Hotkey registration failed".to_owned(),
        text,
    }
}
