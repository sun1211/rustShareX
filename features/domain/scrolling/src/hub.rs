//! The state of the scrolling capture window, fed by the capture loop's events and read by the window.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_stitching::{ScrollingEvent, ScrollingMessage, ScrollingOptions, ScrollingState};

/// What the host does when the window asks (the capture loop, the file task, the clipboard, the browser).
pub trait ScrollingBackend: Send + Sync {
    /// Starts a capture, or stops the one that runs.
    fn start_stop(&self);
    /// Hands the stitched picture to the upload task.
    fn upload(&self);
    /// Copies the stitched picture to the clipboard.
    fn copy(&self);
    /// Stores the options.
    fn save_options(&self, options: ScrollingOptions);
    /// Opens a web page.
    fn open_url(&self, url: &str);
}

/// A copy of what the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScrollSnapshot {
    /// The state.
    pub state: ScrollingState,
    /// The status text.
    pub message: ScrollingMessage,
    /// Size of the stitched picture so far.
    pub size: Option<(u32, u32)>,
    /// The stitched picture as PNG, once a capture produced one.
    pub preview: Option<Arc<Vec<u8>>>,
    /// The options as stored.
    pub options: ScrollingOptions,
    /// The captured region (x, y, width, height in physical pixels) while the border shows.
    pub border: Option<(i32, i32, u32, u32)>,
}

/// What wakes the UI: a frame is asked for when the capture loop changes what the window shows.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// The shared state.
pub struct ScrollingHub {
    inner: Mutex<ScrollSnapshot>,
    backend: Arc<dyn ScrollingBackend>,
    /// The callback that wakes the UI, once one is attached.
    waker: Mutex<Option<Waker>>,
}

impl ScrollingHub {
    /// A hub over `backend`, idle and with the default options.
    pub fn new(backend: Arc<dyn ScrollingBackend>, options: ScrollingOptions) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(ScrollSnapshot {
                state: ScrollingState::Ready,
                message: ScrollingMessage::Ready,
                size: None,
                preview: None,
                options,
                border: None,
            }),
            backend,
            waker: Mutex::new(None),
        })
    }

    /// Sets the callback that wakes the UI: the capture loop runs on its own thread, so the window does not poll the hub, it is
    /// told (plan v6 card R-01, RC3).
    pub fn set_waker(&self, waker: Waker) {
        *self.waker.lock().unwrap_or_else(PoisonError::into_inner) = Some(waker);
    }

    /// Wakes the UI when one is attached. The snapshot lock is never held here, so a waker may read the hub.
    fn wake(&self) {
        let waker = self.waker.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Only an attached UI has something to wake
        if let Some(wake) = waker {
            wake();
        }
    }

    fn lock(&self) -> MutexGuard<'_, ScrollSnapshot> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the window shows now.
    pub fn snapshot(&self) -> ScrollSnapshot {
        self.lock().clone()
    }

    /// The host that does the work.
    pub fn backend(&self) -> &Arc<dyn ScrollingBackend> {
        &self.backend
    }

    /// Applies one event of the capture loop.
    pub fn apply(&self, event: &ScrollingEvent) {
        {
            let mut s = self.lock();
            // Each event changes one part of the picture the window draws
            match event {
                ScrollingEvent::State(state) => s.state = *state,
                ScrollingEvent::Message(message) => s.message = *message,
                ScrollingEvent::Progress { width, height, .. } => s.size = Some((*width, *height)),
            }
        }
        // The window draws the change on its next frame
        self.wake();
    }

    /// The stitched picture of the last capture.
    pub fn set_preview(&self, png: Vec<u8>) {
        self.lock().preview = Some(Arc::new(png));
        self.wake();
    }

    /// Shows (`Some`) or hides (`None`) the border around the captured region.
    pub fn set_border(&self, border: Option<(i32, i32, u32, u32)>) {
        self.lock().border = border;
        self.wake();
    }

    /// The options were saved.
    pub fn set_options(&self, options: ScrollingOptions) {
        self.lock().options = options;
        self.wake();
    }
}
