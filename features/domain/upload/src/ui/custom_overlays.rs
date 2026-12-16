//! Draws the dialogs over the custom uploader window: "Remove all custom uploaders?", the warning about credentials, the text test,
//! the URL syntax overlay (S-CU-01a) and the result of a test. Every `if` and `match` arm below is one `render_*` call.
//!
//! Original: the message boxes and dialogs of `CustomUploaderSettingsWindow.axaml.cs`. Ported from: `$TS custom-uploader-settings.tsx`
//! (`renderOverlay`, `renderSyntax`, `TextTestDialog`). The test result is a reduced S-DEST-05: the response window belongs to the
//! tasks feature and shows what a task kept, while a test of the library answers only the link, the errors and the response text.

use super::custom_logic::{oid, wid};
use super::custom_model::{Action, Draw, Local, Overlay};
use crate::custom::TestOutcome;
use egui::{Context, RichText, Ui};
use std::cell::Cell;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{
    ButtonVariant, OverlayCardSpec, TextAreaSpec, TextFieldSpec, TextKind, TileTone, button, field,
    overlay_card, text_area, text_field,
};

/// Width of every dialog, in points: the kit's default card (`min(560px, 100%)`), which Electron's `Dialog` takes when it is given none.
const CARD_W: f32 = 560.0;

/// The spec of a dialog of Electron's `Dialog` without a head: the default width, no tile, dismissable.
fn get_card_spec<'a>(id: &'a str, title: &'a str, role: egui::accesskit::Role) -> OverlayCardSpec<'a> {
    OverlayCardSpec {
        id,
        title,
        width: CARD_W,
        icon: Icon::Settings,
        tone: TileTone::Accent,
        subtitle: None,
        head: false,
        close_id: None,
        close_label: "",
        dismissable: true,
        role,
        child_focus: false,
    }
}

/// What a confirmation dialog is made of: the id words and the translation keys.
struct Confirm<'a> {
    /// The id word of the dialog and its message (`s-cu-01-<word>-dialog`, `-message`).
    word: &'a str,
    /// The id word of the refusing button.
    no_word: &'a str,
    /// The id word of the confirming button.
    yes_word: &'a str,
    /// The translation key of the question.
    message: &'a str,
    /// The translation key of the confirming button.
    yes: &'a str,
}

/// Draws the dialog on show and returns what the user did in it.
pub fn render_overlays(ctx: &Context, draw: &Draw<'_>, local: &Local) -> Vec<Action> {
    // One dialog at a time
    match &local.overlay {
        None => Vec::new(),
        Some(Overlay::Clear) => render_clear(ctx, draw),
        Some(Overlay::Secrets { .. }) => render_secrets(ctx, draw),
        Some(Overlay::TextTest { text }) => render_text_test(ctx, draw, text),
        Some(Overlay::Syntax { response, expression }) => render_syntax(ctx, draw, response, expression),
        Some(Overlay::Result(outcome)) => render_result(ctx, draw, outcome),
    }
}

/// A confirmation with a refusing and a confirming button (`custom-uploader-settings.tsx:455`): a headless card with the question in
/// the body and Cancel then the primary confirm in the footer; Escape and the scrim answer No. Returns the answer once given.
fn render_confirm(ctx: &Context, draw: &Draw<'_>, spec: &Confirm<'_>) -> Option<bool> {
    let title = draw.i18n.tr("cu-confirm-title");
    let id = wid(&[spec.word, "dialog"]);
    let card = get_card_spec(&id, &title, egui::accesskit::Role::AlertDialog);
    let outcome = overlay_card(
        ctx,
        draw.theme,
        &card,
        |ui, _| render_confirm_body(ui, draw, spec),
        |ui, _| render_confirm_footer(ui, draw, spec),
    );
    // The footer's button, or No for Escape and the scrim
    outcome.foot.or(outcome.cancelled.then_some(false))
}

/// The question.
fn render_confirm_body(ui: &mut Ui, draw: &Draw<'_>, spec: &Confirm<'_>) {
    let message = ui.label(draw.i18n.tr(spec.message));
    a11y::annotate(ui.ctx(), &message, &wid(&[spec.word, "message"]));
}

