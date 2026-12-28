//! E2E of the region capture overlay on the real app (plan B-13, card R5-18; flow FS-05, screen S-CAP-01).
//!
//! The real overlay windows of the negative-origin layout (display "1" at x = -300, display "2" at 0,0) are driven through
//! the control channel with the mouse and the keyboard; the saved file proves what the capture produced. The overlay
//! publishes its state as the value of its root node `s-cap-01` (the `$TS` `data-*` attributes on one line).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{screenshot_files, trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// A display-layout fixture folder of the repository.
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts")
        .join(name)
        .canonicalize()
        .expect("the fixture folder exists")
}

/// Physical virtual-screen pixels: an editor with one child control on display 2 (which starts at 0,0).
const FAKE_WINDOWS: &str = r#"{"windows":[
  {"id":"101","title":"Notes - Editor","processName":"notes","bounds":{"x":20,"y":30,"width":120,"height":80}},
  {"id":"201","title":"Save","processName":"notes","bounds":{"x":30,"y":40,"width":40,"height":20},"parentId":"101"}],
  "active":"101"}"#;

/// The app with the negative-origin layout and the fake window list.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![
            (
                "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
                fixture("negative-origin").to_string_lossy().into_owned(),
            ),
            ("SHAREX_E2E_FAKE_WINDOWS".to_owned(), FAKE_WINDOWS.to_owned()),
        ],
        ..SessionOptions::default()
    }
}

/// Settings that only save the file, so a test never touches the real clipboard.
fn save_only() -> Value {
    json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" })
}

/// The overlay window of display `id`.
fn window(id: &str) -> String {
    format!("region-overlay-{id}")
}

/// The state line the overlay of display `id` publishes, once it is drawn.
fn overlay_state(s: &mut Session, id: &str) -> Option<String> {
    let tree = s.client.inspect(&window(id)).ok()?;
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some("s-cap-01"))
        .and_then(|n| n["value"].as_str().map(str::to_owned))
}

/// Starts a region job and waits for the overlay of display `id` and for the 500 ms input delay.
fn open_overlay(s: &mut Session, id: &str) -> Result<(), String> {
    trigger_job(
        &mut s.client,
        "capture.region",
        json!({ "settings": save_only() }),
    )?;
    wait_for(Duration::from_secs(15), "the overlay", || overlay_state(s, id))?;
    // Keys and the first clicks are ignored for 500 ms after the overlay appears
    std::thread::sleep(Duration::from_millis(700));
    Ok(())
}

/// Decodes a PNG file into its size and RGBA bytes.
fn decode(path: &std::path::Path) -> (u32, u32, Vec<u8>) {
    // Open and read the whole PNG into one buffer
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).expect("open")));
    let mut reader = decoder.read_info().expect("png header");
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).expect("png data");
    buffer.truncate(info.buffer_size());
    // Every colour type is turned into RGBA
    let rgba = match info.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        other @ (png::ColorType::Grayscale | png::ColorType::Indexed | png::ColorType::GrayscaleAlpha) => {
            panic!("unexpected colour type {other:?}")
        }
    };
    (info.width, info.height, rgba)
}

/// The rectangle `(x, y, w, h)` of a display picture as RGBA bytes.
fn crop(picture: &(u32, u32, Vec<u8>), x: u32, y: u32, w: u32, h: u32) -> Vec<u8> {
    // Copy the rows of the rectangle one by one
    let mut out = Vec::new();
    // One display row per iteration
    for row in y..y + h {
        let start = ((row * picture.0 + x) * 4) as usize;
        out.extend_from_slice(&picture.2[start..start + (w * 4) as usize]);
    }
    out
}

