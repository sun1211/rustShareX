//! The UI stack exists only while a window is wanted (plan v6 design B, card R-02 of revision 6; contract RC4).
//!
//! Spec: card R-02: "e2e counter of live UI objects equals 0 in Down; written red first on the current host, green after U-19".
//! The counter is the gauge `live_ui_objects` of `app.counters`: the native windows the shell has created and not released, each
//! with its GPU surface, the root window included. In the state Down (a tray-only app, nothing on screen wanted) it is 0. The host
//! of today (eframe) creates its root window, `Main`, at start and keeps it for the whole life of the process, so the case is red
//! by construction until the lifecycle card U-19 lets the host go down: it names a state the current host cannot reach.
//! Run: `cargo xtask e2e --suite ui_lifecycle`; the known FAIL: `cargo test --test ui_lifecycle -- --ignored --exact <name>`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{app_counters, when_idle};
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// A silent start with the tray: the state Down of the lifecycle once the host can be there.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        args: vec!["-silent".to_owned()],
        seed: vec![(
            "ApplicationConfig.json".to_owned(),
            r#"{"ShowTray": true}"#.to_owned(),
        )],
        // The hidden root window of today's host keeps drawing at start, which a settle would call busy
        busy_windows: vec!["main".to_owned()],
        ..SessionOptions::default()
    }
}

/// Covers: [R-02] [RC4] a tray-only app that nothing wants on screen holds no UI object (windows, surfaces, contexts).
#[test]
#[ignore = "known FAIL, card U-19 (the lifecycle) is not built: today's host keeps its root window; run it with `-- --ignored --exact a_tray_only_app_holds_no_ui_object`"]
fn a_tray_only_app_holds_no_ui_object() {
    run_test(&APP, &options(), "ui_lifecycle", "down", |s| {
        when_idle(&mut s.client)?;
        // The start-up work is over and the UI had time to go down
        std::thread::sleep(Duration::from_secs(5));
        let counters = app_counters(&mut s.client)?;
        let live = counters
            .get("live_ui_objects")
            .copied()
            .ok_or_else(|| format!("`live_ui_objects` is not listed: {counters:?}"))?;
        // Down holds nothing
        if live != 0 {
            return Err(format!(
                "{live} UI objects are alive in a tray-only app; the state Down holds none"
            ));
        }
        Ok(())
    })
    .unwrap();
}
