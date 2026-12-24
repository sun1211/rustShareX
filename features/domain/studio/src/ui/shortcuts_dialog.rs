//! The keys of the editor (S-STU-21): the nine that can be changed, and the fixed ones.
//!
//! Original: none (deviation X19, plan v8 U-36).

use super::keys::get_key;
use super::{Look, StudioCmd};
use egui::{Event, Key, Modifiers, Ui, accesskit};
use serde_json::json;
use sx_hotkeys_model::{
    EDITOR_ACTIONS, EditorAction, EditorKey, EditorShortcuts, FixedAction, KeyOwner, fixed_keys,
};
use sx_ui_kit::fonts::OsHint;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_SM, SPACE_4, SPACE_8, SPACE_12};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ConfirmButton, OverlayCardSpec, TileTone, button_ex, footer_buttons, kbd,
    overlay_card,
};

/// Width of the card.
const WIDTH: f32 = 560.0;

/// What the dialog keeps between frames.
#[derive(Debug, Default)]
pub struct KeysState {
    /// The action whose next key is awaited.
    waiting: Option<EditorAction>,
    /// The key that was refused, and what it belongs to.
    refused: Option<(EditorKey, KeyOwner)>,
}

/// The key of the name of an action.
fn get_action_name(action: EditorAction) -> &'static str {
    // One name each
    match action {
        EditorAction::AddZoom => "studio-key-add-zoom",
        EditorAction::SplitClip => "studio-key-split",
        EditorAction::TrimStart => "studio-key-trim-start",
        EditorAction::TrimEnd => "studio-key-trim-end",
        EditorAction::AddAnnotation => "studio-key-add-text",
        EditorAction::AddKeyframe => "studio-key-mark",
        EditorAction::DeleteSelected => "studio-key-delete",
        EditorAction::DuplicateSelected => "studio-key-duplicate",
        EditorAction::PlayPause => "studio-key-play",
    }
}

/// The key of the name of a fixed action.
fn get_fixed_name(action: FixedAction) -> &'static str {
    // One name each
    match action {
        FixedAction::NextAnnotation => "studio-key-next",
        FixedAction::PreviousAnnotation => "studio-key-previous",
        FixedAction::DeleteSelected => "studio-key-delete",
        FixedAction::Copy => "studio-key-copy",
        FixedAction::Paste => "studio-key-paste",
        FixedAction::ClearZooms => "studio-zoom-clear",
        FixedAction::AddSpeed => "studio-key-add-speed",
        FixedAction::Undo => "studio-undo",
        FixedAction::Redo => "studio-redo",
    }
}

/// The key of the name of what owns a key.
fn get_owner_name(owner: KeyOwner) -> &'static str {
    // Both lists have names
    match owner {
        KeyOwner::Configurable(action) => get_action_name(action),
        KeyOwner::Fixed(action) => get_fixed_name(action),
    }
}

