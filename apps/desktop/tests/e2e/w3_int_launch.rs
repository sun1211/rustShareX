//! Port of `$TS` `apps/desktop/e2e/w3-int-launch.test.ts` (FS-18-09): command lines forwarded while the settings reload run once
//! the launch router is released. The Rust app has no launch router hold (pause / resume) control hook yet.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// Covers: [FS-18-09] run once the reload ends (exactly once), and are dropped when it takes longer than 5 s
#[test]
#[ignore = "needs a launch router pause / resume control hook and the forwarded `-PrintScreen` job: B-51"]
fn run_once_the_reload_ends_exactly_once_and_are_dropped_when_it_takes_longer_than_5_s() {
    panic!("not ported yet: see the ignore reason");
}
