//! The questions of the Studio that need a dialog: what should happen with a recording the app could not finish (plan v8 U-10), and
//! whether to record although macOS hides the clicks (U-11).
//!
//! Original: none (deviation X19).

use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::Path;
use sx_contracts::message::MessageArg;
use sx_contracts::origin::Origin;
use sx_feature_recovery::RecoveryState;
use sx_feature_studio::StudioState;
use sx_kernel::Request;
use sx_shell::Shell;
use sx_shell::prompts::{PromptAnswer, PromptId, PromptKind, SelectBoxOption, SelectBoxRequest};

/// What is asked.
#[derive(Clone, Debug, PartialEq)]
enum Question {
    /// The session file of an unfinished recording.
    Recovery(String),
    /// The task settings of the recording that waits.
    Clicks(Value),
}

/// The question on the screen and the recordings that were asked about already.
#[derive(Default)]
pub struct StudioQuestions {
    asked: HashSet<String>,
    waiting: Option<(PromptId, Question)>,
}

/// The name of the recording behind a session file.
fn get_name(path: &str) -> String {
    let name = Path::new(path).file_name().unwrap_or_default().to_string_lossy();
    name.trim_end_matches(".session.json").to_owned()
}

/// The command of a button. A dismissed question has none: an unfinished recording is offered again at the next start, and a
/// recording that waits does not start.
fn get_command(question: &Question, choice: &str) -> Option<(&'static str, Value)> {
    // One command per button
    match (question, choice) {
        (Question::Recovery(path), "open") => Some(("recovery.open_session", json!({ "path": path }))),
        (Question::Recovery(path), "discard") => Some(("recovery.discard_session", json!({ "path": path }))),
        (Question::Clicks(_), "settings") => Some((
            "permissions.open_settings",
            json!({ "permission": "accessibility" }),
        )),
        (Question::Clicks(settings), "record") => {
            Some(("recording.studio_record", json!({ "settings": settings })))
        }
        (Question::Recovery(_) | Question::Clicks(_), _) => None,
    }
}

impl StudioQuestions {
    /// Runs the answer that arrived and asks the next question, one at a time.
    pub fn update(&mut self, shell: &mut Shell) {
        self.take_answer(shell);
        // The question is still on the screen, or, as usual, there is none
        if self.waiting.is_none()
            && let Some(question) = self.next(shell)
        {
            self.ask(shell, question);
        }
    }

    /// The question to ask now. The user who waits for a recording comes first.
    fn next(&self, shell: &mut Shell) -> Option<Question> {
        let view = shell.dispatcher().view();
        let clicks = view
            .get::<StudioState>()
            .and_then(|state| state.hud.clicks_asked.clone());
        let session = || {
            let sessions = &view.get::<RecoveryState>()?.sessions;
            sessions.iter().find(|path| !self.asked.contains(*path)).cloned()
        };
        // The clicks first: the user has just pressed Record
        clicks
            .map(Question::Clicks)
            .or_else(|| session().map(Question::Recovery))
    }

    /// Shows the dialog of a question.
    fn ask(&mut self, shell: &mut Shell, question: Question) {
        let i18n = shell.i18n_mut();
        // Each question has its words and its buttons
        let (title, text, buttons) = match &question {
            Question::Recovery(path) => {
                self.asked.insert(path.clone());
                let name = MessageArg::Text(get_name(path));
                (
                    "recovery-session-title",
                    i18n.tr_args("recovery-session-text", &[("name", name)], None),
                    vec![
                        ("open", "recovery-session-open"),
                        ("discard", "recovery-session-discard"),
                    ],
                )
            }
            Question::Clicks(_) => (
                "studio-clicks-title",
                i18n.tr("studio-clicks-text"),
                vec![
                    ("settings", "studio-clicks-settings"),
                    ("record", "studio-clicks-record"),
                    ("cancel", "studio-clicks-cancel"),
                ],
            ),
        };
        let request = SelectBoxRequest {
            title: i18n.tr(title),
            message: Some(text),
            options: buttons
                .into_iter()
                .map(|(id, key)| SelectBoxOption {
                    id: id.to_owned(),
                    label: i18n.tr(key),
                })
                .collect(),
        };
        self.waiting = Some((shell.prompt(PromptKind::Select(request)), question));
    }

    /// Runs the command of the answer, once it is there.
    fn take_answer(&mut self, shell: &mut Shell) {
        // Nothing was asked
        let Some((id, question)) = self.waiting.take() else {
            return;
        };
        // The user still thinks
        let Some(answer) = shell.take_answer(id) else {
            self.waiting = Some((id, question));
            return;
        };
        let mut commands = Vec::new();
        // Answered, so that it is not asked again at once
        if matches!(question, Question::Clicks(_)) {
            commands.push(("studio.ask_clicks", json!({})));
        }
        // A closed dialog has no choice
        if let PromptAnswer::Select(Some(choice)) = answer {
            commands.extend(get_command(&question, &choice));
        }
        // A refusal can only mean that things changed meanwhile, and there is nothing left to answer
        for (command, params) in commands {
            let _ = shell
                .dispatcher()
                .dispatch(Request::new(command, Origin::Ui).params(params));
        }
    }
}
