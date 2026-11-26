//! The toast on screen and the counters `state.inspect` shows. Titles, texts, paths and URLs are user content, so the
//! toast itself is skipped when the state is inspected (convention §13).

use crate::rules::TIP_CLICK;
use crate::settings::{ToastButton, ToastPlacement};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use sx_contracts::flags::ToastClickAction;
use sx_platform::sound::SoundPlayer;

/// The toast window's fixed size (the rebuild does not make it a setting).
pub const TOAST_SIZE: (u32, u32) = (400, 300);

/// A command a tip runs when it is clicked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClickCommand {
    /// Command id.
    pub id: String,
    /// JSON params.
    #[serde(default)]
    pub params: Value,
}

/// Everything the toast window needs to draw and to report clicks.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Toast {
    /// Identifies the toast; clicks and timers of an older toast carry an older id and are ignored.
    pub id: u64,
    /// Bold first line.
    pub title: String,
    /// Body text.
    pub text: String,
    /// Seconds the toast stays fully visible.
    pub duration_seconds: f64,
    /// Seconds of the fade after that.
    pub fade_seconds: f64,
    /// Where it sits.
    pub placement: ToastPlacement,
    /// Window size in points.
    pub size: (u32, u32),
    /// Picture to show.
    pub image_path: Option<String>,
    /// The task's file.
    pub file_path: Option<String>,
    /// The task's URL.
    pub url: Option<String>,
    /// Buttons whose action is available.
    pub buttons: Vec<ToastButton>,
    /// Left click action (`ShareX.TipClick` for a tip with its own command).
    pub left_click: String,
    /// Right click action.
    pub right_click: ToastClickAction,
    /// Middle click action.
    pub middle_click: ToastClickAction,
    /// The pointer is over the toast (the countdown is paused).
    pub hovered: bool,
    /// The file is an image.
    pub is_image_file: bool,
    /// Command a tip click runs.
    #[serde(skip)]
    pub on_click: Option<ClickCommand>,
}

impl Toast {
    /// True when the left click runs the command a tip carries.
    pub fn is_tip_click(&self) -> bool {
        // A tip with its own command replaces the left click.
        self.left_click == TIP_CLICK
    }
}

/// What a toast window and the shell read.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationsState {
    /// Counts every change of the toast so a window knows when to redraw.
    pub revision: u64,
    /// Id given to the next toast.
    pub next_id: u64,
    /// Toasts shown since start.
    pub shown: u64,
    /// Toasts refused by a setting or a full-screen app.
    pub suppressed: u64,
    /// Click actions that ran.
    pub executed: u64,
    /// Id of the toast on screen.
    pub current_id: Option<u64>,
    /// Name of the last click action that ran.
    pub last_action: Option<String>,
    /// The toast on screen (skipped by inspect).
    #[serde(skip)]
    pub current: Option<Toast>,
}

/// The sound player, reachable from commands through a slice (jobs and effects do not carry the platform yet).
#[derive(Clone)]
pub struct NotificationsEnv(pub Arc<dyn SoundPlayer>);

impl Serialize for NotificationsEnv {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing worth inspecting.
        serializer.serialize_unit()
    }
}
