//! Drawing of the Analyze image options window (S-TOOL-13a). Every branch is one `render_*` call (convention §8).

use super::options_model::{CardView, Family, OptionsAction, OptionsView};
use super::widgets::{
    Choice, Field, Look, render_button, render_field, render_primary, render_select, render_switch,
    render_text,
};
use egui::Ui;
use sx_ui_kit::widgets::{TextKind, card};

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a OptionsView,
}

/// The provider picker and the key page button.
fn render_provider(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    // The picker and the key page button share a row
    let label = draw.look.i18n.tr("aio-provider");
    let choice = Choice {
        id: "s-aio-provider",
        label: &label,
        options: &draw.view.providers,
        selected: Some(draw.view.provider),
        placeholder: "",
        enabled: true,
        width: 200.0,
    };
    render_select(ui, &draw.look, out, &choice, OptionsAction::Provider);
    let page = ("s-aio-key-page", "aio-key-page");
    render_button(ui, &draw.look, out, page, OptionsAction::KeyPage, true);
}

/// The key field of a family.
fn render_key(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<OptionsAction>,
    id: &str,
    card: &CardView,
    make: fn(String) -> OptionsAction,
) {
    let label = draw.look.i18n.tr("aio-api-key");
    let field = Field {
        id,
        label: &label,
        hint: &card.key_hint,
        kind: TextKind::Password,
        enabled: true,
        width: 320.0,
    };
    render_field(ui, &draw.look, out, &field, &card.key_value, make);
}

/// The model picker of a family.
fn render_model(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<OptionsAction>,
    id: &str,
    card: &CardView,
    make: fn(usize) -> OptionsAction,
) {
    let label = draw.look.i18n.tr("aio-model");
    let choice = Choice {
        id,
        label: &label,
        options: &card.models,
        selected: card.model,
        placeholder: "",
        enabled: true,
        width: 260.0,
    };
    render_select(ui, &draw.look, out, &choice, make);
}

/// The custom URL field.
fn render_url(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    let label = draw.look.i18n.tr("aio-url");
    let field = Field {
        id: "s-aio-openai-url",
        label: &label,
        hint: "https://api.openai.com",
        kind: TextKind::Single,
        enabled: true,
        width: 320.0,
    };
    render_field(ui, &draw.look, out, &field, &draw.view.url, OptionsAction::Url);
}

/// The reasoning and verbosity pickers.
fn render_tuning(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    // Reasoning effort first, then verbosity
    let reasoning = draw.look.i18n.tr("aio-reasoning");
    let choice = Choice {
        id: "s-aio-openai-reasoning",
        label: &reasoning,
        options: &draw.view.reasoning.0,
        selected: draw.view.reasoning.1,
        placeholder: "",
        enabled: true,
        width: 200.0,
    };
    render_select(ui, &draw.look, out, &choice, OptionsAction::Reasoning);
    let verbosity = draw.look.i18n.tr("aio-verbosity");
    let choice = Choice {
        id: "s-aio-openai-verbosity",
        label: &verbosity,
        options: &draw.view.verbosity.0,
        selected: draw.view.verbosity.1,
        placeholder: "",
        enabled: true,
        width: 200.0,
    };
    render_select(ui, &draw.look, out, &choice, OptionsAction::Verbosity);
}

/// The OpenAI card.
fn render_openai(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    // The OpenAI card lists the key, the model, the loader, the URL and the tuning
    render_text(ui, &draw.look, "s-aio-openai", "OpenAI");
    let card_view = &draw.view.openai;
    render_key(ui, draw, out, "s-aio-key-OpenAI", card_view, |t| {
        OptionsAction::Key(Family::OpenAi, t)
    });
    render_model(ui, draw, out, "s-aio-openai-model", card_view, |i| {
        OptionsAction::Model(Family::OpenAi, i)
    });
    let load = ("s-aio-load-models", "aio-load-models");
    render_button(
        ui,
        &draw.look,
        out,
        load,
        OptionsAction::LoadModels,
        !draw.view.busy,
    );
    render_url(ui, draw, out);
    render_tuning(ui, draw, out);
}

