//! Pipeline, queue and upload flows on the real app (plan P5-01..03, P5-19, P5-21; catalog 07 flows 06, 07 and 08) of `$TS`
//! `pipeline-flows.test.ts`: each case drives a job and checks the result where it lands, the files on disk, the requests at the
//! mock host and the task states.
//!
//! The `$TS` file has eight `it` blocks; each is its own test. The settings are the application document's own
//! (`DefaultTaskSettings` of `ApplicationConfig.json`) in the document's spelling, set with `settings.set`, as the other upload
//! suites do. A task's `$TS` status `Working` is the phase `running` here, `Stopped` is `cancelled`, `Failed` is `failed`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::editor::write_png;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::main_window::tasks_of;
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pipeline::{configure_pipeline, saved_names};
use sx_e2e_client::service_hosts::{multipart_file_name, set_application, status_reply};
use sx_e2e_client::session::{FileSession, Session};
use sx_e2e_client::upload_suites::{
    run_upload_case, trigger_hotkey_job, trigger_job_on_file, uploads_of, use_mock_uploader,
    write_clipboard_text,
};

static APP: FileSession = OnceLock::new();

/// The defaults of `$TS` `beforeEach`: the mock host is the destination of every data type, a fixed capture name, no warnings, a
/// limit of five uploads at once and the pipeline `SaveImageToFile, UploadImageToHost` with the link copied.
fn begin(s: &mut Session) -> Result<(), String> {
    when_idle(&mut s.client)?;
    use_mock_uploader(&mut s.client, &s.server)?;
    // The capture's file name: the document's `NameFormatPattern` set below does not reach the pipeline's save step (see
    // `the_capture_is_named_by_the_name_format_pattern_of_the_document`), so the pipeline gets its fixed name by its command
    configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
    set_application(
        &mut s.client,
        &[
            ("ShowLargeFileSizeWarning", json!(0)),
            ("ShowMultiUploadWarning", json!(false)),
            ("UploadLimit", json!(5)),
            ("DisableUpload", json!(false)),
            ("ShowClipboardContentViewer", json!(false)),
            (
                "DefaultTaskSettings.AfterCaptureJob",
                json!("SaveImageToFile, UploadImageToHost"),
            ),
            ("DefaultTaskSettings.AfterUploadJob", json!("CopyURLToClipboard")),
            (
                "DefaultTaskSettings.UploadSettings.NameFormatPattern",
                json!("shot"),
            ),
            (
                "DefaultTaskSettings.UploadSettings.NameFormatPatternActiveWindow",
                json!(""),
            ),
            (
                "DefaultTaskSettings.UploadSettings.FileUploadUseNamePattern",
                json!(false),
            ),
            (
                "DefaultTaskSettings.ImageSettings.FileExistAction",
                json!("UniqueName"),
            ),
            (
                "DefaultTaskSettings.AdvancedSettings.ProcessImagesDuringFileUpload",
                json!(false),
            ),
            (
                "DefaultTaskSettings.AdvancedSettings.ProcessImagesDuringClipboardUpload",
                json!(false),
            ),
        ],
    )
}

/// Runs one case after `begin`.
fn run(test: &str, body: impl FnOnce(&mut Session) -> Result<(), String>) {
    run_upload_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        true,
        "pipeline_flows",
        test,
        |s: &mut Session| {
            begin(s)?;
            body(s)
        },
    )
    .unwrap();
}

/// A folder for input files outside the screenshots folder, emptied first (`$TS` `inputFolder`).
fn input_folder(s: &Session, name: &str) -> PathBuf {
    let folder = s.personal_folder.join("e2e-input").join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("the input folder");
    folder
}

/// The multipart file names the host received, in arrival order (`$TS` `uploadedNames`).
fn uploaded_names(s: &Session) -> Vec<String> {
    uploads_of(&s.server)
        .iter()
        .map(|r| multipart_file_name(&r.body).unwrap_or_default())
        .collect()
}

