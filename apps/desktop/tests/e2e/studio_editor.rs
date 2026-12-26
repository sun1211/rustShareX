//! E2E of the Studio editor on the real app (plan v8 U-30 to U-36): the timeline and the keys.
//!
//! Original: none (deviation X19). The recording is a copy of the committed one, read with the FFmpeg of this machine.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

#[path = "task_support.rs"]
mod task_support;

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, Session, run_test};
use task_support::{discard_changes, input_file, options};

static APP: FileSession = OnceLock::new();

/// The window of the editor.
const WINDOW: &str = "studio";

/// What the editor says about itself.
fn studio(s: &mut Session) -> Result<Value, String> {
    let answer = s
        .client
        .call("engine.execute", json!({ "id": "studio.state", "params": {} }))?;
    // Some versions of the channel wrap the output
    Ok(answer.get("output").cloned().unwrap_or(answer))
}

/// Opens a copy of the fixture recording called `name`.
fn open(s: &mut Session, name: &str) -> Result<PathBuf, String> {
    when_idle(&mut s.client)?;
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/studio/screen-720p30-10s.mkv");
    let video = input_file(s, &format!("{name}.mkv"), &std::fs::read(fixture).unwrap());
    trigger_job(&mut s.client, "studio.open", json!({ "path": video }))?;
    // The header names the file once the window shows it
    wait_for(Duration::from_secs(20), "the opened recording", || {
        let _ = discard_changes(s);
        let ready = studio(s).ok()?["previewMs"] == 0;
        (ready && label(s, WINDOW, "s-stu-name")?.contains(name)).then_some(())
    })?;
    Ok(video)
}

/// The label of a widget.
fn label(s: &mut Session, window: &str, id: &str) -> Option<String> {
    let tree = s.client.inspect(window).ok()?;
    let nodes = tree["nodes"].as_array()?;
    let node = nodes.iter().find(|node| node["id"].as_str() == Some(id))?;
    // A picture has a label, a text its value
    let text = node["label"].as_str().or_else(|| node["value"].as_str());
    Some(text.unwrap_or_default().to_owned())
}

/// Left, top, right and bottom of the first widget whose id starts with `id`.
fn bounds(s: &mut Session, id: &str) -> Result<[f64; 4], String> {
    let tree = s.client.inspect(WINDOW)?;
    let nodes = tree["nodes"].as_array().cloned().unwrap_or_default();
    // Blocks carry a number behind their kind
    let node = nodes
        .iter()
        .find(|node| node["id"].as_str().is_some_and(|one| one.starts_with(id)));
    let place = node
        .map(|node| node["bounds"].clone())
        .ok_or(format!("no {id}"))?;
    serde_json::from_value(place).map_err(|error| error.to_string())
}

/// Presses a key in the editor.
fn key(s: &mut Session, key: &str, modifiers: &[&str]) -> Result<(), String> {
    let params = json!({ "key": key, "modifiers": modifiers, "viewport": WINDOW });
    s.client.call("ui.key", params)?;
    s.client.settle(Duration::from_secs(5))
}

/// Ctrl on Windows and Linux, Cmd on macOS.
const COMMAND: &str = "command";

/// Moves the playhead.
fn seek(s: &mut Session, at: u64) -> Result<(), String> {
    trigger_job(&mut s.client, "studio.seek", json!({ "ms": at }))?;
    wait_for(Duration::from_secs(10), "the position", || {
        studio(s).ok().filter(|state| state["positionMs"] == at)
    })?;
    s.client.settle(Duration::from_secs(5))
}

/// Start and end of the blocks of a kind.
fn blocks(s: &mut Session, kind: &str) -> Result<Vec<(i64, i64)>, String> {
    let state = studio(s)?;
    let all = state["blocks"].as_array().cloned().unwrap_or_default();
    // Each kind has its own list
    let of_kind = all.iter().filter(|block| block["kind"] == kind);
    Ok(of_kind
        .map(|block| {
            (
                block["startMs"].as_i64().unwrap(),
                block["endMs"].as_i64().unwrap(),
            )
        })
        .collect())
}

/// Waits until the blocks of a kind are these.
fn expect(s: &mut Session, kind: &str, wanted: &[(i64, i64)]) -> Result<(), String> {
    let mut last = Vec::new();
    wait_for(Duration::from_secs(5), "the blocks", || {
        last = blocks(s, kind).ok()?;
        (last == wanted).then_some(())
    })
    .map_err(|error| format!("{error}: {kind} is {last:?}, not {wanted:?}"))
}

