//! Drawing of the print options window (S-COM-07). Every branch is one `render_*` call (convention §8).

use super::options_model::{OptionsAction, OptionsView};
use super::widgets::{Look, render_check, render_error, render_number};
use egui::{Rect, Sense, Ui, Vec2, WidgetInfo, accesskit};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, H_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ConfirmButton, DialogHead, DialogWindowSpec, HeadTile, NumberFieldSpec,
    TileTone, button_ex, dialog_window, footer_buttons,
};

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a OptionsView,
}

/// The label column of the margin row (`.row`: `minmax(150px, 230px)`), and the space to the field after it.
const LABEL_WIDTH: f32 = 230.0;
/// The space between the label column and the field.
const LABEL_GAP: f32 = 16.0;
/// The width of the margin field (`.num.md`).
const MARGIN_WIDTH: f32 = 170.0;
/// The room the unit takes inside the field, left of the 22 px spinner column.
const UNIT_ROOM: f32 = 24.0;
/// The width of the spinner column (`.num .spin`).
const SPIN_WIDTH: f32 = 22.0;

/// Gives painted words a node with their rectangle, a stable id and the words themselves.
fn publish_painted(ui: &Ui, response: &egui::Response, id: &str, words: &str) {
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Label, true, words));
    a11y::annotate(ui.ctx(), response, id);
    a11y::set_label(ui.ctx(), response, words);
}

/// The label of the margin row: painted in its column, with a node that carries the words.
fn render_margin_label(ui: &mut Ui, draw: &Draw<'_>, label: &str) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(LABEL_WIDTH, H_MD), Sense::hover());
    ui.painter().text(
        rect.left_center(),
        egui::Align2::LEFT_CENTER,
        label,
        sx_ui_kit::fonts::font(13.0, 500),
        draw.look.theme.palette().text_secondary,
    );
    publish_painted(ui, &response, "s-pr-margin-label", label);
}

/// The unit is painted inside the field's frame; this node names it for a test or a screen reader.
fn render_margin_unit(ui: &mut Ui, field: Rect) {
    let rect = Rect::from_min_max(
        egui::pos2(field.right() - SPIN_WIDTH - UNIT_ROOM, field.top()),
        egui::pos2(field.right() - SPIN_WIDTH, field.bottom()),
    );
    let response = ui.interact(rect, ui.make_persistent_id("s-pr-margin-unit"), Sense::hover());
    publish_painted(ui, &response, "s-pr-margin-unit", "px");
}

/// The margin row: the label left, the number field with its "px" after it.
fn render_margin(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    let label = draw.look.i18n.tr("print-margin");
    let spec = NumberFieldSpec {
        id: "s-pr-margin",
        label: &label,
        min: 0.0,
        max: 1000.0,
        step: 1.0,
        enabled: true,
        width: MARGIN_WIDTH,
        suffix: Some("px"),
    };
    // The label, the number and its unit on one line
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = LABEL_GAP;
        render_margin_label(ui, draw, &label);
        let field = ui.scope(|ui| {
            render_number(
                ui,
                &draw.look,
                out,
                &spec,
                draw.view.settings.margin,
                OptionsAction::Margin,
            );
        });
        render_margin_unit(ui, field.response.rect);
    });
}

/// The four layout switches.
fn render_switches(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    // The switches, the dependents follow auto scale
    let s = &draw.view.settings;
    let dependents = draw.view.scale_dependents_enabled;
    render_check(
        ui,
        &draw.look,
        out,
        ("s-pr-rotate", "print-auto-rotate"),
        s.auto_rotate_image,
        true,
        OptionsAction::Rotate,
    );
    render_check(
        ui,
        &draw.look,
        out,
        ("s-pr-scale", "print-auto-scale"),
        s.auto_scale_image,
        true,
        OptionsAction::Scale,
    );
    render_check(
        ui,
        &draw.look,
        out,
        ("s-pr-enlarge", "print-allow-enlarge"),
        s.allow_enlarge_image,
        dependents,
        OptionsAction::Enlarge,
    );
    render_check(
        ui,
        &draw.look,
        out,
        ("s-pr-center", "print-center"),
        s.center_image,
        dependents,
        OptionsAction::Center,
    );
}

/// The failure line.
fn render_message(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    render_error(ui, &draw.look, "s-pr-message", text);
}

/// The small Preview button with its eye, under the switches.
fn render_preview_button(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    let label = draw.look.i18n.tr("print-preview");
    let spec = ButtonSpec {
        id: "s-pr-preview",
        label: &label,
        icon: Some(Icon::Eye),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: draw.view.preview_enabled,
        height: H_SM,
    };
    // A press opens the preview
    if button_ex(ui, draw.look.theme, &spec).clicked() {
        out.push(OptionsAction::Preview);
    }
}

/// The primary answer: OK in the settings-only mode, Print (with its printer) otherwise.
fn get_primary<'a>(
    view: &'a OptionsView,
    ok: &'a str,
) -> (&'static str, &'a str, Option<Icon>, OptionsAction) {
    match view.settings_only {
        true => ("s-pr-ok", ok, None, OptionsAction::Ok),
        false => (
            "s-pr-print",
            &view.print_label,
            Some(Icon::Printer),
            OptionsAction::Print,
        ),
    }
}

/// The footer: Cancel and the primary button.
fn render_footer(ui: &mut Ui, draw: &Draw<'_>) -> Option<OptionsAction> {
    let (cancel, ok) = (draw.look.i18n.tr("print-cancel"), draw.look.i18n.tr("print-ok"));
    let (id, label, icon, primary) = get_primary(draw.view, &ok);
    let buttons = [
        ConfirmButton {
            id: "s-pr-cancel",
            label: &cancel,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id,
            label,
            variant: ButtonVariant::Primary,
            icon,
        },
    ];
    // The pressed button, left to right
    footer_buttons(ui, draw.look.theme, &buttons, None, false)
        .map(|index| [OptionsAction::Cancel, primary][index].clone())
}

/// The failure line, when the last print failed.
fn render_failure(ui: &mut Ui, draw: &Draw<'_>) {
    // Only a failure shows it
    if let Some(text) = &draw.view.message {
        render_message(ui, draw, text);
    }
}

/// The body: the margin, the switches, the failure and the Preview button.
fn render_body(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    render_margin(ui, draw, out);
    render_switches(ui, draw, out);
    render_failure(ui, draw);
    render_preview_button(ui, draw, out);
}

/// The whole window (`print-windows.tsx:69`): the head with its printer tile, the body and the footer band; returns what the user
/// asked for. Escape is Cancel.
pub fn show_options(ui: &mut Ui, draw: &Draw<'_>) -> Vec<OptionsAction> {
    let mut out = Vec::new();
    let spec = DialogWindowSpec {
        id: "s-com-07",
        title: &draw.view.title,
        head: Some(DialogHead {
            text: &draw.view.title,
            text_id: Some("s-pr-title"),
            subtitle: Some(&draw.view.subtitle),
            tile: Some(HeadTile {
                icon: Icon::Printer,
                tone: TileTone::Accent,
                id: None,
                label: "",
            }),
        }),
        dismissable: true,
        footer: true,
    };
    let shown = dialog_window(
        ui,
        draw.look.theme,
        &spec,
        |ui, _| render_body(ui, draw, &mut out),
        |ui, _| render_footer(ui, draw),
    );
    // The footer's answer, then Escape
    out.extend(shown.foot.flatten());
    out.extend(shown.cancelled.then_some(OptionsAction::Cancel));
    out
}
