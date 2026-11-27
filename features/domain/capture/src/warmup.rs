//! When to warm the native capture path again. Ported from `$TS apps/desktop/src/main/capture-warmup.ts`: after a
//! resume or unlock the first grab is slow, so a cheap call to the helper is made first (debounced), a helper that
//! just started is always warmed, and a dead helper is restarted with a ping at most every 10 s.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Two wake-ups closer than this are one (resume and unlock arrive together).
pub const REWARM_DEBOUNCE_MS: u64 = 2000;
/// A dead helper is restarted at most this often.
pub const RESPAWN_INTERVAL_MS: u64 = 10_000;

/// The OS family decides which helper calls exist.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WarmPlatform {
    /// `warmCapture` on the native helper.
    Macos,
    /// `ping` on the PowerShell helper, kept out of power throttling.
    Windows,
    /// No native helper.
    Linux,
}

/// What woke the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wake {
    /// The system resumed from sleep.
    Resume,
    /// The screen was unlocked.
    Unlock,
}

/// What the warm-up needs from the app.
pub trait WarmupHost: Send + Sync {
    /// True when capture is usable (permission granted).
    fn enabled(&self) -> bool;
    /// True while a grab is running; warming then would compete with it.
    fn grabbing(&self) -> bool;
    /// Calls `command` on the native helper.
    fn call(&self, command: &str) -> Result<(), String>;
    /// Keeps the helper processes out of power throttling.
    fn no_throttle(&self, pids: &[u32]);
    /// The clock in milliseconds.
    fn now(&self) -> u64;
}

/// The warm-up policy.
pub struct CaptureWarmup {
    platform: WarmPlatform,
    host: Arc<dyn WarmupHost>,
    last_warm: Mutex<Option<u64>>,
    last_respawn: Mutex<Option<u64>>,
}

/// Locks, treating a poisoned lock as usable (the data is a plain value).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl CaptureWarmup {
    /// A warm-up for `platform` over `host`.
    pub fn new(platform: WarmPlatform, host: Arc<dyn WarmupHost>) -> Self {
        Self {
            platform,
            host,
            last_warm: Mutex::new(None),
            last_respawn: Mutex::new(None),
        }
    }

    /// The warm-up command of this OS; `None` when there is nothing to call.
    fn command(&self) -> Option<&'static str> {
        match self.platform {
            WarmPlatform::Macos => Some("warmCapture"),
            WarmPlatform::Windows => Some("ping"),
            WarmPlatform::Linux => None,
        }
    }

    /// Calls the helper; a failure is swallowed (the next real call starts the helper anyway).
    fn call(&self, command: &str) {
        let _ = self.host.call(command);
    }

    /// A wake-up: warm once per burst, never during a grab or without capture permission.
    pub fn rewarm(&self, _wake: Wake) {
        // Nothing to warm, or a grab is running: refused without using up the debounce window.
        if self.command().is_none() || !self.host.enabled() || self.host.grabbing() {
            return;
        }
        let now = self.host.now();
        {
            let mut last = lock(&self.last_warm);
            // A second wake-up of the same burst.
            if last.is_some_and(|at| now.saturating_sub(at) < REWARM_DEBOUNCE_MS) {
                return;
            }
            *last = Some(now);
        }
        // The call goes out only when the platform has a helper command
        if let Some(command) = self.command() {
            self.call(command);
        }
    }

    /// The helper process just started: always warm it (never debounced).
    pub fn warm_started(&self) {
        // Nothing to warm without capture permission or a helper.
        let Some(command) = self.command() else { return };
        // No permission, no warm-up
        if !self.host.enabled() {
            return;
        }
        self.call(command);
        // The Windows helper must not be slowed down by power throttling.
        if self.platform == WarmPlatform::Windows {
            self.host.no_throttle(&[0]);
        }
    }

    /// The helper died: start it again with a ping, at most once per interval.
    pub fn respawn(&self) {
        // Nothing to restart without a helper or permission.
        if self.command().is_none() || !self.host.enabled() {
            return;
        }
        let now = self.host.now();
        {
            let mut last = lock(&self.last_respawn);
            // Too soon after the last restart.
            if last.is_some_and(|at| now.saturating_sub(at) < RESPAWN_INTERVAL_MS) {
                return;
            }
            *last = Some(now);
        }
        self.call("ping");
    }
}
