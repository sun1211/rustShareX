//! The Scene inspector besides its table: the shape of the canvas, the crop and the background.

use super::{InspectorState, render_action, render_names, set_look};
use crate::controls::{RATIOS, get_patch, is_ratio};
use crate::ui::{Look, StudioCmd};
use egui::Ui;
use serde_json::json;
use sx_studio_model::{Editor, GRADIENT_COLORS, Gradient, Wallpaper};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::logic::{format_hex_color, parse_hex_color};
use sx_ui_kit::widgets::{
    ButtonVariant, ColorInputSpec, SliderSpec, Swatch, TextFieldSpec, TextKind, color_input, field,
    slider_row, swatch_grid, text_field,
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

/// The direction of a new gradient.
const DIAGONAL: f64 = 135.0;
/// The colour that is added to the others.
const NEXT_COLOR: &str = "#22D3EE";

/// How a background is stored.
fn get_wallpaper(first: &str, second: Option<&str>) -> String {
    let colors: Vec<String> = [Some(first), second]
        .into_iter()
        .flatten()
        .map(str::to_owned)
        .collect();
    get_text(DIAGONAL, colors)
}

/// The stored text of one colour, or of a gradient of several.
fn get_text(angle: f64, mut colors: Vec<String>) -> String {
    // A gradient needs two
    if colors.len() < 2 {
        return colors.pop().unwrap_or_default();
    }
    Wallpaper::Gradient(Gradient { angle, colors }).text()
}

/// The direction and the colours of a stored background; a file has none.
fn get_colors(wallpaper: &str) -> (f64, Vec<String>) {
    // One colour is a gradient that has not begun
    match Wallpaper::read(wallpaper) {
        Some(Wallpaper::Gradient(gradient)) => (gradient.angle, gradient.colors),
        Some(Wallpaper::Color(color)) => (DIAGONAL, vec![color]),
        _ => (DIAGONAL, Vec::new()),
    }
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
    // The swatch whose text is stored is the chosen one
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
    let own = render_own_colors(ui, look, wallpaper);
    render_sources(ui, look, out);
    picked.and_then(|index| stored.get(index).cloned()).or(own)
}

/// The buttons for a background from a file and from the desktop.
fn render_sources(ui: &mut Ui, look: &Look<'_>, out: &mut Vec<StudioCmd>) {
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
    // Its picture is read in the background
    if render_action(
        ui,
        look,
        "s-stu-13-desktop",
        "studio-background-desktop",
        Icon::Monitor,
        ButtonVariant::Default,
    ) {
        out.push(StudioCmd::new("studio.use_desktop_picture", json!(null)));
    }
}

/// The colours of the background and their direction. Answers the new background.
fn render_own_colors(ui: &mut Ui, look: &Look<'_>, wallpaper: &str) -> Option<String> {
    let (mut angle, mut colors) = get_colors(wallpaper);
    // A file has no colours to change
    if colors.is_empty() {
        return None;
    }
    let mut changed = false;
    // One field each
    for (index, text) in colors.iter_mut().enumerate() {
        changed |= render_own_color(ui, look, index, text);
    }
    changed |= colors.len() > 1 && render_angle(ui, look, &mut angle);
    changed |= render_count(ui, look, &mut colors);
    changed.then(|| get_text(angle, colors))
}

/// One colour of the background; answers whether it was changed.
fn render_own_color(ui: &mut Ui, look: &Look<'_>, index: usize, text: &mut String) -> bool {
    let id = format!("s-stu-13-color-{index}");
    let label = format!("{} {}", look.i18n.tr("studio-color"), index + 1);
    let mut color = parse_hex_color(text).unwrap_or_default();
    let spec = ColorInputSpec {
        id: &id,
        label: &label,
        enabled: true,
    };
    let changed = field(ui, look.theme, &label, None, |ui| {
        color_input(ui, look.theme, &spec, &mut color).changed()
    });
    // An untouched colour keeps its text
    if changed {
        *text = format_hex_color(color);
    }
    changed
}

/// The direction of the gradient; answers whether it was changed.
fn render_angle(ui: &mut Ui, look: &Look<'_>, angle: &mut f64) -> bool {
    let label = look.i18n.tr("studio-gradient-angle");
    field(ui, look.theme, &label, None, |ui| {
        let spec = SliderSpec {
            id: "s-stu-13-angle",
            label: &label,
            min: 0.0,
            max: 360.0,
            step: 1.0,
            suffix: "\u{b0}",
            show_value: true,
            enabled: true,
            width: ui.available_width(),
        };
        slider_row(ui, look.theme, &spec, angle).changed()
    })
}

/// The buttons that add a colour and take the last one away; answers whether one was used.
fn render_count(ui: &mut Ui, look: &Look<'_>, colors: &mut Vec<String>) -> bool {
    let count = colors.len();
    let button =
        |ui: &mut Ui, id, text, icon| render_action(ui, look, id, text, icon, ButtonVariant::Default);
    // From one colour on it is a gradient
    if count < GRADIENT_COLORS && button(ui, "s-stu-13-color-add", "studio-color-add", Icon::Plus) {
        colors.push(NEXT_COLOR.to_owned());
    }
    // The last one stays
    if count > 1 && button(ui, "s-stu-13-color-remove", "studio-color-remove", Icon::Minus) {
        colors.pop();
    }
    colors.len() != count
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