/// The two buttons, laid out right to left so that the refusing one is on the left.
fn render_confirm_footer(ui: &mut Ui, draw: &Draw<'_>, spec: &Confirm<'_>) -> Option<bool> {
    let yes = render_dialog_button(ui, draw, &wid(&[spec.word, spec.yes_word]), spec.yes, true, true);
    let no = render_dialog_button(
        ui,
        draw,
        &wid(&[spec.word, spec.no_word]),
        "common-cancel",
        false,
        true,
    );
    answer_of(no, yes)
}

/// The answer two buttons stand for: Yes wins when both were pressed.
fn answer_of(no: bool, yes: bool) -> Option<bool> {
    // Yes first, then No, else nothing was pressed
    if yes { Some(true) } else { no.then_some(false) }
}

/// A button of a dialog; true when pressed.
fn render_dialog_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    id: &str,
    label_key: &str,
    active: bool,
    enabled: bool,
) -> bool {
    button(
        ui,
        draw.theme,
        id,
        &draw.i18n.tr(label_key),
        ButtonVariant::Default,
        active,
        enabled,
    )
    .clicked()
}

/// The action of a confirmation's answer.
fn answer_action(answer: Option<bool>, make: impl FnOnce(bool) -> Action) -> Vec<Action> {
    answer.map(make).into_iter().collect()
}

/// "Remove all custom uploaders?"
fn render_clear(ctx: &Context, draw: &Draw<'_>) -> Vec<Action> {
    let answer = render_confirm(
        ctx,
        draw,
        &Confirm {
            word: "clear",
            no_word: "no",
            yes_word: "yes",
            message: "cu-clear-confirm",
            yes: "cu-clear-all",
        },
    );
    answer_action(answer, Action::ClearAnswer)
}

/// The warning that the exported file holds credentials.
fn render_secrets(ctx: &Context, draw: &Draw<'_>) -> Vec<Action> {
    let answer = render_confirm(
        ctx,
        draw,
        &Confirm {
            word: "secrets",
            no_word: "cancel",
            yes_word: "continue",
            message: "cu-secrets-warning",
            yes: "common-continue",
        },
    );
    answer_action(answer, Action::Secrets)
}

/// The dialog that asks for the text of the text test: the box in the body, Cancel then the primary Test in the footer.
fn render_text_test(ctx: &Context, draw: &Draw<'_>, text: &str) -> Vec<Action> {
    let title = draw.i18n.tr("cu-text-test-title");
    let id = wid(&["text", "test"]);
    let card = get_card_spec(&id, &title, egui::accesskit::Role::Dialog);
    // Test needs text: the body tells the footer whether the box holds some
    let has_text = Cell::new(!text.is_empty());
    let outcome = overlay_card(
        ctx,
        draw.theme,
        &card,
        |ui, _| render_text_test_body(ui, draw, text, (&title, &has_text)),
        |ui, _| render_text_test_buttons(ui, draw, has_text.get()),
    );
    let (edited, value) = outcome.body;
    let (cancel, run) = outcome.foot;
    let mut actions = text_test_actions(edited, cancel, run, value);
    actions.extend(close_on_cancel(outcome.cancelled));
    actions
}

/// The close action of an Escape or a press on the scrim.
fn close_on_cancel(cancelled: bool) -> Option<Action> {
    cancelled.then_some(Action::CloseOverlay)
}

/// The text box; returns whether it was edited and the text.
fn render_text_test_body(
    ui: &mut Ui,
    draw: &Draw<'_>,
    text: &str,
    (label, has_text): (&str, &Cell<bool>),
) -> (bool, String) {
    // The box edits a copy of the text; what was typed goes back to the window as an action
    let mut value = text.to_owned();
    let edited = text_area(
        ui,
        draw.theme,
        &TextAreaSpec {
            id: &wid(&["text", "test", "input"]),
            label,
            hint: "",
            rows: 6,
            read_only: false,
            mono: false,
            enabled: true,
            width: ui.available_width(),
        },
        &mut value,
    )
    .changed();
    // The footer reads this after the body, so Test follows the typing at once
    has_text.set(!value.is_empty());
    (edited, value)
}

