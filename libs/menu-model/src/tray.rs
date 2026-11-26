//! Tray behaviour: click actions with the double-click timer, and the progress ring updates.
//!
//! Original: `TrayIconService`. Ported from: `$TS features/app-menu/tray.ts`. Sans-IO: the host owns the timer and
//! calls [`TrayClicks::timer_elapsed`] when it fires.

use sx_contracts::jobs::JobKind;

/// The jobs bound to the tray icon clicks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraySettings {
    /// `TrayLeftClickAction`.
    pub left_click: JobKind,
    /// `TrayLeftDoubleClickAction` (`None` disables the wait).
    pub left_double_click: JobKind,
    /// `TrayMiddleClickAction`.
    pub middle_click: JobKind,
}

/// What the host does after a left click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftClick {
    /// Run this job now.
    Run(JobKind),
    /// Start a timer of `ms`; call [`TrayClicks::timer_elapsed`] when it ends.
    Wait {
        /// The OS double-click interval.
        ms: u32,
    },
}

/// The left-click state machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrayClicks {
    /// The single-click job waiting for a possible second click.
    pending: Option<JobKind>,
}

impl TrayClicks {
    /// A left click. With a double-click action set the single click waits for the interval: a second click inside it
    /// runs the double action instead, otherwise the single action runs when the timer ends.
    pub fn left(&mut self, settings: &TraySettings, double_click_ms: u32) -> LeftClick {
        // 1. No double-click action: act at once
        if settings.left_double_click == JobKind::None {
            return LeftClick::Run(settings.left_click);
        }
        // 2. A pending first click means this is the second one: double-click (the host cancels its timer)
        if self.pending.take().is_some() {
            return LeftClick::Run(settings.left_double_click);
        }
        // 3. First click: wait for a possible second one
        self.pending = Some(settings.left_click);
        LeftClick::Wait { ms: double_click_ms }
    }

    /// The double-click timer ended: the single action runs, unless a second click already used it up.
    pub fn timer_elapsed(&mut self) -> Option<JobKind> {
        self.pending.take()
    }

    /// The middle click runs its action.
    pub fn middle(&self, settings: &TraySettings) -> JobKind {
        settings.middle_click
    }
}

/// The average progress of the running tasks, rounded; `None` when none has a known progress.
pub fn average_progress(progresses: &[Option<f64>]) -> Option<u32> {
    let known: Vec<f64> = progresses.iter().flatten().copied().collect();
    // Nothing running, or all unknown
    if known.is_empty() {
        return None;
    }
    let mean = known.iter().sum::<f64>() / known.len() as f64;
    // Progress is a percentage, so the rounded mean fits a u32
    Some(mean.round().clamp(0.0, f64::from(u32::MAX)) as u32)
}

/// The tray icon is redrawn only when the percentage changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProgressTracker {
    last: Option<u32>,
}

impl ProgressTracker {
    /// Record a value; true when it differs from the previous one.
    pub fn update(&mut self, value: Option<u32>) -> bool {
        let changed = value != self.last;
        self.last = value;
        changed
    }
}

/// Colour of the progress ring (`#1074C1`).
pub const TRAY_PROGRESS_COLOR: &str = "#1074C1";
