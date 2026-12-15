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
use eframe::egui::{self, Color32, Key, Response, Ui, accesskit};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::{self, Icon};
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, DialogHead, DialogWindowSpec, HeadTile, SelectOption, SelectSpec, TextAreaSpec,
    TextFieldSpec, TextKind, TileTone, button, button_min_width, dialog_window, measure_button_width, select,
    text_area, text_field, window_frame,
};

/// The line height of the design's body text (`--sx-text-body-line`).
const BODY_LINE: f32 = 18.0;

/// The space between two option buttons of the select box (`.v.g6`).
const OPTION_GAP: f32 = 6.0;

/// Width of the prompt's content in points.
const CONTENT_WIDTH: f32 = 440.0;

/// Width of the content of the option windows (S-DEST-03, S-DEST-04, S-NEW-10), which are 600 to 620 points wide.
const FORM_WIDTH: f32 = 560.0;

/// Space between the option windows' content and the window edge, in points.
const FORM_MARGIN: i8 = 12;

/// Widest value column of the facts of the server trust prompt; a longer fingerprint wraps.
const FACTS_VALUE_WIDTH: f32 = 400.0;

/// Width of the visibility select of the YouTube window.
const SELECT_WIDTH: f32 = 240.0;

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
    // The OS close button of the window counts as Esc (an uploader waits for the answer, so a closed window must answer)
    let closed = render_close_request(ui.ctx());
    // The frame owns focus, the Tab trap and Esc; a prompt without an Esc answer is not dismissable
    let (inner, escaped) = render_prompt_frame(ui, theme, i18n, prompt, (&title, escape.is_some()));
    let dismissed = escape.map(PromptEvent::Answer);
    let cancelled = escaped || closed;
    get_dialog_answer(inner, cancelled, dismissed)
}

/// Draws the prompt inside its window's frame; returns what the user did and whether Esc cancelled. The select box is a dialog
/// window with a head (`dialog_window`); the other kinds still use the plain frame.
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
        PromptKind::Message(_)
        | PromptKind::Input(_)
        | PromptKind::Output(_)
        | PromptKind::Error(_)
        | PromptKind::ParserSelect(_)
        | PromptKind::Email(_)
        | PromptKind::Youtube(_)
        | PromptKind::ServerTrust(_) => render_plain_frame(ui, theme, i18n, prompt, (title, dismissable)),
    }
}

/// The plain frame of a prompt: focus, the Tab trap and Esc around the kind's own drawing.
fn render_plain_frame(
    ui: &mut Ui,
    theme: &Theme,
    i18n: &I18n,
    prompt: &Prompt,
    (title, dismissable): (&str, bool),
) -> (Option<PromptEvent>, bool) {
    let outcome = window_frame(ui, prompt.kind.screen_id(), title, dismissable, |ui| {
        render_prompt_body(ui, theme, i18n, prompt)
    });
    (outcome.inner, outcome.cancelled)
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

/// Draws the body of the prompt kind that is asked.
fn render_prompt_body(ui: &mut Ui, theme: &Theme, i18n: &I18n, prompt: &Prompt) -> Option<PromptEvent> {
    // One arm, one render call
    match &prompt.kind {
        PromptKind::Message(r) => render_message_box(ui, theme, i18n, prompt.id, r),
        PromptKind::Input(r) => render_input_box(ui, theme, i18n, prompt.id, r),
        PromptKind::Output(r) => render_output_box(ui, theme, i18n, r),
        PromptKind::Error(r) => render_error_window(ui, theme, i18n, r),
        // The select box is drawn by `render_select_window`, never through the plain frame
        PromptKind::Select(_) => None,
        PromptKind::ParserSelect(r) => render_parser_select(ui, theme, prompt.id, r),
        PromptKind::Email(r) => render_padded(ui, |ui| render_email_window(ui, theme, i18n, prompt.id, r)),
        PromptKind::Youtube(r) => {
            render_padded(ui, |ui| render_youtube_options(ui, theme, i18n, prompt.id, r))
        }
        PromptKind::ServerTrust(r) => {
            render_padded(ui, |ui| render_server_trust(ui, theme, i18n, prompt.id, r))
        }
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

/// A selectable, wrapped text line published under `id`.
fn render_text(ui: &mut Ui, id: &str, text: &str) {
    let response = ui.add(egui::Label::new(text).selectable(true));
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
                (index == request.default_index(), index == request.default_index()),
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
    // The default value is selected when the box opens (Original: InputBoxWindow.OnOpened); this comes before the focus
    // request, because `has_focus` answers true as soon as the request is made
    render_select_all_once(ui, &field, &text, prompt, "text");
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
            (false, false),
            0.0,
        );
        let cancel = render_choice(
            ui,
            theme,
            prompt,
            &get_control_id(screen, "cancel"),
            &cancel_label,
            (false, false),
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
                    let clicked = render_choice(ui, theme, prompt, &id, text, (first, first), width);
                    chosen = chosen.take().or(clicked.then(|| (*text).to_owned()));
                }
            });
        }
    });
    chosen.map(|text| PromptEvent::Answer(PromptAnswer::ParserSelect(Some(text))))
}