/// Cancel then the primary Test, laid out right to left; returns (Cancel pressed, Test pressed).
fn render_text_test_buttons(ui: &mut Ui, draw: &Draw<'_>, has_text: bool) -> (bool, bool) {
    let run = render_dialog_button(
        ui,
        draw,
        &wid(&["text", "test", "run"]),
        "cu-test",
        true,
        has_text,
    );
    let cancel = render_dialog_button(
        ui,
        draw,
        &wid(&["text", "test", "cancel"]),
        "common-cancel",
        false,
        true,
    );
    (cancel, run)
}

/// What the text test dialog asks for: the typed text, a cancel, or the run.
fn text_test_actions(edited: bool, cancel: bool, run: bool, value: String) -> Vec<Action> {
    // Running wins over editing in the same frame; Cancel over both
    if cancel {
        return vec![Action::CloseOverlay];
    }
    // The text is sent along with the run
    if run {
        return vec![Action::TextTestRun(value)];
    }
    // Typing keeps the text in the window
    if edited {
        return vec![Action::TextTestEdit(value)];
    }
    Vec::new()
}

/// S-CU-01a (`custom-uploader-settings.tsx:480`): the sample response, the URL syntax and the live result in the body; Close in the footer.
fn render_syntax(ctx: &Context, draw: &Draw<'_>, response: &str, expression: &str) -> Vec<Action> {
    // The card has no head: the title is its accessible name only
    let title = draw.i18n.tr("cu-syntax-title");
    let id = oid(&[]);
    let card = get_card_spec(&id, &title, egui::accesskit::Role::Dialog);
    let outcome = overlay_card(
        ctx,
        draw.theme,
        &card,
        |ui, _| render_syntax_body(ui, draw, response, expression),
        |ui, _| render_dialog_button(ui, draw, &oid(&["close"]), "common-close", false, true),
    );
    let (edited, response, expression) = outcome.body;
    let mut actions = syntax_actions(edited, outcome.foot, response, expression);
    actions.extend(close_on_cancel(outcome.cancelled));
    actions
}

/// The three boxes; returns whether either box was edited and their texts.
fn render_syntax_body(
    ui: &mut Ui,
    draw: &Draw<'_>,
    response: &str,
    expression: &str,
) -> (bool, String, String) {
    // Sample response, expression, then the live result
    let (mut response, mut expression) = (response.to_owned(), expression.to_owned());
    let response_label = draw.i18n.tr("cu-response-text");
    // Each box has its name over it (`.field`)
    let first = field(ui, draw.theme, &response_label, None, |ui| {
        let spec = TextAreaSpec {
            id: &oid(&["response"]),
            label: &response_label,
            hint: "",
            rows: 8,
            read_only: false,
            mono: true,
            enabled: true,
            width: ui.available_width(),
        };
        text_area(ui, draw.theme, &spec, &mut response).changed()
    });
    let expression_label = draw.i18n.tr("cu-url-syntax");
    let second = field(ui, draw.theme, &expression_label, None, |ui| {
        let spec = TextFieldSpec {
            id: &oid(&["expression"]),
            label: &expression_label,
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: ui.available_width(),
        };
        text_field(ui, draw.theme, &spec, &mut expression).changed()
    });
    render_syntax_result(ui, draw);
    (is_edited(first, second), response, expression)
}

/// The read-only result of the expression over the sample response.
fn render_syntax_result(ui: &mut Ui, draw: &Draw<'_>) {
    let mut result = draw.syntax_result.to_owned();
    let label = draw.i18n.tr("cu-result");
    // The name over the read-only box
    let shown = field(ui, draw.theme, &label, None, |ui| {
        let spec = TextAreaSpec {
            id: &oid(&["result"]),
            label: &label,
            hint: "",
            rows: 4,
            read_only: true,
            mono: true,
            enabled: true,
            width: ui.available_width(),
        };
        text_area(ui, draw.theme, &spec, &mut result)
    });
    // A read-only box still publishes its text, so the result can be read back
    a11y::set_value(ui.ctx(), &shown, draw.syntax_result);
}

