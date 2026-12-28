//! The recorder setup bar (S-REC-02, F-REC-21): the toolbar shown by the region before recording. It edits a draft of
//! the capture settings and answers the host with Record or Cancel; the draft is committed either way.
//!
//! Original: `ScreenRecorderBarWindow`. Ported from: `$TS packages/ui-dom/src/recording/recorder-setup.tsx`. The model
//! (source views, toggles, delay labels) is `sx_recording_model::setup_bar`; here is only the draft state and drawing.

use super::render::{Look, render_line};
use egui::{RichText, Ui};
use sx_recording_model::devices::DeviceCatalog;
use sx_recording_model::setup_bar::{
    START_DELAY_PRESETS, SetupCapture, SetupSourceKind, SetupSourceView, set_setup_device, setup_error,
    setup_source_view, start_delay_label, start_delay_tooltip, toggle_setup_source,
};
use sx_shell::escape::{confirm_escape, is_escape_pressed};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{ICON_MD, ICON_SM};
use sx_ui_kit::widgets::{
    ButtonVariant, CapsuleButtonSpec, NumberFieldSpec, SelectOption, SelectSpec, TabSpec, ToggleKind, button,
    capsule_button, capsule_frame, number_field, select, tabs, toggle,
};

/// The mouse highlighter's options the bar edits.
#[derive(Clone, Debug, PartialEq)]
pub struct Highlighter {
    /// Highlight left clicks.
    pub primary: bool,
    /// Highlight right clicks.
    pub secondary: bool,
    /// Highlight middle clicks.
    pub middle: bool,
    /// Circle radius in pixels.
    pub radius: f64,
}

impl Default for Highlighter {
    fn default() -> Self {
        Self {
            primary: true,
            secondary: true,
            middle: true,
            radius: 20.0,
        }
    }
}

/// The panel open under the toolbar; one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    /// A source's device panel.
    Source(SetupSourceKind),
    /// The start delay.
    Delay,
    /// The mouse highlighter.
    Highlighter,
    /// Recording and bar options.
    Options,
}

/// What the bar answers the host with.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupAnswer {
    /// Record (true) or cancel (false).
    pub record: bool,
    /// The edited draft; committed either way.
    pub capture: SetupCapture,
    /// The edited highlighter options.
    pub highlighter: Highlighter,
}

/// The bar's state: the draft, the device list and which panel is open.
#[derive(Clone, Debug)]
pub struct SetupState {
    /// The draft of the capture settings.
    pub capture: SetupCapture,
    /// The draft of the highlighter options.
    pub highlighter: Highlighter,
    /// The devices, once listed.
    pub catalog: Option<DeviceCatalog>,
    /// The OS can record system audio without a listed device.
    pub system_audio_helper: bool,
    /// The open panel.
    pub panel: Option<Panel>,
    /// Selected tab of the camera panel (0 overlay, 1 capture).
    pub camera_tab: usize,
    /// Selected tab of the options panel (0 recording, 1 bar).
    pub options_tab: usize,
    /// The user asked for a device list refresh; the host answers by replacing `catalog`.
    pub refresh_requested: bool,
}

impl SetupState {
    /// A bar opened with `capture` and the devices known so far.
    pub fn new(capture: SetupCapture, catalog: Option<DeviceCatalog>, system_audio_helper: bool) -> Self {
        Self {
            capture,
            highlighter: Highlighter::default(),
            catalog,
            system_audio_helper,
            panel: None,
            camera_tab: 0,
            options_tab: 0,
            refresh_requested: false,
        }
    }

    /// The answer for Record or Cancel.
    fn answer(&self, record: bool) -> SetupAnswer {
        SetupAnswer {
            record,
            capture: self.capture.clone(),
            highlighter: self.highlighter.clone(),
        }
    }

    /// The three sources as the toolbar reads them.
    fn views(&self) -> Vec<SetupSourceView> {
        [
            SetupSourceKind::SystemAudio,
            SetupSourceKind::Microphone,
            SetupSourceKind::Camera,
        ]
        .into_iter()
        .map(|kind| {
            setup_source_view(
                kind,
                &self.capture,
                self.catalog.as_ref(),
                self.system_audio_helper,
            )
        })
        .collect()
    }

    /// Opens `panel`, or closes it when it is the open one.
    fn toggle_panel(&mut self, panel: Panel) {
        self.panel = (self.panel != Some(panel)).then_some(panel);
    }
}