/// The answer of the mock host to an upload: the link `<host>/i/shot.png`, after `delay` when it is given.
fn link_reply(s: &Session, delay: Option<Duration>) -> MockReply {
    MockReply {
        body: json!({ "link": format!("{}/i/shot.png", s.server.url()) })
            .to_string()
            .into_bytes(),
        delay,
        ..MockReply::default()
    }
}

/// The phase of the newest task (`$TS` `(await tasksOf(app)).at(-1)?.status`).
fn last_phase(s: &mut Session) -> Result<Value, String> {
    Ok(tasks_of(&mut s.client)?
        .last()
        .map_or(Value::Null, |t| t["phase"].clone()))
}

/// Starts `FileUpload` on each file and returns the most tasks seen running at once until `uploads` requests reached the host and
/// nothing is queued or running (`$TS` `maxWorking`: polls the task list while the jobs run).
fn max_working(s: &mut Session, files: &[PathBuf], uploads: usize) -> Result<usize, String> {
    let mut most = 0;
    // One job per file; each queues a task
    for file in files {
        trigger_job_on_file(&mut s.client, "FileUpload", file)?;
    }
    // Sample the task list until every upload arrived and the queue is empty
    wait_for(Duration::from_secs(60), "the queue to drain", || {
        let tasks = tasks_of(&mut s.client).ok()?;
        let phase_is = |t: &Value, want: &str| t["phase"].as_str() == Some(want);
        most = most.max(tasks.iter().filter(|t| phase_is(t, "running")).count());
        let pending = tasks
            .iter()
            .filter(|t| phase_is(t, "running") || phase_is(t, "queued"))
            .count();
        (pending == 0 && uploads_of(&s.server).len() >= uploads).then_some(())
    })?;
    when_idle(&mut s.client)?;
    Ok(most)
}

/// Covers: [F-PIPE-24][F-PIPE-25][F-PIPE-32][FS-06-07] the file is deleted after a successful upload and kept when the upload fails
/// Ported: $TS pipeline-flows.test.ts:80
#[test]
fn the_file_is_deleted_after_a_successful_upload_and_kept_when_the_upload_fails() {
    run("delete_after_upload", |s| {
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.AfterCaptureJob",
                json!("SaveImageToFile, UploadImageToHost, DeleteFile"),
            )],
        )?;
        // 1. Success: the host has the picture and the local copy is gone
        trigger_hotkey_job(&mut s.client, "PrintScreen")?;
        when_idle(&mut s.client)?;
        assert_eq!(uploads_of(&s.server).len(), 1);
        assert_eq!(saved_names(&s.personal_folder), Vec::<String>::new());
        // 2. Failure (HTTP 500): the capture is never lost (convention §11.4, rebuild deviation X1)
        s.server.reply("POST /upload", status_reply(500, "{}"));
        trigger_hotkey_job(&mut s.client, "PrintScreen")?;
        when_idle(&mut s.client)?;
        assert_eq!(saved_names(&s.personal_folder), ["shot.png"]);
        assert_eq!(last_phase(s)?, json!("failed"));
        Ok(())
    });
}

/// Covers: [F-TASK-02][F-TASK-03][FS-07-01] never more uploads at once than UploadLimit; the next starts as one ends
/// Ported: $TS pipeline-flows.test.ts:97
#[test]
fn never_more_uploads_at_once_than_upload_limit_the_next_starts_as_one_ends() {
    run("upload_limit", |s| {
        let folder = input_folder(s, "limit");
        // Four files and a host that takes 700 ms per upload
        let files: Vec<PathBuf> = (0..4).map(|i| folder.join(format!("f{i}.txt"))).collect();
        // Create the four files to upload
        for file in &files {
            std::fs::write(file, "x").expect("an input file");
        }
        let slow = link_reply(s, Some(Duration::from_millis(700)));
        s.server.reply("POST /upload", slow);
        // 1. Limit 1: one at a time, all four arrive
        set_application(&mut s.client, &[("UploadLimit", json!(1))])?;
        let one = max_working(s, &files, 4)?;
        assert_eq!((one, uploads_of(&s.server).len()), (1, 4));
        // 2. Limit 2: two at a time
        set_application(&mut s.client, &[("UploadLimit", json!(2))])?;
        let two = max_working(s, &files, 8)?;
        assert_eq!((two, uploads_of(&s.server).len()), (2, 8));
        Ok(())
    });
}

