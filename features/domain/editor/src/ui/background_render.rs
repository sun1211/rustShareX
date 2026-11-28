//! Drawing of the Background panel (S-ED-01). Every branch is one `render_*` call (convention §8); the decisions are in
//! `background`.

use super::background::BackgroundView;
use super::bars::BarAction;
use super::bars_render::BarDraw;
use crate::background::{BackgroundControl, FillControls};
use egui::{Color32, Ui};
use sx_ui_kit::widgets::{
    ButtonVariant, SelectOption, SelectSpec, SliderSpec, Swatch, TextFieldSpec, TextKind, ToggleKind, button,
    select, separator, slider, swatch_row, text_field, toggle,
};

/// A translation with its English fallback.
fn text(draw: &BarDraw<'_>, key: &str, default: &str) -> String {
    draw.i18n.tr_or(key, default)
}

/// Reports a control.
fn push(out: &mut Vec<BarAction>, control: BackgroundControl) {
    out.push(BarAction::Background(control));
}

/// The left-hand panel with every control of the current type.
pub fn render_background(ui: &mut Ui, draw: &BarDraw<'_>, view: &BackgroundView, out: &mut Vec<BarAction>) {
    egui::Panel::left("editor-background")
        .default_size(280.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| render_controls(ui, draw, view, out));
        });
}

/// The sizes, the type and its fill, then the ratio.
fn render_controls(ui: &mut Ui, draw: &BarDraw<'_>, view: &BackgroundView, out: &mut Vec<BarAction>) {
    // Set up, act, then check the result
    ui.strong(text(draw, "editor-bg-title", "Background"));
    render_sizes(ui, draw, view, out);
    render_type(ui, draw, view, out);
    render_fill(ui, draw, view, out);
    separator(ui, draw.theme, "bg-divider", false);
    render_ratios(ui, draw, view, out);
}

/// Margin, padding, smart padding, corner and shadow.
fn render_sizes(ui: &mut Ui, draw: &BarDraw<'_>, view: &BackgroundView, out: &mut Vec<BarAction>) {
    // Set up, act, then check the result
    render_slider(
        ui,
        draw,
        ("bg-margin", "Margin"),
        (view.margin, 0.0, 400.0),
        out,
        BackgroundControl::Margin,
    );
    render_slider(
        ui,
        draw,
        ("bg-padding", "Padding"),
        (view.padding, 0.0, 400.0),
        out,
        BackgroundControl::Padding,
    );
    render_smart(ui, draw, view.smart_padding, out);
    render_slider(
        ui,
        draw,
        ("bg-roundedCorner", "Rounded corner"),
        (view.rounded_corner, 0.0, 200.0),
        out,
        BackgroundControl::RoundedCorner,
    );
    render_slider(
        ui,
        draw,
        ("bg-shadowRadius", "Shadow"),
        (view.shadow_radius, 0.0, 200.0),
        out,
        BackgroundControl::ShadowRadius,
    );
}

/// One slider; a moved value reports the control `make` builds.
fn render_slider(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    (id, label): (&str, &str),
    (value, min, max): (f64, f64, f64),
    out: &mut Vec<BarAction>,
    make: fn(f64) -> BackgroundControl,
) {
    let label = text(draw, &format!("editor-{id}"), label);
    ui.label(&label);
    let spec = SliderSpec {
        id,
        label: &label,
        min,
        max,
        step: 1.0,
        suffix: "px",
        show_value: true,
        enabled: true,
        width: 240.0,
    };
    let mut next = value;
    // A moved slider reports the new value
    if slider(ui, draw.theme, &spec, &mut next).changed() {
        push(out, make(next));
    }
}

/// The smart padding switch.
fn render_smart(ui: &mut Ui, draw: &BarDraw<'_>, on: bool, out: &mut Vec<BarAction>) {
    let label = text(draw, "editor-bg-smartPadding", "Smart padding");
    let mut next = on;
    let response = toggle(
        ui,
        draw.theme,
        "bg-smartPadding",
        &label,
        &mut next,
        ToggleKind::Switch,
        true,
    );
    // A flip reports the new state
    if response.changed() {
        push(out, BackgroundControl::SmartPadding(next));
    }
}

