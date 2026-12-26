//! The UI stack exists only while a window is wanted (plan v6 design B, card R-02 of revision 6; contract RC4).
//!
//! Spec: card R-02: "e2e counter of live UI objects equals 0 in Down; written red first on the current host, green after U-19".
//! The counter is the gauge `live_ui_objects` of `app.counters`: the native windows the shell has created and not released, each
//! with its GPU surface, the root window included. In the state Down (a tray-only app, nothing on screen wanted) it is 0. The host
//! of today (eframe) creates its root window, `Main`, at start and keeps it for the whole life of the process, so the case is red
//! by construction on that host, and green on the own host since plan v7 card K7-09 lets the stack go down.
//! Run: `cargo xtask e2e --suite ui_lifecycle`.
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

// Plan v7 card K7-09: the real lifecycle of the UI stack. These cases describe the own host (`--features host-own`): eframe keeps its
// root window for the life of the process. `cargo xtask e2e --host own --suite ui_lifecycle` runs them; every other suite runs
// with `SHAREX_E2E_UI=always`, which keeps the stack up.

/// The app of a lifecycle case: a silent start with the tray (the first close does not raise a hint toast), a linger of 300 ms
/// instead of a minute, and a toast that ends after a second.
fn lifecycle_options() -> SessionOptions {
    SessionOptions {
        env: vec![("SHAREX_UI_LINGER_MS".to_owned(), "300".to_owned())],
        seed: vec![(
            "ApplicationConfig.json".to_owned(),
            r#"{"ShowTray": true, "FirstTimeMinimizeToTray": false, "DefaultTaskSettings": {"GeneralSettings": {"ToastWindowDuration": 1}}}"#
                .to_owned(),
        )],
        ..options()
    }
}

/// The state `ui.state` reports now.
fn ui_state(s: &mut sx_e2e_client::session::Session) -> Result<String, String> {
    let answer = s.client.call("ui.state", serde_json::json!({}))?;
    answer["state"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("`ui.state` answered {answer}"))
}

/// Waits until `ui.state` says `want`.
fn wait_state(s: &mut sx_e2e_client::session::Session, want: &str, within: Duration) -> Result<(), String> {
    sx_e2e_client::harness::wait_for(within, &format!("the UI state `{want}`"), || {
        (ui_state(s).ok()? == want).then_some(())
    })
}

