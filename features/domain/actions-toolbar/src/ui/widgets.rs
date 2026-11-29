//! Drawing helpers of the toolbar windows. Every helper is one widget; what to show is decided in the models
//! (convention §8). Actions come back through `out`.

use egui::{RichText, Ui};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, IconButtonSpec, TextFieldSpec, TextKind, ToggleKind, button, icon_button, separator,
    text_field, toggle,
};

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

/// An icon button; reports `action` when clicked.
pub fn render_icon_button<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, icon, label): (&str, Icon, &str),
    action: A,
    enabled: bool,
) {
    let spec = IconButtonSpec {
        id,
        icon,
        label,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: false,
        enabled,
    };
    // A click reports the action
    if icon_button(ui, look.theme, &spec).clicked() {
        out.push(action);
    }
}

/// A vertical rule between groups of buttons.
pub fn render_rule(ui: &mut Ui, look: &Look<'_>, id: &str) {
    separator(ui, look.theme, id, true);
}

/// A checkbox that reports the new value through `make`.
pub fn render_check<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, label): (&str, &str),
    value: bool,
    make: impl FnOnce(bool) -> A,
) {
    let mut on = value;
    // A flip reports the new value
    if toggle(ui, look.theme, id, label, &mut on, ToggleKind::Checkbox, true).changed() {
        out.push(make(on));
    }
}

/// A one-line text field that reports the edited text through `make`.
pub fn render_input<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, label): (&str, &str),
    text: &str,
    make: impl FnOnce(String) -> A,
) {
    let spec = TextFieldSpec {
        id,
        label,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 520.0,
    };
    let mut edited = text.to_owned();
    // An edit reports the new text
    if text_field(ui, look.theme, &spec, &mut edited).changed() {
        out.push(make(edited));
    }
}