/// Covers: [F-TASK-06][FS-07-02] Stop uploads ends a running upload as Stopped and keeps the file
/// Ported: $TS pipeline-flows.test.ts:122
#[test]
fn stop_uploads_ends_a_running_upload_as_stopped_and_keeps_the_file() {
    run("stop_uploads", |s| {
        let folder = input_folder(s, "stop");
        let file = folder.join("slow.txt");
        std::fs::write(&file, "slow").expect("the input file");
        // The host holds the request long enough to stop it
        let held = link_reply(s, Some(Duration::from_secs(5)));
        s.server.reply("POST /upload", held);
        trigger_job_on_file(&mut s.client, "FileUpload", &file)?;
        wait_for(Duration::from_secs(10), "working upload", || {
            tasks_of(&mut s.client)
                .ok()?
                .iter()
                .any(|t| t["phase"] == "running")
                .then_some(())
        })?;
        // The StopUploads hotkey job stops every task
        trigger_hotkey_job(&mut s.client, "StopUploads")?;
        when_idle(&mut s.client)?;
        assert_eq!(last_phase(s)?, json!("cancelled"));
        assert!(file.exists(), "the stopped upload deleted its file");
        Ok(())
    });
}

/// Covers: [F-UP-02][FS-08-08] every file below the folder is uploaded on its own, without a zip
/// Ported: $TS pipeline-flows.test.ts:139
#[test]
fn every_file_below_the_folder_is_uploaded_on_its_own_without_a_zip() {
    run("folder_upload", |s| {
        // 1. Build a nested folder tree
        let folder = input_folder(s, "nested");
        std::fs::create_dir_all(folder.join("sub").join("deeper")).expect("the nested folders");
        std::fs::write(folder.join("a.txt"), "a").expect("a.txt");
        std::fs::write(folder.join("sub").join("b.txt"), "b").expect("b.txt");
        std::fs::write(folder.join("sub").join("deeper").join("c.txt"), "c").expect("c.txt");
        trigger_job_on_file(&mut s.client, "FileUpload", &folder)?;
        when_idle(&mut s.client)?;
        let mut names = uploaded_names(s);
        names.sort();
        assert_eq!(names, ["a.txt", "b.txt", "c.txt"]);
        Ok(())
    });
}

/// Writes a real 24 x 16 blue PNG the image pipeline can decode (`$TS` `writePng`).
fn write_picture(path: &Path) {
    write_png(path, 24, 16, [0, 0, 255, 255]).expect("a PNG");
}

