//! Draws the prompts S-COM-01..05, S-DEST-03, S-DEST-04, S-DEST-06 and S-NEW-10 into the dialog window (plan R5-06, C4).
//!
//! Original: `MessageBox`, `InputBoxWindow`, `OutputBoxWindow`, `ErrorWindow`, `ParserSelectWindow`, `EmailWindow`,
//! `YouTubeVideoOptionsWindow`. Ported from: `$TS packages/ui-dom/src/dialogs/*`, `upload/option-windows.tsx`,
//! `upload/server-trust-prompt.tsx`. Decision-free (convention §8): every decision is a pure helper in
//! `prompts`, every drawing step a `render_*` call; a prompt reports a [`PromptEvent`] and nothing else.

use crate::prompts::{
    EmailValues, ErrorAction, ErrorWindowRequest, InputBoxRequest, MessageBoxIcon, MessageBoxRequest,
    OutputBoxRequest, ParserSelectRequest, Prompt, PromptAnswer, PromptId, PromptKind, SelectBoxRequest,
    ServerTrustRequest, TrustKind, YoutubeValues, can_send_email, get_dialog_answer, get_error_actions,
    get_escape_answer, get_parser_select_options, get_visibility_after, get_visibility_index,
};
use eframe::egui::{self, Key, Response, Ui};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, DialogHead, DialogWindowSpec, HeadTile, SelectOption, SelectSpec,
    TextAreaSpec, TextFieldSpec, TextKind, TileTone, button_ex, button_min_width, dialog_window, field,
    measure_button_ex, measure_button_width, mono_box, select, text_area, text_field,
};

/// The least height of the error details (`.sx-error-details { min-height: 200px }`).
const ERROR_DETAILS_MIN: f32 = 200.0;

/// The margin around the text of the output box (`.sx-output-text { margin: 16px }`).
const OUTPUT_MARGIN: i8 = 16;

/// The space between two footer buttons (`.dlg-foot { gap: 8px }`).
const FOOTER_GAP: f32 = 8.0;

/// The line height of the design's body text (`--sx-text-body-line`).
const BODY_LINE: f32 = 18.0;

/// The space between two option buttons of the select box (`.v.g6`).
const OPTION_GAP: f32 = 6.0;

/// Width of the label column of the facts grid (`.kv { grid-template-columns: 180px 1fr }`).
const FACTS_LABEL_WIDTH: f32 = 180.0;

/// Space between the columns of the facts grid (`.kv { gap: 6px 14px }`).
const FACTS_GAP_X: f32 = 14.0;

/// Space between the rows of the facts grid.
const FACTS_GAP_Y: f32 = 6.0;

/// Height of a facts row: the 13 px label and the 12 px mono value share a baseline, which makes the row 19.7 px high (old picture `s-new-10`:
/// the rows are 25.7 px apart with the 6 px gap).
const FACTS_ROW: f32 = 19.7;

/// The margin above the facts grid: a `dl` has `margin: 1em 0` of the 13 px text, and the margin of a flex item does not collapse.
const FACTS_MARGIN_TOP: i8 = 13;

/// Width of the visibility select of the YouTube window (`<Select width="md">`).
const SELECT_WIDTH: f32 = 170.0;

/// The placeholder of the address field: an example address, not a text to translate (`$TS` writes it the same way).
const EMAIL_EXAMPLE: &str = "name@example.com";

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
        PromptKind::Email(_) => prefixed(i18n.tr("dialog.email.title")),
        PromptKind::Youtube(_) => prefixed(i18n.tr("dialog.youtube.title")),
        PromptKind::ServerTrust(_) => prefixed(i18n.tr("dialog.trust.title")),
    }
}

/// The glyph and tint of a message box tile; `None` for a plain message (`ICONS` of `message-box.tsx`).
fn get_message_tile(icon: MessageBoxIcon) -> Option<(Icon, TileTone)> {
    // One tile per kind
    match icon {
        MessageBoxIcon::None => None,
        MessageBoxIcon::Error => Some((Icon::CircleX, TileTone::Error)),
        MessageBoxIcon::Warning => Some((Icon::TriangleAlert, TileTone::Warning)),
        MessageBoxIcon::Question => Some((Icon::CircleHelp, TileTone::Accent)),
        MessageBoxIcon::Information => Some((Icon::Info, TileTone::Accent)),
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
    // The OS close button of the window counts as Esc (an uploader waits for the answer, so a closed window must answer)
    let closed = render_close_request(ui.ctx());
    // The frame owns focus, the Tab trap and Esc; a prompt without an Esc answer is not dismissable
    let (inner, escaped) = render_prompt_frame(ui, theme, i18n, prompt, (&title, escape.is_some()));
    let dismissed = escape.map(PromptEvent::Answer);
    let cancelled = escaped || closed;
    get_dialog_answer(inner, cancelled, dismissed)
}

/// Draws the prompt inside its window's frame; returns what the user did and whether Esc cancelled. Every kind is a dialog window
/// (`dialog_window`) with its own head, body and footer.
fn render_prompt_frame(
    ui: &mut Ui,
    theme: &Theme,
    i18n: &I18n,
    prompt: &Prompt,
    (title, dismissable): (&str, bool),
) -> (Option<PromptEvent>, bool) {
    // One arm, one render call
    match &prompt.kind {
        PromptKind::Select(r) => render_select_window(ui, theme, prompt.id, (title, r)),
        PromptKind::Message(r) => {
            render_message_window(ui, theme, (i18n, prompt.id), (title, dismissable), r)
        }
        PromptKind::Input(r) => render_input_window(ui, theme, (i18n, prompt.id), (title, dismissable), r),
        PromptKind::Output(r) => render_output_window(ui, theme, (i18n, prompt.id), (title, dismissable), r),
        PromptKind::Error(r) => render_error_window(ui, theme, (i18n, prompt.id), (title, dismissable), r),
        PromptKind::ParserSelect(r) => {
            render_parser_select_window(ui, theme, (i18n, prompt.id), (title, dismissable), r)
        }
        PromptKind::Email(r) => render_email_window(ui, theme, (i18n, prompt.id), (title, dismissable), r),
        PromptKind::Youtube(r) => {
            render_youtube_window(ui, theme, (i18n, prompt.id), (title, dismissable), r)
        }
        PromptKind::ServerTrust(r) => {
            render_server_trust_window(ui, theme, (i18n, prompt.id), (title, dismissable), r)
        }
    }
}

/// Reports whether the OS close button was pressed, and keeps the native window: the shell hides it again once the prompt
/// is answered (a window that was destroyed could not be created again while the main window is hidden in the tray).
fn render_close_request(ctx: &egui::Context) -> bool {
    let requested = ctx.input(|i| i.viewport().close_requested());
    // The window stays; the answer (or, for a prompt that must be answered, nothing) decides what happens next
    if requested {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
    }
    requested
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

/// Selects all of `text` in the edit `response` until the edit has had the focus once, so the first typing replaces a
/// pre-filled value; a click or typing after that behaves as usual.
// Original: InputBoxWindow.OnOpened (InputTextBox.Focus(), then SelectAll())
fn render_select_all_once(ui: &Ui, response: &Response, text: &str, prompt: PromptId, slot: &str) {
    let key = egui::Id::unique(("sx-prompt-select", prompt.0, slot));
    let done = ui.data_mut(|d| d.get_temp_mut_or_insert_with(key, || false).to_owned());
    let focused = response.has_focus();
    // Once the edit has had the focus the user owns the selection
    if focused {
        ui.data_mut(|d| d.insert_temp(key, true));
    }
    // Only the frames before the focus landed select: `render_focus_once` asks for it in each of them
    if done || focused {
        return;
    }
    // An edit without the focus drops its selection every frame, so the selection is stored in the frame that asks for
    // the focus: the next frame has both and the edit keeps it
    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), response.id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::select_all_str(text)));
    state.store(ui.ctx(), response.id);
}

