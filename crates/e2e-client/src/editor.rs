//! Helpers of the editor, effects, pin and viewer E2E suites (plan R6-07).
//!
//! Original: none. Ported from: `$TS apps/desktop/e2e/support/editor.ts` (`openInEditor`, `core`, `pictureSize`,
//! `toScreen`, `drag`). The `$TS` hook `window.__sharexEditor` is the app's `editor.probe` method here.

use crate::client::Client;
use crate::harness::{trigger_job, wait_for};
use crate::screens::test_ids_in;
use crate::session::Session;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a window or a state change may take.
pub const WAIT: Duration = Duration::from_secs(15);

/// The bytes of a PNG of one colour.
pub fn png_bytes(width: u32, height: u32, rgba: [u8; 4]) -> Result<Vec<u8>, String> {
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    // Every pixel is the same colour
    for _ in 0..width * height {
        data.extend_from_slice(&rgba);
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&data).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Writes a PNG of one colour.
pub fn write_png(path: &Path, width: u32, height: u32, rgba: [u8; 4]) -> Result<(), String> {
    // The folder may not exist yet
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, png_bytes(width, height, rgba)?).map_err(|e| e.to_string())
}

/// Puts a grey picture on the clipboard (the `$TS` `putClipboardImage`).
pub fn put_clipboard_image(s: &mut Session, width: u32, height: u32) -> Result<(), String> {
    let file = s.personal_folder.join("clipboard-source.png");
    write_png(&file, width, height, [128, 128, 128, 255])?;
    s.client
        .call(
            "platform.fake.clipboard.write",
            json!({ "file": file.to_string_lossy() }),
        )
        .map(|_| ())
}

/// Replaces the text of the field `id`: focus, select all, type.
pub fn fill(client: &mut Client, viewport: &str, id: &str, text: &str) -> Result<(), String> {
    click(client, viewport, id)?;
    // The click moves the focus on the next frame; keys sent before it would go to the old widget
    std::thread::sleep(Duration::from_millis(200));
    // A radio button that was clicked just before keeps the first click away from the field: click again
    click(client, viewport, id)?;
    std::thread::sleep(Duration::from_millis(200));
    client.call(
        "ui.key",
        json!({ "key": "A", "modifiers": ["command"], "viewport": viewport }),
    )?;
    // An empty text only deletes the selection: typing nothing would leave it standing
    if text.is_empty() {
        client.call("ui.key", json!({ "key": "Backspace", "viewport": viewport }))?;
    } else {
        client.call("ui.text", json!({ "text": text, "viewport": viewport }))?;
    }
    // The typed text reaches the state one frame later; a click right after would still see the old state
    std::thread::sleep(Duration::from_millis(250));
    Ok(())
}

