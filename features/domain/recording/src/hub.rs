//! The recorder hub: the [`RecorderHost`] of the app. It carries what the recorder windows show (state, countdown,
//! second-pass progress, the region) and the questions the recorder thread asks the user.
//!
//! Original: `ScreenRecordForm` / `ScreenRecordManager` (the form is the host of the recorder there). Ported from: the
//! `$TS` recording window store. Drawing code reads the hub and answers its questions; the recorder thread blocks on
//! the answer, so the hub is the only place the two threads meet.

pub use crate::recorder::PickedSource;
use crate::recorder::{Note, Recorder, RecorderHost};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};
use sx_geometry::{Physical, Rect};
use sx_recording_model::mac_screen::RecordingDisplay;
use sx_recording_model::state_machine::RecorderState;
pub use sx_studio_model::SourceName;

/// How long an unanswered question waits before it counts as "no" (nobody is looking at the bar).
const QUESTION_TIMEOUT: Duration = Duration::from_secs(120);

/// The screen-side services the hub needs; the app implements them over the overlay and the platform.
pub trait ScreenServices: Send + Sync {
    /// The region the user picks; `None` = cancelled.
    fn pick_region(&self) -> Option<Rect<Physical>>;
    /// The window, display or area a Studio recording records; `None` = cancelled.
    fn pick_source(&self) -> Option<PickedSource> {
        self.pick_region().map(PickedSource::area)
    }
    /// A source picked earlier as it is now; `None` when it is gone.
    fn current_source(&self, picked: &PickedSource) -> Option<PickedSource> {
        Some(picked.clone())
    }
    /// The active window's rectangle.
    fn active_window_rect(&self, client_area: bool) -> Option<Rect<Physical>>;
    /// The union of the screens.
    fn virtual_screen(&self) -> Rect<Physical>;
    /// Every display.
    fn displays(&self) -> Vec<RecordingDisplay> {
        Vec::new()
    }
    /// Hands a finished file to the file task.
    fn run_file_job(&self, path: &str);
}

/// What the windows read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HubSnapshot {
    /// The recorder's state.
    pub state: RecorderState,
    /// Seconds left of the start delay.
    pub countdown: Option<u32>,
    /// The second pass, 0..=100.
    pub percent: Option<f64>,
    /// The region being recorded.
    pub region: Option<Rect<Physical>>,
    /// An abort question waits for an answer.
    pub asking_abort: bool,
}

/// Wakes the UI when the recorder changes something it shows.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

struct Inner {
    state: RecorderState,
    countdown: Option<u32>,
    percent: Option<f64>,
    /// `Some(None)` = asked, not answered yet.
    abort: Option<Option<bool>>,
    custom_region: Option<Rect<Physical>>,
}

/// The shared hub.
pub struct RecorderHub {
    inner: Mutex<Inner>,
    answered: Condvar,
    services: Arc<dyn ScreenServices>,
    recorder: Mutex<Weak<Recorder>>,
    me: Weak<RecorderHub>,
    waker: Mutex<Option<Waker>>,
}

