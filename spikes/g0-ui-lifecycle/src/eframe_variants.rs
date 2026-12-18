//! Variants V2 (eframe `run_and_return`) and V4 (eframe hide-only, today's design: the control).
//!
//! V2 runs `eframe::run_native` once per Up; closing the window makes it return and everything eframe built goes away. The
//! tray lives on the main thread outside any eframe run, and the main thread waits for the next command between runs.
//! V4 creates one hidden eframe window at start and only shows and hides it.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};

use crate::content::Content;
use crate::probe::Probe;
use crate::scenario::Host;
use crate::shell;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    /// The default run-loop mode constant of CoreFoundation.
    static kCFRunLoopDefaultMode: *const c_void;
    /// Runs the current run loop once for at most `seconds`.
    fn CFRunLoopRunInMode(mode: *const c_void, seconds: f64, return_after_source_handled: u8) -> i32;
}

/// Lets the main thread's run loop handle what is pending (tray clicks), without waiting.
fn pump_main_run_loop() {
    // SAFETY: the constant is a valid CFStringRef for the lifetime of the process, and a zero timeout returns at once.
    unsafe {
        CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.0, 1);
    }
}

/// The window options both variants use: small, not activated, no Dock icon (a tray app).
fn options(visible: bool) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("G0 spike")
            .with_inner_size([800.0, 640.0])
            .with_active(false)
            .with_visible(visible),
        run_and_return: true,
        event_loop_builder: Some(Box::new(|builder| {
            builder.with_activation_policy(ActivationPolicy::Accessory);
        })),
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// V2: run_and_return
// ---------------------------------------------------------------------------------------------------------------------

/// A command for the main thread of V2.
enum Command {
    Up,
}

/// V2's handle: commands go to the main thread, the close goes to the live window through its context.
struct ReturnHost {
    commands: Mutex<mpsc::Sender<Command>>,
    live: Mutex<Option<egui::Context>>,
    probe: Arc<Probe>,
}

impl Host for ReturnHost {
    fn up(&self) {
        // The main thread starts a new `run_native`
        if let Ok(commands) = self.commands.lock() {
            let _ = commands.send(Command::Up);
        }
    }

    fn down(&self) {
        let live = self.live.lock().ok().and_then(|live| live.clone());
        // A live window is closed; with none the Down is already done
        match live {
            Some(ctx) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx.request_repaint();
            }
            None => self.probe.down_done(),
        }
    }
}

/// The app of one V2 run.
struct ReturnApp {
    content: Content,
    probe: Arc<Probe>,
    reported: bool,
}

impl eframe::App for ReturnApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.content.ui(ui);
        // The first frame of this run ends the Up
        if !self.reported {
            self.reported = true;
            self.probe.first_frame();
            ui.ctx().request_repaint();
        }
    }
}

/// One `run_native`: returns when the window is closed.
fn run_window(host: &Arc<ReturnHost>) {
    let for_creator = Arc::clone(host);
    let result = eframe::run_native(
        "G0 spike",
        options(true),
        Box::new(move |cc| {
            // The live context is what `down` closes
            if let Ok(mut live) = for_creator.live.lock() {
                *live = Some(cc.egui_ctx.clone());
            }
            Ok(Box::new(ReturnApp {
                content: Content::new(&cc.egui_ctx),
                probe: Arc::clone(&for_creator.probe),
                reported: false,
            }))
        }),
    );
    // The run is over: nothing is live any more
    if let Ok(mut live) = host.live.lock() {
        *live = None;
    }
    // A failed run is a finding (for example a second event loop refused), not a crash
    if let Err(error) = result {
        host.probe.note(format!("run_native returned an error: {error}"));
    }
    host.probe.down_done();
}

