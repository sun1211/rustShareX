//! Turns egui input into the overlay state machine's events.
//!
//! Original: the `MouseDown/Move/Up`, `KeyDown/KeyUp`, `MouseWheel` handlers of `RegionCaptureForm`. Ported from: `$TS`
//! `region-overlay.tsx` (`buttonName`, the pointer, key and wheel handlers).

use crate::overlay::state::{Button, Event, Phase, Pt};
use egui::{Key, Modifiers, PointerButton, Pos2};

/// The overlay's button for an egui one.
pub fn button_of(button: PointerButton) -> Button {
    match button {
        PointerButton::Primary => Button::Left,
        PointerButton::Secondary => Button::Right,
        PointerButton::Middle => Button::Middle,
        PointerButton::Extra1 => Button::X1,
        PointerButton::Extra2 => Button::X2,
    }
}

#[allow(clippy::wildcard_enum_match_arm)] // egui's `Key` has ~150 variants; only the listed ones matter
/// The state machine's key name (the DOM `KeyboardEvent.key` of the `$TS` overlay), or `None` for a key it ignores.
pub fn key_name(key: Key) -> Option<&'static str> {
    // Only the keys the overlay acts on get a name
    match key {
        Key::Escape => Some("Escape"),
        Key::Enter => Some("Enter"),
        Key::Space => Some(" "),
        Key::Backtick => Some("`"),
        Key::Delete => Some("Delete"),
        Key::Tab => Some("Tab"),
        Key::Insert => Some("Insert"),
        Key::H => Some("h"),
        Key::Z => Some("z"),
        Key::ArrowLeft => Some("ArrowLeft"),
        Key::ArrowRight => Some("ArrowRight"),
        Key::ArrowUp => Some("ArrowUp"),
        Key::ArrowDown => Some("ArrowDown"),
        Key::Num0 => Some("0"),
        Key::Num1 => Some("1"),
        Key::Num2 => Some("2"),
        Key::Num3 => Some("3"),
        Key::Num4 => Some("4"),
        Key::Num5 => Some("5"),
        Key::Num6 => Some("6"),
        Key::Num7 => Some("7"),
        Key::Num8 => Some("8"),
        Key::Num9 => Some("9"),
        _ => None,
    }
}

#[allow(clippy::wildcard_enum_match_arm)] // egui's `Event` kinds the overlay ignores are not listed
/// The events of one frame, in order. `to_virtual` maps a window position (points) to a virtual physical pixel and `now` is
/// the clock in ms.
pub fn map_events(
    events: &[egui::Event],
    to_virtual: &dyn Fn(Pos2) -> Pt,
    now: f64,
    held: Modifiers,
) -> Vec<Event> {
    let mut out = Vec::new();
    // One state-machine event per relevant egui event
    for event in events {
        // Events the overlay does not use are dropped at the end of the match
        match event {
            egui::Event::PointerMoved(pos) => {
                out.push(Event::Move {
                    point: to_virtual(*pos),
                    // A move carries the keys held down at that moment
                    shift: held.shift,
                    ctrl: held.command || held.ctrl,
                });
            }
            egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers,
            } => {
                out.push(button_event(
                    button_of(*button),
                    *pressed,
                    to_virtual(*pos),
                    *modifiers,
                ));
            }
            egui::Event::Key {
                key,
                pressed,
                repeat,
                modifiers,
                ..
            } => {
                // A held key acts once, except the arrows that keep moving the crosshair
                if *repeat && !is_arrow(*key) {
                    continue;
                }
                // Only keys with a name in the state machine are forwarded
                if let Some(name) = key_name(*key) {
                    out.push(Event::Key {
                        key: name.to_owned(),
                        phase: if *pressed { Phase::Down } else { Phase::Up }, // Key up and key down map to the machine's two phases
                        shift: modifiers.shift,
                        ctrl: modifiers.command || modifiers.ctrl,
                        now,
                    });
                }
            }
            egui::Event::MouseWheel { delta, .. } => {
                // The DOM's deltaY grows downward, egui's upward
                out.push(Event::Wheel {
                    delta_y: -f64::from(delta.y),
                });
            }
            // Every other event kind is irrelevant to the overlay
            _ => {}
        }
    }
    out
}

/// Arrow keys repeat so the crosshair keeps moving while held.
fn is_arrow(key: Key) -> bool {
    matches!(
        key,
        Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown
    )
}

/// A press or a release of `button`.
fn button_event(button: Button, pressed: bool, point: Pt, m: Modifiers) -> Event {
    let (shift, ctrl) = (m.shift, m.command || m.ctrl);
    // A press captures the pointer for the drag; a release ends it
    if pressed {
        Event::Down {
            button,
            point,
            shift,
            ctrl,
        }
    } else {
        Event::Up {
            button,
            point,
            shift,
            ctrl,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn virt(p: Pos2) -> Pt {
        Pt {
            x: f64::from(p.x) * 2.0,
            y: f64::from(p.y) * 2.0,
        }
    }

    /// Covers: [F-RGN-01] DOM-like button names: left, middle, right, X1, X2
    #[test]
    fn maps_buttons() {
        let names = [
            PointerButton::Primary,
            PointerButton::Middle,
            PointerButton::Secondary,
            PointerButton::Extra1,
            PointerButton::Extra2,
        ]
        .map(button_of);
        assert_eq!(
            names,
            [
                Button::Left,
                Button::Middle,
                Button::Right,
                Button::X1,
                Button::X2
            ]
        );
    }

    /// Covers: [F-RGN-01] pointer, key and wheel events become overlay events in virtual pixels; unnamed keys are dropped
    #[test]
    fn maps_pointer_keys_and_wheel() {
        // Build one event of each kind: a click with Shift, an Escape release, an unnamed key and a wheel step
        let down = egui::Event::PointerButton {
            pos: Pos2::new(3.0, 4.0),
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::SHIFT,
        };
        let esc = egui::Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let unnamed = egui::Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, 1.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        };
        let out = map_events(&[down, esc, unnamed, wheel], &virt, 7.0, Modifiers::NONE);
        assert_eq!(out.len(), 3);
        assert!(
            matches!(&out[0], Event::Down { button: Button::Left, point, shift: true, ctrl: false } if *point == Pt { x: 6.0, y: 8.0 })
        );
        assert!(matches!(&out[1], Event::Key { key, phase: Phase::Up, .. } if key == "Escape"));
        assert!(matches!(&out[2], Event::Wheel { delta_y } if *delta_y == -1.0));
    }

    /// Covers: [F-RGN-04] a move reports the modifier keys held at that moment (Shift squares, Ctrl carries the selection)
    #[test]
    fn a_move_carries_the_held_modifiers() {
        let virt = |p: Pos2| Pt {
            x: f64::from(p.x),
            y: f64::from(p.y),
        };
        let moved = egui::Event::PointerMoved(Pos2::new(1.0, 2.0));
        // Shift held: the move is a shift move
        let out = map_events(std::slice::from_ref(&moved), &virt, 0.0, Modifiers::SHIFT);
        assert!(matches!(
            &out[0],
            Event::Move {
                shift: true,
                ctrl: false,
                ..
            }
        ));
        // Nothing held: a plain move
        let out = map_events(&[moved], &virt, 0.0, Modifiers::NONE);
        assert!(matches!(
            &out[0],
            Event::Move {
                shift: false,
                ctrl: false,
                ..
            }
        ));
    }
}
