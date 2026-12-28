//! The shell without a UI toolkit (plan v6 card B2, row E-35): everything the frame loop does that is not drawing.
//!
//! Original: `Program`/`MainForm` message loop. Ported from: `$TS` main process. [`ShellCore`] owns the job pump, the intents,
//! the toast, dialog and progress models, which windows are wanted and open and when each closed (the idle clock), and the quit
//! intent. It never touches `egui`, `eframe`, `winit` or `wgpu` (`cargo xtask layers` checks it): what needs the toolkit is
//! asked of the UI through the [`UiSide`] a frame passes in, and what the UI has to do comes out as [`UiRequest`]s. The UI tells
//! the core what happened with [`UiEvent`]s. `crates/shell` is the UI half and the glue that keeps eframe behaviour as it was.

pub mod app_core;
pub mod host;
pub mod intents;
pub mod kinds;
pub mod menus;
pub mod progress;
pub mod prompts;
pub mod toasts;
pub mod viewports;

use intents::{Intent, Intents};
pub use kinds::{ViewportClass, ViewportKind};
use menus::MenuRow;
use progress::ProgressTracker;
use prompts::{
    MessageBoxButtons, MessageBoxIcon, MessageBoxRequest, PromptAnswer, PromptId, PromptKind, PromptQueue,
};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use sx_contracts::message::Message;
use sx_contracts::origin::Origin;
use sx_kernel::i18n::I18n;
use sx_kernel::inbox::{InboxSender, Waker};
use sx_kernel::jobs::PoolError;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::Clock;
use sx_kernel::{CommandError, Dispatch, Dispatcher, ReadView, Request};
use toasts::{ToastQueue, toast_for_error};
pub use viewports::Viewports;

/// The translation key of the question that asks for a confirmation before a forced command runs. The text lives in the
/// shell's catalog (`SHELL_EN`), which every window shares.
pub const NEEDS_FORCE_KEY: &str = "dialog.needsForce.message";

/// Most inbox items one frame runs; the rest wait for the next frame (which the waker already requested).
const PUMP_BATCH: usize = 256;

/// Cheap handle other threads use to ask the shell to quit.
#[derive(Clone, Default)]
pub struct QuitIntent(Arc<AtomicBool>, Arc<AtomicBool>);

impl QuitIntent {
    /// Asks the shell to close its windows on the next frame.
    pub fn request(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Asks for a quit after which the host starts the app again.
    pub fn request_restart(&self) {
        self.1.store(true, Ordering::SeqCst);
        self.request();
    }

    /// Whether a quit was requested.
    pub fn is_requested(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    /// Whether the quit is a restart.
    pub fn restart_requested(&self) -> bool {
        self.1.load(Ordering::SeqCst)
    }
}

/// What the core asks of the UI. A request states a change, never a repeat: a window that was asked for is not asked for again
/// until it was closed in between.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiRequest {
    /// The window of this kind has to be on screen.
    WantWindow(ViewportKind),
    /// The window of this kind has to go away.
    CloseWindow(ViewportKind),
    /// The app has to end (a quit was requested).
    Quit,
    /// The region overlay windows have to be on screen: a capture waits for a selection (plan v7 card K7-07).
    ShowOverlay,
    /// The region overlay windows have to go away: the selection is over.
    HideOverlay,
}

/// What the UI tells the core.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiEvent {
    /// The user closed the window of this kind with the OS (the UI has already done it).
    WindowClosed(ViewportKind),
    /// The UI drew a frame, so it is up and can be given requests.
    FrameShown,
    /// The UI is gone (torn down to save memory): nothing can be shown until it is back, and when it is back it knows no window.
    UiDown,
}

/// What a frame needs from the UI toolkit. The core calls it during [`ShellCore::logic`]; a UI that draws nothing implements it
/// with empty answers.
pub trait UiSide {
    /// The commands the keys pressed this frame stand for. `rows` builds the menu rows, which the UI asks for only when a key
    /// went down.
    fn shortcuts(&mut self, rows: &dyn Fn() -> Vec<MenuRow>) -> Vec<Request>;

