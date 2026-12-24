//! The pill of the Studio (S-STU-01): the buttons before, during and after a recording. Every branch is one `render_*` call
//! (convention §8); what is shown comes from `crate::hud_model`.

mod marquee;
mod popover;
mod window;

pub use window::{HudHost, HudWindow, Settle, get_window};
pub(crate) use window::{set, store_place};

use super::Look;
use crate::hud_model::{Hud, HudInput, Popover, Row};
use egui::{Align, Layout, RichText, Sense, Ui, UiBuilder, Vec2, vec2};
use marquee::render_marquee;
use popover::render_popover;
use sx_contracts::message::MessageArg;
use sx_recording_model::windows::format_elapsed;
use sx_studio_model::SourceName;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{ICON_MD, SPACE_4, SPACE_8};
use sx_ui_kit::widgets::{
    ButtonVariant, CapsuleButtonSpec, capsule_button, capsule_frame, capsule_separator,
};

/// Height of the row inside the pill, as in the recorder's own bar.
const ROW: f32 = 32.0;
/// Room for the name of the source.
const SOURCE_WIDTH: f32 = 130.0;

/// What the user asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum HudAction {
    /// Choose what is recorded.
    Pick,
    /// Start.
    Record,
    /// Pause, or go on.
    Pause,
    /// Stop and keep.
    Stop,
    /// Throw away and record again.
    Restart,
    /// Throw away.
    Cancel,
    /// The answer to the question whether to throw it away.
    Answer(bool),
    /// Open Home.
    Home,
    /// Hide the pill.
    Hide,
    /// Move the pill with the pointer.
    Drag,
    /// List the devices; `true` asks the system again.
    Devices(bool),
    /// A setting of the camera's picture and its value.
    Preview(&'static str, serde_json::Value),
}

/// The name of a source in words.
pub fn get_source_text(look: &Look<'_>, source: &SourceName) -> String {
    // A window brings its own name
    match source {
        SourceName::Window(title) => title.clone(),
        SourceName::Display(number) => look.i18n.tr_args(
            "studio-hud-source-display",
            &[("number", MessageArg::Int(i64::from(*number)))],
            None,
        ),
        SourceName::Area(width, height) => look.i18n.tr_args(
            "studio-hud-source-area",
            &[
                ("width", MessageArg::Int(i64::from(*width))),
                ("height", MessageArg::Int(i64::from(*height))),
            ],
            None,
        ),
    }
}

/// A number of seconds in words; 0 is no countdown.
fn get_countdown_text(look: &Look<'_>, seconds: u32) -> String {
    // Zero has words of its own
    if seconds == 0 {
        return look.i18n.tr("studio-hud-no-countdown");
    }
    let seconds = MessageArg::Int(i64::from(seconds));
    look.i18n
        .tr_args("studio-hud-seconds", &[("seconds", seconds)], None)
}

/// A button of the pill; true when clicked.
fn render_button(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, icon, label): (&str, Icon, &str),
    text: Option<&str>,
    (variant, active, enabled): (ButtonVariant, bool, bool),
) -> bool {
    let spec = CapsuleButtonSpec {
        id,
        label,
        icon,
        text,
        // Without words it is a square
        square: text.is_none().then_some(ICON_MD),
        variant,
        active,
        struck: false,
        enabled,
    };
    capsule_button(ui, look.theme, &spec).clicked()
}

/// A square button with a translated name; adds `action` when clicked.
fn render_tool(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, icon, key): (&str, Icon, &str),
    action: HudAction,
    out: &mut Vec<HudAction>,
) {
    let label = look.i18n.tr(key);
    let shown = (ButtonVariant::Ghost, false, true);
    // A click asks for the action
    if render_button(ui, look, (id, icon, &label), None, shown) {
        out.push(action);
    }
}

/// A line of text in the pill.
fn render_text(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let label = ui.label(RichText::new(text).color(look.theme.palette().text));
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, id);
}

/// What is recorded, or that nothing was chosen yet.
fn render_source(ui: &mut Ui, look: &Look<'_>, input: &HudInput, out: &mut Vec<HudAction>) {
    let name = input.source.as_ref().map(|source| get_source_text(look, source));
    let label = name.as_ref().map_or_else(
        || look.i18n.tr("studio-hud-source"),
        |name| {
            let name = MessageArg::Text(name.clone());
            look.i18n
                .tr_args("studio-hud-source-value", &[("name", name)], None)
        },
    );
    // The picker is on the screen: say so instead of the name
    let text = if input.picking {
        look.i18n.tr("studio-hud-picking")
    } else {
        name.unwrap_or_else(|| look.i18n.tr("studio-hud-source"))
    };
    let button = render_marquee(ui, look, (&label, &text), SOURCE_WIDTH, !input.is_busy());
    // A click opens the picker
    if button.clicked() {
        out.push(HudAction::Pick);
    }
}