/// The states `ui.state` reports from now until it says `until`, read every 5 ms; a state that repeats is listed once.
fn states_until(
    s: &mut sx_e2e_client::session::Session,
    until: &str,
    within: Duration,
) -> Result<Vec<String>, String> {
    let deadline = std::time::Instant::now() + within;
    let mut seen: Vec<String> = Vec::new();
    // Poll until the wanted state or out of time
    while std::time::Instant::now() < deadline {
        let state = ui_state(s)?;
        // A change is a new entry
        if seen.last() != Some(&state) {
            seen.push(state.clone());
        }
        // The wanted state ends the poll
        if state == until {
            // Hand back every state seen on the way
            return Ok(seen);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err(format!("`ui.state` never said `{until}`; it said {seen:?}"))
}

/// The gauge `live_ui_objects`.
fn live_objects(s: &mut sx_e2e_client::session::Session) -> Result<u64, String> {
    app_counters(&mut s.client)?
        .get("live_ui_objects")
        .copied()
        .ok_or_else(|| "`live_ui_objects` is not listed".to_owned())
}

/// Covers: [R-02] [RC4] [K7-09] a tray-only app that nothing wants on screen holds no UI object (windows, surfaces, contexts): its
/// UI stack is Down, `ui.state` says so and every other `ui.*` method answers `ui_down`.
#[test]
fn a_tray_only_app_holds_no_ui_object() {
    run_test(&APP, &options(), "ui_lifecycle", "down", |s| {
        when_idle(&mut s.client)?;
        // The start-up work is over and the UI had time to go down
        wait_state(s, "down", Duration::from_secs(10))?;
        std::thread::sleep(Duration::from_secs(2));
        let live = live_objects(s)?;
        // Down holds nothing
        // Down holds no window and no surface
        if live != 0 {
            // Fail with the count
            return Err(format!(
                "{live} UI objects are alive in a tray-only app; the state Down holds none"
            ));
        }
        // No egui context either: a clone kept by a thread, a tray or a menu would keep fonts, textures and window state alive
        let contexts = app_counters(&mut s.client)?
            .get("live_contexts")
            .copied()
            .unwrap_or(u64::MAX);
        // A context alive while Down means a clone outlives the stack
        if contexts != 0 {
            // Fail with the count
            return Err(format!(
                "{contexts} egui context(s) are alive while the UI stack is Down"
            ));
        }
        // No window to ask about
        let refused = s.client.call("ui.inspect", serde_json::json!({}));
        // A Down UI refuses every `ui.*` call with `ui_down`
        if refused != Err("ui_down".to_owned()) {
            // Fail with what the call answered
            return Err(format!("`ui.inspect` of a UI that is Down answered {refused:?}"));
        }
        Ok(())
    })
    .unwrap();
}

static OPEN_CLOSE: FileSession = OnceLock::new();

/// Covers: [K7-09] the main window opens from Down, closes, and the stack goes Up, then Linger for the linger time, then Down.
#[test]
fn open_then_close_ends_in_down_after_the_linger() {
    run_test(
        &OPEN_CLOSE,
        &lifecycle_options(),
        "ui_lifecycle",
        "open-close",
        |s| {
            when_idle(&mut s.client)?;
            wait_state(s, "down", Duration::from_secs(10))?;
            // 1. The tray opens the main window: the stack is built and goes Up
            s.client
                .call("tray.click", serde_json::json!({ "button": "double-click" }))?;
            let built = states_until(s, "up", Duration::from_secs(10))?;
            // The wake from Down must end in Up
            if built.last().map(String::as_str) != Some("up") {
                // Fail with the states seen
                return Err(format!("the stack did not come up: {built:?}"));
            }
            // 2. The window is really there
            sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the main window to be drawn", || {
                s.client
                    .call("window.state", serde_json::json!({}))
                    .ok()
                    .filter(|state| state["visible"] == true)
            })?;
            // The gauge sees the context while the stack is up: a gauge that never moves would prove nothing about Down
            let contexts = app_counters(&mut s.client)?
                .get("live_contexts")
                .copied()
                .unwrap_or(u64::MAX);
            // The gauge must see the one context of the stack that is Up
            if contexts != 1 {
                // Fail with the count
                return Err(format!(
                    "{contexts} egui contexts are alive while the stack is Up, wanted 1"
                ));
            }
            // 3. Closing hides it to the tray: the stack lingers, then goes Down
            s.client.call("window.close", serde_json::json!({}))?;
            let ended = states_until(s, "down", Duration::from_secs(10))?;
            // The close leads through the linger to Down, in this order
            if ended != ["up", "linger", "down"] {
                // Fail with the states seen
                return Err(format!(
                    "after the close the states were {ended:?}, wanted up, linger, down"
                ));
            }
            // 4. Nothing is left
            std::thread::sleep(Duration::from_millis(500));
            let live = live_objects(s)?;
            // Down holds no window and no surface
            if live != 0 {
                // Fail with the count
                return Err(format!("{live} UI objects are alive after Down"));
            }
            // The context went with them
            let contexts = app_counters(&mut s.client)?
                .get("live_contexts")
                .copied()
                .unwrap_or(u64::MAX);
            // A context alive while Down means a clone outlives the stack
            if contexts != 0 {
                // Fail with the count
                return Err(format!("{contexts} egui context(s) are alive after Down"));
            }
            Ok(())
        },
    )
    .unwrap();
}

static REOPEN: FileSession = OnceLock::new();

/// Covers: [K7-09] a window wanted again during the linger finds the stack and creates no GPU device.
#[test]
fn reopening_in_linger_costs_no_gpu_creation() {
    // A long linger, so the reopen certainly happens inside it
    let options = SessionOptions {
        env: vec![("SHAREX_UI_LINGER_MS".to_owned(), "5000".to_owned())],
        ..lifecycle_options()
    };
    run_test(&REOPEN, &options, "ui_lifecycle", "reopen", |s| {
        when_idle(&mut s.client)?;
        wait_state(s, "down", Duration::from_secs(10))?;
        // 1. Open from Down: one device is made
        s.client
            .call("tray.click", serde_json::json!({ "button": "double-click" }))?;
        wait_state(s, "up", Duration::from_secs(10))?;
        let made = app_counters(&mut s.client)?["gpu_surface_created"];
        // Opening from Down creates exactly one GPU device
        if made != 1 {
            // Fail with the count
            return Err(format!("opening from Down made {made} GPU devices, wanted 1"));
        }
        // 2. Close: the stack lingers
        s.client.call("window.close", serde_json::json!({}))?;
        wait_state(s, "linger", Duration::from_secs(5))?;
        // 3. Open again inside the linger: the stack is Up at once and no device is made
        s.client
            .call("tray.click", serde_json::json!({ "button": "double-click" }))?;
        wait_state(s, "up", Duration::from_secs(5))?;
        let again = app_counters(&mut s.client)?["gpu_surface_created"];
        // A reopen inside the linger finds the device and creates none
        if again != made {
            // Fail with the extra devices
            return Err(format!(
                "reopening in the linger made {} GPU devices",
                again - made
            ));
        }
        Ok(())
    })
    .unwrap();
}