/// A button of a prompt; true when clicked. `focus` puts the keyboard focus on it when the prompt opens; `primary` draws it as
/// the accent button.
fn render_choice(
    ui: &mut Ui,
    theme: &Theme,
    prompt: PromptId,
    id: &str,
    label: &str,
    (focus, primary): (bool, bool),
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
    // The button that wants it has the focus when the prompt opens
    render_focus_once(ui, &response, focus, prompt, id);
    response.clicked()
}

/// A selectable, wrapped text of the body (13 px on the 18 px body line, text colour) published under `id`.
fn render_text(ui: &mut Ui, id: &str, text: &str) {
    let line = egui::RichText::new(text).line_height(Some(BODY_LINE));
    let response = ui.add(egui::Label::new(line).selectable(true));
    a11y::set_label(ui.ctx(), &response, text);
    a11y::annotate(ui.ctx(), &response, id);
}

/// A selectable, wrapped text line in the secondary colour (`.muted`) published under `id`.
fn render_muted_text(ui: &mut Ui, theme: &Theme, id: &str, text: &str) {
    let ink = theme.palette().text_secondary;
    // The body text of the design is 13 px on an 18 px line (`--sx-text-body-line`)
    let line = egui::RichText::new(text).color(ink).line_height(Some(BODY_LINE));
    let response = ui.add(egui::Label::new(line).selectable(true));
    a11y::set_label(ui.ctx(), &response, text);
    a11y::annotate(ui.ctx(), &response, id);
}

/// A selectable, wrapped text line in semibold (`<b>`: 600) published under `id`.
fn render_bold_text(ui: &mut Ui, id: &str, text: &str) {
    // The body text of the design is 13 px on an 18 px line, bold is the 600 weight
    let line = egui::RichText::new(text)
        .font(sx_ui_kit::fonts::font(13.0, 600))
        .line_height(Some(BODY_LINE));
    let response = ui.add(egui::Label::new(line).selectable(true));
    a11y::set_label(ui.ctx(), &response, text);
    a11y::annotate(ui.ctx(), &response, id);
}

/// One answer of a dialog window's footer.
struct FooterAnswer {
    /// Stable `s-…` id of the button.
    id: String,
    /// Visible text and accessible name.
    label: String,
    /// Glyph in front of the label.
    icon: Option<Icon>,
    /// The button's look (`.btn`, or `.btn.danger.solid` for the answer that quits).
    variant: ButtonVariant,
    /// Drawn as the accent button.
    primary: bool,
    /// Whether it can be pressed (Send needs an address).
    enabled: bool,
    /// Takes the keyboard focus when the dialog opens.
    focus: bool,
}

/// The spec of the button of a footer answer.
fn get_footer_button(answer: &FooterAnswer) -> ButtonSpec<'_> {
    ButtonSpec {
        id: &answer.id,
        label: &answer.label,
        icon: answer.icon,
        hint: None,
        variant: answer.variant,
        active: answer.primary,
        enabled: answer.enabled,
        height: H_MD,
    }
}

/// Draws the answers of a footer in screen order, left to right (the primary answer last), so that the accessibility tree reads them in
/// the order they are seen; the row starts where it must to end at the right padding. Returns the index of the pressed one.
fn render_footer(ui: &mut Ui, theme: &Theme, prompt: PromptId, answers: &[FooterAnswer]) -> Option<usize> {
    // The row's width first: the buttons and the 8 px between them
    let gaps = FOOTER_GAP * answers.len().saturating_sub(1) as f32;
    let width = gaps
        + answers
            .iter()
            .map(|answer| measure_button_ex(ui, &get_footer_button(answer)))
            .sum::<f32>();
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        // The room before the first button pushes the row to the right edge
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space((ui.available_width() - width).max(0.0));
        let mut pressed = None;
        // Left to right: the first answer of the list is the left-most button
        for (index, answer) in answers.iter().enumerate() {
            let response = button_ex(ui, theme, &get_footer_button(answer));
            // The button that wants it has the focus when the dialog opens
            render_focus_once(ui, &response, answer.focus, prompt, &answer.id);
            pressed = pressed.or(response.clicked().then_some(index));
            ui.add_space(FOOTER_GAP);
        }
        pressed
    })
    .inner
}

