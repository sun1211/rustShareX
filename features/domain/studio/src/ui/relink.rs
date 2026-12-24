//! The dialog of a project whose recording is not where it was (S-STU-22).
//!
//! Original: none (deviation X19, plan v8 U-39).

use super::{Look, StudioCmd};
use egui::Ui;
use serde_json::json;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{ButtonVariant, ConfirmButton, ConfirmSpec, TileTone, confirm_dialog};

/// Width of the card.
const WIDTH: f32 = 420.0;

/// Asks for the recording, or goes back to Home.
pub fn render_relink(ui: &mut Ui, look: &Look<'_>) -> Option<StudioCmd> {
    let text = |key| look.i18n.tr(key);
    let (title, message) = (text("studio-relink-title"), text("studio-relink-text"));
    let (home, locate) = (text("studio-home"), text("studio-relink-locate"));
    let spec = ConfirmSpec {
        id: "s-stu-22",
        title: &title,
        message: &message,
        icon: Icon::FileVideo,
        tone: TileTone::Accent,
        width: WIDTH,
        size: 13.0,
        muted: false,
        buttons: &[
            ConfirmButton {
                id: "s-stu-22-home",
                label: &home,
                variant: ButtonVariant::Default,
                icon: None,
            },
            ConfirmButton {
                id: "s-stu-22-locate",
                label: &locate,
                variant: ButtonVariant::Primary,
                icon: None,
            },
        ],
        cancel: Some(0),
        focus: Some(1),
    };
    // The buttons from the left
    match confirm_dialog(ui.ctx(), look.theme, &spec)? {
        0 => Some(StudioCmd::new("studio.open", json!({}))),
        _ => Some(StudioCmd::new("studio.relink", json!({}))),
    }
}