/// The Gemini card.
fn render_gemini(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    // Card title, then the key box and the model picker of this family
    render_text(ui, &draw.look, "s-aio-gemini", "Gemini");
    let card_view = &draw.view.gemini;
    render_key(ui, draw, out, "s-aio-key-Gemini", card_view, |t| {
        OptionsAction::Key(Family::Gemini, t)
    });
    render_model(ui, draw, out, "s-aio-gemini-model", card_view, |i| {
        OptionsAction::Model(Family::Gemini, i)
    });
}

/// The OpenRouter card.
fn render_openrouter(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    // Card title, then the key box and the model picker of this family
    render_text(ui, &draw.look, "s-aio-openrouter", "OpenRouter");
    let card_view = &draw.view.openrouter;
    render_key(ui, draw, out, "s-aio-key-OpenRouter", card_view, |t| {
        OptionsAction::Key(Family::OpenRouter, t)
    });
    render_model(ui, draw, out, "s-aio-openrouter-model", card_view, |i| {
        OptionsAction::Model(Family::OpenRouter, i)
    });
}

/// The behaviour switches.
fn render_behavior(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    let b = draw.view.behavior;
    render_switch(
        ui,
        &draw.look,
        out,
        ("s-aio-auto-region", "aio-auto-region"),
        b.auto_region,
        OptionsAction::AutoRegion,
    );
    render_switch(
        ui,
        &draw.look,
        out,
        ("s-aio-auto-analyze", "aio-auto-analyze"),
        b.auto_analyze,
        OptionsAction::AutoAnalyze,
    );
    render_switch(
        ui,
        &draw.look,
        out,
        ("s-aio-auto-copy", "aio-auto-copy"),
        b.auto_copy,
        OptionsAction::AutoCopy,
    );
}

/// The test button and its status line.
fn render_test(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    render_button(
        ui,
        &draw.look,
        out,
        ("s-aio-test", "aio-test"),
        OptionsAction::Test,
        !draw.view.busy,
    );
    // The status line shows after a test or a load
    if let Some(status) = &draw.view.status {
        render_text(ui, &draw.look, "s-aio-status", status);
    }
}

/// The whole window; returns what the user asked for.
pub fn show_options(ui: &mut Ui, draw: &Draw<'_>) -> Vec<OptionsAction> {
    let mut out = Vec::new();
    // Keep room below the scroll area so the footer buttons never scroll away
    let room = (ui.available_height() - 44.0).max(80.0);
    egui::ScrollArea::vertical()
        .max_height(room)
        .show(ui, |ui| render_body(ui, draw, &mut out));
    render_footer(ui, draw, &mut out);
    out
}

/// The Cancel and Save buttons, pinned under the scroll area.
fn render_footer(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    ui.horizontal(|ui| {
        render_button(
            ui,
            &draw.look,
            out,
            ("s-aio-cancel", "aio-cancel"),
            OptionsAction::Cancel,
            true,
        );
        render_primary(
            ui,
            &draw.look,
            out,
            ("s-aio-save", "aio-save"),
            OptionsAction::Save,
            true,
        );
    });
}

/// The scrollable body of the options window.
fn render_body(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<OptionsAction>) {
    ui.horizontal(|ui| render_provider(ui, draw, out));
    // Only the card of the chosen provider shows
    match draw.view.family {
        Family::OpenAi => {
            card(ui, draw.look.theme, |ui| render_openai(ui, draw, out));
        }
        Family::Gemini => {
            card(ui, draw.look.theme, |ui| render_gemini(ui, draw, out));
        }
        Family::OpenRouter => {
            card(ui, draw.look.theme, |ui| render_openrouter(ui, draw, out));
        }
    }
    card(ui, draw.look.theme, |ui| render_behavior(ui, draw, out));
    render_test(ui, draw, out);
}
