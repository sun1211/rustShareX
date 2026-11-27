//! The scrolling capture loop (`$TS` `services/scrolling-capture-service.ts`, original `ScrollingCaptureManager` +
//! the window integration): pick a region and the window under it, scroll that window step by step while grabbing the
//! region, stitch the frames, and hand the long picture on. Stopping, identical frames (bottom reached) and a failed
//! stitch all end the loop; the result keeps what was stitched.
//!
//! Everything the OS does (picking, grabbing, scrolling, sleeping, the border) comes through [`ScrollingHost`], so the
//! loop is plain, testable code. Persisting the options belongs to the settings feature.

use crate::displays::FrameBounds;
use crate::stitch::{ScrollingCaptureStatus, ScrollingStitcher, StitchOptions};
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use sx_raster::RgbaImage;

/// Original: `ScrollMethod`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollMethod {
    /// Mouse wheel notches.
    MouseWheel,
    /// The down arrow key.
    DownArrow,
    /// The page down key.
    PageDown,
    /// A scroll window message.
    ScrollMessage,
}

impl ScrollMethod {
    /// The name stored in the settings file.
    pub fn as_str(self) -> &'static str {
        // One stored name per method
        match self {
            Self::MouseWheel => "MouseWheel",
            Self::DownArrow => "DownArrow",
            Self::PageDown => "PageDown",
            Self::ScrollMessage => "ScrollMessage",
        }
    }
}

/// Original: `ScrollingCaptureOptions` (delays in milliseconds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollingOptions {
    /// Wait after activating the window, before the first frame.
    pub start_delay: u64,
    /// Jump to the top of the page first.
    pub auto_scroll_top: bool,
    /// Time between two scroll steps.
    pub scroll_delay: u64,
    /// How the window is scrolled.
    pub scroll_method: ScrollMethod,
    /// Notches / key presses per step.
    pub scroll_amount: u32,
    /// Detect sticky footers while stitching.
    pub auto_ignore_bottom_edge: bool,
    /// Hand the result to the image task at once.
    pub auto_upload: bool,
    /// Draw a border around the captured region.
    pub show_region: bool,
}

impl Default for ScrollingOptions {
    fn default() -> Self {
        // The original's defaults
        Self {
            start_delay: 300,
            auto_scroll_top: false,
            scroll_delay: 300,
            scroll_method: ScrollMethod::MouseWheel,
            scroll_amount: 2,
            auto_ignore_bottom_edge: true,
            auto_upload: false,
            show_region: true,
        }
    }
}

/// What the window shows as its state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollingState {
    /// Idle.
    Ready,
    /// A capture runs.
    Capturing,
    /// A stop was requested.
    Stopping,
}

/// What the status bar says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollingMessage {
    /// Idle.
    Ready,
    /// A capture runs.
    Capturing,
    /// A stop was requested.
    Stopping,
    /// The region selection was cancelled.
    Cancelled,
    /// Every frame matched.
    Successful,
    /// A best guess was used or a helper failed after some frames.
    Partial,
    /// Nothing was stitched.
    Failed,
}

/// Something the window reacts to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScrollingEvent {
    /// The state changed.
    State(ScrollingState),
    /// The status text changed.
    Message(ScrollingMessage),
    /// The stitched picture grew.
    Progress {
        /// Frames stitched so far.
        frames: usize,
        /// Width of the result.
        width: u32,
        /// Height of the result.
        height: u32,
    },
}

/// The region and the window under it.
#[derive(Clone, Debug)]
pub struct ScrollingTarget<W> {
    /// The region to capture, physical pixels.
    pub rect: FrameBounds,
    /// The window under the region; capturing needs one.
    pub window: Option<W>,
}

/// A failure inside a host helper (activation, scrolling, grabbing, copying).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostError {
    reason: String,
}

impl HostError {
    /// An error with a reason for the log (never user content).
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "scrolling capture host: {}", self.reason)
    }
}

impl std::error::Error for HostError {}

/// What the capture needs from the OS (original: `InputSynthesizer`, the region overlay and the timer).
pub trait ScrollingHost {
    /// The OS handle of the window that is scrolled.
    type Window;

