//! The popovers of the pill: sound, camera and countdown.

use super::super::Look;
use super::super::webcam_preview::get_shape_key;
use super::{HudAction, get_countdown_text, render_tool};
use crate::hud_model::{COUNTDOWNS, Hud, HudInput, Popover, PreviewLook};
use egui::{RichText, Ui};
use serde_json::json;
use sx_recording_model::setup_bar::{
    SetupCapture, SetupSourceKind, SetupSourceView, set_setup_device, toggle_setup_source,
};
use sx_studio_model::WebcamShape;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::SPACE_4;
use sx_ui_kit::widgets::{ToggleKind, card, classic_scroll_area, radio, toggle};

/// Width of a popover.
const WIDTH: f32 = 300.0;
/// Height of a list of devices before it scrolls.
const LIST: f32 = 110.0;

/// A line of explanation.
fn render_hint(ui: &mut Ui, look: &Look<'_>, id: &str, key: &str) {
    let label = ui.label(RichText::new(look.i18n.tr(key)).color(look.theme.palette().text_secondary));
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, id);
}

/// The sound of the computer: a switch, off with a reason where the system cannot record it.
fn render_computer_audio(ui: &mut Ui, look: &Look<'_>, hud: &mut Hud, input: &HudInput) {
    let view = hud.view(SetupSourceKind::SystemAudio, input);
    let label = look.i18n.tr("studio-hud-computer-audio");
    let mut on = view.enabled;
    let id = "s-stu-01-computer-audio";
    // Switched on only where it can be recorded
    if toggle(
        ui,
        look.theme,
        id,
        &label,
        &mut on,
        ToggleKind::Switch,
        view.toggle_enabled,
    )
    .changed()
    {
        hud.draft = toggle_setup_source(&hud.draft, &view, on);
    }
    // The reason, once the devices are known
    if input.devices.is_some() && !view.available {
        render_hint(
            ui,
            look,
            "s-stu-01-computer-audio-hint",
            "studio-hud-computer-audio-hint",
        );
    }
}

/// Whether the list holds a device besides the default entry.
fn has_devices(view: &SetupSourceView) -> bool {
    view.available || view.choices.len() > 1
}

/// Off and the devices of a source, one of them chosen. `ids` is the start of the ids.
fn render_devices(ui: &mut Ui, look: &Look<'_>, hud: &mut Hud, view: &SetupSourceView, ids: &str) {
    let off = look.i18n.tr("studio-hud-off");
    // The source is left out
    if radio(ui, look.theme, &format!("{ids}-off"), &off, !view.enabled, true).clicked() {
        hud.draft = toggle_setup_source(&hud.draft, view, false);
    }
    // Nothing to choose from
    if has_devices(view) {
        render_choices(ui, look, hud, view, ids);
    } else {
        render_hint(ui, look, &format!("{ids}-none"), "studio-hud-no-device");
    }
}

/// The devices of a source.
fn render_choices(ui: &mut Ui, look: &Look<'_>, hud: &mut Hud, view: &SetupSourceView, ids: &str) {
    // The default first, then the devices by name
    for (index, choice) in view.choices.iter().enumerate() {
        let chosen = view.enabled && choice.id == view.selected;
        let id = format!("{ids}-{index}");
        // A device is chosen and switched on with one click
        if radio(ui, look.theme, &id, &choice.name, chosen, true).clicked() {
            hud.draft = get_picked(&hud.draft, view, &choice.id);
        }
    }
}

/// The choices with a device chosen and switched on.
fn get_picked(draft: &SetupCapture, view: &SetupSourceView, id: &str) -> SetupCapture {
    toggle_setup_source(&set_setup_device(draft, view.kind, id), &pickable(view), true)
}

/// `view` as after the choice of a listed device, which can be recorded whatever was stored before.
fn pickable(view: &SetupSourceView) -> SetupSourceView {
    SetupSourceView {
        available: true,
        ..view.clone()
    }
}

/// A heading, its list, and the button that lists the devices again.
fn render_list(
    ui: &mut Ui,
    look: &Look<'_>,
    hud: &mut Hud,
    (input, kind): (&HudInput, SetupSourceKind),
    (key, ids): (&str, &str),
    out: &mut Vec<HudAction>,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(look.i18n.tr(key)).strong());
        let id = format!("{ids}-refresh");
        // A device that was just plugged in
        render_tool(
            ui,
            look,
            (&id, Icon::RotateCcw, "studio-hud-refresh"),
            HudAction::Devices(true),
            out,
        );
    });
    let view = hud.view(kind, input);
    classic_scroll_area(ui, look.theme, LIST, |ui| {
        render_devices(ui, look, hud, &view, ids);
    });
}

