//! Turns egui input into canvas events and the menu and dialog answers into commands on the state.

use crate::annotation_clipboard::AnnotationClipboard;
use crate::session::{DocumentSession, ExitAnswer};
use crate::state::{CanvasEvent, EditorState, Mods};
use crate::viewport::Pt;
use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton as EguiButton, Pos2, Rect};
use sx_editor_core::PointerButton;

/// The web-style key code of an egui key (what the editor's key table is keyed by); `None` for keys it has no name for.
#[must_use]
#[allow(clippy::wildcard_enum_match_arm)] // foreign enums: unlisted variants are not the editor's
pub fn code_of(key: Key) -> Option<String> {
    let name = key.name();
    // Letters are KeyA.., digits Digit0.., the rest keep their name
    Some(match key {
        Key::Plus | Key::Equals => "Equal".to_owned(),
        Key::Minus => "Minus".to_owned(),
        Key::Space => "Space".to_owned(),
        // egui names the arrows `Up`; the web-style codes the editor's key table knows say `ArrowUp`
        Key::ArrowUp => "ArrowUp".to_owned(),
        Key::ArrowDown => "ArrowDown".to_owned(),
        Key::ArrowLeft => "ArrowLeft".to_owned(),
        Key::ArrowRight => "ArrowRight".to_owned(),
        Key::Num0
        | Key::Num1
        | Key::Num2
        | Key::Num3
        | Key::Num4
        | Key::Num5
        | Key::Num6
        | Key::Num7
        | Key::Num8
        | Key::Num9 => {
            format!("Digit{name}")
        }
        _ if name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic() => format!("Key{name}"),
        _ => name.to_owned(),
    })
}

/// The editor's modifier set from egui's.
fn mods_of(m: &Modifiers) -> Mods {
    Mods {
        shift: m.shift,
        ctrl: m.ctrl,
        alt: m.alt,
        meta: m.mac_cmd,
    }
}

/// A point relative to the canvas.
fn local(pos: Pos2, canvas: Rect) -> Pt {
    Pt {
        x: f64::from(pos.x - canvas.min.x),
        y: f64::from(pos.y - canvas.min.y),
    }
}

/// The editor's button of egui's; `None` for the extra buttons the editor has no use for.
#[allow(clippy::wildcard_enum_match_arm)] // foreign enums: unlisted variants are not the editor's
fn button_of(button: EguiButton) -> Option<PointerButton> {
    match button {
        EguiButton::Primary => Some(PointerButton::Left),
        EguiButton::Secondary => Some(PointerButton::Right),
        EguiButton::Middle => Some(PointerButton::Middle),
        _ => None,
    }
}

/// The canvas events of this frame's input; pointer events count only over the canvas, keys only when `keys` is true.
#[must_use]
#[allow(clippy::wildcard_enum_match_arm)] // foreign enums: unlisted variants are not the editor's
pub fn canvas_events(
    events: &[Event],
    canvas: Rect,
    hovered: bool,
    keys: bool,
    now_ms: f64,
) -> Vec<CanvasEvent> {
    let mut out = Vec::new();
    // One translation per kind of egui event
    for event in events {
        // One translation per kind of egui event
        match event {
            Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers,
            } if hovered || !pressed => {
                // Extra mouse buttons are not the editor's
                let Some(button) = button_of(*button) else {
                    continue;
                };
                let (pos, mods) = (local(*pos, canvas), mods_of(modifiers));
                // A press or a release
                out.push(if *pressed {
                    CanvasEvent::Press {
                        pos,
                        button,
                        time: now_ms,
                        detail: 0,
                        mods,
                    }
                } else {
                    CanvasEvent::Release { pos, button, mods }
                });
            }
            Event::PointerMoved(pos) => out.push(CanvasEvent::Move {
                pos: local(*pos, canvas),
                mods: Mods::default(),
            }),
            Event::MouseWheel {
                unit,
                delta,
                modifiers,
                ..
            } if hovered => {
                // Lines count as 40 px each; a scroll up is a negative delta like the browser's
                let step = if *unit == MouseWheelUnit::Line { 40.0 } else { 1.0 };
                let pos = local(canvas.center(), canvas);
                out.push(CanvasEvent::Wheel {
                    pos,
                    delta_y: -f64::from(delta.y * step),
                    pinch: modifiers.ctrl,
                });
            }
            Event::Key {
                key,
                pressed,
                modifiers,
                repeat,
                ..
            } if keys && !(*repeat && !*pressed) => {
                // Keys without a web-style name are not the editor's
                let Some(code) = code_of(*key) else { continue };
                // A key down or up
                out.push(if *pressed {
                    CanvasEvent::KeyDown {
                        code,
                        mods: mods_of(modifiers),
                    }
                } else {
                    CanvasEvent::KeyUp { code }
                });
            }
            _ => {}
        }
    }
    out
}

/// What a click on a context menu row does on the state.
pub fn run_menu_command(state: &mut EditorState, id: &str) {
    // One command per row id
    match id {
        "undo" => state.core.undo(),
        "redo" => state.core.redo(),
        "delete" => state.core.delete_selected(),
        "deleteAll" => {
            let _ = state.core.key_down(
                "Delete",
                sx_editor_core::KeyModifiers {
                    shift: true,
                    ..Default::default()
                },
            );
        }
        "cut" => drop(AnnotationClipboard::cut(&mut state.clipboard, &mut state.core)),
        "copy" => drop(AnnotationClipboard::copy(&mut state.clipboard, &state.core)),
        "paste" => {
            // A fresh id from how many annotations there are
            let id = format!("paste-{}", state.core.annotations().len());
            drop(state.clipboard.paste(&mut state.core, &id));
        }
        "duplicate" => drop(state.core.key_down(
            "D",
            sx_editor_core::KeyModifiers {
                ctrl: true,
                ..Default::default()
            },
        )),
        "bringToFront" => drop(
            state
                .core
                .key_down("Home", sx_editor_core::KeyModifiers::default()),
        ),
        "bringForward" => drop(
            state
                .core
                .key_down("PageUp", sx_editor_core::KeyModifiers::default()),
        ),
        "sendBackward" => drop(
            state
                .core
                .key_down("PageDown", sx_editor_core::KeyModifiers::default()),
        ),
        "sendToBack" => drop(
            state
                .core
                .key_down("End", sx_editor_core::KeyModifiers::default()),
        ),
        _ => {}
    }
    state.session.on_changed();
}

/// What an answer to the exit confirmation does: whether the window closes.
#[must_use]
pub fn answer_exit(answer: ExitAnswer) -> bool {
    matches!(
        DocumentSession::answer_exit(answer),
        crate::session::ExitStep::Close { .. }
    )
}

#[cfg(test)]
mod arrow_tests {
    use super::code_of;
    use egui::Key;

    /// Covers: [F-ED-07] the arrow keys reach the editor's key table with the web-style codes it knows (the nudge)
    #[test]
    fn arrows_are_named_as_the_key_table_knows_them() {
        // One iteration per arrow
        for (key, code) in [
            (Key::ArrowUp, "ArrowUp"),
            (Key::ArrowDown, "ArrowDown"),
            (Key::ArrowLeft, "ArrowLeft"),
            (Key::ArrowRight, "ArrowRight"),
        ] {
            assert_eq!(code_of(key).as_deref(), Some(code));
        }
    }
}