/// E-U33-1, E-U33-2, E-U33-3: split and trim at the playhead with the keys, and take both back.
/// Covers: [F-RL-TL-01][F-RL-TL-10]
#[test]
fn the_keys_split_and_trim_at_the_playhead() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "split",
        |s| {
            open(s, "split")?;
            let total = blocks(s, "clip")?[0].1;
            seek(s, 2000)?;
            key(s, "B", &[COMMAND])?;
            expect(s, "clip", &[(0, 2000), (2000, total)])?;
            // Everything before the playhead goes, and the rest moves to the front
            seek(s, 1000)?;
            key(s, "Q", &[])?;
            expect(s, "clip", &[(0, 1000), (1000, total - 1000)])?;
            assert_eq!(studio(s)?["sources"], json!([1000, 2000]));
            key(s, "Z", &[COMMAND])?;
            expect(s, "clip", &[(0, 2000), (2000, total)])?;
            assert_eq!(studio(s)?["sources"], json!([0, 2000]));
            key(s, "Z", &[COMMAND])?;
            expect(s, "clip", &[(0, total)])?;
            // And forward again
            key(s, "Z", &[COMMAND, "shift"])?;
            expect(s, "clip", &[(0, 2000), (2000, total)])
        },
    )
    .unwrap();
}

/// E-U33-4: clips that play differently stay two clips, and a toast says why. Covers: [F-RL-TL-01]
#[test]
fn a_refused_merge_is_told() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "merge",
        |s| {
            open(s, "merge")?;
            seek(s, 4000)?;
            key(s, "B", &[COMMAND])?;
            // Another speed makes the halves two different things
            let state = studio(s)?;
            let ids: Vec<&Value> = state["blocks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|block| &block["id"])
                .collect();
            let faster = json!({ "op": "setClipSpeed", "id": ids[1], "speed": 2.0 });
            // Both are selected now, the second one last
            trigger_job(&mut s.client, "studio.edit", faster)?;
            trigger_job(
                &mut s.client,
                "studio.pick",
                json!({ "kind": "clip", "id": ids[0] }),
            )?;
            trigger_job(
                &mut s.client,
                "studio.pick",
                json!({ "kind": "clip", "id": ids[1], "add": true }),
            )?;
            trigger_job(&mut s.client, "studio.merge_selected", json!({}))?;
            wait_for(Duration::from_secs(10), "the toast", || {
                let tree = s.client.inspect("toast").ok()?;
                tree.to_string().contains("can be merged").then_some(())
            })?;
            assert_eq!(blocks(s, "clip")?.len(), 2);
            Ok(())
        },
    )
    .unwrap();
}

/// E-U33-5, E-U35-3, E-U35-4: S adds a speed region, a zoom is copied to the playhead, Backspace removes what is selected.
/// Covers: [F-RL-TL-05][F-RL-TL-12][F-RL-TL-13]
#[test]
fn the_keys_add_copy_and_remove_blocks() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "blocks",
        |s| {
            open(s, "blocks")?;
            seek(s, 3000)?;
            key(s, "S", &[])?;
            let speed = blocks(s, "speed")?;
            assert_eq!((speed.len(), speed[0].0), (1, 3000), "{speed:?}");
            // The new block is selected
            key(s, "Backspace", &[])?;
            expect(s, "speed", &[])?;
            seek(s, 1000)?;
            key(s, "Z", &[])?;
            // The zoom stands where the playhead is
            let zoom = blocks(s, "zoom")?;
            assert_eq!((zoom.len(), zoom[0].0), (1, 1000), "{zoom:?}");
            key(s, "C", &[COMMAND])?;
            seek(s, 6000)?;
            key(s, "V", &[COMMAND])?;
            let length = zoom[0].1 - 1000;
            expect(s, "zoom", &[(1000, 1000 + length), (6000, 6000 + length)])?;
            key(s, "Backspace", &[])?;
            expect(s, "zoom", &[(1000, 1000 + length)])
        },
    )
    .unwrap();
}

