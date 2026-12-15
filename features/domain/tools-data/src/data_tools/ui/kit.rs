//! Drawing helpers the four data tool windows share (QR, hash, metadata, indexer). Every helper draws one widget and
//! reports what the user did as an action of the window's own type (convention §8: no decisions in drawing code).

use egui::{Response, RichText, Ui};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, NumberFieldSpec, RadioOption, SelectOption, SelectSpec, TextAreaSpec, TextFieldSpec,
    TextKind, ToggleKind, button, card, number_field, panel_head, progress_bar, radio_group, select,
    text_area, text_field, toggle,
};

/// What every window is drawn with.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// A text node with a stable id that tests and the accessibility tree can read.
pub fn render_text(ui: &mut Ui, look: Look<'_>, id: &str, text: &str) -> Response {
    // The steps below run in order in `render_text`
    let color = look.theme.palette().text;
    let label = ui.label(RichText::new(text).color(color));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
    label
}

/// A muted text node with a stable id.
pub fn render_muted(ui: &mut Ui, look: Look<'_>, id: &str, text: &str) -> Response {
    // The steps below run in order in `render_muted`
    let color = look.theme.palette().text_secondary;
    let label = ui.label(RichText::new(text).color(color));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
    label
}

/// A push button that reports `action` when clicked; `key` is the translation key of its label.
pub fn render_button<A>(
    ui: &mut Ui,
    look: Look<'_>,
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

/// A check box row that reports the new value through `make`.
pub fn render_check<A>(
    ui: &mut Ui,
    look: Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    value: bool,
    make: fn(bool) -> A,
    enabled: bool,
) {
    let label = look.i18n.tr(key);
    let mut on = value;
    // A flip reports the new value
    if toggle(ui, look.theme, id, &label, &mut on, ToggleKind::Checkbox, enabled).changed() {
        out.push(make(on));
    }
}

/// What a single-line field shows.
pub struct FieldLook<'a> {
    /// Stable id.
    pub id: &'a str,
    /// Translation key of the accessible name.
    pub label: &'a str,
    /// Placeholder text (already translated).
    pub hint: &'a str,
    /// Whether it can be edited.
    pub enabled: bool,
    /// Width in points.
    pub width: f32,
}

/// A single-line text field working on a copy of `value`; a change is reported through `make`.
pub fn render_field<A>(
    ui: &mut Ui,
    look: Look<'_>,
    out: &mut Vec<A>,
    field: &FieldLook<'_>,
    value: &str,
    make: fn(String) -> A,
) {
    let label = look.i18n.tr(field.label);
    let spec = TextFieldSpec {
        id: field.id,
        label: &label,
        hint: field.hint,
        kind: TextKind::Single,
        invalid: false,
        enabled: field.enabled,
        width: field.width,
    };
    let mut edited = value.to_owned();
    // An edit reports the whole new text
    if text_field(ui, look.theme, &spec, &mut edited).changed() {
        out.push(make(edited));
    }
}

/// What a multi-line area shows.
pub struct AreaLook<'a> {
    /// Stable id.
    pub id: &'a str,
    /// Translation key of the accessible name.
    pub label: &'a str,
    /// Placeholder text (already translated).
    pub hint: &'a str,
    /// Visible rows.
    pub rows: usize,
    /// Whether it is read-only.
    pub read_only: bool,
    /// Monospace text.
    pub mono: bool,
}

/// A text area working on a copy of `value`; a change is reported through `make`.
pub fn render_area<A>(
    ui: &mut Ui,
    look: Look<'_>,
    out: &mut Vec<A>,
    area: &AreaLook<'_>,
    value: &str,
    make: fn(String) -> A,
) {
    let label = look.i18n.tr(area.label);
    let spec = TextAreaSpec {
        id: area.id,
        label: &label,
        hint: area.hint,
        rows: area.rows,
        read_only: area.read_only,
        mono: area.mono,
        enabled: true,
        width: ui.available_width(),
    };
    let mut edited = value.to_owned();
    // An edit reports the whole new text
    if text_area(ui, look.theme, &spec, &mut edited).changed() {
        out.push(make(edited));
    }
}

/// A number field; a change is reported through `make`.
pub fn render_number<A>(
    ui: &mut Ui,
    look: Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    range: (f64, f64, f64),
    value: f64,
    make: fn(f64) -> A,
) {
    let label = look.i18n.tr(key);
    let spec = NumberFieldSpec {
        id,
        label: &label,
        min: range.0,
        max: range.1,
        step: range.2,
        enabled: true,
        width: 90.0,
        suffix: None,
    };
    let mut edited = value;
    // An edit reports the new number
    if number_field(ui, look.theme, &spec, &mut edited).changed() {
        out.push(make(edited));
    }
}

/// What a select box shows.
pub struct SelectLook<'a> {
    /// Stable id.
    pub id: &'a str,
    /// Translation key of the accessible name.
    pub label: &'a str,
    /// The translated option labels.
    pub options: &'a [String],
    /// Index of the selected option.
    pub value: usize,
    /// Whether it can be changed.
    pub enabled: bool,
}

/// A select box; a pick is reported through `make`.
pub fn render_select<A>(
    ui: &mut Ui,
    look: Look<'_>,
    out: &mut Vec<A>,
    pick: &SelectLook<'_>,
    make: fn(usize) -> A,
) {
    let label = look.i18n.tr(pick.label);
    let options: Vec<SelectOption<'_>> = pick
        .options
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: pick.id,
        label: &label,
        options: &options,
        placeholder: "",
        enabled: pick.enabled,
        width: 160.0,
    };
    let mut selected = Some(pick.value);
    // A pick reports the new index
    if select(ui, look.theme, &spec, &mut selected).changed() {
        out.push(make(selected.unwrap_or(pick.value)));
    }
}

/// A radio group over `(id, translated label)` options; a pick is reported through `make`.
pub fn render_radio<A>(
    ui: &mut Ui,
    look: Look<'_>,
    out: &mut Vec<A>,
    (id, key): (&str, &str),
    options: &[(&str, String)],
    value: usize,
    make: fn(usize) -> A,
) {
    let label = look.i18n.tr(key);
    let list: Vec<RadioOption<'_>> = options
        .iter()
        .map(|(oid, text)| RadioOption {
            id: oid,
            label: text,
            enabled: true,
        })
        .collect();
    let mut selected = value;
    // A pick reports the new index
    if radio_group(ui, look.theme, id, &label, &list, &mut selected) {
        out.push(make(selected));
    }
}

/// A progress bar; `percent` is 0..100, `None` sweeps.
pub fn render_progress(ui: &mut Ui, look: Look<'_>, id: &str, percent: Option<f64>) {
    progress_bar(ui, look.theme, id, percent.map(|p| (p / 100.0) as f32), 320.0);
}

/// A card with a heading, filled by `body`.
pub fn render_card(ui: &mut Ui, look: Look<'_>, id: &str, title: &str, body: impl FnOnce(&mut Ui)) {
    card(ui, look.theme, |ui| {
        panel_head(ui, look.theme, id, title, |_| {});
        body(ui);
    });
}
