//! The state of the directory indexer window (S-TOOL-21): the folder, the options, the generated text and the notice.
//! Ported from: `$TS packages/ui-dom/src/tools/indexer/indexer-window.tsx`.

use crate::data_tools::{DataTools, Tool};
use crate::indexer::service::IndexResult;
use sx_kernel::i18n::I18n;
use sx_tools_data::indexer::{IndexerOutput, IndexerSettings};

/// The output formats in the order of the format picker.
const FORMATS: [(IndexerOutput, &str, &str); 4] = [
    (IndexerOutput::Html, "html", "indexer-format-html"),
    (IndexerOutput::Txt, "txt", "indexer-format-txt"),
    (IndexerOutput::Xml, "xml", "indexer-format-xml"),
    (IndexerOutput::Json, "json", "indexer-format-json"),
];

/// What the user asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum IndexerAction {
    /// The folder path was edited.
    Folder(String),
    /// Choose the folder.
    Browse,
    /// Generate the index.
    Generate,
    /// The format index changed.
    Format(usize),
    /// The depth changed.
    Depth(f64),
    /// Skip hidden folders flipped.
    SkipHiddenFolders(bool),
    /// Skip hidden files flipped.
    SkipHiddenFiles(bool),
    /// Folders only flipped.
    FoldersOnly(bool),
    /// Show sizes flipped.
    ShowSizes(bool),
    /// The footer flipped.
    Footer(bool),
    /// The indentation text was edited.
    Indentation(String),
    /// The empty line after folders flipped.
    EmptyLine(bool),
    /// XML attributes flipped.
    Attributes(bool),
    /// Parseable JSON flipped.
    Parseable(bool),
    /// Display folder paths flipped.
    DisplayPath(bool),
    /// Limit paths to the root flipped.
    LimitPath(bool),
    /// Custom CSS flipped.
    CustomCss(bool),
    /// The CSS file path was edited.
    CssPath(String),
    /// Choose the CSS file.
    BrowseCss,
    /// Save the output to a file.
    Save,
    /// Upload the output.
    Upload,
}

/// Where the window is in generating.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Phase {
    /// Nothing generated yet.
    Idle,
    /// A generation is queued for the next frame.
    Generating,
    /// The output is ready.
    Ready,
    /// Generating failed; the reason.
    Failed(String),
}

/// What the window draws.
#[derive(Clone, Debug, PartialEq)]
pub struct IndexerView {
    /// The folder path.
    pub folder: String,
    /// The options.
    pub settings: IndexerSettings,
    /// The translated format labels.
    pub formats: Vec<String>,
    /// Index of the chosen format.
    pub format: usize,
    /// Whether a generation is queued.
    pub generating: bool,
    /// Whether Generate can be pressed (a folder is set and nothing runs).
    pub can_generate: bool,
    /// The translated state line.
    pub state: String,
    /// The failure text, empty for none.
    pub error: String,
    /// The generated text shown as source (not for HTML).
    pub source: String,
    /// Whether output exists.
    pub ready: bool,
    /// Whether the output is HTML (shown as a note, not as text).
    pub html: bool,
    /// The translated notice, empty for none.
    pub notice: String,
}

/// The state of the indexer window.
pub struct IndexerState {
    tools: DataTools,
    seen: u64,
    folder: String,
    settings: IndexerSettings,
    phase: Phase,
    text: String,
    extension: String,
    default_name: String,
    notice: Option<&'static str>,
    pending: bool,
}

impl IndexerState {
    /// A window state over `tools`, with the saved options.
    pub fn new(tools: DataTools) -> Self {
        let settings = tools.indexer().settings();
        Self {
            tools,
            seen: 0,
            folder: String::new(),
            settings,
            phase: Phase::Idle,
            text: String::new(),
            extension: String::new(),
            default_name: String::new(),
            notice: None,
            pending: false,
        }
    }

    /// Whether the window is wanted.
    pub fn is_open(&self) -> bool {
        self.tools.hub().is_open(Tool::Indexer)
    }

    /// Whether a generation waits for the next frame.
    pub fn is_pending(&self) -> bool {
        self.pending
    }

    /// Takes over a new opening request: a fresh session, generating at once when a folder came.
    pub fn sync(&mut self) {
        // A closed window has nothing to take over
        let Some(slot) = self.tools.hub().slot(Tool::Indexer).filter(|s| s.open) else {
            return;
        };
        // The same request is not handled twice
        if slot.id == self.seen {
            return;
        }
        let tools = self.tools.clone();
        *self = Self::new(tools);
        self.seen = slot.id;
        // A folder in the request is indexed at once
        if let Some(folder) = slot.arg.filter(|f| !f.is_empty()) {
            self.folder = folder;
            self.queue();
        }
    }

    /// Queues a generation for the next frame, so the generating state is drawn once.
    fn queue(&mut self) {
        self.phase = Phase::Generating;
        self.pending = true;
        self.notice = None;
    }

    /// Runs the queued generation.
    pub fn step(&mut self) {
        // Nothing queued
        if !std::mem::take(&mut self.pending) {
            return;
        }
        let result = self.tools.indexer().generate(&self.folder, Some(&self.settings));
        // The outcome picks the phase
        match result {
            IndexResult::Done {
                text,
                extension,
                default_name,
            } => {
                self.text = text;
                self.extension = extension;
                self.default_name = default_name;
                self.phase = Phase::Ready;
            }
            IndexResult::Failed(message) => self.phase = Phase::Failed(message),
        }
    }

