//! Captions from speech in the Captions inspector (S-STU-16): the model, the language, and how far it is.

use super::{render_action, render_names, render_wide, set_look};
use crate::controls::get_patch;
use crate::speech::{LANGUAGES, Model};
use crate::speech_job::SpeechState;
use crate::ui::speech_dialog::get_megabytes;
use crate::ui::{Look, StudioCmd};
use egui::{RichText, Ui};
use serde_json::json;
use sx_contracts::message::MessageArg;
use sx_studio_model::Editor;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::SPACE_4;
use sx_ui_kit::widgets::{ButtonVariant, progress_bar};

/// The models with their names and sizes in bytes.
const MODELS: [(Model, &str, u64); 2] = [
    (Model::Base, "Whisper Base", 147_951_465),
    (Model::Small, "Whisper Small", 487_601_967),
];

/// A text with one value.
fn get_text(look: &Look<'_>, key: &str, name: &str, value: MessageArg) -> String {
    look.i18n.tr_args(key, &[(name, value)], None)
}

/// The model and the language of the speech.
fn render_choices(
    ui: &mut Ui,
    look: &Look<'_>,
    (speech, editor): (&SpeechState, &Editor),
    out: &mut Vec<StudioCmd>,
) {
    // Each with its size
    let names = MODELS.map(|(_, name, bytes)| {
        let size = get_megabytes(bytes);
        let args = [
            ("name", MessageArg::from(name)),
            ("size", MessageArg::from(size.as_str())),
        ];
        look.i18n.tr_args("studio-speech-model-name", &args, None)
    });
    let now = MODELS.iter().position(|(model, ..)| *model == speech.model);
    let label = look.i18n.tr("studio-speech-model");
    let picked = render_names(ui, look, "s-stu-16-model", &label, &names, now);
    let picked = picked.and_then(|index| MODELS.get(index));
    out.extend(picked.map(|(model, ..)| StudioCmd::new("studio.speech_model", json!({ "model": model }))));
    // Finding out by itself comes first
    let mut names = vec![look.i18n.tr("studio-speech-any-language")];
    names.extend(LANGUAGES.iter().map(|(_, name)| (*name).to_owned()));
    let language = &editor.caption_settings.language;
    let now = LANGUAGES.iter().position(|(code, _)| code == language);
    let label = look.i18n.tr("studio-speech-language");
    let now = Some(now.map_or(0, |index| index + 1));
    let picked = render_names(ui, look, "s-stu-16-language", &label, &names, now);
    out.extend(picked.map(|index| {
        let known = index.checked_sub(1).and_then(|index| LANGUAGES.get(index));
        let code = known.map_or("auto", |(code, _)| *code);
        set_look(get_patch("autoCaptionSettings/language", json!(code)), false)
    }));
}

/// What the button does: a download first, the first captions, or new ones.
fn get_start_text(look: &Look<'_>, speech: &SpeechState, count: usize) -> String {
    let model = MODELS.iter().find(|(model, ..)| *model == speech.model);
    let size = get_megabytes(model.map_or(0, |(.., bytes)| *bytes));
    // The download is named with its size
    if !speech.has_model() {
        return get_text(look, "studio-speech-download", "size", size.as_str().into());
    }
    // Captions that are there are replaced
    let key = if count == 0 {
        "studio-speech-make"
    } else {
        "studio-speech-again"
    };
    look.i18n.tr(key)
}

/// How far it is; the engine itself does not say it.
fn get_progress_text(look: &Look<'_>, percent: Option<u32>) -> String {
    let name = "studio-speech-downloading";
    percent.map_or_else(
        || look.i18n.tr("studio-speech-listening"),
        |percent| get_text(look, name, "percent", percent.to_string().as_str().into()),
    )
}

/// The button that starts it; it says when a download comes first.
fn render_start(
    ui: &mut Ui,
    look: &Look<'_>,
    (speech, count): (&SpeechState, usize),
    advanced: bool,
    out: &mut Vec<StudioCmd>,
) {
    let label = get_start_text(look, speech, count);
    let id = ("s-stu-16-make", label.as_str());
    // The dialog asks before anything is downloaded
    if render_wide(ui, look, id, Some(Icon::MessageSquare), ButtonVariant::Primary) {
        out.push(StudioCmd::new("studio.speech_make", json!({})));
    }
    // Rarely needed
    let deletes = advanced
        && speech.has_model()
        && render_action(
            ui,
            look,
            "s-stu-16-delete-model",
            "studio-speech-delete",
            Icon::Trash2,
            ButtonVariant::Default,
        );
    out.extend(deletes.then(|| StudioCmd::new("studio.speech_delete", json!({}))));
}

/// How far it is, and the button that stops it.
fn render_running(ui: &mut Ui, look: &Look<'_>, speech: &SpeechState, out: &mut Vec<StudioCmd>) {
    let percent = speech.shared.percent();
    // The line, the bar, and the button below them
    let line = get_progress_text(look, percent);
    let response = ui.label(RichText::new(line).color(look.theme.palette().text_secondary));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "s-stu-16-progress-text");
    let share = percent.map(|percent| percent as f32 / 100.0);
    let width = ui.available_width();
    progress_bar(ui, look.theme, "s-stu-16-progress", share, width);
    let stops = render_action(
        ui,
        look,
        "s-stu-16-stop",
        "studio-speech-stop",
        Icon::X,
        ButtonVariant::Default,
    );
    out.extend(stops.then(|| StudioCmd::new("studio.speech_cancel", json!({}))));
}

/// How many captions there are, and what makes them.
pub(super) fn render_speech(
    ui: &mut Ui,
    look: &Look<'_>,
    (speech, editor): (&SpeechState, &Editor),
    advanced: bool,
    out: &mut Vec<StudioCmd>,
) {
    let count = editor.captions.len();
    let number = MessageArg::from(i64::try_from(count).unwrap_or(i64::MAX));
    let line = get_text(look, "studio-speech-count", "count", number);
    let response = ui.label(RichText::new(line).strong());
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "s-stu-16-count");
    // Nothing can be chosen meanwhile
    if speech.running {
        render_running(ui, look, speech, out);
    } else {
        render_choices(ui, look, (speech, editor), out);
        render_start(ui, look, (speech, count), advanced, out);
    }
    ui.add_space(SPACE_4);
}