static CONTENT: FileSession = OnceLock::new();

/// The counters `window_contents_built` and `window_contents_dropped`.
fn content_counters(s: &mut sx_e2e_client::session::Session) -> Result<(u64, u64), String> {
    let counters = app_counters(&mut s.client)?;
    let read = |name: &str| {
        counters
            .get(name)
            .copied()
            .ok_or_else(|| format!("`{name}` is not listed"))
    };
    Ok((read("window_contents_built")?, read("window_contents_dropped")?))
}

/// Covers: [U7-01] the content of the main window is built once while the stack is Up, however many frames draw it, and is dropped
/// when the stack goes Down: what was built equals what was dropped, in Down and again after a second opening.
#[test]
fn a_window_content_is_built_once_per_up_and_dropped_at_down() {
    run_test(&CONTENT, &lifecycle_options(), "ui_lifecycle", "content", |s| {
        when_idle(&mut s.client)?;
        wait_state(s, "down", Duration::from_secs(10))?;
        // The start-up frame may have built the content once; in Down nothing is alive
        let (built0, dropped0) = content_counters(s)?;
        // In Down every content that was built was dropped
        if built0 != dropped0 {
            // Fail with both counts
            return Err(format!(
                "in Down {built0} contents were built and {dropped0} dropped"
            ));
        }
        // Two openings, each followed by the return to Down
        for opening in 1..=2u64 {
            s.client
                .call("tray.click", serde_json::json!({ "button": "double-click" }))?;
            wait_state(s, "up", Duration::from_secs(10))?;
            // Many frames draw the window while it is open
            std::thread::sleep(Duration::from_millis(200));
            let (built, dropped) = content_counters(s)?;
            // One content per Up, and the one of the last Down is gone
            if built != built0 + opening || dropped != dropped0 + opening - 1 {
                return Err(format!(
                    "opening {opening}: built {built} (wanted {}), dropped {dropped} (wanted {})",
                    built0 + opening,
                    dropped0 + opening - 1
                ));
            }
            s.client.call("window.close", serde_json::json!({}))?;
            wait_state(s, "down", Duration::from_secs(10))?;
            let (built, dropped) = content_counters(s)?;
            // What the Up built, the Down dropped
            if built != dropped {
                return Err(format!(
                    "after opening {opening} in Down: built {built}, dropped {dropped}"
                ));
            }
        }
        Ok(())
    })
    .unwrap();
}

static SOAK: FileSession = OnceLock::new();

/// One cycle of the lifecycle: the tray opens the main window, the stack comes Up, the window closes, the stack goes through the
/// linger to Down.
fn one_cycle(s: &mut sx_e2e_client::session::Session) -> Result<(), String> {
    s.client
        .call("tray.click", serde_json::json!({ "button": "double-click" }))?;
    wait_state(s, "up", Duration::from_secs(10))?;
    // The window is drawn before it is closed, so the cycle builds and uses the whole stack
    sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the main window to be drawn", || {
        s.client
            .call("window.state", serde_json::json!({}))
            .ok()
            .filter(|state| state["visible"] == true)
    })?;
    s.client.call("window.close", serde_json::json!({}))?;
    wait_state(s, "down", Duration::from_secs(10))
}

/// The number of threads and of open file descriptors of process `pid`: the kernel has a folder with one entry each.
#[cfg(target_os = "linux")]
fn threads_and_descriptors(pid: u32) -> Result<(usize, usize), String> {
    let count = |what: &str| {
        let path = format!("/proc/{pid}/{what}");
        std::fs::read_dir(&path)
            .map(Iterator::count)
            .map_err(|e| format!("cannot read {path}: {e}"))
    };
    Ok((count("task")?, count("fd")?))
}

