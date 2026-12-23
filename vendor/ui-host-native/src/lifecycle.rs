//! The lifecycle of the UI stack (ShareX plan v7 card K7-09; v6 card B6): pure, so a table can say what it does.
//!
//! The stack is the GPU device, the surfaces, the egui context with its fonts and the window contents. It exists only while a
//! window is wanted: `Down` holds none of it, `Warming` is the build, `Up` is built, `Linger` keeps it for [`LINGER`] after the
//! last window closed so a reopen costs nothing. `step` says what to do; the loop does it (`native/wgpu_integration.rs`).

use std::time::Duration;

/// How long the stack outlives the last window (v6 decision D4).
pub const LINGER: Duration = Duration::from_secs(60);

/// Where the stack is. Times are the age of the app, so a test can say "second 70" without a clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Nothing of the stack exists.
    Down,
    /// The stack is being built.
    Warming,
    /// The stack is built.
    Up,
    /// The last window closed; the stack is torn down at `until` unless something wants it again.
    Linger {
        /// The age of the app at which the linger ends.
        until: Duration,
    },
}

impl State {
    /// The name `ui.state` answers with.
    #[must_use]
    pub fn name(self) -> &'static str {
        // One name per state; the time of a linger is not part of it
        match self {
            Self::Down => "down",
            Self::Warming => "warming",
            Self::Up => "up",
            Self::Linger { .. } => "linger",
        }
    }
}

/// What happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A window is wanted (a tray click, a hotkey, a second launch, a toast, a capture).
    WindowWanted,
    /// No window is wanted any more.
    LastWindowClosed,
    /// Time passed; `held` is true while something that must not be lost is open (an editor with unsaved work, a dialog).
    Tick {
        /// An editor with unsaved work or a pending dialog keeps the stack.
        held: bool,
    },
    /// The stack is built and its first frame is out.
    WarmReady,
    /// A window will be wanted within moments (the hotkey was pressed, a second launch arrived): build ahead.
    PrewarmHint,
    /// The app ends.
    Quit,
}

/// What to do about it, in the order given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Create the wgpu instance, adapter, device and queue.
    CreateGpu,
    /// Create the egui context and the painter on it.
    BuildContext,
    /// Load the system font into the context.
    LoadFonts,
    /// Open the windows that are wanted.
    OpenWindows,
    /// Wake the loop at this age of the app to look at the linger again.
    StartLinger(Duration),
    /// Drop the stack, in the order of `native/wgpu_integration.rs::tear_down`.
    Teardown,
}

/// The one function of the lifecycle: the state, an event and the age of the app in, the next state and the actions out, with
/// the linger of [`LINGER`].
#[must_use]
pub fn step(state: State, event: Event, now: Duration) -> (State, Vec<Action>) {
    step_with(state, event, now, LINGER)
}

/// [`step`] with another linger: the e2e build shortens it (`SHAREX_UI_LINGER_MS`) so that a test does not wait a minute.
#[must_use]
pub fn step_with(state: State, event: Event, now: Duration, linger: Duration) -> (State, Vec<Action>) {
    // The end of a linger that starts now
    let until = now + linger;
    // One arm per pair; the pairs that change nothing are listed so that none is left to chance
    match (state, event) {
        // A window is wanted and nothing exists: build, then open
        (State::Down, Event::WindowWanted) => (
            State::Warming,
            vec![
                Action::CreateGpu,
                Action::BuildContext,
                Action::LoadFonts,
                Action::OpenWindows,
            ],
        ),
        // A hint builds ahead but opens nothing: the window that follows asks for itself
        (State::Down, Event::PrewarmHint) => (
            State::Warming,
            vec![Action::CreateGpu, Action::BuildContext, Action::LoadFonts],
        ),
        // A window wanted during the build is opened as soon as it is wanted
        (State::Warming, Event::WindowWanted) => (State::Warming, vec![Action::OpenWindows]),
        // The first frame is out
        (State::Warming, Event::WarmReady) => (State::Up, vec![]),
        // A window wanted while the stack lingers is a reopen: no work
        (State::Linger { .. }, Event::WindowWanted) => (State::Up, vec![]),
        // The last window closed, in the build or after it: the stack stays for a while
        (State::Up | State::Warming, Event::LastWindowClosed) => {
            (State::Linger { until }, vec![Action::StartLinger(until)])
        }
        // A hint during a linger says a window is coming, so the stack outlives the wait
        (State::Linger { .. }, Event::PrewarmHint) => {
            (State::Linger { until }, vec![Action::StartLinger(until)])
        }
        // The linger looks at the clock: unsaved work extends it, the end tears down
        (State::Linger { until: end }, Event::Tick { held }) => {
            // Before the end nothing happens
            if now < end {
                (state, vec![])
            // Unsaved work or a pending dialog is a window that is wanted: the linger starts again
            } else if held {
                (State::Linger { until }, vec![Action::StartLinger(until)])
            // The end of the linger: the stack goes
            } else {
                (State::Down, vec![Action::Teardown])
            }
        }
        // The app ends: what is built goes; a stack that is Down has nothing to drop
        (State::Down, Event::Quit) => (State::Down, vec![]),
        (_, Event::Quit) => (State::Down, vec![Action::Teardown]),
        // Everything else changes nothing: Up with a window or a tick, Down with a tick or a close, a second hint
        (state, _) => (state, vec![]),
    }
}

/// The age of the app at which the loop must look at the lifecycle again, if it must: only a linger has an end.
#[must_use]
pub fn wake_at(state: State) -> Option<Duration> {
    // Only the linger waits for a time
    match state {
        State::Linger { until } => Some(until),
        State::Down | State::Warming | State::Up => None,
    }
}
