//! Port of `$TS` `w3-tools-b-window-tools.test.ts` (FS-15-12, FS-15-14): the inspect window's pick and copy, the clipboard
//! viewer, the monitor test, the borderless window tool's options and the network monitor (fed by a fake `ping` on PATH)
//! open from their commands and every effect is read back from the screen, the clipboard or a file. Real windows: run
//! under the screen lock.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;
use sx_e2e_client::editor::{click, fill, node, text_of};
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::pipeline::read_clipboard;
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::{Session, SessionOptions};

/// Physical virtual-screen pixels on display 2 (origin 0,0): an editor with one child control.
const FAKE_WINDOWS: &str = r#"{"windows":[
  {"id":"101","title":"Notes - Editor","processName":"notes","bounds":{"x":20,"y":30,"width":120,"height":80}},
  {"id":"201","title":"Save","processName":"notes","bounds":{"x":30,"y":40,"width":40,"height":20},"parentId":"101"}],
  "active":"101"}"#;

/// A folder of this test's own, empty.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("tools-system-e2e")
        .join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The display-layout fixture the overlay picks on.
fn layout() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/negative-origin")
        .canonicalize()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// Runs `body` on a fresh app with the fake window list, the fake display layout and `extra` environment.
fn run(extra: Vec<(String, String)>, body: impl FnOnce(&mut Session) -> Result<(), String>) {
    // The fake capture layout and the fake window list stand in for the OS; a test adds its own variables
    let mut env = vec![
        ("SHAREX_E2E_FAKE_CAPTURE".to_owned(), layout()),
        ("SHAREX_E2E_FAKE_WINDOWS".to_owned(), FAKE_WINDOWS.to_owned()),
    ];
    env.extend(extra);
    let options = SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env,
        ..SessionOptions::default()
    };
    let mut s = Session::start(&options).unwrap();
    let outcome = body(&mut s);
    s.close();
    outcome.unwrap();
}

/// Whether `viewport` draws the widget `id`.
fn drawn(s: &mut Session, viewport: &str, id: &str) -> bool {
    test_ids_in(&s.client.inspect(viewport).unwrap_or_default())
        .iter()
        .any(|i| i == id)
}

/// Waits until `viewport` draws the widget `id`.
fn wait_id(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(20), id, || {
        drawn(s, viewport, id).then_some(())
    })
}

/// Waits until `viewport` no longer draws the widget `id`.
fn wait_gone(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(15), id, || {
        (!drawn(s, viewport, id)).then_some(())
    })
}

/// Waits until the text of `id` equals `want`.
fn wait_text(s: &mut Session, viewport: &str, id: &str, want: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(30), &format!("{id} = {want}"), || {
        (text_of(&mut s.client, viewport, id) == want).then_some(())
    })
}

/// How many nodes of `viewport` carry the id `id`.
#[cfg(unix)]
fn count(s: &mut Session, viewport: &str, id: &str) -> usize {
    let tree = s.client.inspect(viewport).unwrap_or_default();
    tree["nodes"].as_array().map_or(0, |nodes| {
        nodes.iter().filter(|n| n["id"].as_str() == Some(id)).count()
    })
}

/// Opens a tool through its job and waits for its root control.
fn open(s: &mut Session, job: &str, viewport: &str, root: &str) -> Result<(), String> {
    // A job runs through the jobs feature (`jobs.run`, as a hotkey press does); the engine has no command named after a job
    trigger_job(&mut s.client, "jobs.run", json!({ "job": job }))?;
    wait_id(s, viewport, root)
}

/// Waits for the clipboard text to satisfy `ok`.
fn wait_clipboard(s: &mut Session, ok: impl Fn(&str) -> bool) -> Result<String, String> {
    wait_for(Duration::from_secs(10), "the clipboard text", || {
        read_clipboard(&mut s.client).ok()?.text.filter(|t| ok(t))
    })
}

/// Puts text on the fake clipboard.
fn put_text(s: &mut Session, text: &str) -> Result<(), String> {
    s.client
        .call("platform.fake.clipboard.write", json!({ "text": text }))
        .map(|_| ())
}

/// A tiny opaque picture.
fn solid_png() -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 8, 8);
    // 8 × 8 pixels, 8-bit RGBA, one flat grey: only that a tool can decode it matters
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[200u8; 8 * 8 * 4])
        .unwrap();
    out
}

