//! Drawing helpers of the print windows. Every helper is one widget; what to show is decided in the models
//! (convention §8). Actions come back through `out`.

use egui::{RichText, Ui};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, NumberFieldSpec, ToggleKind, button, number_field, toggle};

/// The theme and the translations a window is drawn with.
pub struct Look<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// A text node with a stable id.
pub fn render_text(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let label = ui.label(RichText::new(text).color(look.theme.palette().text));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// A failure line in the error colour.
pub fn render_error(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let label = ui.label(RichText::new(text).color(look.theme.palette().error));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// A button with an already translated label; reports `action` when clicked.
#[allow(clippy::too_many_arguments)] // one call per drawn button, every part is a distinct input
pub fn render_button<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    id: &str,
    label: &str,
    action: A,
    primary: bool,
    enabled: bool,
) {
    // A click reports the action
    if button(
        ui,
        look.theme,
        id,
        label,
        ButtonVariant::Default,
        primary,
        enabled,
    )
    .clicked()
    {
        out.push(action);
    }
}

/// A checkbox that reports the new value through `make`.
pub fn render_check<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    value: bool,
    enabled: bool,
    make: fn(bool) -> A,
) {
    let label = look.i18n.tr(key);
    let mut on = value;
    // A flip reports the new value
    if toggle(ui, look.theme, id, &label, &mut on, ToggleKind::Checkbox, enabled).changed() {
        out.push(make(on));
    }
}

/// A number field that reports the new value through `make`.
pub fn render_number<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    spec: &NumberFieldSpec<'_>,
    value: f64,
    make: fn(f64) -> A,
) {
    let mut v = value;
    // An edit reports the new value
    if number_field(ui, look.theme, spec, &mut v).changed() {
        out.push(make(v));
    }
}
