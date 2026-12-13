//! Port of `$TS` `image-tool-windows.test.tsx` flows as end-to-end checks (plan R9-05): the eight image tool windows
//! (S-TOOL-01..08) open from their commands and every control's effect is read back from the screen or a file on
//! disk. Real windows: run under the screen lock.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::Duration;
use sx_e2e_client::editor::{click, fill, set_setting, text_of};
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::{Session, SessionOptions};

const RESIZER: &str = "image-resizer";
const CONVERTER: &str = "image-converter";
const THUMBNAILER: &str = "image-thumbnailer";
const WATERMARK: &str = "image-watermark";
const COMBINER: &str = "image-combiner";
const SPLITTER: &str = "image-splitter";
const COMPARER: &str = "image-comparer";
const ICON: &str = "icon-converter";

/// A folder of this test's own, empty.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("image-tools-e2e")
        .join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Runs `body` on a fresh app with mock providers.
fn run(body: impl FnOnce(&mut Session) -> Result<(), String>) {
    // Launch the app with mock providers so no network is touched
    let options = SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        mock_providers: true,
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

/// Waits until the label or value of `id` equals `want`.
fn wait_text(s: &mut Session, viewport: &str, id: &str, want: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(15), &format!("{id} = {want}"), || {
        (text_of(&mut s.client, viewport, id) == want).then_some(())
    })
}

/// Waits until the text of `id` satisfies `ok`.
fn wait_where(s: &mut Session, viewport: &str, id: &str, ok: impl Fn(&str) -> bool) -> Result<(), String> {
    wait_for(Duration::from_secs(15), id, || {
        ok(&text_of(&mut s.client, viewport, id)).then_some(())
    })
}

/// Whether the control `id` is disabled in the accessibility tree.
fn is_disabled(s: &mut Session, viewport: &str, id: &str) -> bool {
    let tree = s.client.inspect(viewport).unwrap_or_default();
    let nodes = tree["nodes"].as_array().cloned().unwrap_or_default();
    // A node that is not drawn counts as not disabled so the caller's wait keeps going
    nodes
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .is_some_and(|n| !n["enabled"].as_bool().unwrap_or(true))
}

/// Waits until the control `id` is (not) disabled.
fn wait_disabled(s: &mut Session, viewport: &str, id: &str, want: bool) -> Result<(), String> {
    wait_for(Duration::from_secs(15), id, || {
        (is_disabled(s, viewport, id) == want).then_some(())
    })
}

/// Queues the answer of the next native picker (`open`, `save` or `folder`).
fn answer(s: &mut Session, kind: &str, path: &Path) -> Result<(), String> {
    s.client.call(
        "platform.fake.dialogs.answer",
        json!({ "kind": kind, "path": path.to_string_lossy() }),
    )?;
    Ok(())
}

/// Waits until the file at `path` exists and `ok` accepts its bytes.
fn wait_file(path: &Path, ok: impl Fn(&[u8]) -> bool) -> Result<(), String> {
    wait_for(Duration::from_secs(15), &path.to_string_lossy(), || {
        std::fs::read(path).ok().filter(|b| ok(b)).map(|_| ())
    })
}

/// A tiny opaque picture.
fn solid_png() -> Vec<u8> {
    // Encode a flat 8x8 RGBA picture in memory
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 8, 8);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[200u8; 8 * 8 * 4])
        .unwrap();
    out
}

/// Opens a window through its command and waits until its `root` control is drawn.
fn open(
    s: &mut Session,
    command: &str,
    file: Option<&Path>,
    viewport: &str,
    root: &str,
) -> Result<(), String> {
    let params = file.map_or(json!({}), |f| json!({ "file": f.to_string_lossy() }));
    trigger_job(&mut s.client, command, params)?;
    wait_id(s, viewport, root)
}

/// A picture file named `name` in `dir`.
fn picture(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, solid_png()).unwrap();
    path
}

/// Whether the widget `id` is drawn in `viewport`.
fn drawn(s: &mut Session, viewport: &str, id: &str) -> bool {
    test_ids_in(&s.client.inspect(viewport).unwrap_or_default())
        .iter()
        .any(|i| i == id)
}

