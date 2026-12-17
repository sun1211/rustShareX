//! Drawing of the background remover window (S-TOOL-09). Every branch is one `render_*` call (convention §8).

use super::remover_model::{DEVICES, RemoverAction, RemoverView};
use super::widgets::{Choice, Look, Push, render_push, render_select};
use egui::{
    Align, Align2, Color32, Frame, Layout, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui,
    UiBuilder, Vec2, pos2, vec2,
};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::shadow::{Elevation, get_frame_shadow, get_shadow_token};
use sx_ui_kit::theme::generated::{H_MD, H_SM, ICON_MD, RADIUS_MD, RADIUS_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, IconButtonSpec, Pane, SliderSpec, ToolPart, ToolSpec, button_ex,
    capsule_separator, icon_button_sized, slider, tool_frame, value_box,
};

/// The one column under the toolbar (`.p16 g12`).
const MAIN: Pane = Pane {
    width: 0.0,
    pad: 16,
    gap: 12.0,
};
/// The widths of the path box (`.w-xl`), the model list (`.w-md`) and the device list (`.w-sm`).
const PATH_WIDTH: f32 = 360.0;
const MODEL_WIDTH: f32 = 170.0;
const DEVICE_WIDTH: f32 = 110.0;
/// The gap between the two save buttons (`.h.g8`).
const SAVE_GAP: f32 = 8.0;
/// The height the comparison slider takes under the picture.
const SLIDER_ROOM: f32 = 40.0;
/// The widest the comparison slider is.
const SLIDER_WIDTH: f32 = 640.0;
/// How far above the bottom edge the notice floats (`.tool-toast { bottom: 70px }`).
const TOAST_LIFT: f32 = 70.0;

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

/// The chosen path in its read-only box.
fn render_path(ui: &mut Ui, draw: &Draw<'_>) {
    let path = &draw.view.path;
    // The box is named by its path; an empty box is named "Picture"
    let name = match path.is_empty() {
        true => draw.look.i18n.tr("bgr-picture"),
        false => path.clone(),
    };
    value_box(ui, draw.look.theme, ("s-bgr-path", &name), path, PATH_WIDTH);
}

/// A word of the toolbar before its list (`.lbl`).
fn render_bar_label(ui: &mut Ui, draw: &Draw<'_>, key: &str) {
    let ink = draw.look.theme.palette().text;
    let words = RichText::new(draw.look.i18n.tr(key))
        .font(sx_ui_kit::fonts::font(13.0, 500))
        .color(ink);
    ui.label(words);
}

/// A button of the toolbar; a click reports `action`.
fn render_bar_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<RemoverAction>,
    (id, key, icon): (&str, &str, Option<Icon>),
    (variant, enabled): (ButtonVariant, bool),
    action: RemoverAction,
) {
    let label = draw.look.i18n.tr(key);
    let spec = ButtonSpec {
        id,
        label: &label,
        icon,
        hint: None,
        variant,
        active: false,
        enabled,
        height: H_SM,
    };
    // Only a click reports
    if button_ex(ui, draw.look.theme, &spec).clicked() {
        out.push(action);
    }
}

/// A bordered icon button of the toolbar; a click reports `action`.
fn render_bar_icon(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<RemoverAction>,
    (id, key, icon): (&str, &str, Icon),
    enabled: bool,
    action: RemoverAction,
) {
    let label = draw.look.i18n.tr(key);
    let spec = IconButtonSpec {
        id,
        icon,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
    };
    // Only a click reports
    if icon_button_sized(ui, draw.look.theme, &spec, H_SM).clicked() {
        out.push(action);
    }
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
        width: MODEL_WIDTH,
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
        width: DEVICE_WIDTH,
    };
    render_select(ui, &draw.look, out, &choice, RemoverAction::Device);
}

/// The look of the guide button: without a border while no model is installed, as the old `picker` variant draws it.
fn get_guide_variant(highlighted: bool) -> ButtonVariant {
    // The old window asks for attention by dropping the border
    match highlighted {
        true => ButtonVariant::Ghost,
        false => ButtonVariant::Default,
    }
}

