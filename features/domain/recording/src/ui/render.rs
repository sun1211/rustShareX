//! Drawing of the recorder bar and border. Every branch is one `render_*` call; what to show is decided in `model`.

use super::model::{BarView, BorderView};
use egui::{Align, Color32, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, UiBuilder, Vec2, vec2};
use sx_kernel::i18n::I18n;
use sx_recording_model::state_machine::RecorderState;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_SM, ICON_MD};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, CapsuleButtonSpec, button_ex, capsule_button, capsule_frame, progress_bar,
};

/// The height of the pill: the 32 px row, 4 px of padding and the border on each side.
const PILL_H: f32 = 42.0;
/// The height of the row inside the pill (the 20 px separator and its 6 px margins).
const PILL_ROW: f32 = 32.0;
/// Room between the parts of the pill (`.capsule-bar { gap: 2px }`).
const PILL_GAP: f32 = 2.0;
/// The side of the state dot and the reach of the recording halo.
const DOT: (f32, f32) = (10.0, 9.0);
/// The size of the timer (`.mono`).
const TIMER_FONT: f32 = 11.0;
/// The width of the progress bar of the encoding pill.
const PROGRESS_WIDTH: f32 = 140.0;

/// What the user asked of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarAction {
    /// Stop (or start at once during the start delay).
    Stop,
    /// Pause.
    Pause,
    /// Resume.
    Resume,
    /// Restart.
    Restart,
    /// Abort now.
    Abort,
    /// Open the inline abort question.
    AskAbort,
    /// Answer the question with Abort.
    AbortConfirmed,
    /// Answer the question with Cancel.
    CancelAbort,
    /// Switch the microphone for the recording.
    SetMicrophone(bool),
}

/// Everything a screen is drawn with.
pub struct Look<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// The state text with its arguments.
fn state_text(look: &Look<'_>, view: &BarView) -> String {
    look.i18n.tr_args(
        view.state_key,
        &[
            ("seconds", sx_contracts::message::MessageArg::Int(view.seconds)),
            ("percent", sx_contracts::message::MessageArg::Int(view.percent)),
        ],
        None,
    )
}

/// One button of the pill: the glyph alone, or with its words when the setting shows labels.
fn render_bar_button(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, icon, text): (&str, Icon, &str),
    (variant, active, struck): (ButtonVariant, bool, bool),
    (show_labels, enabled): (bool, bool),
) -> bool {
    // Icon-only keeps the text as the accessible name; labels draw it
    let spec = CapsuleButtonSpec {
        id,
        label: text,
        icon,
        text: show_labels.then_some(text),
        square: None,
        variant,
        active,
        struck,
        enabled,
    };
    capsule_button(ui, look.theme, &spec).clicked()
}

/// The parts of the pill, left to right, two points apart.
fn render_row(ui: &mut Ui, look: &Look<'_>, view: &BarView, actions: &mut Vec<BarAction>) {
    ui.spacing_mut().item_spacing = vec2(PILL_GAP, 0.0);
    ui.spacing_mut().interact_size.y = H_SM;
    // The encoding capsule replaces the controls; every other state draws the controls
    if view.encoding {
        render_encoding(ui, look, view, actions);
    } else {
        render_controls(ui, look, view, actions);
    }
}

/// The bar: a pill as wide as the window, in the middle of its height. Returns what the user asked this frame.
pub fn render_bar(ui: &mut Ui, look: &Look<'_>, view: &BarView) -> Vec<BarAction> {
    let mut actions = Vec::new();
    // The window is higher than the pill: it sits in the middle
    let area = ui.available_rect_before_wrap();
    let pill = Rect::from_center_size(area.center(), vec2(area.width(), PILL_H));
    ui.scope_builder(UiBuilder::new().max_rect(pill), |ui| {
        capsule_frame(look.theme).show(ui, |ui| {
            let row = vec2(ui.available_width(), PILL_ROW);
            ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_size(row);
                render_row(ui, look, view, &mut actions);
            });
        });
    });
    actions
}

/// The state dot's colour: recording red, paused amber, the rest grey.
fn dot_colour(look: &Look<'_>, state: RecorderState) -> Color32 {
    // Design S-REC-01
    match state {
        RecorderState::Recording => Color32::from_rgb(0xff, 0x3b, 0x30),
        RecorderState::Paused => look.theme.palette().warning,
        RecorderState::Idle
        | RecorderState::BeforeStart
        | RecorderState::Countdown
        | RecorderState::Stopping
        | RecorderState::Encoding
        | RecorderState::Done
        | RecorderState::Aborted
        | RecorderState::Failed => look.theme.palette().text_tertiary,
    }
}

