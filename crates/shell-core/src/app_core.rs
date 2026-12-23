//! The app's window and tray policy with no UI toolkit (plan v7 card K7-07, steps 2 to 4; V6 B3).
//!
//! Original: `MainForm` show, hide and close handling and `TrayIconService` click handling. Ported from: `$TS`
//! `apps/desktop/src/main/{index,tray}.ts`. [`AppCore`] decides; the UI half only executes. It holds what `DesktopApp::logic`
//! used to keep next to its `egui::Context`: whether the main window is wanted, hidden, or waits for the first-close hint, the
//! tray click state machine and its double-click timer, the silent start, and whether the region overlay is wanted. What it
//! decides comes out as [`UiRequest`]s (`WantWindow(Main)`, `CloseWindow(Main)`, `ShowOverlay`, `HideOverlay`) or as a step the
//! caller carries out (a job, a wait). Time comes from a [`Clock`], so a test moves it by hand.

use crate::{UiRequest, ViewportKind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use sx_contracts::jobs::JobKind;
use sx_kernel::scheduler::Clock;
use sx_menu_model::{
    CloseAction, CloseSettings, LeftClick, TrayClicks, TraySettings, plan_main_window_close,
};

/// The OS double-click interval the tray waits for a second click (the original asks the OS; 500 ms is its default).
const DOUBLE_CLICK_MS: u32 = 500;

/// How long the main window waits for the first-close hint to get its window before it hides anyway.
const HINT_WAIT: Duration = Duration::from_secs(2);

/// How soon the hint's window is looked for again.
const HINT_POLL: Duration = Duration::from_millis(50);

/// Requests other threads make of the UI thread besides quitting, and what the app tells them back: whether the main
/// window is on screen.
#[derive(Clone, Default)]
pub struct ShowIntent {
    requested: Arc<AtomicBool>,
    // A second launch without arguments asks for the tray icon to be put back (`$TS` `planSecondLaunch` `refreshTray`)
    tray_refresh: Arc<AtomicBool>,
    // Kept current by the core on every show and hide; the single-instance receiver (another thread) reads it
    visible: Arc<AtomicBool>,
}

impl ShowIntent {
    /// Asks for the main window to be shown and focused.
    pub fn request(&self) {
        self.requested.store(true, Ordering::SeqCst);
    }

    /// Takes the request (true once per request).
    pub fn take(&self) -> bool {
        self.requested.swap(false, Ordering::SeqCst)
    }

    /// Asks for the tray icon to be put back.
    pub fn request_tray_refresh(&self) {
        self.tray_refresh.store(true, Ordering::SeqCst);
    }

    /// Takes the tray refresh request (true once per request).
    pub fn take_tray_refresh(&self) -> bool {
        self.tray_refresh.swap(false, Ordering::SeqCst)
    }

    /// Records whether the main window is on screen.
    fn note_visible(&self, visible: bool) {
        self.visible.store(visible, Ordering::SeqCst);
    }

    /// Whether the main window is on screen.
    pub fn is_visible(&self) -> bool {
        self.visible.load(Ordering::SeqCst)
    }
}

/// The click the OS reported on the tray icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayClick {
    /// A left click (a first or a second one).
    Left,
    /// The OS's double click, reported after its two left clicks.
    Double,
    /// The middle button.
    Middle,
}

/// What a tray click leaves for the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClickStep {
    /// Nothing more (the click was used up, or was the main window's own and became a request).
    Nothing,
    /// Run this job (never `None` or `OpenMainWindow`).
    Job(JobKind),
    /// Look again after this long: a second click may still come.
    Wait(Duration),
}

/// What the close button of the main window leaves for the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloseStep {
    /// The close goes on (the app quits, or there is no tray to hide to).
    Pass,
    /// The close is cancelled: a first close is still waiting for its hint.
    Cancel,
    /// The window hides now (a `CloseWindow(Main)` was queued).
    Hidden,
    /// Cancel the close and show the one-time hint; the window hides when the hint's window is open.
    Hint {
        /// `FirstTimeMinimizeToTray` has to be set to false, so the hint is given once.
        clear_first_time_flag: bool,
    },
}

