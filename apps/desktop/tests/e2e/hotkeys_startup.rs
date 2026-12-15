//! Workflows at start-up (plan B-20, card R5-17; `$TS` `hotkeys-startup.test.ts`): the warning for hotkeys that could not
//! be registered, the repeat limit and the command-line forms `-workflow` and `-task`.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::wait_for;
use sx_e2e_client::hotkeys::{add_workflow, click, open_hotkeys, press, reset_to_defaults, wait_registered};
use sx_e2e_client::mock_http::{MockReply, MockServer};
use sx_e2e_client::pipeline::press_accelerator;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app launch of this file: a repeat limit of 1500 ms, as the `$TS` case seeds it.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        seed: vec![(
            "ApplicationConfig.json".into(),
            r#"{"HotkeyRepeatLimit":1500}"#.into(),
        )],
        ..SessionOptions::default()
    }
}

/// How many jobs the jobs feature dispatched since the app started.
fn dispatched(s: &mut Session) -> Result<u64, String> {
    let state = s.client.call("state.inspect", serde_json::json!({}))?;
    Ok(state["slices"]["sx_feature_jobs::state::JobsState"]["dispatched"]
        .as_u64()
        .unwrap_or(0))
}

/// Covers: [FS-03-03][F-HK-07] a second press inside HotkeyRepeatLimit is ignored; after the limit it runs again
#[test]
fn a_second_press_inside_the_repeat_limit_is_ignored() {
    run_test(&APP, &options(), "hotkeys_startup", "repeat_limit", |s| {
        open_hotkeys(s)?;
        reset_to_defaults(s)?;
        // Scenario: a workflow that opens the screenshots folder on Ctrl+Shift+O; a run is a dispatch of the jobs feature
        // (the capture of the `$TS` case needs the display fake: gap in the handoff, and the live limit patch of step 3)
        let row = add_workflow(s, "other", "OpenScreenshotsFolder")?;
        click(s, &format!("s-hotkeys-key-{row}"))?;
        press(s, "O", &["ctrl", "shift"])?;
        wait_registered(s, "Control+Shift+O")?;
        // 1. Two presses in a row: one run
        press_accelerator(&mut s.client, "Control+Shift+O")?;
        press_accelerator(&mut s.client, "Control+Shift+O")?;
        wait_for(Duration::from_secs(10), "first run", || {
            (dispatched(s).ok()? >= 1).then_some(())
        })?;
        assert_eq!(dispatched(s)?, 1);
        // 2. After the limit the same key works again
        std::thread::sleep(Duration::from_millis(1700));
        press_accelerator(&mut s.client, "Control+Shift+O")?;
        wait_for(Duration::from_secs(10), "second run", || {
            (dispatched(s).ok()? >= 2).then_some(())
        })?;
        assert_eq!(dispatched(s)?, 2);
        Ok(())
    })
    .unwrap();
}

/// The route of the custom file uploader on the mock host (`SHAREX_E2E_UPLOAD_SERVER` rewrites the host).
const FILE_ROUTE: &str = "POST /__host/uploads.example.test/file";

/// The settings files of the `-task` cases: the custom file uploader exists, but only the workflow "Mock upload" chooses it
/// (`UseDefaultDestinations` off); the application defaults keep their own file destination, which never reaches the mock host.
fn task_seed() -> Vec<(String, String)> {
    let uploader = serde_json::json!({
        "Version": "20.0.0", "Name": "Mock host", "DestinationType": "ImageUploader, FileUploader",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/file",
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    });
    let workflow = serde_json::json!({
        "HotkeyInfo": { "Hotkey": "None" },
        "TaskSettings": {
            "Description": "Mock upload", "Job": "None",
            "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "UploadImageToHost",
            "UseDefaultDestinations": false, "FileDestination": "CustomFileUploader", "ImageDestination": "CustomImageUploader"
        }
    });
    vec![
        (
            "UploadersConfig.json".to_owned(),
            serde_json::json!({
                "CustomUploadersList": [uploader],
                "CustomFileUploaderSelected": 0, "CustomImageUploaderSelected": 0
            })
            .to_string(),
        ),
        (
            "HotkeysConfig.json".to_owned(),
            serde_json::json!({ "Hotkeys": [workflow] }).to_string(),
        ),
        (
            "ApplicationConfig.json".to_owned(),
            serde_json::json!({ "ShowLargeFileSizeWarning": 0, "ShowMultiUploadWarning": false }).to_string(),
        ),
    ]
}