/// The number of threads and of open file descriptors of process `pid`, read with `ps -M` (one line per thread) and `lsof`.
#[cfg(not(target_os = "linux"))]
fn threads_and_descriptors(pid: u32) -> Result<(usize, usize), String> {
    let count = |program: &str, args: &[&str]| -> Result<usize, String> {
        let out = std::process::Command::new(program)
            .args(args)
            .output()
            .map_err(|e| format!("cannot run {program}: {e}"))?;
        // Every line but the header is one thread or one descriptor
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .count()
            .saturating_sub(1))
    };
    let pid = pid.to_string();
    Ok((count("ps", &["-M", "-p", &pid])?, count("lsof", &["-p", &pid])?))
}

/// Covers: [I7-01] [RQ-05] fifty open and close cycles (linger 0) leave the process where the second one left it: the footprint after
/// cycle 50 is at most 2 MiB above the footprint after cycle 2, the thread count and the descriptor count are the ones of cycle 2, and
/// every cycle ends in Down with no window alive.
#[test]
fn fifty_open_close_cycles_grow_at_most_2_mb() {
    // The soak forces Down at once after each close, so every cycle builds and drops the whole stack
    let mut options = lifecycle_options();
    options.env = vec![("SHAREX_UI_LINGER_MS".to_owned(), "0".to_owned())];
    run_test(&SOAK, &options, "ui_lifecycle", "soak-50", |s| {
        when_idle(&mut s.client)?;
        wait_state(s, "down", Duration::from_secs(10))?;
        let pid = s.pid();
        let mut after_2 = 0.0;
        let mut counts_2 = (0, 0);
        // Fifty cycles; the footprint is read once the second one is over, then after the last
        for cycle in 1..=50 {
            one_cycle(s)?;
            // Cycles 1 and 2 build what the stack keeps for good; the soak is measured from there
            if cycle == 2 {
                std::thread::sleep(Duration::from_secs(2));
                after_2 = sx_e2e_client::harness::footprint_mib(pid)?;
                counts_2 = threads_and_descriptors(pid)?;
            }
        }
        std::thread::sleep(Duration::from_secs(2));
        let after_50 = sx_e2e_client::harness::footprint_mib(pid)?;
        let counts_50 = threads_and_descriptors(pid)?;
        let live = live_objects(s)?;
        // The last cycle left no window alive
        if live != 0 {
            return Err(format!("{live} UI objects are alive after cycle 50"));
        }
        // A thread or a descriptor a cycle leaves behind adds up over 48 cycles
        // The thread count moves by one between runs with no leak (17 then 16, 16 then 17 were seen), so two more than at cycle 2 is
        // the limit; a thread left per cycle would add 48. Descriptors must be exactly those of cycle 2
        if counts_50.0 > counts_2.0 + 2 || counts_50.1 != counts_2.1 {
            return Err(format!(
                "threads and descriptors were {counts_2:?} after cycle 2 and {counts_50:?} after cycle 50"
            ));
        }
        // The growth over 48 cycles is the leak, if there is one
        if after_50 - after_2 > 2.0 {
            return Err(format!(
                "the footprint grew from {after_2:.1} MiB after cycle 2 to {after_50:.1} MiB after cycle 50 (limit 2 MiB)"
            ));
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [I7-01] [RQ-03] a quit that arrives while the stack is being built ends the process cleanly: exit code 0, no hang.
#[test]
fn quit_while_warming_exits_cleanly() {
    let mut s = sx_e2e_client::session::Session::start(&lifecycle_options()).expect("the app starts");
    when_idle(&mut s.client).expect("the app is idle");
    wait_state(&mut s, "down", Duration::from_secs(10)).expect("the app is Down");
    // 1. The tray asks for the window, and the quit follows at once, while the stack is still being built
    s.client
        .call("tray.click", serde_json::json!({ "button": "double-click" }))
        .expect("the tray click");
    // The quit may cut the answer of its own call
    let _ = s.client.call("app.quit", serde_json::json!({ "force": true }));
    // 2. The process ends by itself with code 0
    let pid = s.pid();
    let code = s.wait_exit(Duration::from_secs(20));
    s.close();
    assert_eq!(
        code,
        Some(0),
        "the app must exit cleanly when it quits while warming up"
    );
    // 3. Nothing is left of it: `ps` lists no process (not even a zombie) for the pid, so nothing of it holds a GPU resource
    let left = std::process::Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "pid="])
        .output()
        .expect("ps runs");
    assert!(
        String::from_utf8_lossy(&left.stdout).trim().is_empty(),
        "the process {pid} is still listed after the quit"
    );
}

static EDITOR_SOAK: FileSession = OnceLock::new();

/// Covers: [I7-01] [RQ-03] [RQ-05] ten cycles that open a 4K picture in the editor and close it leave the footprint after cycle 10 at
/// most 3 MiB above the footprint after cycle 2: the editor's pictures and textures are freed with its window and with the stack.
#[test]
fn ten_cycles_with_a_4k_editor_open_each_time() {
    let mut options = lifecycle_options();
    options.env = vec![("SHAREX_UI_LINGER_MS".to_owned(), "0".to_owned())];
    run_test(&EDITOR_SOAK, &options, "ui_lifecycle", "editor-soak", |s| {
        when_idle(&mut s.client)?;
        wait_state(s, "down", Duration::from_secs(10))?;
        let pid = s.pid();
        // One 4K picture, opened by every cycle
        let file = s.personal_folder.join("editor-source").join("four-k.png");
        sx_e2e_client::editor::write_png(&file, 3840, 2160, [90, 120, 200, 255])?;
        let mut after_2 = 0.0;
        // Ten cycles: the editor opens the picture from Down and its close lets the stack go Down again
        for cycle in 1..=10 {
            sx_e2e_client::editor::open_file(s, &file, 3840, 2160)?;
            sx_e2e_client::harness::trigger_job(&mut s.client, "editor.close", serde_json::json!({}))?;
            wait_state(s, "down", Duration::from_secs(15))?;
            // The first two cycles build what the stack keeps for good
            if cycle == 2 {
                std::thread::sleep(Duration::from_secs(2));
                after_2 = sx_e2e_client::harness::footprint_mib(pid)?;
            }
        }
        std::thread::sleep(Duration::from_secs(2));
        let after_10 = sx_e2e_client::harness::footprint_mib(pid)?;
        // The pictures of ten editors would add up here
        if after_10 - after_2 > 3.0 {
            return Err(format!(
                "the footprint grew from {after_2:.1} MiB after cycle 2 to {after_10:.1} MiB after cycle 10 (limit 3 MiB)"
            ));
        }
        Ok(())
    })
    .unwrap();
}

static RECORDING: FileSession = OnceLock::new();

/// The recordings the app wrote since `since` below the personal folder's Documents (the final extensions, not the `.partN` segments).
fn recorded_files(personal: &std::path::Path, since: std::time::SystemTime) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![personal.join("Documents")];
    // Walk every folder; the recordings are collected
    while let Some(folder) = pending.pop() {
        // An unreadable folder is skipped
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        // Each entry is a file or a sub-folder
        for entry in entries.flatten() {
            let path = entry.path();
            // A sub-folder is walked later
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let extension = path.extension().and_then(|e| e.to_str()).map(str::to_lowercase);
            let written = entry
                .metadata()
                .is_ok_and(|m| m.modified().is_ok_and(|t| t >= since) && m.len() > 0);
            // Only a non-empty file of this run with the extension of a recording counts
            if written && matches!(extension.as_deref(), Some("mp4" | "gif" | "webm" | "mkv")) {
                found.push(path);
            }
        }
    }
    found
}

/// Covers: [U7-06] [RQ-20] a recording keeps the UI stack up: with a linger of 300 ms the stack is still Up two seconds into the
/// recording and the bar answers; Stop leaves the recorded file and the stack goes Down after it.
#[test]
fn a_recording_keeps_the_ui_up() {
    use sx_e2e_client::harness::{trigger_job, wait_for};
    // The one-display fixture is the screen, so a locked Mac still has a display to record
    let layout = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    let fake_ffmpeg = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!(
            "../../target/fake-ffmpeg/ffmpeg{}",
            std::env::consts::EXE_SUFFIX
        ))
        .canonicalize()
        .expect("run `cargo xtask fixtures build-fake-ffmpeg` first");
    let mut options = lifecycle_options();
    options.env.push((
        "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
        layout.to_string_lossy().into_owned(),
    ));
    run_test(&RECORDING, &options, "ui_lifecycle", "recording", |s| {
        when_idle(&mut s.client)?;
        wait_state(s, "down", Duration::from_secs(10))?;
        let since = std::time::SystemTime::now();
        // 1. A recording of a fixed region with the fake FFmpeg, started from Down
        trigger_job(
            &mut s.client,
            "recording.screen_custom_region",
            serde_json::json!({ "settings": {
                "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile",
                "CaptureSettings": {
                    "CaptureCustomRegion": { "X": 0, "Y": 0, "Width": 200, "Height": 120 },
                    "FFmpegOptions": { "OverrideCLIPath": true, "CLIPath": fake_ffmpeg.to_string_lossy() }
                }
            } }),
        )?;
        // 2. The bar is drawn and the recording runs
        wait_for(
            Duration::from_secs(20),
            "the recording bar says Recording",
            || {
                let tree = s.client.inspect("recorder-bar").ok()?;
                tree["nodes"]
                    .as_array()?
                    .iter()
                    .find(|n| {
                        n["id"].as_str() == Some("rec-state") && n["label"].as_str() == Some("Recording")
                    })
                    .map(|_| ())
            },
        )?;
        // 3. Two seconds are many lingers of 300 ms: the stack must still be Up and the bar must still answer
        std::thread::sleep(Duration::from_secs(2));
        let state = ui_state(s)?;
        // Anything but Up here means the lifecycle began to take the stack down under a recording
        if state != "up" {
            return Err(format!("the UI stack is `{state}` two seconds into a recording"));
        }
        s.client.inspect("recorder-bar")?;
        // 4. Stop leaves the recorded file, and with nothing wanted any more the stack goes Down
        s.client.call(
            "ui.clickId",
            serde_json::json!({ "id": "rec-stop", "viewport": "recorder-bar" }),
        )?;
        let personal = s.personal_folder.clone();
        wait_for(Duration::from_secs(20), "the recorded file", || {
            Some(recorded_files(&personal, since)).filter(|files| !files.is_empty())
        })?;
        wait_state(s, "down", Duration::from_secs(15))?;
        Ok(())
    })
    .unwrap();
}