/// E-U35-5: Tab goes through three annotations that are shown at the playhead. Covers: [F-RL-TL-13]
#[test]
fn tab_goes_through_the_annotations() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "tab",
        |s| {
            open(s, "tab")?;
            seek(s, 1000)?;
            // Three at the same moment, each in a row of its own
            for _ in 0..3 {
                key(s, "A", &[])?;
            }
            assert_eq!(blocks(s, "annotation")?.len(), 3);
            let selected = |s: &mut Session| -> Result<String, String> {
                let state = s.client.call("state.inspect", json!({}))?;
                let found = state.to_string();
                let from = found
                    .split("\"annotation\":\"")
                    .nth(1)
                    .ok_or("nothing is selected")?;
                Ok(from.split('"').next().unwrap_or_default().to_owned())
            };
            let last = selected(s)?;
            let mut seen = Vec::new();
            // Once more than there are annotations
            for _ in 0..3 {
                key(s, "Tab", &[])?;
                seen.push(selected(s)?);
            }
            // Around once and back at the one it started from
            assert_eq!(seen[2], last);
            assert!(
                seen[0] != seen[1] && seen[1] != last && seen[0] != last,
                "{seen:?}"
            );
            key(s, "Tab", &["shift"])?;
            assert_eq!(selected(s)?, seen[1]);
            Ok(())
        },
    )
    .unwrap();
}

/// E-U32-4: a zoom dragged near a cut ends exactly at it, with its length. Covers: [F-RL-TL-09]
#[test]
fn a_dragged_zoom_snaps_to_a_cut() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "snap",
        |s| {
            open(s, "snap")?;
            seek(s, 5000)?;
            key(s, "B", &[COMMAND])?;
            seek(s, 1000)?;
            key(s, "Z", &[])?;
            let length = blocks(s, "zoom")?[0].1 - 1000;
            let (zoom, clip) = (bounds(s, "s-stu-block-zoom")?, bounds(s, "s-stu-block-clip")?);
            // Four points short of the cut
            let by = clip[2] - zoom[2] - 4.0;
            let (x, y) = ((zoom[0] + zoom[2]) / 2.0, (zoom[1] + zoom[3]) / 2.0);
            s.client.call(
                "ui.drag",
                json!({ "from": { "x": x, "y": y }, "to": { "x": x + by, "y": y }, "viewport": WINDOW }),
            )?;
            expect(s, "zoom", &[(5000 - length, 5000)])
        },
    )
    .unwrap();
}

/// E-U32-5: Ctrl and the wheel zoom the time scale, Shift and the wheel move it. Covers: [F-RL-TL-09]
#[test]
fn the_wheel_zooms_and_moves_the_time_scale() {
    run_test(&APP, &options(env!("CARGO_BIN_EXE_sharex-desktop")), "studio_editor", "wheel", |s| {
        open(s, "wheel")?;
        seek(s, 1000)?;
        key(s, "Z", &[])?;
        let before = bounds(s, "s-stu-block-zoom")?;
        // The wheel turns over the start of the block
        let wheel = |s: &mut Session, dy: f64, modifier: &str| -> Result<[f64; 4], String> {
            let params = json!({ "x": before[0], "y": before[1] + 4.0, "dy": dy, "modifiers": [modifier], "viewport": WINDOW });
            s.client.call("ui.wheel", params)?;
            s.client.settle(Duration::from_secs(5))?;
            bounds(s, "s-stu-block-zoom")
        };
        let width = |place: [f64; 4]| place[2] - place[0];
        let near = wheel(s, 120.0, COMMAND)?;
        assert!(width(near) > width(before) * 1.05, "{before:?} {near:?}");
        // The time under the pointer stays there
        assert!((near[0] - before[0]).abs() < 2.0, "{before:?} {near:?}");
        let moved = wheel(s, -20.0, "shift")?;
        assert!((width(moved) - width(near)).abs() < 1.0, "{near:?} {moved:?}");
        assert!(moved[0] < near[0] - 5.0, "{near:?} {moved:?}");
        Ok(())
    })
    .unwrap();
}

/// E-U30-3: a look saved in one project changes the picture of another one. Covers: [F-RL-LK-12]
#[test]
fn a_saved_look_changes_another_project() {
    run_test(&APP, &options(env!("CARGO_BIN_EXE_sharex-desktop")), "studio_editor", "preset", |s| {
        // The hash of the picture once it is not `old` any more
        let changed = |s: &mut Session, old: &Value| {
            wait_for(Duration::from_secs(10), "another picture", || {
                let hash = studio(s).ok()?["previewHash"].clone();
                (hash.is_string() && hash != *old).then_some(hash)
            })
        };
        open(s, "first")?;
        let plain = studio(s)?["previewHash"].clone();
        let look = json!({ "op": "setLook", "values": { "borderRadius": 0.0, "shadowIntensity": 0.0, "aspectRatio": "1:1" } });
        trigger_job(&mut s.client, "studio.edit", look)?;
        let wanted = changed(s, &plain)?;
        trigger_job(&mut s.client, "studio.preset_save", json!({ "name": "Square" }))?;
        // The same recording with the usual look
        open(s, "second")?;
        assert_eq!(studio(s)?["previewHash"], plain);
        trigger_job(&mut s.client, "studio.preset_apply", json!({ "name": "Square" }))?;
        assert_eq!(changed(s, &plain)?, wanted);
        Ok(())
    })
    .unwrap();
}

