//! The recorder's own tray icon: shown while a recording window is open, separate from the main tray. The tooltip, the
//! Start/Stop and Pause/Resume headers, which items are enabled, and the icon (gold "waiting", red "recording", a
//! progress ring while encoding). A click on the icon is Start/Stop.
//!
//! Original: `ScreenRecordWindow.ChangeState` / `UpdateUI`. Ported from: `$TS features/recording/recorder-tray.ts`.

use crate::state_machine::{RecorderState, available_actions};
use std::sync::Arc;
use sx_contracts::image::RgbaImage;

/// What a tray menu item does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecorderTrayAction {
    /// Start (during the delay) or stop.
    StartStop,
    /// Pause or resume.
    PauseResume,
    /// Restart.
    Restart,
    /// Abort.
    Abort,
}

/// One menu item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecorderTrayItem {
    /// The action.
    pub id: RecorderTrayAction,
    /// The text.
    pub label: &'static str,
    /// Clickable.
    pub enabled: bool,
}

/// Which icon the tray shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RecorderTrayIcon {
    /// Gold disc: waiting or paused.
    Waiting,
    /// Red disc: recording.
    Recording,
    /// The progress ring, with the encode percent when known.
    Encoding(Option<f64>),
}

/// The tray's whole state for a recorder state.
#[derive(Clone, Debug, PartialEq)]
pub struct RecorderTrayModel {
    /// The tooltip.
    pub tooltip: String,
    /// The icon.
    pub icon: RecorderTrayIcon,
    /// The menu, in order.
    pub items: Vec<RecorderTrayItem>,
}

const WAITING: &str = "ShareX - Waiting...";
const CLICK_TO_START: &str = "ShareX - Click tray icon to start recording.";
const CLICK_TO_STOP: &str = "ShareX - Click tray icon to stop recording.";
const ENCODING: &str = "ShareX - Encoding...";

/// JS `Math.round` for non-negative numbers.
fn round_percent(percent: f64) -> f64 {
    (percent + 0.5).floor()
}

/// The tray icon's tooltip, icon and menu for a recorder state; `percent` is the encode progress.
pub fn recorder_tray_model(state: RecorderState, percent: Option<f64>) -> RecorderTrayModel {
    use RecorderState as S;
    let actions = available_actions(state);
    // Status Waiting/Paused say "Start"/"Stop" and "Resume"; Working/Recording say "Stop" and "Pause"
    let waiting = state == S::Countdown;
    let paused = state == S::Paused;
    let items = |enabled: bool| {
        vec![
            RecorderTrayItem {
                id: RecorderTrayAction::StartStop,
                label: if waiting { "Start" } else { "Stop" },
                enabled: enabled && (actions.stop || state == S::BeforeStart),
            },
            RecorderTrayItem {
                id: RecorderTrayAction::PauseResume,
                label: if waiting || paused { "Resume" } else { "Pause" },
                enabled: enabled && (actions.pause || actions.resume),
            },
            RecorderTrayItem {
                id: RecorderTrayAction::Restart,
                label: "Restart",
                enabled: enabled && actions.restart,
            },
            RecorderTrayItem {
                id: RecorderTrayAction::Abort,
                label: "Abort",
                enabled: enabled && actions.abort,
            },
        ]
    };
    // Stopping and encoding: the menu is off and the tooltip shows the encode progress
    if matches!(state, S::Stopping | S::Encoding) {
        // Without a progress line yet there is no number to show
        let tooltip = match percent {
            Some(p) => format!("{ENCODING} {}%", round_percent(p)),
            None => ENCODING.to_owned(),
        };
        // The menu stays off while encoding
        return RecorderTrayModel {
            tooltip,
            icon: RecorderTrayIcon::Encoding(percent),
            items: items(false),
        };
    }
    // Before the recording is planned, and once it is over: waiting, nothing to click
    if matches!(state, S::Idle | S::Done | S::Aborted | S::Failed) {
        return RecorderTrayModel {
            tooltip: WAITING.to_owned(),
            icon: RecorderTrayIcon::Waiting,
            items: items(false),
        };
    }
    // The start delay is the original's Waiting status: a click starts at once
    if waiting {
        return RecorderTrayModel {
            tooltip: CLICK_TO_START.to_owned(),
            icon: RecorderTrayIcon::Waiting,
            items: items(true),
        };
    }
    // Paused keeps the gold icon; a click stops
    let icon = if paused {
        RecorderTrayIcon::Waiting
    } else {
        RecorderTrayIcon::Recording
    };
    RecorderTrayModel {
        tooltip: CLICK_TO_STOP.to_owned(),
        icon,
        items: items(true),
    }
}

/// What a new tray model changes on the tray: each part is redrawn only when its own content differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecorderTrayChange {
    /// The tooltip text.
    pub tooltip: bool,
    /// The icon pixels.
    pub icon: bool,
    /// The menu.
    pub menu: bool,
}

