//! The shell: the frame loop that owns the dispatcher and draws the windows (architect §8, §9.15, plan R5-06).
//!
//! Original: `Program`/`MainForm` message loop. Ported from: `$TS` main process + renderer loop. Each frame is
//! pump (drain the inbox into the dispatcher) → logic (shortcuts, intents, toasts, repaint policy) → draw. Other
//! threads reach the dispatcher only through the [`InboxSender`]; the waker turns a post into one repaint, so an
//! idle app draws nothing. The draw phase never changes state: it pushes [`Intent`]s that the next logic phase applies.

pub mod app_windows;
pub mod areas_view;
pub mod determinism;
pub mod host;
pub mod intents;
pub mod kinds;
pub mod menus;
pub mod menus_view;
pub mod panels;
pub mod progress;
pub mod prompts;
pub mod prompts_view;
pub mod toasts;
pub mod viewports;
pub mod windows;

/// The English shell strings (merged with the kernel's by [`Shell::new`]).
pub const SHELL_EN: &str = include_str!("../i18n/en.ftl");

use eframe::egui::{self, Context, ViewportBuilder, ViewportId};
use intents::{Intent, Intents};
pub use kinds::{ViewportClass, ViewportKind};
use progress::ProgressTracker;
use prompts::{
    MessageBoxButtons, MessageBoxIcon, MessageBoxRequest, PromptAnswer, PromptId, PromptKind, PromptQueue,
};
use prompts_view::PromptEvent;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use sx_contracts::message::Message;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::inbox::InboxSender;
use sx_kernel::jobs::PoolError;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::Clock;
use sx_kernel::{CommandError, Dispatcher, Request};
use sx_platform::fs::{FileMapper, ReadingFileMapper};
use sx_ui_kit::a11y;
use sx_ui_kit::theme::{Accent, Mode, Theme};
use sx_ui_kit::waker::UiWaker;
use toasts::{ToastQueue, toast_for_error};
pub use viewports::Viewports;
use windows::{WindowCx, WindowRegistry};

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

/// The running shell.
pub struct Shell {
    dispatcher: Dispatcher,
    theme: Theme,
    viewports: Viewports,
    quit: QuitIntent,
    frames: Arc<AtomicU64>,
    sender: InboxSender,
    // How every other thread (and this shell) asks the UI for a frame; the context itself is not kept
    waker: UiWaker,
    // A new mode or accent waits here for the frame's own context, which applies it
    theme_dirty: bool,
    clock: Arc<dyn Clock>,
    i18n: I18n,
    intents: Intents,
    prompts: PromptQueue,
    toasts: ToastQueue,
    progress: ProgressTracker,
    windows: WindowRegistry,
    // The parked kinds (toasts, the dialog) whose native window was last shown (the others sit hidden, parked)
    shown_parked: HashSet<ViewportKind>,
    // The kinds whose content asked the store-driven open or close at the last sync: the OS close button of these is
    // answered by their content, which closes them through the store
    store_driven: HashSet<ViewportKind>,
    last_copied: Option<String>,
    // Told the kind of each window whose content was drawn for the first time since it opened (the perf marks)
    first_frame_hook: Option<Box<dyn Fn(ViewportKind)>>,
    // The kinds whose content has been drawn since they opened, so the hook is told once per opening
    first_drawn: HashSet<ViewportKind>,
}

impl Shell {
    /// [`Shell::with_file_mapper`] with a mapper that reads the system font onto the heap: the shell of tests and tools.
    /// The app passes the native mapper.
    pub fn new(ctx: &Context, dispatcher: Dispatcher, clock: Arc<dyn Clock>) -> Result<Self, PoolError> {
        Self::with_file_mapper(ctx, dispatcher, clock, &ReadingFileMapper)
    }

