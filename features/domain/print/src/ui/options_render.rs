//! Drawing of the print options window (S-COM-07). Every branch is one `render_*` call (convention §8).

use super::options_model::{OptionsAction, OptionsView};
use super::widgets::{Look, render_button, render_check, render_error, render_number, render_text};
use egui::Ui;
use sx_ui_kit::widgets::NumberFieldSpec;

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a OptionsView,
}

/// The margin field.
fn render_margin(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    let label = draw.look.i18n.tr("print-margin");
    let spec = NumberFieldSpec {
        id: "s-pr-margin",
        label: &label,
        min: 0.0,
        max: 1000.0,
        step: 1.0,
        enabled: true,
        width: 120.0,
        suffix: None,
    };
    // The label sits left of the field, the unit right of it
    ui.horizontal(|ui| {
        render_text(ui, &draw.look, "s-pr-margin-label", &label);
        render_number(
            ui,
            &draw.look,
            out,
            &spec,
            draw.view.settings.margin,
            OptionsAction::Margin,
        );
        render_text(ui, &draw.look, "s-pr-margin-unit", "px");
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

/// OK of the settings-only mode.
fn render_ok(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    let label = draw.look.i18n.tr("print-ok");
    render_button(
        ui,
        &draw.look,
        out,
        "s-pr-ok",
        &label,
        OptionsAction::Ok,
        true,
        true,
    );
}

/// Print of the printing mode.
fn render_print(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    render_button(
        ui,
        &draw.look,
        out,
        "s-pr-print",
        &draw.view.print_label,
        OptionsAction::Print,
        true,
        true,
    );
}

/// The footer: Cancel and the primary button.
fn render_footer(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    ui.horizontal(|ui| {
        let cancel = draw.look.i18n.tr("print-cancel");
        render_button(
            ui,
            &draw.look,
            out,
            "s-pr-cancel",
            &cancel,
            OptionsAction::Cancel,
            false,
            true,
        );
        // Settings-only mode shows OK, printing mode shows Print
        match draw.view.settings_only {
            true => render_ok(ui, draw, out),
            false => render_print(ui, draw, out),
        }
    });
}

/// The whole window; returns what the user asked for.
pub fn show_options(ui: &mut Ui, draw: &Draw<'_>) -> Vec<OptionsAction> {
    let mut out = Vec::new();
    render_text(ui, &draw.look, "s-pr-title", &draw.view.title);
    render_text(ui, &draw.look, "s-pr-subtitle", &draw.view.subtitle);
    render_margin(ui, draw, &mut out);
    render_switches(ui, draw, &mut out);
    // A failure shows under the switches
    if let Some(text) = &draw.view.message {
        render_message(ui, draw, text);
    }
    let preview = draw.look.i18n.tr("print-preview");
    render_button(
        ui,
        &draw.look,
        &mut out,
        "s-pr-preview",
        &preview,
        OptionsAction::Preview,
        false,
        draw.view.preview_enabled,
    );
    render_footer(ui, draw, &mut out);
    out
}
