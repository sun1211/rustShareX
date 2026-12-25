//! The `$TS` desktop composition tests that run headless: launch intents, shell jobs, the image-task step hosts, the
//! platform capability table and the hotkey toggle's notification settings (plan C-4, card R4-13d).
//! Ported from: `$TS apps/desktop/test/{intents,shell-jobs,pipeline-steps,desktop-capabilities}.test.ts` and
//! `packages/core/test/services/hotkey-workflow-services.test.ts`. Every case names its `$TS` case in a `Ports:` line.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{app_with, platform, shots, solid, start, start_on};
use serde_json::json;
use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_catalog::capabilities::{
    CapabilityTable, DesktopCapabilityInput, desktop_capabilities, major_version_of, settle_cursor_capability,
};
use sx_contracts::capabilities::{PlatformFeature, SupportLevel};
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_contracts::os::Os;
use sx_feature_jobs::SHELL_JOBS;
use sx_feature_notifications::NotificationsState;
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_tasks::pipeline::{HookError, PipelineHooks};
use sx_kernel::CommandError;
use sx_kernel::testing::TestKernel;
use sx_menu_model::{Capabilities, missing_feature};
use sx_raster::RgbaImage;

/// Commands that ran after a launch: id and result.
type Ran = Vec<(String, Result<serde_json::Value, CommandError>)>;

/// Runs `jobs.launch` with `args` as the command line would and returns the follow-ups it caused (`jobs.run` and
/// `workflows.trigger_by_description`), each as (command id, result).
fn launch(k: &mut TestKernel, args: &[&str]) -> (serde_json::Value, Ran) {
    let done = k
        .dispatch_as(Origin::Launch, "jobs.launch", json!({ "args": args, "cwd": "" }))
        .expect("jobs.launch runs");
    let mut ran: Vec<_> = done.follow_ups.into_iter().map(|f| (f.id, f.result)).collect();
    // The queued runs may start more work; what the settle pumped is part of the story too.
    for pumped in k.settle().expect("the launch settles") {
        ran.push((pumped.id, pumped.result.map(|d| d.output)));
    }
    (done.output, ran)
}

/// The job names of the `jobs.run` requests in `ran`, with a note when the job was planned for a later card.
fn job_runs(ran: &[(String, Result<serde_json::Value, CommandError>)]) -> Vec<String> {
    ran.iter()
        .filter(|(id, _)| id == "jobs.run")
        .map(|(_, result)| match result {
            // A job with no handler yet names its card in the failure detail: `job.<Name>@<card>`.
            Err(CommandError::Failed { detail, .. }) => detail.clone(),
            Err(other) => format!("{other:?}"),
            Ok(out) => out["handler"].as_str().unwrap_or("none").to_owned(),
        })
        .collect()
}

/// Covers: [FS-18-01]
/// Ports: R4-13 intents#1
#[test]
fn runs_a_job_command_with_the_default_settings_and_an_existing_file() {
    let (p, fakes) = platform();
    // The file exists on the fake disk, as `-FileUpload` requires.
    fakes.fs.seed(Path::new("/a.png"), b"png");
    let mut k = start_on(p);
    let (out, ran) = launch(&mut k, &["-FileUpload", "/a.png", "-RectangleRegion"]);
    // Both job commands start. FileUpload has its real handler (the tasks feature's file job, B-30) and the region
    // capture (R5-10) has its own.
    assert_eq!(out["started"], 2);
    assert_eq!(job_runs(&ran), ["tasks.job_file", "capture.region"]);
}

/// Covers: [FS-18-01][S-SHELL-11]
/// The `DragDropUpload` job (the Upload menu, a hotkey, `-DragDropUpload`) asks for the drop window; it is no file upload.
#[test]
fn the_drag_and_drop_upload_job_opens_the_drop_window() {
    let mut k = start();
    let (out, ran) = launch(&mut k, &["-DragDropUpload"]);
    assert_eq!(out["started"], 1);
    assert_eq!(job_runs(&ran), ["tasks.show_drop_window"]);
}

