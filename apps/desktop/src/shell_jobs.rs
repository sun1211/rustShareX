//! The app-shell jobs no feature owns: `OpenMainWindow`, `ToggleTrayMenu` and `ExitShareX` (R-21), and the "task queue
//! went idle" latch `-AutoClose` waits on (R-05).
//!
//! The jobs feature raises a `ShellJob` event for each app-shell job. History, tasks and the actions toolbar handle
//! theirs; these three act on the window, the tray and the process, which only this app owns. A feature subscribed to the
//! event queues the job, and the app's frame takes it from the queue (like the tray's chosen rows).
//!
//! Original: `ApplicationLifecycle.ForceClose` (`ExitShareX`), `MainWindow.ShowActivate` (`OpenMainWindow`), the tray icon's
//! context menu (`ToggleTrayMenu`). Ported from: `$TS apps/desktop/src/main/index.ts` (the `ExitShareX` job calls
//! `lifecycle.requestExit`) and `packages/core/src/services/app-service.ts` `requestExit`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use sx_contracts::events::app::ShellJob;
use sx_contracts::jobs::JobKind;
use sx_feature_recording::hub::RecorderHub;
use sx_feature_tasks::QueueIdle;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_recording_model::state_machine::is_recording_active;
use sx_shell::QuitIntent;

/// A shell job the app runs itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppJob {
    /// `OpenMainWindow`: show and focus the main window.
    OpenMainWindow,
    /// `ToggleTrayMenu`: pop the tray menu up at the cursor.
    ToggleTrayMenu,
    /// `ExitShareX`: quit, or ask first while a recording runs.
    Exit,
}

impl AppJob {
    /// The app job of a shell job; `None` for those other features handle (history, the toolbar, the screenshots folder).
    pub fn of(job: JobKind) -> Option<Self> {
        // The three jobs the app owns, by name
        [
            (JobKind::OpenMainWindow, Self::OpenMainWindow),
            (JobKind::ToggleTrayMenu, Self::ToggleTrayMenu),
            (JobKind::ExitShareX, Self::Exit),
        ]
        .into_iter()
        .find(|(kind, _)| *kind == job)
        .map(|(_, app_job)| app_job)
    }
}

/// The shell jobs the app has not run yet, and whether the task queue drained since the app last looked. The kernel's
/// event handlers write, the UI thread reads.
#[derive(Clone, Default)]
pub struct ShellJobs {
    // The jobs waiting for the next frame
    queue: Arc<Mutex<Vec<AppJob>>>,
    // Set when the tasks feature announced an empty queue; read (and cleared) by `-AutoClose`
    idle: Arc<AtomicBool>,
}

impl ShellJobs {
    /// Queues one job.
    pub fn push(&self, job: AppJob) {
        // A poisoned queue only means another thread panicked; the jobs inside are still plain values
        if let Ok(mut jobs) = self.queue.lock() {
            jobs.push(job);
        }
    }

    /// Takes every queued job, oldest first.
    pub fn take(&self) -> Vec<AppJob> {
        self.queue
            .lock()
            .map(|mut jobs| std::mem::take(&mut *jobs))
            .unwrap_or_default()
    }

    /// Remembers that the task queue drained. A latch, not a comparison between frames: a task that starts and ends inside one
    /// frame still leaves it set (R-05).
    pub fn note_queue_idle(&self) {
        self.idle.store(true, Ordering::SeqCst);
    }

    /// Whether the queue drained since the last call; the answer is cleared by asking.
    pub fn take_queue_idle(&self) -> bool {
        self.idle.swap(false, Ordering::SeqCst)
    }
}

/// The feature that hands the three jobs and the queue-idle signal to the app.
pub struct ShellJobsFeature(ShellJobs);

impl ShellJobsFeature {
    /// A feature that queues into `queue`.
    pub fn new(queue: ShellJobs) -> Self {
        Self(queue)
    }
}

impl Feature for ShellJobsFeature {
    fn id(&self) -> &'static str {
        "shell-jobs"
    }

    fn kind(&self) -> FeatureKind {
        // Installed after the catalog, so it is a domain feature (the core ones must come first)
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        let queue = self.0.clone();
        // Only the jobs the app owns are queued; the event also carries the ones other features handle
        ins.subscribe::<ShellJob>(move |event, _view, _reactions| {
            // The other shell jobs belong to other features
            if let Some(job) = AppJob::of(event.job) {
                queue.push(job);
            }
        });
        // The tasks feature announces each drained queue once; `-AutoClose` reads the latch on the next frame
        let idle = self.0.clone();
        ins.subscribe::<QueueIdle>(move |_event, _view, _reactions| idle.note_queue_idle());
        Ok(())
    }
}

/// What an exit request does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitStep {
    /// Nothing records and no task is open: the app quits.
    Quit,
    /// A task still runs or waits for the user: the app asks before it ends it (architect section 9.12).
    AskAboutTasks,
    /// A recording runs: the abort question is asked, and the app stays open whatever the answer (flow 01 §6).
    AskAboutRecording,
}

/// Decides what an exit request does from the recorder's state and the task queue.
pub fn exit_step(recording: bool, tasks_open: bool) -> ExitStep {
    // A running recording blocks the exit, it is not lost silently (convention §11.4)
    if recording {
        ExitStep::AskAboutRecording
    // Ending an open task cuts its upload, or drops a capture that is only in memory
    } else if tasks_open {
        ExitStep::AskAboutTasks
    } else {
        ExitStep::Quit
    }
}

/// The tray's Exit and the `ExitShareX` job: quits, or asks first while a recording runs (`AppLifecycle.requestExit`) or a task
/// is open.
///
/// Yes to the recording question aborts it and the app does **not** quit in this call; the user exits again once it has ended.
/// The question about tasks is a box of the app's shell, so the caller shows it when this returns [`ExitStep::AskAboutTasks`].
pub fn request_exit(recorder: Option<&RecorderHub>, tasks_open: bool, quit: &QuitIntent) -> ExitStep {
    let running = recorder
        .and_then(RecorderHub::recorder)
        .filter(|recorder| is_recording_active(recorder.state()));
    let step = exit_step(running.is_some(), tasks_open);
    // One arm per step
    match (step, running) {
        (ExitStep::AskAboutRecording, Some(recorder)) => {
            // The question waits for the recorder bar's answer, which this (UI) thread gives: ask on another thread
            std::thread::spawn(move || {
                let _ = recorder.request_exit();
            });
        }
        // The caller asks; nothing quits before the answer
        (ExitStep::AskAboutTasks, _) => {}
        // Nothing records (or the recording ended meanwhile): leave
        _ => quit.request(),
    }
    step
}
