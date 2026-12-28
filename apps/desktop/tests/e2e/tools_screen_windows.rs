//! Port of `$TS` `cov-a-color-picker` (S-COM-06, S-CAP-02, F-T-24) and `w3-tools-b-ruler` (FS-15-13, S-TOOL-24, F-T-26) plus
//! the mouse highlighter windows (S-TOOL-25, S-TOOL-25a): the windows open from their jobs, the colour boxes follow a
//! hex value, the screen pick copies the pixel under the pointer, the ruler measures a fixture stripe and box (the
//! clipboard is the oracle), and the highlighter toggles. Real windows: run under the screen lock.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;
use sx_e2e_client::editor::{click, fill, node, text_of};
use sx_e2e_client::harness::{input_monitoring_granted, read_application_config, trigger_job, wait_for};
use sx_e2e_client::pipeline::read_clipboard;
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::{Session, SessionOptions};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 200;
const RULER: &str = "ruler";
const COLOR: &str = "color-picker";
const SCREEN: &str = "screen-color-picker";
const HIGHLIGHTER: &str = "mouse-highlighter";

/// The fixture picture: white, a red stripe of two shades (x 20-119 and 120-219) and a 60 x 40 blue box at (100, 100).
fn picture() -> Vec<u8> {
    let mut data = vec![255u8; (WIDTH * HEIGHT * 4) as usize];
    let mut paint = |x0: u32, y0: u32, w: u32, h: u32, rgb: [u8; 3]| {
        // Fills the rectangle pixel by pixel, opaque
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                let at = ((y * WIDTH + x) * 4) as usize;
                data[at..at + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
    };
    // The halves differ by 5 in red: two runs at 0 % tolerance, one once it reaches 2 %
    paint(20, 40, 100, 10, [200, 0, 0]);
    paint(120, 40, 100, 10, [205, 0, 0]);
    paint(100, 100, 60, 40, [0, 0, 255]);
    data
}

/// A one-display layout folder pointing at the fixture picture.
fn layout() -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tools-screen-layout");
    std::fs::create_dir_all(&folder).unwrap();
    // The display's picture: the fixture drawn as an 8-bit RGBA PNG
    let file = std::fs::File::create(folder.join("display-1.png")).unwrap();
    let mut encoder = png::Encoder::new(file, WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&picture())
        .unwrap();
    // The layout file tells the fake capture backend: one primary display, 1:1 scale, that picture
    let layout = json!({ "displays": [{
        "id": "1", "name": "Ruler fixture",
        "bounds": { "x": 0, "y": 0, "width": WIDTH, "height": HEIGHT },
        "workArea": { "x": 0, "y": 0, "width": WIDTH, "height": HEIGHT },
        "scaleFactor": 1, "isPrimary": true, "image": "display-1.png"
    }] });
    std::fs::write(folder.join("layout.json"), layout.to_string()).unwrap();
    folder
}

/// Runs `body` on an app whose display is the fixture picture.
fn run(body: impl FnOnce(&mut Session) -> Result<(), String>) {
    run_seeded(None, body);
}

/// Runs `body` on an app whose display is the fixture picture and whose personal folder starts with `settings` as
/// `ApplicationConfig.json` (a fresh one when `None`).
fn run_seeded(settings: Option<String>, body: impl FnOnce(&mut Session) -> Result<(), String>) {
    // The fake capture backend reads the layout folder named in the environment
    let options = SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        mock_providers: true,
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout().to_string_lossy().into_owned(),
        )],
        seed: settings
            .map(|text| vec![("ApplicationConfig.json".to_owned(), text)])
            .unwrap_or_default(),
        // A highlighter that starts with the app repaints its overlay for ever, and the root window with it: that alone does
        // not keep the start busy (jobs still must be idle)
        busy_windows: vec!["main".to_owned(), "mouse-overlay".to_owned()],
        ..SessionOptions::default()
    };
    let mut s = Session::start(&options).unwrap();
    let outcome = body(&mut s);
    s.close();
    outcome.unwrap();
}

/// Waits until `viewport` draws the widget `id`.
fn wait_id(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(20), id, || {
        test_ids_in(&s.client.inspect(viewport).unwrap_or_default())
            .iter()
            .any(|i| i == id)
            .then_some(())
    })
}