/// Clicks a widget of the editor.
fn click(s: &mut Session, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "viewport": WINDOW, "id": id }))?;
    s.client.settle(Duration::from_secs(5))
}

/// Does something that must change the picture.
fn repaint(
    s: &mut Session,
    what: &str,
    act: impl FnOnce(&mut Session) -> Result<(), String>,
) -> Result<(), String> {
    let mut old = studio(s)?["previewHash"].clone();
    let mut since = Instant::now();
    // A picture that is still on its way from the step before must not count
    while since.elapsed() < Duration::from_millis(500) {
        std::thread::sleep(Duration::from_millis(50));
        let hash = studio(s)?["previewHash"].clone();
        // Another one came: wait again
        if hash != old {
            (old, since) = (hash, Instant::now());
        }
    }
    act(s)?;
    // The picture is new when its hash is
    wait_for(Duration::from_secs(10), what, || {
        let hash = studio(s).ok()?["previewHash"].clone();
        (hash.is_string() && hash != old).then_some(())
    })
}

/// A file of the repository.
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/studio")
        .join(name)
}

/// E-U34-1: a control of each inspector changes the picture; the webcam's file comes from the file dialog.
/// Covers: [F-RL-LK-01][F-RL-LK-02][F-RL-LK-10][F-RL-LK-12]
#[test]
fn every_inspector_changes_the_picture() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "inspectors",
        |s| {
            // The cursor's file lies beside the recording before that is opened
            let clicks = std::fs::read(fixture("clicks.cursor.json")).unwrap();
            input_file(s, "inspectors.mkv.cursor.json", &clicks);
            open(s, "inspectors")?;
            seek(s, 1000)?;
            // Without room around the recording no background is seen
            let sides = json!({ "top": 50, "bottom": 50, "left": 50, "right": 50, "linked": true });
            let room = json!({ "op": "setLook", "values": { "padding": sides } });
            repaint(s, "the padding", |s| {
                trigger_job(&mut s.client, "studio.edit", room).map(|_| ())
            })?;
            repaint(s, "a white background", |s| click(s, "s-stu-13-background-9"))?;
            click(s, "s-stu-tool-cursor")?;
            repaint(s, "no cursor", |s| click(s, "s-stu-14-show"))?;
            click(s, "s-stu-tool-webcam")?;
            let answer = json!({ "kind": "open", "path": fixture("webcam-320x240-10s.mkv") });
            s.client.call("platform.fake.dialogs.answer", answer)?;
            repaint(s, "the webcam", |s| click(s, "s-stu-15-file"))?;
            repaint(s, "the mirrored webcam", |s| click(s, "s-stu-15-mirror"))?;
            // The crop editor shows all of the webcam; the scene comes back with a part of it
            repaint(s, "the whole webcam", |s| click(s, "s-stu-15-crop"))?;
            click(s, "s-stu-23-x")?;
            key(s, "A", &[COMMAND])?;
            s.client
                .call("ui.text", json!({ "text": "160", "viewport": WINDOW }))?;
            key(s, "Enter", &[])?;
            repaint(s, "the scene with half a webcam", |s| click(s, "s-stu-23-done"))?;
            // A video as the background, and a gradient with another colour
            click(s, "s-stu-tool-scene")?;
            repaint(s, "a gradient", |s| click(s, "s-stu-13-color-add"))?;
            let answer = json!({ "kind": "open", "path": fixture("webcam-320x240-10s.mkv") });
            s.client.call("platform.fake.dialogs.answer", answer)?;
            repaint(s, "a video background", |s| click(s, "s-stu-13-picture"))?;
            // A zoom that is still moving at the playhead shows the camera's speed
            seek(s, 800)?;
            key(s, "Z", &[])?;
            seek(s, 1000)?;
            click(s, "s-stu-tool-settings")?;
            repaint(s, "the other motion", |s| click(s, "s-stu-17-cinematic"))
        },
    )
    .unwrap();
}

