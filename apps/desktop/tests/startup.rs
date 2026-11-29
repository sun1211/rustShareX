//! Start-up order and single-instance behaviour (plan B-4), on the real catalog with native files and no GUI.
//!
//! Covers: [F-APP-10] [F-APP-11]

#![allow(clippy::expect_used, clippy::unwrap_used)]

use serde_json::json;
use sharex_desktop::compose::{compose, current_os, machine_capabilities};
use sharex_desktop::config::parse;
use sharex_desktop::logging::Logger;
use sharex_desktop::startup;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;
use sx_catalog::capabilities::rows;
use sx_contracts::capabilities::Capability;
use sx_contracts::origin::Origin;
use sx_contracts::os::Os;
use sx_feature_recording::ffmpeg::source::Arch;
use sx_kernel::Request;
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

/// The capability rows of this machine, as the app sends them to the jobs feature.
fn machine_rows() -> Vec<Capability> {
    rows(&machine_capabilities(current_os(), Arch::Arm64, &|_| None))
}

/// The rows of a Linux session on Wayland: no global hotkeys and no region overlay.
fn wayland_rows() -> Vec<Capability> {
    let wayland = |key: &str| (key == "WAYLAND_DISPLAY").then(|| "wayland-0".to_owned());
    rows(&machine_capabilities(Os::Linux, Arch::X64, &wayland))
}

#[test]
fn startup_commands_run_in_the_documented_order_and_succeed() {
    // Criterion: the capability table first, pending marks (when a job still has none) before the settings load,
    // settings load before hotkeys, recovery scan last, every step ok
    let personal = scratch("order");
    let mut composed = composed(&personal);
    let log = Logger::new(None);
    // Run the whole start-up on the real catalog
    let results = startup::run(
        &mut composed.dispatcher,
        &parse(&[]).options,
        &machine_rows(),
        &log,
    );
    let ids: Vec<&str> = results.iter().map(|r| r.id.as_str()).collect();
    let position = |id: &str| ids.iter().position(|i| *i == id).expect(id);
    // The jobs know the platform before anything else, hence before the settings load and the hotkeys
    assert_eq!(ids.first().copied(), Some("jobs.configure"));
    // Pending marks come before the settings load; none are sent while every job has a handler (`PENDING` is empty)
    assert_eq!(
        ids.contains(&"jobs.mark_pending"),
        !sx_catalog::PENDING.is_empty(),
        "one mark per pending card"
    );
    // Marks that exist come before the settings load
    if ids.contains(&"jobs.mark_pending") {
        assert!(position("jobs.mark_pending") < position("settings.load"));
    }
    // Settings load before hotkeys
    assert!(position("settings.load") < position("hotkeys.settings"));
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
    let results = startup::run(
        &mut composed.dispatcher,
        &options,
        &machine_rows(),
        &Logger::new(None),
    );
    assert!(results.iter().all(|r| r.ok));
    let _ = std::fs::remove_dir_all(&personal);
}

/// What the jobs feature's gate says: whether it was given a table and which jobs it refuses.
fn jobs_gate(composed: &mut sharex_desktop::compose::Composed) -> serde_json::Value {
    let refused = composed
        .dispatcher
        .dispatch(Request::new("jobs.unsupported", Origin::Control).params(json!(null)))
        .expect("jobs.unsupported runs")
        .output;
    serde_json::to_value(refused).expect("the answer serialises")
}

/// Covers: [FS-04-03] [F-APP-10]
/// Ports: `$TS apps/desktop/src/main/create-services.ts` `createJobService({ settings, capabilities, log })`
#[test]
fn startup_gives_the_jobs_feature_the_capability_table_before_anything_else() {
    // Criterion: the first start-up step is `jobs.configure`, it succeeds, and the gate is on afterwards
    let personal = scratch("capabilities");
    let mut composed = composed(&personal);
    // Edge: before start-up nothing is configured, so no job is gated
    assert_eq!(jobs_gate(&mut composed)["configured"], false);
    let rows = machine_rows();
    let results = startup::run(
        &mut composed.dispatcher,
        &parse(&[]).options,
        &rows,
        &Logger::new(None),
    );
    // The table reaches the jobs feature first, so the hotkeys registered later already run behind the gate
    assert_eq!(results[0].id, "jobs.configure");
    assert!(results[0].ok, "jobs.configure failed");
    let gate = jobs_gate(&mut composed);
    assert_eq!(gate["configured"], true);
    // This machine's own table refuses none of the 81 jobs (the macOS table supports what the native backends offer)
    if cfg!(target_os = "macos") {
        assert_eq!(gate["unsupported"], json!([]), "{gate}");
    }
    // The table the app sends is a real one, not an empty stand-in (an empty table would refuse every job)
    assert!(rows.len() > 30, "a table with {} rows is no table", rows.len());
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [FS-04-03]
/// Failure path: a platform that cannot run a job gets it refused, with the missing feature named.
#[test]
fn a_table_without_global_hotkeys_refuses_the_jobs_that_need_them() {
    let personal = scratch("wayland");
    let mut composed = composed(&personal);
    startup::run(
        &mut composed.dispatcher,
        &parse(&[]).options,
        &wayland_rows(),
        &Logger::new(None),
    );
    // 1. The gate lists DisableHotkeys with its missing feature
    let gate = jobs_gate(&mut composed);
    let refused = gate["unsupported"].as_array().expect("a list").clone();
    assert!(
        refused
            .iter()
            .any(|e| e["job"] == "DisableHotkeys" && e["feature"] == "hotkeys.global"),
        "{gate}"
    );
    // 2. The job itself is refused the same way, and nothing was dispatched
    let out = composed
        .dispatcher
        .dispatch(Request::new("jobs.run", Origin::Control).params(json!({ "job": "DisableHotkeys" })))
        .expect("jobs.run answers")
        .output;
    let out = serde_json::to_value(out).expect("the answer serialises");
    assert_eq!(out["status"], "rejected", "{out}");
    assert_eq!(out["missing"], "hotkeys.global");
    // 3. A job that needs nothing of the platform still runs
    let ok = composed
        .dispatcher
        .dispatch(Request::new("jobs.run", Origin::Control).params(json!({ "job": "MonitorTest" })))
        .expect("jobs.run answers")
        .output;
    assert_eq!(
        serde_json::to_value(ok).expect("serialises")["status"],
        "dispatched"
    );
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