    /// The region overlay: a rectangle and the window under it; `None` when cancelled.
    fn pick_target(&mut self) -> Result<Option<ScrollingTarget<Self::Window>>, HostError>;
    /// The region as pixels, without the cursor.
    fn grab(&mut self, rect: FrameBounds) -> Result<RgbaImage, HostError>;
    /// Shows (`Some`) or hides (`None`) the border around the captured region.
    fn show_border(&mut self, rect: Option<FrameBounds>);
    /// Encodes the picture for the preview.
    fn to_png(&mut self, image: &RgbaImage) -> Result<Vec<u8>, HostError>;
    /// Sends the long picture through the full after-capture pipeline.
    fn run_image_task(&mut self, image: &RgbaImage);
    /// Puts the picture on the clipboard.
    fn copy_image(&mut self, image: &RgbaImage) -> Result<(), HostError>;
    /// The "action completed" sound.
    fn action_completed(&mut self) {}
    /// Brings the window to the front so it receives the scrolling.
    fn activate(&mut self, window: &Self::Window) -> Result<(), HostError>;
    /// The Home key and the top of the scroll bar.
    fn scroll_to_top(&mut self, window: &Self::Window) -> Result<(), HostError>;
    /// One scroll step.
    fn scroll(&mut self, window: &Self::Window, method: ScrollMethod, amount: u32) -> Result<(), HostError>;
    /// Waits `ms` milliseconds.
    fn sleep(&mut self, ms: u64);
    /// A monotonic clock in milliseconds.
    fn now(&self) -> u64;
}

/// A clonable switch that asks a running capture to stop (the second press of the hotkey).
#[derive(Clone, Debug, Default)]
pub struct StopHandle {
    flag: Arc<AtomicBool>,
}