/// The toolbar: the picture, the models, the guide and the device.
fn render_bar(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    // Left to right as the old bar: path and Browse, then the models, the guide and the device
    render_path(ui, draw);
    // Nothing that changes the picture or the models works while a job runs
    let idle = !draw.view.busy;
    let browse = ("s-bgr-browse", "bgr-browse", None);
    let plain = (ButtonVariant::Default, idle);
    render_bar_button(ui, draw, out, browse, plain, RemoverAction::Browse);
    capsule_separator(ui, draw.look.theme, "s-bgr-split", H_MD);
    render_bar_label(ui, draw, "bgr-models");
    render_model(ui, draw, out);
    let refresh = ("s-bgr-refresh", "bgr-refresh", Icon::RefreshCw);
    render_bar_icon(ui, draw, out, refresh, idle, RemoverAction::Refresh);
    // The folder opens only when it exists
    let folder = ("s-bgr-folder", "bgr-folder", Icon::FolderOpen);
    let open = draw.view.can_open_folder;
    render_bar_icon(ui, draw, out, folder, open, RemoverAction::Folder);
    // The guide always works; its look says whether a model is missing
    let guide = ("s-bgr-guide", "bgr-guide", Some(Icon::ExternalLink));
    let look = (get_guide_variant(draw.view.guide_highlighted), true);
    render_bar_button(ui, draw, out, guide, look, RemoverAction::Guide);
    render_bar_label(ui, draw, "bgr-device");
    render_device(ui, draw, out);
}

/// Words in the middle of `area`, named `id`.
fn render_words(ui: &mut Ui, draw: &Draw<'_>, id: &str, key: &str, area: Rect) {
    // The words are in the secondary ink, in the middle of the box
    let text = draw.look.i18n.tr(key);
    let ink = draw.look.theme.palette().text_secondary;
    let label = ui.put(area, egui::Label::new(RichText::new(&text).color(ink)));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, &text);
}

/// The largest rectangle of the picture's shape in the middle of `area`, never larger than the picture (`object-fit: contain`).
fn get_picture_place(picture: Vec2, area: Rect) -> Rect {
    let share = (area.width() / picture.x).min(area.height() / picture.y).min(1.0);
    Rect::from_center_size(area.center(), picture * share)
}

/// The source with the result revealed up to the slider position, inside `area`.
fn render_compare(ui: &mut Ui, draw: &Draw<'_>, area: Rect) {
    let response = ui.interact(area, ui.scope_id().with("s-bgr-compare"), Sense::hover());
    a11y::annotate(ui.ctx(), &response, "s-bgr-compare");
    // The source fills its own place; the result covers the part left of the slider
    if let Some(source) = draw.source {
        render_source(ui, draw, source, area);
    }
}

/// The source picture in its place inside `area`, with the result over its left part.
fn render_source(ui: &mut Ui, draw: &Draw<'_>, source: &TextureHandle, area: Rect) {
    let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    // The picture keeps its shape and is never enlarged
    let place = get_picture_place(source.size_vec2(), area);
    ui.painter().image(source.id(), place, full, Color32::WHITE);
    render_result_layer(ui, draw, place);
}

/// The result picture over the part of `place` left of the slider position (percent).
fn render_result_layer(ui: &mut Ui, draw: &Draw<'_>, place: Rect) {
    // No result yet: nothing covers the source
    let Some(result) = draw.result else {
        return;
    };
    // The slider position as a share of the width
    let share = (draw.view.slider / 100.0) as f32;
    let shown = Rect::from_min_max(place.min, pos2(place.min.x + place.width() * share, place.max.y));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(share, 1.0));
    ui.painter().image(result.id(), shown, uv, Color32::WHITE);
}

/// The slider that moves the comparison.
fn render_slider(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>, area: Rect) {
    let label = draw.look.i18n.tr("bgr-picture");
    let width = area.width().min(SLIDER_WIDTH);
    let spec = SliderSpec {
        id: "s-bgr-slider",
        label: &label,
        min: 0.0,
        max: 100.0,
        step: 1.0,
        suffix: "%",
        show_value: false,
        enabled: true,
        width,
    };
    let mut value = draw.view.slider;
    let row = Rect::from_center_size(area.center(), vec2(width, H_SM));
    let mut inside = ui.new_child(UiBuilder::new().max_rect(row));
    // A moved slider reports its value
    if slider(&mut inside, draw.look.theme, &spec, &mut value).changed() {
        out.push(RemoverAction::Slider(value));
    }
}

/// The preview of a picture: the picture over its slider, or over the words that there is no preview yet.
fn render_loaded(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>, area: Rect) {
    let split = area.max.y - SLIDER_ROOM;
    let picture = Rect::from_min_max(area.min, pos2(area.max.x, split));
    let under = Rect::from_min_max(pos2(area.min.x, split), area.max);
    render_compare(ui, draw, picture);
    // A result has the slider; a picture alone says that there is no preview
    match draw.view.has_result {
        true => render_slider(ui, draw, out, under),
        false => render_words(ui, draw, "s-bgr-slider-empty", "bgr-slider-empty", under),
    }
}

