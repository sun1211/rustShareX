//! The keyboard of the editor: which command a pressed key runs.
//!
//! Original: none (deviation X19, plan v8 U-33, U-35 and U-36).

use super::StudioCmd;
use crate::edit::EditOp;
use crate::selection::{accepts_keys, next_annotation};
use egui::{Event, ImeEvent, Key, Modifiers, Ui};
use serde_json::{Value, json};
use sx_hotkeys_model::{EditorAction, EditorKey, EditorShortcuts, FixedAction, KeyOwner};
use sx_studio_model::{AnnotationKind, Edge, Editor, Selection};

/// What the keys act on.
#[derive(Clone, Copy)]
pub struct KeyTarget<'a> {
    /// The project.
    pub editor: &'a Editor,
    /// What is selected.
    pub selection: &'a Selection,
    /// The position on the timeline.
    pub at: i64,
}

/// The name of a key as the shortcuts store it.
pub fn get_key(key: Key, modifiers: Modifiers) -> EditorKey {
    EditorKey {
        key: key.name().to_lowercase(),
        ctrl: modifiers.command,
        shift: modifiers.shift,
        alt: modifiers.alt,
    }
}

/// The command of an operation of the timeline.
fn edit(op: &EditOp) -> StudioCmd {
    StudioCmd::new("studio.edit", serde_json::to_value(op).unwrap_or(Value::Null))
}

/// The command of a configurable action.
fn run_action(action: EditorAction, at: i64) -> StudioCmd {
    // One command each
    match action {
        EditorAction::AddZoom => edit(&EditOp::AddZoom { at }),
        EditorAction::SplitClip => edit(&EditOp::SplitClip { at }),
        EditorAction::TrimStart => edit(&EditOp::TrimClip {
            at,
            edge: Edge::Start,
        }),
        EditorAction::TrimEnd => edit(&EditOp::TrimClip { at, edge: Edge::End }),
        EditorAction::AddAnnotation => edit(&EditOp::AddAnnotation {
            kind: AnnotationKind::Text,
            content: String::new(),
            at,
        }),
        EditorAction::AddKeyframe => StudioCmd::new("studio.mark", json!({ "at": at })),
        EditorAction::DeleteSelected => StudioCmd::new("studio.delete_selected", json!({})),
        EditorAction::DuplicateSelected => StudioCmd::new("studio.duplicate", json!({})),
        EditorAction::PlayPause => StudioCmd::new("studio.play", json!({})),
    }
}

/// The command of a fixed key; `None` when it does nothing now.
fn run_fixed(action: FixedAction, target: &KeyTarget<'_>) -> Option<StudioCmd> {
    let at = target.at;
    let cycle = |back: bool| {
        let selected = target.selection.annotation.as_deref();
        // Without an annotation here the key goes on to the controls
        next_annotation(target.editor, selected, at, back)
            .map(|_| StudioCmd::new("studio.cycle", json!({ "at": at, "back": back })))
    };
    // One command each
    match action {
        FixedAction::NextAnnotation => cycle(false),
        FixedAction::PreviousAnnotation => cycle(true),
        FixedAction::DeleteSelected => Some(StudioCmd::new("studio.delete_selected", json!({}))),
        FixedAction::Copy => Some(StudioCmd::new("studio.copy", json!({}))),
        FixedAction::Paste => Some(StudioCmd::new("studio.paste", json!({ "at": at }))),
        FixedAction::ClearZooms => Some(edit(&EditOp::ClearZooms)),
        FixedAction::AddSpeed => Some(edit(&EditOp::AddSpeed { at })),
        FixedAction::Undo => Some(StudioCmd::new("studio.undo", json!({}))),
        FixedAction::Redo => Some(StudioCmd::new("studio.redo", json!({}))),
    }
}

/// The key behind an event. The window system turns the keys for copy and paste into events of their own.
fn get_pressed(event: &Event) -> Option<EditorKey> {
    // A held key repeats nothing
    if let Event::Key {
        key,
        pressed: true,
        repeat: false,
        modifiers,
        ..
    } = event
    {
        Some(get_key(*key, *modifiers))
    } else if matches!(event, Event::Copy) {
        Some(EditorKey::ctrl("c"))
    } else if matches!(event, Event::Paste(_) | Event::PasteImage(_)) {
        Some(EditorKey::ctrl("v"))
    } else {
        None
    }
}

/// The commands of the keys of this frame.
pub fn get_key_commands(ui: &Ui, shortcuts: &EditorShortcuts, target: &KeyTarget<'_>) -> Vec<StudioCmd> {
    let ctx = ui.ctx();
    let events = ui.input(|input| input.events.clone());
    let composing = events
        .iter()
        .any(|event| matches!(event, Event::Ime(ImeEvent::Preedit { text, .. }) if !text.is_empty()));
    // The words of a caption or an annotation are typed, not run
    if !accepts_keys(ctx.text_edit_focused(), composing) {
        return Vec::new();
    }
    let pressed = events.iter().filter_map(get_pressed);
    let asked: Vec<StudioCmd> = pressed
        // A key without an action is left alone
        .filter_map(|key| match shortcuts.owner(&key)? {
            KeyOwner::Configurable(action) => Some(run_action(action, target.at)),
            KeyOwner::Fixed(action) => run_fixed(action, target),
        })
        .collect();
    // A focused button would take Space a second time, and Tab would leave the annotations
    if !asked.is_empty()
        && let Some(id) = ctx.memory(egui::Memory::focused)
    {
        ctx.memory_mut(|memory| memory.surrender_focus(id));
    }
    asked
}