/// The type picker.
fn render_type(ui: &mut Ui, draw: &BarDraw<'_>, view: &BackgroundView, out: &mut Vec<BarAction>) {
    let label = text(draw, "editor-bg-type", "Type");
    let options: Vec<SelectOption<'_>> = view
        .types
        .iter()
        .map(|name| SelectOption {
            label: name,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: "bg-type",
        label: &label,
        options: &options,
        placeholder: &label,
        enabled: true,
        width: 240.0,
    };
    let mut selected = view.types.iter().position(|t| t.eq_ignore_ascii_case(&view.kind));
    // A picked type reports its name
    if select(ui, draw.theme, &spec, &mut selected).changed() {
        render_type_pick(&view.types, selected, out);
    }
}

/// Reports the picked type.
fn render_type_pick(types: &[&'static str], selected: Option<usize>, out: &mut Vec<BarAction>) {
    // Only a position inside the list is a type
    if let Some(name) = selected.and_then(|i| types.get(i)) {
        push(out, BackgroundControl::Type((*name).to_owned()));
    }
}

/// The controls of the chosen type.
fn render_fill(ui: &mut Ui, draw: &BarDraw<'_>, view: &BackgroundView, out: &mut Vec<BarAction>) {
    // One set of controls per type
    match view.fill {
        FillControls::Gradient => render_gradient(ui, draw, view, out),
        FillControls::Color => render_color(ui, draw, view, out),
        FillControls::Image => render_image(ui, draw, view, out),
        FillControls::None => {}
    }
}

/// A hex text box; an edit reports the control `make` builds.
fn render_hex(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    (id, label): (&str, &str),
    value: &str,
    out: &mut Vec<BarAction>,
    make: fn(String) -> BackgroundControl,
) {
    let label = text(draw, &format!("editor-{id}"), label);
    let spec = TextFieldSpec {
        id,
        label: &label,
        hint: &label,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 240.0,
    };
    let mut next = value.to_owned();
    // A typed colour reports itself
    if text_field(ui, draw.theme, &spec, &mut next).changed() {
        push(out, make(next));
    }
}

/// Two colours and the presets.
fn render_gradient(ui: &mut Ui, draw: &BarDraw<'_>, view: &BackgroundView, out: &mut Vec<BarAction>) {
    render_hex(
        ui,
        draw,
        ("bg-gradient", "Gradient color 1"),
        &view.gradient1,
        out,
        BackgroundControl::Gradient1,
    );
    render_hex(
        ui,
        draw,
        ("bg-gradient2", "Gradient color 2"),
        &view.gradient2,
        out,
        BackgroundControl::Gradient2,
    );
    let swatches: Vec<(String, Color32)> = view
        .presets
        .iter()
        .map(|p| {
            (
                format!("bg-preset-{}", p.index),
                Color32::from_rgb(p.rgb[0], p.rgb[1], p.rgb[2]),
            )
        })
        .collect();
    let cells: Vec<Swatch<'_>> = view
        .presets
        .iter()
        .zip(&swatches)
        .map(|(p, (id, color))| Swatch {
            id,
            label: p.name,
            color: *color,
            selected: false,
        })
        .collect();
    // A clicked swatch reports its preset
    if let Some(index) = swatch_row(ui, draw.theme, &cells) {
        push(out, BackgroundControl::Preset(index));
    }
}

/// One flat colour.
fn render_color(ui: &mut Ui, draw: &BarDraw<'_>, view: &BackgroundView, out: &mut Vec<BarAction>) {
    render_hex(
        ui,
        draw,
        ("bg-color", "Color"),
        &view.color,
        out,
        BackgroundControl::Color,
    );
}

/// The picture's path and Browse.
fn render_image(ui: &mut Ui, draw: &BarDraw<'_>, view: &BackgroundView, out: &mut Vec<BarAction>) {
    ui.label(egui::RichText::new(&view.image_path))
        .on_hover_text(&view.image_path);
    let label = text(draw, "editor-bg-browse", "Browse…");
    // Browse asks the host for a picture
    if button(
        ui,
        draw.theme,
        "bg-browse",
        &label,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
    {
        push(out, BackgroundControl::Browse);
    }
}

/// The output ratio buttons.
fn render_ratios(ui: &mut Ui, draw: &BarDraw<'_>, view: &BackgroundView, out: &mut Vec<BarAction>) {
    ui.label(text(draw, "editor-bg-ratio", "Output ratio"));
    ui.horizontal_wrapped(|ui| {
        // One button per ratio, the chosen one marked
        for ratio in &view.ratios {
            render_ratio(ui, draw, ratio, *ratio == view.ratio, out);
        }
    });
}

/// One ratio button.
fn render_ratio(ui: &mut Ui, draw: &BarDraw<'_>, ratio: &str, chosen: bool, out: &mut Vec<BarAction>) {
    let id = format!("bg-ratio-{ratio}");
    // A click picks the ratio; the chosen one looks active
    if button(ui, draw.theme, &id, ratio, ButtonVariant::Default, chosen, true).clicked() {
        push(out, BackgroundControl::Ratio(ratio.to_owned()));
    }
}
