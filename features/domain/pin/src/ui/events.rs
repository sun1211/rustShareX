//! Turns egui input into pin commands and the windows' intents. Pure: no drawing here.

use crate::hub::PinPicture;
use egui::{Event, Key, Modifiers, PointerButton};
use serde_json::json;
use sx_capture_math::pin::{
    PinCommand, PinMods, PinSettings, PinState, pin_key_command, pin_wheel_command, reset_pin,
};
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_shell::intents::Intent;

/// What the user did to a pinned window this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinInput {
    /// A geometry command (wheel, key).
    Command(PinCommand),
    /// Middle click: scale 100 %, opacity 100 %.
    Reset,
    /// Open the options window.
    Options,
}

/// The DOM-style names of the keys the pin understands.
const KEY_NAMES: [(Key, &str); 9] = [
    (Key::ArrowLeft, "ArrowLeft"),
    (Key::ArrowRight, "ArrowRight"),
    (Key::ArrowUp, "ArrowUp"),
    (Key::ArrowDown, "ArrowDown"),
    (Key::Escape, "Escape"),
    (Key::C, "c"),
    (Key::Plus, "+"),
    (Key::Equals, "="),
    (Key::Minus, "-"),
];

/// The modifiers as the geometry knows them.
pub fn pin_mods(m: Modifiers) -> PinMods {
    // On macOS Command plays Ctrl (`command`), elsewhere Ctrl
    PinMods {
        ctrl: m.command,
        shift: m.shift,
        alt: m.alt,
        meta: false,
    }
}

/// The inputs a frame's events mean for a pinned window.
#[allow(
    clippy::wildcard_enum_match_arm,
    reason = "egui's event enum grows; the pin reads three kinds"
)]
pub fn pin_inputs(events: &[Event], state: &PinState, settings: &PinSettings) -> Vec<PinInput> {
    let mut out = Vec::new();
    // One input per event the pin understands
    for event in events {
        // Each egui event maps to at most one pin input; the rest are ignored
        match event {
            Event::MouseWheel { delta, modifiers, .. } => out.extend(
                pin_wheel_command(f64::from(delta.y), pin_mods(*modifiers), state, settings)
                    .map(PinInput::Command),
            ),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => out.extend(
                KEY_NAMES
                    .iter()
                    .find(|(k, _)| k == key)
                    .and_then(|(_, name)| pin_key_command(name, pin_mods(*modifiers), state, settings))
                    .map(PinInput::Command),
            ),
            Event::PointerButton {
                button: PointerButton::Middle,
                pressed: false,
                ..
            } => out.push(PinInput::Reset),
            // Everything else is the window's own
            _ => {}
        }
    }
    out
}

/// The state a reset gives.
pub fn reset_state(state: &PinState) -> PinState {
    reset_pin(state)
}

/// A command run from a window.
pub fn run(id: &str, params: serde_json::Value) -> Intent {
    Intent::Run(Request::new(id, Origin::Ui).params(params))
}

/// The intent that closes one pin.
pub fn close_intent(id: u64) -> Intent {
    run("pin.close", json!({ "id": id }))
}

/// The intent that copies one pin's picture.
pub fn copy_intent(id: u64) -> Intent {
    run("pin.copy", json!({ "id": id }))
}

/// The intent that saves the options of a draft into the settings file.
pub fn save_options_intent(value: serde_json::Value) -> Intent {
    run(
        "settings.set",
        json!({
            "section": "application",
            "path": "DefaultTaskSettings.ToolsSettings.PinToScreenOptions",
            "value": value,
        }),
    )
}

/// A picture from a texture-ready RGBA buffer (the region path of the tests).
pub fn picture_of(width: u32, height: u32, rgba: Vec<u8>) -> Option<PinPicture> {
    PinPicture::new(width, height, std::sync::Arc::new(rgba))
}