/// Covers: [FS-18-02]
/// Ports: R4-13 intents#2
#[test]
fn skips_a_job_whose_file_is_missing_and_logs_the_skip() {
    let mut k = start();
    let (out, ran) = launch(&mut k, &["-FileUpload", "/missing.png"]);
    // Nothing started and the skip is counted (the logs feature records the warning).
    assert_eq!(
        (out["started"].clone(), out["skipped"].clone()),
        (json!(0), json!(1))
    );
    assert!(job_runs(&ran).is_empty(), "{ran:?}");
}

/// Covers: [FS-18-02]
/// Ports: R4-13 intents#3
#[test]
fn runs_a_workflow_by_exact_description_with_its_own_settings_an_unknown_one_runs_nothing() {
    let mut k = start();
    // The default list first (the catalog starts with none), then workflow 1 gets a description of its own.
    k.dispatch_as(Origin::Ui, "workflows.reset_defaults", json!(null))
        .unwrap();
    k.settle().unwrap();
    let mut task = serde_json::to_value(sx_config::task::create_task_settings().unwrap()).unwrap();
    task["Job"] = json!("OCR");
    task["Description"] = json!("Region");
    k.dispatch_as(
        Origin::Ui,
        "workflows.set_task_settings",
        json!({ "index": 1, "taskSettings": task }),
    )
    .unwrap();
    k.settle().unwrap();
    let (out, ran) = launch(&mut k, &["-workflow", "Region", "-workflow", "Nope"]);
    assert_eq!(out["started"], 2);
    let by_description: Vec<bool> = ran
        .iter()
        .filter(|(id, _)| id == "workflows.trigger_by_description")
        .map(|(_, result)| result.is_ok())
        .collect();
    // The known description triggers its workflow; the unknown one fails.
    assert_eq!(by_description, [true, false]);
    // Only the known workflow reached `jobs.run`, with its own job.
    assert_eq!(
        ran.iter().filter(|(id, _)| id == "jobs.run").count(),
        1,
        "{ran:?}"
    );
}

/// Covers: [FS-18-03]
/// Ports: R4-13 intents#4
#[test]
fn logs_intents_that_later_cards_handle() {
    let (p, fakes) = platform();
    fakes.fs.seed(Path::new("/x.sxcu"), b"{}");
    let mut k = start_on(p);
    let (out, ran) = launch(&mut k, &["-CustomUploader", "/x.sxcu"]);
    // The import is left to its owner: reported as deferred and nothing runs here.
    assert_eq!(out["deferred"], json!(["import-custom-uploader"]));
    assert!(ran.is_empty(), "{ran:?}");
}

/// Covers: [FS-04-01]
/// Ports: R4-13 shell-jobs#2
#[test]
fn a_job_outside_the_shell_set_is_not_handled() {
    let mut k = start();
    let mut shell_handled = Vec::new();
    // Raising each job through `jobs.run` shows which handler would take it.
    for job in JobKind::ALL.into_iter().filter(|j| *j != JobKind::None) {
        let done = k.dispatch_as(Origin::Control, "jobs.run", json!({ "job": job.row().name }));
        // Only a dispatched run names a handler; an unhandled job fails with its marker.
        if let Ok(d) = done
            && d.output["handler"] == "jobs.shell"
        {
            shell_handled.push(job);
        }
    }
    // Exactly the shell set is handled by `jobs.shell`, and FileUpload is not.
    assert_eq!(shell_handled, SHELL_JOBS.to_vec());
    assert!(!shell_handled.contains(&JobKind::FileUpload));
}

