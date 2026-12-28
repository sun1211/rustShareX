//! Pure rules of the toast window: click mapping, the timer, placement, sounds (no egui here).
//!
//! Original: `NotificationWindow` timers and `NotificationForm.Placement`. Ported from: `$TS toast.tsx`
//! (`actionForClick`, `closesToast`, the shown/fading cycle) and `toast-notifier.ts` (`toastPosition`).

use crate::settings::ToastPlacement;
use crate::state::Toast;

/// Gap between the toast and the edge of the work area.
pub const MARGIN: f32 = 10.0;

/// The height of the card around its lines (`$TS` `.toast .body { padding: 12px 14px }` inside the 1 px border: `1 + 12 + 12 + 1`).
const CARD_EDGES: f32 = 26.0;

/// The height of the title and one line of text, and the least the lines get: the card is then the 68 points of the old picture.
const LINES_MIN: f32 = 42.0;

/// The highest card: the height of the original's `ToastWindowSize` (400 x 300). A longer message scrolls inside it.
const CARD_MAX: f32 = 300.0;

/// The height of the button row under the card (the 1 px line and one control).
pub const ACTIONS_H: f32 = 1.0 + sx_ui_kit::theme::generated::H_MD;

/// The height the toast window needs: the card around its `lines` (the height of the title and the whole message), and the
/// button row while the pointer is over a toast that has buttons (`$TS` `.toast .actions` is drawn only on hover).
pub fn toast_height(lines: f32, has_buttons: bool, hovered: bool) -> f32 {
    let card = (lines.max(LINES_MIN) + CARD_EDGES).min(CARD_MAX);
    // Buttons add their row only while hovered
    if has_buttons && hovered {
        card + ACTIONS_H
    } else {
        card
    }
}

/// The pointer button of a click on the toast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickButton {
    /// Primary button.
    Left,
    /// Wheel button.
    Middle,
    /// Secondary button.
    Right,
    /// Any other button: no action.
    Other,
}

/// A button press on the toast body → the configured click action name.
pub fn action_for_click(toast: &Toast, button: ClickButton) -> Option<String> {
    // Left, middle and right map to their configured actions
    match button {
        ClickButton::Left => Some(toast.left_click.clone()),
        ClickButton::Middle => Some(format!("{:?}", toast.middle_click)),
        ClickButton::Right => Some(format!("{:?}", toast.right_click)),
        ClickButton::Other => None,
    }
}

/// A button with `dismiss` closes the toast after its action; `CloseNotification` always closes.
pub fn closes_toast(action: &str, dismiss: bool) -> bool {
    dismiss || action == "CloseNotification"
}

/// The width each of `count` buttons gets in a row `row` points wide: equal shares, so the row ends where the toast does
/// (`$TS` `.toast .actions button { flex: 1 }`).
pub fn button_share(row: f32, count: usize) -> f32 {
    // A row without buttons has no share to give; one button is never divided by zero
    row / count.max(1) as f32
}

/// Whether a click on `name` asks the user first: `DeleteFile` is irreversible, so a toast with a file asks before it
/// deletes (flow 16 §1). Without a file the action is unavailable and does nothing, so it asks nothing.
pub fn asks_first(name: &str, toast: &Toast) -> bool {
    // Only the delete asks, and only when there is a file to delete
    name == "DeleteFile" && toast.file_path.as_deref().is_some_and(|file| !file.is_empty())
}

/// The file URI egui loads the picture from: what `sx_ui_kit::thumb::file` returns for the toast's picture, which is the small
/// thumbnail the pipeline made, not the capture's file.
pub fn picture_uri(toast: &Toast) -> Option<String> {
    toast
        .image_path
        .as_ref()
        .map(|path| sx_ui_kit::thumb::file_uri(path))
}

pub use crate::state::WorkArea;

