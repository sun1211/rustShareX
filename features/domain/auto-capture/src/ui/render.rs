//! Drawing of the auto capture window (S-CAP-05). Each branch of an `if`/`match` is one `render_*` call.

use super::model::{AutoView, Mode, Status};
use egui::{Align, Layout, RichText, Ui, Vec2};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_MD, H_SM, ICON_MD};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, CardActionSpec, NumberFieldSpec, ToggleKind, button_ex, card_action,
    number_field, progress_bar, radio_sized, status_bar_with, toggle,
};

/// Padding of the page (`.p20`) and the room between its cards (`.g16`).
const PAGE_PAD: i8 = 20;
/// Room between the cards and the button row.
const PAGE_GAP: f32 = 16.0;
/// The height of a radio row (`.radio { line-height: 18px }`).
const RADIO_ROW: f32 = 18.0;
/// The width of the repeat time box (`.w-md`).
const REPEAT_WIDTH: f32 = 170.0;
/// Room between the label of the repeat time and its box (`.field { gap: 6px }`).
const LABEL_GAP: f32 = 6.0;
/// The width of the countdown bar in the status bar.
const PROGRESS_WIDTH: f32 = 120.0;

/// Everything a screen is drawn with.
pub struct Look<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// What the user did in one frame.
#[derive(Clone, Debug, PartialEq)]
pub enum AutoAction {
    /// Start a run.
    Start,
    /// Stop the run.
    Stop,
    /// Ask the host for a region.
    SelectRegion,
    /// Capture the full screen (drops the stored region).
    Fullscreen,
    /// A new repeat time.
    Repeat(f64),
    /// Hide the main window while running.
    Minimize(bool),
    /// Wait for the uploads.
    Wait(bool),
}

/// The part of the window that is not stored anywhere else.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowState {
    /// The mode the user clicked; `None` follows the stored region.
    pub picked: Option<Mode>,
}

/// Full screen is chosen: remember it and tell the host to drop the region.
fn render_pick_fullscreen(state: &mut WindowState, out: &mut Vec<AutoAction>) {
    state.picked = Some(Mode::Fullscreen);
    out.push(AutoAction::Fullscreen);
}

/// The two mode radios, the custom region first.
fn render_modes(
    ui: &mut Ui,
    look: &Look<'_>,
    view: &AutoView,
    state: &mut WindowState,
    out: &mut Vec<AutoAction>,
) {
    let custom = radio_sized(
        ui,
        look.theme,
        "auto-mode-region",
        &look.i18n.tr("auto-mode-region"),
        view.mode == Mode::Region,
        !view.running,
        RADIO_ROW,
    );
    // A custom region is only a local choice until one is drawn
    if custom.clicked() {
        state.picked = Some(Mode::Region);
    }
    let full = radio_sized(
        ui,
        look.theme,
        "auto-mode-fullscreen",
        &look.i18n.tr("auto-mode-fullscreen"),
        view.mode == Mode::Fullscreen,
        !view.running,
        RADIO_ROW,
    );
    // Full screen forgets the region, so the host is told
    if full.clicked() {
        render_pick_fullscreen(state, out);
    }
}

/// The stored region as text: its numbers, or that there is none.
fn get_region_text(look: &Look<'_>, view: &AutoView) -> String {
    // The numbers as the original shows them
    match view.region {
        Some(r) => look.i18n.tr_args(
            "auto-region",
            &[
                ("x", MessageArg::Text(r.x.to_string())),
                ("y", MessageArg::Text(r.y.to_string())),
                ("width", MessageArg::Text(r.width.to_string())),
                ("height", MessageArg::Text(r.height.to_string())),
            ],
            None,
        ),
        None => look.i18n.tr("auto-no-region"),
    }
}

