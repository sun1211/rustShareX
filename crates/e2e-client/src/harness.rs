//! Launch and drive the built app (`$TS` `support/harness.ts`). Results are checked against the system: files on disk,
//! the engine's state, never against what a window claims. The helpers whose app side does not exist yet
//! (`tray_menu`, clipboard, shell/toast/sound logs, `seed_tasks`, `press_accelerator`) arrive with their cards.

use crate::client::Client;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Polls until `read` returns `Some`, or fails after `timeout` (`$TS` `waitFor`; poll every 50 ms).
pub fn wait_for<T>(timeout: Duration, label: &str, mut read: impl FnMut() -> Option<T>) -> Result<T, String> {
    let deadline = Instant::now() + timeout;
    // Poll until a value shows up
    loop {
        // A value ends the wait
        if let Some(value) = read() {
            return Ok(value);
        }
        // Out of time
        if Instant::now() > deadline {
            return Err(format!("Timed out waiting for {label}"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The folder of the program that lists the recording devices, for the PATH of an app: on Linux a `pactl` that prints one microphone and
/// one loopback, elsewhere the fake FFmpeg.
#[cfg(target_os = "linux")]
pub fn device_lister(_ffmpeg: &std::path::Path) -> Result<String, String> {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = std::env::temp_dir().join(format!("sx-fake-pactl-{}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|e| format!("the folder of the fake pactl: {e}"))?;
    let program = folder.join("pactl");
    // The table of `pactl list short sources`: number, name, driver, format, state
    let row = |number: u32, name: &str| format!("{number}\\t{name}\\tmodule\\ts16le 2ch 48000Hz\\tIDLE\\n");
    let table = row(1, "Test Microphone") + &row(2, "speakers.monitor");
    std::fs::write(&program, format!("#!/bin/sh\nprintf '{table}'\n"))
        .map_err(|e| format!("the fake pactl: {e}"))?;
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("the fake pactl: {e}"))?;
    Ok(folder.to_string_lossy().into_owned())
}

/// The folder of the program that lists the recording devices, for the PATH of an app: the fake FFmpeg.
#[cfg(not(target_os = "linux"))]
pub fn device_lister(ffmpeg: &std::path::Path) -> Result<String, String> {
    ffmpeg
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .ok_or("the fake FFmpeg has no folder".to_owned())
}

/// The memory of the process that belongs to no file, in MiB: in use, shared between processes by its part, and in the swap, from the
/// kernel's own sums. That is what the footprint of macOS counts; Linux has no such program. (`Private_Dirty` is not it: the pages of a
/// program file that was just built count there until they reach the disk.)
#[cfg(target_os = "linux")]
pub fn footprint_mib(pid: u32) -> Result<f64, String> {
    let path = format!("/proc/{pid}/smaps_rollup");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let mut kib = 0.0;
    // `Pss_Anon:     51234 kB`
    for name in ["Pss_Anon:", "Pss_Shmem:", "SwapPss:"] {
        kib += text
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|number| number.parse::<f64>().ok())
            .ok_or(format!("no {name} in {path}"))?;
    }
    Ok(kib / 1024.0)
}

/// The physical footprint of the process in MiB: the `Footprint: 50 MB` of `footprint -p <pid>`.
#[cfg(not(target_os = "linux"))]
pub fn footprint_mib(pid: u32) -> Result<f64, String> {
    let out = std::process::Command::new("footprint")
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
pub fn footprint_categories(pid: u32) -> String {
    let out = std::process::Command::new("footprint")
        .args(["-p", &pid.to_string()])
        .output();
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

/// The app's own reading of the macOS Input Monitoring grant (the checklist row `permission:input-monitoring`, filled by the
/// start-up `permissions.refresh` from the same `CGPreflightListenEventAccess` call the mouse hook makes): true when it is
/// granted, false when it is missing or cannot be verified.
pub fn input_monitoring_granted(client: &mut Client) -> Result<bool, String> {
    // Only macOS has this permission; elsewhere the mouse hook needs none and the permission list has no such row
    if !cfg!(target_os = "macos") {
        return Ok(true);
    }
    // The start-up refresh answers off the command thread, so wait until the row exists
    wait_for(Duration::from_secs(20), "the Input Monitoring row", || {
        let state = client.call("state.inspect", json!({})).ok()?;
        let items = state["slices"]["sx_feature_permissions::state::PermissionsState"]["items"].as_array()?;
        // The row of this permission carries its status as a word
        let row = items
            .iter()
            .find(|i| i["id"].as_str() == Some("permission:input-monitoring"))?;
        Some(row["status"].as_str() == Some("granted"))
    })
}

/// The counters of the app by name (`app.counters`).
pub fn app_counters(client: &mut Client) -> Result<std::collections::BTreeMap<String, u64>, String> {
    let answer = client.call("app.counters", json!({}))?;
    let counters = answer["counters"]
        .as_object()
        .ok_or("`counters` is not an object")?;
    // Every value is a whole number
    Ok(counters
        .iter()
        .filter_map(|(name, value)| value.as_u64().map(|v| (name.clone(), v)))
        .collect())
}

/// Waits until the engine and the UI are idle (`$TS` `whenIdle`).
pub fn when_idle(client: &mut Client) -> Result<(), String> {
    client.settle(Duration::from_secs(15))
}

/// Runs the engine command `id` with `params` (`$TS` `triggerJob` runs a job; here a job is its command).
pub fn trigger_job(client: &mut Client, id: &str, params: Value) -> Result<Value, String> {
    client.call("engine.execute", json!({ "id": id, "params": params }))
}

/// Every command id the engine knows.
pub fn command_ids(client: &mut Client) -> Result<Vec<String>, String> {
    let commands = client.call("engine.commands", json!({}))?;
    Ok(commands
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["id"].as_str().map(str::to_owned))
        .collect())
}

/// Every image file under `<personal>/Screenshots`.
pub fn screenshot_files(personal_folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![personal_folder.join("Screenshots")];
    // Walk the folders; the root appears with the first save, so a missing one is empty
    while let Some(folder) = pending.pop() {
        // An unreadable folder (not created yet) has no images
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        // Folders are walked, image files are collected
        for entry in entries.flatten() {
            let path = entry.path();
            // A sub-folder is walked later
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let extension = path.extension().and_then(|e| e.to_str()).map(str::to_lowercase);
            // The image extensions the app writes
            if matches!(extension.as_deref(), Some("png" | "jpg" | "jpeg" | "gif" | "bmp")) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Reads `ApplicationConfig.json` of the personal folder; `None` until the first save.
pub fn read_application_config(personal_folder: &Path) -> Result<Option<Value>, String> {
    let file = personal_folder.join("ApplicationConfig.json");
    // Not saved yet
    if !file.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map(Some).map_err(|e| e.to_string())
}