/// The preview box: inset fill and a 1 px border (`.preview.noimg`), as high as `height`.
fn render_preview(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>, height: f32) {
    let p = draw.look.theme.palette();
    let size = vec2(ui.available_width(), height.max(SLIDER_ROOM * 2.0));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let line = Stroke::new(1.0, p.border);
    ui.painter()
        .rect(rect, RADIUS_SM, p.bg_inset, line, StrokeKind::Inside);
    let area = rect.shrink(1.0);
    // Without a picture only the words that say what to do
    match draw.view.has_source {
        true => render_loaded(ui, draw, out, area),
        false => render_words(ui, draw, "s-bgr-placeholder", "bgr-placeholder", area),
    }
}

/// Remove at the left, the two saves at the right.
fn render_actions(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    // Remove is the one accent button
    let remove = Push {
        icon: Some(Icon::WandSparkles),
        primary: true,
        enabled: draw.view.can_remove,
        small: false,
        width: 0.0,
    };
    let remove_id = ("s-bgr-remove", "bgr-remove");
    render_push(ui, &draw.look, out, remove_id, remove, RemoverAction::Remove);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        render_saves(ui, draw, out);
    });
}

/// Save and Save as, laid out from the right edge.
fn render_saves(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    // The saves are plain buttons, 8 px apart, that work once a result exists
    ui.spacing_mut().item_spacing.x = SAVE_GAP;
    let plain = |icon| Push {
        icon: Some(icon),
        primary: false,
        enabled: draw.view.can_save,
        small: false,
        width: 0.0,
    };
    let save_as = ("s-bgr-save-as", "bgr-save-as");
    let last = plain(Icon::SaveAll);
    render_push(ui, &draw.look, out, save_as, last, RemoverAction::SaveAs);
    let save = ("s-bgr-save", "bgr-save");
    let first = plain(Icon::Save);
    render_push(ui, &draw.look, out, save, first, RemoverAction::Save);
}

/// The glyph of a notice and its colour.
fn get_notice_mark(draw: &Draw<'_>) -> (Icon, Color32) {
    let p = draw.look.theme.palette();
    // A failure is marked as one
    match draw.view.notice_is_error {
        true => (Icon::CircleX, p.error),
        false => (Icon::CircleCheck, p.success),
    }
}

/// The notice card that floats over the bottom of the window (`.inline-toast`).
fn render_toast(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    // An elevated card with the strong border and the medium shadow
    let p = draw.look.theme.palette();
    let shadow = get_frame_shadow(get_shadow_token(draw.look.theme, Elevation::Md));
    let card = Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0, p.border_strong))
        .corner_radius(RADIUS_MD)
        .shadow(shadow)
        .inner_margin(egui::Margin::symmetric(14, 10));
    egui::Area::new(ui.scope_id().with("s-bgr-toast"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_BOTTOM, vec2(0.0, -TOAST_LIFT))
        .show(ui.ctx(), |ui| {
            card.show(ui, |ui| render_notice(ui, draw, text));
        });
}

/// The glyph and the words of a notice.
fn render_notice(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    let (icon, tint) = get_notice_mark(draw);
    // Glyph, then words, 12 px apart
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.add(icon.image(ICON_MD).tint(tint));
        let ink = draw.look.theme.palette().text;
        let words = RichText::new(text)
            .font(sx_ui_kit::fonts::font(13.0, 500))
            .color(ink);
        let label = ui.label(words);
        a11y::annotate(ui.ctx(), &label, "s-bgr-notice");
        a11y::set_label(ui.ctx(), &label, text);
    });
}

/// The preview over the action row.
fn render_main(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>) {
    let height = ui.available_height() - ui.spacing().item_spacing.y - H_MD;
    render_preview(ui, draw, out, height);
    ui.horizontal(|ui| render_actions(ui, draw, out));
    // The notice shows until it fades
    if let Some(text) = &draw.view.notice {
        render_toast(ui, draw, text);
    }
}

/// The window has a toolbar and a middle; the other parts are unused.
fn render_part(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<RemoverAction>, part: ToolPart) {
    // One area per part
    match part {
        ToolPart::Toolbar => {
            ui.horizontal_wrapped(|ui| render_bar(ui, draw, out));
        }
        ToolPart::Centre => render_main(ui, draw, out),
        ToolPart::Left | ToolPart::Right | ToolPart::Footer => {}
    }
}

/// The whole window; returns what the user asked for.
pub fn show_remover(ui: &mut Ui, draw: &Draw<'_>) -> Vec<RemoverAction> {
    let mut out = Vec::new();
    // A toolbar over one column
    let spec = ToolSpec {
        id: "s-bgr",
        toolbar: Some(H_MD),
        left: None,
        right: None,
        footer: false,
        main: MAIN,
    };
    tool_frame(ui, draw.look.theme, &spec, |ui, part| {
        render_part(ui, draw, &mut out, part);
    });
    out
}