/// Covers: [F-T-11][FS-15-02][S-TOOL-03] the resizer lists the picture, shows the options and resizes it into the folder
#[test]
fn the_resizer_resizes_the_listed_picture() {
    // One app per case keeps the windows independent
    run(|s| {
        // Scenario: the TS resizer case: open with a file, set the output folder, Resize, read the file back
        let dir = folder("resizer");
        let a = picture(&dir, "a.png");
        open(s, "tools_image.resizer.start", Some(&a), RESIZER, "s-it-count")?;
        wait_text(s, RESIZER, "s-it-count", "1 image(s)")?;
        // All resizer controls and the first list row must be drawn
        for id in [
            "s-rs-width",
            "s-rs-height",
            "s-rs-mode",
            "s-rs-format",
            "s-it-row-0",
        ] {
            wait_id(s, RESIZER, id)?;
        }
        // The JPEG card belongs to the JPEG format only
        if drawn(s, RESIZER, "s-rs-jpeg") {
            // PNG output must not show the JPEG card
            return Err("JPEG options drawn for PNG".into());
        }
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        fill(&mut s.client, RESIZER, "s-it-folder", &out.to_string_lossy())?;
        wait_disabled(s, RESIZER, "s-it-run", false)?;
        click(&mut s.client, RESIZER, "s-it-run")?;
        wait_text(s, RESIZER, "s-it-message", "Resized 1 image(s).")?;
        wait_file(&out.join("a_resized.png"), |b| b.get(1..4) == Some(b"PNG"))
    });
}

/// Covers: [F-T-11][S-TOOL-03] Remove drops the selected row and the count follows; Resize is off without pictures
#[test]
fn the_resizer_removes_the_selected_row() {
    run(|s| {
        // Scenario: the TS selection case
        let dir = folder("resizer-remove");
        let a = picture(&dir, "a.png");
        open(s, "tools_image.resizer.start", Some(&a), RESIZER, "s-it-count")?;
        click(&mut s.client, RESIZER, "s-it-row-0")?;
        click(&mut s.client, RESIZER, "s-it-remove")?;
        wait_text(s, RESIZER, "s-it-count", "0 image(s)")?;
        wait_disabled(s, RESIZER, "s-it-run", true)
    });
}

/// Covers: [F-T-12][FS-15-03][S-TOOL-04] the converter shows the PNG options first and converts the picture
#[test]
fn the_converter_shows_png_options_and_converts() {
    // One app per case keeps the windows independent
    run(|s| {
        // Scenario: the TS converter case, PNG format
        let dir = folder("converter");
        let a = picture(&dir, "a.png");
        open(
            s,
            "tools_image.converter.start",
            Some(&a),
            CONVERTER,
            "s-it-count",
        )?;
        wait_id(s, CONVERTER, "s-cv-png")?;
        wait_id(s, CONVERTER, "s-cv-png-level")?;
        // PNG is the default format, so no JPEG rows
        if drawn(s, CONVERTER, "s-cv-jpeg") {
            // JPEG rows leaked into the PNG layout
            return Err("JPEG rows drawn for PNG".into());
        }
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        fill(&mut s.client, CONVERTER, "s-it-folder", &out.to_string_lossy())?;
        click(&mut s.client, CONVERTER, "s-it-run")?;
        wait_text(s, CONVERTER, "s-it-message", "Converted 1 image(s).")?;
        wait_file(&out.join("a_converted.png"), |b| b.get(1..4) == Some(b"PNG"))
    });
}

/// Covers: [F-T-14][FS-15-04][S-TOOL-06] the thumbnailer has size and quality and writes a JPEG thumbnail
#[test]
fn the_thumbnailer_writes_a_thumbnail() {
    run(|s| {
        // Scenario: the TS thumbnailer case
        let dir = folder("thumbnailer");
        let a = picture(&dir, "a.png");
        open(
            s,
            "tools_image.thumbnailer.start",
            Some(&a),
            THUMBNAILER,
            "s-it-count",
        )?;
        // The three thumbnail controls are drawn on open
        for id in ["s-th-width", "s-th-height", "s-th-quality"] {
            wait_id(s, THUMBNAILER, id)?;
        }
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        fill(&mut s.client, THUMBNAILER, "s-it-folder", &out.to_string_lossy())?;
        click(&mut s.client, THUMBNAILER, "s-it-run")?;
        wait_text(s, THUMBNAILER, "s-it-message", "Generated 1 thumbnail(s).")?;
        wait_file(&out.join("a_th.jpg"), |b| b.get(0..2) == Some(&[0xFF, 0xD8]))
    });
}

/// Covers: [F-T-13][S-TOOL-05] the watermark switches between the text and the image card
#[test]
fn the_watermark_switches_cards() {
    run(|s| {
        // Scenario: the TS watermark case
        let dir = folder("watermark");
        let a = picture(&dir, "a.png");
        open(
            s,
            "tools_image.watermark.start",
            Some(&a),
            WATERMARK,
            "s-it-count",
        )?;
        wait_id(s, WATERMARK, "s-wm-text-card")?;
        click(&mut s.client, WATERMARK, "s-wm-type-image")?;
        wait_id(s, WATERMARK, "s-wm-image-card")?;
        // Switching to Image hides the text card
        if drawn(s, WATERMARK, "s-wm-text-card") {
            // The text card must be gone after the switch
            return Err("text card still drawn".into());
        }
        wait_id(s, WATERMARK, "s-wm-position-top-left")
    });
}