/// A key as it is written on keyboards, `Ctrl+Shift+D`.
pub fn format_key(key: &EditorKey, os: OsHint) -> String {
    let mut name = key.key.chars();
    let first = name.next().map(|first| first.to_uppercase().to_string());
    let parts = [
        key.ctrl.then(|| os.modifier_label().to_owned()),
        key.alt.then(|| "Alt".to_owned()),
        key.shift.then(|| "Shift".to_owned()),
        first.map(|first| first + name.as_str()),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join("+")
}

/// Takes the awaited key out of this frame's input, so that nothing else runs on it. Escape gives up.
fn take_key(ui: &Ui, shortcuts: &EditorShortcuts, state: &mut KeysState) -> Option<StudioCmd> {
    let action = state.waiting?;
    let mut pressed: Option<(Key, Modifiers)> = None;
    ui.input_mut(|input| {
        input.events.retain(|event| {
            // Everything that a key press brings along is for this dialog
            if let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            {
                pressed = pressed.or(Some((*key, *modifiers)));
            }
            !matches!(event, Event::Key { .. } | Event::Text(_))
        });
    });
    let (key, modifiers) = pressed?;
    state.waiting = None;
    // The old key stays
    if key == Key::Escape {
        return None;
    }
    let key = get_key(key, modifiers);
    state.refused = shortcuts.conflict(action, &key).map(|owner| (key.clone(), owner));
    // A taken key is not sent
    let params = json!({ "action": action, "key": key });
    state
        .refused
        .is_none()
        .then(|| StudioCmd::new("studio.set_key", params))
}

/// One action and its key, which is a button.
fn render_action(
    ui: &mut Ui,
    look: &Look<'_>,
    shortcuts: &EditorShortcuts,
    action: EditorAction,
    state: &mut KeysState,
) {
    let is_waiting = state.waiting == Some(action);
    // The next key press goes here
    let shown = if is_waiting {
        look.i18n.tr("studio-key-press")
    } else {
        format_key(&shortcuts.key(action), OsHint::current())
    };
    let id = format!("s-stu-21-{}", action.name());
    ui.horizontal(|ui| {
        let spec = ButtonSpec {
            id: &id,
            label: &shown,
            icon: None,
            hint: None,
            variant: ButtonVariant::Default,
            active: is_waiting,
            enabled: true,
            height: H_SM,
        };
        // The next key is for this action
        if button_ex(ui, look.theme, &spec).clicked() {
            *state = KeysState {
                waiting: Some(action),
                refused: None,
            };
        }
        ui.add_space(SPACE_8);
        ui.label(look.i18n.tr(get_action_name(action)));
    });
}

/// The keys that stay as they are.
fn render_fixed(ui: &mut Ui, look: &Look<'_>) {
    ui.label(look.i18n.tr("studio-keys-fixed"));
    // One line each
    for (action, key) in fixed_keys() {
        ui.horizontal(|ui| {
            kbd(ui, look.theme, &format_key(&key, OsHint::current()));
            ui.add_space(SPACE_8);
            ui.label(look.i18n.tr(get_fixed_name(action)));
        });
    }
}

/// Why the last key was not taken.
fn render_refusal(ui: &mut Ui, look: &Look<'_>, state: &KeysState) {
    // Nothing was refused
    let Some((key, owner)) = &state.refused else {
        return;
    };
    let owner = look.i18n.tr(get_owner_name(*owner));
    let key = format_key(key, OsHint::current());
    let text = look.i18n.tr("studio-key-taken-by");
    let response = ui.colored_label(look.theme.palette().error, format!("{key} – {text} {owner}"));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "s-stu-21-refused");
}

/// Draws the dialog over the editor.
pub fn render_keys(
    ui: &mut Ui,
    look: &Look<'_>,
    shortcuts: &EditorShortcuts,
    state: &mut KeysState,
) -> Vec<StudioCmd> {
    let taken = take_key(ui, shortcuts, state);
    let title = look.i18n.tr("studio-shortcuts");
    let close = look.i18n.tr("studio-keys-close");
    let spec = OverlayCardSpec {
        id: "s-stu-21",
        title: &title,
        width: WIDTH,
        icon: Icon::Keyboard,
        tone: TileTone::Accent,
        subtitle: None,
        head: true,
        close_id: Some("s-stu-21-close"),
        close_label: &close,
        dismissable: true,
        role: accesskit::Role::Dialog,
        child_focus: false,
    };
    let reset = look.i18n.tr("studio-keys-reset");
    let buttons = [ConfirmButton {
        id: "s-stu-21-reset",
        label: &reset,
        variant: ButtonVariant::Default,
        icon: None,
    }];
    let shown = overlay_card(
        ui.ctx(),
        look.theme,
        &spec,
        |ui, _| {
            ui.spacing_mut().item_spacing.y = SPACE_4;
            // The ones the user can change
            for action in EDITOR_ACTIONS {
                render_action(ui, look, shortcuts, action, state);
            }
            render_refusal(ui, look, state);
            ui.add_space(SPACE_12);
            render_fixed(ui, look);
        },
        |ui, opened| footer_buttons(ui, look.theme, &buttons, None, opened),
    );
    let mut out: Vec<StudioCmd> = taken.into_iter().collect();
    // All first keys again
    if shown.foot.is_some() {
        out.push(StudioCmd::new("studio.reset_keys", json!({})));
    }
    let closed = shown.close || shown.cancelled;
    // The dialog goes
    if closed {
        out.push(StudioCmd::new("studio.keys_dialog", json!({ "open": false })));
    }
    // Neither the first keys nor the next opening have an old message
    if closed || shown.foot.is_some() {
        *state = KeysState::default();
    }
    out
}
