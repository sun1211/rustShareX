//! Drawing of the background remover window (S-TOOL-09). Every branch is one `render_*` call (convention §8).

use super::remover_model::{DEVICES, RemoverAction, RemoverView};
use super::widgets::{Choice, Look, render_button, render_error, render_primary, render_select, render_text};
use egui::{Color32, Rect, TextureHandle, Ui, Vec2, pos2};
use sx_ui_kit::a11y;
use sx_ui_kit::widgets::{SliderSpec, slider};

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a RemoverView,
    /// The source picture.
    pub source: Option<&'a TextureHandle>,
    /// The result picture.
    pub result: Option<&'a TextureHandle>,
}

/// The chosen path (read only text).
fn render_path(ui: &mut Ui, draw: &Draw<'_>) {
    render_text(ui, &draw.look, "s-bgr-path", &draw.view.path);
}

/// The model picker.
fn render_model(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    let label = draw.look.i18n.tr("bgr-model");
    let choice = Choice {
        id: "s-bgr-model",
        label: &label,
        options: &draw.view.models,
        selected: draw.view.model,
        placeholder: "",
        enabled: draw.view.models_enabled,
        width: 260.0,
    };
    render_select(ui, &draw.look, out, &choice, RemoverAction::Model);
}

/// The device picker.
fn render_device(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    let label = draw.look.i18n.tr("bgr-device");
    let names: Vec<String> = DEVICES.iter().map(|d| (*d).to_owned()).collect();
    let choice = Choice {
        id: "s-bgr-device",
        label: &label,
        options: &names,
        selected: Some(draw.view.device),
        placeholder: "",
        enabled: !draw.view.busy,
        width: 120.0,
    };
    render_select(ui, &draw.look, out, &choice, RemoverAction::Device);
}

/// The guide button, highlighted while no model exists.
fn render_guide(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    let guide = ("s-bgr-guide", "bgr-guide");
    render_primary(ui, &draw.look, out, guide, RemoverAction::Guide, true);
}

/// The guide button as a plain one.
fn render_guide_plain(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    let guide = ("s-bgr-guide", "bgr-guide");
    render_button(ui, &draw.look, out, guide, RemoverAction::Guide, true);
}

/// The top row: picture, models and device.
fn render_top(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    let browse = ("s-bgr-browse", "bgr-browse");
    render_button(
        ui,
        &draw.look,
        out,
        browse,
        RemoverAction::Browse,
        !draw.view.busy,
    );
    render_model(ui, draw, out);
    let refresh = ("s-bgr-refresh", "bgr-refresh");
    render_button(
        ui,
        &draw.look,
        out,
        refresh,
        RemoverAction::Refresh,
        !draw.view.busy,
    );
    let folder = ("s-bgr-folder", "bgr-folder");
    render_button(
        ui,
        &draw.look,
        out,
        folder,
        RemoverAction::Folder,
        draw.view.can_open_folder,
    );
    // The guide is highlighted while no model is installed
    if draw.view.guide_highlighted {
        render_guide(ui, draw, out);
    } else {
        render_guide_plain(ui, draw, out);
    }
    render_device(ui, draw, out);
}

/// The placeholder of the empty preview.
fn render_placeholder(ui: &mut Ui, draw: &Draw<'_>) {
    render_text(
        ui,
        &draw.look,
        "s-bgr-placeholder",
        &draw.look.i18n.tr("bgr-placeholder"),
    );
}

/// The "no preview yet" state of a loaded picture.
fn render_slider_empty(ui: &mut Ui, draw: &Draw<'_>) {
    render_text(
        ui,
        &draw.look,
        "s-bgr-slider-empty",
        &draw.look.i18n.tr("bgr-slider-empty"),
    );
}

/// The source with the result revealed up to the slider position.
fn render_compare(ui: &mut Ui, draw: &Draw<'_>) {
    let size = Vec2::new(640.0, 360.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    a11y::annotate(ui.ctx(), &response, "s-bgr-compare");
    let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    // The source fills the frame
    if let Some(source) = draw.source {
        ui.painter().image(source.id(), rect, full, Color32::WHITE);
    }
    // The result covers the part left of the slider
    if let Some(result) = draw.result {
        render_result_layer(ui, result, rect, draw.view.slider);
    }
}

/// The result picture over the part of `rect` left of the slider position (percent).
fn render_result_layer(ui: &mut Ui, result: &TextureHandle, rect: Rect, slider: f64) {
    // The slider position as a share of the width
    let share = (slider / 100.0) as f32;
    let shown = Rect::from_min_max(rect.min, pos2(rect.min.x + rect.width() * share, rect.max.y));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(share, 1.0));
    ui.painter().image(result.id(), shown, uv, Color32::WHITE);
}

/// The slider that moves the comparison.
fn render_slider(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    let label = draw.look.i18n.tr("bgr-picture");
    let spec = SliderSpec {
        id: "s-bgr-slider",
        label: &label,
        min: 0.0,
        max: 100.0,
        step: 1.0,
        suffix: "%",
        show_value: false,
        enabled: true,
        width: 640.0,
    };
    let mut value = draw.view.slider;
    // A moved slider reports its value
    if slider(ui, draw.look.theme, &spec, &mut value).changed() {
        out.push(RemoverAction::Slider(value));
    }
}

/// The preview with a result.
fn render_result_preview(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    render_compare(ui, draw);
    render_slider(ui, draw, out);
}

/// The preview of a source without a result.
fn render_source_preview(ui: &mut Ui, draw: &Draw<'_>) {
    render_compare(ui, draw);
    render_slider_empty(ui, draw);
}

/// The preview area: placeholder, source only or the comparison.
fn render_preview(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    // No picture shows the placeholder, a result the comparison, otherwise the source alone
    if !draw.view.has_source {
        render_placeholder(ui, draw);
    } else if draw.view.has_result {
        render_result_preview(ui, draw, out);
    } else {
        render_source_preview(ui, draw);
    }
}

/// The notice line.
fn render_notice(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    // A failure is drawn in the error colour, anything else as text
    if draw.view.notice_is_error {
        render_error(ui, &draw.look, "s-bgr-notice", text);
    } else {
        render_text(ui, &draw.look, "s-bgr-notice", text);
    }
}

/// The action row.
fn render_actions(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    // Remove is the primary action; the two saves follow
    let remove = ("s-bgr-remove", "bgr-remove");
    render_primary(
        ui,
        &draw.look,
        out,
        remove,
        RemoverAction::Remove,
        draw.view.can_remove,
    );
    render_button(
        ui,
        &draw.look,
        out,
        ("s-bgr-save", "bgr-save"),
        RemoverAction::Save,
        draw.view.can_save,
    );
    let save_as = ("s-bgr-save-as", "bgr-save-as");
    render_button(
        ui,
        &draw.look,
        out,
        save_as,
        RemoverAction::SaveAs,
        draw.view.can_save,
    );
}

/// The whole window; returns what the user asked for.
pub fn show_remover(ui: &mut Ui, draw: &Draw<'_>) -> Vec<RemoverAction> {
    let mut out = Vec::new();
    ui.horizontal_wrapped(|ui| render_top(ui, draw, &mut out));
    render_path(ui, draw);
    render_preview(ui, draw, &mut out);
    ui.horizontal(|ui| render_actions(ui, draw, &mut out));
    // The notice shows until it fades
    if let Some(text) = &draw.view.notice {
        render_notice(ui, draw, text);
    }
    out
}