/// S-COM-01: the message is the head's text (with the kind's tile), the footer holds the buttons of the set in their order, the default
/// one primary and focused (`message-box.tsx`).
fn render_message_window(
    ui: &mut Ui,
    theme: &Theme,
    (i18n, prompt): (&I18n, PromptId),
    (title, dismissable): (&str, bool),
    request: &MessageBoxRequest,
) -> (Option<PromptEvent>, bool) {
    let screen = "s-com-01";
    let (text_id, icon_id) = (get_control_id(screen, "message"), get_control_id(screen, "icon"));
    let results = request.buttons.results();
    let spec = DialogWindowSpec {
        id: screen,
        title,
        head: Some(DialogHead {
            text: &request.message,
            text_id: Some(&text_id),
            subtitle: None,
            tile: get_message_tile(request.icon).map(|(icon, tone)| HeadTile {
                icon,
                tone,
                id: Some(&icon_id),
                label: request.icon.slug(),
            }),
        }),
        dismissable,
        footer: true,
    };
    // One answer per result of the set, in order; the default one is primary and focused
    let answers: Vec<FooterAnswer> = results
        .iter()
        .enumerate()
        .map(|(index, result)| FooterAnswer {
            id: get_control_id(screen, result.slug()),
            label: i18n.tr(result.label_key()),
            icon: None,
            variant: ButtonVariant::Default,
            primary: index == request.default_index(),
            enabled: true,
            focus: index == request.default_index(),
        })
        .collect();
    let outcome = dialog_window(
        ui,
        theme,
        &spec,
        |_, _| (),
        |ui, _| render_footer(ui, theme, prompt, &answers),
    );
    let result = outcome
        .foot
        .flatten()
        .and_then(|index| results.get(index).copied());
    (
        result.map(|r| PromptEvent::Answer(PromptAnswer::Message(r))),
        outcome.cancelled,
    )
}

/// The answer an input box gives: Enter in the field or OK answers with the text, Cancel with none; nothing yet otherwise.
/// `pressed` is the index of the footer button (0 Cancel, 1 OK).
fn get_input_answer(text: String, entered: bool, pressed: Option<usize>) -> Option<PromptAnswer> {
    // Enter confirms like OK; then the pressed button decides
    match (entered, pressed) {
        (true, _) | (false, Some(1)) => Some(PromptAnswer::Input(Some(text))),
        (false, Some(_)) => Some(PromptAnswer::Input(None)),
        (false, None) => None,
    }
}

/// S-COM-02: the optional muted message and the text field fill the body, the footer holds *Cancel* then *OK* (primary).
fn render_input_window(
    ui: &mut Ui,
    theme: &Theme,
    (i18n, prompt): (&I18n, PromptId),
    (title, dismissable): (&str, bool),
    request: &InputBoxRequest,
) -> (Option<PromptEvent>, bool) {
    let screen = "s-com-02";
    let spec = DialogWindowSpec {
        id: screen,
        title,
        head: None,
        dismissable,
        footer: true,
    };
    // Cancel on the left, OK (primary) on the right; the field keeps the focus
    let answers = [
        FooterAnswer {
            id: get_control_id(screen, "cancel"),
            label: request
                .cancel_label
                .clone()
                .unwrap_or_else(|| i18n.tr("common.cancel")),
            icon: None,
            variant: ButtonVariant::Default,
            primary: false,
            enabled: true,
            focus: false,
        },
        FooterAnswer {
            id: get_control_id(screen, "ok"),
            label: request.ok_label.clone().unwrap_or_else(|| i18n.tr("common.ok")),
            icon: None,
            variant: ButtonVariant::Default,
            primary: true,
            enabled: true,
            focus: false,
        },
    ];
    let outcome = dialog_window(
        ui,
        theme,
        &spec,
        |ui, _| render_input_body(ui, theme, i18n, prompt, request),
        |ui, _| render_footer(ui, theme, prompt, &answers),
    );
    let (text, entered) = outcome.body;
    let answer = get_input_answer(text, entered, outcome.foot.flatten());
    (answer.map(PromptEvent::Answer), outcome.cancelled)
}

/// The body of the input box; returns the text and whether Enter confirmed it.
fn render_input_body(
    ui: &mut Ui,
    theme: &Theme,
    i18n: &I18n,
    prompt: PromptId,
    request: &InputBoxRequest,
) -> (String, bool) {
    let screen = "s-com-02";
    // The message line is optional
    if let Some(message) = &request.message {
        render_muted_text(ui, theme, &get_control_id(screen, "message"), message);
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
        width: ui.available_width(),
    };
    let field = text_field(ui, theme, &spec, &mut text);
    // The default value is selected when the box opens (Original: InputBoxWindow.OnOpened); this comes before the focus
    // request, because `has_focus` answers true as soon as the request is made
    render_select_all_once(ui, &field, &text, prompt, "text");
    render_focus_once(ui, &field, true, prompt, "text");
    // Enter in the field confirms like OK
    let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    ui.data_mut(|d| d.insert_temp(key, text.clone()));
    (text, entered)
}

