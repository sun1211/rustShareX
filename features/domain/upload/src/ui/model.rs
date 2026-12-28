//! What the drawing parts of the destination settings window share: what a frame reads, what the user can ask for and the
//! window's own state (text boxes, selections, the folder browsers).
//!
//! Original: `DestinationSettingsViewModel`. Ported from: `$TS destination-settings.tsx` and `editors.tsx` (the per-editor `useState`s).

use crate::mega::Folder;
use crate::page_model::Card;
use serde_json::Value;
use std::collections::HashMap;
use sx_kernel::i18n::I18n;
use sx_ui_kit::theme::Theme;

/// What one frame of any part reads.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The masked upload settings of the window (`upload.config.view`).
    pub config: &'a Value,
    /// The cards of the page on show.
    pub cards: &'a [Card],
    /// The address an upload of `example.png` gets with the current Amazon S3 settings.
    pub preview: &'a str,
}

/// What a list editor asks for.
#[derive(Clone, Debug)]
pub enum ListOp {
    /// A new default item at the end.
    Add,
    /// A copy of the item at the index.
    Duplicate(usize),
    /// Removes the item at the index.
    Remove(usize),
}

/// A move of a folder browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Lists the folder on screen again.
    Refresh,
    /// Goes into the highlighted folder.
    Open,
    /// Goes up one folder.
    Back,
    /// Goes back to the root.
    Root,
}

/// What the user asked for this frame; the window turns each into a command or a change of its own state.
#[derive(Clone, Debug)]
pub enum Action {
    /// Shows another page.
    Go(String),
    /// Writes a field of the page (`upload.config.set`).
    Set(String, Value),
    /// Runs a command with its params.
    Run(&'static str, Value),
    /// Edits the list at `path`.
    List {
        /// The list member.
        path: String,
        /// The class of one item.
        class: &'static str,
        /// What to do.
        op: ListOp,
        /// The list as drawn.
        items: Vec<Value>,
    },
    /// Writes the default folder of its class: back to the root.
    ResetFolder {
        /// The folder member.
        path: String,
        /// Its class.
        class: &'static str,
    },
    /// Picks a folder of the browser as the stored one.
    PickFolder {
        /// The folder member.
        path: String,
        /// Its class.
        class: &'static str,
        /// The folder.
        folder: Folder,
    },
    /// Moves a folder browser.
    Browse(&'static str, Step),
    /// Answers the MEGA two-factor prompt: the code, or `None` for Cancel.
    TwoFactor(Option<String>),
}

/// The state of one account card.
#[derive(Default)]
pub struct AccountUi {
    /// The code, PIN or verifier typed so far.
    pub code: String,
    /// The last failure, empty when none.
    pub message: String,
    /// The browser flow is running (the loopback wait).
    pub waiting: bool,
}

/// The state of one folder browser.
#[derive(Default)]
pub struct Browser {
    /// The folders from the root to the one on screen.
    pub path: Vec<Folder>,
    /// The loaded children, `None` until a Refresh.
    pub items: Option<Vec<Folder>>,
    /// The id of the highlighted child.
    pub highlighted: Option<String>,
    /// The last failure, empty when none.
    pub message: String,
}

/// The credentials typed on a puush or LobFile card (never stored).
#[derive(Default)]
pub struct Credentials {
    /// The e-mail or user name.
    pub email: String,
    /// The password.
    pub password: String,
}

/// Everything the window keeps between frames.
#[derive(Default)]
pub struct Local {
    /// The id of the page on show.
    pub page: String,
    /// Account cards by member.
    pub accounts: HashMap<String, AccountUi>,
    /// The selected position of each list by control id.
    pub lists: HashMap<String, usize>,
    /// Folder browsers by page.
    pub browsers: HashMap<String, Browser>,
    /// Credentials by page.
    pub credentials: HashMap<String, Credentials>,
    /// The last failure of a login or listing by page.
    pub notes: HashMap<String, String>,
    /// The MEGA two-factor code typed so far while the prompt is open.
    pub two_factor: Option<String>,
    /// A sign-in, a listing or a test talks to its server.
    pub busy: bool,
}
