//! Drawing of the recorder bar and border. Every branch is one `render_*` call; what to show is decided in `model`.

use super::model::{BarView, BorderView};
use egui::{Color32, RichText, Ui};
use sx_kernel::i18n::I18n;
use sx_recording_model::state_machine::RecorderState;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, IconButtonSpec, button, icon_button, progress_bar};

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

/// One bar button: the icon alone, or the icon's action with its text when the setting shows labels.
#[allow(
    clippy::too_many_arguments,
    reason = "one call per button; a spec struct would only rename the arguments"
)]
fn render_bar_button(
    ui: &mut Ui,
    look: &Look<'_>,
    id: &str,
    icon: Icon,
    text: &str,
    show_labels: bool,
    enabled: bool,
    variant: ButtonVariant,
) -> bool {
    // Icon-only keeps the text as the accessible name; labels draw it
    if show_labels {
        button(ui, look.theme, id, text, variant, false, enabled).clicked()
    } else {
        let spec = IconButtonSpec {
            id,
            icon,
            label: text,
            shortcut: None,
            variant,
            active: false,
            enabled,
        };
        icon_button(ui, look.theme, &spec).clicked()
    }
}

/// The bar. Returns what the user asked this frame.
pub fn render_bar(ui: &mut Ui, look: &Look<'_>, view: &BarView) -> Vec<BarAction> {
    // The encoding capsule replaces the controls; every other state draws the controls
    let mut actions = Vec::new();
    ui.horizontal(|ui| {
        // Branch taken only when `view.encoding`
        if view.encoding {
            render_encoding(ui, look, view, &mut actions);
        } else {
            render_controls(ui, look, view, &mut actions);
        }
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

/// Handle, state text, timer, the confirmation and the buttons.
fn render_controls(ui: &mut Ui, look: &Look<'_>, view: &BarView, actions: &mut Vec<BarAction>) {
    render_handle(ui, look, view);
    render_confirmation(ui, look, view, actions);
    let labels = view.show_labels;
    let text = |key: &str| look.i18n.tr(key);
    // First button: Start during the start delay, else Stop
    let stop_variant = ButtonVariant::Default;
    let ghost = ButtonVariant::Toolbar;
    // Branch taken only when `let stop_icon = if view.stop_key == "recorder-start"`
    let stop_icon = if view.stop_key == "recorder-start" {
        Icon::CirclePlay
    } else {
        Icon::Square
    };
    // Branch taken only when `render_bar_button(`
    if render_bar_button(
        ui,
        look,
        "rec-stop",
        stop_icon,
        &text(view.stop_key),
        labels,
        view.stop_enabled,
        stop_variant,
    ) {
        actions.push(BarAction::Stop);
    }
    render_voice(ui, look, view, actions);
    // Branch taken only when `let pause_icon = if view.pause_key == "recorder-resume"`
    let pause_icon = if view.pause_key == "recorder-resume" {
        Icon::Play
    } else {
        Icon::Pause
    };
    // Branch taken only when `render_bar_button(`
    if render_bar_button(
        ui,
        look,
        "rec-pause",
        pause_icon,
        &text(view.pause_key),
        labels,
        view.pause_enabled,
        ghost,
    ) {
        actions.push(view.pause_action);
    }
    // Branch taken only when `render_bar_button(`
    if render_bar_button(
        ui,
        look,
        "rec-restart",
        Icon::RotateCcw,
        &text("recorder-restart"),
        labels,
        view.restart_enabled,
        ghost,
    ) {
        actions.push(BarAction::Restart);
    }
    // Branch taken only when `render_bar_button(`
    if render_bar_button(
        ui,
        look,
        "rec-abort",
        Icon::X,
        &text("recorder-abort"),
        labels,
        view.abort_enabled,
        ghost,
    ) {
        actions.push(view.abort_action);
    }
}

/// The drag handle with the state dot, the state text and the timer.
fn render_handle(ui: &mut Ui, look: &Look<'_>, view: &BarView) {
    // The dot, then the text (small, for assistive technology), then the timer when the setting shows it
    let handle = ui.horizontal(|ui| {
        let (rect, dot) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 5.0, dot_colour(look, view.state));
        sx_ui_kit::a11y::annotate(ui.ctx(), &dot, "rec-indicator");
        let text = RichText::new(state_text(look, view)).small();
        let response = ui.add(egui::Label::new(text));
        sx_ui_kit::a11y::annotate(ui.ctx(), &response, "rec-state");
        render_timer(ui, view);
    });
    sx_ui_kit::a11y::annotate(ui.ctx(), &handle.response, "rec-handle");
}

/// The timer, when the setting shows it.
fn render_timer(ui: &mut Ui, view: &BarView) {
    // Nothing without the setting
    let Some(timer) = &view.timer else {
        return;
    };
    let response = ui.add(egui::Label::new(RichText::new(timer).monospace()));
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
    let spec = IconButtonSpec {
        id: "rec-voice",
        icon: Icon::Mic,
        label: &text,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: view.voice_on,
        enabled: true,
    };
    // Branch taken only when `icon_button(ui, look.theme, &spec).clicked()`
    if icon_button(ui, look.theme, &spec).clicked() {
        actions.push(BarAction::SetMicrophone(!view.voice_on));
    }
}

/// The inline abort question; nothing while it is closed.
fn render_confirmation(ui: &mut Ui, look: &Look<'_>, view: &BarView, actions: &mut Vec<BarAction>) {
    // Only an open question draws
    if !view.confirming {
        return;
    }
    let response = ui.label(look.i18n.tr("recorder-confirm"));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "rec-confirm");
    let cancel = look.i18n.tr("recorder-confirm-cancel");
    // Branch taken only when `button(`
    if button(
        ui,
        look.theme,
        "rec-confirm-cancel",
        &cancel,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
    {
        actions.push(BarAction::CancelAbort);
    }
    let abort = look.i18n.tr("recorder-confirm-abort");
    // Branch taken only when `button(`
    if button(
        ui,
        look.theme,
        "rec-confirm-abort",
        &abort,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
    {
        actions.push(BarAction::AbortConfirmed);
    }
}

/// The encoding capsule: the percent text, a progress bar and an icon-only abort.
fn render_encoding(ui: &mut Ui, look: &Look<'_>, view: &BarView, actions: &mut Vec<BarAction>) {
    let response = ui.label(state_text(look, view));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "rec-state");
    progress_bar(
        ui,
        look.theme,
        "rec-progress",
        Some((view.percent as f32 / 100.0).clamp(0.0, 1.0)),
        140.0,
    );
    // Abort stays reachable while encoding
    let abort = look.i18n.tr("recorder-abort");
    // Branch taken only when `render_bar_button(`
    if render_bar_button(
        ui,
        look,
        "rec-abort",
        Icon::X,
        &abort,
        false,
        view.abort_enabled,
        ButtonVariant::Toolbar,
    ) {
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