    /// Puts `text` on the clipboard.
    fn copy_text(&mut self, text: String);

    /// The windows whose content states, every frame, whether the store wants it open: `(kind, wanted)`.
    fn wishes(&mut self, view: &ReadView) -> Vec<(ViewportKind, bool)>;

    /// The native window of `kind` was closed for a minute: the UI gives back what it holds for it.
    fn release(&mut self, kind: ViewportKind);
}

/// What the draw phase borrows from the core together, so a window's content can read the translator and push intents at once.
pub struct DrawParts<'a> {
    /// The open windows.
    pub viewports: &'a Viewports,
    /// The translator.
    pub i18n: &'a I18n,
    /// Where the draw phase leaves what the user did.
    pub intents: &'a mut Intents,
    /// The kinds the store keeps open: their OS close button is answered by their content.
    pub store_driven: &'a HashSet<ViewportKind>,
}

/// The shell's state and rules, with no UI toolkit.
pub struct ShellCore {
    dispatcher: Dispatcher,
    viewports: Viewports,
    quit: QuitIntent,
    frames: Arc<AtomicU64>,
    sender: InboxSender,
    // How this core asks the UI for a frame; `None` for a core that has no UI to ask
    wake: Option<Waker>,
    clock: Arc<dyn Clock>,
    i18n: I18n,
    intents: Intents,
    prompts: PromptQueue,
    toasts: ToastQueue,
    progress: ProgressTracker,
    // The kinds the UI was last told to show (and not told to close since): the difference to the open windows is what it is asked
    acknowledged: HashSet<ViewportKind>,
    // Whether a UI is there to be given requests
    ui_up: bool,
    // Whether the quit request was already handed over
    quit_handed: bool,
    // The kinds whose content asked the store-driven open or close at the last sync
    store_driven: HashSet<ViewportKind>,
    last_copied: Option<String>,
}

impl ShellCore {
    /// Attaches a runtime whose `waker` asks the UI for a frame (`None`: nobody to ask), with `i18n` as the translator.
    pub fn new(
        mut dispatcher: Dispatcher,
        clock: Arc<dyn Clock>,
        waker: Option<Waker>,
        i18n: I18n,
    ) -> Result<Self, PoolError> {
        let runtime = Runtime::new(RuntimeConfig::default(), Arc::clone(&clock), waker.clone())?;
        let sender = runtime.sender();
        dispatcher.attach_runtime(runtime);
        Ok(Self {
            dispatcher,
            viewports: Viewports::default(),
            quit: QuitIntent::default(),
            frames: Arc::new(AtomicU64::new(0)),
            sender,
            wake: waker,
            clock,
            i18n,
            intents: Intents::default(),
            prompts: PromptQueue::default(),
            toasts: ToastQueue::default(),
            progress: ProgressTracker::default(),
            acknowledged: HashSet::new(),
            ui_up: true,
            quit_handed: false,
            store_driven: HashSet::new(),
            last_copied: None,
        })
    }

    /// Asks the UI for a frame.
    fn wake(&self) {
        // A core with no UI to ask just keeps its state
        if let Some(wake) = &self.wake {
            wake();
        }
    }

    /// The dispatcher (reads and direct dispatch on the UI thread).
    pub fn dispatcher(&mut self) -> &mut Dispatcher {
        &mut self.dispatcher
    }

    /// The dispatcher, to read.
    pub fn dispatcher_ref(&self) -> &Dispatcher {
        &self.dispatcher
    }

    /// Sender for threads that report back.
    pub fn sender(&self) -> InboxSender {
        self.sender.clone()
    }

    /// Handle to ask for a quit from any thread.
    pub fn quit_intent(&self) -> QuitIntent {
        self.quit.clone()
    }

    /// Number of frames run so far; flat while the app is idle.
    pub fn frames(&self) -> u64 {
        self.frames.load(Ordering::SeqCst)
    }

