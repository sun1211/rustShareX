//! `-ImageEffect <file.sxie>`: imports an image effect package from the command line (flow 18 §1).
//!
//! Original: `TaskHelpers.ImportImageEffect`. Ported from: `$TS apps/desktop/src/main/intent-handlers.ts` `import-image-effect`.
//! The user is asked first; Yes adds the preset to the settings and selects it, then, when the default after-capture tasks lack
//! the effects, a second question offers to switch them on.

use crate::effects_host::load_presets;
use crate::logging::Logger;
use serde_json::json;
use std::path::Path;
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::origin::Origin;
use sx_feature_effects::service::EffectsFiles;
use sx_feature_effects::store::{presets_from_settings, presets_to_settings};
use sx_kernel::Request;
use sx_pipeline_plan::{decode_after_capture, encode_after_capture};
use sx_shell::Shell;
use sx_shell::prompts::{
    MessageBoxButtons, MessageBoxIcon, MessageBoxRequest, PromptAnswer, PromptId, PromptKind,
};

/// The second question's text (Original: `TaskHelpers.ImportImageEffect`).
const ENABLE_QUESTION: &str =
    "Would you like to enable image effects?\n\nYou can later disable it from \"After capture tasks\" menu.";

/// Which of the two questions a prompt is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// "Do you want to add the image effect ...?"
    Add,
    /// "Would you like to enable image effects?"
    Enable,
}

/// A question that waits for its answer.
struct Waiting {
    prompt: PromptId,
    file: String,
    stage: Stage,
}

/// The `.sxie` files of the command line and where they are in the two questions.
pub struct EffectImports {
    files: EffectsFiles,
    waiting: Vec<Waiting>,
}

/// A question with Yes and No.
fn question(message: String) -> PromptKind {
    PromptKind::Message(MessageBoxRequest {
        caption: None,
        message,
        buttons: MessageBoxButtons::YesNo,
        icon: MessageBoxIcon::Question,
        default_button: 0,
    })
}

/// True when the answer is the Yes button; closing the box or No is not.
fn is_yes(answer: &PromptAnswer) -> bool {
    matches!(answer, PromptAnswer::Message(result) if result.slug() == "yes")
}

impl EffectImports {
    /// Imports through the package reader of the image effects window.
    #[must_use]
    pub fn new(files: EffectsFiles) -> Self {
        Self {
            files,
            waiting: Vec::new(),
        }
    }

    /// Asks whether to add the effect of `file` (an absolute path).
    pub fn ask(&mut self, shell: &mut Shell, file: &str) {
        // The question names the file, not its folder
        let name = Path::new(file)
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let prompt = shell.prompt(question(format!(
            "Do you want to add the image effect \"{name}\"?"
        )));
        self.waiting.push(Waiting {
            prompt,
            file: file.to_owned(),
            stage: Stage::Add,
        });
    }

    /// Moves every answered question on; the others keep waiting.
    pub fn answer(&mut self, shell: &mut Shell, log: &Logger) {
        // Questions are taken out so each one is put back or finished
        for waiting in std::mem::take(&mut self.waiting) {
            // No answer yet: the box is still on screen
            let Some(answer) = shell.take_answer(waiting.prompt) else {
                self.waiting.push(waiting);
                continue;
            };
            // No, or a closed box, ends the import
            if !is_yes(&answer) {
                continue;
            }
            // One branch per question
            match waiting.stage {
                // Yes: the package is imported, and the second question follows when the effects are off
                Stage::Add => {
                    // A refused package ends the import with its reason shown
                    if !self.import(shell, log, &waiting.file) {
                        continue;
                    }
                    // Only when the default after-capture tasks lack the effects
                    if !effects_enabled(shell) {
                        let prompt = shell.prompt(question(ENABLE_QUESTION.to_owned()));
                        self.waiting.push(Waiting {
                            prompt,
                            file: waiting.file,
                            stage: Stage::Enable,
                        });
                    }
                }
                // Yes: the effects join the default after-capture tasks
                Stage::Enable => enable_effects(shell, log),
            }
        }
    }

    /// Reads the package, appends its preset to the settings and selects it; false when the package was refused.
    fn import(&self, shell: &mut Shell, log: &Logger, file: &str) -> bool {
        // A refused package says why and changes nothing
        let preset = match self.files.import(Path::new(file)) {
            Ok(preset) => preset,
            Err(code) => {
                tip(shell, &format!("The image effect could not be added ({code})."));
                // Nothing was added
                return false;
            }
        };
        // The stored list gets the preset last, and the new preset becomes the selected one
        let (list, selected) = load_presets(&shell.dispatcher().view());
        let mut state = presets_from_settings(list.as_ref(), selected);
        state.presets.push(preset);
        state.selected = state.presets.len().saturating_sub(1);
        let (list, selected) = presets_to_settings(&state);
        // Both values are written; a refused write is logged and the next import writes again
        for (path, value) in [
            ("DefaultTaskSettings.ImageSettings.ImageEffectPresets", list),
            (
                "DefaultTaskSettings.ImageSettings.SelectedImageEffectPreset",
                json!(selected),
            ),
        ] {
            let request = Request::new("settings.set", Origin::Launch)
                .params(json!({ "section": "application", "path": path, "value": value }));
            // A refused write leaves the list as it was
            if shell.dispatcher().dispatch(request).is_err() {
                log.info("launch: the image effect could not be saved");
                // Nothing was added
                return false;
            }
        }
        tip(shell, "Image effect added.");
        true
    }
}

/// The default after-capture tasks as the application settings hold them.
fn default_flags(shell: &mut Shell) -> AfterCaptureTasks {
    let view = shell.dispatcher().view();
    // Without settings the original's defaults hold, which lack the effects
    view.get::<sx_feature_settings::SettingsDocs>()
        .and_then(|docs| {
            docs.application
                .as_object()
                .and_then(|app| app.get("DefaultTaskSettings"))
                .and_then(sx_sharex_json::Value::as_object)
                .and_then(|task| task.get("AfterCaptureJob"))
                .and_then(sx_sharex_json::Value::as_str)
                .map(decode_after_capture)
        })
        .unwrap_or_default()
}

/// True when the default after-capture tasks already add the image effects.
fn effects_enabled(shell: &mut Shell) -> bool {
    default_flags(shell).contains(AfterCaptureTasks::ADD_IMAGE_EFFECTS)
}

/// Adds the image effects to the default after-capture tasks.
fn enable_effects(shell: &mut Shell, log: &Logger) {
    let flags = default_flags(shell) | AfterCaptureTasks::ADD_IMAGE_EFFECTS;
    let request = Request::new("settings.set", Origin::Launch).params(json!({
        "section": "application",
        "path": "DefaultTaskSettings.AfterCaptureJob",
        "value": encode_after_capture(flags),
    }));
    // A refused write is logged; the effects stay off
    if shell.dispatcher().dispatch(request).is_err() {
        log.info("launch: the image effects could not be switched on");
    }
}

/// Shows a short notice (the original's `ShowTip`).
fn tip(shell: &mut Shell, text: &str) {
    // A toast that cannot open leaves the import as it is
    let _ = shell
        .dispatcher()
        .dispatch(Request::new("notifications.show_tip", Origin::Launch).params(json!({ "text": text })));
}
