//! The state of the metadata window (S-TOOL-12): which file is shown, the search, the strip question and the notice.
//! Ported from: `$TS packages/ui-dom/src/tools/metadata/metadata-window.tsx`.

use crate::data_tools::{DataTools, Tool};
use crate::metadata::rows::{filter_rows, group_rows, rows_as_text};
use crate::metadata::service::{MetadataOutcome, StripResult};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_metadata::MetadataValue;

/// What the user asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MetadataAction {
    /// Choose a file.
    Open,
    /// Put every row on the clipboard.
    CopyAll,
    /// Ask whether to strip the file.
    AskStrip,
    /// The user confirmed the strip.
    ConfirmStrip,
    /// The user declined the strip.
    CancelStrip,
    /// The search text changed.
    Search(String),
}

/// Where the window is in reading a file.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Phase {
    /// No file yet.
    Empty,
    /// A read is queued for the next frame.
    Reading,
    /// The file could not be read; the reason.
    Failed(String),
    /// The rows are shown.
    Loaded,
}

/// A line under the toolbar.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Notice {
    /// A translated message.
    Key(&'static str),
    /// A message from the service.
    Raw(String),
}

/// One row as drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowView {
    /// Position among all drawn rows (ids `s-md-row-<n>`).
    pub index: usize,
    /// The tag name.
    pub tag: String,
    /// The value.
    pub value: String,
    /// The value is one URL.
    pub is_link: bool,
}

/// One group of rows as drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupView {
    /// The id fragment of the group name.
    pub slug: String,
    /// The group heading.
    pub name: String,
    /// How many rows it holds.
    pub count: usize,
    /// The rows.
    pub rows: Vec<RowView>,
}

/// What the window draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataView {
    /// The file name, or the "no file" text.
    pub name: String,
    /// The file path.
    pub path: String,
    /// The translated row count.
    pub count: String,
    /// Whether the file has rows; Copy all and the search box need them.
    pub has_rows: bool,
    /// Whether the file can be stripped.
    pub can_strip: bool,
    /// The search text.
    pub search: String,
    /// The translated notice, empty for none.
    pub notice: String,
    /// Whether the strip question is open.
    pub confirm: bool,
    /// The groups.
    pub groups: Vec<GroupView>,
    /// The translated line that replaces the rows (empty when rows are drawn).
    pub message: String,
    /// The second line of that block, shown only before a file is chosen.
    pub hint: String,
}

/// The state of the metadata window.
pub struct MetadataState {
    tools: DataTools,
    seen: u64,
    phase: Phase,
    name: String,
    path: String,
    rows: Vec<MetadataValue>,
    can_strip: bool,
    search: String,
    notice: Option<Notice>,
    confirm: bool,
    pending: Option<String>,
}

/// The id fragment of a group name: lowercase words joined by single hyphens.
fn slug(name: &str) -> String {
    let words: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    // A name without letters or digits still needs an id
    match words.is_empty() {
        true => "other".to_owned(),
        false => words.join("-"),
    }
}

impl MetadataState {
    /// A window state over `tools`.
    pub fn new(tools: DataTools) -> Self {
        Self {
            tools,
            seen: 0,
            phase: Phase::Empty,
            name: String::new(),
            path: String::new(),
            rows: Vec::new(),
            can_strip: false,
            search: String::new(),
            notice: None,
            confirm: false,
            pending: None,
        }
    }

    /// Whether the window is wanted.
    pub fn is_open(&self) -> bool {
        self.tools.hub().is_open(Tool::Metadata)
    }

    /// Whether a read is waiting for the next frame.
    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Takes over a new opening request: a fresh session, reading the given file when one came.
    pub fn sync(&mut self) {
        // A closed window has nothing to take over
        let Some(slot) = self.tools.hub().slot(Tool::Metadata).filter(|s| s.open) else {
            return;
        };
        // The same request is not handled twice
        if slot.id == self.seen {
            return;
        }
        self.seen = slot.id;
        let tools = self.tools.clone();
        *self = Self::new(tools);
        self.seen = slot.id;
        // A file in the request is read, otherwise the window starts empty
        if let Some(file) = slot.arg.filter(|f| !f.is_empty()) {
            self.queue(file);
        }
    }

    /// Queues `path` for reading on the next frame, so the reading text is drawn once.
    fn queue(&mut self, path: String) {
        self.phase = Phase::Reading;
        self.pending = Some(path);
        self.notice = None;
    }

    /// Reads the queued file.
    pub fn step(&mut self) {
        // Nothing queued
        let Some(path) = self.pending.take() else {
            return;
        };
        self.read_now(&path);
    }

