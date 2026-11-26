//! The states of one screen recording: Waiting → BeforeStart → Countdown → Recording ⇄ Paused → Stopping → Encoding →
//! Done, or Aborted from anywhere before Done. Pure: `next_state` says what an event does; the service does the work.
//!
//! Ported from: `$TS features/recording/state-machine.ts`.

/// A recorder state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecorderState {
    /// Nothing running.
    Idle,
    /// FFmpeg is starting.
    BeforeStart,
    /// The start countdown runs.
    Countdown,
    /// Recording.
    Recording,
    /// Paused (a segment ended).
    Paused,
    /// Waiting for FFmpeg to finish the file.
    Stopping,
    /// Encoding after a two-pass recording.
    Encoding,
    /// Finished.
    Done,
    /// Aborted by the user.
    Aborted,
    /// Failed.
    Failed,
}

/// An event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecorderEvent {
    /// Start a recording.
    Begin,
    /// The countdown starts.
    Countdown,
    /// The first frame arrived.
    Started,
    /// Pause.
    Pause,
    /// Resume.
    Resume,
    /// Stop.
    Stop,
    /// FFmpeg exited.
    Stopped,
    /// The second pass starts.
    Encode,
    /// Everything is finished.
    Finished,
    /// Abort.
    Abort,
    /// Restart.
    Restart,
    /// An error.
    Fail,
}

/// The state after an event, `None` when the event does not apply in this state (it is ignored).
pub fn next_state(state: RecorderState, event: RecorderEvent) -> Option<RecorderState> {
    use RecorderEvent as E;
    use RecorderState as S;
    // One arm per (state, event) pair that applies; everything else is ignored
    match (state, event) {
        (S::Idle, E::Begin) => Some(S::BeforeStart),
        // A stop before the first frame (a quick second hotkey press) still finishes whatever was written
        (S::BeforeStart, E::Countdown) => Some(S::Countdown),
        (S::BeforeStart, E::Started) | (S::Countdown, E::Started) => Some(S::Recording),
        (S::BeforeStart, E::Stop) | (S::Recording, E::Stop) | (S::Paused, E::Stop) => Some(S::Stopping),
        (S::Recording, E::Pause) => Some(S::Paused),
        // A resume starts the next segment, which goes through the start again
        (S::Paused, E::Resume) => Some(S::BeforeStart),
        (S::BeforeStart | S::Countdown | S::Recording | S::Paused, E::Restart) => Some(S::BeforeStart),
        (S::Stopping, E::Stopped) => Some(S::Stopping),
        (S::Stopping, E::Encode) => Some(S::Encoding),
        (S::Stopping | S::Encoding, E::Finished) => Some(S::Done),
        // Abort and failure work from every running state
        (s, E::Abort) if is_recording_active(s) => Some(S::Aborted),
        (s, E::Fail) if is_recording_active(s) => Some(S::Failed),
        _ => None,
    }
}

/// A recording that is running, paused or finishing: another one cannot start and the app asks before exiting.
pub fn is_recording_active(state: RecorderState) -> bool {
    !matches!(
        state,
        RecorderState::Idle | RecorderState::Done | RecorderState::Aborted | RecorderState::Failed
    )
}

/// The recorder bar's buttons that apply in a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AvailableActions {
    /// Stop.
    pub stop: bool,
    /// Pause.
    pub pause: bool,
    /// Resume.
    pub resume: bool,
    /// Restart.
    pub restart: bool,
    /// Abort.
    pub abort: bool,
}

/// Which buttons apply in a state.
pub fn available_actions(state: RecorderState) -> AvailableActions {
    use RecorderState as S;
    AvailableActions {
        stop: matches!(state, S::Recording | S::Paused | S::Countdown),
        pause: state == S::Recording,
        resume: state == S::Paused,
        restart: matches!(state, S::Recording | S::Paused),
        abort: is_recording_active(state),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use RecorderEvent as E;
    use RecorderState as S;

    /// Covers: [FS-11-02], [F-REC-16]
    #[test]
    fn walks_the_normal_path_and_the_branches() {
        // Ported: plan.test.ts "walks the normal path and the pause / restart / abort branches"
        let path = [
            (S::Idle, E::Begin, Some(S::BeforeStart)),
            (S::BeforeStart, E::Countdown, Some(S::Countdown)),
            (S::Countdown, E::Started, Some(S::Recording)),
            (S::Recording, E::Pause, Some(S::Paused)),
            (S::Paused, E::Resume, Some(S::BeforeStart)),
            (S::BeforeStart, E::Started, Some(S::Recording)),
            (S::Recording, E::Stop, Some(S::Stopping)),
            (S::Stopping, E::Encode, Some(S::Encoding)),
            (S::Encoding, E::Finished, Some(S::Done)),
            (S::Recording, E::Abort, Some(S::Aborted)),
            (S::Paused, E::Restart, Some(S::BeforeStart)),
            (S::Idle, E::Stop, None),
            (S::Done, E::Begin, None),
            (S::Stopping, E::Pause, None),
        ];
        // Every row must agree with the table
        for (from, event, to) in path {
            assert_eq!(next_state(from, event), to, "{from:?} + {event:?}");
        }
        // Terminal states ignore everything, including abort and fail
        assert_eq!(next_state(S::Done, E::Abort), None);
        assert_eq!(next_state(S::Failed, E::Fail), None);
        assert_eq!(next_state(S::Encoding, E::Fail), Some(S::Failed));
    }

    /// Covers: [FS-11-02], [F-REC-16]
    #[test]
    fn active_means_running_through_finishing_and_buttons_follow_the_state() {
        // Ported: plan.test.ts "active means running through finishing; the bar's buttons follow the state"
        assert!(
            [S::Idle, S::Done, S::Aborted, S::Failed]
                .iter()
                .all(|s| !is_recording_active(*s))
        );
        assert!(
            [
                S::BeforeStart,
                S::Countdown,
                S::Recording,
                S::Paused,
                S::Stopping,
                S::Encoding
            ]
            .iter()
            .all(|s| is_recording_active(*s))
        );
        assert_eq!(
            available_actions(S::Recording),
            AvailableActions {
                stop: true,
                pause: true,
                resume: false,
                restart: true,
                abort: true
            }
        );
        assert_eq!(
            available_actions(S::Paused),
            AvailableActions {
                stop: true,
                pause: false,
                resume: true,
                restart: true,
                abort: true
            }
        );
        assert_eq!(
            available_actions(S::Encoding),
            AvailableActions {
                stop: false,
                pause: false,
                resume: false,
                restart: false,
                abort: true
            }
        );
        assert!(!available_actions(S::Idle).abort);
    }
}
