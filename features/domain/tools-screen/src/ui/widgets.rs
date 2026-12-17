//! Shared drawing helpers of the screen-tool windows. Every helper is one widget; what to show is decided in the models
//! (convention §8). Actions come back through `out` so a frame applies them after drawing.

use egui::{RichText, Ui};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::H_SM;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, SelectOption, SelectSpec, TextAreaSpec, TextFieldSpec, TextKind, ToggleKind,
    button, button_ex, select, text_area, text_field, toggle,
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
    render_styled(ui, id, text, RichText::new(text).color(color));
}

/// A text node with a stable id whose look is `rich` (a size, a colour, a line height); `text` is its accessible name.
pub fn render_styled(ui: &mut Ui, id: &str, text: &str, rich: RichText) {
    let label = ui.label(rich);
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// A failure line in the error colour.
pub fn render_error(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let label = ui.label(RichText::new(text).color(look.theme.palette().error));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// The size of the glyph in front of a failure (`<Icon size={14}>`) and the space after it (`.err { gap: 6px }`).
const FAILURE_GLYPH: f32 = 14.0;
const FAILURE_GAP: f32 = 6.0;

/// A failure line (`.err`): the failure glyph and the reason on one middle line, 6 px apart, 12 px high words in the error colour.
pub fn render_failure_line(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let ink = look.theme.palette().error;
    ui.horizontal(|ui| {
        // The glyph first, then the reason
        ui.spacing_mut().item_spacing.x = FAILURE_GAP;
        ui.add(Icon::CircleX.image(FAILURE_GLYPH).tint(ink));
        let words = RichText::new(text).size(12.0).line_height(Some(16.0)).color(ink);
        render_styled(ui, id, text, words);
    });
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

/// A small button (`.btn.sm`: 28 px high) with a glyph in front of its label, drawn with the accent fill when `primary`,
/// that reports `action` when clicked.
pub fn render_small_button<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    ids: (&str, &str),
    glyph: (Icon, bool),
    act: (A, bool),
) {
    render_glyph_button(ui, look, out, ids, (glyph, H_SM), act);
}

/// A button of `height` with a glyph in front of its label, drawn with the accent fill when `primary`, that reports
/// `action` when clicked.
pub fn render_glyph_button<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    ((icon, primary), height): ((Icon, bool), f32),
    (action, enabled): (A, bool),
) {
    let label = look.i18n.tr(key);
    let spec = ButtonSpec {
        id,
        label: &label,
        icon: Some(icon),
        hint: None,
        variant: ButtonVariant::Default,
        active: primary,
        enabled,
        height,
    };
    // A click reports the action
    if button_ex(ui, look.theme, &spec).clicked() {
        out.push(action);
    }
}

/// The heading of a card: the glyph and the title (15 px on a 20 px line), 8 px apart; the title carries `id`.
pub fn render_card_heading(ui: &mut Ui, look: &Look<'_>, icon: Icon, (id, key): (&str, &str)) {
    let p = look.theme.palette();
    let title = look.i18n.tr(key);
    ui.scope(|ui| {
        // The row is the heading's 20 px line, not the theme's control height; the glyph and the title are 8 px apart
        ui.spacing_mut().interact_size.y = 20.0;
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 0.0);
        ui.horizontal(|ui| {
            ui.add(icon.image(16.0).tint(look.theme.accent.start));
            render_styled(
                ui,
                id,
                &title,
                RichText::new(&title)
                    .size(15.0)
                    .strong()
                    .line_height(Some(20.0))
                    .color(p.text),
            );
        });
        // The heading's own 2 px margin
        ui.add_space(2.0);
    });
}

/// A switch row that reports the new value through `make`.
pub fn render_switch<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    ids: (&str, &str),
    value: bool,
    make: fn(bool) -> A,
) {
    render_switch_enabled(ui, look, out, ids, value, true, make);
}

/// [`render_switch`] that can be drawn disabled: a disabled switch reports nothing.
pub fn render_switch_enabled<A>(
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
    if toggle(ui, look.theme, id, &label, &mut on, ToggleKind::Switch, enabled).changed() {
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
    make: fn(usize) -> A,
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
    make: fn(String) -> A,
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

/// A command a window asks the shell to run after drawing.
pub struct Call {
    /// The command id.
    pub id: &'static str,
    /// Its params.
    pub params: serde_json::Value,
}

impl Call {
    /// A call of `id` with `params`.
    pub fn new(id: &'static str, params: serde_json::Value) -> Self {
        Self { id, params }
    }

    /// A call without params.
    pub fn bare(id: &'static str) -> Self {
        Self::new(id, serde_json::json!({}))
    }
}
