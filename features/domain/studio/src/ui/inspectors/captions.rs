//! The Captions inspector (S-STU-16) besides its table: the style and the font.

use super::speech::render_speech;
use super::{InspectorState, render_names, set_look};
use crate::StudioState;
use crate::controls::get_patch;
use crate::ui::{Look, StudioCmd};
use egui::Ui;
use serde_json::{Value, json};
use sx_studio_model::{CaptionStyle, Editor};
use sx_ui_kit::widgets::{TextFieldSpec, TextKind, field, text_field};

/// The styles with the keys of their names, the two of new recordings first.
const STYLES: [(CaptionStyle, &str); 8] = [
    (CaptionStyle::Reveal, "studio-caption-reveal"),
    (CaptionStyle::Serif, "studio-caption-serif"),
    (CaptionStyle::Classic, "studio-caption-classic"),
    (CaptionStyle::Tiktok, "studio-caption-bold"),
    (CaptionStyle::Karaoke, "studio-caption-karaoke"),
    (CaptionStyle::Minimal, "studio-caption-minimal"),
    (CaptionStyle::Neon, "studio-caption-neon"),
    (CaptionStyle::Paper, "studio-caption-paper"),
];

/// Everything above the table of the captions.
pub(super) fn render_captions(
    ui: &mut Ui,
    look: &Look<'_>,
    (state, editor): (&StudioState, &Editor),
    inspector: &mut InspectorState,
    out: &mut Vec<StudioCmd>,
) {
    render_speech(ui, look, (&state.speech, editor), inspector.advanced, out);
    render_look(ui, look, editor, inspector, out);
}

/// The style; a new one brings its colours, box and animation.
fn render_look(
    ui: &mut Ui,
    look: &Look<'_>,
    editor: &Editor,
    inspector: &mut InspectorState,
    out: &mut Vec<StudioCmd>,
) {
    let names = STYLES.map(|(_, key)| look.i18n.tr(key));
    let now = STYLES
        .iter()
        .position(|(style, _)| *style == editor.caption_settings.style);
    let label = look.i18n.tr("studio-caption-style");
    let picked = render_names(ui, look, "s-stu-16-style", &label, &names, now);
    // A new style brings several values at once
    let style = picked.and_then(|index| STYLES.get(index));
    out.extend(style.map(|(style, _)| {
        let values = Value::Object(style.settings());
        set_look(get_patch("autoCaptionSettings", values), false)
    }));
    render_font(ui, look, &editor.caption_settings.font_family, inspector, out);
}

/// The name of an installed font; an empty one is the font of the system.
fn render_font(
    ui: &mut Ui,
    look: &Look<'_>,
    stored: &str,
    inspector: &mut InspectorState,
    out: &mut Vec<StudioCmd>,
) {
    let id = "s-stu-16-font";
    let mut name = inspector.text_of(id, stored);
    let label = look.i18n.tr("studio-caption-font");
    let hint = look.i18n.tr("studio-caption-font-hint");
    let response = field(ui, look.theme, &label, None, |ui| {
        let spec = TextFieldSpec {
            id,
            label: &label,
            hint: &hint,
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: ui.available_width(),
        };
        text_field(ui, look.theme, &spec, &mut name)
    });
    // Writing on is the same step
    let joined = inspector.keep_text(id, &response, &name);
    let values = get_patch("autoCaptionSettings/fontFamily", json!(name));
    out.extend(response.changed().then(|| set_look(values, joined)));
}