/// The separator between the handle and the buttons (`.capsule-bar .vsep`: 20 px high, 4 px of room each side).
pub(super) fn render_line(ui: &mut Ui, look: &Look<'_>) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, 20.0), Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.y_range(),
        Stroke::new(1.0, look.theme.palette().separator),
    );
}

/// The first button: Start (accent) during the start delay, else Stop (outlined in the error colour).
fn render_stop(ui: &mut Ui, look: &Look<'_>, view: &BarView, actions: &mut Vec<BarAction>) {
    // The glyph and the colour follow the state
    let (icon, variant) = if view.stop_key == "recorder-start" {
        (Icon::CirclePlay, ButtonVariant::Primary)
    } else {
        (Icon::Square, ButtonVariant::Danger)
    };
    let text = look.i18n.tr(view.stop_key);
    let shown = (view.show_labels, view.stop_enabled);
    // A click stops (or starts at once)
    if render_bar_button(
        ui,
        look,
        ("rec-stop", icon, &text),
        (variant, false, false),
        shown,
    ) {
        actions.push(BarAction::Stop);
    }
}

/// The pause button: Resume while paused.
fn render_pause(ui: &mut Ui, look: &Look<'_>, view: &BarView, actions: &mut Vec<BarAction>) {
    // The glyph says what a click does
    let icon = if view.pause_key == "recorder-resume" {
        Icon::Play
    } else {
        Icon::Pause
    };
    let text = look.i18n.tr(view.pause_key);
    let shown = (view.show_labels, view.pause_enabled);
    let style = (ButtonVariant::Ghost, false, false);
    // A click pauses or resumes, as the view says
    if render_bar_button(ui, look, ("rec-pause", icon, &text), style, shown) {
        actions.push(view.pause_action);
    }
}

/// The restart and abort buttons.
fn render_endings(ui: &mut Ui, look: &Look<'_>, view: &BarView, actions: &mut Vec<BarAction>) {
    let style = (ButtonVariant::Ghost, false, false);
    let restart = look.i18n.tr("recorder-restart");
    let shown = (view.show_labels, view.restart_enabled);
    // A click starts over
    if render_bar_button(ui, look, ("rec-restart", Icon::RotateCcw, &restart), style, shown) {
        actions.push(BarAction::Restart);
    }
    let abort = look.i18n.tr("recorder-abort");
    let shown = (view.show_labels, view.abort_enabled);
    // A click aborts, or asks first
    if render_bar_button(ui, look, ("rec-abort", Icon::X, &abort), style, shown) {
        actions.push(view.abort_action);
    }
}

/// Handle, the confirmation and the buttons.
fn render_controls(ui: &mut Ui, look: &Look<'_>, view: &BarView, actions: &mut Vec<BarAction>) {
    // Left to right as the old pill: handle, line, then stop, microphone, pause, restart and abort
    render_handle(ui, look, view);
    render_line(ui, look);
    render_confirmation(ui, look, view, actions);
    render_stop(ui, look, view, actions);
    render_voice(ui, look, view, actions);
    render_pause(ui, look, view, actions);
    render_endings(ui, look, view, actions);
}

/// The state dot, with its halo while recording.
fn render_dot(ui: &mut Ui, look: &Look<'_>, view: &BarView) -> egui::Response {
    let (side, halo) = DOT;
    let (rect, dot) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    let colour = dot_colour(look, view.state);
    // Only a running recording glows
    if view.state == RecorderState::Recording {
        ui.painter()
            .circle_filled(rect.center(), halo, colour.gamma_multiply(0.2));
    }
    ui.painter().circle_filled(rect.center(), side / 2.0, colour);
    sx_ui_kit::a11y::annotate(ui.ctx(), &dot, "rec-indicator");
    dot
}

/// The drag handle: the state dot, the state text (for assistive technology only) and the timer.
fn render_handle(ui: &mut Ui, look: &Look<'_>, view: &BarView) {
    let handle = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        // 10 px of padding on each side, the 8 px gap included
        ui.allocate_space(vec2(2.0, 1.0));
        let dot = render_dot(ui, look, view);
        // The design shows the dot alone: the words are a node that paints nothing
        let words = ui.interact(dot.rect, ui.scope_id().with("rec-state"), Sense::hover());
        sx_ui_kit::a11y::annotate(ui.ctx(), &words, "rec-state");
        sx_ui_kit::a11y::set_label(ui.ctx(), &words, &state_text(look, view));
        render_timer(ui, view);
        ui.allocate_space(vec2(2.0, 1.0));
    });
    sx_ui_kit::a11y::annotate(ui.ctx(), &handle.response, "rec-handle");
}

