//! The shell: the frame loop that owns the dispatcher and draws the windows (architect §8, plan R5-06a).
//!
//! Original: `Program`/`MainForm` message loop. Ported from: `$TS` main process + renderer loop. Each frame is
//! pump (drain the inbox into the dispatcher) → logic (quit, repaint policy) → draw. Other threads reach the
//! dispatcher only through the [`InboxSender`]; the waker turns a post into one repaint, so an idle app draws nothing.

pub mod viewports;

use eframe::egui::{self, Context};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use sx_kernel::Dispatcher;
use sx_kernel::inbox::InboxSender;
use sx_kernel::jobs::PoolError;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::Clock;
use sx_ui_kit::a11y;
use sx_ui_kit::theme::{Accent, Mode, Theme};
pub use viewports::{ViewportKind, Viewports};

/// Most inbox items one frame runs; the rest wait for the next frame (which the waker already requested).
const PUMP_BATCH: usize = 256;

/// Cheap handle other threads use to ask the shell to quit.
#[derive(Clone, Default)]
pub struct QuitIntent(Arc<AtomicBool>);

impl QuitIntent {
    /// Asks the shell to close its windows on the next frame.
    pub fn request(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether a quit was requested.
    pub fn is_requested(&self) -> bool {
        self.0.load(Ordering::SeqCst)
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
}

impl Shell {
    /// Attaches a runtime whose waker repaints `ctx`, and applies the theme.
    pub fn new(ctx: &Context, mut dispatcher: Dispatcher, clock: Arc<dyn Clock>) -> Result<Self, PoolError> {
        // The waker is how a post from any thread becomes a frame
        let waker_ctx = ctx.clone();
        let waker: Arc<dyn Fn() + Send + Sync> = Arc::new(move || waker_ctx.request_repaint());
        let runtime = Runtime::new(RuntimeConfig::default(), clock, Some(waker))?;
        let sender = runtime.sender();
        dispatcher.attach_runtime(runtime);
        // Theme and fonts once, at start-up
        let theme = Theme::new(Mode::Dark, Accent::default_accent());
        theme.apply(ctx);
        sx_ui_kit::fonts::install(ctx);
        Ok(Self {
            dispatcher,
            theme,
            viewports: Viewports::default(),
            quit: QuitIntent::default(),
            frames: Arc::new(AtomicU64::new(0)),
            sender,
        })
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

    /// Runs the pre-draw part of a frame: inbox into dispatcher, then the quit intent.
    pub fn logic(&mut self, ctx: &Context) {
        self.frames.fetch_add(1, Ordering::SeqCst);
        // Everything other threads posted since the last frame
        self.dispatcher.pump(PUMP_BATCH);
        // A requested quit closes the root window, which ends the loop
        if self.quit.is_requested() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Draws the open windows' content into the root `ui`.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        render_main(ui, &self.theme);
    }

    /// One whole frame outside eframe (tests and the control channel's headless mode).
    pub fn ui_frame(&mut self, ui: &mut egui::Ui) {
        self.logic(&ui.ctx().clone());
        self.ui(ui);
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
