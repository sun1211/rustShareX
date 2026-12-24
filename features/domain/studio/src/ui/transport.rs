//! Play, the position and the seek bar under the preview.

use super::menus::{AddTarget, render_add};
use super::{Look, StudioCmd};
use egui::{RichText, Ui};
use serde_json::json;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::SPACE_10;
use sx_ui_kit::widgets::{ButtonVariant, IconButtonSpec, SliderSpec, icon_button, slider_row};

/// Font size of the position.
const TIME_SIZE: f32 = 12.0;
/// Step of the seek bar in milliseconds, one frame of a 100 fps video.
const SEEK_STEP: f64 = 10.0;

/// What the transport shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Playhead {
    /// Playback runs.
    pub playing: bool,
    /// The position.
    pub position_ms: u64,
    /// The length.
    pub duration_ms: u64,
}

/// `m:ss.t`: minutes, seconds and tenths.
pub fn format_time(ms: u64) -> String {
    let tenths = ms / 100;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// The glyph and the text of the Play button.
fn get_play(playing: bool) -> (Icon, &'static str) {
    // The button shows what a click does
    if playing {
        (Icon::Pause, "studio-pause")
    } else {
        (Icon::Play, "studio-play")
    }
}

/// Cuts the clip under the playhead in two.
fn render_split(ui: &mut Ui, look: &Look<'_>, at: i64) -> Option<StudioCmd> {
    let spec = IconButtonSpec {
        id: "s-stu-split",
        icon: Icon::Scissors,
        label: &look.i18n.tr("studio-split"),
        shortcut: None,
        variant: ButtonVariant::Ghost,
        active: false,
        enabled: true,
    };
    icon_button(ui, look.theme, &spec)
        .clicked()
        .then(|| StudioCmd::new("studio.edit", json!({ "op": "splitClip", "at": at })))
}

/// Draws the row and returns what the user asked for; `add` is where the Add menu and Split work.
pub fn render_transport(
    ui: &mut Ui,
    look: &Look<'_>,
    head: Playhead,
    add: Option<&AddTarget<'_>>,
) -> Option<StudioCmd> {
    let mut asked = None;
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_10;
        // An open recording always has a timeline
        if let Some(target) = add {
            asked = render_add(ui, look, target).or(render_split(ui, look, target.at));
        }
        let (icon, key) = get_play(head.playing);
        let spec = IconButtonSpec {
            id: "s-stu-play",
            icon,
            label: &look.i18n.tr(key),
            shortcut: Some("Space"),
            variant: ButtonVariant::Primary,
            active: true,
            enabled: true,
        };
        let button = icon_button(ui, look.theme, &spec);
        // Space belongs to the shortcut; a focused button would take it a second time
        button.surrender_focus();
        // A click does the same as Space
        if button.clicked() {
            asked = Some(StudioCmd::new("studio.play", json!({})));
        }
        let text = format!(
            "{} / {}",
            format_time(head.position_ms),
            format_time(head.duration_ms)
        );
        let time = ui.label(
            RichText::new(&text)
                .monospace()
                .size(TIME_SIZE)
                .color(look.theme.palette().text_secondary),
        );
        sx_ui_kit::a11y::annotate(ui.ctx(), &time, "s-stu-time");
        sx_ui_kit::a11y::set_label(ui.ctx(), &time, &text);
        let spec = SliderSpec {
            id: "s-stu-seek",
            label: &look.i18n.tr("studio-seek"),
            min: 0.0,
            max: head.duration_ms.max(1) as f64,
            step: SEEK_STEP,
            suffix: "",
            show_value: false,
            enabled: true,
            width: ui.available_width().max(SPACE_10),
        };
        let mut position = head.position_ms as f64;
        // Dragging the bar moves the position
        if slider_row(ui, look.theme, &spec, &mut position).changed() {
            asked = Some(StudioCmd::new(
                "studio.seek",
                json!({ "ms": position.max(0.0) as u64 }),
            ));
        }
    });
    asked
}
