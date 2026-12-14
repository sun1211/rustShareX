//! Editor sessions shared between the kernel side (jobs, the task bridge) and the window (F-ED-01, FS-14-01).
//!
//! Original: `ImageEditorForm` opened from a task, the tray or the main window. Ported from:
//! `$TS apps/desktop/src/editor-sessions.ts`. The hub is the only thing both sides touch; it holds no pixels longer than
//! a session lives.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_raster::RgbaImage;

/// What to open.
#[derive(Clone, Debug, Default)]
pub struct SessionRequest {
    /// The task waiting for the answer; `None` is a standalone editor.
    pub task: Option<u64>,
    /// The picture to start from; `None` shows the start screen (or the open dialog for the beautifier).
    pub image: Option<RgbaImage>,
    /// The file the picture came from.
    pub path: Option<String>,
    /// Open with the Background panel (the standalone beautifier).
    pub beautify: bool,
}

/// The session the window shows.
#[derive(Clone, Debug)]
pub struct ActiveSession {
    /// Session id.
    pub id: u64,
    /// The waiting task, if any.
    pub task: Option<u64>,
    /// The starting picture.
    pub image: Option<RgbaImage>,
    /// The file of the picture.
    pub path: Option<String>,
    /// The Background panel starts open.
    pub beautify: bool,
}

/// How a session ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionOutcome {
    /// The user finished: the picture to continue with.
    Finished(RgbaImage),
    /// Cancel, or the window closed.
    Cancelled,
}

/// The answer of a finished task session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskAnswer {
    /// The session.
    pub id: u64,
    /// The task that waits.
    pub task: u64,
    /// How it ended.
    pub outcome: SessionOutcome,
}

/// Everything behind the lock.
#[derive(Default)]
struct Inner {
    next_id: u64,
    queue: VecDeque<ActiveSession>,
    done: Vec<TaskAnswer>,
    opened: u32,
    finished: u32,
}

/// What the e2e probe reads about the window: plain values, plus the picture the pixel questions are answered from.
#[derive(Clone, Default)]
pub struct ProbeData {
    /// The window's counters, ids and geometry (no pixels).
    pub json: serde_json::Value,
    /// The picture of the document, shared with the editor core.
    pub image: Option<Arc<RgbaImage>>,
}

/// Callback that wakes the UI after a change.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// The `ImageEditorOptions` the window obeys while it runs; the host copies them from the settings.
///
/// Original: `ImageEditorOptions.ShowExitConfirmation`, `ShowInsertImageDialog`, `AutoCloseEditorOnTask` and
/// `AutoCopyImageToClipboard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorSettings {
    /// A dirty editor asks before it closes.
    pub show_exit_confirmation: bool,
    /// The Image tool asks where to put the picture.
    pub show_insert_image_dialog: bool,
    /// A task action closes the editor instead of notifying.
    pub auto_close_editor_on_task: bool,
    /// A loaded picture is copied to the clipboard.
    pub auto_copy_image_to_clipboard: bool,
    /// A crop region applies when the mouse is released; off, the crop bar asks.
    pub quick_crop: bool,
    /// A picture opens fitted to the view; off, at 100% centred (`ImageEditorOptions.ZoomToFitOnOpen`).
    pub zoom_to_fit_on_open: bool,
    /// The editor tells its notices (saved, copied, inserted…); off, it says nothing (`ImageEditorOptions.ShowNotifications`).
    pub show_notifications: bool,
}

impl Default for EditorSettings {
    fn default() -> Self {
        // The original's defaults: both dialogs on, nothing automatic
        Self {
            show_exit_confirmation: true,
            show_insert_image_dialog: true,
            auto_close_editor_on_task: false,
            auto_copy_image_to_clipboard: false,
            quick_crop: true,
            // The schema defaults: 100% on open, notices on
            zoom_to_fit_on_open: false,
            show_notifications: true,
        }
    }
}

/// Shared editor state; cheap to clone.
#[derive(Clone, Default)]
pub struct EditorHub {
    settings: Arc<Mutex<EditorSettings>>,
    inner: Arc<Mutex<Inner>>,
    waker: Arc<Mutex<Option<Waker>>>,
    probe: Arc<Mutex<Option<ProbeData>>>,
    probe_on: Arc<std::sync::atomic::AtomicBool>,
    commands: Arc<Mutex<VecDeque<serde_json::Value>>>,
    options_out: Arc<Mutex<Option<sx_editor_core::ImageEditorOptions>>>,
    options_seed: Arc<Mutex<Option<sx_editor_core::ImageEditorOptions>>>,
}