/// Whether either box of the overlay was typed in.
fn is_edited(first: bool, second: bool) -> bool {
    first || second
}

/// What the syntax overlay asks for: Close, or the new texts.
fn syntax_actions(edited: bool, close: bool, response: String, expression: String) -> Vec<Action> {
    // Close wins over editing in the same frame
    if close {
        return vec![Action::CloseOverlay];
    }
    // The result is worked out again for the new texts
    if edited {
        return vec![Action::SyntaxEdit { response, expression }];
    }
    Vec::new()
}

/// What a test answered (`custom-uploader-settings.tsx:473`): the link, the errors and the response text in the body; Close in the footer.
fn render_result(ctx: &Context, draw: &Draw<'_>, outcome: &TestOutcome) -> Vec<Action> {
    // The card has no head: the title is its accessible name only
    let title = draw.i18n.tr("cu-result-title");
    let id = wid(&["result", "dialog"]);
    let card = get_card_spec(&id, &title, egui::accesskit::Role::Dialog);
    let shown = overlay_card(
        ctx,
        draw.theme,
        &card,
        |ui, _| render_result_body(ui, draw, outcome),
        |ui, _| render_dialog_button(ui, draw, &wid(&["result", "close"]), "common-close", false, true),
    );
    let mut actions = shown.body;
    actions.extend(shown.foot.then_some(Action::CloseOverlay));
    actions.extend(close_on_cancel(shown.cancelled));
    actions
}

/// The content of the result dialog.
fn render_result_body(ui: &mut Ui, draw: &Draw<'_>, outcome: &TestOutcome) -> Vec<Action> {
    // The link and its buttons, the errors and the response text
    let mut actions = Vec::new();
    render_result_link(ui, draw, &outcome.url);
    actions.extend(render_result_buttons(ui, draw, &outcome.url));
    render_result_errors(ui, draw, &outcome.errors);
    render_result_text(ui, draw, &outcome.response_text);
    actions
}

/// The link of the result, or nothing when there is none.
fn render_result_link(ui: &mut Ui, draw: &Draw<'_>, url: &str) {
    let heading = draw.i18n.tr("cu-result-link");
    let line = ui.label(RichText::new(format!("{heading}: {url}")).monospace());
    a11y::annotate(ui.ctx(), &line, &wid(&["result", "link"]));
}

/// Copy URL and Open URL; both need a link.
fn render_result_buttons(ui: &mut Ui, draw: &Draw<'_>, url: &str) -> Vec<Action> {
    // Both buttons need a link to work on
    ui.horizontal(|ui| {
        let has_url = !url.is_empty();
        let copy = render_dialog_button(
            ui,
            draw,
            &wid(&["result", "copy"]),
            "cu-result-copy",
            false,
            has_url,
        );
        let open = render_dialog_button(
            ui,
            draw,
            &wid(&["result", "open"]),
            "cu-result-open",
            false,
            has_url,
        );
        let mut actions = Vec::new();
        actions.extend(copy.then(|| Action::CopyResult(url.to_owned())));
        actions.extend(open.then(|| Action::OpenResult(url.to_owned())));
        actions
    })
    .inner
}

/// The errors of the test, one line each, in the error colour.
fn render_result_errors(ui: &mut Ui, draw: &Draw<'_>, errors: &[String]) {
    ui.vertical(|ui| {
        a11y::describe_unnamed_ui(ui, egui::accesskit::Role::Group, &wid(&["result", "errors"]));
        // One line per error
        for error in errors {
            ui.label(RichText::new(error).color(draw.theme.palette().error));
        }
    });
}

/// The response text, read-only.
fn render_result_text(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    let mut shown = text.to_owned();
    let label = draw.i18n.tr("cu-result-text");
    let area = text_area(
        ui,
        draw.theme,
        &TextAreaSpec {
            id: &wid(&["result", "body"]),
            label: &label,
            hint: "",
            rows: 10,
            read_only: true,
            mono: true,
            enabled: true,
            width: ui.available_width(),
        },
        &mut shown,
    );
    // A read-only box still publishes its text, so the response can be read back
    a11y::set_value(ui.ctx(), &area, text);
}
