//! The Scene inspector besides its table: the shape of the canvas, the crop and the background.

use super::{InspectorState, render_action, render_names, set_look};
use crate::controls::{RATIOS, get_patch, is_ratio};
use crate::ui::{Look, StudioCmd};
use egui::{Color32, Ui};
use serde_json::json;
use sx_studio_model::Editor;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::logic::{format_hex_color, parse_hex_color};
use sx_ui_kit::widgets::{
    ButtonVariant, ColorInputSpec, Swatch, TextFieldSpec, TextKind, color_input, field, swatch_grid,
    text_field,
};

/// The offered backgrounds, own colours: the first colour, and the second one of a gradient.
const BACKGROUNDS: [(&str, Option<&str>); 12] = [
    ("#1E3A8A", Some("#9333EA")),
    ("#0F766E", Some("#67E8F9")),
    ("#7C2D12", Some("#FBBF24")),
    ("#BE123C", Some("#FDA4AF")),
    ("#14532D", Some("#86EFAC")),
    ("#4338CA", Some("#C7D2FE")),
    ("#374151", Some("#D1D5DB")),
    ("#581C87", Some("#F9A8D4")),
    ("#111827", None),
    ("#FFFFFF", None),
    ("#64748B", None),
    ("#2563EB", None),
];

/// How a background is stored.
fn get_wallpaper(first: &str, second: Option<&str>) -> String {
    second.map_or_else(
        || first.to_owned(),
        |second| format!("linear-gradient(135deg, {first}, {second})"),
    )
}

/// The colours of a stored background; a picture has none.
fn get_colors(wallpaper: &str) -> Vec<Color32> {
    wallpaper
        .split(['(', ',', ')', ' '])
        .filter(|part| part.starts_with('#'))
        .filter_map(parse_hex_color)
        .collect()
}

/// The shape of the canvas from the list, or a typed one.
fn render_ratio(
    ui: &mut Ui,
    look: &Look<'_>,
    editor: &Editor,
    inspector: &mut InspectorState,
) -> Option<String> {
    let now = &editor.frame.aspect_ratio;
    let mut names: Vec<String> = RATIOS.iter().map(|ratio| (*ratio).to_owned()).collect();
    // The recording's own shape has a name
    if let Some(first) = names.first_mut() {
        *first = look.i18n.tr("studio-ratio-native");
    }
    let place = RATIOS.iter().position(|ratio| ratio == now);
    let label = look.i18n.tr("studio-ratio");
    let picked = render_names(ui, look, "s-stu-13-ratio", &label, &names, place);
    let id = "s-stu-13-ratio-own";
    let own = look.i18n.tr("studio-ratio-own");
    // Only a shape that is not in the list is shown as text
    let shown = if place.is_some() { "" } else { now.as_str() };
    let mut text = inspector.text_of(id, shown);
    let response = field(ui, look.theme, &own, None, |ui| {
        let spec = TextFieldSpec {
            id,
            label: &own,
            hint: "21:9",
            kind: TextKind::Single,
            invalid: !text.is_empty() && !is_ratio(&text),
            enabled: true,
            width: ui.available_width(),
        };
        text_field(ui, look.theme, &spec, &mut text)
    });
    inspector.keep_text(id, &response, &text);
    let typed = response.changed() && is_ratio(&text);
    let listed = picked.and_then(|index| RATIOS.get(index));
    listed
        .map(|ratio| (*ratio).to_owned())
        .or_else(|| typed.then_some(text))
}

/// The offered backgrounds, the two colours of the own one, and a picture.
fn render_background(
    ui: &mut Ui,
    look: &Look<'_>,
    wallpaper: &str,
    out: &mut Vec<StudioCmd>,
) -> Option<String> {
    let stored: Vec<String> = BACKGROUNDS
        .iter()
        .map(|(first, second)| get_wallpaper(first, *second))
        .collect();
    let ids: Vec<String> = (0..BACKGROUNDS.len())
        .map(|index| format!("s-stu-13-background-{index}"))
        .collect();
    let swatches: Vec<Swatch<'_>> = BACKGROUNDS
        .iter()
        .zip(ids.iter().zip(&stored))
        .map(|((first, _), (id, value))| Swatch {
            id,
            label: value,
            color: parse_hex_color(first).unwrap_or_default(),
            selected: value == wallpaper,
        })
        .collect();
    let label = look.i18n.tr("studio-background");
    let picked = field(ui, look.theme, &label, None, |ui| {
        swatch_grid(ui, look.theme, &swatches, 6)
    });
    // A picture has no colours to change
    let colors = get_colors(wallpaper);
    let own = render_own_colors(ui, look, &colors);
    // The dialog answers later
    if render_action(
        ui,
        look,
        "s-stu-13-picture",
        "studio-background-picture",
        Icon::Image,
        ButtonVariant::Default,
    ) {
        out.push(StudioCmd::new(
            "studio.choose_file",
            json!({ "for": "background" }),
        ));
    }
    picked.and_then(|index| stored.get(index).cloned()).or(own)
}

/// The key of the name of a colour: the only or first one, and the end of a gradient.
fn get_color_key(index: usize) -> &'static str {
    // One of two
    if index == 0 {
        "studio-color"
    } else {
        "studio-color-end"
    }
}

/// The colours of the background, one or two.
fn render_own_colors(ui: &mut Ui, look: &Look<'_>, colors: &[Color32]) -> Option<String> {
    let mut new = colors.to_vec();
    let mut changed = false;
    // The start and the end of the gradient
    for (index, color) in new.iter_mut().enumerate().take(2) {
        let id = format!("s-stu-13-color-{index}");
        let label = look.i18n.tr(get_color_key(index));
        let spec = ColorInputSpec {
            id: &id,
            label: &label,
            enabled: true,
        };
        changed |= field(ui, look.theme, &label, None, |ui| {
            color_input(ui, look.theme, &spec, color).changed()
        });
    }
    // One colour, or a gradient of two
    let first = new.first().map(|color| format_hex_color(*color))?;
    let second = new.get(1).map(|color| format_hex_color(*color));
    changed.then(|| get_wallpaper(&first, second.as_deref()))
}

/// Everything above the table of the Scene.
pub(super) fn render_canvas(
    ui: &mut Ui,
    look: &Look<'_>,
    editor: &Editor,
    inspector: &mut InspectorState,
    out: &mut Vec<StudioCmd>,
) {
    // The only place where the crop is changed is its editor
    if render_action(
        ui,
        look,
        "s-stu-13-crop",
        "studio-crop",
        Icon::Crop,
        ButtonVariant::Default,
    ) {
        out.push(StudioCmd::new("studio.crop", json!({ "open": true })));
    }
    let ratio = render_ratio(ui, look, editor, inspector);
    out.extend(ratio.map(|ratio| set_look(get_patch("aspectRatio", json!(ratio)), false)));
    let wallpaper = render_background(ui, look, &editor.frame.wallpaper, out);
    out.extend(wallpaper.map(|value| set_look(get_patch("wallpaper", json!(value)), super::is_dragging(ui))));
}