impl RecorderHub {
    /// A hub over the screen services.
    pub fn new(services: Arc<dyn ScreenServices>) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            waker: Mutex::new(None),
            inner: Mutex::new(Inner {
                state: RecorderState::Idle,
                countdown: None,
                percent: None,
                abort: None,
                custom_region: None,
            }),
            answered: Condvar::new(),
            services,
            recorder: Mutex::new(Weak::new()),
        })
    }

    /// The screen services (other features share the region pick).
    pub fn services(&self) -> &Arc<dyn ScreenServices> {
        &self.services
    }

    /// Locks the state; a poisoned lock still holds a usable state.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Sets what wakes the UI after a note.
    pub fn set_waker(&self, waker: Waker) {
        *self.waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker);
    }

    /// Stores one note of the recorder, then wakes the UI.
    fn note(&self, note: Note) {
        self.store(note);
        // Cloned out so the waker runs without the lock
        let waker = self.waker.lock().unwrap_or_else(|e| e.into_inner()).clone();
        // Branch taken only when `Some(wake) = waker`
        if let Some(wake) = waker {
            wake();
        }
    }

    fn store(&self, note: Note) {
        let mut inner = self.lock();
        // One arm per case of `note`
        match note {
            Note::State(state) => {
                inner.state = state;
                // A recording that ends leaves no countdown or progress behind
                if state == RecorderState::Idle {
                    inner.countdown = None;
                    inner.percent = None;
                }
            }
            Note::Countdown(seconds) => inner.countdown = Some(seconds),
            Note::Encoding(percent) => inner.percent = Some(percent),
            // The kernel shows it as a toast
            Note::LeftOut(_) => {}
        }
    }

    /// The recorder to act on, while one is attached.
    pub fn recorder(&self) -> Option<Arc<Recorder>> {
        self.recorder.lock().unwrap_or_else(|e| e.into_inner()).upgrade()
    }

    /// What the windows draw now.
    pub fn snapshot(&self) -> HubSnapshot {
        let region = self.recorder().and_then(|r| r.last_region());
        let inner = self.lock();
        HubSnapshot {
            state: inner.state,
            countdown: inner.countdown,
            percent: inner.percent,
            region,
            asking_abort: matches!(inner.abort, Some(None)),
        }
    }

    /// The user answers the abort question the recorder thread waits on.
    pub fn answer_abort(&self, yes: bool) {
        let mut inner = self.lock();
        // Only a question that waits takes an answer
        if matches!(inner.abort, Some(None)) {
            inner.abort = Some(Some(yes));
            self.answered.notify_all();
        }
    }

    /// Sets the custom region of the task settings.
    pub fn set_custom_region(&self, rect: Option<Rect<Physical>>) {
        self.lock().custom_region = rect;
    }
}

impl RecorderHost for RecorderHub {
    fn attach(&self, recorder: &Arc<Recorder>) {
        *self.recorder.lock().unwrap_or_else(|e| e.into_inner()) = Arc::downgrade(recorder);
        let hub = self.me.clone();
        // The listener runs under the recorder's lock: it only stores values
        recorder.subscribe(Arc::new(move |note| {
            // Branch taken only when `Some(hub) = hub.upgrade()`
            if let Some(hub) = hub.upgrade() {
                hub.note(note);
            }
        }));
    }

    fn pick_region(&self) -> Option<Rect<Physical>> {
        self.services.pick_region()
    }

    fn pick_source(&self) -> Option<PickedSource> {
        self.services.pick_source()
    }

    fn current_source(&self, picked: &PickedSource) -> Option<PickedSource> {
        self.services.current_source(picked)
    }

    fn active_window_rect(&self, client_area: bool) -> Option<Rect<Physical>> {
        self.services.active_window_rect(client_area)
    }

    fn custom_region(&self) -> Option<Rect<Physical>> {
        self.lock().custom_region
    }

    fn virtual_screen(&self) -> Rect<Physical> {
        self.services.virtual_screen()
    }

    fn confirm_abort(&self) -> bool {
        let deadline = Instant::now() + QUESTION_TIMEOUT;
        let mut inner = self.lock();
        inner.abort = Some(None);
        // Wait for the bar's answer; the timeout keeps an unattended recorder from hanging
        loop {
            // Branch taken only when `Some(Some(answer)) = inner.abort`
            if let Some(Some(answer)) = inner.abort {
                inner.abort = None;
                // Nothing more to do on this path
                return answer;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            // Branch taken only when `left.is_zero()`
            if left.is_zero() {
                inner.abort = None;
                // Nothing more to do on this path
                return false;
            }
            inner = self
                .answered
                .wait_timeout(inner, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }

    fn review_after_capture(&self, file_name: &str) -> Option<String> {
        // The after-capture window belongs to the tasks feature: it opens from the file task that `recording.done`
        // starts for this run (R-09), so the file keeps its name here
        Some(file_name.to_owned())
    }

    fn run_file_job(&self, path: &str) {
        self.services.run_file_job(path);
    }

    fn displays(&self) -> Vec<RecordingDisplay> {
        self.services.displays()
    }
}
