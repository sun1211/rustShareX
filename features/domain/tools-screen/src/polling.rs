//! Runs the mouse highlighter's poll on a thread and hands its frames to the windows' hub.
//!
//! Original: the 60 frames a second timer of `MouseHighlighterService`.

use crate::highlighter::{HIGHLIGHT_FRAME_MS, HighlighterEnv, MouseHighlighterService, MouseSample};
use crate::host::ScreenToolsHub;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use sx_tools_data::mouse_highlighter::{DrawCommand, HighlighterOptions};

/// What only the OS and the settings can tell.
pub trait HighlighterBackend: Send + Sync {
    /// The stored options.
    fn options(&self) -> HighlighterOptions;
    /// The mouse now; `None` when it cannot be read.
    fn read_mouse(&self) -> Option<MouseSample>;
    /// Whether button state is available.
    fn has_buttons(&self) -> bool;
    /// The display the overlay covers: left, top, width, height in screen points.
    fn area(&self) -> (f32, f32, f32, f32);
    /// Checks that mouse access works; the reason when the OS refuses.
    fn check(&self) -> Result<(), String>;
}

struct PollingEnv {
    backend: Arc<dyn HighlighterBackend>,
    hub: ScreenToolsHub,
    service: OnceLock<MouseHighlighterService>,
    stop: Mutex<Option<Arc<AtomicBool>>>,
    clock: Instant,
}

impl HighlighterEnv for PollingEnv {
    fn options(&self) -> HighlighterOptions {
        self.backend.options()
    }

    fn read_mouse(&self) -> Option<MouseSample> {
        self.backend.read_mouse()
    }

    fn has_buttons(&self) -> bool {
        self.backend.has_buttons()
    }

    fn start_poll(&self) -> Result<(), String> {
        // The OS may refuse mouse access
        self.backend.check()?;
        // The overlay covers the display as it is now
        self.hub.set_overlay_area(self.backend.area());
        // Polling needs the service the host attached
        let Some(service) = self.service.get().cloned() else {
            // Nothing to poll yet
            return Err("the highlighter is not ready".to_owned());
        };
        let flag = Arc::new(AtomicBool::new(false));
        *self.stop.lock().unwrap_or_else(PoisonError::into_inner) = Some(flag.clone());
        let clock = self.clock;
        // The poll runs until the flag is set
        std::thread::spawn(move || {
            // Sample the mouse once per frame until stopped
            while !flag.load(Ordering::Relaxed) {
                service.tick(clock.elapsed().as_secs_f64() * 1000.0);
                std::thread::sleep(Duration::from_secs_f64(HIGHLIGHT_FRAME_MS / 1000.0));
            }
        });
        Ok(())
    }

    fn stop_poll(&self) {
        // A poll that was never started has nothing to stop
        if let Some(flag) = self.stop.lock().unwrap_or_else(PoisonError::into_inner).take() {
            flag.store(true, Ordering::Relaxed);
        }
    }

    fn render(&self, commands: &[DrawCommand]) {
        self.hub.set_highlights(commands.to_vec());
    }

    fn on_error(&self, message: &str) {
        self.hub.set_highlighter_error(Some(message.to_owned()));
    }

    fn on_change(&self) {
        self.hub.wake();
    }
}

/// A highlighter whose poll runs on a thread and whose frames go to `hub`.
pub fn polling_highlighter(
    backend: Arc<dyn HighlighterBackend>,
    hub: ScreenToolsHub,
) -> MouseHighlighterService {
    // The overlay's area is read when the highlighter starts, not here: asking for it lists the displays (plan v6 card S2)
    let env = Arc::new(PollingEnv {
        backend,
        hub,
        service: OnceLock::new(),
        stop: Mutex::new(None),
        clock: Instant::now(),
    });
    let service = MouseHighlighterService::new(env.clone());
    // The poll needs the service it belongs to, which needed the environment first
    let _ = env.service.set(service.clone());
    service
}