    /// Attaches a runtime whose waker repaints `ctx`, and applies the theme; `mapper` supplies the system UI font.
    pub fn with_file_mapper(
        ctx: &Context,
        mut dispatcher: Dispatcher,
        clock: Arc<dyn Clock>,
        mapper: &dyn FileMapper,
    ) -> Result<Self, PoolError> {
        // The waker is how a post from any thread becomes a frame; the shell keeps it, not the context
        let waker = UiWaker::from_context(ctx);
        let runtime = Runtime::new(RuntimeConfig::default(), Arc::clone(&clock), Some(waker.as_fn()))?;
        let sender = runtime.sender();
        dispatcher.attach_runtime(runtime);
        // A picture shown keeps only its texture: egui forgets the file's bytes and the decoded pixels once the texture exists
        // (plan v6 card L1 (5); `ThumbCache` forgets the texture itself when the picture is evicted)
        ctx.options_mut(|options| options.reduce_texture_memory = true);
        // Theme, icons and fonts once, at start-up
        // Fonts first: `Theme::apply` installs the bundled faces when none were installed
        sx_ui_kit::fonts::install_for_app(ctx, mapper);
        let theme = Theme::new(Mode::Dark, Accent::default_accent());
        theme.apply(ctx);
        sx_ui_kit::icons::install(ctx);
        // The E2E build fixes scale and animation so screenshots repeat
        #[cfg(feature = "e2e")]
        determinism::apply(ctx);
        // Kernel and shell catalogs share one translator; the clash test in tests/areas.rs guards the bundled files
        let mut i18n = I18n::new();
        // Each bundled catalog is added under its own feature name
        for (feature, ftl) in [("kernel", KERNEL_EN), ("shell", SHELL_EN)] {
            let added = i18n.add_resource("en", feature, ftl);
            debug_assert!(added.is_ok(), "bundled catalog `{feature}` must parse");
        }
        Ok(Self {
            dispatcher,
            theme,
            viewports: Viewports::default(),
            quit: QuitIntent::default(),
            frames: Arc::new(AtomicU64::new(0)),
            sender,
            waker,
            theme_dirty: false,
            clock,
            i18n,
            intents: Intents::default(),
            prompts: PromptQueue::default(),
            toasts: ToastQueue::default(),
            progress: ProgressTracker::default(),
            windows: WindowRegistry::default(),
            shown_parked: HashSet::new(),
            store_driven: HashSet::new(),
            last_copied: None,
            first_frame_hook: None,
            first_drawn: HashSet::new(),
        })
    }

    /// Switches every window to the dark or the light palette (the accent stays); the mode already shown changes nothing.
    pub fn set_dark(&mut self, dark: bool) {
        // The mode of the request
        let mode = if dark { Mode::Dark } else { Mode::Light };
        // The style is applied only on a real change, so an idle app stays idle
        if self.theme.mode == mode {
            return;
        }
        self.theme = Theme::new(mode, self.theme.accent);
        // The frame that draws next applies it with its own context
        self.theme_dirty = true;
        self.waker.wake();
    }

    /// Switches every window to the accent of `rgb` (`None` is the design's default accent); the mode stays, and the accent
    /// already shown changes nothing.
    pub fn set_accent(&mut self, rgb: Option<[u8; 3]>) {
        // The accent of the request: the chosen colour, or the default one
        let accent = rgb.map_or_else(Accent::default_accent, |[r, g, b]| {
            Accent::derive(egui::Color32::from_rgb(r, g, b))
        });
        // The style is applied only on a real change, so an idle app stays idle
        if self.theme.accent == accent {
            return;
        }
        self.theme = Theme::new(self.theme.mode, accent);
        // The frame that draws next applies it with its own context
        self.theme_dirty = true;
        self.waker.wake();
    }

    /// The dispatcher (reads and direct dispatch on the UI thread).
    pub fn dispatcher(&mut self) -> &mut Dispatcher {
        &mut self.dispatcher
    }