/// Waits until `viewport` no longer draws the widget `id` (the window closed).
fn wait_gone(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(20), id, || {
        (!test_ids_in(&s.client.inspect(viewport).unwrap_or_default())
            .iter()
            .any(|i| i == id))
        .then_some(())
    })
}

/// Waits until the label or value of `id` equals `want`.
fn wait_text(s: &mut Session, viewport: &str, id: &str, want: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(10), &format!("{id} = {want}"), || {
        (text_of(&mut s.client, viewport, id) == want).then_some(())
    })
}

/// Where the picture pixel (x, y) is in window points; the root covers the window and the picture is scaled to it.
fn point(s: &mut Session, x: f64, y: f64) -> Result<(f64, f64), String> {
    let canvas = node(&mut s.client, RULER, "s-tool-24").ok_or("no window root")?;
    let b = &canvas["bounds"];
    let (x0, y0, x1) = (
        b[0].as_f64().unwrap_or(0.0),
        b[1].as_f64().unwrap_or(0.0),
        b[2].as_f64().unwrap_or(1.0),
    );
    let scale = (x1 - x0) / f64::from(WIDTH);
    // The centre of the pixel, so rounding never lands on its neighbour
    Ok((x0 + (x + 0.5) * scale, y0 + (y + 0.5) * scale))
}

/// Moves the pointer onto a picture pixel and lets the frame draw.
fn hover(s: &mut Session, x: f64, y: f64) -> Result<(), String> {
    let (px, py) = point(s, x, y)?;
    s.client
        .call("ui.hover", json!({ "x": px, "y": py, "viewport": RULER }))?;
    s.client.settle(Duration::from_secs(5))
}

/// A left click on a picture pixel.
fn click_at(s: &mut Session, x: f64, y: f64, button: &str) -> Result<(), String> {
    hover(s, x, y)?;
    let (px, py) = point(s, x, y)?;
    s.client.call(
        "ui.click",
        json!({ "x": px, "y": py, "button": button, "viewport": RULER }),
    )?;
    s.client.settle(Duration::from_secs(5))
}

/// One key in the ruler window.
fn key(s: &mut Session, name: &str, modifiers: &[&str]) -> Result<(), String> {
    s.client.call(
        "ui.key",
        json!({ "key": name, "modifiers": modifiers, "viewport": RULER }),
    )?;
    s.client.settle(Duration::from_secs(5))
}

/// Puts the sentinel on the clipboard, presses Ctrl+C and returns what was copied.
fn copied(s: &mut Session) -> Result<String, String> {
    s.client
        .call("platform.fake.clipboard.write", json!({ "text": "sentinel" }))?;
    key(s, "C", &["ctrl"])?;
    wait_for(Duration::from_secs(10), "ruler copy", || {
        let text = read_clipboard(&mut s.client).ok()?.text?;
        // Still the sentinel: the copy has not landed yet
        (text != "sentinel").then_some(text)
    })
}

/// Opens the ruler and waits for its frozen picture.
fn open_ruler(s: &mut Session) -> Result<(), String> {
    trigger_job(&mut s.client, "tools_screen.ruler.start", json!({}))?;
    wait_id(s, RULER, "ruler-frame")
}

/// Covers: [F-T-24][S-COM-06] starts on red with its name; a hex value fills the other models
#[test]
fn the_colour_picker_starts_on_red_and_hex_fills_the_boxes() {
    run(|s| {
        // Scenario: open, check red, type #336699
        trigger_job(&mut s.client, "tools_screen.color.open", json!({}))?;
        wait_id(s, COLOR, "cp-hex")?;
        wait_text(s, COLOR, "cp-name", "Red")?;
        wait_text(s, COLOR, "cp-red", "255")?;
        fill(&mut s.client, COLOR, "cp-hex", "#336699")?;
        // Every model follows: RGB 51/102/153, hue 210
        wait_text(s, COLOR, "cp-red", "51")?;
        wait_text(s, COLOR, "cp-green", "102")?;
        wait_text(s, COLOR, "cp-blue", "153")?;
        wait_text(s, COLOR, "cp-hue", "210")?;
        Ok(())
    });
}

