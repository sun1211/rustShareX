//! Port of `$TS` `apps/desktop/e2e/idle-release.test.ts` (F-PIPE-06, F-RGN-01, F-TASK-10, PERF-SOAK): memory given back after
//! a burst of work. The `$TS` mechanisms replace an Electron utility process and two web pages after an idle delay; the Rust app
//! has no such process or pages, and its recycle switches (`SHAREX_E2E_IMAGING_RECYCLE_MS`, `SHAREX_E2E_OVERLAY_REFRESH_MS`,
//! `SHAREX_E2E_TOAST_REFRESH_MS`) are read but not consumed by anything, so every case is `#[ignore]`d.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

// Plan v6 card L1 (the test of row E-17; E-34 gives it its `Covers:` ids): the memory a burst of captures leaves behind.

use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use sx_e2e_client::editor::{click_ed, ids, open_editor, wait_closed, write_png};
use sx_e2e_client::harness::{screenshot_files, trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{Session, SessionOptions};

/// The plan's capture mix of §1.1 as (width, height, captures): 15 of 1080p, 15 of 4K, 5 of 5760 x 2160 (35 in all).
const MIX: [(u32, u32, usize); 3] = [(1920, 1080, 15), (3840, 2160, 15), (5760, 2160, 5)];

/// What the footprint may grow over the soak, in MiB (plan v6 gate T1c's e2e form: 20 MB with the thumbnails of card L1).
const MAX_GROWTH_MIB: f64 = 20.0;

/// Prints one line of a measuring case on the run's output (`cargo test -- --nocapture`, or the log of `cargo xtask e2e --quiet`).
/// The helpers below are not `#[test]` functions, so the print lint that tests are exempt from applies; the numbers are the result of
/// the case, there is nothing else to report them to.
#[allow(clippy::print_stdout)]
fn report(line: &str) {
    println!("{line}");
}

/// Settings that only save the file, so a test never touches the real clipboard.
fn save_only() -> Value {
    json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" })
}

/// Writes a display-layout fixture with one display per entry of [`MIX`], side by side, each a plain picture of its size.
fn write_layout(dir: &Path) -> Result<(), String> {
    let mut displays = Vec::new();
    let mut x = 0;
    // One display per size; the pictures are plain so the files stay small
    for (index, (width, height, _)) in MIX.iter().enumerate() {
        let name = format!("display-{}.png", index + 1);
        write_png(
            &dir.join(&name),
            *width,
            *height,
            [60 + 40 * index as u8, 120, 200, 255],
        )?;
        displays.push(json!({
            "id": (index + 1).to_string(),
            "name": format!("Fake {}", index + 1),
            "bounds": { "x": x, "y": 0, "width": width, "height": height },
            "workArea": { "x": x, "y": 0, "width": width, "height": height },
            "scaleFactor": 1,
            "isPrimary": index == 0,
            "image": name,
        }));
        x += *width as i64;
    }
    let text = serde_json::to_string_pretty(&json!({ "displays": displays })).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("layout.json"), text).map_err(|e| e.to_string())
}

/// The physical footprint of the process in MiB: the `Footprint: 50 MB` of `footprint -p <pid>`.
fn footprint_mib(pid: u32) -> Result<f64, String> {
    let out = Command::new("footprint")
        .args(["-p", &pid.to_string()])
        .output()
        .map_err(|e| format!("cannot run footprint: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    // The headline names the total and its unit
    let rest = text
        .lines()
        .find_map(|line| line.split("Footprint:").nth(1))
        .ok_or(format!("footprint printed no total: {text}"))?;
    let mut words = rest.split_whitespace();
    let number: f64 = words
        .next()
        .and_then(|n| n.parse().ok())
        .ok_or(format!("no number in `{rest}`"))?;
    // `footprint` prints KB, MB or GB
    match words.next() {
        Some("KB") => Ok(number / 1024.0),
        Some("MB") => Ok(number),
        Some("GB") => Ok(number * 1024.0),
        other => Err(format!("unknown unit {other:?} in `{rest}`")),
    }
}

/// The category lines of `footprint -p <pid>` (what kind of memory the process holds), for the report of a run: the table under
/// the headline, one row per category with its dirty size.
fn footprint_categories(pid: u32) -> String {
    let out = Command::new("footprint").args(["-p", &pid.to_string()]).output();
    let text = out
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    // The rows follow the `Dirty Clean ...` header; the first ten are the biggest
    text.lines()
        .skip_while(|line| !line.contains("Category"))
        .skip(2)
        .take(10)
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The soak: S0, the 35 captures, 90 s, S0'.
fn soak(session: &mut Session) -> Result<(), String> {
    when_idle(&mut session.client)?;
    // S0: the state 30 s after the start (the tray idle has settled by then)
    std::thread::sleep(Duration::from_secs(30));
    let pid = session.pid();
    let s0 = footprint_mib(pid)?;
    // 35 captures that only save: one display per size, each as often as the mix says
    for (index, (_, _, count)) in MIX.iter().enumerate() {
        // Each capture runs to its end before the next starts
        for _ in 0..*count {
            trigger_job(
                &mut session.client,
                "capture.monitor",
                json!({ "settings": save_only(), "monitorIndex": index }),
            )?;
            when_idle(&mut session.client)?;
        }
    }
    // Every capture saved its file
    let personal = session.personal_folder.clone();
    wait_for(Duration::from_secs(60), "the 35 screenshots", || {
        Some(screenshot_files(&personal)).filter(|files| files.len() == 35)
    })?;
    // S0': 90 s after the last capture
    std::thread::sleep(Duration::from_secs(90));
    let after = footprint_mib(pid)?;
    let growth = after - s0;
    report(&format!(
        "soak: S0 {s0:.1} MB, S0' {after:.1} MB, growth {growth:+.1} MB"
    ));
    // The growth stays inside the budget
    if growth > MAX_GROWTH_MIB {
        return Err(format!(
            "35 captures grew the footprint by {growth:.1} MB (S0 {s0:.1}, after {after:.1}); the limit is {MAX_GROWTH_MIB} MB"
        ));
    }
    Ok(())
}

/// 35 captures of the plan's mix, then 90 s: the footprint is at most 20 MB over its start (the thumbnails of card L1; before
/// them every toast kept its capture's file, its decoded pixels and a texture).
#[test]
#[ignore = "quiet environment only (row N-28): run it with `cargo xtask e2e --quiet --suite idle_release`"]
fn thirty_five_captures_grow_the_footprint_by_at_most_20_mb() {
    let layout = std::env::temp_dir().join(format!("sx-soak-layout-{}", std::process::id()));
    write_layout(&layout).expect("the layout is written");
    let options = SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout.to_string_lossy().into_owned(),
        )],
        ..SessionOptions::default()
    };
    let mut session = Session::start(&options).expect("the app starts");
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| soak(&mut session)));
    session.close();
    let _ = std::fs::remove_dir_all(&layout);
    // A failed body or a panic in it fails the test after the app is closed
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(message)) => panic!("{message}"),
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

