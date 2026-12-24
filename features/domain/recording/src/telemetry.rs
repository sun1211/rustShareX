//! The cursor telemetry of a Studio recording: a sample every 33 ms, every button press at once, written to
//! `<video>.cursor.json`.
//!
//! Original: none (deviation X19, plan v8 K-02). Spec: `Recordly-analysis.md` §5.2. The samples go to
//! `<video>.cursor.json.part`, one per line, about once a second, so a crash loses at most that second;
//! [`TelemetryRecorder::finish`] writes the final file and removes the part.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use sx_cursor_telemetry::{
    CursorShape, Interaction, PauseClock, SAMPLE_INTERVAL_MS, Sample, SampleLog, map_button, normalize,
    telemetry_path, to_json, to_lines,
};
use sx_geometry::{Physical, Point, Rect};
use sx_kernel::scheduler::Clock;
use sx_platform::capture::CursorSource;
use sx_platform::error::PlatformResult;
use sx_platform::fs::FileSystem;
use sx_platform::input::{GlobalHotkeys, InputHooks, MouseEvent};
use sx_platform::windows::WindowInspector;

/// Recording time between two writes of the part file.
const FLUSH_INTERVAL_MS: f64 = 1000.0;

/// What the recording shows; positions are relative to it.
#[derive(Clone, Debug, PartialEq)]
pub enum CaptureArea {
    /// A fixed part of the virtual screen.
    Rect(Rect<Physical>),
    /// The window with this id, wherever it moves; the rectangle is where it is now.
    Window(String, Rect<Physical>),
}

/// The OS services the telemetry reads.
#[derive(Clone)]
pub struct TelemetryDeps {
    /// Button presses.
    pub hooks: Arc<dyn InputHooks>,
    /// The mark-zoom key.
    pub hotkeys: Arc<dyn GlobalHotkeys>,
    /// The pointer's position.
    pub cursor: Arc<dyn CursorSource>,
    /// The bounds of a recorded window.
    pub windows: Arc<dyn WindowInspector>,
    /// Where the files go.
    pub fs: Arc<dyn FileSystem>,
    /// The time base, shared with the recording.
    pub clock: Arc<dyn Clock>,
}

/// What changes while the recording runs.
struct State {
    clock: PauseClock,
    log: SampleLog,
    /// Where the captured area is now.
    bounds: Rect<Physical>,
    /// The last position inside the area, for a sample without a pointer.
    last: (f64, f64),
    visible: bool,
    /// The last shape written.
    shape: Option<CursorShape>,
    /// When the last zoom mark was accepted, on the caller's clock.
    marked_at_ms: Option<f64>,
    /// Samples already in the part file.
    flushed: usize,
    flushed_at_ms: f64,
    ended: bool,
}

/// Records the telemetry of one video.
pub struct TelemetryRecorder {
    deps: TelemetryDeps,
    window: Option<String>,
    path: PathBuf,
    part: PathBuf,
    state: Mutex<State>,
    wake: Condvar,
    worker: Mutex<Option<JoinHandle<()>>>,
    hears_buttons: bool,
}

/// Id of the mark-zoom key: the command a press runs.
pub const MARK_ZOOM_ID: &str = "recording.mark_zoom";
/// The mark-zoom key: Cmd on macOS, Ctrl elsewhere.
const MARK_ZOOM_KEY: &str = "CmdOrCtrl+Alt+Z";
/// Marks closer than this to the last accepted one are ignored.
const MARK_ZOOM_PAUSE_MS: f64 = 500.0;

/// Milliseconds of the caller's clock.
fn now_ms(clock: &dyn Clock) -> f64 {
    clock.now().as_secs_f64() * 1000.0
}