/// S-COM-03: the read-only monospace text fills the body, the footer holds *Copy all* (copy icon) and *Close* (primary).
fn render_output_window(
    ui: &mut Ui,
    theme: &Theme,
    (i18n, prompt): (&I18n, PromptId),
    (title, dismissable): (&str, bool),
    request: &OutputBoxRequest,
) -> (Option<PromptEvent>, bool) {
    let screen = "s-com-03";
    let spec = DialogWindowSpec {
        id: screen,
        title,
        head: None,
        dismissable,
        footer: true,
    };
    let answers = [
        FooterAnswer {
            id: get_control_id(screen, "copy"),
            label: i18n.tr("common.copyAll"),
            icon: Some(Icon::Copy),
            variant: ButtonVariant::Default,
            primary: false,
            enabled: true,
            focus: false,
        },
        FooterAnswer {
            id: get_control_id(screen, "close"),
            label: i18n.tr("common.close"),
            icon: None,
            variant: ButtonVariant::Default,
            primary: true,
            enabled: true,
            focus: false,
        },
    ];
    let outcome = dialog_window(
        ui,
        theme,
        &spec,
        |ui, _| render_output_text(ui, theme, i18n, request),
        |ui, _| render_footer(ui, theme, prompt, &answers),
    );
    // Copy all leaves the box open, Close answers
    let event = match outcome.foot.flatten() {
        Some(0) => Some(PromptEvent::Copy(request.text.clone())),
        Some(_) => Some(PromptEvent::Answer(PromptAnswer::Output)),
        None => None,
    };
    (event, outcome.cancelled)
}

/// The text of the output box: the old `.mono-box`, as tall as the body leaves room for, 16 px from the body's edges
/// (`.sx-output-text { flex: 1; margin: 16px }`).
fn render_output_text(ui: &mut Ui, theme: &Theme, i18n: &I18n, request: &OutputBoxRequest) {
    // The margin comes off the room the box gets, so the box keeps its size inside it
    egui::Frame::NONE
        .outer_margin(egui::Margin::same(OUTPUT_MARGIN))
        .show(ui, |ui| {
            let size = (ui.available_width(), ui.available_height());
            mono_box(
                ui,
                theme,
                (
                    &get_control_id("s-com-03", "text"),
                    &i18n.tr("dialog.output.title"),
                ),
                size,
                &request.text,
            );
        });
}

/// The tint of the error window's head tile: red for an unhandled exception, amber for a handled error (`getHeadTone`).
fn get_error_tone(unhandled: bool) -> TileTone {
    // Unhandled is the severe one
    if unhandled {
        TileTone::Error
    } else {
        TileTone::Warning
    }
}

/// The glyph in front of an error action: only the two support actions have one (`renderActionIcon`).
fn get_error_icon(action: ErrorAction) -> Option<Icon> {
    // One glyph per support action
    match action {
        ErrorAction::SendBugReport => Some(Icon::Bug),
        ErrorAction::OpenLog => Some(Icon::FileText),
        ErrorAction::Continue | ErrorAction::Quit | ErrorAction::Ok => None,
    }
}

/// The look of an error action: OK is primary for a handled error, Quit is the red solid button, the others are plain
/// (`getVariant`).
fn get_error_variant(action: ErrorAction) -> ButtonVariant {
    // Quitting the app is the destructive answer
    match action {
        ErrorAction::Quit => ButtonVariant::DangerSolid,
        ErrorAction::SendBugReport | ErrorAction::OpenLog | ErrorAction::Continue | ErrorAction::Ok => {
            ButtonVariant::Default
        }
    }
}

/// S-COM-04: the head holds the tile, the heading and the hint; the body the bold message with a small warning glyph and the details in a
/// mono box that fills the rest; the footer the actions the request allows, in the original order (`error-window.tsx`).
fn render_error_window(
    ui: &mut Ui,
    theme: &Theme,
    (i18n, prompt): (&I18n, PromptId),
    (title, dismissable): (&str, bool),
    request: &ErrorWindowRequest,
) -> (Option<PromptEvent>, bool) {
    let screen = "s-com-04";
    let (heading, hint) = (i18n.tr("dialog.error.heading"), i18n.tr("dialog.error.hint"));
    let (heading_id, icon_id) = (get_control_id(screen, "heading"), get_control_id(screen, "icon"));
    let spec = DialogWindowSpec {
        id: screen,
        title,
        head: Some(DialogHead {
            text: &heading,
            text_id: Some(&heading_id),
            subtitle: Some(&hint),
            tile: Some(HeadTile {
                icon: Icon::TriangleAlert,
                tone: get_error_tone(request.unhandled),
                id: Some(&icon_id),
                label: "triangle-alert",
            }),
        }),
        dismissable,
        footer: true,
    };
    // One answer per action the request allows, in the original order
    let actions = get_error_actions(request);
    let answers: Vec<FooterAnswer> = actions
        .iter()
        .map(|action| FooterAnswer {
            id: get_control_id(screen, action.slug()),
            label: i18n.tr(action.label_key()),
            icon: get_error_icon(*action),
            variant: get_error_variant(*action),
            primary: *action == ErrorAction::Ok,
            enabled: true,
            focus: false,
        })
        .collect();
    let outcome = dialog_window(
        ui,
        theme,
        &spec,
        |ui, _| render_error_body(ui, theme, i18n, request),
        |ui, _| render_footer(ui, theme, prompt, &answers),
    );
    let pressed = outcome
        .foot
        .flatten()
        .and_then(|index| actions.get(index).copied());
    (
        pressed.map(|action| PromptEvent::Answer(PromptAnswer::Error(action))),
        outcome.cancelled,
    )
}

/// The body of the error window: the message line (a small red warning glyph and the message in bold), then the details.
fn render_error_body(ui: &mut Ui, theme: &Theme, i18n: &I18n, request: &ErrorWindowRequest) {
    let screen = "s-com-04";
    // The message line: glyph and text 8 px apart (`.h.g8`), one 18 px line high (a row is as high as a control unless told)
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = BODY_LINE;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add(Icon::TriangleAlert.image(16.0).tint(theme.palette().error));
            render_bold_text(ui, &get_control_id(screen, "message"), &request.message);
        });
    });
    // The details fill what is left (`.sx-error-details { flex: 1; min-height: 200px }`)
    let size = (ui.available_width(), ui.available_height().max(ERROR_DETAILS_MIN));
    mono_box(
        ui,
        theme,
        (
            &get_control_id(screen, "details"),
            &i18n.tr("dialog.error.heading"),
        ),
        size,
        &request.details,
    );
}