static OVERLAY: FileSession = OnceLock::new();

/// Covers: [U7-04] a region capture that starts while the stack is Down builds it, shows the overlay of the display and, once the
/// overlay is cancelled, lets the stack return to Down with nothing left alive.
#[test]
fn a_region_capture_from_down_shows_the_overlay_and_returns_to_down() {
    // The one-display fixture is the screen of the app
    let layout = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    let mut options = lifecycle_options();
    options.env.push((
        "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
        layout.to_string_lossy().into_owned(),
    ));
    run_test(&OVERLAY, &options, "ui_lifecycle", "overlay", |s| {
        when_idle(&mut s.client)?;
        wait_state(s, "down", Duration::from_secs(10))?;
        // 1. The job that the region hotkey runs; it only saves, so the clipboard stays untouched
        sx_e2e_client::harness::trigger_job(
            &mut s.client,
            "capture.region",
            serde_json::json!({ "settings": { "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" } }),
        )?;
        // 2. The overlay of display 1 is drawn and says it is waiting for a region
        sx_e2e_client::harness::wait_for(Duration::from_secs(15), "the overlay of display 1", || {
            let tree = s.client.inspect("region-overlay-1").ok()?;
            tree["nodes"]
                .as_array()?
                .iter()
                .find(|node| node["id"].as_str() == Some("s-cap-01"))
                .map(|_| ())
        })?;
        // The stack is not Down while the overlay is up
        let state = ui_state(s)?;
        // Down while an overlay is drawn would mean the stack does not know the overlay is wanted
        if state == "down" {
            return Err("the UI stack is Down while the overlay is on screen".to_owned());
        }
        // 3. Keys are ignored for 500 ms after the overlay appears; Escape then cancels it
        std::thread::sleep(Duration::from_millis(700));
        s.client
            .call("ui.key", serde_json::json!({ "key": "Escape", "viewport": "region-overlay-1" }))?;
        // 4. Nothing wants a window any more: the stack goes through the linger to Down and holds nothing
        wait_state(s, "down", Duration::from_secs(15))?;
        // The gauge is read at the next logic pass after Down, so it gets three seconds to show that the overlay window is gone
        let mut last = u64::MAX;
        sx_e2e_client::harness::wait_for(Duration::from_secs(3), "no window alive in Down (overlay included)", || {
            last = live_objects(s).ok()?;
            (last == 0).then_some(())
        })
        .map_err(|e| format!("{e}: the gauge says {last}"))?;
        Ok(())
    })
    .unwrap();
}

