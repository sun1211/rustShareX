//! The toast on screen and the counters `state.inspect` shows. Titles, texts, paths and URLs are user content, so the
//! toast itself is skipped when the state is inspected (convention §13).

use crate::rules::TIP_CLICK;
use crate::settings::{ToastButton, ToastPlacement};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use sx_contracts::flags::ToastClickAction;
use sx_platform::capture::CursorSource;
use sx_platform::displays::Displays;
use sx_platform::sound::SoundPlayer;

/// The toast window's fixed size (the rebuild does not make it a setting).
pub const TOAST_SIZE: (u32, u32) = (400, 300);

/// The usable area of a monitor, in UI points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct WorkArea {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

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
    /// The work area the placement is measured in: the display nearest the cursor when the toast was shown (`None`: no
    /// display is known, so the window stays where the shell opened it).
    pub work_area: Option<WorkArea>,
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

/// What the commands need from the platform (jobs and effects do not carry it yet): the sound player, and the monitors
/// and the cursor that decide where a toast goes.
#[derive(Clone)]
pub struct NotificationsEnv {
    /// Plays the toast sounds.
    pub sound: Arc<dyn SoundPlayer>,
    /// The monitors and their work areas.
    pub displays: Arc<dyn Displays>,
    /// Where the cursor is.
    pub cursor: Arc<dyn CursorSource>,
}

impl NotificationsEnv {
    /// The work area, in points, of the display nearest the cursor (`$TS` `getDisplayNearestPoint(cursor).workArea`);
    /// the primary display when the cursor cannot be read; `None` when the monitors cannot be listed.
    pub fn work_area(&self) -> Option<WorkArea> {
        // A refusal from the OS (no permission, unsupported) leaves the toast unplaced
        let displays = self.displays.list().ok()?;
        let at = self
            .cursor
            .snapshot()
            .ok()
            .flatten()
            .map(|c| (c.position.x, c.position.y));
        // The cursor decides the display when it can be read
        let chosen = match at {
            // The display whose last pixel box is nearest the cursor (0 when the cursor is inside it); the first on a tie
            Some((x, y)) => displays.iter().min_by(|a, b| {
                let gap = |d: &sx_platform::displays::DisplayInfo| {
                    let b = &d.bounds;
                    let dx = (b.x - x).max(0.0).max(x - (b.x + b.width - 1.0));
                    let dy = (b.y - y).max(0.0).max(y - (b.y + b.height - 1.0));
                    dx * dx + dy * dy
                };
                gap(a).total_cmp(&gap(b))
            }),
            // No cursor reading: the primary display, else the first one
            None => displays
                .iter()
                .find(|d| d.is_primary)
                .or_else(|| displays.first()),
        }?;
        // The monitor lists physical pixels; the window is placed in points
        let w = chosen.work_area_points();
        Some(WorkArea {
            x: w.x as f32,
            y: w.y as f32,
            width: w.width as f32,
            height: w.height as f32,
        })
    }
}

impl Serialize for NotificationsEnv {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing worth inspecting.
        serializer.serialize_unit()
    }
}