/// S-COM-05: a dialog window with the list tile and the request's title in its head and the options in the body (`select-box.tsx`).
fn render_select_window(
    ui: &mut Ui,
    theme: &Theme,
    prompt: PromptId,
    (title, request): (&str, &SelectBoxRequest),
) -> (Option<PromptEvent>, bool) {
    let spec = DialogWindowSpec {
        id: "s-com-05",
        title,
        head: Some(DialogHead {
            text: title,
            text_id: None,
            subtitle: None,
            tile: Some(HeadTile {
                icon: Icon::List,
                tone: TileTone::Accent,
                id: None,
                label: "list",
            }),
        }),
        dismissable: true,
        footer: false,
    };
    let outcome = dialog_window(
        ui,
        theme,
        &spec,
        |ui, _| render_select_body(ui, theme, prompt, request),
        |_, _| (),
    );
    (outcome.body, outcome.cancelled)
}

/// The body of the select box: the optional muted message, then one full-width button per option, 6 px apart.
fn render_select_body(
    ui: &mut Ui,
    theme: &Theme,
    prompt: PromptId,
    request: &SelectBoxRequest,
) -> Option<PromptEvent> {
    let screen = "s-com-05";
    // The message is muted (`.muted`: the secondary text colour)
    if let Some(message) = &request.message {
        render_muted_text(ui, theme, &get_control_id(screen, "message"), message);
    }
    // The options are one column of buttons the width of the body
    let chosen = ui
        .vertical(|ui| {
            ui.spacing_mut().item_spacing.y = OPTION_GAP;
            let width = ui.available_width();
            let mut chosen = None;
            // One full-width button per option; the first has the focus on open (`autoFocus`) and none is drawn as primary
            for (index, option) in request.options.iter().enumerate() {
                let id = get_control_id(screen, &format!("opt-{index}"));
                let clicked =
                    render_choice(ui, theme, prompt, &id, &option.label, (index == 0, false), width);
                chosen = chosen.or(clicked.then(|| option.id.clone()));
            }
            chosen
        })
        .inner;
    chosen.map(|id| PromptEvent::Answer(PromptAnswer::Select(Some(id))))
}

/// S-DEST-06: a dialog window with the list tile and "Select" in its head and the options in the body, in columns of ten, each button as
/// wide as its column and 6 px under the one before (`parser-select.tsx`, `parserSelectGrid`).
fn render_parser_select_window(
    ui: &mut Ui,
    theme: &Theme,
    (i18n, prompt): (&I18n, PromptId),
    (title, dismissable): (&str, bool),
    request: &ParserSelectRequest,
) -> (Option<PromptEvent>, bool) {
    let screen = "s-dest-06";
    // The head says "Select" and the tile is found by its own id
    let (head, icon_id) = (
        i18n.tr("dialog.parserSelect.title"),
        get_control_id(screen, "icon"),
    );
    let spec = DialogWindowSpec {
        id: screen,
        title,
        head: Some(DialogHead {
            text: &head,
            text_id: None,
            subtitle: None,
            tile: Some(HeadTile {
                icon: Icon::List,
                tone: TileTone::Accent,
                id: Some(&icon_id),
                label: "list",
            }),
        }),
        dismissable,
        footer: false,
    };
    let outcome = dialog_window(
        ui,
        theme,
        &spec,
        |ui, _| render_parser_select_body(ui, theme, prompt, request),
        |_, _| (),
    );
    (outcome.body, outcome.cancelled)
}

/// The body of the parser select: the options in columns of ten that flow to the right, every column as wide as the body leaves room for.
fn render_parser_select_body(
    ui: &mut Ui,
    theme: &Theme,
    prompt: PromptId,
    request: &ParserSelectRequest,
) -> Option<PromptEvent> {
    let screen = "s-dest-06";
    let shown = get_parser_select_options(&request.options);
    // The columns share the body's width, 6 px apart; a label wider than that widens every column (`1fr` columns)
    let columns = shown
        .chunks(crate::prompts::PARSER_SELECT_COLUMN_SIZE)
        .count()
        .max(1);
    let shared = (ui.available_width() - OPTION_GAP * (columns - 1) as f32) / columns as f32;
    let widest = shown
        .iter()
        .map(|(_, text)| measure_button_width(ui, text))
        .fold(0.0, f32::max);
    let width = shared.max(widest);
    // The grid's rows are `auto` and the body is as tall as the window: the free height is shared by the rows, each button sits at the top
    // of its row. The rows of every column are those of the fullest one (ten at most).
    let rows = shown.len().clamp(1, crate::prompts::PARSER_SELECT_COLUMN_SIZE);
    let row = ((ui.available_height() - OPTION_GAP * (rows - 1) as f32) / rows as f32).max(H_MD);
    let mut chosen = None;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = OPTION_GAP;
        // One column per chunk of ten options
        for (column, options) in shown
            .chunks(crate::prompts::PARSER_SELECT_COLUMN_SIZE)
            .enumerate()
        {
            ui.vertical(|ui| {
                // The gap between two buttons is the rest of the row and the grid's 6 px, added by hand
                ui.spacing_mut().item_spacing.y = 0.0;
                // The buttons of one column, top to bottom; the first has the focus on open and none is drawn as primary
                for (position, (index, text)) in options.iter().enumerate() {
                    let id = get_control_id(screen, &index.to_string());
                    let first = column == 0 && position == 0;
                    let clicked = render_choice(ui, theme, prompt, &id, text, (first, false), width);
                    chosen = chosen.take().or(clicked.then(|| (*text).to_owned()));
                    // The room under a button is the rest of its row and the grid's gap; the last button of a column has none, so the
                    // body is exactly as tall as the room it was given and shows no scroll bar
                    ui.add_space(get_row_room(row, position + 1 == options.len()));
                }
            });
        }
    });
    chosen.map(|text| PromptEvent::Answer(PromptAnswer::ParserSelect(Some(text))))
}