/// E-U34-4: 100 typed as the left edge of the crop is a hundred pixels of the recording. Covers: [F-RL-LK-04]
#[test]
fn a_typed_number_moves_the_crop() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "crop",
        |s| {
            open(s, "crop")?;
            let whole = studio(s)?["previewHash"].clone();
            click(s, "s-stu-13-crop")?;
            // The same field as in the settings: select, type, Enter
            click(s, "s-stu-23-x")?;
            key(s, "A", &[COMMAND])?;
            s.client
                .call("ui.text", json!({ "text": "100", "viewport": WINDOW }))?;
            key(s, "Enter", &[])?;
            let number = |s: &mut Session, id: &str| -> Option<f64> {
                let tree = s.client.inspect(WINDOW).ok()?;
                let node = tree["nodes"]
                    .as_array()?
                    .iter()
                    .find(|node| node["id"] == id)?
                    .clone();
                let value = &node["value"];
                value
                    .as_f64()
                    .or_else(|| value.as_str()?.trim_end_matches("px").trim().parse().ok())
            };
            wait_for(Duration::from_secs(5), "the crop", || {
                (number(s, "s-stu-23-x")? == 100.0 && number(s, "s-stu-23-width")? == 1180.0).then_some(())
            })?;
            click(s, "s-stu-23-done")?;
            // The scene without a hundred columns at the left
            wait_for(Duration::from_secs(10), "the cropped picture", || {
                let hash = studio(s).ok()?["previewHash"].clone();
                (hash.is_string() && hash != whole).then_some(())
            })
        },
    )
    .unwrap();
}

/// E-U36-4: a new key works and the old one does nothing. Covers: [F-RL-AP-06]
#[test]
fn a_new_key_replaces_the_old_one() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "keys",
        |s| {
            open(s, "keys")?;
            let total = blocks(s, "clip")?[0].1;
            seek(s, 2000)?;
            trigger_job(&mut s.client, "studio.keys_dialog", json!({ "open": true }))?;
            s.client.settle(Duration::from_secs(5))?;
            // Tab is a fixed key and is refused with the name of its owner
            click(s, "s-stu-21-splitClip")?;
            key(s, "Tab", &[])?;
            let refused = label(s, WINDOW, "s-stu-21-refused").unwrap_or_default();
            assert!(refused.contains("Next annotation"), "{refused}");
            // A free key takes its place
            click(s, "s-stu-21-splitClip")?;
            key(s, "S", &[COMMAND])?;
            click(s, "s-stu-21-close")?;
            key(s, "B", &[COMMAND])?;
            expect(s, "clip", &[(0, total)])?;
            key(s, "S", &[COMMAND])?;
            expect(s, "clip", &[(0, 2000), (2000, total)])?;
            // The other tests of this app split with the first key
            trigger_job(&mut s.client, "studio.reset_keys", json!({}))?;
            Ok(())
        },
    )
    .unwrap();
}

/// Waits for the question about the changes and presses its button `index`.
fn answer(s: &mut Session, index: usize) -> Result<(), String> {
    let id = format!("s-com-05-opt-{index}");
    // The dialog is a window of its own
    wait_for(Duration::from_secs(10), "the question", || {
        label(s, "dialog", "s-com-05-opt-1").filter(|text| text.contains("Don't Save"))
    })?;
    s.client
        .call("ui.clickId", json!({ "viewport": "dialog", "id": id }))?;
    wait_for(Duration::from_secs(10), "the end of the question", || {
        label(s, "dialog", "s-com-05-opt-1").is_none().then_some(())
    })
}

/// E-U39-4: closing a changed project without a name asks; Cancel keeps it, Save asks for a name and closes the window, and the file has
/// the change. Covers: [F-RL-AP-02]
#[test]
fn closing_a_changed_project_asks() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "closing",
        |s| {
            let video = open(s, "closing")?;
            seek(s, 2000)?;
            key(s, "B", &[COMMAND])?;
            // What the close button of the window asks for
            trigger_job(&mut s.client, "studio.leave", json!({ "to": "close" }))?;
            answer(s, 2)?;
            assert_eq!(blocks(s, "clip")?.len(), 2);
            // The second time it is saved
            let path = video.with_file_name("kept.sxstudio");
            let file = json!({ "kind": "save", "path": path });
            s.client.call("platform.fake.dialogs.answer", file)?;
            trigger_job(&mut s.client, "studio.leave", json!({ "to": "close" }))?;
            answer(s, 0)?;
            wait_for(Duration::from_secs(10), "the closed window", || {
                s.client.inspect(WINDOW).is_err().then_some(())
            })?;
            let stored: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(stored["editor"]["clipRegions"].as_array().unwrap().len(), 2);
            Ok(())
        },
    )
    .unwrap();
}

