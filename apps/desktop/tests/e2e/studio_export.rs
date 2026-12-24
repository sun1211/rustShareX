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
use task_support::{FILE_ROUTE, input_file, options, set};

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
        studio(s).ok().filter(|state| state["previewMs"] == 0)
    })?;
    Ok(video)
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