/// The space under a button of the parser select: the rest of its row and the grid's gap, nothing under the last button of a column.
fn get_row_room(row: f32, last: bool) -> f32 {
    // The last button ends the column
    if last { 0.0 } else { row - H_MD + OPTION_GAP }
}

/// A one-line text field with its label above (`field`); `hint` is the placeholder. The field's response is returned.
fn render_line_field(
    ui: &mut Ui,
    theme: &Theme,
    (id, caption): (&str, &str),
    hint: &str,
    text: &mut String,
) -> Response {
    field(ui, theme, caption, None, |ui| {
        let spec = TextFieldSpec {
            id,
            label: caption,
            hint,
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: ui.available_width(),
        };
        text_field(ui, theme, &spec, text)
    })
}

/// An editable text area of `rows` lines with its label above (`field`).
fn render_area_field(
    ui: &mut Ui,
    theme: &Theme,
    (id, caption): (&str, &str),
    rows: usize,
    text: &mut String,
) {
    field(ui, theme, caption, None, |ui| {
        let spec = TextAreaSpec {
            id,
            label: caption,
            hint: "",
            rows,
            read_only: false,
            mono: false,
            enabled: true,
            width: ui.available_width(),
        };
        text_area(ui, theme, &spec, text)
    });
}

/// The values of an option window, kept in egui memory keyed by the prompt so the next ask starts from its own defaults.
fn load_values<T: Clone + Send + Sync + 'static>(ui: &Ui, key: egui::Id, defaults: &T) -> T {
    ui.data_mut(|d| d.get_temp_mut_or_insert_with(key, || defaults.clone()).clone())
}

/// The answer of an option window: the first footer button cancels, the second confirms with the values; nothing yet otherwise.
fn get_option_answer<T>(
    values: T,
    pressed: Option<usize>,
    wrap: fn(Option<T>) -> PromptAnswer,
) -> Option<PromptAnswer> {
    // 0 is Cancel, 1 the confirming button
    match pressed {
        Some(1) => Some(wrap(Some(values))),
        Some(_) => Some(wrap(None)),
        None => None,
    }
}

/// S-DEST-03: a dialog window with the mail tile and "Send email" in its head, the three labelled fields in the body, *Cancel* and *Send*
/// (send icon, primary, disabled until there is an address) in the footer (`option-windows.tsx` `EmailWindow`).
fn render_email_window(
    ui: &mut Ui,
    theme: &Theme,
    (i18n, prompt): (&I18n, PromptId),
    (title, dismissable): (&str, bool),
    defaults: &EmailValues,
) -> (Option<PromptEvent>, bool) {
    let screen = "s-dest-03";
    // The head says "Send email" and the tile is found by its own id
    let (head, icon_id) = (i18n.tr("dialog.email.title"), get_control_id(screen, "icon"));
    let spec = DialogWindowSpec {
        id: screen,
        title,
        head: Some(DialogHead {
            text: &head,
            text_id: None,
            subtitle: None,
            tile: Some(HeadTile {
                icon: Icon::Mail,
                tone: TileTone::Accent,
                id: Some(&icon_id),
                label: "mail",
            }),
        }),
        dismissable,
        footer: true,
    };
    let key = egui::Id::unique(("sx-prompt-email", prompt.0));
    let outcome = dialog_window(
        ui,
        theme,
        &spec,
        |ui, _| render_email_body(ui, theme, (i18n, prompt), key, defaults),
        |ui, _| {
            // Send needs an address: the footer reads the values the body just stored
            let values = load_values(ui, key, defaults);
            let answers = [
                FooterAnswer {
                    id: get_control_id(screen, "cancel"),
                    label: i18n.tr("common.cancel"),
                    icon: None,
                    variant: ButtonVariant::Default,
                    primary: false,
                    enabled: true,
                    focus: false,
                },
                FooterAnswer {
                    id: get_control_id(screen, "send"),
                    label: i18n.tr("dialog.email.send"),
                    icon: Some(Icon::Send),
                    variant: ButtonVariant::Default,
                    primary: true,
                    enabled: can_send_email(&values),
                    focus: false,
                },
            ];
            render_footer(ui, theme, prompt, &answers)
        },
    );
    let values = load_values(ui, key, defaults);
    let answer = get_option_answer(values, outcome.foot.flatten(), PromptAnswer::Email);
    (answer.map(PromptEvent::Answer), outcome.cancelled)
}

/// The body of the Send email window: the address (it takes the focus), the subject and the message.
fn render_email_body(
    ui: &mut Ui,
    theme: &Theme,
    (i18n, prompt): (&I18n, PromptId),
    key: egui::Id,
    defaults: &EmailValues,
) {
    // The control ids of the window and the values typed so far (the defaults on the first frame)
    let screen = "s-dest-03";
    let mut values = load_values(ui, key, defaults);
    // The address comes first and takes the focus
    let to = render_line_field(
        ui,
        theme,
        (&get_control_id(screen, "to"), &i18n.tr("dialog.email.to")),
        EMAIL_EXAMPLE,
        &mut values.to,
    );
    render_focus_once(ui, &to, true, prompt, "to");
    render_line_field(
        ui,
        theme,
        (
            &get_control_id(screen, "subject"),
            &i18n.tr("dialog.email.subject"),
        ),
        &i18n.tr("dialog.email.subjectPlaceholder"),
        &mut values.subject,
    );
    render_area_field(
        ui,
        theme,
        (&get_control_id(screen, "body"), &i18n.tr("dialog.email.message")),
        6,
        &mut values.body,
    );
    ui.data_mut(|d| d.insert_temp(key, values));
}

