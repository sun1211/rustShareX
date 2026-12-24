//! The Settings inspector besides its table: how zooms and cursor move together, the saved looks, and the keys. Also the webcam's file.

use super::{InspectorState, edit, render_action};
use crate::StudioState;
use crate::edit::EditOp;
use crate::ui::{Look, StudioCmd};
use egui::{RichText, Ui};
use serde_json::json;
use sx_studio_model::{Editor, MotionPreset};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::SPACE_4;
use sx_ui_kit::widgets::{
    ButtonVariant, IconButtonSpec, SegmentSpec, TextFieldSpec, TextKind, field, icon_button,
    segmented_choice, text_field,
};

/// The motion presets with their ids and names.
const MOTIONS: [(MotionPreset, &str, &str); 2] = [
    (MotionPreset::Focused, "s-stu-17-focused", "studio-motion-focused"),
    (
        MotionPreset::Cinematic,
        "s-stu-17-cinematic",
        "studio-motion-cinematic",
    ),
];

/// Both motion presets; none is chosen while the values are the user's own.
fn render_motion(ui: &mut Ui, look: &Look<'_>, editor: &Editor, out: &mut Vec<StudioCmd>) {
    let names = MOTIONS.map(|(.., key)| look.i18n.tr(key));
    let specs: Vec<SegmentSpec<'_>> = MOTIONS
        .iter()
        .zip(&names)
        .map(|((_, id, _), name)| SegmentSpec {
            id,
            label: name,
            icon: None,
            enabled: true,
        })
        .collect();
    // Values of the user's own match no preset
    let now = editor.motion_preset();
    let mut chosen = MOTIONS
        .iter()
        .position(|(preset, ..)| Some(*preset) == now)
        .unwrap_or(MOTIONS.len());
    let label = look.i18n.tr("studio-motion");
    let changed = field(ui, look.theme, &label, None, |ui| {
        segmented_choice(ui, look.theme, "s-stu-17-motion", &label, &specs, &mut chosen)
    });
    let preset = MOTIONS.get(chosen).filter(|_| changed);
    out.extend(preset.map(|(preset, ..)| edit(&EditOp::SetMotion { preset: *preset }, false)));
}

/// One saved look: its name applies it, the bin removes it.
fn render_look(ui: &mut Ui, look: &Look<'_>, (index, name): (usize, &str), out: &mut Vec<StudioCmd>) {
    ui.horizontal(|ui| {
        let remove = format!("s-stu-17-look-{index}-delete");
        let spec = IconButtonSpec {
            id: &remove,
            icon: Icon::Trash2,
            label: &look.i18n.tr("studio-style-delete"),
            shortcut: None,
            variant: ButtonVariant::Ghost,
            active: false,
            enabled: true,
        };
        // Only the saved look goes; projects that use it stay as they are
        if icon_button(ui, look.theme, &spec).clicked() {
            out.push(StudioCmd::new("studio.preset_delete", json!({ "name": name })));
        }
        let id = format!("s-stu-17-look-{index}");
        // The name is the user's own word
        if super::render_named(ui, look, &id, name) {
            out.push(StudioCmd::new("studio.preset_apply", json!({ "name": name })));
        }
    });
}

/// Saves the look under a name.
fn render_save(ui: &mut Ui, look: &Look<'_>, inspector: &mut InspectorState, out: &mut Vec<StudioCmd>) {
    let label = look.i18n.tr("studio-style-name");
    let hint = look.i18n.tr("studio-style-hint");
    field(ui, look.theme, &label, None, |ui| {
        let spec = TextFieldSpec {
            id: "s-stu-17-name",
            label: &label,
            hint: &hint,
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: ui.available_width(),
        };
        text_field(ui, look.theme, &spec, &mut inspector.look_name)
    });
    // An empty name is refused by the command, which says so
    if render_action(
        ui,
        look,
        "s-stu-17-save",
        "studio-style-save",
        Icon::Save,
        ButtonVariant::Default,
    ) {
        out.push(StudioCmd::new(
            "studio.preset_save",
            json!({ "name": inspector.look_name }),
        ));
    }
}

/// Everything above the table of the Settings.
pub(super) fn render_presets(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &StudioState,
    inspector: &mut InspectorState,
    out: &mut Vec<StudioCmd>,
) {
    // An open recording always has a project
    if let Some(project) = &state.project {
        render_motion(ui, look, &project.editor, out);
    }
    ui.label(RichText::new(look.i18n.tr("studio-styles")).strong());
    // The saved looks
    for entry in state.style_presets.names().enumerate() {
        render_look(ui, look, entry, out);
    }
    render_save(ui, look, inspector, out);
    ui.add_space(SPACE_4);
    ui.label(RichText::new(look.i18n.tr("studio-zoom-all")).strong());
}

/// The webcam's file.
pub(super) fn render_footage(ui: &mut Ui, look: &Look<'_>, editor: &Editor, out: &mut Vec<StudioCmd>) {
    let has_file = editor.webcam.source_path.is_some();
    // The button says what it will do
    let text = if has_file {
        "studio-webcam-replace"
    } else {
        "studio-webcam-add"
    };
    // The dialog answers later
    if render_action(
        ui,
        look,
        "s-stu-15-file",
        text,
        Icon::Video,
        ButtonVariant::Default,
    ) {
        out.push(StudioCmd::new("studio.choose_file", json!({ "for": "webcam" })));
    }
    // The same crop editor as for the recording
    if has_file
        && render_action(
            ui,
            look,
            "s-stu-15-crop",
            "studio-webcam-crop",
            Icon::Crop,
            ButtonVariant::Default,
        )
    {
        out.push(StudioCmd::new(
            "studio.crop",
            json!({ "open": true, "of": "webcam" }),
        ));
    }
}
