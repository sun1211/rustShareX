//! Draws the prompts S-COM-01..05 and S-DEST-06 into the dialog window (plan R5-06).
//!
//! Original: `MessageBox`, `InputBoxWindow`, `OutputBoxWindow`, `ErrorWindow`, `ParserSelectWindow`. Ported from:
//! `$TS packages/ui-dom/src/dialogs/*`. Decision-free (convention §8): every decision is a pure helper in
//! `prompts`, every drawing step a `render_*` call; a prompt reports a [`PromptEvent`] and nothing else.

use crate::prompts::{
    ErrorAction, ErrorWindowRequest, InputBoxRequest, MessageBoxIcon, MessageBoxRequest, OutputBoxRequest,
    ParserSelectRequest, Prompt, PromptAnswer, PromptId, PromptKind, SelectBoxRequest, get_dialog_answer,
    get_error_actions, get_escape_answer, get_parser_select_options,
};
use eframe::egui::{self, Color32, Key, Response, Ui, accesskit};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::{self, Icon};
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, TextAreaSpec, TextFieldSpec, TextKind, button, button_min_width, measure_button_width,
    text_area, text_field, window_frame,
};

/// Width of the prompt's content in points.
const CONTENT_WIDTH: f32 = 440.0;

/// What drawing a prompt reports.
#[derive(Clone, Debug, PartialEq)]
pub enum PromptEvent {
    /// The user answered.
    Answer(PromptAnswer),
    /// The user asked to copy this text; the prompt stays open.
    Copy(String),
}

/// The window title of a prompt, which is also the dialog's accessible name.
pub fn get_prompt_title(i18n: &I18n, kind: &PromptKind) -> String {
    let app = i18n.tr("app.name");
    // "ShareX - {title}" for the boxes that have a title of their own
    let prefixed = |title: String| format!("{app} - {title}");
    // Each prompt kind has its own title
    match kind {
        PromptKind::Message(r) => r.caption.clone().unwrap_or(app),
        PromptKind::Input(r) => prefixed(r.title.clone().unwrap_or_else(|| i18n.tr("dialog.input.title"))),
        PromptKind::Output(r) => prefixed(r.title.clone().unwrap_or_else(|| i18n.tr("dialog.output.title"))),
        PromptKind::Error(_) => prefixed(i18n.tr("dialog.error.title")),
        PromptKind::Select(r) => r.title.clone(),
        PromptKind::ParserSelect(_) => prefixed(i18n.tr("dialog.parserSelect.title")),
    }
}

/// The icon and colour of a message box tile; `None` for a plain message.
pub fn get_icon_look(theme: &Theme, icon: MessageBoxIcon) -> Option<(Icon, Color32)> {
    let p = theme.palette();
    // One tile per kind
    match icon {
        MessageBoxIcon::None => None,
        MessageBoxIcon::Error => Some((Icon::CircleX, p.error)),
        MessageBoxIcon::Warning => Some((Icon::TriangleAlert, p.warning)),
        MessageBoxIcon::Question => Some((Icon::CircleHelp, p.info)),
        MessageBoxIcon::Information => Some((Icon::Info, p.info)),
    }
}

/// The stable id of control `part` of screen `screen` (`s-com-01` + `yes` is `s-com-01-yes`).
pub fn get_control_id(screen: &str, part: &str) -> String {
    format!("{screen}-{part}")
}

/// Draws the prompt and reports what the user did this frame.
pub fn render_prompt(ui: &mut Ui, theme: &Theme, i18n: &I18n, prompt: &Prompt) -> Option<PromptEvent> {
    let escape = get_escape_answer(&prompt.kind);
    let title = get_prompt_title(i18n, &prompt.kind);
    // The frame owns focus, the Tab trap and Esc; a prompt without an Esc answer is not dismissable
    let outcome = window_frame(ui, prompt.kind.screen_id(), &title, escape.is_some(), |ui| {
        render_prompt_body(ui, theme, i18n, prompt)
    });
    let dismissed = escape.map(PromptEvent::Answer);
    get_dialog_answer(outcome.inner, outcome.cancelled, dismissed)
}