/// The stored region on the left and, at the right end, the small button that asks for a new one.
fn render_region(ui: &mut Ui, look: &Look<'_>, view: &AutoView, out: &mut Vec<AutoAction>) {
    let text = get_region_text(look, view);
    let select_label = look.i18n.tr("auto-select-region");
    let spec = ButtonSpec {
        id: "auto-select-region",
        label: &select_label,
        icon: Some(Icon::Scan),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: view.can_select(),
        height: H_SM,
    };
    let row = Vec2::new(ui.available_width(), H_SM);
    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
        // The button is laid first so that the text takes what is left
        let select = button_ex(ui, look.theme, &spec);
        // The overlay is the host's to open
        if select.clicked() {
            out.push(AutoAction::SelectRegion);
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let label = ui.label(
                RichText::new(text)
                    .monospace()
                    .size(12.0)
                    .color(look.theme.palette().text_secondary),
            );
            sx_ui_kit::a11y::annotate(ui.ctx(), &label, "auto-region-text");
        });
    });
}

/// The repeat time: its label over the number box with the unit inside.
fn render_repeat(ui: &mut Ui, look: &Look<'_>, view: &AutoView, out: &mut Vec<AutoAction>) {
    let label = look.i18n.tr("auto-repeat");
    let unit = look.i18n.tr("auto-seconds");
    let spec = NumberFieldSpec {
        id: "auto-repeat",
        label: &label,
        min: 1.0,
        max: 86400.0,
        step: 1.0,
        enabled: !view.running,
        width: REPEAT_WIDTH,
        suffix: Some(&unit),
    };
    let mut repeat = view.repeat;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = LABEL_GAP;
        ui.label(
            RichText::new(&label)
                .font(sx_ui_kit::fonts::font(13.0, 500))
                .color(look.theme.palette().text_secondary),
        );
        number_field(ui, look.theme, &spec, &mut repeat);
    });
    // A changed number is a new repeat time
    if (repeat - view.repeat).abs() > f64::EPSILON {
        out.push(AutoAction::Repeat(repeat));
    }
}

/// One checkbox; the answer is the new value when it was flipped.
fn render_checkbox(ui: &mut Ui, look: &Look<'_>, (id, value): (&str, bool), enabled: bool) -> Option<bool> {
    let mut on = value;
    let response = toggle(
        ui,
        look.theme,
        id,
        &look.i18n.tr(id),
        &mut on,
        ToggleKind::Checkbox,
        enabled,
    );
    response.changed().then_some(on)
}

/// The repeat time and the two checkboxes; edits become actions.
fn render_options(ui: &mut Ui, look: &Look<'_>, view: &AutoView, out: &mut Vec<AutoAction>) {
    render_repeat(ui, look, view, out);
    // A flipped box is written back
    let minimize = render_checkbox(ui, look, ("auto-minimize", view.minimize), !view.running);
    out.extend(minimize.map(AutoAction::Minimize));
    let wait = render_checkbox(ui, look, ("auto-wait", view.wait), !view.running);
    out.extend(wait.map(AutoAction::Wait));
}

/// One card with its glyph and heading.
fn render_card(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, key, icon): (&str, &str, Icon),
    body: impl FnOnce(&mut Ui),
) {
    let title = look.i18n.tr(key);
    let spec = CardActionSpec {
        id,
        title: &title,
        icon: Some(icon),
    };
    card_action(ui, look.theme, &spec, |_| (), body);
}

/// The status text of the run.
fn get_status_text(look: &Look<'_>, view: &AutoView) -> String {
    // One text per status
    match &view.status {
        // Nothing runs
        Status::Ready => look.i18n.tr("auto-status-ready"),
        // The countdown to the next shot
        Status::Running {
            seconds,
            percent,
            count,
        } => look.i18n.tr_args(
            "auto-status-running",
            &[
                ("seconds", MessageArg::Text(seconds.to_string())),
                ("percent", MessageArg::Text(percent.to_string())),
                ("count", MessageArg::Text(count.to_string())),
            ],
            None,
        ),
        // A shot is being taken
        Status::Capturing { count } => look.i18n.tr_args(
            "auto-status-capturing",
            &[("count", MessageArg::Text(count.to_string()))],
            None,
        ),
    }
}