/// The id fragment of a source.
fn slug(kind: SetupSourceKind) -> &'static str {
    match kind {
        SetupSourceKind::SystemAudio => "system-audio",
        SetupSourceKind::Microphone => "microphone",
        SetupSourceKind::Camera => "camera",
    }
}

/// The icon of a source.
fn source_icon(kind: SetupSourceKind) -> Icon {
    match kind {
        SetupSourceKind::SystemAudio => Icon::Volume2,
        SetupSourceKind::Microphone => Icon::Mic,
        SetupSourceKind::Camera => Icon::Camera,
    }
}

/// The height of the row inside the pill (the 20 px separator and its 6 px margins).
const PILL_ROW: f32 = 32.0;
/// Room between the parts of the pill (`.capsule-bar { gap: 2px }`).
const PILL_GAP: f32 = 2.0;

/// An icon button of the toolbar; true when clicked.
fn render_tool(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, icon, label): (&str, Icon, &str),
    (active, enabled): (bool, bool),
) -> bool {
    let spec = CapsuleButtonSpec {
        id,
        label,
        icon,
        text: None,
        square: None,
        variant: ButtonVariant::Ghost,
        active,
        struck: false,
        enabled,
    };
    capsule_button(ui, look.theme, &spec).clicked()
}

/// The small square button beside a tool that opens its panel; true when clicked.
fn render_arrow(ui: &mut Ui, look: &Look<'_>, id: &str, label: &str) -> bool {
    let spec = CapsuleButtonSpec {
        id,
        label,
        icon: Icon::ChevronDown,
        text: None,
        square: Some(ICON_SM),
        variant: ButtonVariant::Ghost,
        active: false,
        struck: false,
        enabled: true,
    };
    capsule_button(ui, look.theme, &spec).clicked()
}

/// The bar. Returns the answer in the frame the user pressed Record, Cancel or Escape.
pub fn render_setup(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState) -> Option<SetupAnswer> {
    // Escape cancels like the Cancel button, after the question
    let pressed = is_escape_pressed(ui.ctx());
    let escape = confirm_escape(ui.ctx(), look.theme, look.i18n, pressed).then_some(false);
    let views = state.views();
    let error = setup_error(&views);
    let mut decision = None;
    ui.vertical(|ui| {
        // The pill is only as wide as its buttons
        capsule_frame(look.theme).show(ui, |ui| {
            decision = render_toolbar(ui, look, state, &views, error.is_none());
        });
        render_error(ui, look, error);
        render_open_panel(ui, look, state, &views);
    });
    decision.or(escape).map(|record| state.answer(record))
}

/// The record button, outlined in the error colour; true when clicked.
fn render_record(ui: &mut Ui, look: &Look<'_>, can_record: bool) -> bool {
    let label = look.i18n.tr("recorder-setup-record");
    let spec = CapsuleButtonSpec {
        id: "rec-setup-record",
        label: &label,
        icon: Icon::Circle,
        text: None,
        square: None,
        variant: ButtonVariant::Danger,
        active: false,
        struck: false,
        enabled: can_record,
    };
    capsule_button(ui, look.theme, &spec).clicked()
}

/// The options button and Cancel at the end of the pill; `Some(false)` is Cancel.
fn render_end_tools(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState) -> Option<bool> {
    let options = look.i18n.tr("recorder-setup-options");
    let shown = (state.panel == Some(Panel::Options), true);
    // A click opens or closes the options
    if render_tool(ui, look, ("rec-setup-options", Icon::Settings, &options), shown) {
        state.toggle_panel(Panel::Options);
    }
    let cancel = look.i18n.tr("recorder-setup-cancel");
    let spec = CapsuleButtonSpec {
        id: "rec-setup-cancel",
        label: &cancel,
        icon: Icon::X,
        text: None,
        square: Some(ICON_MD),
        variant: ButtonVariant::Ghost,
        active: false,
        struck: false,
        enabled: true,
    };
    capsule_button(ui, look.theme, &spec).clicked().then_some(false)
}