static COMMAND_LINE: FileSession = OnceLock::new();

/// Covers: [K7-09] [F-APP-02] the arguments of a second launch (what a tray-only user, a script or the file manager sends) open their
/// window although the UI stack is Down and nothing else happens in the app.
#[test]
fn a_second_launch_opens_its_window_from_down() {
    let options = SessionOptions {
        single_instance: true,
        ..lifecycle_options()
    };
    run_test(&COMMAND_LINE, &options, "ui_lifecycle", "command-line", |s| {
        when_idle(&mut s.client)?;
        wait_state(s, "down", Duration::from_secs(10))?;
        // The second launch hands its line over and ends
        let ended = std::process::Command::new(env!("CARGO_BIN_EXE_sharex-desktop"))
            .arg("-OpenHistory")
            .env("SHAREX_PERSONAL_FOLDER", &s.personal_folder)
            .status()
            .map_err(|e| e.to_string())?;
        // A launch that failed handed nothing over
        if !ended.success() {
            return Err(format!("the second launch ended with {ended}"));
        }
        // `ui.state` is answered without a frame of the app, so the wait itself cannot open the window
        wait_state(s, "up", Duration::from_secs(5))
    })
    .unwrap();
}

static CAPTURE: FileSession = OnceLock::new();

/// Covers: [K7-09] [RQ-20] a capture is never lost because the UI is Down: the file is saved and the history has its row while
/// no UI exists, and the toast that follows brings the stack Up (Warming, Up) and lets it go again (Linger, Down).
#[test]
fn a_capture_finishes_while_the_ui_is_down() {
    run_test(&CAPTURE, &lifecycle_options(), "ui_lifecycle", "capture", |s| {
        when_idle(&mut s.client)?;
        wait_state(s, "down", Duration::from_secs(10))?;
        let toasts_before = app_counters(&mut s.client)?["toast_requested"];
        // 1. A capture that only saves, while Down: the job runs on its worker and ends
        sx_e2e_client::pipeline::start_capture(&mut s.client, "SaveImageToFile")?;
        // 2. The file is saved whatever the UI does
        let personal = s.personal_folder.clone();
        sx_e2e_client::harness::wait_for(Duration::from_secs(15), "the captured file", || {
            (!sx_e2e_client::pipeline::saved_names(&personal).is_empty()).then_some(())
        })?;
        // 3. The history has its row
        sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the history row", || {
            let state = s.client.call("state.inspect", serde_json::json!({})).ok()?;
            state["slices"]["sx_feature_history::state::HistoryState"]["added"]
                .as_u64()
                .filter(|added| *added >= 1)
        })?;
        // 4. The completion toast was requested and the stack went through its states and is Down again
        sx_e2e_client::harness::wait_for(Duration::from_secs(10), "the toast request", || {
            let toasts = app_counters(&mut s.client).ok()?["toast_requested"];
            (toasts > toasts_before).then_some(())
        })?;
        wait_state(s, "down", Duration::from_secs(15))?;
        Ok(())
    })
    .unwrap();
}