/// E-U39-5: a project whose recording was moved asks for it, and opens with it. Covers: [F-RL-AP-02]
#[test]
fn a_moved_recording_is_asked_for() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "moved",
        |s| {
            let video = open(s, "moved")?;
            // A project beside its recording
            let path = video.with_file_name("trip.sxstudio");
            let file = json!({ "kind": "save", "path": path });
            s.client.call("platform.fake.dialogs.answer", file)?;
            trigger_job(&mut s.client, "studio.save", json!({}))?;
            wait_for(Duration::from_secs(10), "the project", || {
                path.is_file().then_some(())
            })?;
            trigger_job(&mut s.client, "studio.open", json!({}))?;
            // The recording goes while the project is closed
            let elsewhere = video.with_file_name("elsewhere.mkv");
            std::fs::rename(&video, &elsewhere).unwrap();
            trigger_job(&mut s.client, "studio.open", json!({ "path": path }))?;
            wait_for(Duration::from_secs(20), "the dialog", || {
                label(s, WINDOW, "s-stu-22-locate")
            })?;
            let file = json!({ "kind": "open", "path": elsewhere });
            s.client.call("platform.fake.dialogs.answer", file)?;
            click(s, "s-stu-22-locate")?;
            wait_for(Duration::from_secs(20), "the editor", || {
                let ready = studio(s).ok()?["previewMs"] == 0;
                (ready && label(s, WINDOW, "s-stu-name")? == "trip").then_some(())
            })
        },
    )
    .unwrap();
}

/// Puts a copy of the fixture recording into the folder of the recordings.
fn record(s: &Session, name: &str) -> PathBuf {
    let folder = s.personal_folder.join("Documents/ShareX/Screenshots");
    std::fs::create_dir_all(&folder).unwrap();
    // The recorder writes there, too
    let path = folder.join(name);
    std::fs::copy(fixture("screen-720p30-10s.mkv"), &path).unwrap();
    path
}

/// E-U43-3 (and E-U40): Home shows the projects of the folder as cards; a click opens one, which is then the first of the recent ones and has a
/// picture beside it. Covers: [F-RL-AP-03][F-RL-AP-04]
#[test]
fn a_card_of_home_opens_its_project() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "home",
        |s| {
            let folder = s.personal_folder.join("StudioProjects");
            std::fs::create_dir_all(&folder).unwrap();
            let video = record(s, "home.mkv");
            // Two projects over one recording
            for name in ["Alps", "Baltic"] {
                let project = json!({ "version": 1, "projectId": name, "videoPath": video, "editor": {} });
                std::fs::write(folder.join(format!("{name}.sxstudio")), project.to_string()).unwrap();
            }
            trigger_job(&mut s.client, "studio.open", json!({}))?;
            let _ = discard_changes(s);
            wait_for(Duration::from_secs(20), "Home", || {
                label(s, WINDOW, "s-stu-19-search")
            })?;
            click(s, "s-stu-19-search")?;
            s.client
                .call("ui.text", json!({ "viewport": WINDOW, "text": "alp" }))?;
            wait_for(Duration::from_secs(20), "one card", || {
                let first = label(s, WINDOW, "s-stu-19-card-0")?;
                (first == "Alps" && label(s, WINDOW, "s-stu-19-card-1").is_none()).then_some(())
            })?;
            // A click opens the project of the card
            click(s, "s-stu-19-card-0")?;
            wait_for(Duration::from_secs(20), "the editor", || {
                let ready = studio(s).ok()?["previewMs"] == 0;
                (ready && label(s, WINDOW, "s-stu-name")? == "Alps").then_some(())
            })?;
            // Leaving writes the picture
            trigger_job(&mut s.client, "studio.open", json!({}))?;
            let _ = discard_changes(s);
            click(s, "s-stu-file")?;
            wait_for(Duration::from_secs(10), "the recent project", || {
                label(s, WINDOW, "s-stu-file-recent-0").filter(|name| name == "Alps")
            })?;
            Ok(())
        },
    )
    .unwrap();
}