/// Keeps the content of an option window off the window edge.
fn render_padded<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .inner_margin(egui::Margin::same(FORM_MARGIN))
        .show(ui, add_contents)
        .inner
}

/// A caption above a field.
fn render_caption(ui: &mut Ui, text: &str) {
    ui.label(text);
}

/// A button without the focus logic of [`render_choice`]; `enabled` false draws it dimmed and unclickable.
fn render_action(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    primary: bool,
    enabled: bool,
) -> Response {
    button(ui, theme, id, label, ButtonVariant::Default, primary, enabled)
}

/// A caption and a one-line text field (`hint` is the placeholder); the field's response is returned.
fn render_line_field(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    caption: &str,
    hint: &str,
    text: &mut String,
) -> Response {
    render_caption(ui, caption);
    let spec = TextFieldSpec {
        id,
        label: caption,
        hint,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: FORM_WIDTH,
    };
    text_field(ui, theme, &spec, text)
}

/// A caption and an editable text area of `rows` lines.
fn render_area_field(ui: &mut Ui, theme: &Theme, id: &str, caption: &str, rows: usize, text: &mut String) {
    render_caption(ui, caption);
    let spec = TextAreaSpec {
        id,
        label: caption,
        hint: "",
        rows,
        read_only: false,
        mono: false,
        enabled: true,
        width: FORM_WIDTH,
    };
    text_area(ui, theme, &spec, text);
}

/// S-DEST-03.
fn render_email_window(
    ui: &mut Ui,
    theme: &Theme,
    i18n: &I18n,
    prompt: PromptId,
    defaults: &EmailValues,
) -> Option<PromptEvent> {
    let screen = "s-dest-03";
    ui.set_width(FORM_WIDTH);
    // The edits live in egui memory, keyed by the prompt, so the next ask starts from its own defaults
    let key = egui::Id::unique(("sx-prompt-email", prompt.0));
    let mut values = ui.data_mut(|d| d.get_temp_mut_or_insert_with(key, || defaults.clone()).clone());
    // The address first (it takes the focus), then the subject and the message
    let to = render_line_field(
        ui,
        theme,
        &get_control_id(screen, "to"),
        &i18n.tr("dialog.email.to"),
        EMAIL_EXAMPLE,
        &mut values.to,
    );
    render_focus_once(ui, &to, true, prompt, "to");
    render_line_field(
        ui,
        theme,
        &get_control_id(screen, "subject"),
        &i18n.tr("dialog.email.subject"),
        &i18n.tr("dialog.email.subjectPlaceholder"),
        &mut values.subject,
    );
    render_area_field(
        ui,
        theme,
        &get_control_id(screen, "body"),
        &i18n.tr("dialog.email.message"),
        6,
        &mut values.body,
    );
    ui.data_mut(|d| d.insert_temp(key, values.clone()));
    ui.add_space(12.0);
    let mut answer = None;
    ui.horizontal(|ui| {
        // Send needs an address
        let send = render_action(
            ui,
            theme,
            &get_control_id(screen, "send"),
            &i18n.tr("dialog.email.send"),
            true,
            can_send_email(&values),
        );
        let cancel = render_action(
            ui,
            theme,
            &get_control_id(screen, "cancel"),
            &i18n.tr("common.cancel"),
            false,
            true,
        );
        answer = send
            .clicked()
            .then(|| PromptAnswer::Email(Some(values.clone())))
            .or(cancel.clicked().then_some(PromptAnswer::Email(None)));
    });
    answer.map(PromptEvent::Answer)
}