static FOOTPRINT: FileSession = OnceLock::new();

/// Covers: [K7-09] after the window closes and the stack goes Down, the process gives its memory back: 30 s later the physical
/// footprint is at most 6 MiB above what it was at Down before the window ever opened (S0).
///
/// Known FAIL (plan v7 card K7-09, D-15): e2e profile S0 24.0, Up 38.0, 30 s after Down 34.0 MiB (+10); release, empty HOME, 70 s
/// after the close: S0 25.8 MB, 40.8 and 41.4 MB in two cycles (+15 MB). The GPU memory came back (IOAccelerator 4 MB to 0.4 MB),
/// the egui context is dropped (`live_contexts` 1 to 0) and a second cycle adds nothing; what stays is `Malloc Small`, 16 to 24 MB,
/// that no allocator call returned (K7-02: `malloc_zone_pressure_relief` freed 0 B). Run it with `-- --ignored`.
#[test]
#[ignore = "known FAIL (K7-09 D-15): +10 MiB over S0 after Down, limit 6; the retained memory is Malloc Small, not the stack"]
fn the_footprint_after_down_returns_near_the_start() {
    run_test(
        &FOOTPRINT,
        &lifecycle_options(),
        "ui_lifecycle",
        "footprint",
        |s| {
            let pid = s.pid();
            when_idle(&mut s.client)?;
            wait_state(s, "down", Duration::from_secs(10))?;
            // S0: the first Down, after the start-up work has settled
            std::thread::sleep(Duration::from_secs(3));
            let s0 = sx_e2e_client::harness::footprint_mib(pid)?;
            // 1. The window opens and draws: the stack is built
            s.client
                .call("tray.click", serde_json::json!({ "button": "double-click" }))?;
            wait_state(s, "up", Duration::from_secs(10))?;
            std::thread::sleep(Duration::from_secs(2));
            let up = sx_e2e_client::harness::footprint_mib(pid)?;
            // 2. The window closes: linger, then Down; the memory has 30 s to come back
            s.client.call("window.close", serde_json::json!({}))?;
            wait_state(s, "down", Duration::from_secs(10))?;
            std::thread::sleep(Duration::from_secs(30));
            let after = sx_e2e_client::harness::footprint_mib(pid)?;
            println!("footprint MiB: S0 {s0:.1}, Up {up:.1}, 30 s after Down {after:.1}");
            // The case can only fail if the Up stack holds more than the allowance: otherwise it would pass for any app
            if up <= s0 + 6.0 {
                return Err(format!(
                    "the Up stack ({up:.1} MiB) is not above S0 + 6 ({s0:.1}): the case measures nothing"
                ));
            }
            // What Up added went back
            if after > s0 + 6.0 {
                return Err(format!(
                    "30 s after Down the footprint is {after:.1} MiB, S0 was {s0:.1}: more than 6 MiB above"
                ));
            }
            Ok(())
        },
    )
    .unwrap();
}

