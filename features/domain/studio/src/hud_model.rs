//! What the pill of the Studio shows (S-STU-01): its row, the open popover, the time and the choices it edits. No drawing.

use serde_json::{Value, json};
use sx_recording_model::devices::DeviceCatalog;
use sx_recording_model::extras::{ExtrasSettings, build_recording_extras, left_out};
use sx_recording_model::setup_bar::{SetupCapture, SetupSourceKind, SetupSourceView, setup_source_view};
use sx_recording_model::state_machine::{RecorderState, is_recording_active};
use sx_recording_model::windows::{Segment, elapsed_ms};
use sx_studio_model::{SourceName, WebcamShape};

/// The countdowns to choose from, in seconds (Recordly `CountdownPopover.tsx:9`).
pub const COUNTDOWNS: [u32; 4] = [0, 3, 5, 10];

/// The buttons the pill shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// Source, Audio, Camera, countdown, Home, Hide and Record.
    Idle,
    /// The seconds left, and Cancel.
    Countdown(u32),
    /// The time, Pause, Stop, Restart and Cancel.
    Recording,
    /// The same with Resume.
    Paused,
    /// The files are being finished.
    Finishing,
    /// Whether the recording may be thrown away.
    AskCancel,
}

/// The choices that open above the pill, one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popover {
    /// Computer audio and the microphone.
    Audio,
    /// The camera.
    Camera,
    /// The countdown.
    Countdown,
}

/// How the picture of the camera is shown, as the settings say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewLook {
    /// Shown while the camera is on.
    pub shown: bool,
    /// Its outline.
    pub shape: WebcamShape,
    /// It stands above the pill.
    pub docked: bool,
    /// The upper left corner of a preview that is not docked, in points.
    pub place: Option<(f32, f32)>,
}

impl Default for PreviewLook {
    fn default() -> Self {
        Self {
            shown: true,
            shape: WebcamShape::Circle,
            docked: true,
            place: None,
        }
    }
}

/// What the recorder and the settings tell the pill in this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct HudInput {
    /// The recorder's state.
    pub state: RecorderState,
    /// The recorder works for the Studio; otherwise its state belongs to the classic recorder.
    pub studio: bool,
    /// Seconds left of the countdown.
    pub countdown: Option<u32>,
    /// The recorder waits for the answer whether the recording may be thrown away.
    pub asking: bool,
    /// The job of the recording has not ended yet.
    pub running: bool,
    /// The user is on the picker.
    pub picking: bool,
    /// What is recorded next.
    pub source: Option<SourceName>,
    /// The devices, once listed.
    pub devices: Option<DeviceCatalog>,
    /// The devices are being listed.
    pub listing: bool,
    /// The picture of the camera.
    pub preview: PreviewLook,
    /// The camera can be shown while it is recorded.
    pub shares_camera: bool,
    /// The pill is left out of the recording.
    pub hides_pill: bool,
}

impl HudInput {
    /// Nothing can start now: something records, of any kind, or the picker is open.
    pub fn is_busy(&self) -> bool {
        self.picking || self.running || is_recording_active(self.state)
    }
}

impl Default for HudInput {
    fn default() -> Self {
        Self {
            state: RecorderState::Idle,
            studio: false,
            countdown: None,
            asking: false,
            running: false,
            picking: false,
            source: None,
            devices: None,
            listing: false,
            preview: PreviewLook::default(),
            shares_camera: false,
            hides_pill: true,
        }
    }
}

/// The pill.
#[derive(Clone, Debug, Default)]
pub struct Hud {
    /// The open popover.
    pub popover: Option<Popover>,
    /// The settings the next recording starts with.
    pub draft: SetupCapture,
    segments: Vec<Segment>,
    /// A recording of the Studio is under way.
    active: bool,
}

impl Hud {
    /// The pill over the settings of the job.
    pub fn new(draft: SetupCapture) -> Self {
        Self {
            draft,
            ..Self::default()
        }
    }

