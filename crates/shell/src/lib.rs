//! The shell: the frame loop that owns the dispatcher and draws the windows (architect §8, §9.15, plan R5-06).
//!
//! Original: `Program`/`MainForm` message loop. Ported from: `$TS` main process + renderer loop. Each frame is
//! pump (drain the inbox into the dispatcher) → logic (shortcuts, intents, toasts, repaint policy) → draw. Other
//! threads reach the dispatcher only through the [`InboxSender`]; the waker turns a post into one repaint, so an
//! idle app draws nothing. The draw phase never changes state: it pushes [`Intent`]s that the next logic phase applies.

pub mod app_windows;
pub mod areas_view;
pub mod determinism;
pub mod escape;
pub mod menus;
pub mod menus_view;
pub mod panels;
pub mod prompts_view;
mod side;
pub mod windows;

// The part of the shell with no UI toolkit lives in `sx-shell-core` (plan v6 card B2); these paths keep working for every user of the shell.
pub use sx_shell_core::{host, intents, kinds, progress, prompts, toasts, viewports};

/// The English shell strings (merged with the kernel's by [`Shell::new`]).
pub const SHELL_EN: &str = include_str!("../i18n/en.ftl");

use egui::{self, Context, ViewportBuilder, ViewportId};
use intents::Intent;
pub use kinds::{ViewportClass, ViewportKind};
use progress::ProgressTracker;
use prompts::{PromptAnswer, PromptId, PromptKind};
use prompts_view::PromptEvent;
use side::EguiSide;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::Duration;
use sx_contracts::message::Message;
use sx_kernel::Dispatcher;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::inbox::InboxSender;
use sx_kernel::jobs::PoolError;
use sx_kernel::scheduler::Clock;
use sx_platform::fs::{FileMapper, ReadingFileMapper};
pub use sx_shell_core::QuitIntent;
use sx_shell_core::{ShellCore, UiRequest};
use sx_ui_kit::a11y;
use sx_ui_kit::theme::{Accent, Mode, Theme};
use sx_ui_kit::waker::UiWaker;
use toasts::ToastQueue;
pub use viewports::Viewports;
use windows::{WindowCx, WindowRegistry};