/// What the wait for the hint's window leaves for the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HintStep {
    /// No first close is waiting.
    None,
    /// Look again after this long.
    Again(Duration),
    /// The window hides now (a `CloseWindow(Main)` was queued).
    Hide,
}

/// What a frame of a silent start leaves for the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SilentStep {
    /// Not a silent start, or the window was hidden already.
    Done,
    /// The first frame has not run yet: ask for the next one.
    Again,
    /// Hide the window now.
    Hide,
}

/// The app's window and tray policy, with no UI toolkit.
pub struct AppCore {
    show: ShowIntent,
    clock: Arc<dyn Clock>,
    clicks: TrayClicks,
    // When the first click of a possible double click came
    click_started: Option<Duration>,
    // When the first close asked for the hint: the main window hides once the hint's window is open
    hide_after_hint: Option<Duration>,
    // `-silent`: the window hides after the second frame
    silent_pending: bool,
    // Whether the UI was last asked to show the overlay windows
    overlay_up: bool,
    // The requests decided and not yet taken, in the order they were decided
    requests: Vec<UiRequest>,
}

impl AppCore {
    /// The core of an app whose main window starts hidden (a silent start with a tray) or on screen.
    pub fn new(show: ShowIntent, clock: Arc<dyn Clock>, hidden_at_start: bool) -> Self {
        // The receiver of a second launch reads this before the first frame
        show.note_visible(!hidden_at_start);
        Self {
            show,
            clock,
            clicks: TrayClicks::default(),
            click_started: None,
            hide_after_hint: None,
            silent_pending: hidden_at_start,
            overlay_up: false,
            requests: Vec::new(),
        }
    }

    /// The handle other threads ask for the main window with, and read whether it is on screen from.
    pub fn show_intent(&self) -> &ShowIntent {
        &self.show
    }

    /// Takes the show request, if one is waiting, and queues the window request for it.
    pub fn poll_show(&mut self) {
        // A second launch, a tray click or "Show ShareX": the window is on screen from the moment it is asked for
        if self.show.take() {
            self.show.note_visible(true);
            self.requests.push(UiRequest::WantWindow(ViewportKind::Main));
        }
    }

    /// Every request for the UI now, in the order they were decided: the main window first when it was asked for, then the
    /// hides, then the overlay when `overlay_wanted` differs from what the UI was last asked.
    pub fn take_requests(&mut self, overlay_wanted: bool) -> Vec<UiRequest> {
        self.poll_show();
        // One request per change of the overlay, none while it stays as it is: the UI knows the state it was last told
        if overlay_wanted != self.overlay_up {
            self.overlay_up = overlay_wanted;
            // Wanted now means it was not before: show it; otherwise it was shown: let it go
            let request = match overlay_wanted {
                true => UiRequest::ShowOverlay,
                false => UiRequest::HideOverlay,
            };
            self.requests.push(request);
        }
        std::mem::take(&mut self.requests)
    }

    /// A job named by a click: showing the main window is the window's own business, `None` does nothing.
    fn job(&self, job: JobKind) -> ClickStep {
        // `None` does nothing
        if matches!(job, JobKind::None) {
            return ClickStep::Nothing;
        }
        // Showing the main window is a request for the window, not a job
        if matches!(job, JobKind::OpenMainWindow) {
            self.show.request();
            return ClickStep::Nothing;
        }
        ClickStep::Job(job)
    }