    /// Follows the recorder at `now` (ms): the time runs only while frames are recorded.
    pub fn observe(&mut self, input: &HudInput, now: f64) {
        let active = input.studio && is_recording_active(input.state);
        // A new recording starts from zero; a resumed one goes on, although it is started again as well
        if active && !self.active {
            self.segments.clear();
        }
        self.active = active;
        let recording = active && input.state == RecorderState::Recording;
        let running = self.segments.last().is_some_and(|s| s.to.is_none());
        // The first frame opens a stretch, everything but recording closes it
        match (recording, running) {
            (true, false) => self.segments.push(Segment { from: now, to: None }),
            (false, true) => self.close(now),
            (true, true) | (false, false) => {}
        }
        // The choices belong to the time before a recording
        if active && input.state != RecorderState::BeforeStart {
            self.popover = None;
        }
    }

    /// Ends the open stretch.
    fn close(&mut self, now: f64) {
        // Only the last stretch can be open
        if let Some(last) = self.segments.last_mut() {
            last.to = Some(now);
        }
    }

    /// The recording is thrown away and starts again: so does the time.
    pub fn restart(&mut self) {
        self.segments.clear();
    }

    /// The recorded time in ms; pauses do not count.
    pub fn elapsed(&self, now: f64) -> f64 {
        elapsed_ms(&self.segments, now)
    }

    /// The buttons to show.
    pub fn row(&self, input: &HudInput) -> Row {
        // The state of a classic recording says nothing about the Studio
        if !input.studio {
            return Row::Idle;
        }
        // The question comes before the row it interrupts
        if input.asking {
            return Row::AskCancel;
        }
        // One row per state
        match input.state {
            RecorderState::Countdown => Row::Countdown(input.countdown.unwrap_or_default()),
            RecorderState::Recording => Row::Recording,
            RecorderState::Paused => Row::Paused,
            RecorderState::Stopping | RecorderState::Encoding => Row::Finishing,
            // The files are complete, the editor is about to open
            RecorderState::Done if input.running => Row::Finishing,
            // Between a pause and the next frame the recording goes on
            RecorderState::BeforeStart if !self.segments.is_empty() => Row::Recording,
            RecorderState::BeforeStart
            | RecorderState::Idle
            | RecorderState::Done
            | RecorderState::Aborted
            | RecorderState::Failed => Row::Idle,
        }
    }

    /// Opens a popover, or closes it when it is the open one.
    pub fn toggle(&mut self, popover: Popover) {
        self.popover = (self.popover != Some(popover)).then_some(popover);
    }

    /// The countdown in seconds; 0 is none.
    pub fn countdown(&self) -> u32 {
        // The setting keeps its length while it is off
        if self.draft.start_delay_enabled {
            self.draft.start_delay.max(0.0).ceil() as u32
        } else {
            0
        }
    }

    /// Chooses a countdown.
    pub fn set_countdown(&mut self, seconds: u32) {
        self.draft.start_delay_enabled = seconds > 0;
        // Off keeps the length, as the recorder's own bar does
        if seconds > 0 {
            self.draft.start_delay = f64::from(seconds);
        }
    }

    /// Chooses a countdown in its popover, which closes.
    pub fn pick_countdown(&mut self, seconds: u32) {
        self.set_countdown(seconds);
        self.popover = None;
    }

    /// One source of sound or picture with its devices.
    pub fn view(&self, kind: SetupSourceKind, input: &HudInput) -> SetupSourceView {
        setup_source_view(kind, &self.draft, input.devices.as_ref(), false)
    }

    /// The FFmpeg input arguments of the camera to show; `None` when it is off, hidden, unknown, or needed by a recording that does
    /// not share it.
    pub fn camera(&self, input: &HudInput) -> Option<Vec<String>> {
        let devices = input.devices.as_ref()?;
        let recorded = input.running || is_recording_active(input.state);
        // A hidden preview, and one that would keep the camera from the recording
        if !input.preview.shown || (recorded && !input.shares_camera) {
            return None;
        }
        let wanted = ExtrasSettings {
            system_audio: false,
            microphone: false,
            ..ExtrasSettings::from(&self.draft)
        };
        // Another camera than the chosen one is not shown, as it is not recorded
        if left_out(&wanted, Some(devices)).camera {
            return None;
        }
        let extras = build_recording_extras(&wanted, Some(devices), devices.platform, false)?;
        extras.camera.map(|camera| camera.input_args)
    }