// Plan v6 card L5 (the test of row E-20): the memory an editor leaves behind after it closes.

/// How many editor sessions the cycle test opens and closes.
const EDITOR_CYCLES: usize = 5;

/// What the footprint may grow over the editor cycles, in MiB (card L5: S0 + 5 MB; without the release the plateau was +133).
const EDITOR_MAX_GROWTH_MIB: f64 = 5.0;

/// Closes the editor through its File menu, Exit (the picture is unchanged, so no question is asked).
fn exit_editor(session: &mut Session) -> Result<(), String> {
    click_ed(&mut session.client, "tb-File")?;
    // The menu has an Exit row once it is open
    let exit = wait_for(Duration::from_secs(15), "the File menu", || {
        ids(&mut session.client)
            .into_iter()
            .find(|id| id.contains("exit") && id != "editor-start-exit")
    })?;
    click_ed(&mut session.client, &exit)?;
    wait_closed(&mut session.client)
}

/// S0, five 4K editor sessions opened and closed, 90 s, S0'.
fn editor_cycles(session: &mut Session) -> Result<(), String> {
    when_idle(&mut session.client)?;
    // S0: the state 30 s after the start (the tray idle has settled by then)
    std::thread::sleep(Duration::from_secs(30));
    let pid = session.pid();
    let s0 = footprint_mib(pid)?;
    report(&format!("S0 categories:\n{}", footprint_categories(pid)));
    // Each session opens a 4K picture (33 MB as a texture) and ends with Exit
    for round in 0..EDITOR_CYCLES {
        open_editor(
            session,
            &format!("cycle-{round}.png"),
            3840,
            2160,
            [90, 140, 200, 255],
        )?;
        let during = footprint_mib(pid)?;
        report(&format!("editor cycle {round}: open {during:.1} MB"));
        exit_editor(session)?;
        // The closed window is torn down before the next one opens
        std::thread::sleep(Duration::from_secs(1));
    }
    // S0': 90 s after the last close (the release is due at 60 s)
    std::thread::sleep(Duration::from_secs(90));
    let after = footprint_mib(pid)?;
    let growth = after - s0;
    report(&format!("S0' categories:\n{}", footprint_categories(pid)));
    report(&format!(
        "editor cycles: S0 {s0:.1} MB, S0' {after:.1} MB, growth {growth:+.1} MB"
    ));
    // The growth stays inside the budget
    if growth > EDITOR_MAX_GROWTH_MIB {
        return Err(format!(
            "{EDITOR_CYCLES} editor sessions grew the footprint by {growth:.1} MB (S0 {s0:.1}, after {after:.1}); the limit is {EDITOR_MAX_GROWTH_MIB} MB"
        ));
    }
    Ok(())
}

/// Five editor sessions on a 4K picture, then 90 s: the footprint is at most 5 MB over its start (card L5: the closed editor lets
/// go of its textures after a minute).
#[test]
#[ignore = "quiet environment only (row N-28): run it with `cargo xtask e2e --quiet --suite idle_release`"]
fn five_editor_sessions_grow_the_footprint_by_at_most_5_mb() {
    let options = SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    };
    let mut session = Session::start(&options).expect("the app starts");
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| editor_cycles(&mut session)));
    session.close();
    // A failed body or a panic in it fails the test after the app is closed
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(message)) => panic!("{message}"),
        Err(panic) => std::panic::resume_unwind(panic),
    }
}