/// The icon's identity: its kind and the whole percent (the ring shows whole percents, so a fraction is no change).
fn icon_identity(icon: RecorderTrayIcon) -> (u8, Option<i64>) {
    match icon {
        RecorderTrayIcon::Waiting => (0, None),
        RecorderTrayIcon::Recording => (1, None),
        RecorderTrayIcon::Encoding(p) => (2, p.map(|p| round_percent(p) as i64)),
    }
}

/// Compares the model on the tray with the next one; with nothing on the tray yet, everything is new.
pub fn recorder_tray_change(
    previous: Option<&RecorderTrayModel>,
    next: &RecorderTrayModel,
) -> RecorderTrayChange {
    // Nothing drawn yet: draw it all
    let Some(previous) = previous else {
        return RecorderTrayChange {
            tooltip: true,
            icon: true,
            menu: true,
        };
    };
    RecorderTrayChange {
        tooltip: previous.tooltip != next.tooltip,
        icon: icon_identity(previous.icon) != icon_identity(next.icon),
        // Labels, enabled flags and order decide the menu (the click handlers only depend on the item ids)
        menu: previous.items != next.items,
    }
}

const GOLD: [u8; 3] = [218, 165, 32];
const RED: [u8; 3] = [229, 57, 53];

/// The icon pixels: a gold disc while waiting or paused, a red disc while recording. The progress ring while
/// encoding is the main tray's (`sx-menu-model` is a sibling library), so the caller passes its renderer as
/// `ring(size, percent)`.
pub fn render_recorder_tray_icon(
    icon: RecorderTrayIcon,
    size: u32,
    ring: &dyn Fn(u32, f64) -> RgbaImage,
) -> RgbaImage {
    // Encoding draws the ring at the known percent (0 before the first progress line)
    if let RecorderTrayIcon::Encoding(progress) = icon {
        return ring(size, progress.unwrap_or(0.0));
    }
    // Red while recording, gold while waiting or paused
    let colour = if icon == RecorderTrayIcon::Recording {
        RED
    } else {
        GOLD
    };
    let mut data = vec![0_u8; size as usize * size as usize * 4];
    let centre = (f64::from(size) - 1.0) / 2.0;
    let radius = f64::from(size) / 2.0 - 0.5;
    // Every pixel inside the disc gets the colour; the rest stays transparent
    for y in 0..size {
        for x in 0..size {
            // Outside the disc
            if (f64::from(x) - centre).hypot(f64::from(y) - centre) > radius {
                continue;
            }
            let at = (y as usize * size as usize + x as usize) * 4;
            data[at..at + 4].copy_from_slice(&[colour[0], colour[1], colour[2], 255]);
        }
    }
    RgbaImage {
        width: size,
        height: size,
        data: Arc::from(data),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use RecorderState as S;

    /// "label:enabled" for each item, in menu order.
    fn menu(state: RecorderState) -> Vec<String> {
        recorder_tray_model(state, None)
            .items
            .iter()
            .map(|i| format!("{}:{}", i.label, if i.enabled { "on" } else { "off" }))
            .collect()
    }

    /// Covers: [F-REC-06], [FS-11-09], [S-REC-01]
    // Ported: recorder-tray.test.ts "follows the original's tooltip and menu wording per state"
    #[test]
    fn follows_the_originals_tooltip_and_menu_wording_per_state() {
        // Scenario: every state the recorder passes through
        assert_eq!(recorder_tray_model(S::Idle, None).tooltip, "ShareX - Waiting...");
        assert_eq!(
            menu(S::Idle),
            ["Stop:off", "Pause:off", "Restart:off", "Abort:off"]
        );
        // The start delay: a click starts at once
        assert_eq!(
            recorder_tray_model(S::Countdown, None).tooltip,
            "ShareX - Click tray icon to start recording."
        );
        assert_eq!(
            menu(S::Countdown),
            ["Start:on", "Resume:off", "Restart:off", "Abort:on"]
        );
        // FFmpeg starting and recording: a click stops
        assert_eq!(
            recorder_tray_model(S::BeforeStart, None).tooltip,
            "ShareX - Click tray icon to stop recording."
        );
        assert_eq!(
            menu(S::Recording),
            ["Stop:on", "Pause:on", "Restart:on", "Abort:on"]
        );
        assert_eq!(
            recorder_tray_model(S::Recording, None).icon,
            RecorderTrayIcon::Recording
        );
        // Paused: Resume, gold icon, a click still stops
        assert_eq!(
            menu(S::Paused),
            ["Stop:on", "Resume:on", "Restart:on", "Abort:on"]
        );
        let paused = recorder_tray_model(S::Paused, None);
        assert_eq!(paused.tooltip, "ShareX - Click tray icon to stop recording.");
        assert_eq!(paused.icon, RecorderTrayIcon::Waiting);
    }

    /// Covers: [F-REC-06], [FS-11-09], [S-REC-01]
    // Ported: recorder-tray.test.ts "encoding turns the menu off and shows the percentage"
    #[test]
    fn encoding_turns_the_menu_off_and_shows_the_percentage() {
        // Scenario: two-pass / GIF encode at 42.4 %
        let model = recorder_tray_model(S::Encoding, Some(42.4));
        assert_eq!(model.tooltip, "ShareX - Encoding... 42%");
        assert_eq!(model.icon, RecorderTrayIcon::Encoding(Some(42.4)));
        assert!(model.items.iter().all(|i| !i.enabled));
        // Before the first progress line there is no number
        assert_eq!(
            recorder_tray_model(S::Stopping, None).tooltip,
            "ShareX - Encoding..."
        );
    }

    /// Covers: [F-REC-06], [FS-11-09], [S-REC-01]
    // Ported: recorder-tray.test.ts "draws a red disc while recording and a gold one while waiting"
    #[test]
    fn draws_a_red_disc_while_recording_and_a_gold_one_while_waiting() {
        // Scenario: the centre pixel of a 16 px icon, and a transparent corner
        // The ring is the main tray's renderer; a probe records what it was asked for
        let asked = std::cell::Cell::new((0_u32, -1.0_f64));
        let probe = |size: u32, percent: f64| {
            asked.set((size, percent));
            RgbaImage {
                width: size,
                height: size,
                data: Arc::from(vec![0_u8; (size * size * 4) as usize]),
            }
        };
        let red = render_recorder_tray_icon(RecorderTrayIcon::Recording, 16, &probe);
        let gold = render_recorder_tray_icon(RecorderTrayIcon::Waiting, 16, &probe);
        let centre = (8 * 16 + 8) * 4;
        assert_eq!(&red.data[centre..centre + 4], [229, 57, 53, 255]);
        assert_eq!(&gold.data[centre..centre + 4], [218, 165, 32, 255]);
        assert_eq!(red.data[3], 0);
        // The discs never ask for a ring; encoding asks for its percent, and 0 before the first one
        assert_eq!(asked.get(), (0, -1.0));
        let ring = render_recorder_tray_icon(RecorderTrayIcon::Encoding(Some(50.0)), 16, &probe);
        assert_eq!((ring.width, asked.get()), (16, (16, 50.0)));
        render_recorder_tray_icon(RecorderTrayIcon::Encoding(None), 16, &probe);
        assert_eq!(asked.get(), (16, 0.0));
    }

    /// Covers: [S-REC-01], [PS-22]
    // Ported: recorder-tray.test.ts "draws everything the first time, and nothing when the model is the same"
    #[test]
    fn draws_everything_the_first_time_and_nothing_when_the_model_is_the_same() {
        // Scenario: the recording model drawn twice
        let model = recorder_tray_model(S::Recording, None);
        assert_eq!(
            recorder_tray_change(None, &model),
            RecorderTrayChange {
                tooltip: true,
                icon: true,
                menu: true
            }
        );
        let same = recorder_tray_model(S::Recording, None);
        assert_eq!(
            recorder_tray_change(Some(&model), &same),
            RecorderTrayChange {
                tooltip: false,
                icon: false,
                menu: false
            }
        );
    }

    /// Covers: [S-REC-01], [PS-22]
    // Ported: recorder-tray.test.ts "a state change redraws only the parts that differ: recording -> paused ..."
    #[test]
    fn a_state_change_redraws_only_the_parts_that_differ() {
        // Scenario: both states say "click to stop", recording is red and paused is gold, and the menu has Pause then Resume
        let change = recorder_tray_change(
            Some(&recorder_tray_model(S::Recording, None)),
            &recorder_tray_model(S::Paused, None),
        );
        assert_eq!(
            change,
            RecorderTrayChange {
                tooltip: false,
                icon: true,
                menu: true
            }
        );
    }

    /// Covers: [S-REC-01], [PS-22]
    // Ported: recorder-tray.test.ts "encode progress: the same whole percent is no change, the next whole percent ..."
    #[test]
    fn encode_progress_changes_only_on_a_new_whole_percent() {
        // Scenario: encoding events 41.2, 41.4 (the same 41 %), 42.0 (the next one); the menu is off throughout
        let at = |p: f64| recorder_tray_model(S::Encoding, Some(p));
        let none = RecorderTrayChange {
            tooltip: false,
            icon: false,
            menu: false,
        };
        assert_eq!(recorder_tray_change(Some(&at(41.2)), &at(41.4)), none);
        assert_eq!(
            recorder_tray_change(Some(&at(41.4)), &at(42.0)),
            RecorderTrayChange {
                tooltip: true,
                icon: true,
                menu: false
            }
        );
        // Entering the encoding state changes the icon kind, the tooltip and the (now disabled) menu
        assert_eq!(
            recorder_tray_change(Some(&recorder_tray_model(S::Recording, None)), &at(0.0)),
            RecorderTrayChange {
                tooltip: true,
                icon: true,
                menu: true
            }
        );
    }
}