/// Draws the body of the prompt kind that is asked.
fn render_prompt_body(ui: &mut Ui, theme: &Theme, i18n: &I18n, prompt: &Prompt) -> Option<PromptEvent> {
    // One arm, one render call
    match &prompt.kind {
        PromptKind::Message(r) => render_message_box(ui, theme, i18n, prompt.id, r),
        PromptKind::Input(r) => render_input_box(ui, theme, i18n, prompt.id, r),
        PromptKind::Output(r) => render_output_box(ui, theme, i18n, r),
        PromptKind::Error(r) => render_error_window(ui, theme, i18n, r),
        PromptKind::Select(r) => render_select_box(ui, theme, prompt.id, r),
        PromptKind::ParserSelect(r) => render_parser_select(ui, theme, prompt.id, r),
    }
}

/// Asks for the keyboard focus on `response` until it has it once; a window's first (sizing) frame cannot take
/// the focus, so a single request would be lost.
fn render_focus_once(ui: &Ui, response: &Response, wanted: bool, prompt: PromptId, slot: &str) {
    let key = egui::Id::unique(("sx-prompt-focus", prompt.0, slot));
    let done = ui.data_mut(|d| d.get_temp_mut_or_insert_with(key, || false).to_owned());
    // Once the control has had the focus the user owns it
    if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, true));
    }
    // Only the control that wants it, and only until it got it
    if wanted && !done {
        response.request_focus();
    }
}

/// A button of a prompt; true when clicked. `focus` puts the keyboard focus on it when the prompt opens.
fn render_choice(
    ui: &mut Ui,
    theme: &Theme,
    prompt: PromptId,
    id: &str,
    label: &str,
    primary: bool,
    min_width: f32,
) -> bool {
    let response = button_min_width(
        ui,
        theme,
        id,
        label,
        ButtonVariant::Default,
        primary,
        true,
        min_width,
    );
    // The primary button is the one that has the focus when the prompt opens
    render_focus_once(ui, &response, primary, prompt, id);
    response.clicked()
}

/// A selectable, wrapped text line published under `id`.
fn render_text(ui: &mut Ui, id: &str, text: &str) {
    let response = ui.add(egui::Label::new(text).selectable(true));
    a11y::set_label(ui.ctx(), &response, text);
    a11y::annotate(ui.ctx(), &response, id);
}

/// The icon tile of a message box.
fn render_icon_tile(ui: &mut Ui, id: &str, icon: MessageBoxIcon, look: (Icon, Color32)) {
    let response = icons::show(ui, look.0, 32.0, look.1);
    // The tile is an image named after its kind
    response.widget_info(|| egui::WidgetInfo::labeled(accesskit::Role::Image, true, icon.slug()));
    a11y::annotate(ui.ctx(), &response, id);
}

/// S-COM-01.
fn render_message_box(
    ui: &mut Ui,
    theme: &Theme,
    i18n: &I18n,
    prompt: PromptId,
    request: &MessageBoxRequest,
) -> Option<PromptEvent> {
    let screen = "s-com-01";
    ui.set_width(CONTENT_WIDTH);
    // Tile and message side by side
    ui.horizontal(|ui| {
        // A plain message has no tile
        if let Some(look) = get_icon_look(theme, request.icon) {
            render_icon_tile(ui, &get_control_id(screen, "icon"), request.icon, look);
        }
        render_text(ui, &get_control_id(screen, "message"), &request.message);
    });
    ui.add_space(12.0);
    let mut pressed = None;
    // The buttons left to right; the default one is primary and focused
    ui.horizontal(|ui| {
        // One button per result of the set, in order
        for (index, result) in request.buttons.results().iter().enumerate() {
            let id = get_control_id(screen, result.slug());
            let clicked = render_choice(
                ui,
                theme,
                prompt,
                &id,
                &i18n.tr(result.label_key()),
                index == request.default_index(),
                0.0,
            );
            pressed = pressed.or(clicked.then_some(*result));
        }
    });
    pressed.map(|r| PromptEvent::Answer(PromptAnswer::Message(r)))
}