    /// Changes the options and stores them.
    fn edit(&mut self, change: impl FnOnce(&mut IndexerSettings)) {
        change(&mut self.settings);
        self.tools.indexer().save_settings(self.settings.clone());
    }

    /// Applies one action.
    pub fn apply(&mut self, action: IndexerAction) {
        // One output step or option edit per action
        match action {
            IndexerAction::Folder(path) => self.folder = path,
            IndexerAction::Browse => self.browse(),
            IndexerAction::Generate => self.queue(),
            IndexerAction::Save => self.save(),
            IndexerAction::Upload => self.upload(),
            IndexerAction::Format(i) => {
                self.edit(|s| s.output = FORMATS.get(i).map_or(IndexerOutput::Html, |f| f.0.clone()))
            }
            IndexerAction::Depth(d) => self.edit(|s| s.max_depth_level = d.max(0.0) as u32),
            IndexerAction::SkipHiddenFolders(on) => self.edit(|s| s.skip_hidden_folders = on),
            IndexerAction::SkipHiddenFiles(on) => self.edit(|s| s.skip_hidden_files = on),
            IndexerAction::FoldersOnly(on) => self.edit(|s| s.skip_files = on),
            IndexerAction::ShowSizes(on) => self.edit(|s| s.show_size_info = on),
            IndexerAction::Footer(on) => self.edit(|s| s.add_footer = on),
            IndexerAction::Indentation(text) => self.edit(|s| s.indentation_text = text),
            IndexerAction::EmptyLine(on) => self.edit(|s| s.add_empty_line_after_folders = on),
            IndexerAction::Attributes(on) => self.edit(|s| s.use_attribute = on),
            IndexerAction::Parseable(on) => self.edit(|s| s.create_parseable_json = on),
            IndexerAction::DisplayPath(on) => self.edit(|s| s.display_path = on),
            IndexerAction::LimitPath(on) => self.edit(|s| s.display_path_limited = on),
            IndexerAction::CustomCss(on) => self.edit(|s| s.use_custom_css_file = on),
            IndexerAction::CssPath(path) => self.edit(|s| s.custom_css_file_path = path),
            IndexerAction::BrowseCss => self.browse_css(),
        }
    }

    /// Asks for the CSS file; a cancelled picker changes nothing.
    fn browse_css(&mut self) {
        // Cancelling the picker changes nothing
        if let Some(path) = self.tools.io().pick_file() {
            self.edit(|s| s.custom_css_file_path = path);
        }
    }

    /// Asks for a folder; a cancelled picker changes nothing.
    fn browse(&mut self) {
        // Cancelling the picker changes nothing
        if let Some(path) = self.tools.io().pick_folder() {
            self.folder = path;
        }
    }

    /// Writes the output to a file the user chose.
    fn save(&mut self) {
        let suggested = format!("{}.{}", self.default_name, self.extension);
        // Cancelling the picker changes nothing
        let Some(path) = self.tools.io().pick_save(&suggested) else {
            return;
        };
        // Each case has its own outcome
        self.notice = match self.tools.indexer().save(&self.text, &path) {
            true => Some("indexer-saved"),
            false => Some("indexer-save-failed"),
        };
    }

    /// Hands the output to the upload pipeline.
    fn upload(&mut self) {
        self.tools.indexer().upload(&self.text, &self.extension);
        self.notice = Some("indexer-uploading");
    }

    /// The translated state line.
    fn state_text(&self, i18n: &I18n) -> String {
        // One line per phase
        match self.phase {
            Phase::Generating => i18n.tr("indexer-generating"),
            Phase::Ready => i18n.tr("indexer-ready"),
            Phase::Idle | Phase::Failed(_) => String::new(),
        }
    }

    /// The text shown as source, empty when none is shown.
    fn source_text(&self, shown: bool) -> String {
        // Only a ready non-HTML output is shown
        match shown {
            true => self.text.clone(),
            false => String::new(),
        }
    }

    /// What the window draws.
    pub fn view(&self, i18n: &I18n) -> IndexerView {
        let format = FORMATS
            .iter()
            .position(|f| f.0 == self.settings.output)
            .unwrap_or(0);
        let ready = self.phase == Phase::Ready;
        // The text on screen was made with the extension it carries, whatever the picker shows now
        let html = self.extension == "html";
        // Each case has its own outcome
        let error = match &self.phase {
            Phase::Failed(message) => message.clone(),
            Phase::Idle | Phase::Generating | Phase::Ready => String::new(),
        };
        IndexerView {
            folder: self.folder.clone(),
            settings: self.settings.clone(),
            formats: FORMATS.iter().map(|f| i18n.tr(f.2)).collect(),
            format,
            generating: self.phase == Phase::Generating,
            can_generate: self.phase != Phase::Generating && !self.folder.trim().is_empty(),
            state: self.state_text(i18n),
            error,
            source: self.source_text(ready && !html),
            ready,
            html,
            notice: self.notice.map(|k| i18n.tr(k)).unwrap_or_default(),
        }
    }
}
