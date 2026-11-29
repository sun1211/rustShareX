//! What the recorder bar and border show, decided from the recorder's state and the settings. Pure: no drawing.
//!
//! Original: the recorder form's buttons and `TimerDragHandle`. Ported from: `$TS packages/ui-dom/src/recording/recorder-bar.tsx`.

use super::render::BarAction;
use std::time::Duration;
use sx_recording_model::state_machine::{RecorderState, available_actions};
use sx_recording_model::windows::{Segment, elapsed_ms, format_elapsed};

/// The settings the bar follows (`CaptureSettings.ScreenRecord*`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BarSettings {
    /// Show the elapsed time.
    pub show_timer: bool,
    /// Show the text beside each button icon.
    pub show_button_labels: bool,
    /// Ask before an abort.
    pub ask_confirmation: bool,
    /// Record the microphone.
    pub microphone: bool,
}

/// Everything the bar is derived from.
#[derive(Clone, Debug, PartialEq)]
pub struct BarInput {
    /// The recorder's state.
    pub state: RecorderState,
    /// Seconds left of the start delay.
    pub seconds: Option<u32>,
    /// Progress of the second pass (0..=100).
    pub percent: Option<f64>,
    /// Recording time so far, pauses excluded.
    pub elapsed_ms: f64,
    /// The inline abort question is open.
    pub confirming: bool,
    /// The settings.
    pub settings: BarSettings,
}

/// What the bar draws.
#[derive(Clone, Debug, PartialEq)]
pub struct BarView {
    /// The recorder's state, for the state dot.
    pub state: RecorderState,
    /// The i18n key of the state text.
    pub state_key: &'static str,
    /// Seconds for the countdown text.
    pub seconds: i64,
    /// Rounded percent for the encoding text.
    pub percent: i64,
    /// The encoding capsule replaces the controls.
    pub encoding: bool,
    /// Key of the first button (`Start` during the start delay, else `Stop`).
    pub stop_key: &'static str,
    /// Key of the pause button (`Resume` while paused).
    pub pause_key: &'static str,
    /// The first button reacts.
    pub stop_enabled: bool,
    /// The pause button reacts (pause or resume applies).
    pub pause_enabled: bool,
    /// The restart button reacts.
    pub restart_enabled: bool,
    /// The abort button reacts.
    pub abort_enabled: bool,
    /// What a click on abort reports.
    pub abort_action: BarAction,
    /// What a click on pause reports.
    pub pause_action: BarAction,
    /// The handle moves the region (waiting or paused).
    pub movable: bool,
    /// The timer text, when the setting shows it.
    pub timer: Option<String>,
    /// The microphone is on.
    pub voice_on: bool,
    /// Key of the voice button text.
    pub voice_key: &'static str,
    /// The voice button says the change is for the next recording.
    pub voice_next: bool,
    /// Buttons carry their text.
    pub show_labels: bool,
    /// The inline abort question is open.
    pub confirming: bool,
}

/// The i18n key of the state text; the end states stay readable until the windows close.
fn state_key(state: RecorderState) -> &'static str {
    // One text per state (the original's tray wording)
    match state {
        RecorderState::Countdown => "recorder-countdown",
        RecorderState::Recording => "recorder-recording",
        RecorderState::Paused => "recorder-paused",
        RecorderState::Stopping => "recorder-stopping",
        RecorderState::Encoding => "recorder-encoding",
        RecorderState::Done => "recorder-stopped",
        RecorderState::Aborted => "recorder-aborted",
        RecorderState::Failed => "recorder-failed",
        RecorderState::Idle | RecorderState::BeforeStart => "recorder-waiting",
    }
}