/// S-COM-02.
fn render_input_box(
    ui: &mut Ui,
    theme: &Theme,
    i18n: &I18n,
    prompt: PromptId,
    request: &InputBoxRequest,
) -> Option<PromptEvent> {
    let screen = "s-com-02";
    ui.set_width(CONTENT_WIDTH);
    // The message line is optional
    if let Some(message) = &request.message {
        render_text(ui, &get_control_id(screen, "message"), message);
    }
    // The text lives in egui memory, keyed by the prompt, so a re-ask starts from its own initial text
    let key = egui::Id::unique(("sx-prompt-text", prompt.0));
    let mut text = ui.data_mut(|d| {
        d.get_temp_mut_or_insert_with(key, || request.initial.clone())
            .clone()
    });
    let spec = TextFieldSpec {
        id: &get_control_id(screen, "text"),
        label: &i18n.tr("dialog.input.title"),
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: CONTENT_WIDTH,
    };
    let field = text_field(ui, theme, &spec, &mut text);
    render_focus_once(ui, &field, true, prompt, "text");
    // Enter in the field confirms like OK
    let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    ui.data_mut(|d| d.insert_temp(key, text.clone()));
    ui.add_space(12.0);
    let ok_label = request.ok_label.clone().unwrap_or_else(|| i18n.tr("common.ok"));
    let cancel_label = request
        .cancel_label
        .clone()
        .unwrap_or_else(|| i18n.tr("common.cancel"));
    let mut answer = entered.then(|| PromptAnswer::Input(Some(text.clone())));
    ui.horizontal(|ui| {
        let ok = render_choice(
            ui,
            theme,
            prompt,
            &get_control_id(screen, "ok"),
            &ok_label,
            false,
            0.0,
        );
        let cancel = render_choice(
            ui,
            theme,
            prompt,
            &get_control_id(screen, "cancel"),
            &cancel_label,
            false,
            0.0,
        );
        answer = answer
            .clone()
            .or(ok.then(|| PromptAnswer::Input(Some(text.clone()))))
            .or(cancel.then_some(PromptAnswer::Input(None)));
    });
    answer.map(PromptEvent::Answer)
}

/// S-COM-03.
fn render_output_box(
    ui: &mut Ui,
    theme: &Theme,
    i18n: &I18n,
    request: &OutputBoxRequest,
) -> Option<PromptEvent> {
    let screen = "s-com-03";
    ui.set_width(CONTENT_WIDTH);
    // Read-only monospace text; the copy is edited nowhere
    let mut text = request.text.clone();
    let spec = TextAreaSpec {
        id: &get_control_id(screen, "text"),
        label: &i18n.tr("dialog.output.title"),
        hint: "",
        rows: 10,
        read_only: true,
        mono: true,
        enabled: true,
        width: CONTENT_WIDTH,
    };
    text_area(ui, theme, &spec, &mut text);
    ui.add_space(12.0);
    let mut event = None;
    ui.horizontal(|ui| {
        let copy = button(
            ui,
            theme,
            &get_control_id(screen, "copy"),
            &i18n.tr("common.copyAll"),
            ButtonVariant::Default,
            false,
            true,
        );
        let close = button(
            ui,
            theme,
            &get_control_id(screen, "close"),
            &i18n.tr("common.close"),
            ButtonVariant::Default,
            true,
            true,
        );
        event = copy
            .clicked()
            .then(|| PromptEvent::Copy(request.text.clone()))
            .or(close
                .clicked()
                .then_some(PromptEvent::Answer(PromptAnswer::Output)));
    });
    event
}