/// The buttons that open a popover.
fn render_choices(ui: &mut Ui, look: &Look<'_>, hud: &mut Hud) {
    let countdown = get_countdown_text(look, hud.countdown());
    let choices = [
        (
            Popover::Audio,
            "s-stu-01-audio",
            Icon::Mic,
            look.i18n.tr("studio-hud-audio"),
        ),
        (
            Popover::Camera,
            "s-stu-01-camera",
            Icon::Camera,
            look.i18n.tr("studio-hud-camera"),
        ),
        (Popover::Countdown, "s-stu-01-countdown", Icon::Timer, countdown),
    ];
    // Each opens its own popover and closes the others
    for (popover, id, icon, text) in choices {
        // The open one stands out by its box; the kit's active ghost button is dark on dark
        let variant = if hud.popover == Some(popover) {
            ButtonVariant::Default
        } else {
            ButtonVariant::Ghost
        };
        let shown = (variant, false, true);
        // A click on the open one closes it
        if render_button(ui, look, (id, icon, &text), Some(&text), shown) {
            hud.toggle(popover);
        }
    }
}

/// Before a recording.
fn render_idle(ui: &mut Ui, look: &Look<'_>, hud: &mut Hud, input: &HudInput, out: &mut Vec<HudAction>) {
    render_source(ui, look, input, out);
    capsule_separator(ui, look.theme, "s-stu-01-sep-1", ICON_MD);
    render_choices(ui, look, hud);
    capsule_separator(ui, look.theme, "s-stu-01-sep-2", ICON_MD);
    render_tool(
        ui,
        look,
        ("s-stu-01-home", Icon::LayoutGrid, "studio-home"),
        HudAction::Home,
        out,
    );
    render_tool(
        ui,
        look,
        ("s-stu-01-hide", Icon::X, "studio-hud-hide"),
        HudAction::Hide,
        out,
    );
    let record = look.i18n.tr("studio-hud-record");
    let shown = (ButtonVariant::Danger, false, !input.is_busy());
    // Without a source the recorder asks for one first
    if render_button(
        ui,
        look,
        ("s-stu-01-record", Icon::Circle, &record),
        Some(&record),
        shown,
    ) {
        out.push(HudAction::Record);
    }
}

/// The countdown.
fn render_countdown(ui: &mut Ui, look: &Look<'_>, seconds: u32, out: &mut Vec<HudAction>) {
    let left = MessageArg::Int(i64::from(seconds));
    let text = look
        .i18n
        .tr_args("studio-hud-starting", &[("seconds", left)], None);
    render_text(ui, look, "s-stu-01-state", &text);
    render_tool(
        ui,
        look,
        ("s-stu-01-cancel", Icon::X, "studio-hud-cancel-countdown"),
        HudAction::Cancel,
        out,
    );
}

/// The glyph and the text of Pause or Resume.
fn get_pause(paused: bool) -> (Icon, &'static str, &'static str) {
    // The state in words, and the button that changes it
    if paused {
        (Icon::Play, "studio-hud-resume", "studio-hud-paused")
    } else {
        (Icon::Pause, "studio-hud-pause", "studio-hud-recording")
    }
}

/// During a recording and its pauses.
fn render_recording(ui: &mut Ui, look: &Look<'_>, (paused, elapsed): (bool, f64), out: &mut Vec<HudAction>) {
    let (icon, key, state) = get_pause(paused);
    // The state and the time, then the buttons
    render_text(ui, look, "s-stu-01-state", &look.i18n.tr(state));
    let time = ui.label(RichText::new(format_elapsed(elapsed)).monospace());
    sx_ui_kit::a11y::annotate(ui.ctx(), &time, "s-stu-01-time");
    capsule_separator(ui, look.theme, "s-stu-01-sep-1", ICON_MD);
    render_tool(ui, look, ("s-stu-01-pause", icon, key), HudAction::Pause, out);
    render_tool(
        ui,
        look,
        ("s-stu-01-stop", Icon::Square, "studio-hud-stop"),
        HudAction::Stop,
        out,
    );
    render_tool(
        ui,
        look,
        ("s-stu-01-restart", Icon::RotateCcw, "studio-hud-restart"),
        HudAction::Restart,
        out,
    );
    render_tool(
        ui,
        look,
        ("s-stu-01-cancel", Icon::Trash2, "studio-hud-cancel"),
        HudAction::Cancel,
        out,
    );
}

