//! `ui.state` and `ui_down`: what the control channel says about the UI stack of design B (plan v7 card K7-09, step 1).
//!
//! Spec: v6 card B5: "Control commands that need the UI (`ui.*`) behave this way when the UI is Down: `ui.state` always
//! answers (`Down|Warming|Up|Linger`); the others return `ui_down`". The host of the lifecycle is faked here by the cell it
//! writes its state to.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use serde_json::json;
use std::sync::Arc;
use sx_control::ui_state::{UiState, UiStateCell};
use sx_control::{EngineHost, EngineQueue, Handler, Router, UiBridge};

/// A router with no window and no engine whose lifecycle state is `cell`.
fn router(cell: &Arc<UiStateCell>) -> Router {
    Router::new(
        UiBridge::new(),
        EngineQueue::new(Arc::new(|| {})),
        Arc::new(|_| {}),
    )
    .with_ui_state(Arc::clone(cell))
}

/// Covers: [K7-09] `ui.state` answers in every state, and any other `ui.*` method says `ui_down` while the UI is Down and only then.
#[test]
fn ui_state_answers_in_every_state_and_other_ui_methods_say_ui_down() {
    let cell = Arc::new(UiStateCell::new(UiState::Up));
    let router = router(&cell);
    // One row per state: its name on the wire, and whether a UI method is cut off
    for (state, name, cut_off) in [
        (UiState::Down, "down", true),
        (UiState::Warming, "warming", false),
        (UiState::Up, "up", false),
        (UiState::Linger, "linger", false),
    ] {
        cell.set(state);
        // 1. `ui.state` answers whatever the state is
        assert_eq!(
            router.call("ui.state", &json!({})),
            Ok(json!({ "state": name })),
            "ui.state in {name}"
        );
        // 2. Another UI method is refused with the fixed code while Down and goes to the bridge otherwise
        let answer = router.call("ui.inspect", &json!({}));
        let refused = answer == Err("ui_down".to_owned());
        assert_eq!(refused, cut_off, "ui.inspect in {name} answered {answer:?}");
        // 3. A method of another group never depends on the state
        assert!(
            router.call("app.counters", &json!({})).is_ok(),
            "app.counters in {name}"
        );
    }
}

/// Covers: [K7-09] a router that no lifecycle drives is Up: the whole control surface answers as before.
#[test]
fn a_router_without_a_lifecycle_reports_up() {
    let router = Router::new(
        UiBridge::new(),
        EngineQueue::new(Arc::new(|| {})),
        Arc::new(|_| {}),
    );
    assert_eq!(router.call("ui.state", &json!({})), Ok(json!({ "state": "up" })));
}

/// An engine with nothing running: the UI thread of the test answers the queue with it.
struct IdleEngine;

impl EngineHost for IdleEngine {
    fn commands(&self) -> serde_json::Value {
        json!([])
    }
    fn execute(&mut self, _id: &str, _params: serde_json::Value) -> Result<serde_json::Value, String> {
        Ok(json!({}))
    }
    fn inspect(&self, _feature: Option<&str>, _since: Option<u64>) -> serde_json::Value {
        json!({})
    }
    fn busy(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Covers: [K7-09] `app.settle` finds a UI that is Down idle at once: no window exists to draw, and none ever drew in an app that
/// started silent with a tray.
#[test]
fn settle_does_not_wait_for_a_ui_that_is_down() {
    let cell = Arc::new(UiStateCell::new(UiState::Down));
    let queue = EngineQueue::new(Arc::new(|| {}));
    let router =
        Router::new(UiBridge::new(), Arc::clone(&queue), Arc::new(|_| {})).with_ui_state(Arc::clone(&cell));
    // The thread that plays the UI thread answers the engine queue until the test is over
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let pump = {
        let (queue, stop) = (Arc::clone(&queue), Arc::clone(&stop));
        std::thread::spawn(move || {
            let mut engine = IdleEngine;
            // Answer the engine queue until the test stops the thread
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                queue.pump(&mut engine);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        })
    };
    let started = std::time::Instant::now();
    // No window ever drew, which would make the settle of an Up app wait for its first frame
    let down = router.call("app.settle", &json!({ "timeout_ms": 800 }));
    let down_took = started.elapsed();
    // The same app Up and with no frame ever drawn is not settled: the test would pass for a router that ignores the state
    cell.set(UiState::Up);
    let up = router.call("app.settle", &json!({ "timeout_ms": 300 }));
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    pump.join().unwrap();
    assert_eq!(down, Ok(json!("ok")), "Down took {down_took:?}");
    assert!(up.is_err(), "an Up UI with no frame drawn settled: {up:?}");
}