/// Locks, ignoring poison.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl EditorHub {
    /// The window announces the options the user just changed; the host saves them (the newest announcement wins).
    pub fn publish_options(&self, options: sx_editor_core::ImageEditorOptions) {
        *lock(&self.options_out) = Some(options);
    }

    /// The options announced since the last call, for the host to save.
    #[must_use]
    pub fn take_options(&self) -> Option<sx_editor_core::ImageEditorOptions> {
        lock(&self.options_out).take()
    }

    /// The options of the settings file for the window to start from (taken once).
    pub fn seed_options(&self, options: sx_editor_core::ImageEditorOptions) {
        *lock(&self.options_seed) = Some(options);
    }

    /// The seed the host offered, handed out once.
    #[must_use]
    pub fn take_seed(&self) -> Option<sx_editor_core::ImageEditorOptions> {
        lock(&self.options_seed).take()
    }

    /// The host's copy of the editor settings; the window reads them every frame.
    pub fn set_settings(&self, settings: EditorSettings) {
        *lock(&self.settings) = settings;
    }

    /// The editor settings in force.
    #[must_use]
    pub fn settings(&self) -> EditorSettings {
        *lock(&self.settings)
    }

    /// Registers the callback that repaints the window.
    pub fn set_waker(&self, waker: Waker) {
        *lock(&self.waker) = Some(waker);
    }

    /// Wakes the window.
    fn wake(&self) {
        // Cloned out of the lock so the callback never runs under it
        let waker = lock(&self.waker).clone();
        // Without a UI there is nobody to wake
        if let Some(wake) = waker {
            wake();
        }
    }

    /// Switches the e2e probe on: the window publishes its state every frame from now on (an e2e build only).
    pub fn enable_probe(&self) {
        self.probe_on.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// True once a probe reader exists, so a normal run builds no snapshots.
    #[must_use]
    pub fn probe_enabled(&self) -> bool {
        self.probe_on.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// The window publishes its state for the probe.
    pub fn publish_probe(&self, data: ProbeData) {
        *lock(&self.probe) = Some(data);
    }

    /// Queues a core command the window applies on its next frame (an e2e build only; see `editor.core`).
    pub fn push_command(&self, command: serde_json::Value) {
        lock(&self.commands).push_back(command);
        self.wake();
    }

    /// The commands queued since the last frame.
    #[must_use]
    pub fn take_commands(&self) -> Vec<serde_json::Value> {
        lock(&self.commands).drain(..).collect()
    }

    /// The window state as of its last frame; `None` while no editor window has drawn.
    #[must_use]
    pub fn probe(&self) -> Option<ProbeData> {
        lock(&self.probe).clone()
    }

    /// Queues a session; the window opens for the first one.
    pub fn open(&self, request: SessionRequest) -> u64 {
        // Set up, act, then check the result
        let id = {
            let mut s = lock(&self.inner);
            s.next_id += 1;
            s.opened += 1;
            let id = s.next_id;
            s.queue.push_back(ActiveSession {
                id,
                task: request.task,
                image: request.image,
                path: request.path,
                beautify: request.beautify,
            });
            id
        };
        self.wake();
        id
    }

    /// True while a session is waiting for or in the window.
    pub fn wants_open(&self) -> bool {
        !lock(&self.inner).queue.is_empty()
    }

    /// The session the window shows: the oldest one.
    pub fn active(&self) -> Option<ActiveSession> {
        lock(&self.inner).queue.front().cloned()
    }

    /// Ends a session. Returns false when it already ended or never existed, so a second signal is ignored.
    pub fn finish(&self, id: u64, outcome: SessionOutcome) -> bool {
        let found = {
            let mut s = lock(&self.inner);
            // Only a queued session can finish, exactly once
            let Some(position) = s.queue.iter().position(|q| q.id == id) else {
                return false;
            };
            let session = s.queue.remove(position);
            s.finished += 1;
            // A task keeps its answer for the bridge; a standalone editor has nobody to tell
            if let Some(task) = session.and_then(|q| q.task) {
                s.done.push(TaskAnswer { id, task, outcome });
            }
            true
        };
        self.wake();
        found
    }

    /// Takes the answer of one session once.
    pub fn take_result(&self, id: u64) -> Option<SessionOutcome> {
        let mut s = lock(&self.inner);
        let position = s.done.iter().position(|a| a.id == id)?;
        Some(s.done.remove(position).outcome)
    }

    /// Takes every answer, oldest first.
    pub fn drain_results(&self) -> Vec<TaskAnswer> {
        std::mem::take(&mut lock(&self.inner).done)
    }

    /// `(opened, finished)` session counts for `state.inspect`.
    pub fn counts(&self) -> (u32, u32) {
        let s = lock(&self.inner);
        (s.opened, s.finished)
    }
}