    /// Shared frame counter, for the control channel.
    pub fn frame_counter(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.frames)
    }

    /// The open windows.
    pub fn viewports(&self) -> &Viewports {
        &self.viewports
    }

    /// The UI stack goes Down: the registry forgets every native window and returns their kinds (plan v7 card K7-09).
    pub fn release_all_windows(&mut self) -> Vec<ViewportKind> {
        self.viewports.release_all()
    }

    /// The UI stack is built again: the root window, which is the main window, exists again.
    pub fn show_main_again(&mut self) {
        self.viewports.show(ViewportKind::Main);
    }

    /// The clock the core runs on.
    pub fn now(&self) -> Duration {
        self.clock.now()
    }

    /// Queues an intent for the next logic phase and wakes the loop.
    pub fn push_intent(&mut self, intent: Intent) {
        self.intents.push(intent);
        self.wake();
    }

    /// Queues an intent without a wake: the draw phase of a frame that is running anyway leaves what the user did this way.
    pub fn queue_intent(&mut self, intent: Intent) {
        self.intents.push(intent);
    }

    /// Queues a prompt now; the answer is read with [`ShellCore::take_answer`].
    pub fn prompt(&mut self, kind: PromptKind) -> PromptId {
        let id = self.prompts.push(kind, None);
        // The dialog is open from here on, so this frame's draw already treats its window as shown, not parked
        self.sync_dialog();
        self.wake();
        id
    }

    /// Queues a prompt whose window is `size` points (width, height): an uploader's question, which the upload feature sizes.
    pub fn prompt_sized(&mut self, kind: PromptKind, size: (u32, u32)) -> PromptId {
        let id = self.prompts.push_sized(kind, None, Some(size));
        // The dialog is open from here on, so this frame's draw already treats its window as shown, not parked
        self.sync_dialog();
        self.wake();
        id
    }

    /// The answer of a prompt, once the user gave it.
    pub fn take_answer(&mut self, id: PromptId) -> Option<PromptAnswer> {
        self.prompts.take_answer(id)
    }

    /// The prompts waiting for an answer; the one in front is drawn.
    pub fn prompts(&self) -> &PromptQueue {
        &self.prompts
    }

    /// The last text put on the clipboard.
    pub fn last_copied(&self) -> Option<&str> {
        self.last_copied.as_deref()
    }

    /// Shows a toast raised outside a command (a capture that the OS refused, for example).
    pub fn notify(&mut self, message: Message, kind: toasts::ToastKind) {
        let now = self.clock.now();
        self.toasts.push(message, kind, now);
    }

    /// The toasts on screen.
    pub fn toasts(&self) -> &ToastQueue {
        &self.toasts
    }

    /// Progress of running tasks (cheap handles for worker threads).
    pub fn progress(&self) -> &ProgressTracker {
        &self.progress
    }

    /// The translator.
    pub fn i18n(&self) -> &I18n {
        &self.i18n
    }

    /// The translator, to add feature catalogs.
    pub fn i18n_mut(&mut self) -> &mut I18n {
        &mut self.i18n
    }

    /// The command menu built from metadata, optionally filtered.
    pub fn menu(&self, filter: Option<&str>) -> Vec<MenuRow> {
        menus::build_menu(
            self.dispatcher.registry(),
            &self.dispatcher.view(),
            &self.i18n,
            filter,
        )
    }

    /// What the draw phase borrows together.
    pub fn draw_parts(&mut self) -> DrawParts<'_> {
        DrawParts {
            viewports: &self.viewports,
            i18n: &self.i18n,
            intents: &mut self.intents,
            store_driven: &self.store_driven,
        }
    }

    /// Runs a request; a missing confirmation becomes a prompt, any other failure a toast, also one of the commands it queued.
    fn run_request(&mut self, request: Request) {
        let now = self.clock.now();
        // The outcome decides between the prompt and the toast
        match self.dispatcher.dispatch(request.clone()) {
            Ok(done) => self.toast_follow_ups(&done, now),
            Err(CommandError::NeedsForce) => self.ask_force(request),
            Err(error) => self.toast_error(&error, now),
        }
    }

    /// Asks the user to confirm `request`, which then runs again with `force`.
    fn ask_force(&mut self, request: Request) {
        let kind = PromptKind::Message(MessageBoxRequest {
            caption: None,
            message: self.i18n.tr(NEEDS_FORCE_KEY),
            buttons: MessageBoxButtons::YesNo,
            icon: MessageBoxIcon::Question,
            default_button: 1,
        });
        self.prompts.push(kind, Some(request));
    }

    /// Shows a toast for `error` unless it only needs a confirmation.
    fn toast_error(&mut self, error: &CommandError, now: Duration) {
        if let Some((message, kind)) = toast_for_error(error) {
            self.toasts.push(message, kind, now);
        }
    }

    /// Shows a toast for each command queued by a finished request that failed (a menu row runs its job this way).
    fn toast_follow_ups(&mut self, done: &Dispatch, now: Duration) {
        // An event handler reacts to something else; its failure is no answer to what the user did
        for follow_up in done.follow_ups.iter().filter(|f| f.origin != Origin::Event) {
            // A follow-up that worked has nothing to say
            if let Err(error) = &follow_up.result {
                self.toast_error(error, now);
            }
        }
    }

    /// Runs what other threads posted (hotkeys, launches, finished jobs) and shows a toast for what failed.
    fn pump_inbox(&mut self) {
        let now = self.clock.now();
        // A timer repeats by itself and nobody waits for it: its failures stay in the log
        for item in self
            .dispatcher
            .pump(PUMP_BATCH)
            .into_iter()
            .filter(|item| item.origin != Origin::Timer)
        {
            // The command itself, or one that it queued
            match &item.result {
                Ok(done) => self.toast_follow_ups(done, now),
                Err(error) => self.toast_error(error, now),
            }
        }
    }

    /// Records a prompt answer and runs the forced command when the user confirmed.
    fn answer_prompt(&mut self, id: PromptId, answer: PromptAnswer) {
        let follow_up = self
            .prompts
            .answer(id, answer.clone())
            .and_then(|prompt| prompts::get_follow_up(&prompt, &answer));
        // Only a confirmed answer has a command to run again
        if let Some(request) = follow_up {
            self.run_request(request);
        }
    }

    /// Applies one intent (the clipboard is the UI's).
    fn apply_intent(&mut self, intent: Intent, ui: &mut dyn UiSide) {
        // One arm per intent, each a single call
        match intent {
            Intent::Run(request) => self.run_request(request),
            Intent::OpenViewport(kind) => drop(self.viewports.show(kind)),
            Intent::CloseViewport(kind) => drop(self.viewports.close(kind, self.clock.now())),
            Intent::ShowPrompt { kind, force_on_yes } => drop(self.prompts.push(kind, force_on_yes)),
            Intent::AnswerPrompt(id, answer) => self.answer_prompt(id, answer),
            Intent::DismissToast(id) => drop(self.toasts.dismiss(id)),
            Intent::CopyText(text) => self.copy_text(ui, text),
            Intent::Restart => self.quit.request_restart(),
        }
    }

    /// Puts `text` on the clipboard and remembers it for tests.
    fn copy_text(&mut self, ui: &mut dyn UiSide, text: String) {
        ui.copy_text(text.clone());
        self.last_copied = Some(text);
    }

    /// Turns the shortcuts pressed this frame into run intents.
    fn collect_shortcuts(&mut self, ui: &mut dyn UiSide) {
        // The UI builds the rows only when a key went down
        let requests = {
            let rows = || self.menu(None);
            ui.shortcuts(&rows)
        };
        // Each pressed shortcut becomes one run intent
        for request in requests {
            self.intents.push(Intent::Run(request));
        }
    }

    /// Opens the dialog window while a prompt waits and closes it when none does.
    fn sync_dialog(&mut self) {
        let now = self.clock.now();
        let waiting = !self.prompts.is_empty();
        let open = self.viewports.is_open(ViewportKind::Dialog);
        // Only a change of state touches the registry
        if waiting && !open {
            self.viewports.show(ViewportKind::Dialog);
        }
        // No prompt is waiting any more: the dialog window goes away
        if !waiting && open {
            self.viewports.close(ViewportKind::Dialog, now);
        }
    }

    /// Opens and closes the windows whose content asks for it from the store (pipeline dialogs, the toast).
    fn sync_state_windows(&mut self, ui: &mut dyn UiSide) {
        let now = self.clock.now();
        let view = self.dispatcher.view();
        let wishes = ui.wishes(&view);
        // A content that states a wish every frame is driven by the store, not by the user's own open and close
        self.store_driven = wishes.iter().map(|(kind, _)| *kind).collect();
        // One wish per window: only a change of state touches the registry
        for (kind, wanted) in wishes {
            let open = self.viewports.is_open(kind);
            // Only a window whose wish differs from its state is opened or closed
            if wanted && !open {
                self.viewports.show(kind);
            }
            // The store no longer asks for it
            if !wanted && open {
                self.viewports.close(kind, now);
            }
        }
    }

    /// Runs the part of a frame that is not drawing: frame count, inbox, shortcuts, intents, models, windows and idle clock.
    pub fn logic(&mut self, ui: &mut dyn UiSide) {
        self.frames.fetch_add(1, Ordering::SeqCst);
        // Everything other threads posted since the last frame
        self.pump_inbox();
        self.collect_shortcuts(ui);
        // Apply what the last draw and the shortcuts asked for
        for intent in self.intents.drain() {
            self.apply_intent(intent, ui);
        }
        let now = self.clock.now();
        self.toasts.expire(now);
        self.progress.prune();
        self.sync_dialog();
        self.sync_state_windows(ui);
        // A window closed for a minute gives back what it holds (plan v6 card L5)
        for kind in self.viewports.release_idle(now) {
            ui.release(kind);
        }
    }

    /// Tells the core what happened in the UI.
    pub fn on_event(&mut self, event: UiEvent) {
        // One arm per event, each a state change
        match event {
            UiEvent::WindowClosed(kind) => {
                // The UI closed it already, so there is nothing to ask of it
                self.viewports.close(kind, self.clock.now());
                self.acknowledged.remove(&kind);
            }
            UiEvent::FrameShown => self.ui_up = true,
            UiEvent::UiDown => {
                self.ui_up = false;
                // The windows went with the UI: every open one is asked for again when it is back
                self.acknowledged.clear();
            }
        }
    }

    /// The window requests of the kinds `wanted` accepts: a window that is open and not yet shown asks for `WantWindow`, one that
    /// is shown and no longer open for `CloseWindow`; a kind that did not change is not listed. Nothing comes out while the UI is
    /// down (the change waits).
    pub fn take_requests_for(&mut self, wanted: impl Fn(ViewportKind) -> bool) -> Vec<UiRequest> {
        let mut requests = Vec::new();
        // A UI that is down is given nothing; the open windows wait
        if !self.ui_up {
            return requests;
        }
        // One state per kind, in the order of the kind table
        for kind in ViewportKind::ALL.iter().copied().filter(|k| wanted(*k)) {
            let open = self.viewports.is_open(kind);
            // `insert` and `remove` are true only when the state changes
            if open && self.acknowledged.insert(kind) {
                requests.push(UiRequest::WantWindow(kind));
            }
            // A window that was shown and is no longer open is asked to go away
            if !open && self.acknowledged.remove(&kind) {
                requests.push(UiRequest::CloseWindow(kind));
            }
        }
        requests
    }

    /// Whether a window of a kind `wanted` accepts is open and the UI was not yet asked to show it.
    pub fn waits_for_ui(&self, wanted: impl Fn(ViewportKind) -> bool) -> bool {
        ViewportKind::ALL
            .iter()
            .copied()
            .filter(|k| wanted(*k))
            .any(|k| self.viewports.is_open(k) && !self.acknowledged.contains(&k))
    }

    /// Every request for the UI now: the windows of every kind, then the quit once.
    pub fn take_requests(&mut self) -> Vec<UiRequest> {
        let mut requests = self.take_requests_for(|_| true);
        // The quit is handed over once, and only to a UI that is up
        if self.ui_up && self.quit.is_requested() && !self.quit_handed {
            self.quit_handed = true;
            requests.push(UiRequest::Quit);
        }
        requests
    }
}