/// Drags a small rectangle centred on `(x, y)` over the overlay of display 2 once it is drawn.
fn pick_at(s: &mut Session, x: f64, y: f64) -> Result<(), String> {
    wait_id(s, "region-overlay-2", "s-cap-01")?;
    // Keys and the first clicks are ignored for 500 ms after the overlay appears
    std::thread::sleep(Duration::from_millis(700));
    s.client.call(
        "ui.drag",
        json!({ "from": { "x": x - 1.0, "y": y - 1.0 }, "to": { "x": x + 1.0, "y": y + 1.0 }, "viewport": "region-overlay-2" }),
    )?;
    wait_gone(s, "region-overlay-2", "s-cap-01")
}

/// Covers: [F-T-25][FS-15-12][S-TOOL-23] Pick window snaps to the window under the click, Copy all puts its details on
/// the clipboard, Pick control picks the control and hides the window settings
#[test]
fn the_inspect_window_picks_a_window_and_a_control_and_copies_them() {
    // Scenario: the TS inspect test steps 1, 2, 5 and 6 (the controller calls of steps 3 and 4 have no e2e probe)
    run(vec![], |s| {
        open(s, "InspectWindow", "inspect-window", "s-tool-23")?;
        wait_id(s, "inspect-window", "iw-empty")?;
        // 1. Pick window: a click at (100, 100) is inside the editor only
        click(&mut s.client, "inspect-window", "iw-pick-window")?;
        pick_at(s, 100.0, 100.0)?;
        wait_text(s, "inspect-window", "iw-title", "Notes - Editor")?;
        wait_id(s, "inspect-window", "iw-settings")?;
        // 2. Copy all puts the properties on the clipboard
        put_text(s, "sentinel")?;
        click(&mut s.client, "inspect-window", "iw-copy")?;
        let text = wait_clipboard(s, |t| t != "sentinel")?;
        assert!(
            text.contains("Notes - Editor") && text.contains("notes") && text.contains("120"),
            "{text}"
        );
        // 3. Pick control: a click at (50, 50) is inside the Save button, which has no window settings
        click(&mut s.client, "inspect-window", "iw-pick-control")?;
        pick_at(s, 50.0, 50.0)?;
        wait_text(s, "inspect-window", "iw-title", "Save")?;
        wait_gone(s, "inspect-window", "iw-settings")?;
        put_text(s, "sentinel")?;
        click(&mut s.client, "inspect-window", "iw-copy")?;
        let text = wait_clipboard(s, |t| t != "sentinel")?;
        assert!(text.contains("Save"), "{text}");
        Ok(())
    });
}

/// Covers: [F-T-25][S-TOOL-23] FR-11: where the platform cannot keep another app's window on top or change its opacity
/// (macOS, `$TS` `window-inspector.ts` `MAC_TOPMOST_IMPOSSIBLE`), the Always on top switch and the Opacity slider are
/// disabled and say why; where it can they are enabled and say nothing. `refuseWindowSettings` in the fake window list
/// makes the fake controller answer like macOS.
#[test]
fn the_window_settings_are_disabled_where_the_platform_refuses_them() {
    // One run per platform behaviour: the picked window, the same two controls, read back from the screen
    let check = |windows: String, refused: bool| {
        run(vec![("SHAREX_E2E_FAKE_WINDOWS".to_owned(), windows)], |s| {
            open(s, "InspectWindow", "inspect-window", "s-tool-23")?;
            click(&mut s.client, "inspect-window", "iw-pick-window")?;
            pick_at(s, 100.0, 100.0)?;
            wait_id(s, "inspect-window", "iw-settings")?;
            // Both controls are drawn; whether they are enabled is what the platform decides
            for id in ["iw-topmost", "iw-opacity"] {
                let enabled = node(&mut s.client, "inspect-window", id).map(|n| n["enabled"].clone());
                assert_eq!(enabled, Some(json!(!refused)), "{id} refused={refused}");
            }
            // The two reasons are on screen only when the platform refuses
            for id in ["iw-topmost-impossible", "iw-opacity-unsupported"] {
                assert_eq!(drawn(s, "inspect-window", id), refused, "{id} refused={refused}");
            }
            // The wording of the reasons is `$TS`'s
            if refused {
                assert_eq!(
                    text_of(&mut s.client, "inspect-window", "iw-topmost-impossible"),
                    "Not possible on macOS: there is no public API to keep another application's window always on top."
                );
                assert_eq!(
                    text_of(&mut s.client, "inspect-window", "iw-opacity-unsupported"),
                    "Changing the opacity of a window is not supported on this platform"
                );
            }
            Ok(())
        });
    };
    // A platform that allows both (the control), then one that refuses both
    check(FAKE_WINDOWS.to_owned(), false);
    check(
        FAKE_WINDOWS.replace(
            r#""active":"101""#,
            r#""active":"101","refuseWindowSettings":true"#,
        ),
        true,
    );
}