/// S-DEST-04: a dialog window with the play tile and "YouTube video options" in its head, the labelled title, description and visibility in
/// the body, *Cancel* and *OK* (primary) in the footer (`option-windows.tsx` `YouTubeOptionsWindow`).
fn render_youtube_window(
    ui: &mut Ui,
    theme: &Theme,
    (i18n, prompt): (&I18n, PromptId),
    (title, dismissable): (&str, bool),
    defaults: &YoutubeValues,
) -> (Option<PromptEvent>, bool) {
    let screen = "s-dest-04";
    // The head says "YouTube video options" and the tile is found by its own id
    let (head, icon_id) = (i18n.tr("dialog.youtube.title"), get_control_id(screen, "icon"));
    let spec = DialogWindowSpec {
        id: screen,
        title,
        head: Some(DialogHead {
            text: &head,
            text_id: None,
            subtitle: None,
            tile: Some(HeadTile {
                icon: Icon::Play,
                tone: TileTone::Accent,
                id: Some(&icon_id),
                label: "play",
            }),
        }),
        dismissable,
        footer: true,
    };
    let answers = [
        FooterAnswer {
            id: get_control_id(screen, "cancel"),
            label: i18n.tr("common.cancel"),
            icon: None,
            variant: ButtonVariant::Default,
            primary: false,
            enabled: true,
            focus: false,
        },
        FooterAnswer {
            id: get_control_id(screen, "ok"),
            label: i18n.tr("common.ok"),
            icon: None,
            variant: ButtonVariant::Default,
            primary: true,
            enabled: true,
            focus: false,
        },
    ];
    let key = egui::Id::unique(("sx-prompt-youtube", prompt.0));
    let outcome = dialog_window(
        ui,
        theme,
        &spec,
        |ui, _| render_youtube_body(ui, theme, (i18n, prompt), key, defaults),
        |ui, _| render_footer(ui, theme, prompt, &answers),
    );
    let values = load_values(ui, key, defaults);
    let answer = get_option_answer(values, outcome.foot.flatten(), PromptAnswer::Youtube);
    (answer.map(PromptEvent::Answer), outcome.cancelled)
}

/// The body of the YouTube window: the title (it takes the focus), the description and the visibility.
fn render_youtube_body(
    ui: &mut Ui,
    theme: &Theme,
    (i18n, prompt): (&I18n, PromptId),
    key: egui::Id,
    defaults: &YoutubeValues,
) {
    // The control ids of the window and the values typed so far (the defaults on the first frame)
    let screen = "s-dest-04";
    let mut values = load_values(ui, key, defaults);
    // The title comes first and takes the focus
    let title = render_line_field(
        ui,
        theme,
        (
            &get_control_id(screen, "title"),
            &i18n.tr("dialog.youtube.videoTitle"),
        ),
        &i18n.tr("dialog.youtube.titlePlaceholder"),
        &mut values.title,
    );
    render_focus_once(ui, &title, true, prompt, "title");
    render_area_field(
        ui,
        theme,
        (
            &get_control_id(screen, "description"),
            &i18n.tr("dialog.youtube.description"),
        ),
        5,
        &mut values.description,
    );
    render_visibility(
        ui,
        theme,
        i18n,
        &get_control_id(screen, "visibility"),
        &mut values.visibility,
    );
    ui.data_mut(|d| d.insert_temp(key, values));
}

/// The visibility select of the YouTube window: Public, Unlisted, Private, with its label above.
fn render_visibility(ui: &mut Ui, theme: &Theme, i18n: &I18n, id: &str, visibility: &mut String) {
    let caption = i18n.tr("dialog.youtube.visibility");
    // The labels follow the order of the values the upload sends
    let labels = [
        i18n.tr("dialog.youtube.public"),
        i18n.tr("dialog.youtube.unlisted"),
        i18n.tr("dialog.youtube.private"),
    ];
    let options: Vec<SelectOption<'_>> = labels
        .iter()
        .map(|label| SelectOption { label, enabled: true })
        .collect();
    field(ui, theme, &caption, None, |ui| {
        let spec = SelectSpec {
            id,
            label: &caption,
            options: &options,
            placeholder: "",
            enabled: true,
            width: SELECT_WIDTH,
        };
        // A value the list does not know becomes the first option, which is what a `<select>` shows, so OK returns what the user sees
        let shown = get_visibility_index(visibility).unwrap_or(0);
        let mut picked = Some(shown);
        select(ui, theme, &spec, &mut picked);
        // The value follows what the select shows, or what was picked
        *visibility = get_visibility_after(visibility, picked);
    });
}

/// The first word of the risk text: what changed, in the user's language.
fn get_trust_what(i18n: &I18n, kind: TrustKind) -> String {
    // One word per identity
    match kind {
        TrustKind::FtpsCertificate => i18n.tr("dialog.trust.certificate"),
        TrustKind::SshHostKey => i18n.tr("dialog.trust.hostKey"),
    }
}

/// The heading: a first connection verifies the server, a known server whose identity differs says so.
fn get_trust_title(i18n: &I18n, request: &ServerTrustRequest) -> String {
    // No pinned fingerprint means nothing to compare with
    match request.pinned {
        None => i18n.tr("dialog.trust.verifyTitle"),
        Some(_) => i18n.tr("dialog.trust.changedTitle"),
    }
}

/// The text that explains the risk.
fn get_trust_risk(i18n: &I18n, request: &ServerTrustRequest) -> String {
    let args = [("what", MessageArg::Text(get_trust_what(i18n, request.kind)))];
    // A first connection has nothing to compare against; a change may be an interception
    match request.pinned {
        None => i18n.tr_args("dialog.trust.firstRisk", &args, None),
        Some(_) => i18n.tr_args("dialog.trust.changedRisk", &args, None),
    }
}