/// A screen position as a share of the captured area, 0..1.
fn inside(bounds: Rect<Physical>, at: Point<Physical>) -> (f64, f64) {
    // An area without a size has no position to be relative to; the maximum of 1 px keeps the division defined
    (
        ((at.x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0),
        ((at.y - bounds.y) / bounds.height.max(1.0)).clamp(0.0, 1.0),
    )
}

impl TelemetryRecorder {
    /// Starts the telemetry of `video` with its sampling thread; the recording time is zero now.
    pub fn start(deps: TelemetryDeps, area: CaptureArea, video: &str) -> Arc<Self> {
        let recorder = Self::without_worker(deps, area, video);
        let worker = Arc::clone(&recorder);
        // A system without a free thread still records the presses, which come from the hook
        *recorder.worker.lock().unwrap_or_else(PoisonError::into_inner) = std::thread::Builder::new()
            .name("cursor-telemetry".into())
            .spawn(move || worker.run())
            .ok();
        recorder
    }

    /// Like [`Self::start`], but the caller asks for every position sample with [`Self::tick`].
    pub fn without_worker(deps: TelemetryDeps, area: CaptureArea, video: &str) -> Arc<Self> {
        let path = PathBuf::from(telemetry_path(video));
        let part = PathBuf::from(format!("{}.part", path.to_string_lossy()));
        // The part of an older video with this name does not belong to this one; without one there is nothing to do
        let _ = deps.fs.delete(&part);
        // Someone else may own the key: the recording goes on without it
        if deps.hotkeys.register(MARK_ZOOM_ID, MARK_ZOOM_KEY).is_err() {
            tracing::warn!("the mark-zoom key is not available");
        }
        // Only a window is looked up again while it is recorded
        let (window, bounds) = match area {
            CaptureArea::Rect(rect) => (None, rect),
            CaptureArea::Window(id, rect) => (Some(id), rect),
        };
        Arc::new_cyclic(|this: &Weak<Self>| {
            let sink = this.clone();
            // Without the permission for the hook the positions are still recorded
            let hears_buttons = deps
                .hooks
                .start(Box::new(move |event| {
                    // The hook may fire once more while the recorder goes away
                    if let Some(recorder) = sink.upgrade() {
                        recorder.on_mouse(event);
                    }
                }))
                .is_ok();
            Self {
                window,
                path,
                part,
                state: Mutex::new(State {
                    clock: PauseClock::start(now_ms(&*deps.clock)),
                    log: SampleLog::default(),
                    bounds,
                    last: (0.5, 0.5),
                    visible: true,
                    shape: None,
                    marked_at_ms: None,
                    flushed: 0,
                    flushed_at_ms: 0.0,
                    ended: false,
                }),
                wake: Condvar::new(),
                worker: Mutex::new(None),
                hears_buttons,
                deps,
            }
        })
    }

    /// False when the system refused the mouse hook, so no clicks are recorded.
    pub fn hears_buttons(&self) -> bool {
        self.hears_buttons
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // A panic elsewhere must not lose the samples
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The sampling thread: one tick per interval, asleep during a pause.
    fn run(&self) {
        let interval = Duration::from_millis(SAMPLE_INTERVAL_MS);
        let mut next = Instant::now();
        // Until the recording ends
        loop {
            self.tick();
            next += interval;
            let mut state = self.lock();
            // Wait for the next tick, or for the end of a pause however long it is
            loop {
                // Finished: the thread goes away
                if state.ended {
                    return;
                }
                let now = Instant::now();
                // A pause has no ticks, so there is nothing to wake up for
                if state.clock.is_paused() {
                    state = self.wake.wait(state).unwrap_or_else(PoisonError::into_inner);
                    // The first tick after the pause comes at once
                    next = Instant::now();
                    continue;
                }
                // Time for the next sample; after a hang the missed ones are skipped instead of caught up
                if now >= next {
                    next = next.max(now.checked_sub(interval).unwrap_or(now));
                    break;
                }
                state = self
                    .wake
                    .wait_timeout(state, next - now)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
        }
    }

    /// Takes one position sample and writes the part file when it is due. During a pause it does nothing.
    pub fn tick(&self) {
        // Nothing is asked of the OS while paused or after the end
        if !self.is_sampling() {
            return;
        }
        let bounds = self.window_bounds();
        let snapshot = self.deps.cursor.snapshot();
        let shape = self.deps.cursor.shape();
        let mut state = self.lock();
        // A window that is gone or cannot be read keeps its last place
        if let Some(bounds) = bounds {
            state.bounds = bounds;
        }
        // The recording may have been paused or ended while the OS answered
        if state.ended || state.clock.is_paused() {
            return;
        }
        let time = state.clock.now_ms(now_ms(&*self.deps.clock));
        // An error says nothing about the cursor, so it leaves no sample
        if let Ok(cursor) = snapshot {
            Self::sample_position(&mut state, time, cursor.map(|c| c.position), shape);
        }
        // The part file is written without the lock: the mouse hook must never wait for the disk
        if time - state.flushed_at_ms >= FLUSH_INTERVAL_MS {
            state.flushed_at_ms = time;
            drop(state);
            // A full disk is reported by the video itself; the next write tries these samples again
            let _ = self.flush();
        }
    }

    fn is_sampling(&self) -> bool {
        let state = self.lock();
        !state.ended && !state.clock.is_paused()
    }

    /// Where the recorded window is now; `None` for a fixed area.
    fn window_bounds(&self) -> Option<Rect<Physical>> {
        let id = self.window.as_ref()?;
        let windows = self.deps.windows.list_windows(false).ok()?;
        windows.into_iter().find(|w| &w.id == id).map(|w| w.bounds)
    }

    /// Logs the pointer at `at`; `None` = the cursor is hidden, which is logged once.
    fn sample_position(
        state: &mut State,
        time: f64,
        at: Option<Point<Physical>>,
        shape: Option<CursorShape>,
    ) {
        let was_visible = std::mem::replace(&mut state.visible, at.is_some());
        // The position of a hidden cursor is the last one seen
        if let Some(at) = at {
            state.last = inside(state.bounds, at);
        } else if !was_visible {
            // Already logged as hidden
            return;
        }
        let mut sample = Sample::new(time, state.last.0, state.last.1, Interaction::Move);
        // Only a change is written; readers keep the last state
        sample.cursor_visible = (was_visible != state.visible).then_some(state.visible);
        // An unknown shape is left out, and so is one that is already in force
        sample.cursor_shape = shape.filter(|shape| state.shape != Some(*shape));
        state.shape = sample.cursor_shape.or(state.shape);
        state.log.push(sample);
    }

    /// A press or a release becomes a sample at once; moves are covered by the ticks.
    fn on_mouse(&self, event: MouseEvent) {
        // What the event means for the file
        let (interaction, button, at) = match event {
            // The ticks record the way of the pointer
            MouseEvent::Move(_) => return,
            MouseEvent::Down(button, at) => (map_button(button), button, at),
            // Only a button whose press is recorded has a release
            MouseEvent::Up(button, at) => (map_button(button).map(|_| Interaction::MouseUp), button, at),
        };
        let mut state = self.lock();
        // An unknown button, a pause or the end: no sample
        let Some(interaction) = interaction.filter(|_| !state.ended && !state.clock.is_paused()) else {
            return;
        };
        let time = state.clock.now_ms(now_ms(&*self.deps.clock));
        state.last = inside(state.bounds, at);
        let (cx, cy) = state.last;
        state.log.push(Sample {
            mouse_button: Some(button),
            ..Sample::new(time, cx, cy, interaction)
        });
    }

    /// The mark-zoom key was pressed: the pointer's place becomes a zoom mark.
    pub fn mark_zoom(&self) {
        let now = now_ms(&*self.deps.clock);
        let mut state = self.lock();
        let too_soon = state
            .marked_at_ms
            .is_some_and(|last| now - last < MARK_ZOOM_PAUSE_MS);
        // Nothing is recorded in a pause or after the end, and a held key is one mark
        if state.ended || state.clock.is_paused() || too_soon {
            return;
        }
        state.marked_at_ms = Some(now);
        let time = state.clock.now_ms(now);
        let (cx, cy) = state.last;
        state.log.push(Sample::new(time, cx, cy, Interaction::ManualZoom));
    }

    /// Stops the recording time and the samples.
    pub fn pause(&self) {
        let now = now_ms(&*self.deps.clock);
        self.lock().clock.pause(now);
    }

    /// Goes on after a pause; the time continues where it stopped.
    pub fn resume(&self) {
        let now = now_ms(&*self.deps.clock);
        self.lock().clock.resume(now);
        self.wake.notify_all();
    }

    /// The video is at `time_ms` now and shows `area`: known exactly when a segment of the video begins.
    pub fn align(&self, time_ms: f64, area: Rect<Physical>) {
        let now = now_ms(&*self.deps.clock);
        let mut state = self.lock();
        state.clock.set(now, time_ms);
        state.bounds = area;
    }

    /// Ends the samples and removes them: the recording is thrown away.
    pub fn discard(&self) {
        self.stop();
        let _ = self.deps.fs.delete(&self.part);
    }

    /// Adds the samples that are not in the part file yet.
    fn flush(&self) -> PlatformResult<()> {
        let (lines, upto) = {
            let state = self.lock();
            let all = state.log.samples();
            (to_lines(all.get(state.flushed..).unwrap_or_default()), all.len())
        };
        // Nothing new since the last write
        if lines.is_empty() {
            return Ok(());
        }
        self.deps.fs.append(&self.part, lines.as_bytes())?;
        self.lock().flushed = upto;
        Ok(())
    }

    /// Ends the samples: the hook, the mark-zoom key and the thread stop. Stopping twice is fine.
    pub fn stop(&self) {
        self.lock().ended = true;
        self.wake.notify_all();
        let _ = self.deps.hooks.stop();
        // The key belongs to other programs again
        let _ = self.deps.hotkeys.unregister(MARK_ZOOM_ID);
        let worker = self.worker.lock().unwrap_or_else(PoisonError::into_inner).take();
        // Wait for the thread, so no write follows the end
        if let Some(worker) = worker {
            let _ = worker.join();
        }
    }

    /// Stops, writes `<video>.cursor.json` and removes the part file. A failed write keeps the part.
    pub fn finish(&self) -> PlatformResult<PathBuf> {
        self.stop();
        // The part is complete before the final file is tried, so a failure below loses nothing
        let _ = self.flush();
        let text = to_json(&normalize(self.lock().log.samples().to_vec()));
        self.deps.fs.write_atomic(&self.path, text.as_bytes(), false)?;
        let _ = self.deps.fs.delete(&self.part);
        Ok(self.path.clone())
    }

    /// The part file, for the recovery of an interrupted recording.
    pub fn part_path(&self) -> &Path {
        &self.part
    }
}