/// Covers: [F-T-09][FS-15-01][S-TOOL-01] the combiner needs two pictures and reports the hand-over
#[test]
fn the_combiner_needs_two_pictures() {
    // One app per case keeps the windows independent
    run(|s| {
        // Scenario: the TS combiner case: one picture keeps Combine off, a second enables it
        let dir = folder("combiner");
        let a = picture(&dir, "a.png");
        let b = picture(&dir, "b.png");
        open(s, "tools_image.combiner.start", Some(&a), COMBINER, "s-it-count")?;
        wait_disabled(s, COMBINER, "s-it-run", true)?;
        answer(s, "open", &b)?;
        click(&mut s.client, COMBINER, "s-it-add")?;
        wait_text(s, COMBINER, "s-it-count", "2 image(s)")?;
        wait_disabled(s, COMBINER, "s-it-run", false)?;
        click(&mut s.client, COMBINER, "s-it-run")?;
        wait_where(s, COMBINER, "s-it-message", |t| {
            t.contains("after-capture workflow")
        })
    });
}

/// Where the combiner keeps its layout: the one object the window and the task menu's combine both use.
const COMBINER_OPTIONS: &str = "DefaultTaskSettings.ToolsSettings.ImageCombinerOptions";

/// The saved `ImageCombinerOptions` object of `ApplicationConfig.json` (`None` while the file or the object is not there).
fn saved_combiner_options(s: &Session) -> Option<serde_json::Value> {
    // The application document lives in the session's personal folder
    let text = std::fs::read_to_string(s.personal_folder.join("ApplicationConfig.json")).ok()?;
    let document: serde_json::Value = serde_json::from_str(&text).ok()?;
    // The object sits under the default task settings' tools settings, as in the original
    let options = document["DefaultTaskSettings"]["ToolsSettings"]["ImageCombinerOptions"].clone();
    options.is_object().then_some(options)
}

/// Waits until the saved combiner layout satisfies `ok` and returns it.
fn wait_saved_combiner(
    s: &Session,
    what: &str,
    ok: impl Fn(&serde_json::Value) -> bool,
) -> Result<serde_json::Value, String> {
    wait_for(Duration::from_secs(15), what, || {
        saved_combiner_options(s).filter(|o| ok(o))
    })
}

/// Whether the choice or check box `id` is the picked one (a radio is `selected`, a check box is `toggled`).
fn is_picked(s: &mut Session, viewport: &str, id: &str) -> bool {
    let tree = s.client.inspect(viewport).unwrap_or_default();
    let nodes = tree["nodes"].as_array().cloned().unwrap_or_default();
    // A node that is not drawn counts as not picked so the caller's wait keeps going
    nodes
        .iter()
        .find(|n| n["id"].as_str() == Some(id))
        .is_some_and(|n| n["selected"] == true || n["toggled"] == "True")
}

/// Waits until the choice or check box `id` is (not) the picked one.
fn wait_picked(s: &mut Session, viewport: &str, id: &str, want: bool) -> Result<(), String> {
    wait_for(Duration::from_secs(15), id, || {
        (is_picked(s, viewport, id) == want).then_some(())
    })
}

