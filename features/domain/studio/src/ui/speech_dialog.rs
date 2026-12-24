//! The question before the speech model is downloaded (S-STU-26).
//!
//! Original: none (deviation X19, plan v8 U-37).

use super::{Look, StudioCmd};
use crate::speech_job::Wanted;
use egui::Ui;
use serde_json::json;
use sx_contracts::message::MessageArg;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{ButtonVariant, ConfirmButton, ConfirmSpec, TileTone, confirm_dialog};

/// Width of the card.
const WIDTH: f32 = 440.0;

/// Whole megabytes of a file, as the system's file manager counts them.
pub(super) fn get_megabytes(bytes: u64) -> String {
    ((bytes + 500_000) / 1_000_000).to_string()
}

/// Names what is downloaded, from where and how large it is.
pub fn render_download(ui: &mut Ui, look: &Look<'_>, wanted: Wanted) -> Option<StudioCmd> {
    // The engine is asked for only where it is missing
    let key = if wanted.program {
        "studio-speech-ask-program"
    } else {
        "studio-speech-ask-model"
    };
    let size = get_megabytes(wanted.bytes);
    let message = look
        .i18n
        .tr_args(key, &[("size", MessageArg::from(size.as_str()))], None);
    let title = look.i18n.tr("studio-speech-ask-title");
    let (no, yes) = (
        look.i18n.tr("studio-speech-stop"),
        look.i18n.tr("studio-speech-ask-yes"),
    );
    let button = |id, label, variant| ConfirmButton {
        id,
        label,
        variant,
        icon: None,
    };
    let spec = ConfirmSpec {
        id: "s-stu-26",
        title: &title,
        message: &message,
        icon: Icon::Download,
        tone: TileTone::Accent,
        width: WIDTH,
        size: 13.0,
        muted: false,
        buttons: &[
            button("s-stu-26-no", &no, ButtonVariant::Default),
            button("s-stu-26-yes", &yes, ButtonVariant::Primary),
        ],
        cancel: Some(0),
        focus: Some(1),
    };
    // The buttons from the left
    match confirm_dialog(ui.ctx(), look.theme, &spec)? {
        0 => Some(StudioCmd::new("studio.speech_cancel", json!({}))),
        _ => Some(StudioCmd::new("studio.speech_make", json!({ "download": true }))),
    }
}
