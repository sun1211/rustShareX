//! Slices of the actions feature. Paths and program lines are user content, so they are skipped when the state is
//! inspected (convention §13); the inspect view shows counters only.

use crate::model::ExternalProgram;
use serde::{Serialize, Serializer};
use std::path::PathBuf;
use std::sync::Arc;
use sx_contracts::os::Os;
use sx_platform::fs::FileSystem;
use sx_platform::process::ProcessRunner;

/// Folder-variable expansion of a program path (`%MyDocuments%` and the like).
pub type Expand = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// The platform pieces the actions jobs use. Jobs do not receive the platform bundle yet, so the composition root
/// hands the pieces over when it builds the feature.
pub struct ActionsDeps {
    /// Existence checks and deletes.
    pub fs: Arc<dyn FileSystem>,
    /// Starts the programs.
    pub process: Arc<dyn ProcessRunner>,
    /// Expands folder variables of the program path.
    pub expand: Expand,
    /// The folders searched for a bare program name (the `PATH`).
    pub search_path: Vec<PathBuf>,
    /// The OS whose default programs are offered.
    pub os: Os,
}

/// Holds [`ActionsDeps`] in a slice so a command can reach them (`Command::run` has no `self`). Never written.
#[derive(Clone)]
pub struct ActionsEnv(pub Arc<ActionsDeps>);

impl Serialize for ActionsEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Only the OS is worth showing.
        self.0.os.serialize(serializer)
    }
}

/// The question waiting for the user's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingConfirm {
    /// Answers must quote this token.
    pub token: u64,
    /// The text the dialog shows: exactly what would run.
    pub text: String,
}

/// What the Actions page shows and what the feature last did.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionsState {
    /// Counts every change (finished run, defaults, answer) so a window knows when to refresh.
    pub revision: u64,
    /// Runs started; the number is the id a `actions.finished` answers.
    pub runs: u64,
    /// Key of the last run's outcome (`ran`, `skipped_filtered`, `start_failed`…).
    pub last_outcome: Option<String>,
    /// The last run produced a different file.
    pub last_changed: bool,
    /// Programs that ran in the last run.
    pub last_ran: usize,
    /// Inputs that could not be deleted since start.
    pub delete_failures: u64,
    /// Default programs the last lookup added.
    pub defaults_added: usize,
    /// Questions asked so far; the newest token.
    pub confirm_token: u64,
    /// A confirmation question waits for an answer.
    pub confirm_pending: bool,
    /// The user's last answer to a confirmation.
    pub last_answer: Option<bool>,
    /// The file the last run left for the pipeline.
    #[serde(skip)]
    pub last_path: Option<String>,
    /// The list with the found defaults added.
    #[serde(skip)]
    pub defaults: Vec<ExternalProgram>,
    /// The open confirmation question.
    #[serde(skip)]
    pub pending: Option<PendingConfirm>,
}
