//! The headless services of the system tool windows (R9-06): window tools, clipboard viewer, network monitor.

pub mod clipboard;
pub mod commands;
pub mod hub;
pub mod network;
pub mod real;
pub mod windows;

use clipboard::ClipboardViewerService;
use hub::SystemHub;
use network::NetworkMonitorService;
use std::sync::Arc;
use windows::WindowToolsService;

/// Lets the user point at a window on the screen (the capture overlay's window snapping).
pub trait WindowPicker: Send + Sync {
    /// The id of the picked window, or of the picked control when `controls`; `None` is a cancel.
    fn pick(&self, controls: bool) -> Option<String>;
}

/// The system tools of the host.
#[derive(Clone)]
pub struct SystemTools {
    /// The borderless and inspect tools.
    pub windows: WindowToolsService,
    /// The clipboard viewer.
    pub clipboard: ClipboardViewerService,
    /// The network monitor.
    pub network: NetworkMonitorService,
    /// The window pick of the inspect tool; without one the pick buttons stay disabled.
    pub picker: Option<Arc<dyn WindowPicker>>,
    /// The windows' shared state.
    pub hub: SystemHub,
}

impl SystemTools {
    /// The tools over their services.
    pub fn new(
        windows: WindowToolsService,
        clipboard: ClipboardViewerService,
        network: NetworkMonitorService,
    ) -> Self {
        let hub = SystemHub::new();
        let wake = hub.clone();
        // A change of the monitor wakes the windows
        network.set_waker(Arc::new(move || wake.wake()));
        Self {
            windows,
            clipboard,
            network,
            picker: None,
            hub,
        }
    }

    /// Adds the window pick.
    pub fn with_picker(mut self, picker: Arc<dyn WindowPicker>) -> Self {
        self.picker = Some(picker);
        self
    }
}