/// Runs V2 on the main thread.
pub fn run_return(
    probe: Arc<Probe>,
    drive: impl FnOnce(Arc<dyn Host>) + Send + 'static,
) -> Result<(), String> {
    let (sender, receiver) = mpsc::channel();
    let host = Arc::new(ReturnHost {
        commands: Mutex::new(sender),
        live: Mutex::new(None),
        probe: Arc::clone(&probe),
    });
    // The tray is created here, on the main thread, before any eframe run exists: the card asks whether that can work
    let for_tray: Arc<dyn Host> = host.clone();
    let shell = shell::install(for_tray);
    // Whether it worked is the answer to the card's question, so it goes into the notes either way
    match &shell {
        Ok(shell) => {
            probe.note(format!(
                "tray installed outside any event loop; hotkey registered: {}",
                shell.hotkey_registered
            ));
            probe.tray_ready();
        }
        Err(error) => probe.note(format!("tray install outside any event loop failed: {error}")),
    }
    let for_driver: Arc<dyn Host> = host.clone();
    std::thread::spawn(move || drive(for_driver));
    // Wait for commands; every wake-up lets the run loop serve the tray, at most twice a second when idle
    loop {
        // A command starts a window; a quiet moment serves the tray; a closed channel ends the loop
        match receiver.recv_timeout(Duration::from_millis(1500)) {
            Ok(Command::Up) => run_window(&host),
            Err(RecvTimeoutError::Timeout) => pump_main_run_loop(),
            // The driver is gone, so the process is ending
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// V4: hide-only (today's design)
// ---------------------------------------------------------------------------------------------------------------------

/// What the driver thread and the hidden window share.
struct HideShared {
    ctx: OnceLock<egui::Context>,
    /// Frames still to be drawn before an Up counts as shown: the first frame after the show command may still be the
    /// hidden window's, so the second one ends the Up (an over-estimate by one frame, never an under-estimate).
    pending_up: AtomicU8,
    pending_down: AtomicBool,
    probe: Arc<Probe>,
}

/// V4's handle.
struct HideHost(Arc<HideShared>);

impl Host for HideHost {
    fn up(&self) {
        self.0.pending_up.store(2, Ordering::SeqCst);
        // The window is shown by a viewport command; the frame after the one that applies it is the first visible one
        if let Some(ctx) = self.0.ctx.get() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.request_repaint();
        }
    }

    fn down(&self) {
        self.0.pending_down.store(true, Ordering::SeqCst);
        // The hide is issued from inside a frame, so one frame is asked for
        if let Some(ctx) = self.0.ctx.get() {
            ctx.request_repaint();
        }
    }
}

/// The app of V4.
struct HideApp {
    shared: Arc<HideShared>,
    content: Content,
    /// Kept alive for the tray and hotkey.
    _shell: Option<shell::Shell>,
}

impl eframe::App for HideApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.content.ui(ui);
        // A Down hides the window and says so; an Up reports the frame it is drawn in
        if self.shared.pending_down.swap(false, Ordering::SeqCst) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.shared.probe.down_done();
        } else if self.shared.pending_up.load(Ordering::SeqCst) > 0 {
            // Another frame is asked for so the counter can reach zero even if nothing else repaints
            let left = self.shared.pending_up.fetch_sub(1, Ordering::SeqCst) - 1;
            ui.ctx().request_repaint();
            // The last frame of the count ends the Up
            if left == 0 {
                self.shared.probe.first_frame();
            }
        }
    }
}

/// Runs V4 on the main thread.
pub fn run_hide(probe: Arc<Probe>, drive: impl FnOnce(Arc<dyn Host>) + Send + 'static) -> Result<(), String> {
    let shared = Arc::new(HideShared {
        ctx: OnceLock::new(),
        pending_up: AtomicU8::new(0),
        pending_down: AtomicBool::new(false),
        probe: Arc::clone(&probe),
    });
    let host: Arc<dyn Host> = Arc::new(HideHost(Arc::clone(&shared)));
    let for_driver = Arc::clone(&host);
    let for_creator = Arc::clone(&shared);
    let probe_for_creator = Arc::clone(&probe);
    let result = eframe::run_native(
        "G0 spike",
        options(false),
        Box::new(move |cc| {
            let _ = for_creator.ctx.set(cc.egui_ctx.clone());
            // The tray is made inside the running loop, as the real app does
            let shell = match shell::install(Arc::clone(&host)) {
                Ok(shell) => {
                    probe_for_creator.note(format!("hotkey registered: {}", shell.hotkey_registered));
                    probe_for_creator.tray_ready();
                    Some(shell)
                }
                Err(error) => {
                    probe_for_creator.note(format!("tray install failed: {error}"));
                    None
                }
            };
            // Today's design builds the window and its fonts at start
            let content = Content::new(&cc.egui_ctx);
            std::thread::spawn(move || drive(for_driver));
            Ok(Box::new(HideApp {
                shared: for_creator,
                content,
                _shell: shell,
            }))
        }),
    );
    result.map_err(|error| error.to_string())
}
