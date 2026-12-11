//! What the drawing parts of the custom uploader window share: what a frame reads, what the user can ask for and the window's own
//! state (search text, tab, status line, dialogs and the key-value rows being edited).
//!
//! Original: `CustomUploaderSettingsViewModel`. Ported from: `$TS custom-uploader-settings.tsx` (the `useState`s of the window).

use crate::custom::{Library, Summary, TestOutcome};
use serde_json::Value;
use std::collections::HashMap;
use sx_kernel::i18n::I18n;
use sx_sharex_json::Value as Item;
use sx_sxcu::DestinationFlag;
use sx_ui_kit::theme::Theme;

/// The tabs of the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    /// Name, capabilities, endpoint summary.
    Overview,
    /// Method, request URL, parameters, headers.
    Request,
    /// Body type and its editors.
    Body,
    /// Result, thumbnail and deletion URL, error message.
    Response,
    /// The active uploader per type and the Test buttons.
    Test,
}

impl Section {
    /// The tabs in the order they are drawn.
    pub const ALL: [Section; 5] = [
        Section::Overview,
        Section::Request,
        Section::Body,
        Section::Response,
        Section::Test,
    ];

    /// The id word of the tab and of its panel (`s-cu-01-tab-<key>`, `s-cu-01-section-<key>`).
    pub fn key(self) -> &'static str {
        // One word per tab
        match self {
            Section::Overview => "overview",
            Section::Request => "request",
            Section::Body => "body",
            Section::Response => "response",
            Section::Test => "test",
        }
    }

    /// The translation key of the tab's label.
    pub fn label(self) -> &'static str {
        // One label per tab
        match self {
            Section::Overview => "cu-section-overview",
            Section::Request => "cu-section-request",
            Section::Body => "cu-section-body",
            Section::Response => "cu-section-response",
            Section::Test => "cu-section-test",
        }
    }

    /// The position of the tab in [`Section::ALL`].
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

/// One row of a key-value editor: the texts as typed, valid or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The key.
    pub name: String,
    /// The value.
    pub value: String,
}

/// One key-value editor (Parameters, Headers or Arguments).
#[derive(Default)]
pub struct KvEditor {
    /// The rows on screen.
    pub rows: Vec<Row>,
    /// The uploader and the dictionary the rows were last matched against (`None` until the first frame).
    pub seen: Option<(usize, Vec<(String, String)>)>,
}

/// The line of the status bar, with what its text needs (the text is built when drawn).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// "Changes are applied immediately."
    Applied,
    /// A new uploader was created.
    Created,
    /// The selected uploader was copied.
    Duplicated,
    /// The selected uploader was removed.
    Removed,
    /// Every uploader was removed.
    Cleared,
    /// Files were imported: how many uploaders they added.
    Imported(usize),
    /// Nothing was imported: why the last file was refused (the library's own text).
    Refused(String),
    /// An export was refused: the library's reason.
    ExportRefused(String),
    /// One file was exported: its name.
    ExportedOne(String),
    /// Files were exported: how many.
    ExportedAll(usize),
    /// A file could not be written.
    ExportFailed,
    /// A test is running: the title of the uploader.
    Testing(String),
    /// The test ended without errors.
    TestCompleted,
    /// The test ended with errors.
    TestFailed,
    /// The test did not run.
    TestCancelled,
}

/// A dialog over the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Overlay {
    /// "Remove all custom uploaders?"
    Clear,
    /// The warning before an export holds credentials; `all` says which export asked.
    Secrets {
        /// Export all rather than the selected uploader.
        all: bool,
    },
    /// The text the text test uploads.
    TextTest {
        /// The text typed so far.
        text: String,
    },
    /// S-CU-01a: the URL syntax test.
    Syntax {
        /// The sample response.
        response: String,
        /// The expression.
        expression: String,
    },
    /// What a test answered.
    Result(TestOutcome),
}

/// Everything the window keeps between frames.
pub struct Local {
    /// The uploader the user picked; the first one in the list stands in for none.
    pub selected: Option<usize>,
    /// The search box.
    pub search: String,
    /// The tab on show.
    pub section: Section,
    /// The status bar line.
    pub status: Status,
    /// A test is running.
    pub testing: bool,
    /// The dialog on show.
    pub overlay: Option<Overlay>,
    /// The key-value editors by name (`parameters`, `headers`, `arguments`).
    pub kv: HashMap<&'static str, KvEditor>,
}

impl Default for Local {
    fn default() -> Self {
        Self {
            selected: None,
            search: String::new(),
            section: Section::Overview,
            status: Status::Applied,
            testing: false,
            overlay: None,
            kv: HashMap::new(),
        }
    }
}

/// What one frame of any part reads.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The library: every uploader and the active one per type.
    pub library: &'a Library,
    /// The uploaders the search lets through.
    pub shown: &'a [&'a Summary],
    /// The search box holds text (the count then says "n of m").
    pub filtered: bool,
    /// A test is running.
    pub testing: bool,
    /// The line of the status bar.
    pub status: &'a Status,
    /// The uploader on show in the editor (its position in the list).
    pub effective: Option<usize>,
    /// Its row in the library.
    pub summary: Option<&'a Summary>,
    /// Its members.
    pub item: Option<&'a Item>,
    /// The URL syntax overlay's result for what is typed in it.
    pub syntax_result: &'a str,
}

/// How a request-data editor reformats its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reformat {
    /// Indented.
    Beautify,
    /// One line (JSON only).
    Minify,
}

/// What the user asked for this frame; the window turns each into a command, a host call or a change of its own state.
#[derive(Clone, Debug)]
pub enum Action {
    /// Picks an uploader of the list.
    Select(usize),
    /// A new uploader.
    New,
    /// Asks which `.sxcu` files to import.
    Import,
    /// Copies the selected uploader.
    Duplicate,
    /// Exports the selected uploader.
    ExportSelected,
    /// Removes the selected uploader.
    Remove,
    /// Exports every uploader.
    ExportAll,
    /// Asks before removing every uploader.
    ClearAsk,
    /// Opens the guide in the browser.
    Guide,
    /// Shows another tab.
    Section(Section),
    /// Writes members of the selected uploader (`upload.custom.update`).
    Patch(Value),
    /// Reformats the request data of the selected uploader.
    Reformat(Reformat),
    /// Makes an uploader the active one of a destination type.
    SelectKind(DestinationFlag, usize),
    /// Runs the test of a destination type.
    Test(DestinationFlag),
    /// Opens the URL syntax overlay.
    SyntaxOpen,
    /// Changes the text typed in the URL syntax overlay.
    SyntaxEdit {
        /// The sample response.
        response: String,
        /// The expression.
        expression: String,
    },
    /// Changes the text of the text test dialog.
    TextTestEdit(String),
    /// Runs the text test with the typed text.
    TextTestRun(String),
    /// Answers the warning about credentials.
    Secrets(bool),
    /// Answers "Remove all custom uploaders?".
    ClearAnswer(bool),
    /// Closes the dialog on show.
    CloseOverlay,
    /// Copies the link of a test result.
    CopyResult(String),
    /// Opens the link of a test result in the browser.
    OpenResult(String),
}
