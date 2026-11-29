//! The state of the hash checker window (S-TOOL-20): the host holds the truth, the window copies it each frame and
//! sends every edit back. Ported from: `$TS packages/ui-dom/src/tools/hash-checker/hash-checker-window.tsx`.

use crate::data_tools::{DataTools, Tool};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_tools_data::hash::{HASH_ALGORITHMS, HashCheckState, HashStatusKey, hashes_differ, hashes_match};

/// What the user asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum HashAction {
    /// The compare box flipped.
    Compare(bool),
    /// The first file path was edited.
    First(String),
    /// The second file path was edited.
    Second(String),
    /// Choose the first file.
    BrowseFirst,
    /// Choose the second file.
    BrowseSecond,
    /// The algorithm index changed.
    Type(usize),
    /// The target hash was edited.
    Target(String),
    /// Start the check.
    Check,
    /// Stop the running check.
    Stop,
}

/// How the target box compares to the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    /// Equal hashes.
    Same,
    /// Different hashes.
    Differ,
    /// Nothing to compare yet.
    None,
}

impl Match {
    /// The value of the `data-match` marker.
    pub fn marker(self) -> &'static str {
        // One word per outcome
        match self {
            Self::Same => "match",
            Self::Differ => "differ",
            Self::None => "none",
        }
    }
}

/// What the window draws.
#[derive(Clone, Debug, PartialEq)]
pub struct HashView {
    /// The host state.
    pub state: HashCheckState,
    /// The translated status line, empty for none.
    pub status: String,
    /// Result of comparing the boxes.
    pub matching: Match,
    /// The algorithm labels.
    pub algorithms: Vec<String>,
    /// Index of the selected algorithm.
    pub algorithm: usize,
}

/// The state of the hash window.
pub struct HashState {
    tools: DataTools,
    seen: u64,
}

/// The translation key of a status.
fn status_key(key: HashStatusKey) -> &'static str {
    // One message per status
    match key {
        HashStatusKey::CalculatingHash => "hash-status-calculating",
        HashStatusKey::CalculatingSecondHash => "hash-status-calculating-second",
        HashStatusKey::FilesDifferentHashes => "hash-status-different",
        HashStatusKey::FilesMatchingHashes => "hash-status-matching",
        HashStatusKey::HashCheckStopped => "hash-status-stopped",
        HashStatusKey::HashComplete => "hash-status-complete",
        HashStatusKey::HashFailed => "hash-status-failed",
        HashStatusKey::SelectExistingFile => "hash-status-select-file",
        HashStatusKey::SelectTwoExistingFiles => "hash-status-select-two-files",
        HashStatusKey::StoppingHash => "hash-status-stopping",
        HashStatusKey::UnableCalculateFileHash => "hash-status-unable",
        HashStatusKey::UnableCalculateSecondHash => "hash-status-unable-second",
    }
}

impl HashState {
    /// A window state over `tools`.
    pub fn new(tools: DataTools) -> Self {
        Self { tools, seen: 0 }
    }

    /// Whether the window is wanted.
    pub fn is_open(&self) -> bool {
        self.tools.hub().is_open(Tool::Hash)
    }

    /// Takes over a new opening request: a fresh session on the given file, checked at once when a file came.
    pub fn sync(&mut self) {
        // A closed window has nothing to take over
        let Some(slot) = self.tools.hub().slot(Tool::Hash).filter(|s| s.open) else {
            return;
        };
        // The same request is not handled twice
        if slot.id == self.seen {
            return;
        }
        self.seen = slot.id;
        let file = slot.arg.unwrap_or_default();
        self.tools.hash().reset(&file, !file.is_empty());
    }

    /// A file dropped on the window becomes the first file.
    pub fn drop_file(&self, path: &str) {
        self.tools.hash().set_first_file(path);
    }

    /// Applies one action.
    pub fn apply(&self, action: HashAction) {
        let host = self.tools.hash();
        // Each action maps to one host call
        match action {
            HashAction::Compare(on) => host.set_compare_two_files(on),
            HashAction::First(path) => host.set_first_file(&path),
            HashAction::Second(path) => host.set_second_file(&path),
            HashAction::BrowseFirst => self.browse(false),
            HashAction::BrowseSecond => self.browse(true),
            HashAction::Type(index) => self.set_type(index),
            HashAction::Target(text) => host.set_target_hash(&text),
            HashAction::Check => host.check(),
            HashAction::Stop => host.stop(),
        }
    }

    /// Selects the algorithm at `index` (an index outside the list changes nothing).
    fn set_type(&self, index: usize) {
        // Only a listed algorithm can be chosen
        if let Some((algorithm, _)) = HASH_ALGORITHMS.get(index) {
            self.tools.hash().set_algorithm(*algorithm);
        }
    }

    /// Asks for a file and makes it the first or second file; a cancelled picker changes nothing.
    fn browse(&self, second: bool) {
        // Cancelling the picker changes nothing
        let Some(path) = self.tools.io().pick_file() else {
            return;
        };
        // The same picker feeds either box
        match second {
            true => self.tools.hash().set_second_file(&path),
            false => self.tools.hash().set_first_file(&path),
        }
    }

    /// What the window draws.
    pub fn view(&self, i18n: &I18n) -> HashView {
        let state = self.tools.hash().state();
        let status = state
            .status
            .as_ref()
            .map(|s| {
                let arg = MessageArg::Text(s.arg.clone().unwrap_or_default());
                i18n.tr_args(status_key(s.key), &[("arg", arg)], None)
            })
            .unwrap_or_default();
        // Matching wins over differing; neither means nothing to compare
        let matching = match (hashes_match(&state), hashes_differ(&state)) {
            (true, _) => Match::Same,
            (_, true) => Match::Differ,
            _ => Match::None,
        };
        let algorithm = HASH_ALGORITHMS
            .iter()
            .position(|(a, _)| *a == state.algorithm)
            .unwrap_or(0);
        HashView {
            algorithms: HASH_ALGORITHMS.iter().map(|(_, n)| (*n).to_owned()).collect(),
            algorithm,
            matching,
            status,
            state,
        }
    }
}