/// S-DEST-04.
fn render_youtube_options(
    ui: &mut Ui,
    theme: &Theme,
    i18n: &I18n,
    prompt: PromptId,
    defaults: &YoutubeValues,
) -> Option<PromptEvent> {
    let screen = "s-dest-04";
    ui.set_width(FORM_WIDTH);
    // The edits live in egui memory, keyed by the prompt, so the next ask starts from its own defaults
    let key = egui::Id::unique(("sx-prompt-youtube", prompt.0));
    let mut values = ui.data_mut(|d| d.get_temp_mut_or_insert_with(key, || defaults.clone()).clone());
    // The title takes the focus
    let title = render_line_field(
        ui,
        theme,
        &get_control_id(screen, "title"),
        &i18n.tr("dialog.youtube.videoTitle"),
        &i18n.tr("dialog.youtube.titlePlaceholder"),
        &mut values.title,
    );
    render_focus_once(ui, &title, true, prompt, "title");
    render_area_field(
        ui,
        theme,
        &get_control_id(screen, "description"),
        &i18n.tr("dialog.youtube.description"),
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
    ui.data_mut(|d| d.insert_temp(key, values.clone()));
    ui.add_space(12.0);
    let mut answer = None;
    ui.horizontal(|ui| {
        let ok = render_action(
            ui,
            theme,
            &get_control_id(screen, "ok"),
            &i18n.tr("common.ok"),
            true,
            true,
        );
        let cancel = render_action(
            ui,
            theme,
            &get_control_id(screen, "cancel"),
            &i18n.tr("common.cancel"),
            false,
            true,
        );
        answer = ok
            .clicked()
            .then(|| PromptAnswer::Youtube(Some(values.clone())))
            .or(cancel.clicked().then_some(PromptAnswer::Youtube(None)));
    });
    answer.map(PromptEvent::Answer)
}

/// The visibility select of the YouTube window: Public, Unlisted, Private.
fn render_visibility(ui: &mut Ui, theme: &Theme, i18n: &I18n, id: &str, visibility: &mut String) {
    let caption = i18n.tr("dialog.youtube.visibility");
    render_caption(ui, &caption);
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
    let spec = SelectSpec {
        id,
        label: &caption,
        options: &options,
        placeholder: "",
        enabled: true,
        width: SELECT_WIDTH,
    };
    let mut selected = get_visibility_index(visibility);
    select(ui, theme, &spec, &mut selected);
    // A pick replaces the value; a value the list does not know stays until another one is picked
    *visibility = get_visibility_after(visibility, selected);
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

/// One "label, value" row of the facts; a fact the server did not present shows nothing.
fn render_fact(ui: &mut Ui, screen: &str, part: &str, label: &str, value: Option<String>) {
    // FTPS certificates have a subject, issuer and validity; SSH host keys do not
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return;
    };
    ui.label(label);
    // A fingerprint has no spaces, so it breaks inside the column instead of running out of the window
    let response = ui.add(
        egui::Label::new(egui::RichText::new(&value).monospace())
            .wrap()
            .selectable(true),
    );
    a11y::set_label(ui.ctx(), &response, &value);
    a11y::annotate(ui.ctx(), &response, &get_control_id(screen, part));
    ui.end_row();
}

/// S-NEW-10.
fn render_server_trust(
    ui: &mut Ui,
    theme: &Theme,
    i18n: &I18n,
    prompt: PromptId,
    request: &ServerTrustRequest,
) -> Option<PromptEvent> {
    let screen = "s-new-10";
    ui.set_width(FORM_WIDTH);
    // The heading names the situation, the text below explains the risk
    let title = get_trust_title(i18n, request);
    let heading = ui.heading(&title);
    a11y::set_label(ui.ctx(), &heading, &title);
    a11y::annotate(ui.ctx(), &heading, &get_control_id(screen, "title"));
    render_text(
        ui,
        &get_control_id(screen, "risk"),
        &get_trust_risk(i18n, request),
    );
    ui.add_space(8.0);
    // The facts the user compares with what the administrator gave them
    egui::Grid::new(egui::Id::unique(("sx-trust-facts", prompt.0)))
        .num_columns(2)
        .spacing([16.0, 6.0])
        .max_col_width(FACTS_VALUE_WIDTH)
        .show(ui, |ui| {
            render_fact(
                ui,
                screen,
                "host",
                &i18n.tr("dialog.trust.host"),
                Some(request.host.clone()),
            );
            render_fact(
                ui,
                screen,
                "port",
                &i18n.tr("dialog.trust.port"),
                request.port.map(|p| p.to_string()),
            );
            render_fact(
                ui,
                screen,
                "fingerprint",
                &i18n.tr("dialog.trust.fingerprint"),
                Some(request.fingerprint.clone()),
            );
            render_fact(
                ui,
                screen,
                "pinned",
                &i18n.tr("dialog.trust.pinned"),
                request.pinned.clone(),
            );
            render_fact(
                ui,
                screen,
                "subject",
                &i18n.tr("dialog.trust.subject"),
                request.subject.clone(),
            );
            render_fact(
                ui,
                screen,
                "issuer",
                &i18n.tr("dialog.trust.issuer"),
                request.issuer.clone(),
            );
            render_fact(
                ui,
                screen,
                "validity",
                &i18n.tr("dialog.trust.validity"),
                get_trust_validity(i18n, request),
            );
        });
    ui.add_space(12.0);
    let mut answer = None;
    ui.horizontal(|ui| {
        // Cancel upload is the focused button: continuing needs a deliberate press
        let cancel = render_action(
            ui,
            theme,
            &get_control_id(screen, "cancel"),
            &i18n.tr("dialog.trust.cancel"),
            false,
            true,
        );
        render_focus_once(ui, &cancel, true, prompt, "cancel");
        let trust = render_action(
            ui,
            theme,
            &get_control_id(screen, "continue"),
            &i18n.tr("dialog.trust.continue"),
            true,
            true,
        );
        answer = trust
            .clicked()
            .then_some(PromptAnswer::ServerTrust(true))
            .or(cancel.clicked().then_some(PromptAnswer::ServerTrust(false)));
    });
    answer.map(PromptEvent::Answer)
}