    /// Sender for threads that report back.
    pub fn sender(&self) -> InboxSender {
        self.sender.clone()
    }

    /// Handle to ask for a quit from any thread.
    pub fn quit_intent(&self) -> QuitIntent {
        self.quit.clone()
    }

    /// Tells `hook` the kind of every window the first time its content is drawn after the window opened (the perf marks
    /// `toast_first_frame` and the like); a window that closes and opens again is told again.
    pub fn on_first_frame(&mut self, hook: Box<dyn Fn(ViewportKind)>) {
        self.first_frame_hook = Some(hook);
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

    /// Queues an intent for the next logic phase and wakes the loop.
    pub fn push_intent(&mut self, intent: Intent) {
        self.intents.push(intent);
        self.waker.wake();
    }

    /// Queues a prompt now; the answer is read with [`Shell::take_answer`].
    pub fn prompt(&mut self, kind: PromptKind) -> PromptId {
        let id = self.prompts.push(kind, None);
        // The dialog is open from here on, so this frame's draw already treats its window as shown, not parked
        self.sync_dialog();
        self.waker.wake();
        id
    }

    /// Queues a prompt whose window is `size` points (width, height): an uploader's question, which the upload feature sizes.
    pub fn prompt_sized(&mut self, kind: PromptKind, size: (u32, u32)) -> PromptId {
        let id = self.prompts.push_sized(kind, None, Some(size));
        // The dialog is open from here on, so this frame's draw already treats its window as shown, not parked
        self.sync_dialog();
        self.waker.wake();
        id
    }

    /// The answer of a prompt, once the user gave it.
    pub fn take_answer(&mut self, id: PromptId) -> Option<PromptAnswer> {
        self.prompts.take_answer(id)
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
    pub fn menu(&self, filter: Option<&str>) -> Vec<menus::MenuRow> {
        menus::build_menu(
            self.dispatcher.registry(),
            &self.dispatcher.view(),
            &self.i18n,
            filter,
        )
    }

    /// Where features register the content of their windows.
    pub fn windows_mut(&mut self) -> &mut WindowRegistry {
        &mut self.windows
    }

    /// Runs a request; a missing confirmation becomes a prompt, any other failure a toast.
    fn run_request(&mut self, request: Request) {
        let now = self.clock.now();
        // The outcome decides between the prompt and the toast
        match self.dispatcher.dispatch(request.clone()) {
            Ok(_) => {}
            Err(CommandError::NeedsForce) => self.ask_force(request),
            Err(error) => self.toast_error(&error, now),
        }
    }

    /// Asks the user to confirm `request`, which then runs again with `force`.
    fn ask_force(&mut self, request: Request) {
        let kind = PromptKind::Message(MessageBoxRequest {
            caption: None,
            message: self.i18n.tr("dialog.needsForce.message"),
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

    /// Applies one intent (the clipboard needs the frame's own context).
    fn apply_intent(&mut self, intent: Intent, ctx: &Context) {
        // One arm per intent, each a single call
        match intent {
            Intent::Run(request) => self.run_request(request),
            Intent::OpenViewport(kind) => drop(self.viewports.show(kind)),
            Intent::CloseViewport(kind) => drop(self.viewports.close(kind, self.clock.now())),
            Intent::ShowPrompt { kind, force_on_yes } => drop(self.prompts.push(kind, force_on_yes)),
            Intent::AnswerPrompt(id, answer) => self.answer_prompt(id, answer),
            Intent::DismissToast(id) => drop(self.toasts.dismiss(id)),
            Intent::CopyText(text) => self.copy_text(ctx, text),
            Intent::Restart => self.quit.request_restart(),
        }
    }

    /// Puts `text` on the clipboard and remembers it for tests.
    fn copy_text(&mut self, ctx: &Context, text: String) {
        ctx.copy_text(text.clone());
        self.last_copied = Some(text);
    }

    /// Turns the shortcuts pressed this frame into run intents.
    fn collect_shortcuts(&mut self, ctx: &Context) {
        // Rows are built only when a key went down
        if !menus::has_key_press(ctx) {
            return;
        }
        let rows = self.menu(None);
        let typing = ctx.egui_wants_keyboard_input();
        // Each pressed shortcut becomes one run intent
        for request in menus::shortcut_requests(ctx, &rows, typing) {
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
    fn sync_state_windows(&mut self) {
        let now = self.clock.now();
        let view = self.dispatcher.view();
        let wishes = self.windows.wishes(&view);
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

    /// Asks for the next frame only when something on screen still moves.
    fn schedule_repaint(&mut self, ctx: &Context, now: Duration) {
        // A bar moves visibly at 10 frames a second (plan v6 card C2); it was 60
        if self.progress.active() > 0 {
            sx_ui_kit::repaint::animate(ctx, sx_ui_kit::repaint::PROGRESS_PERIOD);
        }
        // A toast needs a frame when it expires
        if let Some(at) = self.toasts.next_expiry() {
            sx_ui_kit::repaint::at(ctx, at.saturating_sub(now));
        }
        // A closed window is released a minute after it closed, on a frame the idle app would not draw by itself (card L5)
        if let Some(delay) = self.viewports.next_release(now) {
            sx_ui_kit::repaint::at(ctx, delay);
        }
        // A timer (a debounced settings save) fires on a frame, so an idle UI must wake for the earliest one
        self.schedule_timer_repaint(ctx, now);
    }

    /// Asks for a frame at the earliest pending timer. A host that dispatches after `logic` (a frame hook writing a setting)
    /// calls this once more, because the timer it started was not there when `logic` looked.
    pub fn wake_for_timers(&self, ctx: &Context) {
        self.schedule_timer_repaint(ctx, self.clock.now());
    }

    /// The part of the repaint policy that follows the timers.
    fn schedule_timer_repaint(&self, ctx: &Context, now: Duration) {
        let deadline = self
            .dispatcher
            .runtime()
            .and_then(|runtime| runtime.scheduler.next_deadline());
        // Only a pending timer asks
        if let Some(at) = deadline {
            sx_ui_kit::repaint::at(ctx, at.saturating_sub(now));
        }
    }

    /// Runs the pre-draw part of a frame: inbox, shortcuts, intents, timers, repaint policy and quit.
    pub fn logic(&mut self, ctx: &Context) {
        self.frames.fetch_add(1, Ordering::SeqCst);
        // A mode or accent chosen since the last frame reaches the style first
        self.apply_pending_theme(ctx);
        // Everything other threads posted since the last frame
        self.dispatcher.pump(PUMP_BATCH);
        self.collect_shortcuts(ctx);
        // Apply what the last draw and the shortcuts asked for
        for intent in self.intents.drain() {
            self.apply_intent(intent, ctx);
        }
        let now = self.clock.now();
        self.toasts.expire(now);
        self.progress.prune();
        self.sync_dialog();
        self.sync_state_windows();
        // A window closed for a minute gives back what it holds (plan v6 card L5)
        for kind in self.viewports.release_idle(now) {
            self.windows.release(kind, ctx);
        }
        self.schedule_repaint(ctx, now);
        // A hidden root window runs no ui pass, and the pass is what shows the parked toast or dialog window
        if self.parked_waits_for_a_pass() && ctx.input(|i| i.viewport().visible()) == Some(false) {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, egui::ViewportCommand::RequestPaintWhileHidden);
        }
        // A requested quit closes the root window, which ends the loop
        if self.quit.is_requested() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Applies the mode or accent chosen since the last frame, once, with the context of the frame that draws.
    fn apply_pending_theme(&mut self, ctx: &Context) {
        // Only a real change restyles; an idle app stays idle
        if std::mem::take(&mut self.theme_dirty) {
            self.theme.apply(ctx);
        }
    }

    /// The waker of this shell: how any thread asks the UI for a frame. Clones share one switch, so a host that takes the UI
    /// down detaches them all with one call.
    pub fn waker(&self) -> UiWaker {
        self.waker.clone()
    }

    /// Draws the open windows' content into the root `ui`.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        // A choice made during this frame's logic (the tray, the settings) styles this frame's windows, as before
        self.apply_pending_theme(ui.ctx());
        self.draw_main(ui);
        self.draw_areas(ui);
        self.draw_windows(ui.ctx());
        self.draw_dialog(ui.ctx());
    }

    /// Draws the toast and progress areas and queues what the user did there.
    fn draw_areas(&mut self, ui: &mut egui::Ui) {
        // Progress first, then the toasts above it
        let tasks = self.progress.snapshot();
        areas_view::render_progress_area(ui, &tasks);
        let dismissed = areas_view::render_toast_area(ui, &self.theme, &self.i18n, self.toasts.items());
        // A dismissed toast is removed by the next logic phase
        if let Some(id) = dismissed {
            self.intents.push(Intent::DismissToast(id));
        }
    }

    /// The kinds whose windows are created once, hidden, and only shown and hidden after that, because eframe cannot
    /// create a window while the root window is hidden: the toast kinds that have content (a task finishes in the
    /// tray) and the dialog (a second launch asks its question while the main window stays in the tray).
    fn parked_kinds(&self) -> Vec<ViewportKind> {
        ViewportKind::ALL
            .iter()
            .copied()
            // The dialog has no registered content, it is drawn from the prompt queue
            .filter(|k| {
                *k == ViewportKind::Dialog || (k.class() == ViewportClass::Toast && self.windows.has(*k))
            })
            .collect()
    }

    /// Whether an open parked kind still has its native window hidden, so a pass has to show it.
    fn parked_waits_for_a_pass(&self) -> bool {
        self.parked_kinds()
            .into_iter()
            .any(|k| self.viewports.is_open(k) && !self.shown_parked.contains(&k))
    }

    /// The parked kinds whose window has to be shown or hidden now, with what to do; a kind that did not change is not
    /// listed (a repeated command would raise the window, and repaint it, every frame).
    fn take_parked_changes(&mut self) -> Vec<(ViewportKind, bool)> {
        let mut changes = Vec::new();
        // One state per parked kind: shown while open, parked while closed
        for kind in self.parked_kinds() {
            let open = self.viewports.is_open(kind);
            // `insert` and `remove` are true only when the state changes
            let changed = if open {
                self.shown_parked.insert(kind)
            } else {
                self.shown_parked.remove(&kind)
            };
            // Only a change of state is reported
            if changed {
                changes.push((kind, open));
            }
        }
        changes
    }

    /// Draws every open window that has registered content in its own viewport.
    fn draw_windows(&mut self, ctx: &Context) {
        // The toast and dialog windows that changed state are shown or hidden; the closed ones are drawn parked below
        let changes = self.take_parked_changes();
        let parked: Vec<ViewportKind> = self
            .parked_kinds()
            .into_iter()
            .filter(|k| !self.viewports.is_open(*k))
            .collect();
        // Showing and hiding are commands to the window that exists, not a new window
        for (kind, visible) in changes {
            ctx.send_viewport_cmd_to(
                ViewportId::from_hash_of(kind.id()),
                egui::ViewportCommand::Visible(visible),
            );
        }
        // A parked window is created here, while the root window is drawn, and stays hidden until it opens
        for kind in parked {
            render_parked_window(ctx, kind, &self.windows);
        }
        let view = self.dispatcher.view();
        let Self {
            theme,
            viewports,
            i18n,
            intents,
            windows,
            store_driven,
            first_frame_hook,
            first_drawn,
            ..
        } = self;
        // A window that closed is told again when it opens next
        first_drawn.retain(|kind| viewports.is_open(*kind));
        // Main and Dialog are drawn elsewhere; the rest need content to draw
        let kinds: Vec<ViewportKind> = viewports
            .visible()
            .filter(|k| !matches!(k, ViewportKind::Main | ViewportKind::Dialog) && windows.has(*k))
            .collect();
        // One viewport per window kind
        for kind in kinds {
            let (w, h) = kind.default_size();
            let builder = ViewportBuilder::default()
                .with_title(kind.id())
                .with_inner_size([w as f32, h as f32]);
            // The window cannot be dragged below the minimum size of its screen
            let builder = get_min_size_builder(builder, kind);
            // The content may ask for a borderless or always-on-top window
            let builder = windows.configure_with_view(kind, builder, &view);
            // Whether this pass drew the content: the pass that creates the OS window draws none
            let drew = std::cell::Cell::new(false);
            // The window is created through `show_immediate`, which also works while the main window is hidden
            sx_ui_kit::viewport::show_immediate(
                ctx,
                ViewportId::from_hash_of(kind.id()),
                builder,
                |ui, _class| {
                    let mut cx = WindowCx {
                        theme,
                        view: &view,
                        i18n,
                        intents,
                    };
                    windows.show(kind, ui, &mut cx);
                    drew.set(true);
                    // The OS close button closes the window the user opened
                    if let Some(intent) = get_close_intent(ui.ctx(), kind, store_driven) {
                        cx.intents.push(intent);
                    }
                },
            );
            // The first drawn content of this opening is told to the hook once
            if drew.get()
                && first_drawn.insert(kind)
                && let Some(hook) = first_frame_hook
            {
                hook(kind);
            }
        }
    }

    /// Draws the Main window: its registered content, or the placeholder until a feature registers one.
    fn draw_main(&mut self, ui: &mut egui::Ui) {
        // The registered content replaces the placeholder
        if self.windows.has(ViewportKind::Main) {
            self.draw_main_content(ui);
        } else {
            render_main(ui, &self.theme);
        }
    }

    /// Draws the registered Main content with the same context the other windows get.
    fn draw_main_content(&mut self, ui: &mut egui::Ui) {
        let view = self.dispatcher.view();
        let Self {
            theme,
            i18n,
            intents,
            windows,
            ..
        } = self;
        let mut cx = WindowCx {
            theme,
            view: &view,
            i18n,
            intents,
        };
        windows.show(ViewportKind::Main, ui, &mut cx);
    }

    /// Draws the front prompt in the dialog window and queues the user's answer.
    fn draw_dialog(&mut self, ctx: &Context) {
        // The prompt in front is copied so the closure owns it
        // Nothing waiting: the dialog window is not drawn
        let Some(prompt) = self.prompts.current().cloned() else {
            // Leave without drawing
            return;
        };
        let builder = ViewportBuilder::default()
            .with_title(prompts_view::get_prompt_title(&self.i18n, &prompt.kind))
            .with_inner_size(get_prompt_size(prompt.size));
        // The dialog has the minimum width of the message box, whatever size the prompt asks for
        let builder = get_min_size_builder(builder, ViewportKind::Dialog);
        let (theme, i18n, intents) = (&self.theme, &self.i18n, &mut self.intents);
        // The dialog window is created through `show_immediate` too, so a question can open while the main window is hidden
        sx_ui_kit::viewport::show_immediate(
            ctx,
            ViewportId::from_hash_of("dialog"),
            builder,
            |ui, _class| {
                // The dialog window is on the window background like every other one
                windows::render_window_background(ui, theme);
                let event = prompts_view::render_prompt(ui, theme, i18n, &prompt);
                // The user's answer is applied by the next logic phase
                if let Some(event) = event {
                    intents.push(get_prompt_intent(prompt.id, event));
                }
            },
        );
    }

    /// One whole frame outside eframe (tests and the control channel's headless mode).
    pub fn ui_frame(&mut self, ui: &mut egui::Ui) {
        self.logic(&ui.ctx().clone());
        self.ui(ui);
    }
}

/// The size of the dialog window, parked and drawn, so showing it resizes nothing.
const DIALOG_SIZE: [f32; 2] = [480.0, 220.0];

/// What the OS close button of `kind`'s window asks for in this pass: the window closes, unless the store keeps it open.
fn get_close_intent(
    ctx: &Context,
    kind: ViewportKind,
    store_driven: &HashSet<ViewportKind>,
) -> Option<Intent> {
    // The close button was not pressed in this pass
    if !ctx.input(|i| i.viewport().close_requested()) {
        return None;
    }
    // A window the store keeps open would be opened again at the next frame: its content closes it through the store
    (!store_driven.contains(&kind)).then_some(Intent::CloseViewport(kind))
}

/// The builder with the minimum size of `kind`'s screen; a kind with no minimum keeps the builder as it is.
fn get_min_size_builder(builder: ViewportBuilder, kind: ViewportKind) -> ViewportBuilder {
    // The minimum is in the kind table; a screen whose spec gives none can be dragged to any size
    match kind.min_size() {
        Some((w, h)) => builder.with_min_inner_size([w as f32, h as f32]),
        None => builder,
    }
}

/// The size of the window of a prompt: the one it asked for, the shell's dialog size otherwise.
fn get_prompt_size(size: Option<(u32, u32)>) -> [f32; 2] {
    // A prompt that names no size is drawn at the size the window is parked with
    size.map_or(DIALOG_SIZE, |(width, height)| [width as f32, height as f32])
}

/// The size a parked window is created with: the dialog's own, the default of the kind otherwise.
fn get_parked_size(kind: ViewportKind) -> [f32; 2] {
    // The dialog is drawn at its own size, not the default of its kind
    if kind == ViewportKind::Dialog {
        return DIALOG_SIZE;
    }
    let (w, h) = kind.default_size();
    [w as f32, h as f32]
}

/// Draws a toast or dialog window that is not open: the OS window exists, hidden, and shows nothing.
fn render_parked_window(ctx: &Context, kind: ViewportKind, windows: &WindowRegistry) {
    // Embedded viewports are panels inside the root, not native windows: there is no OS window to create hidden
    if ctx.embed_viewports() {
        return;
    }
    // The window is created hidden: it only appears when its toast or question opens
    let builder = ViewportBuilder::default()
        .with_title(kind.id())
        .with_inner_size(get_parked_size(kind))
        .with_visible(false);
    // The parked window is the one the OS keeps, so it has the minimum size of its kind from the start
    let builder = get_min_size_builder(builder, kind);
    let builder = windows.configure(kind, builder);
    // Nothing is drawn: a window with nothing to show asks for no repaint
    ctx.show_viewport_immediate(ViewportId::from_hash_of(kind.id()), builder, |_ui, _class| {});
}

/// The intent a prompt event stands for.
fn get_prompt_intent(id: PromptId, event: PromptEvent) -> Intent {
    // One arm per event
    match event {
        PromptEvent::Answer(answer) => Intent::AnswerPrompt(id, answer),
        PromptEvent::Copy(text) => Intent::CopyText(text),
    }
}

/// The main window's content: a root node with the stable id the E2E tests anchor on.
fn render_main(ui: &mut egui::Ui, theme: &Theme) {
    // Fill the window with the theme's background
    let fill = theme.palette().bg_app;
    egui::Frame::new().fill(fill).show(ui, |ui| {
        let root = ui.label("ShareX");
        a11y::annotate(ui.ctx(), &root, ViewportKind::Main.root_a11y_id());
    });
}

/// Adapter: eframe drives the shell.
pub struct ShellApp(pub Shell);

impl eframe::App for ShellApp {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.0.logic(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.ui(ui);
    }
}
