//! Intents: what the draw phase asks the shell to do (architect §8, plan R5-06).
//!
//! Original: none. Ported from: `$TS` UI event handlers calling the command bus. Drawing code never changes shell
//! state or runs a command itself: it pushes an [`Intent`], and the logic phase of the next frame applies it, so the
//! frame stays "read the state, draw, report what the user asked".

use crate::kinds::ViewportKind;
use crate::prompts::{PromptAnswer, PromptId, PromptKind};
use crate::toasts::ToastId;
use sx_kernel::dispatcher::Request;

/// One thing the UI asks for.
#[derive(Clone, Debug)]
pub enum Intent {
    /// Run a command (a button, menu item or shortcut).
    Run(Request),
    /// Open a window.
    OpenViewport(ViewportKind),
    /// Close a window.
    CloseViewport(ViewportKind),
    /// Ask the user something.
    ShowPrompt {
        /// What to ask.
        kind: PromptKind,
        /// A command to run again with `force` when a message box is answered Yes.
        force_on_yes: Option<Request>,
    },
    /// The user answered a prompt.
    AnswerPrompt(PromptId, PromptAnswer),
    /// Remove a toast by hand.
    DismissToast(ToastId),
    /// Put text on the clipboard.
    CopyText(String),
    /// Quit and start the app again (the host relaunches it after the windows closed).
    Restart,
}

/// The intents pushed since the last logic phase.
#[derive(Debug, Default)]
pub struct Intents(Vec<Intent>);

impl Intents {
    /// Adds an intent behind the ones already waiting.
    pub fn push(&mut self, intent: Intent) {
        self.0.push(intent);
    }

    /// Takes everything waiting, oldest first.
    pub fn drain(&mut self) -> Vec<Intent> {
        std::mem::take(&mut self.0)
    }

    /// How many intents wait.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether none wait.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