    /// The settings of the pill that differ from `before`, by their key below `CaptureSettings`.
    pub fn changes(&self, before: &SetupCapture) -> Vec<(&'static str, Value)> {
        written(before)
            .into_iter()
            .zip(written(&self.draft))
            .filter(|(old, new)| old != new)
            .map(|(_, new)| new)
            .collect()
    }

    /// `settings` (the job's task settings) with the choices of the pill.
    pub fn apply(&self, mut settings: Value) -> Value {
        // A job without settings of its own starts from an empty object
        if !settings["CaptureSettings"].is_object() {
            // Settings that are no object cannot take the group
            settings = match settings {
                Value::Object(map) => Value::Object(map),
                Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
                    json!({})
                }
            };
            settings["CaptureSettings"] = json!({});
        }
        // Only the keys the pill shows; everything else is the job's
        for (key, value) in written(&self.draft) {
            settings["CaptureSettings"][key] = value;
        }
        settings
    }
}

/// The settings the pill edits.
fn written(draft: &SetupCapture) -> [(&'static str, Value); 7] {
    [
        ("ScreenRecordSystemAudio", json!(draft.system_audio)),
        ("ScreenRecordMicrophone", json!(draft.microphone)),
        (
            "ScreenRecordMicrophoneDeviceId",
            json!(draft.microphone_device_id),
        ),
        ("ScreenRecordCamera", json!(draft.camera)),
        ("ScreenRecordCameraDeviceId", json!(draft.camera_device_id)),
        ("ScreenRecordStartDelayEnabled", json!(draft.start_delay_enabled)),
        ("ScreenRecordStartDelay", json!(draft.start_delay)),
    ]
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    fn input(state: RecorderState) -> HudInput {
        HudInput {
            state,
            studio: true,
            countdown: Some(3),
            ..HudInput::default()
        }
    }

    /// U-U05-1: the rows of a recording from the countdown to the end, and the time that stands still in the pause.
    /// Covers: [F-RL-REC-07]
    #[test]
    fn the_rows_follow_the_recording_and_the_pause_stops_the_time() {
        use RecorderState as S;
        let mut hud = Hud::default();
        let mut seen = Vec::new();
        // Each state with the moment it begins; the resume starts FFmpeg again
        for (state, now) in [
            (S::BeforeStart, 0.0),
            (S::Countdown, 100.0),
            (S::Recording, 3_000.0),
            (S::Paused, 5_000.0),
            (S::BeforeStart, 9_000.0),
            (S::Recording, 10_000.0),
            (S::Stopping, 11_000.0),
            (S::Done, 12_000.0),
        ] {
            hud.observe(&input(state), now);
            seen.push((hud.row(&input(state)), hud.elapsed(now + 500.0)));
        }
        assert_eq!(
            seen,
            [
                (Row::Idle, 0.0),
                (Row::Countdown(3), 0.0),
                (Row::Recording, 500.0),
                (Row::Paused, 2_000.0),
                (Row::Recording, 2_000.0),
                (Row::Recording, 2_500.0),
                (Row::Finishing, 3_000.0),
                (Row::Idle, 3_000.0),
            ]
        );
        // The next recording starts from zero, and so does a restarted one
        hud.observe(&input(S::Recording), 20_000.0);
        assert_eq!(hud.elapsed(21_000.0), 1_000.0);
        hud.restart();
        hud.observe(&input(S::Recording), 22_000.0);
        assert_eq!(hud.elapsed(22_200.0), 200.0);
    }

    /// The question replaces the row; the state of a classic recording does not reach the pill. Covers: [F-RL-REC-07]
    #[test]
    fn a_classic_recording_leaves_the_pill_alone() {
        let hud = Hud::default();
        // The question goes before the state
        let mut asked = input(RecorderState::Recording);
        asked.asking = true;
        assert_eq!(hud.row(&asked), Row::AskCancel);
        asked.studio = false;
        assert_eq!(hud.row(&asked), Row::Idle);
    }

    /// U-U05-2: one popover at a time; a second press closes it, and so does the recording. Covers: [F-RL-REC-07]
    #[test]
    fn opening_a_popover_closes_the_other() {
        let mut hud = Hud::default();
        // The second one takes the place of the first
        hud.toggle(Popover::Audio);
        hud.toggle(Popover::Camera);
        assert_eq!(hud.popover, Some(Popover::Camera));
        hud.toggle(Popover::Camera);
        assert_eq!(hud.popover, None);
        hud.toggle(Popover::Countdown);
        hud.observe(&input(RecorderState::Countdown), 0.0);
        assert_eq!(hud.popover, None);
    }

    /// The choices reach the recording and the settings, the rest of the job's settings stays. Covers: [F-RL-REC-07]
    #[test]
    fn the_choices_go_into_the_settings_of_the_job() {
        let before = SetupCapture::default();
        // A countdown that was off
        let mut hud = Hud::new(before.clone());
        assert_eq!(hud.countdown(), 0);
        hud.set_countdown(5);
        assert_eq!(
            hud.changes(&before),
            [
                ("ScreenRecordStartDelayEnabled", json!(true)),
                ("ScreenRecordStartDelay", json!(5.0))
            ]
        );
        let job = json!({ "Job": "StudioRecording", "CaptureSettings": { "ScreenRecordFPS": 60 } });
        let settings = hud.apply(job);
        assert_eq!(settings["Job"], "StudioRecording");
        assert_eq!(settings["CaptureSettings"]["ScreenRecordFPS"], 60);
        assert_eq!(settings["CaptureSettings"]["ScreenRecordStartDelay"], 5.0);
        // No countdown keeps the length for the next time
        hud.set_countdown(0);
        assert_eq!((hud.countdown(), hud.draft.start_delay), (0, 5.0));
        assert_eq!(
            hud.apply(Value::Null)["CaptureSettings"]["ScreenRecordStartDelayEnabled"],
            false
        );
    }

    /// E-U09-3 without the window: the camera is shown while it is on, attached and not hidden, and during a recording only where
    /// two programs can read it. Covers: [F-RL-REC-10]
    #[test]
    fn the_camera_is_shown_only_when_it_can_be() {
        use sx_contracts::os::Os;
        use sx_recording_model::devices::{CatalogDevice, MediaDeviceKind};
        // One camera is there but switched off
        let mut hud = Hud::default();
        let mut idle = HudInput {
            devices: Some(DeviceCatalog {
                platform: Os::Macos,
                microphones: Vec::new(),
                system_audio: Vec::new(),
                cameras: vec![CatalogDevice {
                    id: "Cam".into(),
                    name: "Cam".into(),
                    kind: MediaDeviceKind::Camera,
                    index: Some(2),
                }],
                screens: Vec::new(),
            }),
            ..HudInput::default()
        };
        assert_eq!(hud.camera(&idle), None, "the camera is off");
        // Switched on it is shown until the recording takes it
        hud.draft.camera = true;
        let args = hud.camera(&idle).unwrap();
        assert_eq!(args.last().map(String::as_str), Some("2:none"));
        idle.running = true;
        assert_eq!(hud.camera(&idle), None, "the recording needs it");
        idle.shares_camera = true;
        assert_eq!(hud.camera(&idle), Some(args));
        idle.preview.shown = false;
        assert_eq!(hud.camera(&idle), None, "hidden");
        idle.preview.shown = true;
        hud.draft.camera_device_id = "gone".into();
        assert_eq!(hud.camera(&idle), None, "another camera than the chosen one");
    }
}