/// Records which step hosts the pipeline asked.
#[derive(Default)]
struct Recorder(Mutex<Vec<&'static str>>);

impl Recorder {
    /// Notes one call.
    fn note(&self, what: &'static str) {
        self.0.lock().unwrap().push(what);
    }
}

impl PipelineHooks for Recorder {
    fn pin(&self, _image: &RgbaImage) -> Result<(), HookError> {
        self.note("pin");
        Ok(())
    }
    fn print(&self, _image: &RgbaImage) -> Result<(), HookError> {
        self.note("print");
        Ok(())
    }
    fn ocr(&self, _image: &RgbaImage, _file_path: Option<&str>) -> Result<(), HookError> {
        self.note("ocr");
        Ok(())
    }
    fn analyze(&self, _image: &RgbaImage, _file_path: Option<&str>) -> Result<(), HookError> {
        self.note("analyze");
        Ok(())
    }
    fn scan_qr(&self, _path: &str) -> Result<(), HookError> {
        self.note("scan_qr");
        Ok(())
    }
}

/// Covers: [DR-27]
/// Ports: R4-13 pipeline-steps#1
#[test]
fn create_pipeline_receives_pin_print_ocr_analyze_image_and_open_qr_code_so_those_steps_never_fall_back_to_not_available()
 {
    let (p, _fakes) = platform();
    let hooks = Arc::new(Recorder::default());
    let flags = F::PIN_TO_SCREEN
        | F::SEND_IMAGE_TO_PRINTER
        | F::DO_OCR
        | F::ANALYZE_IMAGE
        | F::SCAN_QR_CODE
        | F::SAVE_IMAGE_TO_FILE;
    let mut app = app_with(p, shots(flags), hooks.clone());
    app.capture(1, solid(8, 8));
    let mut seen = hooks.0.lock().unwrap().clone();
    seen.sort_unstable();
    // Each step reached its host: none of them reported "not available".
    assert_eq!(seen, ["analyze", "ocr", "pin", "print", "scan_qr"]);
}

/// The inputs of the three OS rows of the `$TS` test.
const MAC: DesktopCapabilityInput = DesktopCapabilityInput {
    os: Os::Macos,
    helper_available: true,
    wayland: false,
    clipboard_files: true,
    cursor_image: false,
    macos_major: None,
    arch: None,
};
const WINDOWS: DesktopCapabilityInput = DesktopCapabilityInput {
    os: Os::Windows,
    helper_available: false,
    clipboard_files: false,
    ..MAC
};
const LINUX: DesktopCapabilityInput = DesktopCapabilityInput {
    os: Os::Linux,
    helper_available: false,
    ..MAC
};

/// The table as the menus' capability set.
fn caps_of(table: &CapabilityTable) -> Capabilities {
    let pairs: Vec<(PlatformFeature, SupportLevel)> = table.iter().map(|(f, l)| (*f, *l)).collect();
    Capabilities::from_pairs(&pairs)
}

/// The jobs the job service would refuse with the table of `input`, in catalog order.
fn refused_jobs(input: DesktopCapabilityInput) -> Vec<&'static str> {
    let caps = caps_of(&desktop_capabilities(input));
    JobKind::ALL
        .into_iter()
        .filter(|job| missing_feature(*job, &caps).is_some())
        .map(|job| job.row().name)
        .collect()
}

/// Covers: [FS-04-01]
/// Ports: R4-13 desktop-capabilities#1
#[test]
fn macos_with_the_helper_refuses_no_job() {
    // Recording, scrolling, auto capture and the video tools were refused before the capabilities were declared.
    assert_eq!(refused_jobs(MAC), Vec::<&str>::new());
}

/// Covers: [FS-04-01]
/// Ports: R4-13 desktop-capabilities#2
#[test]
fn windows_without_the_helper_refuses_only_the_window_and_scrolling_jobs() {
    // Recording, auto capture and FFmpeg tools must stay available on every OS.
    let expected = [
        "ActiveWindow",
        "CustomWindow",
        "ScrollingCapture",
        "ScreenRecorderActiveWindow",
        "ScreenRecorderGIFActiveWindow",
        "BorderlessWindow",
        "ActiveWindowBorderless",
        "ActiveWindowTopMost",
        "InspectWindow",
    ];
    // The refused list follows catalog order, so sort the expectation the same way.
    let mut expected = expected.to_vec();
    expected.sort_by_key(|name| JobKind::ALL.iter().position(|j| j.row().name == *name));
    assert_eq!(refused_jobs(WINDOWS), expected);
}

/// Covers: [FS-04-01]
/// Ports: R4-13 desktop-capabilities#3
#[test]
fn linux_x11_refuses_the_same_jobs_as_windows() {
    assert_eq!(refused_jobs(LINUX), refused_jobs(WINDOWS));
}