/// The timer, when the setting shows it.
fn render_timer(ui: &mut Ui, view: &BarView) {
    // Nothing without the setting
    let Some(timer) = &view.timer else {
        return;
    };
    let text = RichText::new(timer).font(FontId::monospace(TIMER_FONT));
    let response = ui.add(egui::Label::new(text));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "rec-timer");
}

/// The microphone toggle; after the start it says the change is for the next recording.
fn render_voice(ui: &mut Ui, look: &Look<'_>, view: &BarView, actions: &mut Vec<BarAction>) {
    // The hint tells that a running recording keeps its sound setting
    let hint = view.voice_next.then(|| look.i18n.tr("recorder-voice-next"));
    let text = [Some(look.i18n.tr(view.voice_key)), hint]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    let style = (ButtonVariant::Ghost, view.voice_on, !view.voice_on);
    let shown = (view.show_labels, true);
    // A click flips the microphone
    if render_bar_button(ui, look, ("rec-voice", Icon::Mic, &text), style, shown) {
        actions.push(BarAction::SetMicrophone(!view.voice_on));
    }
}

/// One answer of the inline abort question.
fn render_answer(ui: &mut Ui, look: &Look<'_>, (id, key): (&str, &str), variant: ButtonVariant) -> bool {
    let label = look.i18n.tr(key);
    let spec = ButtonSpec {
        id,
        label: &label,
        icon: None,
        hint: None,
        variant,
        active: false,
        enabled: true,
        height: H_SM,
    };
    button_ex(ui, look.theme, &spec).clicked()
}

/// The inline abort question; nothing while it is closed.
fn render_confirmation(ui: &mut Ui, look: &Look<'_>, view: &BarView, actions: &mut Vec<BarAction>) {
    // Only an open question draws
    if !view.confirming {
        return;
    }
    let response = ui.label(look.i18n.tr("recorder-confirm"));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "rec-confirm");
    let cancel = ("rec-confirm-cancel", "recorder-confirm-cancel");
    // Cancel keeps recording
    if render_answer(ui, look, cancel, ButtonVariant::Default) {
        actions.push(BarAction::CancelAbort);
    }
    let abort = ("rec-confirm-abort", "recorder-confirm-abort");
    // Abort throws the recording away
    if render_answer(ui, look, abort, ButtonVariant::Danger) {
        actions.push(BarAction::AbortConfirmed);
    }
}

/// The encoding capsule: a spinner, the percent text, a progress bar and an icon-only abort.
fn render_encoding(ui: &mut Ui, look: &Look<'_>, view: &BarView, actions: &mut Vec<BarAction>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.allocate_space(vec2(2.0, 1.0));
        ui.add(egui::Spinner::new().size(16.0));
        let response = ui.label(state_text(look, view));
        sx_ui_kit::a11y::annotate(ui.ctx(), &response, "rec-state");
        let done = Some((view.percent as f32 / 100.0).clamp(0.0, 1.0));
        progress_bar(ui, look.theme, "rec-progress", done, PROGRESS_WIDTH);
        ui.allocate_space(vec2(2.0, 1.0));
    });
    // Abort stays reachable while encoding
    let abort = look.i18n.tr("recorder-abort");
    let spec = CapsuleButtonSpec {
        id: "rec-abort",
        label: &abort,
        icon: Icon::X,
        text: None,
        square: Some(ICON_MD),
        variant: ButtonVariant::Ghost,
        active: false,
        struck: false,
        enabled: view.abort_enabled,
    };
    // A click aborts, or asks first
    if capsule_button(ui, look.theme, &spec).clicked() {
        actions.push(view.abort_action);
    }
}

/// The border: a dashed frame is the window's own; here only the countdown digit.
pub fn render_border(ui: &mut Ui, look: &Look<'_>, view: &BorderView) {
    // The big red digit in the middle; empty outside the start delay
    let _ = look;
    ui.centered_and_justified(|ui| {
        let text = RichText::new(&view.countdown)
            .size(96.0)
            .color(Color32::from_rgb(0xff, 0x4d, 0x4d));
        let response = ui.label(text);
        sx_ui_kit::a11y::annotate(ui.ctx(), &response, "rec-countdown");
    });
}
