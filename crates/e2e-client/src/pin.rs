//! Helpers for the pin to screen windows (`pin`, `pin-startup`, `pin-options` viewports) used by the R6-07 e2e cases.
use crate::client::Client;
use crate::harness::wait_for;
use crate::screens::test_ids_in;
use serde_json::{Value, json};
use std::time::Duration;

/// The pin hub's state (`pin.probe`): pins, start-up window, options.
pub fn probe(client: &mut Client) -> Result<Value, String> {
    client.call("pin.probe", json!({}))
}

/// Waits until the probe satisfies `ready`; returns that probe.
pub fn wait_probe(client: &mut Client, what: &str, ready: impl Fn(&Value) -> bool) -> Result<Value, String> {
    let mut last = Value::Null;
    let waited = wait_for(Duration::from_secs(15), what, || {
        // A failed probe is retried, a ready one ends the wait
        let state = probe(client).ok();
        last = state.clone().unwrap_or(Value::Null);
        state.filter(|p| ready(p))
    });
    // A timeout carries the last state, which tells which half of the condition failed
    waited.map_err(|e| format!("{e}; last pin state: {last}"))
}

/// The newest pin of a probe (the window shows it).
pub fn top(state: &Value) -> Value {
    state["pins"]
        .as_array()
        .and_then(|pins| pins.last())
        .cloned()
        .unwrap_or(Value::Null)
}

/// The width and height of the newest pin's window.
pub fn size(state: &Value) -> (i64, i64) {
    let b = &top(state)["bounds"];
    (
        b["width"].as_i64().unwrap_or(-1),
        b["height"].as_i64().unwrap_or(-1),
    )
}

/// Waits until a pin with a placed window exists beyond `known` pins; returns the probe.
pub fn wait_new_pin(client: &mut Client, known: usize) -> Result<Value, String> {
    wait_probe(client, "a new placed pin", |p| {
        // The pin counts once the window has bounds
        p["count"].as_u64().unwrap_or(0) as usize > known && !top(p)["bounds"].is_null()
    })
}

/// Whether `viewport` draws `id` now.
pub fn drawn(client: &mut Client, viewport: &str, id: &str) -> bool {
    client
        .inspect(viewport)
        .map(|t| test_ids_in(&t).iter().any(|i| i == id))
        .unwrap_or(false)
}

/// Waits until `viewport` draws `id`.
pub fn wait_drawn(client: &mut Client, viewport: &str, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(15), id, || {
        drawn(client, viewport, id).then_some(())
    })
}

/// Presses a key in the pin window.
pub fn key(client: &mut Client, key: &str, modifiers: &[&str]) -> Result<(), String> {
    key_in(client, "pin", key, modifiers)
}

/// Presses a key in `viewport`.
pub fn key_in(client: &mut Client, viewport: &str, key: &str, modifiers: &[&str]) -> Result<(), String> {
    client
        .call(
            "ui.key",
            json!({ "key": key, "modifiers": modifiers, "viewport": viewport }),
        )
        .map(|_| ())
}

/// The centre of a pin window of `width` × `height` points.
pub fn centre(width: i64, height: i64) -> (f64, f64) {
    (width as f64 / 2.0, height as f64 / 2.0)
}

/// Moves the pointer onto the pin so the hover toolbar shows.
pub fn hover(client: &mut Client, at: (f64, f64)) -> Result<(), String> {
    client
        .call("ui.hover", json!({ "x": at.0, "y": at.1, "viewport": "pin" }))
        .map(|_| ())
}