/// The running shell: the core that owns the state and the rules, and the egui half that draws it.
pub struct Shell {
    core: ShellCore,
    theme: Theme,
    // How every other thread (and this shell) asks the UI for a frame; the context itself is not kept
    waker: UiWaker,
    // A new mode or accent waits here for the frame's own context, which applies it
    theme_dirty: bool,
    windows: WindowRegistry,
    // The system can hide a window that exists; without that the dialog window is made when it opens
    hides_windows: bool,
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
        dispatcher: Dispatcher,
        clock: Arc<dyn Clock>,
        mapper: &dyn FileMapper,
    ) -> Result<Self, PoolError> {
        // The waker is how a post from any thread becomes a frame; the shell keeps it, not the context
        let waker = UiWaker::from_context(ctx);
        // Theme, icons and fonts once, at start-up
        let theme = Theme::new(Mode::Dark, Accent::default_accent());
        Self::install_on(ctx, &theme, mapper);
        // Kernel and shell catalogs share one translator; the clash test in tests/areas.rs guards the bundled files
        let mut i18n = I18n::new();
        // Each bundled catalog is added under its own feature name
        for (feature, ftl) in [("kernel", KERNEL_EN), ("shell", SHELL_EN)] {
            let added = i18n.add_resource("en", feature, ftl);
            debug_assert!(added.is_ok(), "bundled catalog `{feature}` must parse");
        }
        // The core gets the runtime, with the waker that turns a post from any thread into a frame
        let core = ShellCore::new(dispatcher, clock, Some(waker.as_fn()), i18n)?;
        Ok(Self {
            core,
            theme,
            waker,
            theme_dirty: false,
            windows: WindowRegistry::default(),
            hides_windows: true,
            first_frame_hook: None,
            first_drawn: HashSet::new(),
        })
    }

    /// What every new context needs once: fonts, the theme, the icons, and the settings of the E2E build.
    fn install_on(ctx: &Context, theme: &Theme, mapper: &dyn FileMapper) {
        // A picture shown keeps only its texture (plan v6 card L1 (5))
        ctx.options_mut(|options| options.reduce_texture_memory = true);
        // Fonts first: `Theme::apply` installs the bundled faces when none were installed
        sx_ui_kit::fonts::install_for_app(ctx, mapper);
        theme.apply(ctx);
        sx_ui_kit::icons::install(ctx);
        // The E2E build fixes scale and animation so screenshots repeat
        #[cfg(feature = "e2e")]
        determinism::apply(ctx);
    }

    /// The UI stack goes Down (plan v7 card K7-09): every window's content drops what its pictures hold in `ctx`, the registry
    /// forgets the native windows, and every waker is aimed at `wake`, the loop, so that a thread still reaches the logic when
    /// no context exists. The thumbnails live in the context and go with it.
    pub fn release_ui(&mut self, ctx: &Context, wake: &sx_ui_kit::waker::Target) {
        // Each window that had a native window lets go of its pictures while the context that holds them is still there
        for kind in self.core.release_all_windows() {
            self.windows.release(kind, ctx);
        }
        // The context is about to go: nothing may keep it alive
        self.waker.retarget(Arc::clone(wake));
    }

    /// The UI stack was built again (plan v7 card K7-09): the new context gets the fonts, theme and icons, the wakers repaint it,
    /// and the main window, the root, exists again.
    pub fn rebuild_ui(&mut self, ctx: &Context, mapper: &dyn FileMapper) {
        Self::install_on(ctx, &self.theme, mapper);
        self.core.show_main_again();
        self.waker.retarget_context(ctx);
    }

    /// Whether a window other than the main one is wanted: one is open (the editor, a dialog, a toast), or the core asked for a
    /// toast or dialog window that no pass has drawn yet. Either wants the UI stack.
    #[must_use]
    pub fn other_window_wanted(&self) -> bool {
        // An open window, or a request for a parked one that waits for a pass
        self.core
            .viewports()
            .open()
            .iter()
            .any(|kind| *kind != ViewportKind::Main)
            || self.parked_waits_for_a_pass()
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
        self.core.dispatcher()
    }

    /// Sender for threads that report back.
    pub fn sender(&self) -> InboxSender {
        self.core.sender()
    }

    /// Handle to ask for a quit from any thread.
    pub fn quit_intent(&self) -> QuitIntent {
        self.core.quit_intent()
    }

    /// Tells `hook` the kind of every window the first time its content is drawn after the window opened (the perf marks
    /// `toast_first_frame` and the like); a window that closes and opens again is told again.
    pub fn on_first_frame(&mut self, hook: Box<dyn Fn(ViewportKind)>) {
        self.first_frame_hook = Some(hook);
    }

    /// Number of frames run so far; flat while the app is idle.
    pub fn frames(&self) -> u64 {
        self.core.frames()
    }

    /// Shared frame counter, for the control channel.
    pub fn frame_counter(&self) -> Arc<AtomicU64> {
        self.core.frame_counter()
    }

    /// The open windows.
    pub fn viewports(&self) -> &Viewports {
        self.core.viewports()
    }

    /// Queues an intent for the next logic phase and wakes the loop.
    pub fn push_intent(&mut self, intent: Intent) {
        self.core.push_intent(intent);
    }

    /// Queues a prompt now; the answer is read with [`Shell::take_answer`].
    pub fn prompt(&mut self, kind: PromptKind) -> PromptId {
        self.core.prompt(kind)
    }

    /// Queues a prompt whose window is `size` points (width, height): an uploader's question, which the upload feature sizes.
    pub fn prompt_sized(&mut self, kind: PromptKind, size: (u32, u32)) -> PromptId {
        self.core.prompt_sized(kind, size)
    }

    /// The answer of a prompt, once the user gave it.
    pub fn take_answer(&mut self, id: PromptId) -> Option<PromptAnswer> {
        self.core.take_answer(id)
    }

    /// The last text put on the clipboard.
    pub fn last_copied(&self) -> Option<&str> {
        self.core.last_copied()
    }

    /// Shows a toast raised outside a command (a capture that the OS refused, for example).
    pub fn notify(&mut self, message: Message, kind: toasts::ToastKind) {
        self.core.notify(message, kind);
    }

    /// The toasts on screen.
    pub fn toasts(&self) -> &ToastQueue {
        self.core.toasts()
    }

    /// Progress of running tasks (cheap handles for worker threads).
    pub fn progress(&self) -> &ProgressTracker {
        self.core.progress()
    }

    /// The theme the windows are drawn with.
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// The translator.
    pub fn i18n(&self) -> &I18n {
        self.core.i18n()
    }

    /// The translator, to add feature catalogs.
    pub fn i18n_mut(&mut self) -> &mut I18n {
        self.core.i18n_mut()
    }

    /// The command menu built from metadata, optionally filtered.
    pub fn menu(&self, filter: Option<&str>) -> Vec<menus::MenuRow> {
        self.core.menu(filter)
    }

    /// Where features register the content of their windows.
    pub fn windows_mut(&mut self) -> &mut WindowRegistry {
        &mut self.windows
    }

    /// Asks for the next frame only when something on screen still moves.
    fn schedule_repaint(&mut self, ctx: &Context, now: Duration) {
        // A bar moves visibly at 10 frames a second (plan v6 card C2); it was 60
        if self.core.progress().active() > 0 {
            sx_ui_kit::repaint::animate(ctx, sx_ui_kit::repaint::PROGRESS_PERIOD);
        }
        // A toast needs a frame when it expires
        if let Some(at) = self.core.toasts().next_expiry() {
            sx_ui_kit::repaint::at(ctx, at.saturating_sub(now));
        }
        // A closed window is released a minute after it closed, on a frame the idle app would not draw by itself (card L5)
        if let Some(delay) = self.core.viewports().next_release(now) {
            sx_ui_kit::repaint::at(ctx, delay);
        }
        // A timer (a debounced settings save) fires on a frame, so an idle UI must wake for the earliest one
        self.schedule_timer_repaint(ctx, now);
    }

    /// Asks for a frame at the earliest pending timer. A host that dispatches after `logic` (a frame hook writing a setting)
    /// calls this once more, because the timer it started was not there when `logic` looked.
    pub fn wake_for_timers(&self, ctx: &Context) {
        self.schedule_timer_repaint(ctx, self.core.now());
    }

    /// The part of the repaint policy that follows the timers.
    fn schedule_timer_repaint(&self, ctx: &Context, now: Duration) {
        let deadline = self
            .core
            .dispatcher_ref()
            .runtime()
            .and_then(|runtime| runtime.scheduler.next_deadline());
        // Only a pending timer asks
        if let Some(at) = deadline {
            sx_ui_kit::repaint::at(ctx, at.saturating_sub(now));
        }
    }

    /// Runs the pre-draw part of a frame: the core's logic, then the repaint policy and quit.
    pub fn logic(&mut self, ctx: &Context) {
        // A mode or accent chosen since the last frame reaches the style first
        self.apply_pending_theme(ctx);
        // The core runs the inbox, shortcuts, intents and models; egui answers what it needs of the toolkit
        let mut side = EguiSide::new(ctx, &mut self.windows);
        self.core.logic(&mut side);
        let now = self.core.now();
        self.schedule_repaint(ctx, now);
        // A hidden root window runs no ui pass, and the pass is what shows the parked toast or dialog window
        if self.parked_waits_for_a_pass() && ctx.input(|i| i.viewport().visible()) == Some(false) {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, egui::ViewportCommand::RequestPaintWhileHidden);
        }
        // A requested quit closes the root window, which ends the loop
        if self.core.quit_intent().is_requested() {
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

    /// Whether this system can hide a window that exists (a Wayland compositor cannot); it can until told otherwise.
    pub fn set_hides_windows(&mut self, hides: bool) {
        self.hides_windows = hides;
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
        let tasks = self.core.progress().snapshot();
        areas_view::render_progress_area(ui, &tasks);
        let dismissed =
            areas_view::render_toast_area(ui, &self.theme, self.core.i18n(), self.core.toasts().items());
        // A dismissed toast is removed by the next logic phase
        if let Some(id) = dismissed {
            self.core.queue_intent(Intent::DismissToast(id));
        }
    }

    /// Whether an open parked kind still has its native window hidden, so a pass has to show it.
    fn parked_waits_for_a_pass(&self) -> bool {
        self.core.waits_for_ui(is_parked_kind)
    }

    /// Draws every open window that has registered content in its own viewport.
    fn draw_windows(&mut self, ctx: &Context) {
        // The toast and dialog windows that changed state are shown or hidden; the closed ones are drawn parked below
        let changes: Vec<(ViewportKind, bool)> = self
            .core
            .take_requests_for(is_parked_kind)
            .iter()
            .filter_map(get_visibility)
            .collect();
        let parked: Vec<ViewportKind> = ViewportKind::ALL
            .iter()
            .copied()
            .filter(|k| is_parked_kind(*k) && !self.core.viewports().is_open(*k))
            .collect();
        // Showing and hiding are commands to the window that exists, not a new window
        for (kind, visible) in changes {
            ctx.send_viewport_cmd_to(
                ViewportId::from_hash_of(kind.id()),
                egui::ViewportCommand::Visible(visible),
            );
        }
        // A parked window is created here, while the root window is drawn, and stays hidden until it opens
        for kind in parked.into_iter().filter(|_| self.hides_windows) {
            render_parked_window(ctx, kind, &self.windows);
        }
        let view = self.core.dispatcher_ref().view();
        let Self {
            theme,
            core,
            windows,
            first_frame_hook,
            first_drawn,
            ..
        } = self;
        let parts = core.draw_parts();
        // A window that closed is told again when it opens next
        first_drawn.retain(|kind| parts.viewports.is_open(*kind));
        // Main and Dialog are drawn elsewhere; the rest need content to draw
        let kinds: Vec<ViewportKind> = parts
            .viewports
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
                        i18n: parts.i18n,
                        intents: parts.intents,
                    };
                    windows.show(kind, ui, &mut cx);
                    drew.set(true);
                    // The OS close button closes the window the user opened
                    if let Some(intent) = get_close_intent(ui.ctx(), kind, parts.store_driven) {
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
        // The same read view and the same core parts the other windows get
        let view = self.core.dispatcher_ref().view();
        let Self {
            theme, core, windows, ..
        } = self;
        let parts = core.draw_parts();
        let mut cx = WindowCx {
            theme,
            view: &view,
            i18n: parts.i18n,
            intents: parts.intents,
        };
        windows.show(ViewportKind::Main, ui, &mut cx);
    }

    /// Draws the front prompt in the dialog window and queues the user's answer.
    fn draw_dialog(&mut self, ctx: &Context) {
        // The prompt in front is copied so the closure owns it
        // Nothing waiting: the dialog window is not drawn
        let Some(prompt) = self.core.prompts().current().cloned() else {
            // Leave without drawing
            return;
        };
        let builder = ViewportBuilder::default()
            .with_title(prompts_view::get_prompt_title(self.core.i18n(), &prompt.kind))
            .with_inner_size(get_prompt_size(prompt.size));
        // The dialog has the minimum width of the message box, whatever size the prompt asks for
        let builder = get_min_size_builder(builder, ViewportKind::Dialog);
        let theme = &self.theme;
        let parts = self.core.draw_parts();
        let (i18n, intents) = (parts.i18n, parts.intents);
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

/// Whether the window of `kind` is created once, hidden, and only shown and hidden after that, because eframe cannot create a
/// window while the root window is hidden: the dialog (a second launch asks its question while the main window stays in the
/// tray). The toast windows are not parked since plan v7 card U7-05; the dialog is, because un-parking it broke Quit on the error
/// window (`common_dialogs::quit_on_the_error_window_closes_the_app`, cause not found).
fn is_parked_kind(kind: ViewportKind) -> bool {
    // The dialog has no registered content, it is drawn from the prompt queue
    // The dialog has no registered content, it is drawn from the prompt queue; a toast window is not parked: it is created when its
    // toast opens and destroyed when it closes (plan v7 card U7-05)
    kind == ViewportKind::Dialog
}

/// What a window request means for the native window that exists: its kind and whether it is shown; the quit is no window.
fn get_visibility(request: &UiRequest) -> Option<(ViewportKind, bool)> {
    // One arm per request
    match request {
        UiRequest::WantWindow(kind) => Some((*kind, true)),
        UiRequest::CloseWindow(kind) => Some((*kind, false)),
        // The quit and the overlay are no parked window: the app executes them
        UiRequest::Quit | UiRequest::ShowOverlay | UiRequest::HideOverlay => None,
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