/// Computer audio and the microphone.
fn render_audio(ui: &mut Ui, look: &Look<'_>, hud: &mut Hud, input: &HudInput, out: &mut Vec<HudAction>) {
    render_computer_audio(ui, look, hud, input);
    let source = (input, SetupSourceKind::Microphone);
    render_list(
        ui,
        look,
        hud,
        source,
        ("studio-hud-microphone", "s-stu-01-mic"),
        out,
    );
}

/// The camera.
fn render_camera(ui: &mut Ui, look: &Look<'_>, hud: &mut Hud, input: &HudInput, out: &mut Vec<HudAction>) {
    let source = (input, SetupSourceKind::Camera);
    render_list(ui, look, hud, source, ("studio-hud-camera", "s-stu-01-cam"), out);
    render_preview_choices(ui, look, input.preview, out);
}

/// How the picture of the camera is shown.
fn render_preview_choices(ui: &mut Ui, look: &Look<'_>, preview: PreviewLook, out: &mut Vec<HudAction>) {
    let switches = [
        (
            "s-stu-01-preview",
            "studio-hud-preview",
            "StudioWebcamPreview",
            preview.shown,
        ),
        (
            "s-stu-01-preview-dock",
            "studio-hud-preview-dock",
            "StudioWebcamPreviewDocked",
            preview.docked,
        ),
    ];
    // Shown at all, and above the pill
    for (id, key, setting, mut on) in switches {
        let label = look.i18n.tr(key);
        // The setting changes, the picture follows it
        if toggle(ui, look.theme, id, &label, &mut on, ToggleKind::Switch, true).changed() {
            out.push(HudAction::Preview(setting, json!(on)));
        }
    }
    ui.horizontal(|ui| {
        // One choice per shape
        for shape in [WebcamShape::Circle, WebcamShape::Squircle, WebcamShape::Rectangle] {
            let name = json!(shape);
            let id = format!("s-stu-01-preview-{}", name.as_str().unwrap_or_default());
            let label = look.i18n.tr(get_shape_key(shape));
            // The setting holds the name of the shape
            if radio(ui, look.theme, &id, &label, preview.shape == shape, true).clicked() {
                out.push(HudAction::Preview("StudioWebcamPreviewShape", name));
            }
        }
    });
}

/// No countdown, 3, 5 or 10 seconds, and whether the pill is left out of the recording.
fn render_countdowns(
    ui: &mut Ui,
    look: &Look<'_>,
    hud: &mut Hud,
    input: &HudInput,
    out: &mut Vec<HudAction>,
) {
    ui.label(RichText::new(look.i18n.tr("studio-hud-countdown")).strong());
    // One row per length
    for seconds in COUNTDOWNS {
        let id = format!("s-stu-01-countdown-{seconds}");
        let text = get_countdown_text(look, seconds);
        // A choice also closes the popover
        if radio(ui, look.theme, &id, &text, hud.countdown() == seconds, true).clicked() {
            hud.pick_countdown(seconds);
        }
    }
    ui.add_space(SPACE_4);
    let (label, mut on) = (look.i18n.tr("studio-hud-hide-pill"), input.hides_pill);
    // The setting changes, the switch follows it
    if toggle(
        ui,
        look.theme,
        "s-stu-01-hide-pill",
        &label,
        &mut on,
        ToggleKind::Switch,
        true,
    )
    .changed()
    {
        out.push(HudAction::Preview("StudioHideHud", json!(on)));
    }
}

/// The open popover; nothing while all are closed.
pub fn render_popover(
    ui: &mut Ui,
    look: &Look<'_>,
    hud: &mut Hud,
    input: &HudInput,
    out: &mut Vec<HudAction>,
) {
    // Nothing is open
    let Some(popover) = hud.popover else {
        return;
    };
    // The devices are asked for once; a list that is on its way is waited for
    if popover != Popover::Countdown && input.devices.is_none() && !input.listing {
        out.push(HudAction::Devices(false));
    }
    ui.scope(|ui| {
        ui.set_max_width(WIDTH);
        card(ui, look.theme, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = SPACE_4;
                // One content per popover
                match popover {
                    Popover::Audio => render_audio(ui, look, hud, input, out),
                    Popover::Camera => render_camera(ui, look, hud, input, out),
                    Popover::Countdown => render_countdowns(ui, look, hud, input, out),
                }
            });
        });
    });
}
