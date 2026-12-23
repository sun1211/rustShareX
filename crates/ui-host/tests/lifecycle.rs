//! The lifecycle of the UI stack as a pure table: state, event and time in, state and actions out (plan v7 card K7-09 step 2).
//!
//! Spec: v6 card B6, "a pure state machine `step(state, event, now) -> (state, Vec<Action>)`". Events: `WindowWanted`,
//! `LastWindowClosed`, `Tick`, `WarmReady`, `PrewarmHint`, `Quit`. Actions: `CreateGpu`, `BuildContext`, `LoadFonts`,
//! `OpenWindows`, `StartLinger(until)`, `Teardown`. Linger is 60 s. "Never torn down while a window is wanted, a dialog is
//! pending, or a viewport reports unsaved work (editor dirty): those count as wanted."
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;
use sx_ui_host::lifecycle::{Action, Event, LINGER, State, step, step_with, wake_at};

/// Seconds since the app started, as the lifecycle reads the clock.
fn at(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

/// The three actions that build the stack, in the order they run.
const BUILD: [Action; 3] = [Action::CreateGpu, Action::BuildContext, Action::LoadFonts];

/// Covers: [K7-09] the table of the card: every row names a state, an event and the state and actions it must give.
/// One row of the card: its name, the state and event it starts from, the time, and the state and actions it ends in.
type Row = (&'static str, State, Event, Duration, State, Vec<Action>);

#[test]
fn the_rows_of_the_card() {
    // (name, state, event, now, expected state, expected actions)
    let rows: Vec<Row> = vec![
        (
            "Down + WindowWanted builds the stack and opens the windows",
            State::Down,
            Event::WindowWanted,
            at(10),
            State::Warming,
            vec![BUILD[0], BUILD[1], BUILD[2], Action::OpenWindows],
        ),
        (
            "Up + LastWindowClosed starts the linger",
            State::Up,
            Event::LastWindowClosed,
            at(10),
            State::Linger {
                until: at(10) + LINGER,
            },
            vec![Action::StartLinger(at(10) + LINGER)],
        ),
        (
            "Linger + WindowWanted is Up again with no work",
            State::Linger { until: at(70) },
            Event::WindowWanted,
            at(20),
            State::Up,
            vec![],
        ),
        (
            "Linger + Tick before the end stays",
            State::Linger { until: at(70) },
            Event::Tick { held: false },
            at(69),
            State::Linger { until: at(70) },
            vec![],
        ),
        (
            "Linger + Tick at the end tears down",
            State::Linger { until: at(70) },
            Event::Tick { held: false },
            at(70),
            State::Down,
            vec![Action::Teardown],
        ),
        (
            "Up + Tick stays Up",
            State::Up,
            Event::Tick { held: false },
            at(500),
            State::Up,
            vec![],
        ),
        (
            "Down + PrewarmHint builds the stack but opens nothing",
            State::Down,
            Event::PrewarmHint,
            at(10),
            State::Warming,
            vec![BUILD[0], BUILD[1], BUILD[2]],
        ),
        (
            "Warming + LastWindowClosed goes to Linger",
            State::Warming,
            Event::LastWindowClosed,
            at(10),
            State::Linger {
                until: at(10) + LINGER,
            },
            vec![Action::StartLinger(at(10) + LINGER)],
        ),
        (
            "Linger + Tick at the end with unsaved work stays and extends",
            State::Linger { until: at(70) },
            Event::Tick { held: true },
            at(70),
            State::Linger {
                until: at(70) + LINGER,
            },
            vec![Action::StartLinger(at(70) + LINGER)],
        ),
    ];
    // Every row of the card is one `step` call and must give its state and actions
    for (name, state, event, now, want_state, want_actions) in rows {
        let (got_state, got_actions) = step(state, event, now);
        assert_eq!((got_state, got_actions), (want_state, want_actions), "{name}");
    }
}

/// Covers: [K7-09] the rows the card leaves out are decided here, each for a reason: no state/event pair is undefined.
#[test]
fn the_other_pairs_are_decided_too() {
    let linger = State::Linger { until: at(70) };
    let rows: Vec<(&str, State, Event, State, Vec<Action>)> = vec![
        // The warm-up finished: the first frame is out
        (
            "Warming + WarmReady is Up",
            State::Warming,
            Event::WarmReady,
            State::Up,
            vec![],
        ),
        // A window wanted while the stack is still being built is opened as soon as it is wanted
        (
            "Warming + WindowWanted opens the windows",
            State::Warming,
            Event::WindowWanted,
            State::Warming,
            vec![Action::OpenWindows],
        ),
        // Nothing to build twice
        (
            "Warming + PrewarmHint changes nothing",
            State::Warming,
            Event::PrewarmHint,
            State::Warming,
            vec![],
        ),
        (
            "Up + WindowWanted changes nothing",
            State::Up,
            Event::WindowWanted,
            State::Up,
            vec![],
        ),
        (
            "Up + PrewarmHint changes nothing",
            State::Up,
            Event::PrewarmHint,
            State::Up,
            vec![],
        ),
        // A hint in Linger says a window is coming: the stack must outlive the wait, so the linger starts again
        (
            "Linger + PrewarmHint restarts the linger",
            linger,
            Event::PrewarmHint,
            State::Linger {
                until: at(20) + LINGER,
            },
            vec![Action::StartLinger(at(20) + LINGER)],
        ),
        // Nothing is open in Down, so nothing closes
        (
            "Down + LastWindowClosed changes nothing",
            State::Down,
            Event::LastWindowClosed,
            State::Down,
            vec![],
        ),
        (
            "Down + Tick changes nothing",
            State::Down,
            Event::Tick { held: true },
            State::Down,
            vec![],
        ),
        (
            "Down + WarmReady changes nothing",
            State::Down,
            Event::WarmReady,
            State::Down,
            vec![],
        ),
        (
            "Linger + LastWindowClosed changes nothing",
            linger,
            Event::LastWindowClosed,
            linger,
            vec![],
        ),
        (
            "Linger + WarmReady changes nothing",
            linger,
            Event::WarmReady,
            linger,
            vec![],
        ),
        // The app ends: whatever is built goes, in the same order as a linger that ran out
        (
            "Up + Quit tears down",
            State::Up,
            Event::Quit,
            State::Down,
            vec![Action::Teardown],
        ),
        (
            "Warming + Quit tears down",
            State::Warming,
            Event::Quit,
            State::Down,
            vec![Action::Teardown],
        ),
        (
            "Linger + Quit tears down",
            linger,
            Event::Quit,
            State::Down,
            vec![Action::Teardown],
        ),
        (
            "Down + Quit has nothing to tear down",
            State::Down,
            Event::Quit,
            State::Down,
            vec![],
        ),
    ];
    // Every other pair is decided too
    for (name, state, event, want_state, want_actions) in rows {
        let (got_state, got_actions) = step(state, event, at(20));
        assert_eq!((got_state, got_actions), (want_state, want_actions), "{name}");
    }
}

/// Covers: [K7-09] the loop sleeps until the end of the linger and not longer; no other state asks to be woken.
#[test]
fn only_the_linger_asks_to_be_woken() {
    assert_eq!(wake_at(State::Linger { until: at(70) }), Some(at(70)));
    // Only the linger has a deadline; the other states wait for events
    for state in [State::Down, State::Warming, State::Up] {
        assert_eq!(wake_at(state), None, "{state:?}");
    }
}

/// Covers: [K7-09] the names `ui.state` reports are the states of the machine.
#[test]
fn the_wire_names_follow_the_state() {
    assert_eq!(State::Down.name(), "down");
    assert_eq!(State::Warming.name(), "warming");
    assert_eq!(State::Up.name(), "up");
    assert_eq!(State::Linger { until: at(1) }.name(), "linger");
}

/// Covers: [K7-09] the e2e build shortens the linger and the whole machine follows it: the end, the extension and the restart.
#[test]
fn a_shorter_linger_moves_every_deadline() {
    let short = Duration::from_millis(300);
    // The last window closes at second 10: the linger ends 300 ms later
    let (state, actions) = step_with(State::Up, Event::LastWindowClosed, at(10), short);
    let until = at(10) + short;
    assert_eq!(
        (state, actions),
        (State::Linger { until }, vec![Action::StartLinger(until)])
    );
    // At the end the stack goes; with unsaved work it stays for another short linger
    assert_eq!(
        step_with(state, Event::Tick { held: false }, until, short),
        (State::Down, vec![Action::Teardown])
    );
    let again = until + short;
    assert_eq!(
        step_with(state, Event::Tick { held: true }, until, short),
        (State::Linger { until: again }, vec![Action::StartLinger(again)])
    );
}