/// Covers: [F-RGN-01][F-RGN-04][FS-05-03] every display gets an overlay and a quick drag saves exactly the dragged rectangle
#[test]
fn a_quick_drag_saves_exactly_the_dragged_rectangle() {
    run_test(&APP, &options(), "capture_overlay", "drag", |s| {
        when_idle(&mut s.client)?;
        open_overlay(s, "2")?;
        // 1. The other display has its own overlay
        wait_for(Duration::from_secs(5), "the overlay of display 1", || overlay_state(s, "1"))?;
        // 2. Drag (50, 40) -> (150, 120) on display 2: quick capture completes on release
        s.client.call(
            "ui.drag",
            json!({ "from": { "x": 50.0, "y": 40.0 }, "to": { "x": 150.0, "y": 120.0 }, "viewport": window("2") }),
        )?;
        let personal = s.personal_folder.clone();
        let files = wait_for(Duration::from_secs(20), "a saved screenshot", || {
            Some(screenshot_files(&personal)).filter(|f| !f.is_empty())
        })?;
        when_idle(&mut s.client)?;
        // 3. The saved picture is the dragged rectangle of display 2's pixels
        let saved = decode(&files[0]);
        let display = decode(&fixture("negative-origin").join("display-2.png"));
        assert_eq!((saved.0, saved.1), (100, 80));
        assert!(saved.2 == crop(&display, 50, 40, 100, 80), "the saved pixels differ from the fixture");
        // 4. Both overlays are gone
        assert!(overlay_state(s, "2").is_none(), "the overlay is still drawn");
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-01] [PERF-SOAK] an overlay made for a capture is gone after it, on every display: after Esc and after a capture
/// that saved (the Rust meaning of the `$TS` "overlay is made again after the idle delay": an overlay here is created for one
/// request and dropped with it, so none is kept to be refreshed; plan v6 card X3-a).
#[test]
fn an_overlay_made_for_a_capture_is_gone_after_it() {
    run_test(&APP, &options(), "capture_overlay", "gone", |s| {
        when_idle(&mut s.client)?;
        // 1. Esc: both displays had an overlay, and neither draws one afterwards
        open_overlay(s, "2")?;
        wait_for(Duration::from_secs(5), "the overlay of display 1", || {
            overlay_state(s, "1")
        })?;
        cancel(s)?;
        // Each display lets go of its overlay
        for id in ["1", "2"] {
            wait_for(Duration::from_secs(5), "the overlay to go", || {
                overlay_state(s, id).is_none().then_some(())
            })
            .map_err(|e| format!("display {id} after Esc: {e}"))?;
        }
        // 2. A drag that saves: the same
        open_overlay(s, "2")?;
        drag(s, (50.0, 40.0), (150.0, 120.0), &[])?;
        saved(s, 1)?;
        // Each display lets go of its overlay
        for id in ["1", "2"] {
            wait_for(Duration::from_secs(5), "the overlay to go", || {
                overlay_state(s, id).is_none().then_some(())
            })
            .map_err(|e| format!("display {id} after a capture: {e}"))?;
        }
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-19][FS-05-04] a rectangle drawn in the overlay with the toolbar is part of the saved pixels
#[test]
fn an_annotation_drawn_in_the_overlay_is_flattened_into_the_saved_file() {
    run_test(&APP, &options(), "capture_overlay", "annotate", |s| {
        when_idle(&mut s.client)?;
        let settings = json!({
            "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile",
            "CaptureSettings": { "RegionCaptureOptions": { "QuickCapture": false } }
        });
        trigger_job(&mut s.client, "capture.region", json!({ "settings": settings }))?;
        wait_for(Duration::from_secs(15), "the overlay", || overlay_state(s, "2"))?;
        // The first 500 ms of input are ignored
        std::thread::sleep(Duration::from_millis(700));
        let on = window("2");
        // 1. Select (50, 40) -> (150, 120); without quick capture the overlay stays open
        s.client.call(
            "ui.drag",
            json!({ "from": { "x": 50.0, "y": 40.0 }, "to": { "x": 150.0, "y": 120.0 }, "viewport": on }),
        )?;
        // 2. Choose the Rectangle tool in the toolbar and draw inside the selection
        wait_for(Duration::from_secs(5), "the toolbar", || {
            s.client
                .call(
                    "ui.clickId",
                    json!({ "id": "region-tool-rectangle", "viewport": on }),
                )
                .ok()
        })?;
        s.client.call(
            "ui.drag",
            json!({ "from": { "x": 60.0, "y": 50.0 }, "to": { "x": 110.0, "y": 100.0 }, "viewport": on }),
        )?;
        // 3. Confirm with the toolbar
        s.client
            .call("ui.clickId", json!({ "id": "region-confirm", "viewport": on }))?;
        let personal = s.personal_folder.clone();
        let files = wait_for(Duration::from_secs(20), "a saved screenshot", || {
            Some(screenshot_files(&personal)).filter(|f| !f.is_empty())
        })?;
        when_idle(&mut s.client)?;
        // 4. The size is the selection and the pixels differ from the plain crop
        let saved = decode(&files[0]);
        let display = decode(&fixture("negative-origin").join("display-2.png"));
        assert_eq!((saved.0, saved.1), (100, 80));
        assert!(
            saved.2 != crop(&display, 50, 40, 100, 80),
            "the annotation is missing from the saved file"
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-01] the overlay is on screen within 150 ms of the request (measured with the fake capture)
#[test]
#[ignore = "quiet environment only (row N-28): run it with `cargo xtask e2e --quiet --suite capture_overlay`"]
fn the_overlay_appears_within_150_ms_of_the_request() {
    run_test(&APP, &options(), "capture_overlay", "latency", |s| {
        when_idle(&mut s.client)?;
        // Two warm-up rounds, then the measured one: the first overlay of a run pays one-off costs
        let mut best = Duration::MAX;
        // Four rounds: the best one is the steady-state latency
        for round in 0..4 {
            let started = std::time::Instant::now();
            trigger_job(
                &mut s.client,
                "capture.region",
                json!({ "settings": save_only() }),
            )?;
            // Poll tightly so the poll interval does not hide the real latency
            let end = started + Duration::from_secs(15);
            // Spin until the overlay publishes its state
            while overlay_state(s, "2").is_none() {
                // Give up after 15 s
                if std::time::Instant::now() > end {
                    // The overlay never appeared
                    return Err("the overlay never appeared".into());
                }
            }
            let took = started.elapsed();
            eprintln!("overlay latency round {round}: {took:?}");
            best = best.min(took);
            // Close it again with Escape (after the 500 ms input delay)
            std::thread::sleep(Duration::from_millis(700));
            s.client.escape_and_confirm(&window("2"))?;
            wait_for(Duration::from_secs(5), "the overlay to close", || {
                overlay_state(s, "2").is_none().then_some(())
            })?;
            when_idle(&mut s.client)?;
        }
        assert!(best < Duration::from_millis(150), "best latency {best:?}");
        Ok(())
    })
    .unwrap();
}

/// A region job with the region options `extra` merged over the defaults; waits for the overlay of display `id`.
fn open_with(s: &mut Session, job: &str, extra: Value, id: &str) -> Result<(), String> {
    let mut settings = save_only();
    settings["CaptureSettings"] = json!({ "RegionCaptureOptions": extra });
    trigger_job(&mut s.client, job, json!({ "settings": settings }))?;
    wait_for(Duration::from_secs(15), "the overlay", || overlay_state(s, id))?;
    // Keys and the first clicks are ignored for 500 ms after the overlay appears
    std::thread::sleep(Duration::from_millis(700));
    Ok(())
}

/// The overlay of display 2 with the options `extra`.
fn open2(s: &mut Session, extra: Value) -> Result<(), String> {
    settle(s)?;
    open_with(s, "capture.region", extra, "2")
}

/// Cancels whatever a failed test left open, then waits until the app is idle.
fn settle(s: &mut Session) -> Result<(), String> {
    // A leftover overlay would keep its job busy for ever; without one this fails and is fine
    let _ = s.client.escape_and_confirm(&window("2"));
    when_idle(&mut s.client)
}

/// One field of the published state line of display `id` (`info` is the last field and may hold anything).
fn field(s: &mut Session, id: &str, name: &str) -> Option<String> {
    let line = overlay_state(s, id)?;
    // `info` runs to the end of the line; the other fields end at the next `;`
    let start = line.find(&format!("{name}="))? + name.len() + 1;
    let rest = &line[start..];
    Some(
        // The info field is the whole rest; any other field ends at the next separator
        if name == "info" {
            rest
        } else {
            rest.split(';').next().unwrap_or("")
        }
        .to_owned(),
    )
}

/// Waits until a field of display 2 has `value`.
fn field_is(s: &mut Session, name: &str, value: &str) -> Result<(), String> {
    let mut last = String::new();
    wait_for(Duration::from_secs(5), &format!("{name} = {value}"), || {
        last = field(s, "2", name).unwrap_or_default();
        (last == value).then_some(())
    })
    .map_err(|e| format!("{e} (last: {last:?})"))
}

/// A mouse drag on display 2 (`mods` are held for the whole drag).
fn drag(s: &mut Session, from: (f64, f64), to: (f64, f64), mods: &[&str]) -> Result<(), String> {
    s.client.call(
        "ui.drag",
        json!({ "from": { "x": from.0, "y": from.1 }, "to": { "x": to.0, "y": to.1 }, "viewport": window("2"), "modifiers": mods }),
    )?;
    Ok(())
}

/// A click of `button` on display `id` (`double` for a double-click).
fn click(s: &mut Session, id: &str, at: (f64, f64), button: &str, double: bool) -> Result<(), String> {
    s.client.call(
        "ui.click",
        json!({ "x": at.0, "y": at.1, "button": button, "double": double, "viewport": window(id) }),
    )?;
    Ok(())
}

/// Moves the pointer over display 2.
fn hover(s: &mut Session, at: (f64, f64)) -> Result<(), String> {
    s.client.call(
        "ui.hover",
        json!({ "x": at.0, "y": at.1, "viewport": window("2") }),
    )?;
    Ok(())
}

/// One key on display 2.
fn key(s: &mut Session, name: &str, mods: &[&str]) -> Result<(), String> {
    s.client.call(
        "ui.key",
        json!({ "key": name, "modifiers": mods, "viewport": window("2") }),
    )?;
    Ok(())
}

/// One raw pointer step on display 2 (`down`, `move` or `up`).
fn pointer(s: &mut Session, action: &str, at: (f64, f64), button: &str, mods: &[&str]) -> Result<(), String> {
    s.client.call(
        "ui.pointer",
        json!({ "action": action, "x": at.0, "y": at.1, "button": button, "modifiers": mods, "viewport": window("2") }),
    )?;
    Ok(())
}

/// The saved pictures, oldest first, once there are `count` of them and the app is idle.
fn saved(s: &mut Session, count: usize) -> Result<Vec<(u32, u32, Vec<u8>)>, String> {
    let personal = s.personal_folder.clone();
    let mut files = wait_for(Duration::from_secs(20), "the saved screenshots", || {
        Some(screenshot_files(&personal)).filter(|f| f.len() >= count)
    })?;
    when_idle(&mut s.client)?;
    // The oldest file is first
    files.sort_by_key(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok());
    Ok(files.iter().map(|f| decode(f)).collect())
}

/// The size and first pixel of the newest of `count` saved pictures.
fn result(s: &mut Session, count: usize) -> Result<(u32, u32, Vec<u8>), String> {
    saved(s, count)?
        .pop()
        .ok_or_else(|| "no saved picture".to_owned())
}

/// Closes the overlay without a capture: Esc and Yes.
fn cancel(s: &mut Session) -> Result<(), String> {
    // An overlay that closed already fails this and is fine
    let _ = s.client.escape_and_confirm(&window("2"));
    when_idle(&mut s.client)
}

/// The RGB of the fixture pixel at virtual-screen (x, y) on the negative-origin layout.
fn fixture_pixel(x: i32, y: i32) -> [u8; 3] {
    // Display 1 starts at x = -300, display 2 at 0
    let (file, local) = if x < 0 {
        ("display-1.png", x + 300)
    } else {
        ("display-2.png", x)
    };
    let picture = decode(&fixture("negative-origin").join(file));
    let at = ((y as u32 * picture.0 + local as u32) * 4) as usize;
    [picture.2[at], picture.2[at + 1], picture.2[at + 2]]
}

/// The RGB of the first pixel of a decoded picture.
fn first_pixel(p: &(u32, u32, Vec<u8>)) -> [u8; 3] {
    [p.2[0], p.2[1], p.2[2]]
}

/// No screenshot file exists yet.
fn nothing_saved(s: &Session) -> bool {
    screenshot_files(&s.personal_folder).is_empty()
}

static FIRST: FileSession = OnceLock::new();

/// Covers: [F-CAP-13][FS-05-06] LastRegion without a remembered rectangle opens the region overlay like Region does
#[test]
fn last_region_without_a_memory_opens_the_overlay() {
    // The memory lives for the whole app run, so this test has an app of its own
    run_test(&FIRST, &options(), "capture_overlay", "last region none", |s| {
        settle(s)?;
        open_with(s, "capture.last_region", json!({}), "2")?;
        cancel(s)?;
        assert!(nothing_saved(s));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-04][FS-05-03] Shift makes the selection square
#[test]
fn shift_makes_the_selection_square() {
    run_test(&APP, &options(), "capture_overlay", "shift", |s| {
        open2(s, json!({ "QuickCapture": false }))?;
        // 1. Press, hold Shift, drag to a wide rectangle
        pointer(s, "down", (60.0, 50.0), "left", &[])?;
        pointer(s, "move", (140.0, 80.0), "left", &["shift"])?;
        pointer(s, "up", (140.0, 80.0), "left", &[])?;
        // 2. The selection is a square
        let sel = field(s, "2", "selection").unwrap_or_default();
        let n: Vec<f64> = sel.split(',').filter_map(|v| v.parse().ok()).collect();
        assert!(n.len() == 4 && n[2] == n[3] && n[2] > 40.0, "selection {sel}");
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-04][FS-05-03] Ctrl moves the selection while it is being created
#[test]
fn ctrl_moves_the_selection_while_it_is_created() {
    run_test(&APP, &options(), "capture_overlay", "ctrl", |s| {
        open2(s, json!({ "QuickCapture": false }))?;
        // 1. Create 40 x 30 at (50, 50)
        pointer(s, "down", (50.0, 50.0), "left", &[])?;
        pointer(s, "move", (90.0, 80.0), "left", &[])?;
        // 2. Ctrl held: moving carries the rectangle instead of resizing it
        pointer(s, "move", (130.0, 120.0), "left", &["ctrl"])?;
        pointer(s, "up", (130.0, 120.0), "left", &[])?;
        let sel = field(s, "2", "selection").unwrap_or_default();
        let n: Vec<f64> = sel.split(',').filter_map(|v| v.parse().ok()).collect();
        assert!(
            n.len() == 4 && n[2] == 40.0 && n[3] == 30.0,
            "size changed: {sel}"
        );
        assert!(n[0] != 50.0 || n[1] != 50.0, "the rectangle did not move: {sel}");
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-05][F-RGN-06][FS-05-03] without quick capture the selection stays; moving it and pressing Enter saves the moved rectangle
#[test]
fn adjust_mode_moves_the_selection_and_enter_saves_it() {
    run_test(&APP, &options(), "capture_overlay", "adjust", |s| {
        open2(s, json!({ "QuickCapture": false }))?;
        drag(s, (50.0, 40.0), (150.0, 120.0), &[])?;
        // 1. Adjust mode: nothing was captured yet
        field_is(s, "selection", "50,40,100,80")?;
        // 2. Dragging inside moves the selection by the mouse delta
        drag(s, (100.0, 80.0), (120.0, 90.0), &[])?;
        field_is(s, "selection", "70,50,100,80")?;
        // 3. Enter confirms
        key(s, "Enter", &[])?;
        let png = result(s, 1)?;
        assert_eq!(
            (png.0, png.1, first_pixel(&png)),
            (100, 80, fixture_pixel(70, 50))
        );
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-05][FS-05-03] dragging a resize node changes the size
#[test]
fn dragging_a_resize_node_changes_the_size() {
    run_test(&APP, &options(), "capture_overlay", "resize", |s| {
        open2(s, json!({ "QuickCapture": false }))?;
        drag(s, (50.0, 40.0), (150.0, 120.0), &[])?;
        // The south-east node sits on the bottom-right corner
        drag(s, (150.0, 120.0), (180.0, 140.0), &[])?;
        field_is(s, "selection", "50,40,130,100")?;
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-06][FS-05-03] a double-click inside the selection confirms it
#[test]
fn a_double_click_inside_the_selection_confirms_it() {
    // A second click inside a finished selection confirms it
    run_test(&APP, &options(), "capture_overlay", "double click", |s| {
        open2(s, json!({ "QuickCapture": false }))?;
        drag(s, (50.0, 40.0), (150.0, 120.0), &[])?;
        click(s, "2", (100.0, 80.0), "left", true)?;
        let png = result(s, 1)?;
        assert_eq!((png.0, png.1), (100, 80));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-07][FS-05-03] Space captures the whole virtual screen
#[test]
fn space_captures_the_whole_virtual_screen() {
    // Space takes the whole virtual screen
    run_test(&APP, &options(), "capture_overlay", "space", |s| {
        open2(s, json!({}))?;
        key(s, "Space", &[])?;
        let png = result(s, 1)?;
        assert_eq!((png.0, png.1), (700, 300));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-07][FS-05-03] Shift+~ captures the display under the pointer
#[test]
fn tilde_captures_the_display_under_the_pointer() {
    // Shift+Backtick takes the display under the pointer
    run_test(&APP, &options(), "capture_overlay", "tilde", |s| {
        open2(s, json!({}))?;
        hover(s, (100.0, 100.0))?;
        key(s, "Backtick", &["shift"])?;
        let png = result(s, 1)?;
        assert_eq!((png.0, png.1), (400, 300));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-08][FS-05-12] arrow keys move the OS cursor by 1 pixel and by 10 with Shift
#[test]
fn arrow_keys_warp_the_cursor() {
    run_test(&APP, &options(), "capture_overlay", "arrows", |s| {
        open2(s, json!({}))?;
        hover(s, (100.0, 100.0))?;
        key(s, "ArrowRight", &[])?;
        key(s, "ArrowDown", &["shift"])?;
        // Each key asked the window controller to warp the cursor
        wait_for(Duration::from_secs(5), "two warps", || {
            field(s, "2", "warps").filter(|w| w.split('|').count() >= 2)
        })
        .map(|w| assert!(w.starts_with("101,100|100,110"), "warps {w}"))?;
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-09][FS-05-03] Delete clears the selection; Esc asks: No keeps the overlay and its selection, Yes cancels
#[test]
fn delete_clears_and_escape_asks_before_it_cancels() {
    run_test(&APP, &options(), "capture_overlay", "delete", |s| {
        open2(s, json!({ "QuickCapture": false }))?;
        // 1. Delete removes the selection
        drag(s, (50.0, 40.0), (150.0, 120.0), &[])?;
        key(s, "Delete", &[])?;
        field_is(s, "selection", "none")?;
        // 2. With a selection, Esc asks; No keeps the selection
        drag(s, (50.0, 40.0), (150.0, 120.0), &[])?;
        let kept = field(s, "2", "selection");
        key(s, "Escape", &[])?;
        wait_for(Duration::from_secs(5), "the question", || {
            s.client
                .call(
                    "ui.clickId",
                    json!({ "id": "s-escape-no", "viewport": window("2") }),
                )
                .ok()
        })?;
        wait_for(Duration::from_secs(5), "the question gone", || {
            let tree = s.client.inspect(&window("2")).ok()?;
            let asked = sx_e2e_client::screens::test_ids_in(&tree)
                .iter()
                .any(|id| id == "s-escape");
            (!asked).then_some(())
        })?;
        assert_eq!(field(s, "2", "selection"), kept);
        assert!(kept.is_some_and(|k| k != "none"));
        // 3. Esc and Yes cancel the capture: no file, job over
        s.client.escape_and_confirm(&window("2"))?;
        when_idle(&mut s.client)?;
        assert!(nothing_saved(s));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-10][FS-05-03] Tab selects the region tool and Ctrl+H toggles the toolbar
#[test]
fn tab_selects_the_region_tool_and_ctrl_h_toggles_the_toolbar() {
    run_test(&APP, &options(), "capture_overlay", "tab", |s| {
        open2(s, json!({}))?;
        // 1. Middle-click swaps to another tool, Tab returns to the region tool
        click(s, "2", (100.0, 100.0), "middle", false)?;
        field_is(s, "regionTool", "false")?;
        key(s, "Tab", &[])?;
        field_is(s, "regionTool", "true")?;
        // 2. Ctrl+H flips the toolbar
        let before = field(s, "2", "toolbar");
        key(s, "H", &["ctrl"])?;
        wait_for(Duration::from_secs(5), "the toolbar flag", || {
            (field(s, "2", "toolbar") != before).then_some(())
        })?;
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-11][FS-05-03] a right-click with nothing selected cancels the capture
#[test]
fn a_right_click_with_nothing_selected_cancels() {
    // A right click without a selection closes the overlay and saves nothing
    run_test(&APP, &options(), "capture_overlay", "right click", |s| {
        open2(s, json!({}))?;
        click(s, "2", (100.0, 100.0), "right", false)?;
        when_idle(&mut s.client)?;
        assert!(nothing_saved(s) && overlay_state(s, "2").is_none());
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-12][FS-05-03] the middle button swaps the tool type
#[test]
fn the_middle_button_swaps_the_tool_type() {
    // Each middle click flips the tool type
    run_test(&APP, &options(), "capture_overlay", "middle", |s| {
        open2(s, json!({}))?;
        click(s, "2", (100.0, 100.0), "middle", false)?;
        field_is(s, "regionTool", "false")?;
        click(s, "2", (100.0, 100.0), "middle", false)?;
        field_is(s, "regionTool", "true")?;
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-13][FS-05-03] X1 (CaptureFullscreen) saves the whole virtual screen
#[test]
fn x1_saves_the_whole_virtual_screen() {
    // The X1 button saves the whole virtual screen
    run_test(&APP, &options(), "capture_overlay", "x1", |s| {
        open2(s, json!({}))?;
        click(s, "2", (100.0, 100.0), "x1", false)?;
        let png = result(s, 1)?;
        assert_eq!((png.0, png.1), (700, 300));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-14][FS-05-03] X2 (CaptureActiveMonitor) saves the display of the overlay that was clicked
#[test]
fn x2_saves_the_clicked_display() {
    // The X2 button saves the display that was clicked
    run_test(&APP, &options(), "capture_overlay", "x2", |s| {
        open2(s, json!({}))?;
        click(s, "2", (100.0, 100.0), "x2", false)?;
        let png = result(s, 1)?;
        assert_eq!((png.0, png.1), (400, 300));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-CAP-13][FS-05-06] CaptureLastRegion on a button, and the LastRegion job, repeat the last rectangle
#[test]
fn last_region_repeats_the_last_rectangle() {
    run_test(&APP, &options(), "capture_overlay", "last region", |s| {
        let x1 = json!({ "RegionCaptureActionX1Click": "CaptureLastRegion" });
        // 1. A rectangle is remembered by a normal region capture
        open2(s, x1.clone())?;
        drag(s, (50.0, 40.0), (150.0, 120.0), &[])?;
        result(s, 1)?;
        // 2. The next LastRegion job saves the same rectangle without any overlay
        let mut settings = save_only();
        settings["CaptureSettings"] = json!({ "RegionCaptureOptions": x1 });
        trigger_job(
            &mut s.client,
            "capture.last_region",
            json!({ "settings": settings }),
        )?;
        when_idle(&mut s.client)?;
        let second = result(s, 2)?;
        assert_eq!((second.0, second.1), (100, 80));
        // 3. The overlay's X1 action captures it again
        open2(s, x1)?;
        click(s, "2", (10.0, 10.0), "x1", false)?;
        let third = result(s, 3)?;
        assert_eq!((third.0, third.1), (100, 80));
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-15][FS-05-13] the mouse wheel changes the magnifier pixel count by 2
#[test]
fn the_wheel_changes_the_magnifier_pixel_count() {
    // The magnifier starts at 15 pixels; the wheel changes the count
    run_test(&APP, &options(), "capture_overlay", "wheel", |s| {
        open2(s, json!({}))?;
        hover(s, (100.0, 100.0))?;
        field_is(s, "count", "15")?;
        s.client.call(
            "ui.wheel",
            json!({ "x": 100.0, "y": 100.0, "dx": 0.0, "dy": 100.0, "viewport": window("2") }),
        )?;
        wait_for(Duration::from_secs(5), "the magnifier count", || {
            field(s, "2", "count").filter(|m| m != "15")
        })
        .map(|m| assert_eq!((m.parse::<i32>().unwrap_or(0) - 15).abs(), 2, "count {m}"))?;
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-16][FS-05-13] the magnifier can be switched off by option
#[test]
fn the_magnifier_can_be_switched_off() {
    // With the setting off the magnifier is not drawn
    run_test(&APP, &options(), "capture_overlay", "magnifier off", |s| {
        open2(s, json!({ "ShowMagnifier": false }))?;
        hover(s, (100.0, 100.0))?;
        field_is(s, "magnifier", "false")?;
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-17][FS-05-13] the custom info text expands the colour tokens of the pixel under the pointer
#[test]
fn the_info_text_expands_a_custom_format() {
    // A custom info text replaces its variables with the pointer position and the pixel colour
    run_test(&APP, &options(), "capture_overlay", "info", |s| {
        open2(
            s,
            json!({ "UseCustomInfoText": true, "CustomInfoText": "P $x,$y rgb $r $g $b" }),
        )?;
        hover(s, (100.0, 100.0))?;
        let [r, g, b] = fixture_pixel(100, 100);
        field_is(s, "info", &format!("P 100,100 rgb {r} {g} {b}"))?;
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-20][FS-05-13] the selection label shows the size
#[test]
fn the_selection_label_shows_the_size() {
    // The label of a selection shows its width and height
    run_test(&APP, &options(), "capture_overlay", "label", |s| {
        open2(s, json!({ "QuickCapture": false }))?;
        drag(s, (50.0, 40.0), (150.0, 120.0), &[])?;
        field_is(s, "label", "100 × 80")?;
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-03][F-RGN-21][FS-05-10] the smallest window under the pointer is highlighted and a click captures it
#[test]
fn the_smallest_window_wins_and_a_click_captures_it() {
    run_test(&APP, &options(), "capture_overlay", "window click", |s| {
        settle(s)?;
        let settings = save_only();
        trigger_job(&mut s.client, "capture.region", json!({ "settings": settings }))?;
        wait_for(Duration::from_secs(15), "the overlay", || overlay_state(s, "2"))?;
        std::thread::sleep(Duration::from_millis(700));
        // 1. The child control wins over its window
        hover(s, (40.0, 50.0))?;
        field_is(s, "hover", "201")?;
        // 2. Between the control and the window edge the window is highlighted
        hover(s, (120.0, 100.0))?;
        field_is(s, "hover", "101")?;
        // 3. A click adopts it; the saved picture is that window and its name is the date and time (X17: the window pattern
        //    no longer leads with the process name)
        click(s, "2", (120.0, 100.0), "left", false)?;
        let png = result(s, 1)?;
        assert_eq!((png.0, png.1), (120, 80));
        let names: Vec<String> = screenshot_files(&s.personal_folder)
            .iter()
            .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        // The default window pattern is the date-time pattern: `20261218084750123.png`, 17 digits (date, time, millisecond)
        let shape: Vec<String> = names
            .iter()
            .map(|n| {
                n.chars()
                    // Every digit becomes a 9, so only the shape of the name is compared
                    .map(|c| if c.is_ascii_digit() { '9' } else { c })
                    .collect()
            })
            .collect();
        assert!(shape == ["99999999999999999.png"], "{names:?}");
        Ok(())
    })
    .unwrap();
}

/// Covers: [F-RGN-03][FS-05-10] with window detection off nothing is highlighted
#[test]
fn with_window_detection_off_nothing_is_highlighted() {
    // With window detection off no window is highlighted
    run_test(&APP, &options(), "capture_overlay", "detect off", |s| {
        open2(s, json!({ "DetectWindows": false }))?;
        hover(s, (40.0, 50.0))?;
        field_is(s, "hover", "none")?;
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-21][FS-05-10] with control detection off only the window is found
#[test]
fn with_control_detection_off_only_the_window_is_found() {
    // With control detection off the window is highlighted instead of the control
    run_test(&APP, &options(), "capture_overlay", "controls off", |s| {
        open2(s, json!({ "DetectControls": false }))?;
        hover(s, (40.0, 50.0))?;
        field_is(s, "hover", "101")?;
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-03][FS-05-10] a drag of less than 5 px on a hovered window still captures the window
#[test]
fn a_tiny_drag_on_a_window_captures_the_window() {
    run_test(&APP, &options(), "capture_overlay", "tiny drag", |s| {
        open2(s, json!({}))?;
        hover(s, (120.0, 100.0))?;
        field_is(s, "hover", "101")?;
        // 2 px of movement is below the drag threshold, so the press is a click on the window
        pointer(s, "down", (120.0, 100.0), "left", &[])?;
        pointer(s, "move", (122.0, 101.0), "left", &[])?;
        pointer(s, "up", (122.0, 101.0), "left", &[])?;
        let png = result(s, 1)?;
        assert_eq!((png.0, png.1), (120, 80));
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-05-10] keys in the first 500 ms are ignored, the same key works afterwards
#[test]
fn keys_in_the_first_500_ms_are_ignored() {
    run_test(&APP, &options(), "capture_overlay", "first 500 ms", |s| {
        settle(s)?;
        trigger_job(
            &mut s.client,
            "capture.region",
            json!({ "settings": save_only() }),
        )?;
        wait_for(Duration::from_secs(15), "the overlay", || overlay_state(s, "2"))?;
        // 1. Space right after the overlay appeared does nothing
        key(s, "Space", &[])?;
        assert!(nothing_saved(s));
        // 2. After the delay the same key captures
        std::thread::sleep(Duration::from_millis(700));
        key(s, "Space", &[])?;
        let png = result(s, 1)?;
        assert_eq!((png.0, png.1), (700, 300));
        Ok(())
    })
    .unwrap();
}

/// Covers: [FS-05-10] a right-press while creating cancels the creation only
#[test]
fn a_right_press_while_creating_cancels_only_the_creation() {
    run_test(&APP, &options(), "capture_overlay", "right while creating", |s| {
        open2(s, json!({ "QuickCapture": false }))?;
        pointer(s, "down", (50.0, 40.0), "left", &[])?;
        pointer(s, "move", (120.0, 90.0), "left", &[])?;
        pointer(s, "down", (120.0, 90.0), "right", &[])?;
        pointer(s, "up", (120.0, 90.0), "right", &[])?;
        pointer(s, "up", (120.0, 90.0), "left", &[])?;
        // The overlay is still there with no selection
        field_is(s, "selection", "none")?;
        cancel(s)
    })
    .unwrap();
}

/// Covers: [FS-05-11] active monitor mode shows one overlay, on the display under the cursor
#[test]
#[ignore = "the e2e fakes have no controllable cursor position: owner B-13 follow-up, NOT-VERIFIED.md"]
fn active_monitor_mode_shows_one_overlay() {
    run_test(&APP, &options(), "capture_overlay", "active monitor", |s| {
        open_with(s, "capture.region", json!({ "ActiveMonitorMode": true }), "1")?;
        assert!(
            overlay_state(s, "2").is_none(),
            "the other display has an overlay"
        );
        cancel(s)
    })
    .unwrap();
}

/// Covers: [F-RGN-18][FS-05-13] the dim strength darkens the frozen frame by that percentage
#[test]
fn the_dim_strength_darkens_the_frame() {
    run_test(&APP, &options(), "capture_overlay", "dim", |s| {
        open2(
            s,
            json!({ "BackgroundDimStrength": 50, "ShowCenterCrosshair": false }),
        )?;
        // Far from the pointer: fixture x (1 - 0.5)
        hover(s, (300.0, 250.0))?;
        std::thread::sleep(Duration::from_millis(400));
        let shot = decode_bytes(&s.client.screenshot(&window("2"))?);
        let scale = shot.0 as f64 / 400.0;
        // A point right of x 300: X11 has no place left of 0, so a window manager moves the 300 wide overlay of display 1 onto this one
        let (x, y) = (380, 20);
        let at = (((f64::from(y) * scale) as u32 * shot.0 + (f64::from(x) * scale) as u32) * 4) as usize;
        let [r, g, _] = fixture_pixel(x, y);
        // The dimmed pixel is half the fixture (screen colour management allows a few levels)
        assert!(
            (i32::from(shot.2[at]) - i32::from(r) / 2).abs() <= 6,
            "red {} vs {}",
            shot.2[at],
            r / 2
        );
        assert!(
            (i32::from(shot.2[at + 1]) - i32::from(g) / 2).abs() <= 6,
            "green {}",
            shot.2[at + 1]
        );
        cancel(s)
    })
    .unwrap();
}

/// Decodes PNG bytes into its size and RGBA bytes.
fn decode_bytes(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    // Open and read the whole PNG into one buffer
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .expect("png header");
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).expect("png data");
    buffer.truncate(info.buffer_size());
    // Three-channel pictures get an opaque alpha
    let rgba = if info.color_type == png::ColorType::Rgb {
        buffer.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect()
    } else {
        buffer
    };
    (info.width, info.height, rgba)
}

/// Covers: [F-RGN-18][FS-05-13] the centre crosshair draws a white arm through the pointer
#[test]
fn the_crosshair_draws_lines_through_the_pointer() {
    run_test(&APP, &options(), "capture_overlay", "crosshair", |s| {
        // 1. The arm is drawn with the centre crosshair and absent without it
        let mut pixels = Vec::new();
        // Both settings are measured on the same pixel
        for on in [false, true] {
            open2(
                s,
                json!({ "ShowCenterCrosshair": on, "ShowScreenCrosshair": false, "ShowMagnifier": false }),
            )?;
            hover(s, (200.0, 150.0))?;
            std::thread::sleep(Duration::from_millis(400));
            let shot = decode_bytes(&s.client.screenshot(&window("2"))?);
            let scale = shot.0 as f64 / 400.0;
            let at = (((150.0 * scale) as u32 * shot.0 + (205.0 * scale) as u32) * 4) as usize;
            pixels.push(shot.2[at]);
            cancel(s)?;
        }
        assert_ne!(pixels[0], pixels[1], "the crosshair arm is not drawn: {pixels:?}");
        Ok(())
    })
    .unwrap();
}