/// S-COM-04.
fn render_error_window(
    ui: &mut Ui,
    theme: &Theme,
    i18n: &I18n,
    request: &ErrorWindowRequest,
) -> Option<PromptEvent> {
    let screen = "s-com-04";
    ui.set_width(CONTENT_WIDTH);
    // Heading, the message and the (redacted) details
    let heading_text = i18n.tr("dialog.error.heading");
    let heading = ui.heading(&heading_text);
    a11y::set_label(ui.ctx(), &heading, &heading_text);
    a11y::annotate(ui.ctx(), &heading, &get_control_id(screen, "heading"));
    render_text(ui, &get_control_id(screen, "message"), &request.message);
    let mut details = request.details.clone();
    let spec = TextAreaSpec {
        id: &get_control_id(screen, "details"),
        label: &i18n.tr("dialog.error.heading"),
        hint: "",
        rows: 6,
        read_only: true,
        mono: true,
        enabled: true,
        width: CONTENT_WIDTH,
    };
    text_area(ui, theme, &spec, &mut details);
    ui.add_space(12.0);
    let mut pressed: Option<ErrorAction> = None;
    // The buttons the request allows, in order
    ui.horizontal(|ui| {
        // One button per action, in the original order
        for action in get_error_actions(request) {
            let id = get_control_id(screen, action.slug());
            let clicked = button(
                ui,
                theme,
                &id,
                &i18n.tr(action.label_key()),
                ButtonVariant::Default,
                false,
                true,
            )
            .clicked();
            pressed = pressed.or(clicked.then_some(action));
        }
    });
    pressed.map(|a| PromptEvent::Answer(PromptAnswer::Error(a)))
}

/// S-COM-05.
fn render_select_box(
    ui: &mut Ui,
    theme: &Theme,
    prompt: PromptId,
    request: &SelectBoxRequest,
) -> Option<PromptEvent> {
    let screen = "s-com-05";
    ui.set_width(CONTENT_WIDTH);
    // The optional message line, then one full-width button per option
    if let Some(message) = &request.message {
        render_text(ui, &get_control_id(screen, "message"), message);
    }
    let mut chosen = None;
    // One full-width button per option
    for (index, option) in request.options.iter().enumerate() {
        let id = get_control_id(screen, &format!("opt-{index}"));
        let clicked = render_choice(ui, theme, prompt, &id, &option.label, index == 0, CONTENT_WIDTH);
        chosen = chosen.or(clicked.then(|| option.id.clone()));
    }
    chosen.map(|id| PromptEvent::Answer(PromptAnswer::Select(Some(id))))
}

/// S-DEST-06.
fn render_parser_select(
    ui: &mut Ui,
    theme: &Theme,
    prompt: PromptId,
    request: &ParserSelectRequest,
) -> Option<PromptEvent> {
    let screen = "s-dest-06";
    let shown = get_parser_select_options(&request.options);
    // Every button is as wide as the widest label
    let width = shown
        .iter()
        .map(|(_, text)| measure_button_width(ui, text))
        .fold(0.0, f32::max);
    let mut chosen = None;
    // Columns of ten flow to the right
    ui.horizontal_top(|ui| {
        // One column per chunk of ten options
        for (column, options) in shown
            .chunks(crate::prompts::PARSER_SELECT_COLUMN_SIZE)
            .enumerate()
        {
            ui.vertical(|ui| {
                // The buttons of one column, top to bottom
                for (position, (index, text)) in options.iter().enumerate() {
                    let id = get_control_id(screen, &index.to_string());
                    let first = column == 0 && position == 0;
                    let clicked = render_choice(ui, theme, prompt, &id, text, first, width);
                    chosen = chosen.take().or(clicked.then(|| (*text).to_owned()));
                }
            });
        }
    });
    chosen.map(|text| PromptEvent::Answer(PromptAnswer::ParserSelect(Some(text))))
}
