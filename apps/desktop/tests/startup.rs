//! Start-up order and single-instance behaviour (plan B-4), on the real catalog with native files and no GUI.
//!
//! Covers: [F-APP-10] [F-APP-11]

#![allow(clippy::expect_used, clippy::unwrap_used)]

use sharex_desktop::compose::compose;
use sharex_desktop::config::parse;
use sharex_desktop::logging::Logger;
use sharex_desktop::startup;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;
use sx_platform::bundle::Platform;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::paths::NativePaths;
use sx_platform::native::shell::single_instance::NativeSingleInstance;
use sx_platform::single_instance::{InstanceRole, SingleInstance};

/// A fresh empty folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sharex-desktop-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch");
    dir
}

/// The catalog on native files with every other service unsupported.
fn composed(personal: &std::path::Path) -> sharex_desktop::compose::Composed {
    let platform = Platform::unsupported(Arc::new(NativeFileSystem), Arc::new(NativePaths::detect()));
    compose(platform, personal, &|_| None).expect("compose")
}

#[test]
fn startup_commands_run_in_the_documented_order_and_succeed() {
    // Criterion: pending marks first, settings load before hotkeys, recovery scan last, every step ok
    let personal = scratch("order");
    let mut composed = composed(&personal);
    let log = Logger::new(None);
    // Run the whole start-up on the real catalog
    let results = startup::run(&mut composed.dispatcher, &parse(&[]).options, &log);
    let ids: Vec<&str> = results.iter().map(|r| r.id.as_str()).collect();
    let position = |id: &str| ids.iter().position(|i| *i == id).expect(id);
    // Settings load before hotkeys, pending marks before both
    assert!(position("jobs.mark_pending") < position("settings.load"));
    assert!(position("settings.load") < position("hotkeys.settings"));
    assert!(position("hotkeys.settings") < position("hotkeys.update"));
    // The scan is last
    assert_eq!(ids.last().copied(), Some("recovery.scan"));
    // No step may fail on a fresh folder
    let failed: Vec<&str> = results.iter().filter(|r| !r.ok).map(|r| r.id.as_str()).collect();
    assert!(
        failed.is_empty(),
        "failed steps: {failed:?}; log: {:?}",
        log.lines()
    );
    let _ = std::fs::remove_dir_all(&personal);
}

#[test]
fn no_hotkeys_flag_reaches_the_hotkey_options() {
    // Edge: `-NoHotkeys` still runs every step
    let personal = scratch("nohotkeys");
    let mut composed = composed(&personal);
    let options = parse(&["-NoHotkeys".to_owned()]).options;
    assert!(options.no_hotkeys);
    let results = startup::run(&mut composed.dispatcher, &options, &Logger::new(None));
    assert!(results.iter().all(|r| r.ok));
    let _ = std::fs::remove_dir_all(&personal);
}

#[test]
fn second_instance_forwards_its_arguments_to_the_first() {
    // Criterion: the first launch is primary, the second is secondary and its args arrive at the first
    let dir = scratch("single");
    let first = NativeSingleInstance::new(&dir, "sharex-test");
    assert_eq!(first.acquire().expect("acquire"), InstanceRole::Primary);
    let (tx, rx) = mpsc::channel();
    // The first instance reports what it receives through the channel
    first
        .set_receiver(Box::new(move |args| {
            let _ = tx.send(args);
        }))
        .expect("receiver");
    // The second launch cannot take the guard
    let second = NativeSingleInstance::new(&dir, "sharex-test");
    assert_eq!(second.acquire().expect("acquire"), InstanceRole::Secondary);
    second.forward(vec!["-silent".to_owned()]).expect("forward");
    // The arguments arrive unchanged
    let received = rx.recv_timeout(Duration::from_secs(5)).expect("forwarded args");
    assert_eq!(received, vec!["-silent".to_owned()]);
    // Release and clean up
    let _ = first.release();
    let _ = std::fs::remove_dir_all(&dir);
}