/// The bar's view of `input`.
pub fn build_bar_view(input: &BarInput) -> BarView {
    let actions = available_actions(input.state);
    let settings = input.settings;
    // A new recording clears what belonged to the last one: the open question and the time
    let fresh = input.state == RecorderState::BeforeStart;
    // Branch taken only when `let elapsed = if fresh { 0.0 } else { input.elapsed_ms };`
    let elapsed = if fresh { 0.0 } else { input.elapsed_ms };
    BarView {
        state: input.state,
        state_key: state_key(input.state),
        seconds: i64::from(input.seconds.unwrap_or(0)),
        percent: input.percent.unwrap_or(0.0).round() as i64,
        encoding: input.state == RecorderState::Encoding,
        // Branch taken only when `stop_key: if input.state == RecorderState::Countdown`
        stop_key: if input.state == RecorderState::Countdown {
            "recorder-start"
        } else {
            "recorder-stop"
        },
        // Branch taken only when `pause_key: if actions.resume`
        pause_key: if actions.resume {
            "recorder-resume"
        } else {
            "recorder-pause"
        },
        stop_enabled: actions.stop,
        pause_enabled: actions.pause || actions.resume,
        restart_enabled: actions.restart,
        abort_enabled: actions.abort,
        // Branch taken only when `abort_action: if settings.ask_confirmation`
        abort_action: if settings.ask_confirmation {
            BarAction::AskAbort
        } else {
            BarAction::Abort
        },
        // Branch taken only when `pause_action: if actions.resume`
        pause_action: if actions.resume {
            BarAction::Resume
        } else {
            BarAction::Pause
        },
        movable: matches!(input.state, RecorderState::Countdown | RecorderState::Paused),
        timer: settings.show_timer.then(|| format_elapsed(elapsed)),
        voice_on: settings.microphone,
        // Branch taken only when `voice_key: if settings.microphone`
        voice_key: if settings.microphone {
            "recorder-voice-on"
        } else {
            "recorder-voice-off"
        },
        // During the start delay the change still applies to this recording
        voice_next: !matches!(input.state, RecorderState::Countdown | RecorderState::BeforeStart),
        show_labels: settings.show_button_labels,
        confirming: input.confirming && !fresh,
    }
}

/// What the border draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BorderView {
    /// The start-delay number; empty outside the start delay.
    pub countdown: String,
}

/// The border's view: only the start delay shows its number.
pub fn build_border_view(state: RecorderState, seconds: Option<u32>) -> BorderView {
    // The number belongs to the countdown only
    let countdown = match (state, seconds) {
        (RecorderState::Countdown, Some(s)) => s.to_string(),
        _ => String::new(),
    };
    BorderView { countdown }
}

/// The bar's stopwatch: counts only the stretches the recorder was recording and asks for a repaint four times a
/// second only then (the original's 250 ms interval that lives only while recording).
#[derive(Clone, Debug, Default)]
pub struct BarClock {
    segments: Vec<Segment>,
    state: Option<RecorderState>,
}

impl BarClock {
    /// Tells the clock the recorder's state at `now` (ms).
    pub fn observe(&mut self, state: RecorderState, now: f64) {
        let running = self.segments.last().is_some_and(|s| s.to.is_none());
        // One arm per case of `state`
        match state {
            // A new recording starts from zero
            RecorderState::BeforeStart => self.segments.clear(),
            // Recording opens a stretch unless one is open
            RecorderState::Recording if !running => self.segments.push(Segment { from: now, to: None }),
            // Anything else closes the open stretch
            RecorderState::Recording => {}
            RecorderState::Idle
            | RecorderState::Countdown
            | RecorderState::Paused
            | RecorderState::Stopping
            | RecorderState::Encoding
            | RecorderState::Done
            | RecorderState::Aborted
            | RecorderState::Failed => self.close(now),
        }
        self.state = Some(state);
    }

    /// Ends the open stretch at `now`.
    fn close(&mut self, now: f64) {
        // Only a running stretch has an end to set
        if let Some(last) = self.segments.last_mut().filter(|s| s.to.is_none()) {
            last.to = Some(now);
        }
    }

    /// Recording time in ms at `now`; pauses do not count.
    pub fn elapsed(&self, now: f64) -> f64 {
        elapsed_ms(&self.segments, now)
    }

    /// When the bar must be drawn again: every 250 ms while recording, never otherwise.
    pub fn repaint_after(&self) -> Option<Duration> {
        (self.state == Some(RecorderState::Recording)).then_some(Duration::from_millis(250))
    }
}
