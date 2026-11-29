//! The hub the windows share: which print window is open, and the service behind them.

use crate::service::{PrintService, PrintWindows};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The open flags of the two print windows; the shell's `wants_open` reads them.
#[derive(Debug, Default)]
pub struct PrintHub {
    options: AtomicBool,
    preview: AtomicBool,
}

impl PrintHub {
    /// A hub with both windows closed.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Whether the options window should be open.
    pub fn options_open(&self) -> bool {
        self.options.load(Ordering::SeqCst)
    }

    /// Whether the preview window should be open.
    pub fn preview_open(&self) -> bool {
        self.preview.load(Ordering::SeqCst)
    }
}

impl PrintWindows for PrintHub {
    fn open_options(&self) {
        self.options.store(true, Ordering::SeqCst);
    }

    fn open_preview(&self) {
        self.preview.store(true, Ordering::SeqCst);
    }

    fn close_options(&self) {
        self.options.store(false, Ordering::SeqCst);
    }

    fn close_preview(&self) {
        self.preview.store(false, Ordering::SeqCst);
    }
}

/// What a print window works through.
#[derive(Clone)]
pub struct PrintUiHost {
    /// The session.
    pub service: Arc<PrintService>,
    /// The open flags.
    pub hub: Arc<PrintHub>,
}