    /// A click on the tray icon. Left clicks wait out the double-click interval when a double-click action is set.
    pub fn click(&mut self, click: TrayClick, settings: &TraySettings) -> ClickStep {
        // One arm per click the sink queues
        match click {
            TrayClick::Left => match self.clicks.left(settings, DOUBLE_CLICK_MS) {
                // No double-click action, or the second click: act at once
                LeftClick::Run(job) => self.job(job),
                // The single click waits for a possible second click
                LeftClick::Wait { ms } => {
                    self.click_started = Some(self.clock.now());
                    ClickStep::Wait(Duration::from_millis(u64::from(ms)))
                }
            },
            TrayClick::Double => {
                // The OS reports the double click after two clicks; the second one already ran the double action
                self.click_started = None;
                let _ = self.clicks.timer_elapsed();
                self.job(settings.left_double_click)
            }
            TrayClick::Middle => self.job(self.clicks.middle(settings)),
        }
    }

    /// The single click's job once the double-click wait has passed without a second click; what is left of the wait before.
    pub fn click_wait(&mut self) -> ClickStep {
        // No waiting click, nothing to finish
        let Some(started) = self.click_started else {
            return ClickStep::Nothing;
        };
        let wait = Duration::from_millis(u64::from(DOUBLE_CLICK_MS));
        let elapsed = self.clock.now().saturating_sub(started);
        // Still inside the interval: look again when it ends
        if elapsed < wait {
            return ClickStep::Wait(wait.saturating_sub(elapsed));
        }
        self.click_started = None;
        // The single action runs unless a second click used it up
        match self.clicks.timer_elapsed() {
            Some(job) => self.job(job),
            None => ClickStep::Nothing,
        }
    }

    /// Hides the main window: it is off screen from now, and the UI is asked to hide it.
    fn hide_main(&mut self) {
        self.show.note_visible(false);
        self.requests.push(UiRequest::CloseWindow(ViewportKind::Main));
    }

    /// The close button of the main window: with a tray icon the window hides to it, the first time with a hint and the flag
    /// that remembers it was given; with no tray icon, or while the app quits, the close goes on (flow 19 section 2).
    pub fn close_requested(&mut self, settings: &CloseSettings) -> CloseStep {
        // A first close is still waiting for its hint to open: the window stays until then
        if self.hide_after_hint.is_some() {
            return CloseStep::Cancel;
        }
        let plan = plan_main_window_close(settings);
        // Only a hide is decided here; any other plan lets the close through
        if plan.action != CloseAction::Hide {
            return CloseStep::Pass;
        }
        // Without the hint the window hides at once
        if !plan.show_tray_hint {
            self.hide_main();
            return CloseStep::Hidden;
        }
        // The one-time hint: the main window hides when its window is on screen
        self.hide_after_hint = Some(self.clock.now());
        CloseStep::Hint {
            clear_first_time_flag: plan.clear_first_time_flag,
        }
    }

    /// Hides the main window once the first-close hint has its window, or after two seconds when it never gets one.
    pub fn hint_wait(&mut self, hint_window_open: bool) -> HintStep {
        // No first close is waiting
        let Some(started) = self.hide_after_hint else {
            return HintStep::None;
        };
        // The hint is on screen, or it is not coming: the window hides now
        if hint_window_open || self.clock.now().saturating_sub(started) >= HINT_WAIT {
            self.hide_after_hint = None;
            self.hide_main();
            // The hide is queued: nothing to wait for
            return HintStep::Hide;
        }
        // Look again soon; the toast window opens within a frame or two
        HintStep::Again(HINT_POLL)
    }

    /// A frame of a silent start: eframe shows the window after its first painted frame, so it hides on the next one.
    /// `frames` is how many frames have run. The caller hides the window itself, because its log line is its own.
    pub fn silent_start(&mut self, frames: u64) -> SilentStep {
        // Not a silent start, or already hidden
        if !self.silent_pending {
            return SilentStep::Done;
        }
        // The first frame has not run yet
        if frames < 2 {
            return SilentStep::Again;
        }
        self.silent_pending = false;
        self.show.note_visible(false);
        SilentStep::Hide
    }
}
