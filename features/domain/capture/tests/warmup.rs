//! When the capture path is warmed again. Ported from `$TS` `apps/desktop/test/capture-warmup.test.ts`: the helper
//! calls are recorded and the clock is set by hand.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use sx_feature_capture::warmup::{CaptureWarmup, Wake, WarmPlatform, WarmupHost};

/// A host whose answers the test changes between events and whose calls are recorded.
#[derive(Default)]
struct Host {
    time: AtomicU64,
    enabled: AtomicBool,
    grabbing: AtomicBool,
    calls: Mutex<Vec<String>>,
    throttle: Mutex<Vec<Vec<u32>>>,
    // Every call fails, like a helper that is gone.
    broken: AtomicBool,
}

impl WarmupHost for Host {
    fn enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }
    fn grabbing(&self) -> bool {
        self.grabbing.load(Ordering::SeqCst)
    }
    fn call(&self, command: &str) -> Result<(), String> {
        self.calls.lock().unwrap().push(command.to_owned());
        // A gone helper rejects the call.
        if self.broken.load(Ordering::SeqCst) {
            return Err("The native helper exited".to_owned());
        }
        Ok(())
    }
    fn no_throttle(&self, pids: &[u32]) {
        self.throttle.lock().unwrap().push(pids.to_vec());
    }
    fn now(&self) -> u64 {
        self.time.load(Ordering::SeqCst)
    }
}

/// A warm-up over the recording host, enabled.
fn setup(platform: WarmPlatform) -> (CaptureWarmup, Arc<Host>) {
    let host = Arc::new(Host::default());
    host.enabled.store(true, Ordering::SeqCst);
    let shared: Arc<dyn WarmupHost> = host.clone();
    (CaptureWarmup::new(platform, shared), host)
}

impl Host {
    /// Moves the clock to `ms`.
    fn at(&self, ms: u64) {
        self.time.store(ms, Ordering::SeqCst);
    }

    /// The commands called so far.
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

/// Covers: [F-APP-01] [PS-06]
/// Ports: R5-10 capture-warmup#1
#[test]
fn a_wake_up_warms_the_capture_path_once_even_when_resume_and_unlock_arrive_together_a_later_one_warms_again()
{
    // Resume at 0 s, unlock at 0.8 s (one wake-up), another resume at 5 s.
    let (warmup, host) = setup(WarmPlatform::Macos);
    warmup.rewarm(Wake::Resume);
    host.at(800);
    warmup.rewarm(Wake::Unlock);
    assert_eq!(host.calls(), ["warmCapture"]);
    host.at(5000);
    warmup.rewarm(Wake::Resume);
    assert_eq!(host.calls(), ["warmCapture", "warmCapture"]);
}

/// Covers: [F-APP-01] [PS-06]
/// Ports: R5-10 capture-warmup#2
#[test]
fn never_while_a_grab_is_running_and_never_where_there_is_nothing_to_warm() {
    // A grab in flight, then permission missing.
    let (warmup, host) = setup(WarmPlatform::Macos);
    host.grabbing.store(true, Ordering::SeqCst);
    warmup.rewarm(Wake::Resume);
    host.grabbing.store(false, Ordering::SeqCst);
    host.enabled.store(false, Ordering::SeqCst);
    host.at(10_000);
    warmup.rewarm(Wake::Unlock);
    warmup.warm_started();
    assert!(host.calls().is_empty());
    // 1. A refused wake-up does not use up the debounce window: once the grab is over the next one warms.
    host.enabled.store(true, Ordering::SeqCst);
    warmup.rewarm(Wake::Resume);
    assert_eq!(host.calls(), ["warmCapture"]);
}

/// Covers: [F-APP-01] [PS-06]
/// Ports: R5-10 capture-warmup#3
#[test]
fn a_helper_process_that_just_started_is_always_warmed_whatever_happened_a_moment_ago() {
    // A wake-up warm-up, then the helper restarts 100 ms later.
    let (warmup, host) = setup(WarmPlatform::Macos);
    warmup.rewarm(Wake::Resume);
    host.at(100);
    warmup.warm_started();
    assert_eq!(host.calls(), ["warmCapture", "warmCapture"]);
}

/// Covers: [F-APP-01] [PS-06]
/// Ports: R5-10 capture-warmup#4
#[test]
fn windows_pings_the_powershell_helper_and_keeps_the_helper_out_of_power_throttling() {
    // The helper restarted on Windows.
    let (warmup, host) = setup(WarmPlatform::Windows);
    warmup.warm_started();
    assert_eq!(host.calls(), ["ping"]);
    assert_eq!(*host.throttle.lock().unwrap(), [vec![0]]);
    // Linux has no native helper: nothing.
    let (linux, host) = setup(WarmPlatform::Linux);
    linux.warm_started();
    linux.rewarm(Wake::Resume);
    assert!(host.calls().is_empty());
}

/// Covers: [F-APP-01] [PS-06]
/// Ports: R5-10 capture-warmup#5
#[test]
fn a_helper_that_died_is_started_again_with_a_ping_at_most_once_in_ten_seconds() {
    // Five deaths in 4 s, then one at 11 s; then permission lost.
    let (warmup, host) = setup(WarmPlatform::Macos);
    // Five deaths, 0.8 s apart.
    for i in 0..5 {
        warmup.respawn();
        host.at(800 * (i + 1));
    }
    assert_eq!(host.calls(), ["ping"]);
    host.at(11_000);
    warmup.respawn();
    assert_eq!(host.calls(), ["ping", "ping"]);
    host.enabled.store(false, Ordering::SeqCst);
    host.at(30_000);
    warmup.respawn();
    assert_eq!(host.calls().len(), 2);
}

/// Covers: [F-APP-01] [PS-06]
/// Ports: R5-10 capture-warmup#6
#[test]
fn a_failing_helper_call_is_swallowed_the_next_real_call_starts_the_helper() {
    // The warm-up command is rejected every time.
    let (warmup, host) = setup(WarmPlatform::Macos);
    host.broken.store(true, Ordering::SeqCst);
    warmup.rewarm(Wake::Resume);
    warmup.warm_started();
    warmup.respawn();
    // Every call was made and none of the rejections escaped.
    assert_eq!(host.calls(), ["warmCapture", "warmCapture", "ping"]);
}