/// Covers: [F-T-28][FS-15-14][S-TOOL-26] text is listed and previewed, an image gets a picture preview, Clear empties it
#[test]
fn the_clipboard_viewer_lists_text_and_an_image_and_clears() {
    // Scenario: the TS clipboard viewer test (text, image, empty)
    run(vec![], |s| {
        put_text(s, "hello viewer")?;
        open(s, "ClipboardViewer", "clipboard-viewer", "s-tool-26")?;
        wait_text(s, "clipboard-viewer", "cv-text", "hello viewer")?;
        // An image on the clipboard: the picture preview replaces the text
        let picture = folder("clipboard").join("clip.png");
        std::fs::write(&picture, solid_png()).unwrap();
        s.client.call(
            "platform.fake.clipboard.write",
            json!({ "file": picture.to_string_lossy() }),
        )?;
        click(&mut s.client, "clipboard-viewer", "cv-refresh")?;
        wait_id(s, "clipboard-viewer", "cv-image")?;
        // Clear empties the clipboard and the list
        click(&mut s.client, "clipboard-viewer", "cv-clear")?;
        wait_id(s, "clipboard-viewer", "cv-none")?;
        let held = read_clipboard(&mut s.client)?;
        assert!(
            held.text.is_none() && !held.has_image,
            "the clipboard still holds something"
        );
        Ok(())
    });
}

/// Covers: [F-T-29][FS-15-14][S-TOOL-27] the test starts in grayscale with its panel, a mode shows its controls, Close closes
#[test]
fn the_monitor_test_switches_modes_and_closes() {
    // Scenario: the TS monitor test steps (panel, mode controls, close)
    run(vec![], |s| {
        open(s, "MonitorTest", "monitor-test", "s-tool-27")?;
        wait_id(s, "monitor-test", "mt-panel")?;
        wait_id(s, "monitor-test", "mt-gray")?;
        click(&mut s.client, "monitor-test", "mt-mode-rgb")?;
        wait_id(s, "monitor-test", "mt-rgb")?;
        click(&mut s.client, "monitor-test", "mt-mode-pattern")?;
        wait_id(s, "monitor-test", "mt-pattern")?;
        click(&mut s.client, "monitor-test", "mt-close")?;
        wait_for(Duration::from_secs(15), "the window closes", || {
            s.client.inspect("monitor-test").is_err().then_some(())
        })
    });
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-22] the window list is shown, a chosen window fills the title and the options are
/// saved to the settings file
#[test]
fn the_borderless_window_lists_windows_and_saves_its_options() {
    // Scenario: the TS borderless tool steps (list, title, options saved)
    run(vec![], |s| {
        open(s, "BorderlessWindow", "borderless-window", "s-tool-22")?;
        wait_id(s, "borderless-window", "bw-list")?;
        fill(&mut s.client, "borderless-window", "bw-title", "Notes")?;
        // 1. The Close-after switch is saved at once (Original: BorderlessWindowViewModel.OnAutoCloseWindowChanged -> SaveOptions)
        click(&mut s.client, "borderless-window", "bw-close")?;
        // 2. The title is saved only by a successful Toggle (Original: BorderlessWindowViewModel.Toggle; `$TS`
        // window-tools-service.test.ts "remembers the title"): "Notes" matches the window "Notes - Editor". Toggle is
        // disabled while the title is empty, so wait until the typed title enabled it
        wait_for(Duration::from_secs(10), "Toggle enabled", || {
            let toggle = node(&mut s.client, "borderless-window", "bw-toggle")?;
            (toggle["enabled"] == true).then_some(())
        })?;
        click(&mut s.client, "borderless-window", "bw-toggle")?;
        // The options reach ApplicationConfig.json through the settings feature
        let file = s.personal_folder.join("ApplicationConfig.json");
        wait_for(Duration::from_secs(20), "the saved options", || {
            let text = std::fs::read_to_string(&file).ok()?;
            (text.contains("BorderlessWindowSettings")
                && text.contains("\"AutoCloseWindow\": true")
                && text.contains("\"WindowTitle\": \"Notes\""))
            .then_some(())
        })
        // A refused Toggle shows its reason on the error line: name it, it says why the title was not saved
        .map_err(|e| {
            let said = text_of(&mut s.client, "borderless-window", "bw-error");
            format!("{e}; the window's error line says {said:?}")
        })
    });
}