impl StopHandle {
    /// Asks the capture to end after the current step.
    pub fn request_stop(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    /// True once a stop was requested.
    pub fn is_requested(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    /// Forgets an earlier request.
    fn clear(&self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

/// Original: the scrolling capture service: options, state, the last result and the loop.
#[derive(Debug)]
pub struct ScrollingCapture {
    options: ScrollingOptions,
    state: ScrollingState,
    message: ScrollingMessage,
    result: Option<RgbaImage>,
    stop: StopHandle,
}

/// Receives the events of a capture.
type Listener<'a> = &'a mut dyn FnMut(&ScrollingEvent);

/// Maps the stitcher's status to the status text.
fn message_of(status: ScrollingCaptureStatus) -> ScrollingMessage {
    // One text per status
    match status {
        ScrollingCaptureStatus::Successful => ScrollingMessage::Successful,
        ScrollingCaptureStatus::PartiallySuccessful => ScrollingMessage::Partial,
        ScrollingCaptureStatus::Failed => ScrollingMessage::Failed,
    }
}

impl ScrollingCapture {
    /// An idle service with the given options.
    pub fn new(options: ScrollingOptions) -> Self {
        Self {
            options,
            state: ScrollingState::Ready,
            message: ScrollingMessage::Ready,
            result: None,
            stop: StopHandle::default(),
        }
    }

    /// The current options.
    pub fn options(&self) -> ScrollingOptions {
        self.options
    }

    /// Replaces the options (used by the next capture).
    pub fn set_options(&mut self, options: ScrollingOptions) {
        self.options = options;
    }

    /// The current state.
    pub fn state(&self) -> ScrollingState {
        self.state
    }

    /// The current status text.
    pub fn message(&self) -> ScrollingMessage {
        self.message
    }

    /// The stitched picture of the last capture.
    pub fn result(&self) -> Option<&RgbaImage> {
        self.result.as_ref()
    }

    /// A handle that stops a running capture from another place (the hotkey, a window button).
    pub fn stop_handle(&self) -> StopHandle {
        self.stop.clone()
    }

    fn set_state(&mut self, state: ScrollingState, on_event: Listener<'_>) {
        self.state = state;
        on_event(&ScrollingEvent::State(state));
    }

    fn say(&mut self, message: ScrollingMessage, on_event: Listener<'_>) {
        self.message = message;
        on_event(&ScrollingEvent::Message(message));
    }

    /// Original: `StartStopAsync`, the start half: runs a capture to its end and returns the final status text.
    /// The border is hidden and the state is `Ready` again on every path.
    pub fn start<H: ScrollingHost>(&mut self, host: &mut H, on_event: Listener<'_>) -> ScrollingMessage {
        // A stop request of an earlier run must not end this one
        self.stop.clear();
        self.set_state(ScrollingState::Capturing, on_event);
        self.say(ScrollingMessage::Capturing, on_event);
        let outcome = self.run(host, on_event);
        // The border goes and the window is ready for the next capture whatever happened
        host.show_border(None);
        self.stop.clear();
        self.set_state(ScrollingState::Ready, on_event);
        outcome
    }

    /// Picks the target, captures, and hands the result on.
    fn run<H: ScrollingHost>(&mut self, host: &mut H, on_event: Listener<'_>) -> ScrollingMessage {
        // The target decides how the run goes on
        let target = match host.pick_target() {
            // A usable target
            Ok(Some(target)) => target,
            // No region chosen
            Ok(None) => {
                self.say(ScrollingMessage::Cancelled, on_event);
                // Nothing was captured
                return self.message;
            }
            // The target could not even be picked: the window must not stay on "Capturing"
            Err(_) => {
                self.say(ScrollingMessage::Failed, on_event);
                // Failed before it began
                return self.message;
            }
        };
        let outcome = self.capture(host, &target, on_event);
        self.say(outcome, on_event);
        // Auto upload hands the picture to the pipeline at once; the sound plays for every picture
        if let Some(result) = self.result.as_ref() {
            if self.options.auto_upload {
                host.run_image_task(result);
            }
            host.action_completed();
        }
        outcome
    }

    /// The scrolling loop of the original's `StartCapture`, from the first frame to the end of the page.
    fn capture<H: ScrollingHost>(
        &mut self,
        host: &mut H,
        target: &ScrollingTarget<H::Window>,
        on_event: Listener<'_>,
    ) -> ScrollingMessage {
        let mut stitcher = ScrollingStitcher::new(StitchOptions {
            auto_ignore_bottom_edge: self.options.auto_ignore_bottom_edge,
        });
        // 1. The border and the window to scroll
        if self.options.show_region {
            host.show_border(Some(target.rect));
        }
        // A region without a window under it cannot be scrolled
        let Some(window) = target.window.as_ref() else {
            return ScrollingMessage::Failed;
        };
        // 2. Any helper failure ends the capture with what was stitched so far
        let crashed = self
            .scroll_pages(host, window, target.rect, &mut stitcher, on_event)
            .is_err();
        self.result = stitcher.result().cloned();
        // An error with nothing stitched is a failure; with frames it is a partial picture the user can still keep
        if crashed {
            return if self.result.is_none() {
                ScrollingMessage::Failed
            } else {
                ScrollingMessage::Partial
            };
        }
        // A stitch that never produced anything is a failure whatever the stitcher's last status says
        if self.result.is_none() {
            return ScrollingMessage::Failed;
        }
        message_of(stitcher.status())
    }

    /// Activate, wait, optionally jump to the top, then grab / compare / stitch / scroll until the end.
    fn scroll_pages<H: ScrollingHost>(
        &mut self,
        host: &mut H,
        window: &H::Window,
        rect: FrameBounds,
        stitcher: &mut ScrollingStitcher,
        on_event: Listener<'_>,
    ) -> Result<(), HostError> {
        let options = self.options;
        host.activate(window)?;
        host.sleep(options.start_delay);
        // 3. Start from the top of the page
        if options.auto_scroll_top {
            host.scroll_to_top(window)?;
            host.sleep(options.scroll_delay);
        }
        let mut frames = 0_usize;
        // 4. Capture, compare, stitch, scroll: until the page ends, the stitch fails, or the user stops
        loop {
            // A stop request ends the loop and is announced once
            if self.stop.is_requested() {
                self.set_state(ScrollingState::Stopping, on_event);
                self.say(ScrollingMessage::Stopping, on_event);
                // Stopping is a normal end, not an error
                return Ok(());
            }
            let started = host.now();
            let frame = host.grab(rect)?;
            // The same picture twice: the page cannot scroll any further
            if stitcher.is_end(&frame) {
                return Ok(());
            }
            // No overlap found: the capture ends with what it has
            if !stitcher.add(&frame) {
                return Ok(());
            }
            frames += 1;
            // Tell the window the picture grew so it can refresh the preview
            if let Some(current) = stitcher.result() {
                on_event(&ScrollingEvent::Progress {
                    frames,
                    width: current.width(),
                    height: current.height(),
                });
            }
            host.scroll(window, options.scroll_method, options.scroll_amount)?;
            // The rest of the scroll delay, counted from the start of this round
            host.sleep(
                options
                    .scroll_delay
                    .saturating_sub(host.now().saturating_sub(started)),
            );
        }
    }

    /// The window's Upload button: sends the result through the after-capture pipeline; false without a result.
    pub fn upload<H: ScrollingHost>(&self, host: &mut H) -> bool {
        // Nothing to upload before a result exists
        let Some(result) = self.result.as_ref() else {
            return false;
        };
        host.run_image_task(result);
        true
    }

    /// The window's Copy button: false without a result.
    pub fn copy<H: ScrollingHost>(&self, host: &mut H) -> Result<bool, HostError> {
        // Nothing to copy before a result exists
        let Some(result) = self.result.as_ref() else {
            return Ok(false);
        };
        host.copy_image(result)?;
        Ok(true)
    }

    /// The result as PNG for the preview.
    pub fn preview<H: ScrollingHost>(&self, host: &mut H) -> Result<Option<Vec<u8>>, HostError> {
        // No preview before a result exists
        let Some(result) = self.result.as_ref() else {
            return Ok(None);
        };
        host.to_png(result).map(Some)
    }
}