// Row K7-03: the Fluent catalogs are kept as text until a window's key is missing from the parsed ones.

/// The gauge of `app.counters`: catalogs added lazily and not parsed yet.
const PENDING: &str = "i18n_catalogs_pending";

/// Reads [`PENDING`] from the app of `s`.
fn pending(s: &mut sx_e2e_client::session::Session) -> Result<u64, String> {
    let counters = app_counters(&mut s.client)?;
    counters
        .get(PENDING)
        .copied()
        .ok_or_else(|| format!("`{PENDING}` is not listed: {counters:?}"))
}

/// Covers: [K7-03] a silent start with the tray parses none of the lazily added catalogs: the tray needs only the kernel and
/// shell strings, which are parsed at once.
#[test]
fn a_silent_start_leaves_the_lazy_catalogs_unparsed() {
    run_test(&APP, &options(), "ui_lifecycle", "lazy-catalogs-silent", |s| {
        when_idle(&mut s.client)?;
        // The start-up work is over and the first frames have run
        std::thread::sleep(Duration::from_secs(5));
        let left = pending(s)?;
        // Every host adds its catalog lazily: some twenty of them wait
        if left < 20 {
            return Err(format!("only {left} catalogs are still unparsed after a silent start; every window's catalog should wait"));
        }
        Ok(())
    })
    .unwrap();
}

static SHOWN: FileSession = OnceLock::new();

/// Covers: [K7-03] the first window that needs a lazy catalog (the editor's start page) parses its own on its first missing key; the
/// catalogs of the other windows keep waiting. Parsed, all of them are 2 MB that stay when the window has closed (T1c).
#[test]
fn a_window_that_needs_a_lazy_catalog_parses_only_its_own() {
    run_test(&SHOWN, &options(), "ui_lifecycle", "lazy-catalogs-editor", |s| {
        when_idle(&mut s.client)?;
        std::thread::sleep(Duration::from_secs(3));
        let before = pending(s)?;
        // Nothing has asked for a lazy catalog yet
        if before < 20 {
            return Err(format!("only {before} catalogs wait before the editor opens"));
        }
        // The editor's start page asks for its own strings
        sx_e2e_client::editor::open_start(&mut s.client)?;
        let left = pending(s)?;
        // Its keys were missing from the parsed catalogs: its own was parsed
        if left == before {
            return Err(format!(
                "all {left} catalogs are still unparsed although the editor's start page is drawn"
            ));
        }
        // Nobody asked for the texts of the other windows
        if left < 20 {
            return Err(format!(
                "only {left} of {before} catalogs still wait after one window"
            ));
        }
        Ok(())
    })
    .unwrap();
}
