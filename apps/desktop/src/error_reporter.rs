//! The unhandled-exception window (owner decision D9; `$TS apps/desktop/src/main/error-reporter.ts`, flow 01 §9, S-COM-04).
//!
//! `$TS` answers `process.on("uncaughtException")` with a window that shows the redacted message and details with Continue and
//! Quit; Rust has no uncaught exceptions, so the same window is raised by a **panic hook**: the hook redacts the text, writes it to
//! the log and queues a report; the UI thread's frame loop ([`ErrorReporter::pump`]) shows the window and acts on the answer.
//! One window at a time: a report that arrives while it is open is only logged. A panic on the UI thread itself still ends the
//! process (its text is logged first): the frame cannot draw a window after the thread that draws frames has unwound.

use crate::logging::Logger;
use std::panic::PanicHookInfo;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use sx_kernel::redact::redact;
use sx_platform::launcher::Launcher;
use sx_shell::Shell;
use sx_shell::prompts::{ErrorAction, ErrorWindowRequest, PromptAnswer, PromptId, PromptKind};
use sx_ui_kit::waker::UiWaker;

/// What a panic left for the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanicReport {
    /// The message line (redacted).
    pub message: String,
    /// The text of the details box (redacted): the message, where it happened and on which thread.
    pub details: String,
}

/// The reports the panic hook queued, shared between the hook (any thread) and the frame loop (the UI thread).
#[derive(Default)]
pub struct PanicReports {
    /// The reports not shown yet, oldest first.
    queue: Mutex<Vec<PanicReport>>,
    /// How the panicking thread wakes the frame loop (the window's context is not kept).
    wake: OnceLock<UiWaker>,
}

/// Locks, ignoring poison (plain data: a panic is exactly what fills this queue).
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl PanicReports {
    /// Queues a report and wakes the frame loop, so the window opens without waiting for input.
    pub fn push(&self, report: PanicReport) {
        lock(&self.queue).push(report);
        // Before the first frame there is nobody to wake: the first frame drains the queue anyway
        if let Some(waker) = self.wake.get() {
            waker.wake();
        }
    }

    /// The reports queued since the last call, oldest first.
    pub fn take(&self) -> Vec<PanicReport> {
        std::mem::take(&mut *lock(&self.queue))
    }
}

/// The text of a panic payload: a `&str` or a `String`, anything else has none.
fn get_payload_text(info: &PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    // `panic!("literal")` carries a `&str`, `panic!("{x}")` a `String`
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "a panic without a message".to_owned()
    }
}

/// The redacted report of a panic: the message, and with it where (`file:line:column`) and on which thread it happened.
pub fn describe_panic(message: &str, location: Option<&str>, thread: Option<&str>) -> PanicReport {
    // Secrets and account names never reach the log or the screen (convention §13)
    let message = redact(message);
    let mut details = message.clone();
    // The place of the panic, when the runtime knows it
    if let Some(location) = location {
        details.push_str(&format!("\n  at {location}"));
    }
    // The thread's name, when it has one
    if let Some(thread) = thread {
        details.push_str(&format!("\n  on thread {thread}"));
    }
    PanicReport {
        message,
        details: redact(&details),
    }
}

/// The reports of this process: a panic hook is process-wide, so its queue is too.
static REPORTS: OnceLock<Arc<PanicReports>> = OnceLock::new();

/// The queue the panic hook fills and the frame loop drains.
pub fn panic_reports() -> Arc<PanicReports> {
    Arc::clone(REPORTS.get_or_init(Arc::default))
}

/// Installs the panic hook: every panic is logged (redacted) and queued for the window; the previous hook still runs.
pub fn install_panic_hook(log: Arc<Logger>) {
    let reports = panic_reports();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()));
        let thread = std::thread::current().name().map(str::to_owned);
        let report = describe_panic(&get_payload_text(info), location.as_deref(), thread.as_deref());
        // The line reaches the file before the window shows: the process may not live much longer
        log.info(&format!("Unhandled exception: {}", report.details));
        reports.push(report);
        previous(info);
    }));
}

/// What the answer of the window makes the reporter do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorStep {
    /// Show the log file and ask again.
    ShowLogAndAskAgain,
    /// Log why and quit the app.
    Quit,
    /// Close the window; the app goes on.
    Continue,
}

/// The step an answer of the error window means (`error-reporter.ts`): Open log file keeps the question, Quit quits, anything else
/// (Continue, OK, a closed window) goes on.
pub fn get_error_step(action: Option<ErrorAction>) -> ErrorStep {
    // One arm per answer; an answer that is none of the two special ones is Continue
    match action {
        Some(ErrorAction::OpenLog) => ErrorStep::ShowLogAndAskAgain,
        Some(ErrorAction::Quit) => ErrorStep::Quit,
        Some(ErrorAction::SendBugReport | ErrorAction::Continue | ErrorAction::Ok) | None => {
            ErrorStep::Continue
        }
    }
}