/// The validity range of a certificate, `None` unless both dates are known.
fn get_trust_validity(i18n: &I18n, request: &ServerTrustRequest) -> Option<String> {
    // Both dates are needed for a range
    let (from, to) = (request.valid_from.clone()?, request.valid_to.clone()?);
    let args = [("from", MessageArg::Text(from)), ("to", MessageArg::Text(to))];
    Some(i18n.tr_args("dialog.trust.validRange", &args, None))
}

/// One "label, value" row of the facts: the label in the secondary colour, the value in mono and selectable; a fact the server did not
/// present shows nothing.
fn render_fact(ui: &mut Ui, theme: &Theme, (screen, part): (&str, &str), label: &str, value: Option<String>) {
    // FTPS certificates have a subject, issuer and validity; SSH host keys do not
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return;
    };
    // The label is a `dt`: 13 px on the 18 px body line, secondary colour
    ui.label(
        egui::RichText::new(label)
            .color(theme.palette().text_secondary)
            .line_height(Some(BODY_LINE)),
    );
    // A fingerprint has no spaces, so it breaks inside the column instead of running out of the window
    let response = ui.add(
        egui::Label::new(
            egui::RichText::new(&value)
                .font(egui::FontId::monospace(12.0))
                .line_height(Some(BODY_LINE)),
        )
        .wrap()
        .selectable(true),
    );
    a11y::set_label(ui.ctx(), &response, &value);
    a11y::annotate(ui.ctx(), &response, &get_control_id(screen, part));
    ui.end_row();
}

/// S-NEW-10: a dialog window with the amber shield tile and the title in its head, the risk text and the facts in the body, *Cancel upload*
/// (focused: continuing needs a deliberate press) and *Trust and continue* (primary) in the footer (`server-trust-prompt.tsx`).
fn render_server_trust_window(
    ui: &mut Ui,
    theme: &Theme,
    (i18n, prompt): (&I18n, PromptId),
    (title, dismissable): (&str, bool),
    request: &ServerTrustRequest,
) -> (Option<PromptEvent>, bool) {
    let screen = "s-new-10";
    // The heading names the situation; the tile and the heading are found by their own ids
    let (head, icon_id, title_id) = (
        get_trust_title(i18n, request),
        get_control_id(screen, "icon"),
        get_control_id(screen, "title"),
    );
    let spec = DialogWindowSpec {
        id: screen,
        title,
        head: Some(DialogHead {
            text: &head,
            text_id: Some(&title_id),
            subtitle: None,
            tile: Some(HeadTile {
                icon: Icon::ShieldAlert,
                tone: TileTone::Warning,
                id: Some(&icon_id),
                label: "shield-alert",
            }),
        }),
        dismissable,
        footer: true,
    };
    let answers = [
        FooterAnswer {
            id: get_control_id(screen, "cancel"),
            label: i18n.tr("dialog.trust.cancel"),
            icon: None,
            variant: ButtonVariant::Default,
            primary: false,
            enabled: true,
            focus: true,
        },
        FooterAnswer {
            id: get_control_id(screen, "continue"),
            label: i18n.tr("dialog.trust.continue"),
            icon: None,
            variant: ButtonVariant::Default,
            primary: true,
            enabled: true,
            focus: false,
        },
    ];
    let outcome = dialog_window(
        ui,
        theme,
        &spec,
        |ui, _| render_trust_body(ui, theme, i18n, request),
        |ui, _| render_footer(ui, theme, prompt, &answers),
    );
    // 0 is Cancel upload, 1 is Trust and continue
    let answer = outcome
        .foot
        .flatten()
        .map(|pressed| PromptAnswer::ServerTrust(pressed == 1));
    (answer.map(PromptEvent::Answer), outcome.cancelled)
}

/// The body of the server identity window: the risk text, then the facts the user compares with what the administrator gave them.
fn render_trust_body(ui: &mut Ui, theme: &Theme, i18n: &I18n, request: &ServerTrustRequest) {
    let screen = "s-new-10";
    // The risk text is 13 px on the 18 px body line, in the text colour
    render_text(
        ui,
        &get_control_id(screen, "risk"),
        &get_trust_risk(i18n, request),
    );
    // The value column takes what the label column and the gap leave
    let values = (ui.available_width() - FACTS_LABEL_WIDTH - FACTS_GAP_X).max(FACTS_LABEL_WIDTH);
    egui::Frame::new()
        .outer_margin(egui::Margin {
            top: FACTS_MARGIN_TOP,
            ..egui::Margin::ZERO
        })
        .show(ui, |ui| {
            egui::Grid::new(egui::Id::unique(("sx-trust-facts", screen)))
                .num_columns(2)
                .min_col_width(FACTS_LABEL_WIDTH)
                .max_col_width(values)
                .min_row_height(FACTS_ROW)
                .spacing([FACTS_GAP_X, FACTS_GAP_Y])
                .show(ui, |ui| {
                    render_trust_facts(ui, theme, i18n, request);
                });
        });
}

/// The rows of the facts grid, in the order of the old window.
fn render_trust_facts(ui: &mut Ui, theme: &Theme, i18n: &I18n, request: &ServerTrustRequest) {
    let screen = "s-new-10";
    let facts = [
        ("host", "dialog.trust.host", Some(request.host.clone())),
        ("port", "dialog.trust.port", request.port.map(|p| p.to_string())),
        (
            "fingerprint",
            "dialog.trust.fingerprint",
            Some(request.fingerprint.clone()),
        ),
        ("pinned", "dialog.trust.pinned", request.pinned.clone()),
        ("subject", "dialog.trust.subject", request.subject.clone()),
        ("issuer", "dialog.trust.issuer", request.issuer.clone()),
        (
            "validity",
            "dialog.trust.validity",
            get_trust_validity(i18n, request),
        ),
    ];
    // One row per fact; a fact the server did not present draws nothing
    for (part, key, value) in facts {
        render_fact(ui, theme, (screen, part), &i18n.tr(key), value);
    }
}