/// A fake `ping` first on PATH: a 12.5 ms reply while the flag file exists, a failure otherwise.
// The fake is a shell script; Windows starts `ping.exe` only, so it has no stand-in there
#[cfg(unix)]
fn fake_ping(dir: &Path, flag: &Path) -> String {
    use std::os::unix::fs::PermissionsExt;
    // The script lives in its own `bin` folder, which is put first on PATH below
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    // Exit 0 with a reply line while the flag file exists (line up), exit 1 once it is removed (line down)
    let script = format!(
        "#!/bin/sh\nif [ -f \"{}\" ]; then echo \"64 bytes from 1.1.1.1: icmp_seq=0 ttl=57 time=12.5 ms\"; exit 0; fi\nexit 1\n",
        flag.display()
    );
    std::fs::write(bin.join("ping"), script).unwrap();
    std::fs::set_permissions(bin.join("ping"), std::fs::Permissions::from_mode(0o755)).unwrap();
    format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default())
}

/// Covers: [F-T-30][FS-15-14][S-TOOL-28] a good line shows the tiles and a Connected event, a drop counts a disconnect,
/// events reach the log file, Copy all and Clear
#[cfg(unix)]
#[test]
fn the_network_monitor_shows_events_and_writes_the_log() {
    // Scenario: the TS network monitor test, steps 1-5, with the default 2 s interval
    let dir = folder("network");
    let flag = dir.join("ping-up");
    let path = fake_ping(&dir, &flag);
    std::fs::write(&flag, "").unwrap();
    run(vec![("PATH".to_owned(), path)], |s| {
        open(s, "NetworkMonitor", "network-monitor", "s-tool-28")?;
        // 1. The line is up
        wait_text(s, "network-monitor", "nm-status", "Connected.")?;
        wait_text(s, "network-monitor", "nm-current", "12.5 ms")?;
        wait_text(s, "network-monitor", "nm-average", "12.5 ms")?;
        wait_text(s, "network-monitor", "nm-availability", "100%")?;
        wait_text(s, "network-monitor", "nm-disconnects", "0")?;
        // 2. The line drops
        std::fs::remove_file(&flag).unwrap();
        wait_text(s, "network-monitor", "nm-status", "Disconnected.")?;
        wait_text(s, "network-monitor", "nm-disconnects", "1")?;
        wait_text(s, "network-monitor", "nm-current", "—")?;
        // 3. Both events are listed and written to the log file
        assert_eq!(count(s, "network-monitor", "nm-event"), 2);
        let log = s.personal_folder.join("Logs").join("NetworkMonitor.log");
        let lines = wait_for(Duration::from_secs(10), "the log lines", || {
            let text = std::fs::read_to_string(&log).ok()?;
            let lines: Vec<String> = text
                .lines()
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect();
            (lines.len() >= 2).then_some(lines)
        })?;
        let words: Vec<&str> = lines.iter().filter_map(|l| l.split(" - ").nth(1)).collect();
        assert_eq!(words, ["Connected.", "Disconnected."]);
        // 4. Pause stops the checks; Copy all copies the events
        click(&mut s.client, "network-monitor", "nm-pause")?;
        wait_id(s, "network-monitor", "nm-start")?;
        put_text(s, "sentinel")?;
        click(&mut s.client, "network-monitor", "nm-copy")?;
        let copied = wait_clipboard(s, |t| t != "sentinel")?;
        assert!(
            copied.contains("- Connected.") && copied.contains("- Disconnected."),
            "{copied}"
        );
        // 5. Clear empties the list and the file
        click(&mut s.client, "network-monitor", "nm-clear")?;
        wait_id(s, "network-monitor", "nm-no-events")?;
        wait_for(Duration::from_secs(10), "the log is cleared", || {
            std::fs::read_to_string(&log)
                .is_ok_and(|t| t.trim().is_empty())
                .then_some(())
        })
    });
}
