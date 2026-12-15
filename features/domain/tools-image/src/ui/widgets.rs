//! Shared drawing helpers of the image-tool windows. Every helper is one widget; what to show is decided in the models
//! (convention §8). Actions come back through `out` so a frame applies them after drawing.

use egui::{RichText, TextureHandle, Ui, Vec2};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, SelectOption, SelectSpec, TextAreaSpec, TextFieldSpec, TextKind, ToggleKind, button,
    select, text_area, text_field, toggle,
};

/// The theme and the translations a window is drawn with.
pub struct Look<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// A text node with a stable id that tests and the accessibility tree can read.
pub fn render_text(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let color = look.theme.palette().text;
    let label = ui.label(RichText::new(text).color(color));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// A failure line in the error colour.
pub fn render_error(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let label = ui.label(RichText::new(text).color(look.theme.palette().error));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// A push button that reports `action` when clicked.
pub fn render_button<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    action: A,
    enabled: bool,
) {
    let label = look.i18n.tr(key);
    // A click reports the action
    if button(ui, look.theme, id, &label, ButtonVariant::Default, false, enabled).clicked() {
        out.push(action);
    }
}

/// A button drawn with the accent fill (the primary or highlighted one).
pub fn render_primary<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    action: A,
    enabled: bool,
) {
    let label = look.i18n.tr(key);
    // A click reports the action
    if button(ui, look.theme, id, &label, ButtonVariant::Default, true, enabled).clicked() {
        out.push(action);
    }
}

/// A switch row that reports the new value through `make`.
pub fn render_switch<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    value: bool,
    make: impl Fn(bool) -> A,
) {
    let label = look.i18n.tr(key);
    let mut on = value;
    // A flip reports the new value
    if toggle(ui, look.theme, id, &label, &mut on, ToggleKind::Switch, true).changed() {
        out.push(make(on));
    }
}

/// What a select box shows.
pub struct Choice<'a> {
    /// Stable id.
    pub id: &'a str,
    /// Accessible name.
    pub label: &'a str,
    /// The entries.
    pub options: &'a [String],
    /// The chosen entry.
    pub selected: Option<usize>,
    /// Shown while nothing is chosen.
    pub placeholder: &'a str,
    /// Whether it can be changed.
    pub enabled: bool,
    /// Outer width.
    pub width: f32,
}

/// A select box that reports the chosen index through `make`.
pub fn render_select<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    choice: &Choice<'_>,
    make: impl Fn(usize) -> A,
) {
    let options: Vec<SelectOption<'_>> = choice
        .options
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: choice.id,
        label: choice.label,
        options: &options,
        placeholder: choice.placeholder,
        enabled: choice.enabled,
        width: choice.width,
    };
    let mut selected = choice.selected;
    // A new choice is reported by its index
    if select(ui, look.theme, &spec, &mut selected).changed() {
        out.extend(selected.map(make));
    }
}

/// What a text field shows.
pub struct Field<'a> {
    /// Stable id.
    pub id: &'a str,
    /// Accessible name.
    pub label: &'a str,
    /// Placeholder.
    pub hint: &'a str,
    /// Single line or password.
    pub kind: TextKind,
    /// Whether it can be edited.
    pub enabled: bool,
    /// Outer width.
    pub width: f32,
}

/// A text field that reports the edited text through `make`.
pub fn render_field<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    field: &Field<'_>,
    value: &str,
    make: impl Fn(String) -> A,
) {
    let spec = TextFieldSpec {
        id: field.id,
        label: field.label,
        hint: field.hint,
        kind: field.kind,
        invalid: false,
        enabled: field.enabled,
        width: field.width,
    };
    let mut text = value.to_owned();
    // An edit is reported with the new text
    if text_field(ui, look.theme, &spec, &mut text).changed() {
        out.push(make(text));
    }
}

/// A multi-line text box over `text`.
pub fn render_area(
    ui: &mut Ui,
    look: &Look<'_>,
    field: &Field<'_>,
    rows: usize,
    read_only: bool,
    text: &mut String,
) {
    let spec = TextAreaSpec {
        id: field.id,
        label: field.label,
        hint: field.hint,
        rows,
        read_only,
        mono: false,
        enabled: field.enabled,
        width: field.width,
    };
    text_area(ui, look.theme, &spec, text);
}

/// A picture preview (or an empty frame of the same size) with a stable id.
pub fn render_picture(ui: &mut Ui, id: &str, label: &str, texture: Option<&TextureHandle>, size: Vec2) {
    // A loaded texture is drawn; without one the space is reserved
    let response = match texture {
        Some(texture) => ui.add(
            egui::Image::new(texture)
                .max_size(size)
                .sense(egui::Sense::hover()),
        ),
        None => ui.allocate_response(size, egui::Sense::hover()),
    };
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_label(ui.ctx(), &response, label);
}

/// Uploads a picture as a texture; `None` when the bytes are not a picture.
pub fn upload(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let image = sx_codecs::decode_image(bytes, true).ok()?;
    let size = [image.width() as usize, image.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, image.data());
    Some(ctx.load_texture(name, color, egui::TextureOptions::LINEAR))
}

/// A check box that reports the new value through `make`.
pub fn render_check<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    value: bool,
    make: impl Fn(bool) -> A,
) {
    let label = look.i18n.tr(key);
    let mut on = value;
    // A flip reports the new value
    if toggle(ui, look.theme, id, &label, &mut on, ToggleKind::Checkbox, true).changed() {
        out.push(make(on));
    }
}

/// A number box with spinner buttons that reports the edited value through `make`.
pub fn render_number<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    range: (f64, f64, f64),
    value: f64,
    make: impl Fn(f64) -> A,
) {
    let label = look.i18n.tr(key);
    let spec = sx_ui_kit::widgets::NumberFieldSpec {
        id,
        label: &label,
        min: range.0,
        max: range.1,
        step: range.2,
        enabled: true,
        width: 110.0,
        suffix: None,
    };
    let mut edited = value;
    // An edit reports the new number
    if sx_ui_kit::widgets::number_field(ui, look.theme, &spec, &mut edited).changed() {
        out.push(make(edited));
    }
}

/// A slider that reports the moved value through `make`.
pub fn render_slider<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    range: (f64, f64),
    value: f64,
    make: impl Fn(f64) -> A,
) {
    let label = look.i18n.tr(key);
    let spec = sx_ui_kit::widgets::SliderSpec {
        id,
        label: &label,
        min: range.0,
        max: range.1,
        step: 1.0,
        suffix: "",
        show_value: true,
        enabled: true,
        width: 300.0,
    };
    let mut moved = value;
    // A move reports the new value
    if sx_ui_kit::widgets::slider(ui, look.theme, &spec, &mut moved).changed() {
        out.push(make(moved));
    }
}

/// A radio group whose option ids are `<id>-<name>`; reports the picked index through `make`.
pub fn render_radio<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    options: &[(String, String)],
    value: usize,
    make: impl Fn(usize) -> A,
) {
    let label = look.i18n.tr(key);
    let list: Vec<sx_ui_kit::widgets::RadioOption<'_>> = options
        .iter()
        .map(|(oid, text)| sx_ui_kit::widgets::RadioOption {
            id: oid,
            label: text,
            enabled: true,
        })
        .collect();
    let mut selected = value;
    // A pick reports the new index
    if sx_ui_kit::widgets::radio_group(ui, look.theme, id, &label, &list, &mut selected) {
        out.push(make(selected));
    }
}
