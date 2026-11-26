//! The notification part of the task settings (`$TS TaskSettingsGeneral`), passed by the caller with every request.
//!
//! Original: `TaskSettingsGeneral` (`ToastWindow*`, `PlaySoundAfter*`, `UseCustom*Sound`). The effective settings of a
//! task belong to the workflow/settings features; this feature only reads what it is given.

use serde::{Deserialize, Serialize};
use sx_contracts::flags::ToastClickAction;

/// Where the toast window sits on the monitor (`ImageContentAlignment`, nine positions).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToastPlacement {
    /// Top-left corner.
    TopLeft,
    /// Top edge, centred.
    TopCenter,
    /// Top-right corner.
    TopRight,
    /// Left edge, centred.
    MiddleLeft,
    /// Centre of the monitor.
    MiddleCenter,
    /// Right edge, centred.
    MiddleRight,
    /// Bottom-left corner.
    BottomLeft,
    /// Bottom edge, centred.
    BottomCenter,
    /// Bottom-right corner (the original's default).
    #[default]
    BottomRight,
}

/// One action button of the toast (`NotificationActionButton`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToastButton {
    /// What the button does.
    pub action: ToastClickAction,
    /// Custom label; empty means the action's own name.
    #[serde(default)]
    pub label: Option<String>,
    /// Custom icon path.
    #[serde(default)]
    pub icon: Option<String>,
    /// Close the toast after the action ran.
    #[serde(default = "yes")]
    pub dismiss_notification: bool,
}

/// Serde default for flags that are on unless the file says otherwise.
fn yes() -> bool {
    true
}

/// The notification settings of one task (every field has the original's default).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotificationSettings {
    /// `PlaySoundAfterCapture`.
    pub play_sound_after_capture: bool,
    /// `PlaySoundAfterUpload` (also gates the error sound).
    pub play_sound_after_upload: bool,
    /// `PlaySoundAfterAction`.
    pub play_sound_after_action: bool,
    /// `ShowToastNotificationAfterTaskCompleted`.
    pub show_toast_notification_after_task_completed: bool,
    /// `ToastWindowDuration`, seconds.
    pub toast_window_duration: f64,
    /// `ToastWindowFadeDuration`, seconds.
    pub toast_window_fade_duration: f64,
    /// `ToastWindowPlacement`.
    pub toast_window_placement: ToastPlacement,
    /// `ToastWindowLeftClickAction`.
    pub toast_window_left_click_action: ToastClickAction,
    /// `ToastWindowRightClickAction`.
    pub toast_window_right_click_action: ToastClickAction,
    /// `ToastWindowMiddleClickAction`.
    pub toast_window_middle_click_action: ToastClickAction,
    /// `ToastWindowButtons`.
    pub toast_window_buttons: Vec<ToastButton>,
    /// `ToastWindowAutoHide`: a new capture or recording closes the toast still on screen.
    pub toast_window_auto_hide: bool,
    /// `DisableNotificationsOnFullscreen`.
    pub disable_notifications_on_fullscreen: bool,
    /// `UseCustomCaptureSound`.
    pub use_custom_capture_sound: bool,
    /// `CustomCaptureSoundPath`.
    pub custom_capture_sound_path: String,
    /// `UseCustomTaskCompletedSound`.
    pub use_custom_task_completed_sound: bool,
    /// `CustomTaskCompletedSoundPath`.
    pub custom_task_completed_sound_path: String,
    /// `UseCustomActionCompletedSound`.
    pub use_custom_action_completed_sound: bool,
    /// `CustomActionCompletedSoundPath`.
    pub custom_action_completed_sound_path: String,
    /// `UseCustomErrorSound`.
    pub use_custom_error_sound: bool,
    /// `CustomErrorSoundPath`.
    pub custom_error_sound_path: String,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        // The default buttons of the original: copy image, annotate, pin, upload.
        let button = |action| ToastButton {
            action,
            label: None,
            icon: None,
            dismiss_notification: true,
        };
        Self {
            play_sound_after_capture: true,
            play_sound_after_upload: true,
            play_sound_after_action: true,
            show_toast_notification_after_task_completed: true,
            toast_window_duration: 3.0,
            toast_window_fade_duration: 1.0,
            toast_window_placement: ToastPlacement::BottomRight,
            toast_window_left_click_action: ToastClickAction::OpenUrl,
            toast_window_right_click_action: ToastClickAction::CloseNotification,
            toast_window_middle_click_action: ToastClickAction::AnnotateImage,
            toast_window_buttons: vec![
                button(ToastClickAction::CopyImageToClipboard),
                button(ToastClickAction::AnnotateImage),
                button(ToastClickAction::PinToScreen),
                button(ToastClickAction::Upload),
            ],
            toast_window_auto_hide: true,
            disable_notifications_on_fullscreen: false,
            use_custom_capture_sound: false,
            custom_capture_sound_path: String::new(),
            use_custom_task_completed_sound: false,
            custom_task_completed_sound_path: String::new(),
            use_custom_action_completed_sound: false,
            custom_action_completed_sound_path: String::new(),
            use_custom_error_sound: false,
            custom_error_sound_path: String::new(),
        }
    }
}