/// How far the wait for the next shot is, as a part of one; none while nothing counts down.
fn get_progress(view: &AutoView) -> Option<f32> {
    // Only a countdown has a bar
    let Status::Running { percent, .. } = view.status else {
        return None;
    };
    Some(percent as f32 / 100.0)
}

/// The countdown bar at the right end of the status bar.
fn render_progress(ui: &mut Ui, look: &Look<'_>, fraction: f32) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let label = look.i18n.tr("auto-progress");
        let bar = progress_bar(ui, look.theme, "auto-progress", Some(fraction), PROGRESS_WIDTH);
        sx_ui_kit::a11y::set_label(ui.ctx(), &bar, &label);
    });
}

/// The status bar: the timer glyph (accent while running), the status text and the countdown bar.
fn render_status(ui: &mut Ui, look: &Look<'_>, view: &AutoView) {
    let text = get_status_text(look, view);
    let p = look.theme.palette();
    // The glyph is lit while a run counts down
    let tone = if view.running {
        look.theme.accent.start
    } else {
        p.text_secondary
    };
    status_bar_with(ui, look.theme, ("auto-status-bar", &text), |ui| {
        ui.add(Icon::Timer.image(ICON_MD).tint(tone));
        let label = ui.label(RichText::new(&text).size(12.0).color(p.text_secondary));
        sx_ui_kit::a11y::annotate(ui.ctx(), &label, "auto-status");
        // Only a countdown draws its bar
        if let Some(fraction) = get_progress(view) {
            render_progress(ui, look, fraction);
        }
    });
}

/// Start or Stop, the primary button at the right end of its row.
fn render_start_stop(ui: &mut Ui, look: &Look<'_>, view: &AutoView, out: &mut Vec<AutoAction>) {
    // The label, the glyph and the colour follow the run
    let (key, icon, variant) = if view.running {
        ("auto-stop", Icon::Square, ButtonVariant::DangerSolid)
    } else {
        ("auto-start", Icon::Play, ButtonVariant::Primary)
    };
    let label = look.i18n.tr(key);
    let spec = ButtonSpec {
        id: "auto-start-stop",
        label: &label,
        icon: Some(icon),
        hint: None,
        variant,
        active: variant == ButtonVariant::Primary,
        enabled: view.running || view.can_start(),
        height: H_MD,
    };
    let row = Vec2::new(ui.available_width(), H_MD);
    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
        // Stop while running, otherwise Start: the host does it
        if button_ex(ui, look.theme, &spec).clicked() {
            out.push(view.start_stop_action());
        }
    });
}

/// The two cards and the button under them.
fn render_page(
    ui: &mut Ui,
    look: &Look<'_>,
    view: &AutoView,
    state: &mut WindowState,
    out: &mut Vec<AutoAction>,
) {
    ui.spacing_mut().item_spacing.y = PAGE_GAP;
    // What is captured, then when
    render_card(ui, look, ("auto-area", "auto-area", Icon::Crop), |ui| {
        render_modes(ui, look, view, state, out);
        render_region(ui, look, view, out);
    });
    render_card(ui, look, ("auto-timing", "auto-timing", Icon::Timer), |ui| {
        render_options(ui, look, view, out);
    });
    render_start_stop(ui, look, view, out);
}

/// The whole window: the status bar at the bottom edge, the cards and the button above it. Returns what the user did.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    view: &AutoView,
    state: &mut WindowState,
) -> Vec<AutoAction> {
    let mut out = Vec::new();
    // The bar is placed first so the page takes what is left
    egui::Panel::bottom("auto-bar")
        .frame(egui::Frame::NONE)
        .show_separator_line(false)
        .show(ui, |ui| render_status(ui, look, view));
    egui::Frame::new()
        .inner_margin(egui::Margin::same(PAGE_PAD))
        .show(ui, |ui| render_page(ui, look, view, state, &mut out));
    out
}