/// Covers: [FS-04-01]
/// Ports: R4-13 desktop-capabilities#4
#[test]
fn wayland_additionally_refuses_the_jobs_that_need_the_region_overlay_or_global_hotkeys() {
    let wayland = refused_jobs(DesktopCapabilityInput {
        wayland: true,
        ..LINUX
    });
    assert!(
        wayland.contains(&"RectangleRegion") && wayland.contains(&"DisableHotkeys"),
        "{wayland:?}"
    );
    // Recording itself does not need the overlay.
    assert!(!wayland.contains(&"ScreenRecorder"), "{wayland:?}");
}

/// Covers: [FS-04-01]
/// Ports: R4-13 desktop-capabilities#5
#[test]
fn declares_every_recording_and_tool_feature_on_every_os() {
    use PlatformFeature as P;
    // Every OS offers these, whatever the helper or the session.
    for input in [MAC, WINDOWS, LINUX] {
        let table = desktop_capabilities(input);
        // Each of these rows must be full.
        for feature in [
            P::RecordVideo,
            P::RecordGif,
            P::RecordAudioOnly,
            P::RecordMicrophone,
            P::RecordCamera,
            P::CaptureAuto,
            P::Ffmpeg,
            P::UploadFtp,
            P::UploadSftp,
            P::UploadSmtp,
            P::PrintPrinterSelect,
        ] {
            assert_eq!(table[&feature], SupportLevel::Full, "{:?} {feature:?}", input.os);
        }
    }
}

/// Covers: [FS-04-01]
/// Ports: R4-13 desktop-capabilities#6
#[test]
fn system_audio_macos_needs_the_helper_linux_is_partial_windows_waits_for_wasapi() {
    let levels: Vec<SupportLevel> = [
        MAC,
        DesktopCapabilityInput {
            helper_available: false,
            ..MAC
        },
        LINUX,
        WINDOWS,
    ]
    .into_iter()
    .map(|input| desktop_capabilities(input)[&PlatformFeature::RecordSystemAudio])
    .collect();
    assert_eq!(
        levels,
        [
            SupportLevel::Full,
            SupportLevel::None,
            SupportLevel::Partial,
            SupportLevel::None
        ]
    );
}

/// Flow 11 §4: with its native backends Windows records system audio (WASAPI loopback) and scrolls windows.
/// Covers: [FS-04-01]
#[test]
fn windows_with_native_backends_records_system_audio_and_captures_scrolling() {
    let table = desktop_capabilities(DesktopCapabilityInput {
        helper_available: true,
        ..WINDOWS
    });
    // Both need the backends
    for feature in [
        PlatformFeature::RecordSystemAudio,
        PlatformFeature::CaptureScrolling,
    ] {
        assert_eq!(table[&feature], SupportLevel::Full, "{feature:?}");
    }
}

/// Covers: [MAC-16]
/// Ports: R4-13 desktop-capabilities#7
#[test]
fn system_audio_is_off_before_macos_13_and_on_from_13_the_version_text_gives_the_major_number() {
    // macOS 12 (Monterey), 13 (Ventura), 15 (Sequoia).
    let levels: Vec<SupportLevel> = [12, 13, 15]
        .into_iter()
        .map(|major| {
            desktop_capabilities(DesktopCapabilityInput {
                macos_major: Some(major),
                ..MAC
            })[&PlatformFeature::RecordSystemAudio]
        })
        .collect();
    assert_eq!(
        levels,
        [SupportLevel::None, SupportLevel::Full, SupportLevel::Full]
    );
    // "13.4.1" gives 13 and text without a leading number gives nothing.
    assert_eq!(
        [
            major_version_of("13.4.1"),
            major_version_of("12"),
            major_version_of("x")
        ],
        [Some(13), Some(12), None]
    );
}

/// Covers: [F-CAP-14]
/// Ports: R4-13 desktop-capabilities#8
#[test]
fn the_cursor_is_offered_only_when_the_helper_answered_the_cursor_command() {
    // The cursor image needs the helper's answer; the default and every helper-less OS stay "none".
    let levels: Vec<SupportLevel> = [
        DesktopCapabilityInput {
            cursor_image: true,
            ..MAC
        },
        MAC,
        WINDOWS,
    ]
    .into_iter()
    .map(|input| desktop_capabilities(input)[&PlatformFeature::CaptureCursor])
    .collect();
    assert_eq!(
        levels,
        [SupportLevel::Full, SupportLevel::None, SupportLevel::None]
    );
}