/// The files are being finished.
fn render_finishing(ui: &mut Ui, look: &Look<'_>) {
    render_text(ui, look, "s-stu-01-state", &look.i18n.tr("studio-hud-finishing"));
}

/// Whether to throw the recording away.
fn render_question(ui: &mut Ui, look: &Look<'_>, out: &mut Vec<HudAction>) {
    render_text(ui, look, "s-stu-01-state", &look.i18n.tr("studio-hud-ask"));
    let answers = [
        (
            "s-stu-01-discard",
            Icon::Trash2,
            "studio-hud-discard",
            ButtonVariant::Danger,
            true,
        ),
        (
            "s-stu-01-keep",
            Icon::Check,
            "studio-hud-keep",
            ButtonVariant::Ghost,
            false,
        ),
    ];
    // Yes and no
    for (id, icon, key, variant, yes) in answers {
        let label = look.i18n.tr(key);
        // The recorder waits for the answer
        if render_button(ui, look, (id, icon, &label), Some(&label), (variant, false, true)) {
            out.push(HudAction::Answer(yes));
        }
    }
}

/// The buttons of the state.
fn render_row(
    ui: &mut Ui,
    look: &Look<'_>,
    hud: &mut Hud,
    (input, now): (&HudInput, f64),
    out: &mut Vec<HudAction>,
) {
    let elapsed = hud.elapsed(now);
    // One row per state
    match hud.row(input) {
        Row::Idle => render_idle(ui, look, hud, input, out),
        Row::Countdown(seconds) => render_countdown(ui, look, seconds, out),
        Row::Recording => render_recording(ui, look, (false, elapsed), out),
        Row::Paused => render_recording(ui, look, (true, elapsed), out),
        Row::Finishing => render_finishing(ui, look),
        Row::AskCancel => render_question(ui, look, out),
    }
}

/// The pill with its open popover, above it (`up`) or below, and what the user asked for. `now` is the time in ms.
pub fn render_hud(
    ui: &mut Ui,
    look: &Look<'_>,
    hud: &mut Hud,
    (input, now): (&HudInput, f64),
    up: bool,
) -> Vec<HudAction> {
    let mut out = Vec::new();
    // The popover grows away from the pill
    let direction = if up {
        Layout::bottom_up(Align::Center)
    } else {
        Layout::top_down(Align::Center)
    };
    let place = ui.max_rect();
    ui.scope_builder(UiBuilder::new().max_rect(place).layout(direction), |ui| {
        ui.spacing_mut().item_spacing.y = SPACE_8;
        // Only a known size can be put in the middle: the one of the pass before
        let id = ui.scope_id().with("pill-size");
        let known: Vec2 = ui.data(|data| data.get_temp(id)).unwrap_or_default();
        let pill = ui.allocate_ui_with_layout(known, Layout::left_to_right(Align::Min), |ui| {
            capsule_frame(look.theme).show(ui, |ui| {
                // A drag moves the pill. It senses clicks too, so that it waits for a movement and a press on a button stays a click
                let sense = Sense::click_and_drag();
                let grip = ui.interact(ui.max_rect(), ui.scope_id().with("grip"), sense);
                // The window system moves the window from here on
                if grip.drag_started() {
                    out.push(HudAction::Drag);
                }
                // Words are part of the handle, not text to select
                ui.style_mut().interaction.selectable_labels = false;
                ui.allocate_ui_with_layout(vec2(0.0, ROW), Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_4;
                    render_row(ui, look, hud, (input, now), &mut out);
                });
            })
        });
        let frame = pill.inner;
        let size = frame.response.rect.size();
        let clicked = ui.input(|input| input.pointer.any_click());
        // A new size is drawn again at once, but never a click twice
        if (size - known).length() > 0.5 && !clicked {
            ui.ctx().request_discard("the size of the pill");
        }
        ui.data_mut(|data| data.insert_temp(id, size));
        sx_ui_kit::a11y::annotate(ui.ctx(), &frame.response, "s-stu-01-pill");
        render_popover(ui, look, hud, input, &mut out);
    });
    out
}