/// Covers: [F-T-04][S-CAP-02] the screen pick shows its preview and a click copies the pixel's colour
#[test]
fn the_screen_picker_copies_the_pixel_under_the_pointer() {
    run(|s| {
        // Scenario: start, hover the white corner, click
        trigger_job(&mut s.client, "tools_screen.screen_picker.start", json!({}))?;
        wait_id(s, SCREEN, "s-cap-02")?;
        s.client
            .call("ui.hover", json!({ "x": 5.0, "y": 5.0, "viewport": SCREEN }))?;
        wait_id(s, SCREEN, "scp-preview")?;
        s.client
            .call("ui.click", json!({ "x": 5.0, "y": 5.0, "viewport": SCREEN }))?;
        // White copies as FFFFFF and the overlay closes
        wait_for(Duration::from_secs(10), "the copied colour", || {
            (read_clipboard(&mut s.client).ok()?.text? == "FFFFFF").then_some(())
        })?;
        wait_gone(s, SCREEN, "s-cap-02")
    });
}

/// Covers: [F-T-04][S-CAP-02][S-SET-01] the screen picker copies the colour in the format saved in the settings
/// Spec: `$TS` `screen-color-picker` reads `ToolsSettings.ScreenColorPickerOptions` (`Format`, `FormatCtrl`) each time it starts;
/// the fixture's top-left pixel is white, so the default `$HEX` copies `FFFFFF`.
#[test]
fn the_screen_picker_copies_in_the_saved_format() {
    // A settings file of an earlier run: the click format has a hash sign, the Ctrl+click format is decimal
    let saved = json!({
        "ApplicationVersion": "1.0.0",
        "DefaultTaskSettings": { "ToolsSettings": { "ScreenColorPickerOptions": {
            "Format": "#$HEX", "FormatCtrl": "$r255-$g255-$b255", "InfoText": "#$HEX", "ShowMagnifier": true,
        }}},
    })
    .to_string();
    run_seeded(Some(saved), |s| {
        // Scenario: start, hover the white corner, click
        trigger_job(&mut s.client, "tools_screen.screen_picker.start", json!({}))?;
        wait_id(s, SCREEN, "s-cap-02")?;
        s.client
            .call("ui.hover", json!({ "x": 5.0, "y": 5.0, "viewport": SCREEN }))?;
        wait_id(s, SCREEN, "scp-preview")?;
        s.client
            .call("ui.click", json!({ "x": 5.0, "y": 5.0, "viewport": SCREEN }))?;
        // White copies in the saved format (the default would copy `FFFFFF`) and the overlay closes
        wait_for(Duration::from_secs(10), "the copied colour", || {
            (read_clipboard(&mut s.client).ok()?.text? == "#FFFFFF").then_some(())
        })?;
        wait_gone(s, SCREEN, "s-cap-02")
    });
}

/// Covers: [FS-15-13][F-T-26][S-TOOL-24] hover run length, tolerance wheel, H/V/Space axis, nudge and Ctrl+C
#[test]
fn the_ruler_measures_the_stripe_and_the_box() {
    run(|s| {
        // Scenario: the TS steps 1-6 against the fixture picture
        open_ruler(s)?;
        // 1. A click on the left half of the stripe keeps a 100 px line
        click_at(s, 50.0, 45.0, "left")?;
        assert_eq!(copied(s)?, "100 px");
        // 2. Two wheel notches up raise the tolerance to 2 %: the next line spans both halves
        hover(s, 60.0, 45.0)?;
        let (px, py) = point(s, 60.0, 45.0)?;
        // One notch per iteration, each settled before the next
        for _ in 0..2 {
            s.client.call(
                "ui.wheel",
                json!({ "x": px, "y": py, "dy": 100.0, "viewport": RULER }),
            )?;
            s.client.settle(Duration::from_secs(5))?;
        }
        click_at(s, 60.0, 45.0, "left")?;
        assert_eq!(copied(s)?, "200 px");
        // 3. V switches to the vertical axis: the stripe is 10 px high
        key(s, "V", &[])?;
        click_at(s, 70.0, 45.0, "left")?;
        assert_eq!(copied(s)?, "10 px");
        // 4. Shift+ArrowDown nudges the newest line 10 px down onto the white column: y 50-199
        key(s, "ArrowDown", &["shift"])?;
        assert_eq!(copied(s)?, "150 px");
        // 5. Space toggles back to horizontal and H keeps it there: the box is 60 px wide
        key(s, "Space", &[])?;
        key(s, "H", &[])?;
        click_at(s, 130.0, 120.0, "left")?;
        assert_eq!(copied(s)?, "60 px");
        // 6. Space again: vertical, the box is 40 px high
        key(s, "Space", &[])?;
        click_at(s, 131.0, 121.0, "left")?;
        assert_eq!(copied(s)?, "40 px");
        // 7. Escape asks, Yes closes the ruler
        s.client.escape_and_confirm(RULER)?;
        wait_gone(s, RULER, "s-tool-24")
    });
}