/// The toolbar; `Some(true)` is Record, `Some(false)` Cancel.
fn render_toolbar(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &mut SetupState,
    views: &[SetupSourceView],
    can_record: bool,
) -> Option<bool> {
    // The steps of render toolbar, in order
    let mut decision = None;
    ui.spacing_mut().interact_size.y = PILL_ROW;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(PILL_GAP, 0.0);
        ui.set_min_height(PILL_ROW);
        decision = render_record(ui, look, can_record).then_some(true);
        render_line(ui, look);
        views.iter().for_each(|view| render_source(ui, look, state, view));
        // The second line parts the sources from the delay, cursor and highlighter
        render_line(ui, look);
        render_delay_tools(ui, look, state);
        render_cursor_tools(ui, look, state);
        render_line(ui, look);
        decision = decision.or(render_end_tools(ui, look, state));
    });
    decision
}

/// One source: the toggle and the arrow that opens its panel.
fn render_source(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState, view: &SetupSourceView) {
    let id = format!("rec-setup-{}", slug(view.kind));
    let label = format!("{}: {}", view.label, view.device_name);
    let shown = (view.enabled, view.toggle_enabled);
    // A click switches the source on or off
    if render_tool(ui, look, (&id, source_icon(view.kind), &label), shown) {
        state.capture = toggle_setup_source(&state.capture, view, !view.enabled);
    }
    let panel_id = format!("{id}-panel");
    let settings = look.i18n.tr_args(
        "recorder-setup-settings",
        &[(
            "name",
            sx_contracts::message::MessageArg::Text(view.label.to_owned()),
        )],
        None,
    );
    // The arrow opens or closes the source's panel
    if render_arrow(ui, look, &panel_id, &settings) {
        state.toggle_panel(Panel::Source(view.kind));
    }
}

/// The start-delay toggle and its panel arrow.
fn render_delay_tools(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState) {
    let enabled = state.capture.start_delay_enabled;
    let label = format!(
        "{}: {}",
        look.i18n.tr("recorder-setup-delay"),
        start_delay_tooltip(&state.capture)
    );
    // A click switches the start delay
    if render_tool(
        ui,
        look,
        ("rec-setup-delay", Icon::Timer, &label),
        (enabled, true),
    ) {
        state.capture.start_delay_enabled = !enabled;
    }
    let settings = look.i18n.tr("recorder-setup-delay-settings");
    // The arrow opens or closes the delay panel
    if render_arrow(ui, look, "rec-setup-delay-panel", &settings) {
        state.toggle_panel(Panel::Delay);
    }
}

/// The cursor toggle, the highlighter toggle and its panel arrow.
fn render_cursor_tools(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState) {
    let cursor = look.i18n.tr("recorder-setup-cursor");
    let shown = (state.capture.show_cursor, true);
    // A click switches the cursor in the recording
    if render_tool(
        ui,
        look,
        ("rec-setup-cursor", Icon::MousePointer2, &cursor),
        shown,
    ) {
        state.capture.show_cursor = !state.capture.show_cursor;
    }
    let highlighter = look.i18n.tr("recorder-setup-highlighter");
    let on = state.capture.mouse_highlighter;
    let spec = ("rec-setup-highlighter", Icon::Sparkles, highlighter.as_str());
    // A click switches the mouse highlighter
    if render_tool(ui, look, spec, (on, true)) {
        state.capture.mouse_highlighter = !on;
    }
    let settings = look.i18n.tr("recorder-setup-highlighter-settings");
    // The arrow opens or closes the highlighter panel
    if render_arrow(ui, look, "rec-setup-highlighter-panel", &settings) {
        state.toggle_panel(Panel::Highlighter);
    }
}

/// The error line; nothing without an error.
fn render_error(ui: &mut Ui, look: &Look<'_>, error: Option<&'static str>) {
    // Only an enabled source that cannot be recorded draws the line
    let Some(text) = error else {
        return;
    };
    let response = ui.label(RichText::new(text).color(look.theme.palette().error));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "rec-setup-error");
}

/// The open panel; nothing while all are closed.
fn render_open_panel(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState, views: &[SetupSourceView]) {
    // A source panel needs its view; the other panels need none
    let Some(panel) = state.panel else {
        return;
    };
    // One arm per case of `ui.group(|ui| match panel`
    ui.group(|ui| match panel {
        Panel::Source(kind) => render_source_panel(ui, look, state, views, kind),
        Panel::Delay => render_delay_panel(ui, look, state),
        Panel::Highlighter => render_highlighter_panel(ui, look, state),
        Panel::Options => render_options_panel(ui, look, state),
    });
}

/// Names a panel body for assistive technology and tests.
pub(super) fn mark_body(ui: &Ui, id: &str) {
    sx_ui_kit::a11y::describe_ui(ui, egui::accesskit::Role::Group, id, id);
}

