//! Drawing of the auto capture window (S-CAP-05). Each branch of an `if`/`match` is one `render_*` call.

use super::model::{AutoView, Mode, Status};
use egui::Ui;
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, NumberFieldSpec, ToggleKind, button, number_field, toggle};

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

/// The two mode buttons (radio behaviour).
fn render_modes(
    ui: &mut Ui,
    look: &Look<'_>,
    view: &AutoView,
    state: &mut WindowState,
    out: &mut Vec<AutoAction>,
) {
    ui.horizontal(|ui| {
        let t = |key: &str| look.i18n.tr(key);
        let full = button(
            ui,
            look.theme,
            "auto-mode-fullscreen",
            &t("auto-mode-fullscreen"),
            ButtonVariant::Picker,
            view.mode == Mode::Fullscreen,
            !view.running,
        );
        // Full screen forgets the region, so the host is told
        if full.clicked() {
            render_pick_fullscreen(state, out);
        }
        let custom = button(
            ui,
            look.theme,
            "auto-mode-region",
            &t("auto-mode-region"),
            ButtonVariant::Picker,
            view.mode == Mode::Region,
            !view.running,
        );
        // A custom region is only a local choice until one is drawn
        if custom.clicked() {
            state.picked = Some(Mode::Region);
        }
    });
}

/// The stored region as text and the button that asks for a new one.
fn render_region(ui: &mut Ui, look: &Look<'_>, view: &AutoView, out: &mut Vec<AutoAction>) {
    ui.horizontal(|ui| {
        // The text shows the numbers when a region is stored
        let text = match view.region {
            // The numbers as the original shows them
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
        };
        let label = ui.label(text);
        sx_ui_kit::a11y::annotate(ui.ctx(), &label, "auto-region-text");
        let select = button(
            ui,
            look.theme,
            "auto-select-region",
            &look.i18n.tr("auto-select-region"),
            ButtonVariant::Default,
            false,
            view.can_select(),
        );
        // The overlay is the host's to open
        if select.clicked() {
            out.push(AutoAction::SelectRegion);
        }
    });
}

/// The repeat time and the two checkboxes; edits become actions.
fn render_options(ui: &mut Ui, look: &Look<'_>, view: &AutoView, out: &mut Vec<AutoAction>) {
    let label = look.i18n.tr("auto-repeat");
    let spec = NumberFieldSpec {
        id: "auto-repeat",
        label: &label,
        min: 1.0,
        max: 86400.0,
        step: 1.0,
        enabled: !view.running,
        width: 140.0,
        suffix: None,
    };
    let mut repeat = view.repeat;
    ui.horizontal(|ui| {
        ui.label(&label);
        number_field(ui, look.theme, &spec, &mut repeat);
    });
    // A changed number is a new repeat time
    if (repeat - view.repeat).abs() > f64::EPSILON {
        out.push(AutoAction::Repeat(repeat));
    }
    let mut minimize = view.minimize;
    let changed = toggle(
        ui,
        look.theme,
        "auto-minimize",
        &look.i18n.tr("auto-minimize"),
        &mut minimize,
        ToggleKind::Checkbox,
        !view.running,
    );
    // A flipped box is written back
    if changed.changed() {
        out.push(AutoAction::Minimize(minimize));
    }
    let mut wait = view.wait;
    let changed = toggle(
        ui,
        look.theme,
        "auto-wait",
        &look.i18n.tr("auto-wait"),
        &mut wait,
        ToggleKind::Checkbox,
        !view.running,
    );
    // A flipped box is written back
    if changed.changed() {
        out.push(AutoAction::Wait(wait));
    }
}

/// The status text.
fn render_status(ui: &mut Ui, look: &Look<'_>, view: &AutoView) {
    // One text per status
    let text = match &view.status {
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
    };
    let label = ui.label(text);
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, "auto-status");
}

/// Start or Stop.
fn render_start_stop(ui: &mut Ui, look: &Look<'_>, view: &AutoView, out: &mut Vec<AutoAction>) {
    // The label follows the run
    let key = if view.running { "auto-stop" } else { "auto-start" };
    let enabled = view.running || view.can_start();
    // Stop while running, otherwise Start
    let response = button(
        ui,
        look.theme,
        "auto-start-stop",
        &look.i18n.tr(key),
        ButtonVariant::Default,
        false,
        enabled,
    );
    // The run is started or stopped by the host
    if response.clicked() {
        out.push(view.start_stop_action());
    }
}

/// The whole window; returns what the user did.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    view: &AutoView,
    state: &mut WindowState,
) -> Vec<AutoAction> {
    // The window is one column of five parts
    let mut out = Vec::new();
    ui.vertical(|ui| {
        render_modes(ui, look, view, state, &mut out);
        render_region(ui, look, view, &mut out);
        render_options(ui, look, view, &mut out);
        render_status(ui, look, view);
        render_start_stop(ui, look, view, &mut out);
    });
    out
}
