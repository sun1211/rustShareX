//! What the network monitor (S-TOOL-28) shows and does: the view of the checks the service runs and the choices sent
//! back to it. Pure state over the network monitor service.
//!
//! Original: `NetworkMonitorViewModel`. Ported from `$TS network-monitor-window.tsx` (`NetworkMonitorWindow`).

use super::widgets::Call;
use crate::host::ScreenToolsHost;
use crate::system::hub::SystemTool;
use crate::system::network::MonitorView;
use serde_json::json;
use sx_tools_data::network_monitor::{MONITOR_INTERVALS, MONITOR_RANGES, MONITOR_TARGETS};

/// What the user did in the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetworkAction {
    /// Start checking.
    Start,
    /// Pause checking.
    Pause,
    /// A target was chosen, by index.
    Target(usize),
    /// An interval was chosen, by index.
    Interval(usize),
    /// A chart range was chosen, by index.
    Range(usize),
    /// Copy all events.
    Copy,
    /// Clear the event log.
    Clear,
    /// Open the log file.
    OpenLog,
}

/// The state of the window.
pub struct NetworkState {
    host: ScreenToolsHost,
}

/// A command with an `id` param.
fn id_call(command: &'static str, id: Option<&str>) -> Option<Call> {
    // An index out of range has no id and sends nothing
    id.map(|id| Call::new(command, json!({ "id": id })))
}

impl NetworkState {
    /// A window state over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self { host }
    }

    /// Whether the tool is open.
    pub fn is_open(&self) -> bool {
        self.host
            .system()
            .is_some_and(|s| s.hub.is_open(SystemTool::Network))
    }

    /// The current view; `None` without the system tools.
    pub fn view(&self) -> Option<MonitorView> {
        self.host.system().map(|s| s.network.view())
    }

    /// Applies what the user did; the command to run.
    pub fn apply(&self, action: NetworkAction) -> Option<Call> {
        // Each action maps to one command
        match action {
            NetworkAction::Start => Some(Call::bare("tools_screen.network_monitor.start")),
            NetworkAction::Pause => Some(Call::bare("tools_screen.network_monitor.stop")),
            NetworkAction::Target(i) => id_call(
                "tools_screen.network_monitor.target",
                MONITOR_TARGETS.get(i).map(|t| t.id),
            ),
            NetworkAction::Interval(i) => id_call(
                "tools_screen.network_monitor.interval",
                MONITOR_INTERVALS.get(i).map(|t| t.id),
            ),
            NetworkAction::Range(i) => id_call(
                "tools_screen.network_monitor.range",
                MONITOR_RANGES.get(i).map(|t| t.id),
            ),
            NetworkAction::Copy => Some(Call::bare("tools_screen.network_monitor.copy")),
            NetworkAction::Clear => Some(Call::bare("tools_screen.network_monitor.clear")),
            NetworkAction::OpenLog => Some(Call::bare("tools_screen.network_monitor.open_log")),
        }
    }
}
