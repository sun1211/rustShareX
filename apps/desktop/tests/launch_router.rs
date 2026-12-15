//! The forwarded-launch queue (`$TS` `app-service.test.ts` "command router: forwarded launches", F-APP-03, FS-01-04, FS-18-09).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sharex_desktop::launch_router::{LaunchRouter, READY_TIMEOUT, Taken};
use std::time::{Duration, Instant};

fn line(text: &str) -> Vec<String> {
    vec![text.to_owned()]
}

/// Covers: [FS-01-04] a launch runs at once when the app is ready
/// Ported: $TS app-service.test.ts "runs a launch at once when the app is ready"
#[test]
fn a_launch_runs_at_once_when_the_app_is_ready() {
    // 1. Ready first, then a launch arrives
    let start = Instant::now();
    let mut router = LaunchRouter::default();
    router.mark_ready();
    router.receive(line("-RectangleRegion"), start);
    assert_eq!(
        router.take(start),
        Taken {
            run: vec![line("-RectangleRegion")],
            dropped: 0
        }
    );
}

/// Covers: [F-APP-03] launches received during start-up wait and run in order once the app is ready
/// Ported: $TS app-service.test.ts "holds launches received during startup and runs them in order once ready"
#[test]
fn launches_received_during_start_up_run_in_order_once_ready() {
    let start = Instant::now();
    let mut router = LaunchRouter::default();
    router.receive(line("-a"), start);
    router.receive(line("-b"), start);
    // Not ready yet: nothing runs and nothing is dropped
    assert_eq!(router.take(start), Taken::default());
    // Ready within the limit: both run, in order
    let later = start + Duration::from_millis(1000);
    router.mark_ready();
    let taken = router.take(later);
    assert_eq!(taken.run, vec![line("-a"), line("-b")]);
    assert_eq!(taken.dropped, 0);
    // They ran once: a later look finds nothing, even long after the limit
    assert_eq!(router.take(later + Duration::from_secs(10)), Taken::default());
}

/// Covers: [F-APP-03][FS-18-09] a launch is dropped when the app is not ready within 5 seconds, and readiness later does not bring it back
/// Ported: $TS app-service.test.ts "drops a launch (with a log line) when the app is not ready within 5 seconds"
#[test]
fn a_launch_is_dropped_when_the_app_is_not_ready_within_five_seconds() {
    let start = Instant::now();
    let mut router = LaunchRouter::default();
    router.receive(line("-late"), start);
    // Just under the limit it still waits
    assert_eq!(
        router.take(start + READY_TIMEOUT - Duration::from_millis(1)),
        Taken::default()
    );
    // At the limit it is dropped (the caller logs it)
    assert_eq!(
        router.take(start + READY_TIMEOUT),
        Taken {
            run: Vec::new(),
            dropped: 1
        }
    );
    // Readiness afterwards runs nothing
    router.mark_ready();
    assert_eq!(router.take(start + READY_TIMEOUT), Taken::default());
}

/// Covers: [F-APP-03][FS-18-09] a launch received during a settings reload waits and runs after it
/// Ported: $TS app-service.test.ts "pauses during a settings reload and resumes afterwards"
#[test]
fn a_launch_received_during_a_settings_reload_runs_after_it() {
    let start = Instant::now();
    let mut router = LaunchRouter::default();
    router.mark_ready();
    router.pause();
    router.receive(line("-during"), start);
    // Paused: nothing runs
    assert_eq!(router.take(start), Taken::default());
    router.resume();
    assert_eq!(router.take(start).run, vec![line("-during")]);
}

/// Covers: [F-APP-03] a launch that arrived when the app could run it is never dropped, however late the queue is read
#[test]
fn a_launch_that_needed_no_wait_is_not_dropped_by_a_late_read() {
    let start = Instant::now();
    let mut router = LaunchRouter::default();
    router.mark_ready();
    router.receive(line("-now"), start);
    // The window thread was busy for ten seconds before it looked at the queue
    assert_eq!(
        router.take(start + Duration::from_secs(10)),
        Taken {
            run: vec![line("-now")],
            dropped: 0
        }
    );
}