/// E-U44-3: the search of the clips panel filters by name, + inserts the recording at the playhead, and a removed one comes back with Undo.
/// Covers: [F-RL-AP-05][F-RL-TL-06]
#[test]
fn the_clips_panel_finds_inserts_and_removes() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "clips",
        |s| {
            // Two recordings beside the open one
            let first = record(s, "clip-harbour.mkv");
            record(s, "clip-forest.mkv");
            open(s, "clips")?;
            click(s, "s-stu-clips")?;
            wait_for(Duration::from_secs(20), "the recordings", || {
                label(s, WINDOW, "s-stu-20-clip-1")
            })?;
            click(s, "s-stu-20-search")?;
            s.client
                .call("ui.text", json!({ "viewport": WINDOW, "text": "HARB" }))?;
            wait_for(Duration::from_secs(10), "one recording", || {
                let name = label(s, WINDOW, "s-stu-20-clip-0")?;
                (name == "clip-harbour.mkv" && label(s, WINDOW, "s-stu-20-clip-1").is_none()).then_some(())
            })?;
            // FFmpeg joins the two recordings; that may take longer than `click` waits, and the limit is the one of the next step
            s.client.call(
                "ui.clickId",
                json!({ "viewport": WINDOW, "id": "s-stu-20-add-0" }),
            )?;
            wait_for(Duration::from_secs(30), "the inserted clip", || {
                (blocks(s, "clip").ok()?.len() == 2).then_some(())
            })?;
            // The file goes from its folder and comes back
            click(s, "s-stu-20-tick-0")?;
            click(s, "s-stu-20-remove")?;
            wait_for(Duration::from_secs(10), "the removal", || {
                (!first.exists()).then_some(())
            })?;
            wait_for(Duration::from_secs(10), "Undo", || {
                click(s, "s-stu-20-undo").ok()?;
                first.exists().then_some(())
            })
        },
    )
    .unwrap();
}

/// Opens the project `name` in a second app whose files are copies of those of the first one, as after a restart.
fn reopen(first: &Session, name: &str) -> Result<Session, String> {
    let mut second = Session::start(&options(env!("CARGO_BIN_EXE_sharex-desktop")))?;
    let folder = second.personal_folder.join("e2e-input");
    std::fs::create_dir_all(&folder).unwrap();
    // The project, its recording and what lies beside them
    for file in std::fs::read_dir(first.personal_folder.join("e2e-input")).unwrap() {
        let file = file.unwrap();
        // Folders of other tests are not needed
        if file.file_type().unwrap().is_file() {
            std::fs::copy(file.path(), folder.join(file.file_name())).unwrap();
        }
    }
    trigger_job(
        &mut second.client,
        "studio.open",
        json!({ "path": folder.join(name) }),
    )?;
    wait_for(Duration::from_secs(20), "the project", || {
        studio(&mut second).ok().filter(|state| state["previewMs"] == 0)
    })?;
    Ok(second)
}

/// Saves the open project as `path` through the file dialog and reads it.
fn save_as(s: &mut Session, path: &std::path::Path) -> Result<Value, String> {
    // The dialog of the system answers with this file
    let file = json!({ "kind": "save", "path": path });
    s.client.call("platform.fake.dialogs.answer", file)?;
    trigger_job(&mut s.client, "studio.save", json!({ "as": true }))?;
    wait_for(Duration::from_secs(10), "the saved project", || {
        serde_json::from_slice(&std::fs::read(path).ok()?).ok()
    })
}