/// Covers: [FS-15-13][F-T-26][S-TOOL-24] a drag snaps to the box; right click removes, Delete clears, right click on nothing closes
#[test]
fn the_ruler_drag_snaps_and_right_click_removes_or_closes() {
    run(|s| {
        // Scenario: the TS second case
        open_ruler(s)?;
        click_at(s, 50.0, 45.0, "left")?;
        assert_eq!(copied(s)?, "100 px");
        // 2. A drag from the white around the box to past its far corner snaps to the box's bounds
        let (x0, y0) = point(s, 90.0, 90.0)?;
        let (x1, y1) = point(s, 175.0, 155.0)?;
        s.client.call(
            "ui.drag",
            json!({ "from": { "x": x0, "y": y0 }, "to": { "x": x1, "y": y1 }, "viewport": RULER }),
        )?;
        s.client.settle(Duration::from_secs(5))?;
        assert_eq!(copied(s)?, "60 × 40 px");
        // 3. A right click inside the box removes the rectangle and the ruler stays open
        click_at(s, 130.0, 120.0, "right")?;
        assert_eq!(copied(s)?, "100 px");
        // 4. Delete clears every measurement: Ctrl+C copies nothing and the sentinel stays
        key(s, "Delete", &[])?;
        s.client
            .call("platform.fake.clipboard.write", json!({ "text": "sentinel" }))?;
        key(s, "C", &["ctrl"])?;
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(read_clipboard(&mut s.client)?.text.as_deref(), Some("sentinel"));
        // 5. A right click where nothing is measured closes the ruler
        click_at(s, 300.0, 190.0, "right")?;
        wait_gone(s, RULER, "s-tool-24")
    });
}

/// Covers: [F-APP-12][S-TOOL-25] Start asks the OS for the global mouse: with the Input Monitoring grant it runs and Stop
/// returns to Start, without it the refusal says why (`Permission`) and the button still offers Start
/// Spec: `$TS cov-a-system-tools.test.ts:108` (Start → "Stop highlighting" → Stop → "Start highlighting") and the original
/// `MouseHighlighterWindow.Toggle` (message "Could not start mouse highlighting." + " " + the reason). The macOS mouse hook
/// (D5, `hooks.rs`) refuses with `PlatformError::Permission("input-monitoring")` when the grant is missing.
#[test]
fn the_highlighter_start_follows_the_input_monitoring_grant() {
    run(|s| {
        // 1. Which branch this machine can show: the app's own reading of the grant
        let granted = input_monitoring_granted(&mut s.client)?;
        // 2. Open the window and press Start
        trigger_job(&mut s.client, "tools_screen.highlighter.open", json!({}))?;
        wait_id(s, HIGHLIGHTER, "s-tool-25")?;
        wait_text(s, HIGHLIGHTER, "mh-toggle", "Start highlighting")?;
        click(&mut s.client, HIGHLIGHTER, "mh-toggle")?;
        // The two outcomes of the press
        if granted {
            // 3a. The hook started: the button offers Stop and no failure line is drawn
            wait_text(s, HIGHLIGHTER, "mh-toggle", "Stop highlighting")?;
            assert!(
                node(&mut s.client, HIGHLIGHTER, "mh-error").is_none(),
                "a started highlighter shows a failure line"
            );
            // 3b. Stop returns the window to its first state
            click(&mut s.client, HIGHLIGHTER, "mh-toggle")?;
            wait_text(s, HIGHLIGHTER, "mh-toggle", "Start highlighting")?;
            assert!(
                node(&mut s.client, HIGHLIGHTER, "mh-error").is_none(),
                "Stop left a failure line"
            );
        } else {
            // 3c. The hook was refused: the original's sentence, then the platform's reason for a missing grant
            wait_id(s, HIGHLIGHTER, "mh-error")?;
            assert_eq!(
                text_of(&mut s.client, HIGHLIGHTER, "mh-error"),
                "Could not start mouse highlighting. permission denied: input-monitoring"
            );
            // 3d. The button still offers Start: nothing is running
            wait_text(s, HIGHLIGHTER, "mh-toggle", "Start highlighting")?;
        }
        Ok(())
    });
}