/// The macOS input of the cursor-probe cases (arm64, helper present).
fn probe_input(cursor_image: bool) -> DesktopCapabilityInput {
    DesktopCapabilityInput {
        cursor_image,
        arch: Some(Arch::Arm64),
        ..MAC
    }
}

/// Covers: [PS-11][DR-15]
/// Ports: R4-13 desktop-capabilities#9
#[test]
fn an_answer_of_yes_changes_nothing_and_announces_nothing() {
    // The table was built with the helper's expected answer; the helper confirms it.
    let mut table = desktop_capabilities(probe_input(true));
    let mut announced = 0;
    settle_cursor_capability(
        true,
        &mut table,
        |on| desktop_capabilities(probe_input(on)),
        |_| announced += 1,
    );
    assert_eq!(
        (table[&PlatformFeature::CaptureCursor], announced),
        (SupportLevel::Full, 0)
    );
}

/// Covers: [PS-11][DR-15]
/// Ports: R4-13 desktop-capabilities#10
#[test]
fn an_answer_of_no_turns_the_cursor_off_in_the_very_same_table_object_announces_it_once_and_leaves_every_other_row_as_it_was()
 {
    // An old helper binary does not know `cursor`.
    let mut table = desktop_capabilities(probe_input(true));
    let address = std::ptr::addr_of!(table) as usize;
    let mut others = table.clone();
    others.remove(&PlatformFeature::CaptureCursor);
    let mut announced: Vec<usize> = Vec::new();
    settle_cursor_capability(
        false,
        &mut table,
        |on| desktop_capabilities(probe_input(on)),
        |t| announced.push(std::ptr::from_ref(t) as usize),
    );
    // 1. The table the job service and the menus hold now says no cursor.
    assert_eq!(table[&PlatformFeature::CaptureCursor], SupportLevel::None);
    // 2. One announcement, carrying that same object.
    assert_eq!(announced, [address]);
    // 3. Nothing else moved.
    table.remove(&PlatformFeature::CaptureCursor);
    assert_eq!(table, others);
}

/// Covers: [FS-03-07]
/// Ports: R4-13 hotkey-workflow-services#13
#[test]
fn a_disable_hotkeys_workflows_own_notification_settings_travel_with_the_toggled_event() {
    let (p, fakes) = platform();
    let mut k = start_on(p);
    // 1. A tray toggle has no workflow settings: the defaults give the sound and the tip.
    k.dispatch_as(Origin::Ui, "hotkeys.toggle_disabled", json!(null))
        .unwrap();
    k.settle().unwrap();
    let state = k.view().get::<NotificationsState>().unwrap().clone();
    assert_eq!(fakes.sound.played().len(), 1);
    assert_eq!(state.current.unwrap().text, "Hotkeys disabled.");
    // 2. The workflow's own settings (sound off) travel with the event and win over the defaults.
    k.dispatch_as(
        Origin::Ui,
        "hotkeys.toggle_disabled",
        json!({ "settings": { "playSoundAfterAction": false, "showToastNotificationAfterTaskCompleted": false } }),
    )
    .unwrap();
    k.settle().unwrap();
    // No second sound and the earlier tip was not replaced by a new one.
    assert_eq!(fakes.sound.played().len(), 1);
    assert_eq!(k.view().get::<NotificationsState>().unwrap().shown, 1);
}

/// Replaces the dropped `ipc-symbols` cases (JS Symbol null-marker): command ids are the Rust IPC surface.
#[test]
fn every_command_id_is_unique_and_documented() {
    let mut k = start();
    let infos = k.dispatcher().registry().commands(None);
    let mut seen = std::collections::HashSet::new();
    // Each id appears once.
    for info in &infos {
        assert!(seen.insert(info.id), "duplicate command id {}", info.id);
    }
    // Documented: every command carries a `cmd.` translation key for its label.
    let missing: Vec<&str> = infos
        .iter()
        .filter(|c| !c.meta.label_key.starts_with("cmd."))
        .map(|c| c.id)
        .collect();
    assert!(
        missing.is_empty(),
        "commands without a `cmd.` label key: {missing:?}"
    );
}