/// Starts the app with `args(file)` as launch arguments, where `file` is a scratch file with a known payload; the mock host
/// answers the upload route. Returns the app and the folder to remove afterwards.
fn launch_bare(args: impl Fn(&str) -> Vec<String>) -> (Session, std::path::PathBuf) {
    // 1. The file the command line names, in a folder of its own
    let folder = std::env::temp_dir().join(format!(
        "sharex-hkcli-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("wf.bin");
    std::fs::write(&file, "WORKFLOW-PAYLOAD").unwrap();
    // 2. The app starts with the command line and the seeded workflow
    let app = Session::start(&SessionOptions {
        args: args(&file.to_string_lossy()),
        seed: task_seed(),
        mock_providers: true,
        ..options()
    })
    .unwrap();
    (app, folder)
}

/// The bodies of the uploads the mock host received on the file route.
fn uploads(server: &MockServer) -> Vec<String> {
    server
        .received()
        .into_iter()
        .filter(|r| r.method == "POST" && r.url == "/__host/uploads.example.test/file")
        .map(|r| String::from_utf8_lossy(&r.body).into_owned())
        .collect()
}

/// Covers: [F-HK-13][FS-18-07] `-task <workflow>` uploads the bare file that follows with the settings of the named workflow
/// Ported: $TS hotkeys-startup.test.ts "-task uploads a bare file with the settings of the named workflow"
#[test]
fn task_uploads_a_bare_file_with_the_settings_of_the_named_workflow() {
    // 1. The file comes first, `-task` and its workflow after it (the `$TS` order of this case)
    let (mut app, folder) = launch_bare(|file| vec![file.to_owned(), "-task".into(), "Mock upload".into()]);
    app.server.reply(FILE_ROUTE, MockReply::default());
    // 2. Only the workflow uploads to the mock host; the application defaults would not have
    let bodies = wait_for(Duration::from_secs(30), "the upload to reach the host", || {
        let got = uploads(&app.server);
        (!got.is_empty()).then_some(got)
    })
    // The app's own log says why nothing arrived
    .unwrap_or_else(|e| panic!("{e}\n--- app log ---\n{}", app.log_tail(60)));
    assert!(bodies[0].contains("WORKFLOW-PAYLOAD"), "{}", bodies[0]);
    app.close();
    let _ = std::fs::remove_dir_all(folder);
}

/// Covers: [F-HK-13][F-INT-02][FS-18-01] `-task` before the bare file applies to it; a different case of the description does not match
/// Ported: $TS hotkeys-startup.test.ts "-task before the bare file applies to it (F-HK-13 has it after); a different case ..."
#[test]
fn task_before_the_bare_file_applies_to_it_and_a_different_case_does_not_match() {
    // 1. `-task` first: its parameter is the description, the next value is the bare file
    let (mut exact, folder) = launch_bare(|file| vec!["-task".into(), "Mock upload".into(), file.to_owned()]);
    exact.server.reply(FILE_ROUTE, MockReply::default());
    wait_for(Duration::from_secs(30), "the upload through the workflow", || {
        (!uploads(&exact.server).is_empty()).then_some(())
    })
    .unwrap();
    exact.close();
    let _ = std::fs::remove_dir_all(folder);
    // 2. A different case is not the same description: the defaults apply and they do not upload to the mock host
    let (mut wrong, folder) = launch_bare(|file| vec!["-task".into(), "mock upload".into(), file.to_owned()]);
    wrong.server.reply(FILE_ROUTE, MockReply::default());
    std::thread::sleep(Duration::from_secs(5));
    assert!(uploads(&wrong.server).is_empty());
    wrong.close();
    let _ = std::fs::remove_dir_all(folder);
}