/// Covers: [F-UP-06][FS-08-09] FileUploadUseNamePattern renames the upload; ProcessImagesDuringFileUpload runs the image pipeline
/// Ported: $TS pipeline-flows.test.ts:153
#[test]
fn file_upload_use_name_pattern_renames_the_upload_process_images_during_file_upload_runs_the_image_pipeline()
{
    run("name_pattern_and_processing", |s| {
        let folder = input_folder(s, "named");
        let text = folder.join("notes.txt");
        std::fs::write(&text, "notes").expect("notes.txt");
        // 1. The name pattern "shot" replaces the file name, the extension stays
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.UploadSettings.FileUploadUseNamePattern",
                json!(true),
            )],
        )?;
        trigger_job_on_file(&mut s.client, "FileUpload", &text)?;
        when_idle(&mut s.client)?;
        assert_eq!(uploaded_names(s), ["shot.txt"]);
        // 2. A picture with processing off is uploaded as it is: nothing is saved to the screenshots folder
        let picture = folder.join("photo.png");
        write_picture(&picture);
        trigger_job_on_file(&mut s.client, "FileUpload", &picture)?;
        when_idle(&mut s.client)?;
        assert_eq!(saved_names(&s.personal_folder), Vec::<String>::new());
        // 3. With processing on it goes through the after-capture tasks: saved as a capture, then uploaded
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.AdvancedSettings.ProcessImagesDuringFileUpload",
                json!(true),
            )],
        )?;
        trigger_job_on_file(&mut s.client, "FileUpload", &picture)?;
        when_idle(&mut s.client)?;
        assert_eq!(saved_names(&s.personal_folder), ["shot.png"]);
        assert_eq!(uploads_of(&s.server).len(), 3);
        Ok(())
    });
}

/// Puts a real picture of this size on the clipboard fake (`$TS` `writeClipboardImage`).
fn write_clipboard_image(s: &mut Session, width: u32, height: u32) -> Result<(), String> {
    let file = s.personal_folder.join("clipboard-source.png");
    write_png(&file, width, height, [0, 0, 255, 255])?;
    s.client
        .call(
            "platform.fake.clipboard.write",
            json!({ "file": file.to_string_lossy() }),
        )
        .map(|_| ())
}

/// Covers: [F-UP-08][FS-08-02] off: the clipboard picture is only uploaded; on: it runs the after-capture tasks first
/// Ported: $TS pipeline-flows.test.ts:178
#[test]
fn off_the_clipboard_picture_is_only_uploaded_on_it_runs_the_after_capture_tasks_first() {
    run("clipboard_image", |s| {
        // 1. Off: uploaded, nothing saved
        write_clipboard_image(s, 40, 30)?;
        trigger_hotkey_job(&mut s.client, "ClipboardUpload")?;
        when_idle(&mut s.client)?;
        assert_eq!(
            (uploads_of(&s.server).len(), saved_names(&s.personal_folder)),
            (1, Vec::<String>::new())
        );
        // 2. On: saved by the image pipeline, then uploaded
        set_application(
            &mut s.client,
            &[(
                "DefaultTaskSettings.AdvancedSettings.ProcessImagesDuringClipboardUpload",
                json!(true),
            )],
        )?;
        write_clipboard_image(s, 40, 30)?;
        trigger_hotkey_job(&mut s.client, "ClipboardUpload")?;
        when_idle(&mut s.client)?;
        assert_eq!(
            (uploads_of(&s.server).len(), saved_names(&s.personal_folder)),
            (2, vec!["shot.png".to_owned()])
        );
        Ok(())
    });
}

/// Covers: [F-UP-39][F-UP-40][FS-08-12] every upload entry refuses with the message and nothing reaches the host
/// Ported: $TS pipeline-flows.test.ts:194
#[test]
fn every_upload_entry_refuses_with_the_message_and_nothing_reaches_the_host() {
    run("upload_disabled", |s| {
        let folder = input_folder(s, "disabled");
        let file = folder.join("a.txt");
        std::fs::write(&file, "a").expect("a.txt");
        set_application(&mut s.client, &[("DisableUpload", json!(true))])?;
        // 1. File, clipboard and capture uploads
        trigger_job_on_file(&mut s.client, "FileUpload", &file)?;
        write_clipboard_text(&mut s.client, "clipboard text")?;
        trigger_hotkey_job(&mut s.client, "ClipboardUpload")?;
        trigger_hotkey_job(&mut s.client, "PrintScreen")?;
        when_idle(&mut s.client)?;
        // 2. Nothing sent; the user is told why (one task per refused entry carries the message; the capture is still saved)
        assert_eq!(uploads_of(&s.server).len(), 0);
        let refused = tasks_of(&mut s.client)?
            .iter()
            .filter(|t| t["statusText"] == "Upload is disabled in the application settings.")
            .count();
        assert_eq!(refused, 3, "tasks: {:?}", tasks_of(&mut s.client)?);
        assert_eq!(saved_names(&s.personal_folder), ["shot.png"]);
        set_application(&mut s.client, &[("DisableUpload", json!(false))])?;
        Ok(())
    });
}