    /// Reads `path` and shows its rows or the reason it failed.
    fn read_now(&mut self, path: &str) {
        // The outcome picks the phase
        match self.tools.metadata().read(path) {
            MetadataOutcome::Read(read) => {
                self.name = read.name;
                self.path = read.path;
                self.rows = read.rows;
                self.can_strip = read.can_strip;
                self.phase = Phase::Loaded;
            }
            MetadataOutcome::Failed(message) => {
                self.path = path.to_owned();
                self.rows.clear();
                self.can_strip = false;
                self.phase = Phase::Failed(message);
            }
        }
    }

    /// A file dropped on the window is read.
    pub fn drop_file(&mut self, path: &str) {
        self.queue(path.to_owned());
    }

    /// Applies one action.
    pub fn apply(&mut self, action: MetadataAction) {
        // One step per action
        match action {
            MetadataAction::Open => self.open(),
            MetadataAction::CopyAll => self.tools.io().copy_text(&rows_as_text(&self.rows)),
            MetadataAction::AskStrip => self.confirm = true,
            MetadataAction::ConfirmStrip => self.strip(),
            MetadataAction::CancelStrip => self.confirm = false,
            MetadataAction::Search(text) => self.search = text,
        }
    }

    /// Asks for a file and reads it; a cancelled picker changes nothing.
    fn open(&mut self) {
        // Cancelling the picker changes nothing
        if let Some(path) = self.tools.io().pick_file() {
            self.queue(path);
        }
    }

    /// Strips the shown file, then reads it again so the rows show what is left.
    fn strip(&mut self) {
        self.confirm = false;
        let path = self.path.clone();
        let result = self.tools.metadata().strip(&path);
        // The outcome becomes the notice
        let notice = match result {
            StripResult::Done { removed: true } => Notice::Key("metadata-stripped"),
            StripResult::Done { removed: false } => Notice::Key("metadata-nothing-to-strip"),
            StripResult::Failed(message) => Notice::Raw(message),
        };
        self.read_now(&path);
        self.notice = Some(notice);
    }

    /// The line that replaces the rows, empty when rows are drawn.
    fn message(&self, i18n: &I18n, shown: usize) -> String {
        // Each phase and the filter have their own line
        match (&self.phase, shown) {
            (Phase::Empty, _) => i18n.tr("metadata-empty"),
            (Phase::Reading, _) => i18n.tr("metadata-reading"),
            (Phase::Failed(message), _) => message.clone(),
            (Phase::Loaded, 0) if self.rows.is_empty() => i18n.tr("metadata-none"),
            (Phase::Loaded, 0) => i18n.tr("metadata-no-match"),
            (Phase::Loaded, _) => String::new(),
        }
    }

    /// What the window draws.
    pub fn view(&self, i18n: &I18n) -> MetadataView {
        // The steps below run in order in `view`
        let shown = filter_rows(&self.rows, &self.search);
        let mut index = 0;
        let groups: Vec<GroupView> = group_rows(&shown)
            .into_iter()
            .map(|(name, rows)| GroupView {
                slug: slug(&name),
                count: rows.len(),
                rows: rows
                    .into_iter()
                    .map(|r| {
                        index += 1;
                        RowView {
                            index: index - 1,
                            is_link: crate::metadata::rows::is_url(&r.value),
                            tag: r.tag,
                            value: r.value,
                        }
                    })
                    .collect(),
                name,
            })
            .collect();
        let count = i18n.tr_args(
            "metadata-tags",
            &[("n", MessageArg::Text(self.rows.len().to_string()))],
            None,
        );
        // Each case has its own outcome
        let notice = match &self.notice {
            Some(Notice::Key(key)) => i18n.tr(key),
            Some(Notice::Raw(text)) => text.clone(),
            None => String::new(),
        };
        // Each case has its own outcome
        let name = match self.name.is_empty() {
            true => i18n.tr("metadata-no-file"),
            false => self.name.clone(),
        };
        // Before a file is chosen both the path line and the empty block say what to do
        let invitation = i18n.tr("metadata-hint");
        // Without a file the path line holds the invitation
        let path = match self.path.is_empty() {
            true => invitation.clone(),
            false => self.path.clone(),
        };
        // Only the empty phase has a second line
        let hint = match self.phase {
            Phase::Empty => invitation,
            Phase::Reading | Phase::Failed(_) | Phase::Loaded => String::new(),
        };
        MetadataView {
            name,
            path,
            hint,
            count,
            has_rows: !self.rows.is_empty(),
            can_strip: self.can_strip && self.phase == Phase::Loaded,
            search: self.search.clone(),
            notice,
            confirm: self.confirm,
            message: self.message(i18n, shown.len()),
            groups,
        }
    }
}