/// Shows the reports of the panic hook, one window at a time, and acts on the answers (UI thread).
pub struct ErrorReporter {
    /// The reports of the hook.
    reports: Arc<PanicReports>,
    /// The log: its file is what Open log file shows.
    log: Arc<Logger>,
    /// The window that is open: its question and what it asked.
    open: Option<(PromptId, ErrorWindowRequest)>,
}

impl ErrorReporter {
    /// A reporter for `reports`.
    pub fn new(reports: Arc<PanicReports>, log: Arc<Logger>) -> Self {
        Self {
            reports,
            log,
            open: None,
        }
    }

    /// The month's log file when it exists (`has_log_file` of the window).
    fn log_file(&self) -> Option<PathBuf> {
        self.log.current_file().filter(|file| file.exists())
    }

    /// Opens the log file with the OS; a launcher that fails has nowhere to say so but the log.
    fn show_log(&self, launcher: Option<&Arc<dyn Launcher>>) {
        // Without a launcher or a log file there is nothing to show
        if let (Some(launcher), Some(file)) = (launcher, self.log_file())
            && launcher.open_path(&file).is_err()
        {
            self.log.info("the log file could not be opened");
        }
    }

    /// Does what the answer of the open window asks.
    fn answer(
        &mut self,
        shell: &mut Shell,
        launcher: Option<&Arc<dyn Launcher>>,
        (request, action): (ErrorWindowRequest, Option<ErrorAction>),
    ) {
        // One arm per step
        match get_error_step(action) {
            ErrorStep::ShowLogAndAskAgain => {
                self.show_log(launcher);
                // The window stays: the same question is asked again
                let id = shell.prompt(PromptKind::Error(request.clone()));
                self.open = Some((id, request));
            }
            ErrorStep::Quit => {
                self.log.info("ShareX closing. Reason: Unhandled exception.");
                shell.quit_intent().request();
            }
            ErrorStep::Continue => {}
        }
    }

    /// One frame: reads the answer of the open window, then opens a window for the oldest new report.
    pub fn pump(
        &mut self,
        shell: &mut Shell,
        ctx: &eframe::egui::Context,
        launcher: Option<&Arc<dyn Launcher>>,
    ) {
        // The hook wakes the frame loop through a waker made from this frame's context, once
        let _ = self.reports.wake.get_or_init(|| UiWaker::from_context(ctx));
        // 1. The answer of the window that is open
        if let Some((id, request)) = self.open.take() {
            // Unanswered: the window stays open and nothing else happens this frame
            match shell.take_answer(id) {
                Some(PromptAnswer::Error(action)) => self.answer(shell, launcher, (request, Some(action))),
                Some(_) => self.answer(shell, launcher, (request, None)),
                None => self.open = Some((id, request)),
            }
        }
        // 2. The new reports: one window at a time, the others are already in the log
        let fresh = self.reports.take();
        // A report that arrives while a window is open is only logged (the hook did that)
        if self.open.is_none()
            && let Some(report) = fresh.into_iter().next()
        {
            let request = ErrorWindowRequest {
                message: report.message,
                details: report.details,
                unhandled: true,
                can_send_bug_report: false,
                has_log_file: self.log_file().is_some(),
            };
            let id = shell.prompt(PromptKind::Error(request.clone()));
            self.open = Some((id, request));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [UI-F-2-01] The report is redacted and says where and on which thread: the secret is gone from the message and the details,
    /// the place and the thread are in the details only.
    #[test]
    fn the_report_is_redacted_and_names_the_place_and_the_thread() {
        let report = describe_panic(
            "boom token=secret-value-123",
            Some("src/a.rs:1:2"),
            Some("worker"),
        );
        assert!(!report.message.contains("secret-value-123"), "{}", report.message);
        assert!(!report.details.contains("secret-value-123"), "{}", report.details);
        // The message is the first line of the details
        assert!(report.details.starts_with(&report.message), "{}", report.details);
        assert!(report.details.contains("at src/a.rs:1:2"), "{}", report.details);
        assert!(report.details.contains("on thread worker"), "{}", report.details);
        assert!(!report.message.contains("src/a.rs"), "{}", report.message);
    }

    /// Covers: [UI-F-2-02][UI-F-2-03][UI-F-2-04] Open log file keeps the question, Quit quits, Continue and a closed window go on.
    #[test]
    fn the_answers_map_to_the_steps_of_the_reporter() {
        assert_eq!(
            get_error_step(Some(ErrorAction::OpenLog)),
            ErrorStep::ShowLogAndAskAgain
        );
        assert_eq!(get_error_step(Some(ErrorAction::Quit)), ErrorStep::Quit);
        assert_eq!(get_error_step(Some(ErrorAction::Continue)), ErrorStep::Continue);
        assert_eq!(get_error_step(None), ErrorStep::Continue);
    }
}