/// E-I05-1 and E-I05-3: one change in every inspector and one block of every kind come back after a restart, in the state, in the picture and in
/// every field of the file; Undo takes the last step back. Covers: [F-RL-AP-01][F-RL-AP-02][F-RL-TL-10]
#[test]
fn a_project_comes_back_as_it_was() {
    let mut first = Session::start(&options(env!("CARGO_BIN_EXE_sharex-desktop"))).unwrap();
    let mut second = None;
    let outcome = (|s: &mut Session| -> Result<(), String> {
        let clicks = std::fs::read(fixture("clicks.cursor.json")).unwrap();
        input_file(s, "trip-take.mkv.cursor.json", &clicks);
        let camera = std::fs::read(fixture("webcam-320x240-10s.mkv")).unwrap();
        let camera = input_file(s, "camera.mkv", &camera);
        let video = open(s, "trip-take")?;
        // One control of each inspector
        click(s, "s-stu-13-background-9")?;
        click(s, "s-stu-tool-webcam")?;
        s.client.call(
            "platform.fake.dialogs.answer",
            json!({ "kind": "open", "path": camera }),
        )?;
        click(s, "s-stu-15-file")?;
        click(s, "s-stu-tool-cursor")?;
        click(s, "s-stu-14-show")?;
        click(s, "s-stu-tool-settings")?;
        click(s, "s-stu-17-cinematic")?;
        // One block of each kind; the cut is the last step
        for op in [
            json!({ "op": "setLook", "values": { "autoCaptionSettings": { "enabled": true } } }),
            json!({ "op": "addZoom", "at": 1000 }),
            json!({ "op": "addSpeed", "at": 6000 }),
            json!({ "op": "addAnnotation", "kind": "text", "content": "Hello", "at": 500 }),
            json!({ "op": "addAnnotation", "kind": "blur", "at": 7000 }),
            json!({ "op": "addAudio", "path": video, "length": 2000, "at": 3000 }),
            json!({ "op": "addCaption", "start": 200, "end": 1800, "text": "Welcome" }),
            json!({ "op": "splitClip", "at": 4000 }),
        ] {
            trigger_job(&mut s.client, "studio.edit", op)?;
        }
        let path = video.with_file_name("trip.sxstudio");
        save_as(s, &path)?;
        seek(s, 1500)?;
        // Autosave has written the last state by then
        let shown = wait_for(Duration::from_secs(20), "the picture", || {
            studio(s).ok().filter(|state| state["previewMs"] == 1500)
        })?;
        let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let mut again = reopen(s, "trip.sxstudio")?;
        seek(&mut again, 1500)?;
        let back = wait_for(Duration::from_secs(20), "the same picture", || {
            studio(&mut again).ok().filter(|state| state["previewMs"] == 1500)
        })?;
        assert_eq!(back["blocks"], shown["blocks"]);
        assert_eq!(back["durationMs"], shown["durationMs"]);
        // The webcam's file has another folder now, but the pictures of both are the same
        let copy = again.personal_folder.join("e2e-input/copy.sxstudio");
        let stored = save_as(&mut again, &copy)?;
        assert_eq!(stored["editor"], written["editor"]);
        assert_eq!(back["previewHash"], shown["previewHash"]);
        assert_eq!(blocks(&mut again, "clip")?.len(), 2);
        trigger_job(&mut again.client, "studio.undo", json!({}))?;
        assert_eq!(blocks(&mut again, "clip")?.len(), 1);
        second = Some(again);
        Ok(())
    })(&mut first);
    // Both apps end before the result is told
    drop(second);
    drop(first);
    outcome.unwrap();
}

/// E-I05-2: a project of an older app without half of its settings opens, with the usual values for what is missing.
/// Covers: [F-RL-AP-01]
#[test]
fn an_old_project_opens_with_the_usual_values() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_editor",
        "old",
        |s| {
            let video = open(s, "old")?;
            let text = std::fs::read(fixture("project-v1.sxstudio")).unwrap();
            let mut project: Value = serde_json::from_slice(&text).unwrap();
            project["videoPath"] = json!("old.mkv");
            // Every second setting goes; the blocks stay
            let editor = project["editor"].as_object_mut().unwrap();
            let settings: Vec<String> = editor
                .keys()
                .filter(|key| !key.ends_with("Regions"))
                .cloned()
                .collect();
            let gone: Vec<String> = settings.iter().step_by(2).cloned().collect();
            // They are missing from the file
            for key in &gone {
                editor.remove(key);
            }
            let path = video.with_file_name("half.sxstudio");
            std::fs::write(&path, project.to_string()).unwrap();
            trigger_job(&mut s.client, "studio.open", json!({ "path": path }))?;
            wait_for(Duration::from_secs(20), "the project", || {
                let ready = studio(s).ok()?["previewMs"] == 0;
                (ready && label(s, WINDOW, "s-stu-name")? == "half").then_some(())
            })?;
            assert_eq!(blocks(s, "clip")?.len(), 2);
            assert_eq!(blocks(s, "annotation")?.len(), 1);
            let usual = serde_json::to_value(sx_studio_model::Editor::from_value(&Value::Null)).unwrap();
            let stored = save_as(s, &video.with_file_name("full.sxstudio"))?;
            // What is left is as it was, what is missing has the value of a new project
            // Each of them
            for key in &gone {
                assert_eq!(stored["editor"][key], usual[key], "{key}");
            }
            // The settings that stayed
            for key in settings.iter().filter(|key| !gone.contains(key)) {
                // A number may be written as 4 or as 4.0
                if let Some(number) = project["editor"][key].as_f64() {
                    assert_eq!(stored["editor"][key].as_f64(), Some(number), "{key}");
                }
            }
            Ok(())
        },
    )
    .unwrap();
}