/// A number box over an `f64`; true when the value changed.
pub(super) fn render_number(
    ui: &mut Ui,
    look: &Look<'_>,
    id: &str,
    label: &str,
    range: (f64, f64),
    value: &mut f64,
    enabled: bool,
) -> bool {
    let spec = NumberFieldSpec {
        id,
        label,
        min: range.0,
        max: range.1,
        step: 1.0,
        enabled,
        width: 120.0,
        suffix: None,
    };
    ui.label(label);
    number_field(ui, look.theme, &spec, value).changed()
}

/// A checkbox over a `bool`.
pub(super) fn render_check(ui: &mut Ui, look: &Look<'_>, id: &str, key: &str, value: &mut bool) {
    let label = look.i18n.tr(key);
    toggle(ui, look.theme, id, &label, value, ToggleKind::Checkbox, true);
}

/// A select over `(value, label)` pairs; the chosen value, when the user changed it.
fn render_choice(
    ui: &mut Ui,
    look: &Look<'_>,
    id: &str,
    label: &str,
    options: &[(String, String)],
    current: &str,
) -> Option<String> {
    render_choice_when(ui, look, id, label, options, current, true)
}

/// A select that can be switched off.
#[allow(
    clippy::too_many_arguments,
    reason = "a widget id, label, list, current value and enabled flag are all needed"
)]
pub(super) fn render_choice_when(
    ui: &mut Ui,
    look: &Look<'_>,
    id: &str,
    label: &str,
    options: &[(String, String)],
    current: &str,
    enabled: bool,
) -> Option<String> {
    let entries: Vec<SelectOption<'_>> = options
        .iter()
        .map(|(_, text)| SelectOption {
            label: text,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id,
        label,
        options: &entries,
        placeholder: "",
        enabled,
        width: 260.0,
    };
    let mut selected = options.iter().position(|(value, _)| value == current);
    let before = selected;
    ui.label(label);
    select(ui, look.theme, &spec, &mut selected);
    // Only a changed selection reports
    (selected != before)
        .then(|| {
            selected
                .and_then(|i| options.get(i))
                .map(|(value, _)| value.clone())
        })
        .flatten()
}

/// A source's device panel: device, refresh, gain and (camera) the overlay and capture tabs.
fn render_source_panel(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &mut SetupState,
    views: &[SetupSourceView],
    kind: SetupSourceKind,
) {
    // A missing value ends the step here
    let Some(view) = views.iter().find(|v| v.kind == kind) else {
        // Nothing more to do on this path
        return;
    };
    let id = format!("rec-setup-{}", slug(kind));
    mark_body(ui, &format!("{id}-body"));
    let options: Vec<(String, String)> = view
        .choices
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    let label = look.i18n.tr("recorder-setup-device");
    // Branch taken only when `Some(chosen) = render_choice(`
    if let Some(chosen) = render_choice(
        ui,
        look,
        &format!("{id}-device"),
        &label,
        &options,
        &view.selected,
    ) {
        state.capture = set_setup_device(&state.capture, kind, &chosen);
    }
    let refresh = look.i18n.tr("recorder-setup-refresh");
    // Branch taken only when `button(`
    if button(
        ui,
        look.theme,
        &format!("{id}-refresh"),
        &refresh,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
    {
        state.refresh_requested = true;
    }
    render_source_extras(ui, look, state, kind);
}

/// The gain of an audio source, or the tabs of the camera.
fn render_source_extras(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState, kind: SetupSourceKind) {
    match kind {
        SetupSourceKind::SystemAudio => render_gain(
            ui,
            look,
            "rec-setup-system-audio-gain",
            &mut state.capture.system_audio_gain,
        ),
        SetupSourceKind::Microphone => render_gain(
            ui,
            look,
            "rec-setup-microphone-gain",
            &mut state.capture.microphone_gain,
        ),
        SetupSourceKind::Camera => render_camera_tabs(ui, look, state),
    }
}

/// The recording volume: the setting holds a multiplier, the box a percent.
fn render_gain(ui: &mut Ui, look: &Look<'_>, id: &str, gain: &mut f64) {
    let mut percent = (*gain * 100.0).round();
    let label = look.i18n.tr("recorder-setup-volume");
    // A changed percent goes back as a multiplier
    if render_number(ui, look, id, &label, (0.0, 200.0), &mut percent, true) {
        *gain = percent / 100.0;
    }
}

/// The camera's Overlay and Capture tabs.
fn render_camera_tabs(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState) {
    let overlay = look.i18n.tr("recorder-setup-overlay");
    let capture = look.i18n.tr("recorder-setup-capture-tab");
    let specs = [
        TabSpec {
            id: "rec-setup-camera-tabs-overlay",
            label: &overlay,
            enabled: true,
        },
        TabSpec {
            id: "rec-setup-camera-tabs-capture",
            label: &capture,
            enabled: true,
        },
    ];
    let label = look.i18n.tr("recorder-setup-camera-tabs");
    tabs(
        ui,
        look.theme,
        "rec-setup-camera-tabs",
        &label,
        &specs,
        &mut state.camera_tab,
    );
    // One arm per case of `state.camera_tab`
    match state.camera_tab {
        0 => render_camera_overlay(ui, look, state),
        _ => render_camera_capture(ui, look, state),
    }
}

/// Shape, placement, width and margin of the camera overlay.
fn render_camera_overlay(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState) {
    mark_body(ui, "rec-setup-camera-overlay");
    let t = |key: &str| look.i18n.tr(key);
    let shapes = [
        ("Rectangle".to_owned(), t("recorder-setup-shape-rectangle")),
        ("Circle".to_owned(), t("recorder-setup-shape-circle")),
    ];
    // Branch taken only when `Some(v) = render_choice(`
    if let Some(v) = render_choice(
        ui,
        look,
        "rec-setup-camera-shape",
        &t("recorder-setup-shape"),
        &shapes,
        &state.capture.camera_shape,
    ) {
        state.capture.camera_shape = v;
    }
    let positions = [
        ("TopLeft".to_owned(), t("recorder-setup-pos-top-left")),
        ("TopRight".to_owned(), t("recorder-setup-pos-top-right")),
        ("BottomLeft".to_owned(), t("recorder-setup-pos-bottom-left")),
        ("BottomRight".to_owned(), t("recorder-setup-pos-bottom-right")),
    ];
    // Branch taken only when `Some(v) = render_choice(`
    if let Some(v) = render_choice(
        ui,
        look,
        "rec-setup-camera-position",
        &t("recorder-setup-placement"),
        &positions,
        &state.capture.camera_position,
    ) {
        state.capture.camera_position = v;
    }
    render_int(
        ui,
        look,
        "rec-setup-camera-width",
        "recorder-setup-width",
        (5.0, 100.0),
        &mut state.capture.camera_width_percent,
    );
    render_int(
        ui,
        look,
        "rec-setup-camera-margin",
        "recorder-setup-margin",
        (0.0, 500.0),
        &mut state.capture.camera_margin,
    );
}

/// Resolution and FPS of the camera capture.
fn render_camera_capture(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState) {
    mark_body(ui, "rec-setup-camera-capture");
    let resolutions = [
        ("Size640x480".to_owned(), "640 x 480".to_owned()),
        ("Size1280x720".to_owned(), "1280 x 720".to_owned()),
        ("Size1920x1080".to_owned(), "1920 x 1080".to_owned()),
    ];
    let label = look.i18n.tr("recorder-setup-resolution");
    // Branch taken only when `Some(v) = render_choice(`
    if let Some(v) = render_choice(
        ui,
        look,
        "rec-setup-camera-resolution",
        &label,
        &resolutions,
        &state.capture.camera_resolution,
    ) {
        state.capture.camera_resolution = v;
    }
    render_int(
        ui,
        look,
        "rec-setup-camera-fps",
        "recorder-setup-camera-fps",
        (1.0, 60.0),
        &mut state.capture.camera_fps,
    );
}

/// A whole-number box over an `i64` setting.
fn render_int(ui: &mut Ui, look: &Look<'_>, id: &str, key: &str, range: (f64, f64), value: &mut i64) {
    let mut number = *value as f64;
    let label = look.i18n.tr(key);
    // A changed box goes back as a whole number
    if render_number(ui, look, id, &label, range, &mut number, true) {
        *value = number.round() as i64;
    }
}

/// The delay toggle and the presets; a preset also turns the delay on.
fn render_delay_panel(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState) {
    mark_body(ui, "rec-setup-delay-body");
    render_check(
        ui,
        look,
        "rec-setup-delay-enabled",
        "recorder-setup-delay-on",
        &mut state.capture.start_delay_enabled,
    );
    ui.horizontal(|ui| {
        // Visit each `seconds in START_DELAY_PRESETS`
        for seconds in START_DELAY_PRESETS {
            let active = (state.capture.start_delay - f64::from(seconds)).abs() < f64::EPSILON;
            let label = start_delay_label(f64::from(seconds));
            let id = format!("rec-setup-delay-{seconds}");
            let clicked = button(ui, look.theme, &id, &label, ButtonVariant::Default, active, true).clicked();
            apply_preset(state, clicked, seconds);
        }
    });
}

/// A clicked preset sets the delay and turns it on.
fn apply_preset(state: &mut SetupState, clicked: bool, seconds: u32) {
    // Nothing clicked, nothing changes
    if !clicked {
        return;
    }
    state.capture.start_delay = f64::from(seconds);
    state.capture.start_delay_enabled = true;
}

/// The click kinds and radius of the mouse highlighter.
fn render_highlighter_panel(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState) {
    // The steps of render highlighter panel, in order
    mark_body(ui, "rec-setup-highlighter-body");
    render_check(
        ui,
        look,
        "rec-setup-hl-primary",
        "recorder-setup-hl-primary",
        &mut state.highlighter.primary,
    );
    render_check(
        ui,
        look,
        "rec-setup-hl-secondary",
        "recorder-setup-hl-secondary",
        &mut state.highlighter.secondary,
    );
    render_check(
        ui,
        look,
        "rec-setup-hl-middle",
        "recorder-setup-hl-middle",
        &mut state.highlighter.middle,
    );
    let label = look.i18n.tr("recorder-setup-hl-radius");
    render_number(
        ui,
        look,
        "rec-setup-hl-radius",
        &label,
        (1.0, 500.0),
        &mut state.highlighter.radius,
        true,
    );
}

/// The options panel: Recording and Bar tabs.
fn render_options_panel(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState) {
    mark_body(ui, "rec-setup-options-body");
    let recording = look.i18n.tr("recorder-setup-recording-tab");
    let bar = look.i18n.tr("recorder-setup-bar-tab");
    let specs = [
        TabSpec {
            id: "rec-setup-options-tabs-recording",
            label: &recording,
            enabled: true,
        },
        TabSpec {
            id: "rec-setup-options-tabs-bar",
            label: &bar,
            enabled: true,
        },
    ];
    let label = look.i18n.tr("recorder-setup-options-tabs");
    tabs(
        ui,
        look.theme,
        "rec-setup-options-tabs",
        &label,
        &specs,
        &mut state.options_tab,
    );
    // One arm per case of `state.options_tab`
    match state.options_tab {
        0 => render_options_recording(ui, look, state),
        _ => render_options_bar(ui, look, state),
    }
}

/// FPS, bitrate and the fixed duration.
fn render_options_recording(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState) {
    // The steps of render options recording, in order
    mark_body(ui, "rec-setup-options-recording");
    render_int(
        ui,
        look,
        "rec-setup-fps",
        "recorder-setup-fps",
        (1.0, 120.0),
        &mut state.capture.fps,
    );
    render_int(
        ui,
        look,
        "rec-setup-bitrate",
        "recorder-setup-bitrate",
        (100.0, 200_000.0),
        &mut state.capture.video_bitrate,
    );
    render_check(
        ui,
        look,
        "rec-setup-fixed",
        "recorder-setup-fixed",
        &mut state.capture.fixed_duration,
    );
    let label = look.i18n.tr("recorder-setup-duration");
    let enabled = state.capture.fixed_duration;
    render_number(
        ui,
        look,
        "rec-setup-duration",
        &label,
        (1.0, 86_400.0),
        &mut state.capture.duration,
        enabled,
    );
}

/// What the bar shows: the bar itself, the timer and the button labels.
fn render_options_bar(ui: &mut Ui, look: &Look<'_>, state: &mut SetupState) {
    mark_body(ui, "rec-setup-options-bar");
    render_check(
        ui,
        look,
        "rec-setup-show-bar",
        "recorder-setup-show-bar",
        &mut state.capture.show_bar,
    );
    render_check(
        ui,
        look,
        "rec-setup-show-timer",
        "recorder-setup-show-timer",
        &mut state.capture.show_timer,
    );
    render_check(
        ui,
        look,
        "rec-setup-show-labels",
        "recorder-setup-show-labels",
        &mut state.capture.show_button_labels,
    );
}
