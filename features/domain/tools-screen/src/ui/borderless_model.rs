//! What the borderless window tool (S-TOOL-22) shows and does: the window list, the typed title, the three options
//! and the error line. Pure state over the window tools service; no drawing here.
//!
//! Original: `BorderlessWindowViewModel`. Ported from `$TS window-tools-windows.tsx` (`BorderlessWindowWindow`).

use super::widgets::Call;
use crate::host::ScreenToolsHost;
use crate::system::hub::SystemTool;
use crate::system::windows::{BorderlessOptions, ToolWindow};
use serde_json::json;

/// What the window shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BorderlessView {
    /// The list entries: the placeholder first, then one per window as `title (process)`.
    pub entries: Vec<String>,
    /// The chosen entry; 0 is the placeholder.
    pub selected: usize,
    /// The typed title.
    pub title: String,
    /// The remember option.
    pub remember: bool,
    /// The close-after-toggling option.
    pub close_after: bool,
    /// The keep-taskbar option.
    pub taskbar: bool,
    /// Why the last toggle failed.
    pub error: Option<String>,
    /// Toggle needs a title.
    pub can_toggle: bool,
}

/// What the user did in the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BorderlessAction {
    /// A window was chosen from the list.
    Select(usize),
    /// The title was edited.
    Title(String),
    /// The remember option changed.
    Remember(bool),
    /// The close-after-toggling option changed.
    CloseAfter(bool),
    /// The keep-taskbar option changed.
    Taskbar(bool),
    /// The Toggle button.
    Toggle,
}

/// The state of the window.
pub struct BorderlessState {
    host: ScreenToolsHost,
    session: u64,
    windows: Vec<ToolWindow>,
    options: BorderlessOptions,
    selected: usize,
    title: String,
}

/// The list entry of a window: `title (process)`, or `(process)` without a title.
pub fn entry_text(window: &ToolWindow) -> String {
    // A window without a title shows only its process
    if window.title.is_empty() {
        return format!("({})", window.process_name);
    }
    format!("{} ({})", window.title, window.process_name)
}

impl BorderlessState {
    /// A window state over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            host,
            session: 0,
            windows: Vec::new(),
            options: BorderlessOptions::default(),
            selected: 0,
            title: String::new(),
        }
    }

    /// Whether the tool is open.
    pub fn is_open(&self) -> bool {
        self.host
            .system()
            .is_some_and(|s| s.hub.is_open(SystemTool::Borderless))
    }

    /// Takes over a new session: the options and the windows are read again.
    pub fn sync(&mut self) {
        // Without the system tools the window has nothing to show
        let Some(system) = self.host.system() else {
            return;
        };
        let session = system.hub.session(SystemTool::Borderless);
        // The same session keeps what the user typed
        if session == self.session {
            return;
        }
        let state = system.windows.borderless_state();
        self.session = session;
        self.title = state.options.window_title.clone();
        self.options = state.options;
        self.windows = state.windows;
        self.selected = 0;
    }

    /// What to show.
    pub fn view(&self) -> BorderlessView {
        let mut entries = vec![String::new()];
        entries.extend(self.windows.iter().map(entry_text));
        BorderlessView {
            entries,
            selected: self.selected,
            title: self.title.clone(),
            remember: self.options.remember_window_title,
            close_after: self.options.auto_close_window,
            taskbar: self.options.exclude_taskbar_area,
            error: self.host.system().and_then(|s| s.hub.error()),
            can_toggle: !self.title.trim().is_empty(),
        }
    }

    /// Forgets the error line (an edit makes it stale).
    fn clear_error(&self) {
        // The error line lives in the hub so a command can set it
        if let Some(system) = self.host.system() {
            system.hub.set_error(None);
        }
    }

    /// The options as a command to save them.
    fn options_call(&self) -> Call {
        Call::new(
            "tools_screen.borderless.options",
            json!({
                "remember_window_title": self.options.remember_window_title,
                "window_title": self.options.window_title,
                "auto_close_window": self.options.auto_close_window,
                "exclude_taskbar_area": self.options.exclude_taskbar_area,
            }),
        )
    }

    /// Applies what the user did; the command to run, if any.
    pub fn apply(&mut self, action: BorderlessAction) -> Option<Call> {
        // Each action changes the state it names
        match action {
            BorderlessAction::Select(index) => {
                self.selected = index;
                // Choosing a window copies its title into the title box
                if let Some(window) = index.checked_sub(1).and_then(|i| self.windows.get(i)) {
                    self.title = window.title.clone();
                    self.clear_error();
                }
                None
            }
            BorderlessAction::Title(text) => {
                self.title = text;
                self.clear_error();
                None
            }
            BorderlessAction::Remember(on) => {
                self.options.remember_window_title = on;
                Some(self.options_call())
            }
            BorderlessAction::CloseAfter(on) => {
                self.options.auto_close_window = on;
                Some(self.options_call())
            }
            BorderlessAction::Taskbar(on) => {
                self.options.exclude_taskbar_area = on;
                Some(self.options_call())
            }
            BorderlessAction::Toggle => Some(Call::new(
                "tools_screen.borderless.toggle",
                json!({ "title": self.title }),
            )),
        }
    }
}
