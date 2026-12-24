//! E2E of the Studio export on the real app (plan v8 K-09).
//!
//! Original: none (deviation X19). A copy of the committed recording is exported with the FFmpeg of this machine; the file
//! host is the mock server of the task suites.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

#[path = "task_support.rs"]
mod task_support;

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::tasks_of;
use sx_e2e_client::mock_http::{MockReply, Received};
use sx_e2e_client::session::{FileSession, Session, run_test};
use task_support::{FILE_ROUTE, discard_changes, input_file, options, set};

static APP: FileSession = OnceLock::new();

fn studio(s: &mut Session) -> Result<Value, String> {
    let answer = s
        .client
        .call("engine.execute", json!({ "id": "studio.state", "params": {} }))?;
    // Some versions of the channel wrap the output
    Ok(answer.get("output").cloned().unwrap_or(answer))
}

/// Opens a copy of the fixture recording called `name`.
fn open(s: &mut Session, name: &str) -> Result<PathBuf, String> {
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/studio/screen-720p30-10s.mkv");
    let video = input_file(s, &format!("{name}.mkv"), &std::fs::read(fixture).unwrap());
    // A copy, so that the export lands in the folder of the test
    trigger_job(&mut s.client, "studio.open", json!({ "path": video }))?;
    wait_for(Duration::from_secs(20), "the first picture", || {
        let _ = discard_changes(s);
        // The header names the file once the window shows it
        let ready = studio(s).ok()?["previewMs"] == 0;
        (ready && label(s, "s-stu-name")?.contains(name)).then_some(())
    })?;
    Ok(video)
}

/// The label of a widget of the editor.
fn label(s: &mut Session, id: &str) -> Option<String> {
    let tree = s.client.inspect("studio").ok()?;
    let nodes = tree["nodes"].as_array()?;
    let node = nodes.iter().find(|node| node["id"] == id)?;
    // A picture has a label, a text its value
    let text = node["label"].as_str().or_else(|| node["value"].as_str());
    Some(text.unwrap_or_default().to_owned())
}

/// Clicks a widget of the editor.
fn click(s: &mut Session, id: &str) -> Result<(), String> {
    let place = json!({ "viewport": "studio", "id": id });
    s.client.call("ui.clickId", place)?;
    s.client.settle(Duration::from_secs(5))
}

/// Presses a button that starts an export. The app is busy until the export ends, so nothing waits for a quiet moment here.
fn start(s: &mut Session, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "viewport": "studio", "id": id }))
        .map(|_| ())
}

/// Waits until the export that runs has written its file.
fn exported(s: &mut Session, file: &std::path::Path) -> Result<(), String> {
    wait_for(Duration::from_secs(60), "the exported file", || {
        let done = studio(s).ok()?["export"] == "done";
        (done && file.is_file()).then_some(())
    })
}

fn uploads(s: &Session) -> Vec<Received> {
    let route = FILE_ROUTE.trim_start_matches("POST ");
    s.server
        .received()
        .into_iter()
        .filter(|r| r.url.starts_with(route))
        .collect()
}

/// E-K09-5: the exported file runs the file task, and the file host receives exactly that file.
/// Covers: [F-RL-EX-06]
#[test]
fn the_exported_file_is_uploaded() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_export",
        "upload",
        |s| {
            when_idle(&mut s.client)?;
            s.server.reply(
                FILE_ROUTE,
                MockReply {
                    body: br#"{"link":"https://i.example.test/v.mp4"}"#.to_vec(),
                    ..MockReply::default()
                },
            );
            set(
                s,
                &[
                    ("DefaultTaskSettings.AfterCaptureJob", json!("UploadImageToHost")),
                    ("DefaultTaskSettings.FileDestination", json!("CustomFileUploader")),
                ],
            )?;
            // The upload is the end of the way: export, file task, file host
            let video = open(s, "export")?;
            trigger_job(&mut s.client, "studio.export", json!({ "longest": 320 }))?;
            wait_for(Duration::from_secs(30), "the end of the export", || {
                studio(s).ok().filter(|state| state["export"] == "done")
            })?;
            // A timeout says what the file task did instead
            let request = wait_for(Duration::from_secs(20), "the upload", || uploads(s).pop())
                .map_err(|error| format!("{error}; tasks {:?}", tasks_of(&mut s.client)))?;
            let file = std::fs::read(video.with_file_name("export.mp4")).unwrap();
            assert!(
                file.len() > 10_000 && &file[4..8] == b"ftyp",
                "{} bytes",
                file.len()
            );
            assert!(
                request.body.windows(file.len()).any(|part| part == file),
                "another file was sent"
            );
            assert!(String::from_utf8_lossy(&request.body).contains("filename=\"export.mp4\""));
            Ok(())
        },
    )
    .unwrap();
}

/// Cancel in the middle: no file, no upload, and the next export runs. Covers: [F-RL-EX-06]
#[test]
fn a_cancelled_export_leaves_nothing() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_export",
        "cancel",
        |s| {
            when_idle(&mut s.client)?;
            let before = uploads(s).len();
            let video = open(s, "cancelled")?;
            // Full size, so that there is time to cancel
            trigger_job(&mut s.client, "studio.export", json!({}))?;
            wait_for(Duration::from_secs(20), "some frames", || {
                studio(s)
                    .ok()
                    .filter(|state| state["exportDone"].as_u64() > Some(5))
            })?;
            trigger_job(&mut s.client, "studio.export_cancel", json!({}))?;
            wait_for(Duration::from_secs(10), "the end", || {
                studio(s).ok().filter(|state| state["export"] == "cancelled")
            })?;
            // Neither the file nor its unfinished form is left
            assert!(!video.with_file_name("cancelled.mp4").exists());
            assert!(!video.with_file_name("cancelled.part.mp4").exists());
            assert_eq!(uploads(s).len(), before);
            Ok(())
        },
    )
    .unwrap();
}

