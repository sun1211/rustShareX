//! Drawing of the Analyze image window (S-TOOL-13). Every branch is one `render_*` call; what to show is decided in
//! `analyze_model` (convention §8).

use super::analyze_model::{AnalyzeAction, AnalyzeView};
use super::widgets::{
    Choice, Field, Look, render_area, render_button, render_error, render_picture, render_primary,
    render_select, render_text,
};
use egui::{TextureHandle, Ui, Vec2};
use sx_ui_kit::widgets::TextKind;

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a AnalyzeView,
    /// The uploaded picture.
    pub texture: Option<&'a TextureHandle>,
}

/// The two pick buttons.
fn render_pickers(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<AnalyzeAction>) {
    let enabled = !draw.view.busy;
    render_button(
        ui,
        &draw.look,
        out,
        ("s-ai-region", "ai-region"),
        AnalyzeAction::Region,
        enabled,
    );
    render_button(
        ui,
        &draw.look,
        out,
        ("s-ai-image", "ai-image"),
        AnalyzeAction::Image,
        enabled,
    );
}

/// The empty-frame hint.
fn render_hint(ui: &mut Ui, draw: &Draw<'_>) {
    render_text(ui, &draw.look, "s-ai-hint", &draw.look.i18n.tr("ai-hint"));
}

/// The preset prompts picker.
fn render_preset(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<AnalyzeAction>) {
    let label = draw.look.i18n.tr("ai-preset");
    let choice = Choice {
        id: "s-ai-preset",
        label: &label,
        options: &draw.view.presets,
        selected: None,
        placeholder: &label,
        enabled: true,
        width: 380.0,
    };
    render_select(ui, &draw.look, out, &choice, AnalyzeAction::Preset);
}

/// The prompt box.
fn render_prompt(ui: &mut Ui, draw: &Draw<'_>, prompt: &mut String) {
    let label = draw.look.i18n.tr("ai-prompt");
    let field = Field {
        id: "s-ai-prompt",
        label: &label,
        hint: "",
        kind: TextKind::Multiline,
        enabled: true,
        width: 380.0,
    };
    render_area(ui, &draw.look, &field, 3, false, prompt);
}

/// The left column: picture and prompt.
fn render_input(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<AnalyzeAction>, prompt: &mut String) {
    ui.horizontal(|ui| {
        render_text(ui, &draw.look, "s-ai-name", &draw.view.name);
        render_pickers(ui, draw, out);
    });
    let label = draw.look.i18n.tr("ai-picture");
    render_picture(ui, "s-ai-picture", &label, draw.texture, Vec2::new(380.0, 220.0));
    // The hint shows while the frame is empty
    if draw.view.show_hint {
        render_hint(ui, draw);
    }
    render_preset(ui, draw, out);
    render_prompt(ui, draw, prompt);
    let analyze = ("s-ai-analyze", "ai-analyze");
    render_primary(
        ui,
        &draw.look,
        out,
        analyze,
        AnalyzeAction::Analyze,
        draw.view.can_analyze,
    );
}

/// The result header with its buttons.
fn render_header(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<AnalyzeAction>) {
    // The header is a row of buttons and the picture name
    render_text(
        ui,
        &draw.look,
        "s-ai-result-title",
        &draw.look.i18n.tr("ai-result"),
    );
    let enabled = !draw.view.busy;
    render_button(
        ui,
        &draw.look,
        out,
        ("s-ai-options", "ai-options"),
        AnalyzeAction::Options,
        enabled,
    );
    render_button(
        ui,
        &draw.look,
        out,
        ("s-ai-reload", "ai-reload"),
        AnalyzeAction::Reload,
        true,
    );
    let copy = ("s-ai-copy", "ai-copy");
    render_button(
        ui,
        &draw.look,
        out,
        copy,
        AnalyzeAction::Copy,
        draw.view.has_result,
    );
}

/// The result box.
fn render_result(ui: &mut Ui, draw: &Draw<'_>, text: &mut String) {
    let label = draw.look.i18n.tr("ai-result");
    let field = Field {
        id: "s-ai-result",
        label: &label,
        hint: "",
        kind: TextKind::Multiline,
        enabled: true,
        width: 420.0,
    };
    render_area(ui, &draw.look, &field, 12, true, text);
}

/// The right column: result, time and failure.
fn render_output(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<AnalyzeAction>, text: &mut String) {
    ui.horizontal(|ui| render_header(ui, draw, out));
    // The busy line shows only while a job runs
    if draw.view.busy {
        render_text(ui, &draw.look, "s-ai-busy", &draw.look.i18n.tr("ai-busy"));
    }
    render_result(ui, draw, text);
    // The time shows after an answer
    if let Some(elapsed) = &draw.view.elapsed {
        render_text(ui, &draw.look, "s-ai-elapsed", elapsed);
    }
    // The failure line shows after a failure or without a key
    if let Some(error) = &draw.view.error {
        render_error(ui, &draw.look, "s-ai-error", error);
    }
}

/// The whole window; returns what the user asked for.
pub fn show_analyze(
    ui: &mut Ui,
    draw: &Draw<'_>,
    prompt: &mut String,
    result: &mut String,
) -> Vec<AnalyzeAction> {
    // The header, the picture, the prompt and the answer are drawn in this order
    let mut out = Vec::new();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| render_input(ui, draw, &mut out, prompt));
        ui.vertical(|ui| render_output(ui, draw, &mut out, result));
    });
    out
}