/// Covers: [F-T-09][FS-15-01][S-TOOL-01] the combiner layout is saved in the task settings and a new window starts from them
#[test]
fn the_combiner_layout_is_saved_in_the_task_settings_and_a_new_window_starts_from_them() {
    // One app per case keeps the windows independent
    run(|s| {
        // Scenario: the TS combiner case, steps 4 and 5: the layout is saved to ApplicationConfig.json and a new window starts from it
        let dir = folder("combiner-layout");
        let a = picture(&dir, "a.png");
        open(s, "tools_image.combiner.start", Some(&a), COMBINER, "s-cb-space")?;
        // 1. A fresh window starts from the defaults (Vertical, no space, auto fill on): the changes below are real changes
        wait_picked(s, COMBINER, "s-cb-orientation-vertical", true)?;
        wait_text(s, COMBINER, "s-cb-space", "0")?;
        wait_picked(s, COMBINER, "s-cb-autofill", true)?;
        // 2. Change all three in the window: Horizontal, space 5, auto fill off
        click(&mut s.client, COMBINER, "s-cb-orientation-horizontal")?;
        fill(&mut s.client, COMBINER, "s-cb-space", "5")?;
        // The number field commits its text on Enter
        s.client
            .call("ui.key", json!({ "key": "Enter", "viewport": COMBINER }))?;
        click(&mut s.client, COMBINER, "s-cb-autofill")?;
        // 3. The layout is in the file under the original's member names
        let saved = wait_saved_combiner(s, "the layout saved in ApplicationConfig.json", |o| {
            o["Orientation"] == "Horizontal" && o["Space"] == 5 && o["AutoFillBackground"] == false
        })?;
        // The members the window did not touch are saved as well (the original writes all five back)
        for member in ["Alignment", "WrapAfter"] {
            // A missing member would leave the task menu's combine on its default
            if saved.get(member).is_none() {
                return Err(format!("{member} is not saved: {saved}"));
            }
        }
        // 4. Close the window, then write another layout through the settings, one that differs from the window's
        // last layout and from the defaults in the members below
        trigger_job(
            &mut s.client,
            "tools_image.tool.close",
            json!({ "tool": "combiner" }),
        )?;
        wait_for(Duration::from_secs(10), "the combiner window closes", || {
            s.client.inspect(COMBINER).is_err().then_some(())
        })?;
        set_setting(
            &mut s.client,
            COMBINER_OPTIONS,
            json!({
                "Orientation": "Vertical",
                "Alignment": "RightOrBottom",
                "Space": 9,
                "WrapAfter": 3,
                "AutoFillBackground": false,
            }),
        )?;
        // The settings hold it before the tool restarts, so the new window cannot start from a half-written file
        wait_saved_combiner(s, "the layout written through the settings", |o| o["Space"] == 9)?;
        // 5. The restarted tool starts from that layout: not from the closed window (Horizontal, 5) and not from the defaults
        open(s, "tools_image.combiner.start", Some(&a), COMBINER, "s-cb-space")?;
        wait_text(s, COMBINER, "s-cb-space", "9")?;
        wait_text(s, COMBINER, "s-cb-wrap", "3")?;
        wait_picked(s, COMBINER, "s-cb-orientation-vertical", true)?;
        wait_picked(s, COMBINER, "s-cb-orientation-horizontal", false)?;
        wait_picked(s, COMBINER, "s-cb-alignment-right", true)?;
        wait_picked(s, COMBINER, "s-cb-autofill", false)
    });
}

/// Covers: [F-T-10][FS-15-01][S-TOOL-02] the splitter shows the grid and splits the picture into tiles
#[test]
fn the_splitter_splits_into_tiles() {
    run(|s| {
        // Scenario: the TS splitter case
        let dir = folder("splitter");
        let a = picture(&dir, "a.png");
        open(s, "tools_image.splitter.start", Some(&a), SPLITTER, "s-sp-rows")?;
        wait_id(s, SPLITTER, "s-sp-grid")?;
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        fill(&mut s.client, SPLITTER, "s-sp-folder", &out.to_string_lossy())?;
        click(&mut s.client, SPLITTER, "s-sp-run")?;
        wait_where(s, SPLITTER, "s-sp-message", |t| t.starts_with("Saved "))
    });
}

/// Covers: [F-T-15][FS-15-01][S-TOOL-07] the comparer asks for two pictures, then shows the similarity
#[test]
fn the_comparer_shows_the_similarity() {
    run(|s| {
        // Scenario: the TS comparer case
        let dir = folder("comparer");
        let a = picture(&dir, "a.png");
        let b = picture(&dir, "b.png");
        open(s, "tools_image.comparer.start", Some(&a), COMPARER, "s-cp-first")?;
        wait_text(s, COMPARER, "s-cp-status", "Select two images to compare.")?;
        answer(s, "open", &b)?;
        click(&mut s.client, COMPARER, "s-cp-choose-second")?;
        wait_where(s, COMPARER, "s-cp-similarity", |t| t.starts_with("Similarity:"))?;
        wait_id(s, COMPARER, "s-cp-slider")
    });
}

/// Covers: [F-T-16][FS-15-01][S-TOOL-08] the icon converter offers six sizes and two depths and saves the icon
#[test]
fn the_icon_converter_saves_an_icon() {
    run(|s| {
        // Scenario: the TS icon case
        let dir = folder("icon");
        let a = picture(&dir, "a.png");
        open(s, "tools_image.icon.start", Some(&a), ICON, "s-ic-image")?;
        // One checkbox per icon size
        for size in [16, 32, 48, 64, 128, 256] {
            wait_id(s, ICON, &format!("s-ic-size-{size}"))?;
        }
        wait_id(s, ICON, "s-ic-depth-32")?;
        let target = dir.join("a.ico");
        answer(s, "save", &target)?;
        click(&mut s.client, ICON, "s-ic-run")?;
        wait_where(s, ICON, "s-ic-message", |t| t.starts_with("Icon saved to"))?;
        wait_file(&target, |b| b.get(0..4) == Some(&[0, 0, 1, 0]))
    });
}