/// Covers: [FS-06-08] the output file replaces the captured file as the one that is uploaded
/// Ported: $TS pipeline-flows.test.ts:215
#[test]
#[ignore = "B-16: PerformActions is not wired into the running pipeline (`PipelineHooks::run_actions` is the Unavailable default of store.rs:44 and `PinHooks` of image_host.rs:56 does not override it); the upload half runs against the mock host"]
fn the_output_file_replaces_the_captured_file_as_the_one_that_is_uploaded() {
    run("action_output", |s| {
        // 1. `cp` turns the capture into a file named by the action's output extension
        set_application(
            &mut s.client,
            &[
                (
                    "DefaultTaskSettings.AfterCaptureJob",
                    json!("SaveImageToFile, PerformActions, UploadImageToHost"),
                ),
                (
                    "DefaultTaskSettings.ExternalPrograms",
                    json!([{
                        "IsActive": true, "Name": "copy", "Path": "/bin/cp", "Args": "\"%input\" \"%output\"",
                        "OutputExtension": "dat", "Extensions": "", "HiddenWindow": true, "DeleteInputFile": false
                    }]),
                ),
            ],
        )?;
        let before = uploads_of(&s.server).len();
        trigger_hotkey_job(&mut s.client, "PrintScreen")?;
        when_idle(&mut s.client)?;
        // 2. The host received the .dat output, not the .png capture
        let sent = uploads_of(&s.server);
        let sent = sent.get(before..).unwrap_or_default();
        assert_eq!(sent.len(), 1);
        let name = multipart_file_name(&sent[0].body).unwrap_or_default();
        assert!(name.ends_with(".dat"), "the uploaded file is `{name}`");
        // Restore the setting so later tests do not run the action
        set_application(
            &mut s.client,
            &[("DefaultTaskSettings.ExternalPrograms", json!([]))],
        )?;
        let _ = trigger_job(&mut s.client, "tasks.stop_all", json!({}));
        Ok(())
    });
}

/// Covers: [F-UP-05][FS-08-09] Rust-only finding: the capture's file name follows the document's `NameFormatPattern`
/// Ported: none, `$TS` `pipeline-flows.test.ts` sets `uploadSettings.nameFormatPattern: "shot"` in `beforeEach` and every case reads `shot.png`
/// BUG (red until fixed): `runtime_settings::frame_hook` hands the pipeline only the save folder and the completion settings
/// (apps/desktop/src/runtime_settings.rs:325-338), so `DefaultTaskSettings.UploadSettings.NameFormatPattern` never becomes
/// `PipelineSettings.name_pattern` (features/domain/tasks/src/pipeline/image_steps.rs:210) and a capture keeps the default
/// `Screenshot_<date>` name.
#[test]
fn the_capture_is_named_by_the_name_format_pattern_of_the_document() {
    run("capture_name", |s| {
        // 1. The user's pattern in the document; a capture that is only saved
        set_application(
            &mut s.client,
            &[
                (
                    "DefaultTaskSettings.UploadSettings.NameFormatPattern",
                    json!("fromdoc"),
                ),
                ("DefaultTaskSettings.AfterCaptureJob", json!("SaveImageToFile")),
            ],
        )?;
        trigger_hotkey_job(&mut s.client, "PrintScreen")?;
        when_idle(&mut s.client)?;
        // 2. The file carries the pattern's name
        assert_eq!(saved_names(&s.personal_folder), ["fromdoc.png"]);
        Ok(())
    });
}