/// Covers: [F-T-27][S-TOOL-25][S-SET-01] the highlighter starts with the app when `AutoActivate` is saved: the window opens on
/// "Stop highlighting"
/// Spec: the original's `ActivateOnStartup` (flow 01 §7). It needs the global mouse hook, so without the Input Monitoring grant
/// there is nothing to see and the case ends with a message (NOT VERIFIED on that machine).
#[test]
fn the_highlighter_starts_with_the_app_when_activate_on_startup_is_saved() {
    // A settings file of an earlier run
    let saved = json!({
        "ApplicationVersion": "1.0.0",
        "DefaultTaskSettings": { "ToolsSettings": { "MouseHighlighterOptions": { "AutoActivate": true } } },
    })
    .to_string();
    run_seeded(Some(saved), |s| {
        // 1. Which branch this machine can show: the app's own reading of the grant
        if !input_monitoring_granted(&mut s.client)? {
            eprintln!("skipped: no Input Monitoring grant, the highlighter cannot start here");
            return Ok(());
        }
        // 2. The window shows the running state without the user pressing Start
        trigger_job(&mut s.client, "tools_screen.highlighter.open", json!({}))?;
        wait_id(s, HIGHLIGHTER, "s-tool-25")?;
        wait_text(s, HIGHLIGHTER, "mh-toggle", "Stop highlighting")?;
        // 3. Stop returns it to the first state
        click(&mut s.client, HIGHLIGHTER, "mh-toggle")?;
        wait_text(s, HIGHLIGHTER, "mh-toggle", "Start highlighting")
    });
}

/// Covers: [UI-F-10-01][UI-F-10-02][S-TOOL-25] the highlighter window holds the form of the Task settings page: every control
/// of the old window is drawn, and an edit of Ripple size is saved where the highlighter reads its options
/// Spec: `$TS mouse-highlighter-windows.tsx:40` (`TaskPageControls pageId="tools-mouse-highlighter"`); the options are
/// `DefaultTaskSettings.ToolsSettings.MouseHighlighterOptions` (`highlighter_spec`), the same document the Task settings write.
#[test]
fn the_highlighter_window_holds_the_form_and_an_edit_is_saved_where_the_highlighter_reads() {
    run(|s| {
        // 1. The window opens
        trigger_job(&mut s.client, "tools_screen.highlighter.open", json!({}))?;
        wait_id(s, HIGHLIGHTER, "s-tool-25")?;
        // 2. The fifteen controls of the old window (Ripple mode), each by its id
        for id in [
            "thighlightmode",
            "thighlightprimaryclicks",
            "tprimarycolor",
            "tshowprimaryreleasecrosshairs",
            "thighlightsecondaryclicks",
            "tsecondarycolor",
            "tshowsecondaryreleasecrosshairs",
            "thighlightmiddleclicks",
            "tmiddlecolor",
            "tshowmiddlereleasecrosshairs",
            "tripplesize",
            "trippleintensity",
            "trippleduration",
            "tfollowcursorwhileheld",
            "thighlighterautoactivate",
        ] {
            wait_id(s, HIGHLIGHTER, &format!("s-control-{id}"))?;
        }
        // 3. Ripple size is typed and committed (the field commits when it loses the focus)
        fill(&mut s.client, HIGHLIGHTER, "s-control-tripplesize", "123")?;
        s.client
            .call("ui.key", json!({ "key": "Enter", "viewport": HIGHLIGHTER }))?;
        // 4. The size is in the saved document, below the path the highlighter reads
        wait_for(Duration::from_secs(10), "RippleSize saved", || {
            read_application_config(&s.personal_folder)
                .ok()
                .flatten()
                .and_then(|config| {
                    config
                        .pointer("/DefaultTaskSettings/ToolsSettings/MouseHighlighterOptions/RippleSize")
                        .and_then(serde_json::Value::as_f64)
                })
                .filter(|size| (*size - 123.0).abs() < f64::EPSILON)
                .map(|_| ())
        })
    });
}