/// Where the top-left corner of a toast of `size` goes in `area` (10 points from the edges).
pub fn toast_position(placement: ToastPlacement, area: WorkArea, size: (f32, f32)) -> (f32, f32) {
    let left = area.x + MARGIN;
    let centre_x = area.x + (area.width - size.0) / 2.0;
    let right = area.x + area.width - size.0 - MARGIN;
    let top = area.y + MARGIN;
    let centre_y = area.y + (area.height - size.1) / 2.0;
    let bottom = area.y + area.height - size.1 - MARGIN;
    // One position per placement
    match placement {
        ToastPlacement::TopLeft => (left, top),
        ToastPlacement::TopCenter => (centre_x, top),
        ToastPlacement::TopRight => (right, top),
        ToastPlacement::MiddleLeft => (left, centre_y),
        ToastPlacement::MiddleCenter => (centre_x, centre_y),
        ToastPlacement::MiddleRight => (right, centre_y),
        ToastPlacement::BottomLeft => (left, bottom),
        ToastPlacement::BottomCenter => (centre_x, bottom),
        ToastPlacement::BottomRight => (right, bottom),
    }
}

/// The life of a toast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastPhase {
    /// Fully visible.
    Shown,
    /// Fading out.
    Fading,
    /// Gone.
    Closed,
}

/// The toast's countdown: shown for the duration, fading for the fade time, then closed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastClock {
    duration: f64,
    fade: f64,
    elapsed: f64,
    hovered: bool,
}

impl ToastClock {
    /// A clock at the start of the cycle.
    pub fn new(duration: f64, fade: f64) -> Self {
        Self {
            duration: duration.max(0.0),
            fade: fade.max(0.0),
            elapsed: 0.0,
            hovered: false,
        }
    }

    /// Moves time on; a hovered toast does not age.
    pub fn advance(&mut self, seconds: f64) {
        // Hovering pauses the countdown
        if !self.hovered {
            self.elapsed += seconds.max(0.0);
        }
    }

    /// The pointer entered or left; leaving restarts the full cycle.
    pub fn set_hovered(&mut self, hovered: bool) {
        // Only the moment of leaving restarts
        if self.hovered && !hovered {
            self.elapsed = 0.0;
        }
        self.hovered = hovered;
    }

    /// Seconds until the fade starts, for a toast that only waits: no frame changes anything before then. `None` while the pointer
    /// holds the toast (it does not age) and once the fade has started.
    pub fn until_fade(&self) -> Option<f64> {
        // A hovered toast is paused, and a fading or closed one is not waiting for the fade
        if self.hovered || self.elapsed >= self.duration {
            None
        } else {
            Some(self.duration - self.elapsed)
        }
    }

    /// The phase now.
    pub fn phase(&self) -> ToastPhase {
        // Hovering keeps the toast fully shown
        if self.hovered || self.elapsed < self.duration {
            ToastPhase::Shown
        } else if self.elapsed < self.duration + self.fade {
            ToastPhase::Fading
        } else {
            ToastPhase::Closed
        }
    }

    /// Opacity 1 → 0 over the fade.
    pub fn opacity(&self) -> f32 {
        // Only the fade phase is transparent
        match self.phase() {
            ToastPhase::Shown => 1.0,
            ToastPhase::Fading => (1.0 - (self.elapsed - self.duration) / self.fade) as f32,
            ToastPhase::Closed => 0.0,
        }
    }
}

/// The audio mime type of a custom sound file, by extension (case-insensitive); unknown is WAV.
pub fn mime_of_sound(path: &str) -> &'static str {
    // The text after the last dot of the file name
    let ext = path
        .rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    // Known audio types; anything else plays as WAV
    match ext.as_str() {
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        _ => "audio/wav",
    }
}

/// One synthesized beep of a built-in sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    /// Pitch.
    pub frequency_hz: f32,
    /// Start offset.
    pub start_ms: u32,
    /// Length.
    pub length_ms: u32,
    /// Volume 0..1.
    pub gain: f32,
}

/// The tones of a built-in sound; an unknown name is silent.
pub fn built_in_tones(name: &str) -> Vec<Tone> {
    let tone = |frequency_hz, start_ms, length_ms| Tone {
        frequency_hz,
        start_ms,
        length_ms,
        gain: 0.2,
    };
    // One short melody per sound (the camel-case and the kebab-case spellings both occur)
    match name {
        "capture" => vec![tone(1200.0, 0, 40), tone(800.0, 40, 60)],
        "taskCompleted" | "task-completed" => vec![tone(660.0, 0, 90), tone(880.0, 90, 140)],
        "actionCompleted" | "action-completed" => vec![tone(740.0, 0, 80), tone(990.0, 80, 100)],
        "error" => vec![tone(300.0, 0, 140), tone(220.0, 140, 220)],
        _ => Vec::new(),
    }
}
