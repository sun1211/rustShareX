//! Drawing helpers of the toolbar windows. Every helper is one widget; what to show is decided in the models
//! (convention §8). Actions come back through `out`.

use egui::{Frame, Margin, RichText, Sense, Stroke, Ui, Vec2};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_SM, ICON_LG, TOOLBAR_BUTTON};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, IconButtonSpec, TextFieldSpec, TextKind, ToggleKind, button, button_ex,
    icon_button, icon_button_glyph, separator, text_field, toggle,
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

/// The padding of a toolbar band: 10 px at the sides, 6 above and 7 below (6 and the line along the bottom).
const BAND_PAD: Margin = Margin {
    left: 10,
    right: 10,
    top: 6,
    bottom: 7,
};
/// The space between the buttons of a toolbar band.
const TOOL_GAP: f32 = 4.0;

/// The toolbar band on a window's top edge: the toolbar colour, `add` laid out as a row of buttons 4 px apart, a line along its bottom.
pub fn render_band(ui: &mut Ui, look: &Look<'_>, id: &str, add: impl FnOnce(&mut Ui)) {
    let p = look.theme.palette();
    let band = egui::Panel::top(id)
        .frame(Frame::new().fill(p.bg_toolbar).inner_margin(BAND_PAD))
        .show_separator_line(false)
        .show(ui, |ui| {
            // The row is as high as its tallest button and they sit 4 px apart
            ui.spacing_mut().interact_size.y = TOOLBAR_BUTTON;
            ui.spacing_mut().item_spacing.x = TOOL_GAP;
            ui.horizontal(add);
        });
    // The line along the bottom of the band
    let rect = band.response.rect;
    ui.painter()
        .hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, p.border));
}

/// A small bordered button of a toolbar with a glyph; reports `action` when pressed.
pub fn render_tool_button<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, label, icon): (&str, &str, Icon),
    (action, enabled): (A, bool),
) {
    let spec = ButtonSpec {
        id,
        label,
        icon: Some(icon),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
        height: H_SM,
    };
    // A press reports the action
    if button_ex(ui, look.theme, &spec).clicked() {
        out.push(action);
    }
}

/// A square tool button with an arrow (`IconButton` of the toolbar variant: 36 px, an 18 px glyph); reports `action` when pressed.
pub fn render_arrow_button<A>(
    ui: &mut Ui,
    look: &Look<'_>,
    out: &mut Vec<A>,
    (id, icon, label): (&str, Icon, &str),
    (action, enabled): (A, bool),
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
    // A press reports the action
    if icon_button_glyph(ui, look.theme, &spec, (TOOLBAR_BUTTON, ICON_LG)).clicked() {
        out.push(action);
    }
}

/// The height of a hint line (12 px text in a 16 px line).
const HINT_LINE: f32 = 16.0;

/// A hint: one 12 px line of tertiary text, as high as its line box; the node carries `id` and the text.
pub fn render_hint(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let p = look.theme.palette();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HINT_LINE), Sense::hover());
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        sx_ui_kit::fonts::font(12.0, 400),
        p.text_tertiary,
    );
    ui.painter().galley(
        egui::Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0),
        galley,
        p.text_tertiary,
    );
    // The node is a label with the text, as every text node of these windows
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, text));
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_label(ui.ctx(), &response, text);
}
