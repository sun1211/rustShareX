//! What the inspect window tool (S-TOOL-23) shows and does: the picked window or control, its property rows, the
//! window settings (Always on top, opacity) and the error line. Pure state over the window tools service.
//!
//! Original: `InspectWindowViewModel`. Ported from `$TS window-tools-windows.tsx` (`InspectWindowWindow`).

use super::borderless_model::entry_text;
use super::widgets::Call;
use crate::host::ScreenToolsHost;
use crate::system::hub::SystemTool;
use crate::system::windows::{Inspection, ToolWindow};
use serde_json::json;

/// What the window shows.
#[derive(Debug, Clone, PartialEq)]
pub struct InspectView {
    /// The list entries: the placeholder first, then one per window.
    pub entries: Vec<String>,
    /// The chosen entry; 0 is the placeholder.
    pub selected: usize,
    /// Whether a pick is waiting for the user.
    pub picking: bool,
    /// Whether a window can be picked (a picker is wired).
    pub can_pick: bool,
    /// The target's title; `None` without a target.
    pub title: Option<String>,
    /// The target's process name.
    pub process: Option<String>,
    /// Whether the target is a control.
    pub is_control: bool,
    /// The property rows.
    pub rows: Vec<(String, String)>,
    /// Always on top of the target.
    pub top_most: bool,
    /// Opacity of the target in percent.
    pub opacity: f64,
    /// The platform can keep the target on top; without it the switch is disabled and says why.
    pub top_most_supported: bool,
    /// The platform can change the target's opacity; without it the slider is disabled and says why.
    pub opacity_supported: bool,
    /// Why the last change failed.
    pub error: Option<String>,
}

/// What the user did in the window.
#[derive(Debug, Clone, PartialEq)]
pub enum InspectAction {
    /// Pick a window (`false`) or a control (`true`) on screen.
    Pick(bool),
    /// A window was chosen from the list.
    Select(usize),
    /// Copy all rows.
    Copy,
    /// Read the rows again.
    Refresh,
    /// The Always on top switch.
    TopMost(bool),
    /// The opacity slider, in percent.
    Opacity(f64),
}

/// The state of the window.
pub struct InspectState {
    host: ScreenToolsHost,
    session: u64,
    revision: u64,
    windows: Vec<ToolWindow>,
    inspection: Option<Inspection>,
}

impl InspectState {
    /// A window state over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            host,
            session: 0,
            revision: u64::MAX,
            windows: Vec::new(),
            inspection: None,
        }
    }

    /// Whether the tool is open.
    pub fn is_open(&self) -> bool {
        self.host
            .system()
            .is_some_and(|s| s.hub.is_open(SystemTool::Inspect))
    }

    /// Whether a pick is waiting (the window keeps polling while it is).
    pub fn is_picking(&self) -> bool {
        self.host.system().is_some_and(|s| s.hub.picking())
    }

    /// Reads the windows and the target again when the hub changed since the last read.
    pub fn sync(&mut self) {
        // Without the system tools there is nothing to read
        let Some(system) = self.host.system() else {
            return;
        };
        let session = system.hub.session(SystemTool::Inspect);
        let revision = system.hub.revision();
        // Nothing moved since the last read
        if session == self.session && revision == self.revision {
            return;
        }
        self.session = session;
        self.revision = revision;
        self.windows = system.windows.list_windows();
        self.inspection = system.hub.target().and_then(|id| system.windows.inspect(&id));
    }

    /// What to show.
    pub fn view(&self) -> InspectView {
        // The first entry is the empty "no target" choice, then one entry per window
        let mut entries = vec![String::new()];
        entries.extend(self.windows.iter().map(entry_text));
        let target = self.inspection.as_ref();
        // The select shows the inspected window, shifted by one for the empty first entry
        let selected = target
            .and_then(|i| self.windows.iter().position(|w| w.id == i.window.id))
            .map_or(0, |p| p + 1);
        InspectView {
            entries,
            selected,
            picking: self.is_picking(),
            can_pick: self.host.system().is_some_and(|s| s.picker.is_some()),
            title: target.map(|i| i.window.title.clone()),
            process: target.map(|i| i.window.process_name.clone()),
            is_control: target.is_some_and(|i| i.is_control),
            rows: target.map_or_else(Vec::new, |i| {
                i.rows.iter().map(|r| (r.name.clone(), r.value.clone())).collect()
            }),
            top_most: target.is_some_and(|i| i.top_most),
            opacity: target.map_or(100.0, |i| f64::from(i.opacity)),
            top_most_supported: target.is_none_or(|i| i.top_most_supported),
            opacity_supported: target.is_none_or(|i| i.opacity_supported),
            error: self.host.system().and_then(|s| s.hub.error()),
        }
    }

    /// Applies what the user did; the command to run, if any.
    pub fn apply(&mut self, action: InspectAction) -> Option<Call> {
        // Each action maps to one command or one local refresh
        match action {
            InspectAction::Pick(controls) => Some(Call::new(
                "tools_screen.inspect.pick",
                json!({ "controls": controls }),
            )),
            InspectAction::Select(index) => {
                let id = index
                    .checked_sub(1)
                    .and_then(|i| self.windows.get(i))
                    .map(|w| w.id.clone());
                Some(Call::new("tools_screen.inspect.target", json!({ "id": id })))
            }
            InspectAction::Copy => {
                let text = self
                    .inspection
                    .as_ref()
                    .map(|i| i.text.clone())
                    .unwrap_or_default();
                Some(Call::new("tools_screen.inspect.copy", json!({ "text": text })))
            }
            InspectAction::Refresh => {
                self.revision = u64::MAX;
                None
            }
            InspectAction::TopMost(on) => {
                Some(Call::new("tools_screen.inspect.top_most", json!({ "on": on })))
            }
            InspectAction::Opacity(percent) => Some(Call::new(
                "tools_screen.inspect.opacity",
                json!({ "percent": percent.round() as i32 }),
            )),
        }
    }
}