/// E-U38-4: with captions asked for, the export leaves the video and both subtitle files, and nothing else. Covers: [F-RL-EX-05]
#[test]
fn captions_are_exported_beside_the_video() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_export",
        "captions",
        |s| {
            when_idle(&mut s.client)?;
            // The recording has one caption
            let video = open(s, "spoken")?;
            let caption =
                json!({ "op": "addCaption", "start": 1000, "end": 2500, "text": "Hello", "joined": false });
            trigger_job(&mut s.client, "studio.edit", caption)?;
            let wanted = json!({ "longest": 320, "captions": true });
            trigger_job(&mut s.client, "studio.export", wanted)?;
            wait_for(Duration::from_secs(30), "the end of the export", || {
                studio(s).ok().filter(|state| state["export"] == "done")
            })?;
            // Everything that was written beside it
            let files = std::fs::read_dir(video.parent().unwrap()).unwrap();
            let mut names: Vec<String> = files
                .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|name| name.starts_with("spoken") && !name.contains(".mkv"))
                .collect();
            names.sort();
            assert_eq!(names, ["spoken.mp4", "spoken.srt", "spoken.vtt"]);
            let srt = std::fs::read_to_string(video.with_extension("srt")).unwrap();
            assert_eq!(srt, "1\n00:00:01,000 --> 00:00:02,500\nHello\n");
            Ok(())
        },
    )
    .unwrap();
}

/// E-U41-4: the dialog shows the choices of one format at a time, and the GIF is written with them.
/// Covers: [F-RL-EX-02][F-RL-EX-03][F-RL-EX-04]
#[test]
fn the_dialog_exports_a_gif() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_export",
        "gif",
        |s| {
            when_idle(&mut s.client)?;
            let video = open(s, "moving")?;
            // One second is enough
            let split = json!({ "op": "splitClip", "at": 1000 });
            trigger_job(&mut s.client, "studio.edit", split)?;
            let clips = studio(s)?["blocks"].clone();
            let rest = clips
                .as_array()
                .unwrap()
                .iter()
                .find(|block| block["kind"] == "clip" && block["startMs"] == 1000)
                .unwrap()["id"]
                .clone();
            trigger_job(
                &mut s.client,
                "studio.edit",
                json!({ "op": "deleteClip", "id": rest }),
            )?;
            click(s, "s-stu-export")?;
            assert!(label(s, "s-stu-18-fhd").is_some() && label(s, "s-stu-18-loop").is_none());
            click(s, "s-stu-18-gif")?;
            assert!(label(s, "s-stu-18-fhd").is_none() && label(s, "s-stu-18-loop").is_some());
            click(s, "s-stu-18-fps-20")?;
            start(s, "s-stu-18-save")?;
            let file = video.with_extension("gif");
            exported(s, &file)?;
            let said = label(s, "s-stu-18-done").unwrap_or_default();
            assert!(said.contains("moving.gif"), "{said}");
            let bytes = std::fs::read(&file).unwrap();
            // The head of the format, then the width and the height
            assert_eq!(&bytes[..6], b"GIF89a");
            let side = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
            assert_eq!((side(6), side(8)), (1280, 720));
            // Every picture starts with its delay in hundredths of a second: 20 a second are 5
            let head = [0x21, 0xf9, 0x04];
            let delays: Vec<u16> = bytes
                .windows(6)
                .filter(|part| part.starts_with(&head))
                .map(|part| u16::from_le_bytes([part[4], part[5]]))
                .collect();
            assert!(delays.len() >= 15 && delays.contains(&5), "{delays:?}");
            click(s, "s-stu-18-mp4")?;
            click(s, "s-stu-18-close")
        },
    )
    .unwrap();
}

/// E-U41-5: "Save" leaves the file and nothing else happens; "Save and run tasks" sends it to the file host.
/// Covers: [F-RL-EX-06]
#[test]
fn only_the_second_button_runs_the_tasks() {
    run_test(
        &APP,
        &options(env!("CARGO_BIN_EXE_sharex-desktop")),
        "studio_export",
        "buttons",
        |s| {
            when_idle(&mut s.client)?;
            s.server.reply(
                FILE_ROUTE,
                MockReply {
                    body: br#"{"link":"https://i.example.test/b.mp4"}"#.to_vec(),
                    ..MockReply::default()
                },
            );
            set(
                s,
                &[
                    ("DefaultTaskSettings.AfterCaptureJob", json!("UploadImageToHost")),
                    ("DefaultTaskSettings.FileDestination", json!("CustomFileUploader")),
                ],
            )?;
            let video = open(s, "two-ways")?;
            let before = uploads(s).len();
            click(s, "s-stu-export")?;
            start(s, "s-stu-18-save")?;
            exported(s, &video.with_extension("mp4"))?;
            when_idle(&mut s.client)?;
            assert_eq!(uploads(s).len(), before);
            // The second file gets a number
            start(s, "s-stu-18-run")?;
            exported(s, &video.with_file_name("two-ways (2).mp4"))?;
            let sent = wait_for(Duration::from_secs(20), "the upload", || {
                (uploads(s).len() > before).then(|| uploads(s).pop()).flatten()
            })?;
            assert!(String::from_utf8_lossy(&sent.body).contains("filename=\"two-ways (2).mp4\""));
            assert_eq!(uploads(s).len(), before + 1);
            click(s, "s-stu-18-close")
        },
    )
    .unwrap();
}