/// Clicks `id` until `done` holds for the probe: the first click after a layout change can be swallowed, so it is repeated.
pub fn click_until(client: &mut Client, id: &str, done: impl Fn(&Value) -> bool) -> Result<Value, String> {
    // Three tries, each given a second to show its effect
    for _ in 0..3 {
        click_ed(client, id)?;
        let deadline = std::time::Instant::now() + Duration::from_millis(1500);
        // Poll the probe until the effect shows or the try runs out
        while std::time::Instant::now() < deadline {
            let state = probe(client)?;
            // The effect is there: done
            if done(&state) {
                return Ok(state);
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }
    Err(format!("clicking {id} never had its effect"))
}

/// Types a number into a number field of the editor and presses Enter: the field commits its text when it loses focus.
pub fn fill_number(client: &mut Client, id: &str, text: &str) -> Result<(), String> {
    fill(client, "editor", id, text)?;
    key(client, "Enter", &[])?;
    // The committed value reaches the dialog's draft one frame later
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}

/// The window state of the editor's last frame (`null` while no editor window has drawn).
pub fn probe(client: &mut Client) -> Result<Value, String> {
    client.call("editor.probe", json!({}))
}

/// Waits until the probe satisfies `ready`; returns that snapshot.
pub fn wait_probe(client: &mut Client, label: &str, ready: impl Fn(&Value) -> bool) -> Result<Value, String> {
    wait_for(WAIT, label, || {
        let state = probe(client).ok()?;
        // A snapshot that is still null has no window behind it
        if !state.is_null() && ready(&state) {
            return Some(state);
        }
        // Not yet: the window draws only on input, so wake it for the next poll
        nudge(client);
        None
    })
}

/// Makes the editor window draw one more frame (a pointer move outside it changes nothing).
pub fn nudge(client: &mut Client) {
    let _ = client.call("ui.hover", json!({ "x": -5.0, "y": -5.0, "viewport": "editor" }));
}

/// The number at `key` of a snapshot (0 when absent).
#[must_use]
pub fn num(state: &Value, key: &str) -> f64 {
    state.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

/// The annotations of a snapshot.
#[must_use]
pub fn annotations(state: &Value) -> Vec<Value> {
    state
        .get("annotations")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// The ids the editor window draws now.
#[must_use]
pub fn ids(client: &mut Client) -> Vec<String> {
    client
        .inspect("editor")
        .map(|t| test_ids_in(&t))
        .unwrap_or_default()
}

/// Waits until the editor window draws `id`.
pub fn wait_id(client: &mut Client, id: &str) -> Result<(), String> {
    let deadline = std::time::Instant::now() + WAIT;
    // Poll until the node is drawn
    loop {
        // Found: done
        if ids(client).iter().any(|i| i == id) {
            // A node that just appeared still shifts its neighbours for a frame: let the layout settle
            std::thread::sleep(Duration::from_millis(200));
            // The id is drawn: the wait is over
            return Ok(());
        }
        // A timeout names what the window did draw, which tells a missing dialog from a missing window
        if std::time::Instant::now() >= deadline {
            let raw = format!("{:?}", client.inspect("editor"));
            return Err(format!(
                "timed out waiting for {id}; drawn: {:?}; inspect: {}",
                ids(client),
                raw.chars().take(600).collect::<String>()
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Waits until the editor window no longer draws `id`.
pub fn wait_no_id(client: &mut Client, id: &str) -> Result<(), String> {
    let deadline = std::time::Instant::now() + WAIT;
    // Poll until the node is gone
    loop {
        // Gone: done
        if !ids(client).iter().any(|i| i == id) {
            return Ok(());
        }
        // The tree lags one frame behind the state: wake the window
        nudge(client);
        // A timeout names what is still drawn
        if std::time::Instant::now() >= deadline {
            return Err(format!(
                "{id} is still drawn: {:?}; state: {:?}",
                ids(client),
                probe(client)
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Clicks a test id of a viewport.
pub fn click(client: &mut Client, viewport: &str, id: &str) -> Result<(), String> {
    let deadline = std::time::Instant::now() + WAIT;
    // The node may not be drawn yet right after a state change: retry until it is
    loop {
        let result = client.call("ui.clickId", json!({ "id": id, "viewport": viewport }));
        // A hit, or the time is up: report as is
        if result.is_ok() || std::time::Instant::now() >= deadline {
            return result.map(|_| ());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Clicks a test id of the editor window.
pub fn click_ed(client: &mut Client, id: &str) -> Result<(), String> {
    click(client, "editor", id)
}

/// Types into the field `id` of the editor window.
pub fn type_into(client: &mut Client, id: &str, text: &str) -> Result<(), String> {
    client
        .call("ui.text", json!({ "id": id, "text": text, "viewport": "editor" }))
        .map(|_| ())
}

/// Presses a key in the editor window.
pub fn key(client: &mut Client, key: &str, modifiers: &[&str]) -> Result<(), String> {
    client
        .call(
            "ui.key",
            json!({ "key": key, "modifiers": modifiers, "viewport": "editor" }),
        )
        .map(|_| ())
}

/// Writes a picture and opens it in the editor; returns its path once the picture is loaded.
pub fn open_editor(
    s: &mut Session,
    name: &str,
    width: u32,
    height: u32,
    rgba: [u8; 4],
) -> Result<PathBuf, String> {
    let file = s.personal_folder.join("editor-source").join(name);
    write_png(&file, width, height, rgba)?;
    open_file(s, &file, width, height)?;
    Ok(file)
}

/// Opens an existing picture file in the editor and waits for its pixels.
pub fn open_file(s: &mut Session, file: &Path, width: u32, height: u32) -> Result<(), String> {
    trigger_job(
        &mut s.client,
        "editor.open",
        json!({ "file": file.to_string_lossy() }),
    )?;
    wait_probe(&mut s.client, "the picture loaded", |p| {
        p["hasPicture"] == true && num(p, "width") as u32 == width && num(p, "height") as u32 == height
    })
    .map(|_| ())
}

/// The screen position of an image point (the `$TS` `toScreen`).
pub fn to_screen(state: &Value, x: f64, y: f64) -> Result<(f64, f64), String> {
    let canvas = state
        .get("canvas")
        .filter(|c| !c.is_null())
        .ok_or("the canvas has not drawn")?;
    let at = |key: &str| canvas.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    let zoom = num(state, "zoom");
    Ok((
        zoom.mul_add(x, at("x") + num(state, "offsetX")),
        zoom.mul_add(y, at("y") + num(state, "offsetY")),
    ))
}

/// Drags between two image points with the left button (the `$TS` `drag`).
pub fn drag_image(client: &mut Client, from: (f64, f64), to: (f64, f64)) -> Result<(), String> {
    let state = probe(client)?;
    let (x0, y0) = to_screen(&state, from.0, from.1)?;
    let (x1, y1) = to_screen(&state, to.0, to.1)?;
    client
        .call(
            "ui.drag",
            json!({ "from": { "x": x0, "y": y0 }, "to": { "x": x1, "y": y1 }, "viewport": "editor" }),
        )
        .map(|_| ())
}

/// Clicks an image point.
pub fn click_image(client: &mut Client, at: (f64, f64)) -> Result<(), String> {
    let state = probe(client)?;
    let (x, y) = to_screen(&state, at.0, at.1)?;
    client
        .call("ui.click", json!({ "x": x, "y": y, "viewport": "editor" }))
        .map(|_| ())
}

/// Queues the answer of the next native dialog (`kind`: open, save, folder or color); `None` cancels it.
pub fn answer_dialog(client: &mut Client, kind: &str, path: Option<&Path>) -> Result<(), String> {
    client
        .call(
            "platform.fake.dialogs.answer",
            json!({ "kind": kind, "path": path.map(|p| p.to_string_lossy().into_owned()) }),
        )
        .map(|_| ())
}

/// Selects a tool through its toolbar button and waits until the editor has it.
pub fn select_tool(client: &mut Client, tool: &str) -> Result<(), String> {
    click_ed(client, &format!("tb-{tool}"))?;
    wait_probe(client, tool, |p| p["tool"] == tool)?;
    // The option bar of the tool changes the canvas' place one frame later: a pointer move off the canvas draws that frame
    client.call("ui.hover", json!({ "x": -5.0, "y": -5.0, "viewport": "editor" }))?;
    std::thread::sleep(Duration::from_millis(500));
    Ok(())
}

/// Every text the editor window shows now.
#[must_use]
pub fn texts(client: &mut Client) -> Vec<String> {
    client
        .inspect("editor")
        .map(|t| crate::screens::texts_in(&t))
        .unwrap_or_default()
}

/// Waits until some text of the editor window contains `needle`.
pub fn wait_text(client: &mut Client, needle: &str) -> Result<String, String> {
    let deadline = std::time::Instant::now() + WAIT;
    // Poll until a text contains the needle
    loop {
        let all = texts(client);
        // Found: answer the whole text (a wrapped label also lists each row on its own, so the longest match is the label)
        if let Some(found) = all.iter().filter(|t| t.contains(needle)).max_by_key(|t| t.len()) {
            return Ok(found.clone());
        }
        // A timeout lists the texts that were there instead
        if std::time::Instant::now() >= deadline {
            return Err(format!("no text contains {needle:?}; drawn: {all:?}"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The label or value of the widget `id` in `viewport` (empty when it is not drawn).
#[must_use]
pub fn text_of(client: &mut Client, viewport: &str, id: &str) -> String {
    let tree = client.inspect(viewport).unwrap_or(Value::Null);
    let nodes = tree["nodes"].as_array().cloned().unwrap_or_default();
    // The first node with this id carries the text
    nodes
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .and_then(|n| {
            n["value"]
                .as_str()
                .filter(|v| !v.is_empty())
                .or_else(|| n["label"].as_str())
        })
        .unwrap_or_default()
        .to_owned()
}

/// Sets a setting of the `application` document through the engine.
pub fn set_setting(client: &mut Client, path: &str, value: Value) -> Result<(), String> {
    trigger_job(
        client,
        "settings.set",
        json!({ "section": "application", "path": path, "value": value }),
    )
    .map(|_| ())
}

/// Waits until the editor window is gone (no id of it is drawn and the probe says nothing is open).
pub fn wait_closed(client: &mut Client) -> Result<(), String> {
    wait_for(WAIT, "the editor closed", || ids(client).is_empty().then_some(()))
}

/// Starts the app, runs one test body and always closes the app (a panic in the body is passed on after the close).
#[allow(clippy::panic)] // a failed case must fail its test with the message
pub fn run(app: &str, body: impl FnOnce(&mut Session) -> Result<(), String>) {
    let options = crate::session::SessionOptions {
        app: app.into(),
        ..crate::session::SessionOptions::default()
    };
    let mut s = Session::start(&options).unwrap_or_else(|e| panic!("the app did not start: {e}"));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(&mut s)));
    s.close();
    // A failed body or a panic in it fails the test after the app is closed
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(message)) => panic!("{message}"),
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

/// Opens the editor on its start screen and waits for it.
pub fn open_start(client: &mut Client) -> Result<(), String> {
    trigger_job(client, "editor.open", json!({}))?;
    wait_id(client, "editor-start-new")
}

/// Fails with `what` unless `cond` holds.
pub fn check(cond: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    // A broken expectation reports its own message
    if cond { Ok(()) } else { Err(what()) }
}

/// Queues one core command for the editor window (`editor.core`: the stand-in of `$TS` `core(page, "(c) => …")`).
pub fn core(client: &mut Client, command: Value) -> Result<(), String> {
    client.call("editor.core", command).map(|_| ())
}

/// Scrolls the panel holding `id` with the wheel until the widget lies inside the editor's canvas band, then clicks it.
pub fn click_scrolled(client: &mut Client, id: &str) -> Result<(), String> {
    click_scrolled_with(client, id, false)
}

/// Like `click_scrolled`, with a right click when `right` is set.
pub fn click_scrolled_with(client: &mut Client, id: &str, right: bool) -> Result<(), String> {
    let canvas = probe(client)?["canvas"].clone();
    let (top, bottom) = (
        canvas["y"].as_f64().unwrap_or(0.0),
        canvas["y"].as_f64().unwrap_or(0.0) + canvas["height"].as_f64().unwrap_or(600.0),
    );
    // A bounded number of wheel notches brings any row of the list into view
    for _ in 0..40 {
        let tree = client.inspect("editor")?;
        let node = tree["nodes"]
            .as_array()
            .and_then(|n| n.iter().find(|x| x["id"] == id).cloned());
        // The node is not in the tree yet: poll again
        let Some(node) = node else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let (x0, y0, x1, y1) = (
            node["bounds"][0].as_f64().unwrap_or(0.0),
            node["bounds"][1].as_f64().unwrap_or(0.0),
            node["bounds"][2].as_f64().unwrap_or(0.0),
            node["bounds"][3].as_f64().unwrap_or(0.0),
        );
        // Inside the band: ready to click
        if y0 >= top + 20.0 && y1 <= bottom - 20.0 {
            // The tree lags the layout: click only when a second read, later, agrees with the first
            std::thread::sleep(Duration::from_millis(600));
            let again = client.inspect("editor")?;
            let same = again["nodes"]
                .as_array()
                .and_then(|n| n.iter().find(|x| x["id"] == id))
                .is_some_and(|x| x["bounds"][1].as_f64() == Some(y0));
            // A moved node is measured again
            if !same {
                continue;
            }
            // Click only once the position is stable
            return if right {
                right_click_id(client, id)
            } else {
                click_ed(client, id)
            };
        }
        // Past the bottom edge scrolls the content up by the overshoot, above the top edge scrolls it down
        let dy = if y1 > bottom - 20.0 {
            -(y1 - (bottom - 20.0) + 10.0).clamp(20.0, 600.0)
        } else {
            (top + 20.0 - y0 + 10.0).clamp(20.0, 600.0)
        };
        client.call(
            "ui.wheel",
            json!({ "x": (x0 + x1) / 2.0, "y": (top + bottom) / 2.0, "dy": dy, "viewport": "editor" }),
        )?;
        std::thread::sleep(Duration::from_millis(600));
    }
    Err(format!(
        "could not scroll {id} into view (canvas band {top}..{bottom}, canvas {canvas})"
    ))
}

/// The decoded pixels of a PNG.
fn pixels_of(png: &[u8]) -> Result<Vec<u8>, String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .map_err(|e| e.to_string())?;
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
    // The buffer can be larger than the frame: keep the frame's bytes only
    data.truncate(info.buffer_size());
    Ok(data)
}

/// A screenshot of the viewport once the window has settled. The window draws only on input, so right after a resize
/// or a state change the capture can be the surface before its first frame (one flat colour) or the frame before the
/// change. Such a shot is thrown away: the window is woken and shot again until two shots in a row are identical
/// and not flat.
fn painted_shot(client: &mut Client, viewport: &str) -> Result<Vec<u8>, String> {
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    let mut previous: Option<Vec<u8>> = None;
    // Shoot, wake, shoot again until two shots agree or the time is up
    loop {
        let png = client.screenshot(viewport)?;
        let pixels = pixels_of(&png)?;
        // A picture whose bytes all repeat its first pixel has nothing painted on it
        let flat = pixels.chunks(4).all(|p| p == &pixels[..p.len()]);
        // Settled: not flat and the same as the shot before it
        if !flat && previous.as_ref() == Some(&pixels) {
            return Ok(png);
        }
        // Out of time: hand the shot over, the compare then fails with a diff to look at
        if std::time::Instant::now() >= deadline {
            return Ok(png);
        }
        previous = Some(pixels);
        // Wake the window so it draws, then look again
        nudge(client);
        std::thread::sleep(Duration::from_millis(400));
    }
}

/// Compares the viewport with the baseline `name` (dark theme) under `root`; the pointer rests off the window first.
pub fn expect_baseline(client: &mut Client, viewport: &str, root: &Path, name: &str) -> Result<(), String> {
    // The pointer rests far outside so no row or button shows a hover state
    client.call("ui.hover", json!({ "x": -5.0, "y": -5.0, "viewport": viewport }))?;
    std::thread::sleep(Duration::from_millis(700));
    let png = painted_shot(client, viewport)?;
    let update = crate::visual::Update::from_env(std::env::var("UPDATE_BASELINES").ok().as_deref());
    // A difference or a missing baseline is the case's failure
    match crate::visual::compare_baseline(
        root,
        std::env::consts::OS,
        name,
        crate::screens::Theme::Dark,
        &png,
        update,
    )? {
        Some(message) => Err(message),
        None => Ok(()),
    }
}

/// Like [`expect_baseline`], for the top `percent` of the picture: a window that covers the screen shows the Dock at its
/// foot, which belongs to the desktop and not to the design.
pub fn expect_baseline_top(
    client: &mut Client,
    viewport: &str,
    root: &Path,
    name: &str,
    percent: u32,
) -> Result<(), String> {
    // The pointer rests far outside so no button shows a hover state
    client.call("ui.hover", json!({ "x": -5.0, "y": -5.0, "viewport": viewport }))?;
    std::thread::sleep(Duration::from_millis(700));
    let full = painted_shot(client, viewport)?;
    // Decode, keep the top rows and encode again
    let mut reader = png::Decoder::new(std::io::Cursor::new(full))
        .read_info()
        .map_err(|e| e.to_string())?;
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
    let rows = (info.height * percent / 100).max(1);
    let row_bytes = info.line_size;
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, info.width, rows);
        encoder.set_color(info.color_type);
        encoder.set_depth(info.bit_depth);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(&data[..row_bytes * rows as usize])
            .map_err(|e| e.to_string())?;
    }
    let update = crate::visual::Update::from_env(std::env::var("UPDATE_BASELINES").ok().as_deref());
    // A difference or a missing baseline is the case's failure
    match crate::visual::compare_baseline(
        root,
        std::env::consts::OS,
        name,
        crate::screens::Theme::Dark,
        &out,
        update,
    )? {
        Some(message) => Err(message),
        None => Ok(()),
    }
}

/// Resizes the viewport to `width` x `height` points and waits for the layout to follow.
pub fn resize(client: &mut Client, viewport: &str, width: f64, height: f64) -> Result<(), String> {
    client.call(
        "ui.resize",
        json!({ "width": width, "height": height, "viewport": viewport }),
    )?;
    std::thread::sleep(Duration::from_millis(800));
    // A pointer move off the window draws the frame that lays the centred bars out for the new size, so a click right after
    // reads their final place
    client.call("ui.hover", json!({ "x": -5.0, "y": -5.0, "viewport": viewport }))?;
    std::thread::sleep(Duration::from_millis(300));
    Ok(())
}

/// The folder of a display-layout fixture (`fixtures/display-layouts/<name>`).
#[must_use]
pub fn layout(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts")
        .join(name)
}

/// Like [`run`], with the screen replaced by the display-layout fixture `layout_name` (captures return its pixels).
#[allow(clippy::panic)] // a failed case must fail its test with the message
pub fn run_on_screen(app: &str, layout_name: &str, body: impl FnOnce(&mut Session) -> Result<(), String>) {
    let options = crate::session::SessionOptions {
        app: app.into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout(layout_name).to_string_lossy().into_owned(),
        )],
        ..crate::session::SessionOptions::default()
    };
    let mut s = Session::start(&options).unwrap_or_else(|e| panic!("the app did not start: {e}"));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(&mut s)));
    s.close();
    // A failed body or a panic in it fails the test after the app is closed
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(message)) => panic!("{message}"),
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

/// Captures the 320 x 200 fixture screen with the after-capture `flags` and waits for the task editor on that picture.
pub fn task_editor(s: &mut Session, flags: &str) -> Result<Value, String> {
    // The capture runs with the given after-capture flags, then the editor opens on its picture
    crate::pipeline::start_capture(&mut s.client, flags)?;
    let state = wait_probe(&mut s.client, "the capture in the editor", |p| {
        p["hasPicture"] == true
    })?;
    wait_id(&mut s.client, "bb-continue")?;
    Ok(state)
}

/// A white picture of `width` x `height` open in the editor, with the Rectangle-free default tool.
pub fn blank(s: &mut Session, width: u32, height: u32) -> Result<(), String> {
    open_editor(s, "blank.png", width, height, [255, 255, 255, 255]).map(|_| ())
}

/// Each text annotation as (text, x, y) where its glyphs start: the box moved in by the drawing inset (8 px + the outline).
#[must_use]
pub fn text_origins(state: &Value) -> Vec<(String, i64, i64)> {
    annotations(state)
        .iter()
        .map(|a| {
            let inset = 8.0 + a["strokeWidth"].as_f64().unwrap_or(0.0);
            (
                a["text"].as_str().unwrap_or_default().to_owned(),
                (a["x"].as_f64().unwrap_or(0.0) + inset).round() as i64,
                (a["y"].as_f64().unwrap_or(0.0) + inset).round() as i64,
            )
        })
        .collect()
}

/// Double clicks an image point.
pub fn double_click_image(client: &mut Client, at: (f64, f64)) -> Result<(), String> {
    let state = probe(client)?;
    let (x, y) = to_screen(&state, at.0, at.1)?;
    client
        .call(
            "ui.click",
            json!({ "x": x, "y": y, "double": true, "viewport": "editor" }),
        )
        .map(|_| ())
}

/// Right clicks an image point.
pub fn right_click_image(client: &mut Client, at: (f64, f64)) -> Result<(), String> {
    let state = probe(client)?;
    let (x, y) = to_screen(&state, at.0, at.1)?;
    client
        .call(
            "ui.click",
            json!({ "x": x, "y": y, "button": "right", "viewport": "editor" }),
        )
        .map(|_| ())
}

/// The node `id` of a viewport's tree (the whole JSON object), when drawn.
#[must_use]
pub fn node(client: &mut Client, viewport: &str, id: &str) -> Option<Value> {
    let tree = client.inspect(viewport).ok()?;
    tree["nodes"]
        .as_array()?
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .cloned()
}

/// The nodes of a viewport whose id starts with `prefix`.
#[must_use]
pub fn nodes_with(client: &mut Client, viewport: &str, prefix: &str) -> Vec<Value> {
    let tree = client.inspect(viewport).unwrap_or(Value::Null);
    tree["nodes"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n["id"].as_str().is_some_and(|i| i.starts_with(prefix)))
        .collect()
}

/// Opens the select `id` of the editor and picks the row labelled `label`.
pub fn select_option(client: &mut Client, id: &str, label: &str) -> Result<(), String> {
    click_ed(client, id)?;
    let prefix = format!("{id}-opt-");
    let deadline = std::time::Instant::now() + WAIT;
    // The rows appear one frame after the click: poll until the wanted one is drawn
    loop {
        let rows = nodes_with(client, "editor", &prefix);
        // The row with the label is the one to click
        if let Some(row) = rows.iter().find(|r| r["label"].as_str() == Some(label)) {
            let row_id = row["id"].as_str().unwrap_or_default().to_owned();
            return click_ed(client, &row_id);
        }
        // A timeout lists the labels that were offered
        if std::time::Instant::now() >= deadline {
            let labels: Vec<_> = rows.iter().map(|r| r["label"].clone()).collect();
            return Err(format!("no row {label:?} in {id}; offered {labels:?}"));
        }
        nudge(client);
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// Right clicks the widget `id` of the editor window.
pub fn right_click_id(client: &mut Client, id: &str) -> Result<(), String> {
    let tree = client.inspect("editor")?;
    let found = tree["nodes"]
        .as_array()
        .and_then(|nodes| nodes.iter().find(|n| n["id"].as_str() == Some(id)))
        .and_then(|n| n["bounds"].as_array().cloned())
        .ok_or_else(|| format!("no widget {id}"))?;
    let at = |i: usize| found.get(i).and_then(Value::as_f64).unwrap_or(0.0);
    client
        .call(
            "ui.click",
            json!({
                "x": (at(0) + at(2)) / 2.0,
                "y": (at(1) + at(3)) / 2.0,
                "button": "right",
                "viewport": "editor",
            }),
        )
        .map(|_| ())
}

/// A PNG of `width` x `height`: white with a red `block` (x, y, w, h).
pub fn write_block_png(
    path: &Path,
    (width, height): (u32, u32),
    block: (u32, u32, u32, u32),
) -> Result<(), String> {
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    // Row by row: a pixel inside the block is red, any other white
    for y in 0..height {
        for x in 0..width {
            let inside = x >= block.0 && x < block.0 + block.2 && y >= block.1 && y < block.1 + block.3;
            // Inside the block the pixel is red
            data.extend_from_slice(&if inside {
                [255, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            });
        }
    }
    // The folder may not exist yet
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&data).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, out).map_err(|e| e.to_string())
}

/// Sets the slider `id` of the editor (range `min..=max`) to `target`: the drag ends at the track position of the value, so the step grid snaps to it exactly.
pub fn set_slider(client: &mut Client, id: &str, (min, max): (f64, f64), target: f64) -> Result<(), String> {
    let slider = node(client, "editor", id).ok_or_else(|| format!("no slider {id}"))?;
    let at = |i: usize| slider["bounds"][i].as_f64().unwrap_or(0.0);
    let y = (at(1) + at(3)) / 2.0;
    // The pointer maps the whole track width onto the range
    let x = at(0) + (at(2) - at(0)) * (target - min) / (max - min);
    client.call(
        "ui.drag",
        json!({ "from": { "x": at(0) + 20.0, "y": y }, "to": { "x": x, "y": y }, "viewport": "editor" }),
    )?;
    // The slider publishes the value one frame later
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(50));
        let now = node(client, "editor", id).and_then(|n| n["numeric"].as_f64());
        // The wanted value is shown
        if now.is_some_and(|v| (v - target).abs() < 0.005) {
            return Ok(());
        }
    }
    let last = node(client, "editor", id).and_then(|n| n["numeric"].as_f64());
    Err(format!("slider {id} shows {last:?}, wanted {target}"))
}

/// Picks the background type `label`, reopening the list when a click was swallowed.
pub fn pick_background_type(client: &mut Client, label: &str) -> Result<(), String> {
    // Three tries: a click right after a layout change can be lost
    for _ in 0..3 {
        // The list is closed unless its rows are drawn
        if nodes_with(client, "editor", "bg-type-opt-").is_empty() {
            click_ed(client, "bg-type")?;
        }
        // The rows appear a frame after the click
        wait_for(Duration::from_secs(5), "the type rows", || {
            Some(()).filter(|()| !nodes_with(client, "editor", "bg-type-opt-").is_empty())
        })?;
        select_background_row(client, label)?;
        // Done once the option shows the type
        if wait_probe(client, label, |p| p["background"]["type"] == label).is_ok() {
            return Ok(());
        }
    }
    Err(format!("type {label} was never picked"))
}

/// Clicks the row of the open type list that is labelled `label`.
fn select_background_row(client: &mut Client, label: &str) -> Result<(), String> {
    let rows = nodes_with(client, "editor", "bg-type-opt-");
    // The row with the label is the one to click
    let id = rows
        .iter()
        .find(|r| r["label"].as_str() == Some(label))
        .and_then(|r| r["id"].as_str().map(str::to_owned))
        .ok_or_else(|| format!("no row {label}"))?;
    click_ed(client, &id)
}
