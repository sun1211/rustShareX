//! The upload step and the after-upload steps (R7-05), through the real queue, planners and step registry; only the
//! destinations behind the `UploadPort` are scripted. Ported from: `$TS upload-service.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Rig, rig_with, settings, solid};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use sx_contracts::cancel::Cancel;
use sx_contracts::flags::{AfterCaptureTasks as F, AfterUploadTasks as U, FileExistAction};
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_feature_tasks::TaskState;
use sx_feature_tasks::pipeline::upload::{
    Attempt, UploadError, UploadPipeline, UploadPort, UploadRequest, UploadSettings, destination_id_for,
};
use sx_pipeline_plan::{DataType, DestinationChoices, UploaderFilterRule};
use sx_platform::fake::LaunchCall;

/// One scripted attempt: the request and the attempt number to the result.
type Script = Box<dyn Fn(&UploadRequest, usize) -> Result<Attempt, UploadError> + Send + Sync>;

/// What the scripted destinations did.
#[derive(Default)]
struct Log {
    uploads: Vec<UploadRequest>,
    shortened: Vec<String>,
    shared: Vec<String>,
    settings_opened: Vec<String>,
    qr: Vec<String>,
}

/// Destinations that answer from a script: attempt number to result.
struct Port {
    log: Mutex<Log>,
    script: Script,
    unconfigured: Vec<String>,
    shorten_ok: bool,
    /// Holds every upload until the task's stop token is set (a host that does not answer).
    holds: bool,
    /// Holds every shortener and sharing request until the task's stop token is set.
    links_hold: AtomicBool,
    /// Makes the shortener answer with a link and an error together (a warning beside a link).
    shorten_warns: AtomicBool,
}

impl Port {
    /// With `links_hold` set, waits for the stop token (or 10 s, so a bug fails the test instead of hanging it) and
    /// answers as a stop; otherwise returns at once.
    fn hold_link(&self, cancel: &dyn Cancel) -> Result<(), UploadError> {
        // Nothing holds the request
        if !self.links_hold.load(Ordering::SeqCst) {
            return Ok(());
        }
        let held = std::time::Instant::now();
        // Poll the stop token like the platform client does
        while !cancel.is_cancelled() && held.elapsed() < std::time::Duration::from_secs(10) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        Err(UploadError::Cancelled)
    }
}

impl UploadPort for Port {
    fn is_known(&self, id: &str) -> bool {
        // The filter test names a destination that does not exist.
        id != "file:Nope"
    }
    fn upload(&self, req: &UploadRequest, cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        let mut log = self.log.lock().unwrap();
        // A destination without complete settings cannot upload.
        if self.unconfigured.contains(&req.destination) {
            return Err(UploadError::NotConfigured);
        }
        let attempt = log.uploads.len();
        log.uploads.push(req.clone());
        drop(log);
        // A host that never answers: the upload ends only when the task is stopped (or after 10 s, so a bug fails
        // the test instead of hanging it)
        if self.holds {
            let held = std::time::Instant::now();
            // Poll the stop token like the platform client does
            while !cancel.is_cancelled() && held.elapsed() < std::time::Duration::from_secs(10) {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            // Out of the wait because the task stopped: the upload ends as a stop
            return Err(UploadError::Cancelled);
        }
        (self.script)(req, attempt)
    }
    fn shorten(&self, url: &str, _destination: &str, cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        self.log.lock().unwrap().shortened.push(url.to_owned());
        // A shortener that never answers ends only when the task is stopped
        self.hold_link(cancel)?;
        // A shortener that gives its link together with an error text
        if self.shorten_warns.load(Ordering::SeqCst) {
            return Ok(Attempt {
                url: Some("http://s.h/warn".to_owned()),
                errors: vec!["shortener warning".to_owned()],
                ..Attempt::default()
            });
        }
        // A failing shortener adds its errors and gives no URL.
        if !self.shorten_ok {
            return Ok(Attempt {
                errors: vec!["shortener down".to_owned()],
                ..Attempt::default()
            });
        }
        Ok(Attempt {
            url: Some("http://s.h/1".to_owned()),
            ..Attempt::default()
        })
    }
    fn share(&self, url: &str, _destination: &str, cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        self.log.lock().unwrap().shared.push(url.to_owned());
        // A sharing service that never answers ends only when the task is stopped
        self.hold_link(cancel)?;
        Ok(Attempt::default())
    }
    fn offered(&self, _data_type: &str) -> Vec<String> {
        vec!["image:Imgur".to_owned(), "file:Dropbox".to_owned()]
    }
    fn open_settings(&self, id: &str) {
        self.log.lock().unwrap().settings_opened.push(id.to_owned());
    }
    fn show_qr(&self, text: &str) {
        self.log.lock().unwrap().qr.push(text.to_owned());
    }
    fn download(&self, url: &str) -> Result<(String, Vec<u8>), String> {
        // A URL on a dead host cannot be fetched
        if url.contains("dead.example") {
            return Err("unreachable".to_owned());
        }
        Ok(("pic.png".to_owned(), b"png-bytes".to_vec()))
    }
}

/// An attempt that worked.
fn good(url: &str) -> Result<Attempt, UploadError> {
    Ok(Attempt {
        url: Some(url.to_owned()),
        ..Attempt::default()
    })
}

/// An attempt that failed with this text.
fn bad(text: &str) -> Result<Attempt, UploadError> {
    Ok(Attempt {
        errors: vec![text.to_owned()],
        ..Attempt::default()
    })
}

/// The destinations of the plan's table.
fn base() -> UploadSettings {
    UploadSettings {
        destinations: DestinationChoices {
            image_destination: "Imgur".to_owned(),
            text_destination: "Pastebin".to_owned(),
            image_file_destination: "Dropbox".to_owned(),
            text_file_destination: "Dropbox".to_owned(),
            file_destination: "Dropbox".to_owned(),
        },
        retry_pause_ms: Some(0),
        ..UploadSettings::default()
    }
}

/// A rig with the upload step registered on a scripted port.
fn up_rig(
    flags: F,
    cfg: UploadSettings,
    unconfigured: &[&str],
    shorten_ok: bool,
    script: impl Fn(&UploadRequest, usize) -> Result<Attempt, UploadError> + Send + Sync + 'static,
    // The scripted destinations the step uploads to.
) -> (Rig, Arc<Port>, Arc<UploadPipeline>) {
    rig_on_port(flags, cfg, unconfigured, shorten_ok, false, script)
}

/// [`up_rig`] with the port's `holds` switch: `true` makes every upload wait for the stop token.
fn rig_on_port(
    flags: F,
    cfg: UploadSettings,
    unconfigured: &[&str],
    shorten_ok: bool,
    holds: bool,
    script: impl Fn(&UploadRequest, usize) -> Result<Attempt, UploadError> + Send + Sync + 'static,
) -> (Rig, Arc<Port>, Arc<UploadPipeline>) {
    let port = Arc::new(Port {
        log: Mutex::new(Log::default()),
        script: Box::new(script),
        unconfigured: unconfigured.iter().map(|s| (*s).to_owned()).collect(),
        shorten_ok,
        holds,
        links_hold: AtomicBool::new(false),
        shorten_warns: AtomicBool::new(false),
    });
    // The handle comes out of the registration closure, which runs before the kernel starts.
    let handle = Arc::new(Mutex::new(None));
    let (p2, h2) = (Arc::clone(&port), Arc::clone(&handle));
    let r = rig_with(settings(flags), move |tasks| {
        let up = tasks.register_upload(p2).unwrap();
        up.configure(cfg);
        *h2.lock().unwrap() = Some(up);
    });
    let up = handle.lock().unwrap().take().unwrap();
    (r, port, up)
}

/// Starts a task that only uploads, with this payload and file.
fn start(r: &mut Rig, id: u64, file: Option<&str>, payload: Value) {
    r.k.dispatch_as(
        Origin::Control,
        "tasks.add",
        json!({
            "id": id, "job": payload["job"], "dataType": payload["dataType"], "fileName": "a.png",
            "plan": { "fixed": [{ "kind": "upload" }] },
            "filePath": file, "payload": payload,
        }),
    )
    .unwrap();
    r.pump();
}

/// Puts a file in the fake file system.
fn seed(r: &Rig, path: &str, bytes: &[u8]) {
    r.fs.seed(Path::new(path), bytes);
}

/// Covers: [F-UP-05] [F-UP-23] [F-DST-008] [F-DST-020] [FS-08-06]
#[test]
fn a_filter_wins_then_image_and_text_destinations_then_the_file_destination_also_for_file_uploader() {
    let known = |id: &str| id != "file:Nope";
    let b = base();
    // 1. The plain table.
    assert_eq!(
        destination_id_for(&b, DataType::Image, "a.png", &known),
        "image:Imgur"
    );
    assert_eq!(
        destination_id_for(&b, DataType::Text, "a.txt", &known),
        "text:Pastebin"
    );
    assert_eq!(
        destination_id_for(&b, DataType::File, "a.zip", &known),
        "file:Dropbox"
    );
    // 2. "File uploader" redirects an image or a text to the file destination (F-DST-008, F-DST-020).
    let mut s = base();
    s.destinations.image_destination = "FileUploader".to_owned();
    s.destinations.image_file_destination = "Box".to_owned();
    assert_eq!(
        destination_id_for(&s, DataType::Image, "a.png", &known),
        "file:Box"
    );
    let mut s = base();
    s.destinations.text_destination = "FileUploader".to_owned();
    s.destinations.text_file_destination = "Box".to_owned();
    assert_eq!(
        destination_id_for(&s, DataType::Text, "a.txt", &known),
        "file:Box"
    );
    // 3. A filter wins by extension (any case); a filter naming no destination is skipped.
    let mut s = base();
    s.filters = vec![
        UploaderFilterRule {
            extensions: vec!["mkv".to_owned()],
            service: "Dropbox".to_owned(),
        },
        UploaderFilterRule {
            extensions: vec!["png".to_owned()],
            service: "Nope".to_owned(),
        },
    ];
    assert_eq!(
        destination_id_for(&s, DataType::File, "clip.MKV", &known),
        "file:Dropbox"
    );
    assert_eq!(
        destination_id_for(&s, DataType::Image, "a.png", &known),
        "image:Imgur"
    );
}

/// Covers: [F-UP-06] [F-UP-08] [F-UP-09] [F-UP-28] [FS-08-06]
#[test]
// Replacing reserved characters is on; the destination answers with all three links.
fn the_upload_gets_a_cleaned_name_and_the_task_records_url_thumbnail_deletion_and_destination() {
    let mut cfg = base();
    cfg.replace_problematic = true;
    let (mut r, port, _up) = up_rig(F::empty(), cfg, &[], true, |_, _| {
        Ok(Attempt {
            url: Some("http://h/1".to_owned()),
            thumbnail_url: Some("http://h/t".to_owned()),
            deletion_url: Some("http://h/d".to_owned()),
            ..Attempt::default()
        })
    });
    // The name carries a right-to-left override and reserved characters.
    seed(&r, "/in/a\u{202e}b c?.png", b"DATA");
    start(
        &mut r,
        2,
        Some("/in/a\u{202e}b c?.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    // The first (only) request the destination got.
    let up = port.log.lock().unwrap().uploads[0].clone();
    // Bidi controls are gone and the reserved characters became underscores.
    assert_eq!(
        (up.file_name.as_str(), up.data.as_slice(), up.destination.as_str()),
        ("ab_c_.png", &b"DATA"[..], "image:Imgur")
    );
    let t = r.task(2);
    assert_eq!(t.state, TaskState::Completed);
    assert_eq!(t.result.url.as_deref(), Some("http://h/1"));
    assert_eq!(t.result.thumbnail_url.as_deref(), Some("http://h/t"));
    assert_eq!(t.result.deletion_url.as_deref(), Some("http://h/d"));
    assert_eq!(t.result.host.as_deref(), Some("image:Imgur"));
}

/// Covers: [S-PIPE-03] [F-TASK-27] the finished task says its after-upload window closes by itself only when the task's
/// `AutoCloseAfterUploadForm` is on and the window opens at all.
/// Ported: `$TS` `upload-windows-service.test.ts` "autoClose follows the task's AutoCloseAfterUploadForm".
#[test]
fn the_result_asks_for_the_window_to_close_by_itself_only_with_the_setting_and_a_window() {
    // One row per (window flag, AutoCloseAfterUploadForm) with what the finished task records as (window, closes by itself)
    for (window, auto_close, expected) in [
        (true, true, (true, true)),
        (true, false, (true, false)),
        (false, true, (false, false)),
    ] {
        let mut cfg = base();
        cfg.auto_close_after_upload_form = auto_close;
        // The after-upload flag that opens the window, or none
        cfg.after_upload = if window {
            U::SHOW_AFTER_UPLOAD_WINDOW.bits()
        } else {
            0
        };
        let (mut r, _port, _up) = up_rig(F::empty(), cfg, &[], true, |_, _| {
            Ok(Attempt {
                url: Some("http://h/1".to_owned()),
                ..Attempt::default()
            })
        });
        seed(&r, "/in/a.png", b"DATA");
        start(
            &mut r,
            2,
            Some("/in/a.png"),
            json!({ "job": "FileUpload", "dataType": "image" }),
        );
        let t = r.task(2);
        assert_eq!(
            t.state,
            TaskState::Completed,
            "window={window} auto_close={auto_close}"
        );
        assert_eq!(
            (t.result.show_window, t.result.auto_close_window),
            expected,
            "window={window} auto_close={auto_close}"
        );
    }
}

/// Covers: [F-UP-06] [FS-08-06]
#[test]
fn an_unconfigured_destination_gives_the_error_and_opens_the_destination_settings() {
    let mut cfg = base();
    cfg.destinations.file_destination = "Box".to_owned();
    let (mut r, port, _up) = up_rig(F::empty(), cfg, &["file:Box"], true, |_, _| good("http://h/1"));
    seed(&r, "/in/a.zip", b"Z");
    start(
        &mut r,
        1,
        Some("/in/a.zip"),
        json!({ "job": "FileUpload", "dataType": "file" }),
    );
    let t = r.task(1);
    // The original's text, and the settings window is asked for at that destination.
    assert!(matches!(t.state, TaskState::Failed(_)));
    assert_eq!(
        t.errors,
        vec![
            "Box configuration is invalid or missing. Please check Destination settings window to configure it."
        ]
    );
    assert_eq!(port.log.lock().unwrap().settings_opened, vec!["file:Box"]);
}

/// Covers: [F-UP-25] [FS-10-04]
#[test]
// Both overrides on, with their indexes.
fn a_workflows_custom_uploader_and_ftp_overrides_reach_the_destination_only_when_switched_on() {
    let mut cfg = base();
    cfg.override_custom_uploader = true;
    cfg.custom_uploader_index = 2;
    cfg.override_ftp = true;
    cfg.ftp_index = 3;
    let (mut r, port, up) = up_rig(F::empty(), cfg.clone(), &[], true, |_, _| good("http://h/1"));
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    // The request of the first task.
    let first = port.log.lock().unwrap().uploads[0].clone();
    assert_eq!((first.custom_uploader_index, first.ftp_index), (Some(2), Some(3)));
    // Switched off, the indexes do not ride along.
    cfg.override_custom_uploader = false;
    cfg.override_ftp = false;
    up.configure(cfg);
    start(
        &mut r,
        2,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    let second = port.log.lock().unwrap().uploads[1].clone();
    assert_eq!((second.custom_uploader_index, second.ftp_index), (None, None));
}

/// Covers: [F-UP-25] [F-UP-35] [F-UP-36] [F-DST-008] FR-21 (ADR 0023): a task whose run brought its own upload members uploads
/// to its own destination, with its own FTP account, rewrites the link by its own pattern and runs its own after-upload tasks,
/// while the task before it (no workflow of its own) follows the step's settings
#[test]
fn a_workflows_own_destination_account_rewrite_and_after_upload_tasks_apply_to_its_task_only() {
    let (mut r, port, _up) = up_rig(F::empty(), base(), &[], true, |_, _| good("http://host/a.png"));
    seed(&r, "/in/a.png", b"x");
    // Task 1 has no workflow of its own: the step's settings (Imgur, no after-upload task) decide
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    assert_eq!(r.clip_text(), None, "no after-upload task, no copy");
    // Task 2 brings its own settings: another destination and account, a link rewrite and the copy task
    r.pipe.put_task_settings(
        TaskId(2),
        &json!({
            "ImageDestination": "Gyazo",
            "OverrideFTP": true, "FTPIndex": 3,
            "UploadSettings": { "URLRegexReplace": true, "URLRegexReplacePattern": "host", "URLRegexReplaceReplacement": "cdn" },
            "AfterUploadJob": "CopyURLToClipboard",
        }),
    );
    start(
        &mut r,
        2,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    let uploads = port.log.lock().unwrap().uploads.clone();
    // The destination and the account of each request
    assert_eq!(
        uploads
            .iter()
            .map(|u| (u.destination.as_str(), u.ftp_index))
            .collect::<Vec<_>>(),
        [("image:Imgur", None), ("image:Gyazo", Some(3))]
    );
    // The link is rewritten by the workflow's pattern and copied by its after-upload task
    assert_eq!(r.task(2).result.url.as_deref(), Some("http://cdn/a.png"));
    assert_eq!(r.clip_text().as_deref(), Some("http://cdn/a.png"));
    // The first task's link was not rewritten
    assert_eq!(r.task(1).result.url.as_deref(), Some("http://host/a.png"));
}

/// Covers: [F-UP-29] [FS-08-06]
#[test]
fn failed_uploads_retry_max_upload_fail_retry_times_and_success_ends_the_loop() {
    // Two failures then success with MaxUploadFailRetry 2: three attempts, no error left.
    let mut cfg = base();
    cfg.max_upload_fail_retry = 2;
    let (mut r, port, _up) = up_rig(F::empty(), cfg, &[], true, |_, n| {
        // Fail twice, then work.
        if n < 2 {
            bad("try again")
        } else {
            good("http://h/ok")
        }
    });
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    let t = r.task(1);
    assert_eq!(
        (port.log.lock().unwrap().uploads.len(), t.result.url.as_deref()),
        (3, Some("http://h/ok"))
    );
    assert!(t.errors.is_empty());
    // A permanent failure with MaxUploadFailRetry 1: two attempts, the last result's error stays.
    let mut cfg = base();
    cfg.max_upload_fail_retry = 1;
    let (mut r, port, _up) = up_rig(F::empty(), cfg, &[], true, |_, _| bad("nope"));
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    let t = r.task(1);
    assert_eq!(port.log.lock().unwrap().uploads.len(), 2);
    assert_eq!(t.errors, vec!["nope"]);
    assert!(matches!(t.state, TaskState::Failed(_)));
    // A negative setting counts as no retry.
    let mut cfg = base();
    cfg.max_upload_fail_retry = -5;
    let (mut r, port, _up) = up_rig(F::empty(), cfg, &[], true, |_, _| bad("nope"));
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    assert_eq!(port.log.lock().unwrap().uploads.len(), 1);
}

/// Covers: [F-UP-39] [FS-08-12]
#[test]
fn policy_or_setting_disable_upload_stops_with_the_message_and_expects_no_url() {
    // The policy wins over the user's setting so the message names the real cause.
    let mut cfg = base();
    cfg.policy_disable_upload = true;
    cfg.disable_upload = true;
    let (mut r, port, _up) = up_rig(F::empty(), cfg, &[], true, |_, _| good("http://h/1"));
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    let t = r.task(1);
    assert_eq!(t.state, TaskState::Stopped);
    assert_eq!(t.status_text, "Upload is disabled by your administrator.");
    assert!(!t.url_expected);
    assert_eq!(port.log.lock().unwrap().uploads.len(), 0);
    // Only the setting.
    let mut cfg = base();
    cfg.disable_upload = true;
    let (mut r, port, _up) = up_rig(F::empty(), cfg, &[], true, |_, _| good("http://h/1"));
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    assert_eq!(
        r.task(1).status_text,
        "Upload is disabled in the application settings."
    );
    assert_eq!(port.log.lock().unwrap().uploads.len(), 0);
}

/// Covers: [FS-08-05]
#[test]
fn a_large_file_asks_first_cancel_stops_and_the_limit_counts_mb_or_mib() {
    let big = vec![7u8; 1_500_000];
    let mut cfg = base();
    cfg.show_large_file_size_warning = 1.0;
    // Cancel stops the task before any upload.
    let (mut r, port, _up) = up_rig(F::empty(), cfg.clone(), &[], true, |_, _| good("http://h/1"));
    seed(&r, "/in/big.png", &big);
    start(
        &mut r,
        1,
        Some("/in/big.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    assert!(matches!(r.task(1).state, TaskState::AwaitingUser(_)));
    r.answer(1, json!("cancel"));
    assert_eq!(r.task(1).state, TaskState::Stopped);
    assert_eq!(port.log.lock().unwrap().uploads.len(), 0);
    // Accept proceeds; the dialog's "don't show again" switches the warning off through the handle.
    let (mut r, port, up) = up_rig(F::empty(), cfg.clone(), &[], true, |_, _| good("http://h/1"));
    seed(&r, "/in/big.png", &big);
    start(
        &mut r,
        1,
        Some("/in/big.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    r.answer(1, json!("accept"));
    up.disable_large_file_warning();
    assert_eq!(r.task(1).result.url.as_deref(), Some("http://h/1"));
    assert_eq!(
        up.settings().show_large_file_size_warning.to_bits(),
        0f64.to_bits()
    );
    assert_eq!(port.log.lock().unwrap().uploads.len(), 1);
    // With MiB, 1,500,000 bytes is below a 2 MiB limit: no question.
    let mut cfg = base();
    cfg.show_large_file_size_warning = 2.0;
    cfg.binary_units = true;
    let (mut r, _port, _up) = up_rig(F::empty(), cfg, &[], true, |_, _| good("http://h/1"));
    seed(&r, "/in/big.png", &big);
    start(
        &mut r,
        1,
        Some("/in/big.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    assert_eq!(r.task(1).state, TaskState::Completed);
}

/// Covers: [FS-08-05] [F-UP-21]
#[test]
fn the_before_upload_window_picks_another_destination_or_cancels_without_a_url() {
    let mut cfg = base();
    cfg.show_before_upload_window = true;
    let (mut r, port, _up) = up_rig(F::empty(), cfg.clone(), &[], true, |_, _| good("http://h/1"));
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    // The window offers what the port can serve; the choice is the destination.
    assert!(matches!(r.task(1).state, TaskState::AwaitingUser(_)));
    r.answer(1, json!({ "choice": "file:Dropbox" }));
    assert_eq!(port.log.lock().unwrap().uploads[0].destination, "file:Dropbox");
    // Cancel: nothing is uploaded and no URL is expected.
    let (mut r, port, _up) = up_rig(F::empty(), cfg, &[], true, |_, _| good("http://h/1"));
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    r.answer(1, json!("cancel"));
    let t = r.task(1);
    assert_eq!(port.log.lock().unwrap().uploads.len(), 0);
    assert!(!t.url_expected);
    assert_eq!(t.state, TaskState::Stopped);
}

/// Covers: [F-UP-37] [F-UP-32] [F-UP-33] [F-UP-34] [F-UP-35] [F-UP-36]
#[test]
fn after_upload_steps_run_regex_https_shorten_share_copy_open_qr_in_order() {
    let mut cfg = base();
    cfg.after_upload =
        (U::USE_URL_SHORTENER | U::SHARE_URL | U::COPY_URL_TO_CLIPBOARD | U::OPEN_URL | U::SHOW_QR_CODE)
            .bits();
    cfg.url_regex_replace = true;
    cfg.url_regex_replace_pattern = "host".to_owned();
    cfg.url_regex_replace_replacement = "cdn".to_owned();
    cfg.result_force_https = true;
    let (mut r, port, _up) = up_rig(F::empty(), cfg, &[], true, |_, _| good("http://host/a.png"));
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    let t = r.task(1);
    // The regex and https rewrites come before the shortener, which sees the final URL.
    assert_eq!(port.log.lock().unwrap().shortened, vec!["https://cdn/a.png"]);
    assert_eq!(t.result.url.as_deref(), Some("https://cdn/a.png"));
    assert_eq!(t.result.shortened_url.as_deref(), Some("http://s.h/1"));
    // Sharing, copying, opening and the QR code use the shortened link.
    assert_eq!(port.log.lock().unwrap().shared, vec!["http://s.h/1"]);
    assert_eq!(r.clip_text().as_deref(), Some("http://s.h/1"));
    assert_eq!(port.log.lock().unwrap().qr, vec!["http://s.h/1"]);
    assert_eq!(
        r.launcher.calls(),
        vec![LaunchCall::Url("http://s.h/1".to_owned())]
    );
}

/// Covers: [F-UP-37]
#[test]
fn auto_shorten_applies_only_to_urls_longer_than_the_limit_and_a_failing_shortener_keeps_the_url() {
    let mut cfg = base();
    cfg.auto_shorten_url_length = 10;
    let (mut r, port, _up) = up_rig(F::empty(), cfg.clone(), &[], true, |_, n| {
        // The first upload gives a short URL, the later ones a long one.
        good(if n == 0 {
            "http://h/1"
        } else {
            "http://host.example/a-long-one.png"
        })
    });
    seed(&r, "/in/a.png", b"x");
    // 10 characters exactly: no shortening.
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    assert!(port.log.lock().unwrap().shortened.is_empty());
    // Longer: shortened.
    start(
        &mut r,
        2,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    assert_eq!(port.log.lock().unwrap().shortened.len(), 1);
    // A failing shortener adds its error but the upload's URL stays.
    let (mut r, _port, _up) = up_rig(F::empty(), cfg, &[], false, |_, _| {
        good("http://host.example/a-long-one.png")
    });
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    let t = r.task(1);
    assert_eq!(
        t.result.url.as_deref(),
        Some("http://host.example/a-long-one.png")
    );
    assert!(t.errors.contains(&"shortener down".to_owned()));
}

/// Covers: [F-UP-16] [F-UP-20] [FS-08-07]
#[test]
fn shorten_and_share_tasks_use_the_given_url_and_a_share_task_expects_no_url() {
    let (mut r, port, _up) = up_rig(F::empty(), base(), &[], true, |_, _| good("http://never"));
    // A shorten task stores the shortened URL without uploading.
    start(
        &mut r,
        1,
        None,
        json!({ "job": "ShortenUrl", "dataType": "text", "url": "http://long.example/x" }),
    );
    let t = r.task(1);
    assert_eq!(t.result.shortened_url.as_deref(), Some("http://s.h/1"));
    assert_eq!(port.log.lock().unwrap().uploads.len(), 0);
    // A share task shares the URL and expects no URL back.
    start(
        &mut r,
        2,
        None,
        json!({ "job": "ShareUrl", "dataType": "text", "url": "http://long.example/x" }),
    );
    let t = r.task(2);
    assert_eq!(port.log.lock().unwrap().shared, vec!["http://long.example/x"]);
    assert!(!t.url_expected);
    // An empty URL shares nothing.
    start(
        &mut r,
        3,
        None,
        json!({ "job": "ShareUrl", "dataType": "text", "url": "" }),
    );
    assert_eq!(port.log.lock().unwrap().shared.len(), 1);
}

/// Covers: [F-TASK-06] [FS-07-03]
#[test]
fn upload_then_delete_removes_the_saved_file_only_after_the_upload_succeeded() {
    let flags = F::SAVE_IMAGE_TO_FILE | F::UPLOAD_IMAGE_TO_HOST | F::DELETE_FILE;
    // Success: the saved copy goes, the URL stays on the task.
    let (mut r, port, _up) = up_rig(flags, base(), &[], true, |_, _| good("http://h/1"));
    r.capture(1, solid(4, 4));
    let t = r.task(1);
    let path = t.file_path.clone().unwrap();
    assert_eq!(t.result.url.as_deref(), Some("http://h/1"));
    assert!(!r.exists(&path));
    assert_eq!(port.log.lock().unwrap().uploads.len(), 1);
    // Failure: the only copy stays (invariant I17).
    let (mut r, _port, _up) = up_rig(flags, base(), &[], true, |_, _| bad("down"));
    r.capture(1, solid(4, 4));
    let path = r.task(1).file_path.unwrap();
    assert!(r.exists(&path));
}

/// Runs a job command and lets the queue settle.
fn job(r: &mut Rig, command: &str, params: Value) {
    r.k.dispatch_as(Origin::Control, command, params).unwrap();
    r.pump();
}

/// Covers: [F-UP-02]
#[test]
fn a_folder_upload_sends_every_file_below_it_on_its_own_and_an_empty_folder_is_refused() {
    let (mut r, port, _up) = up_rig(F::empty(), base(), &[], true, |_, _| good("http://h/1"));
    seed(&r, "/f/a.txt", b"a");
    seed(&r, "/f/sub/b.txt", b"b");
    job(&mut r, "tasks.job_folder", json!({ "file": "/f" }));
    // One request per file, nothing zipped.
    let mut names: Vec<String> = port
        .log
        .lock()
        .unwrap()
        .uploads
        .iter()
        .map(|u| u.file_name.clone())
        .collect();
    names.sort();
    assert_eq!(names, vec!["a.txt", "b.txt"]);
    // A folder without files is an error and uploads nothing more.
    let result =
        r.k.dispatch_as(Origin::Control, "tasks.job_folder", json!({ "file": "/none" }));
    assert!(result.is_err());
    assert_eq!(port.log.lock().unwrap().uploads.len(), 2);
}

/// Covers: [F-UP-02]
#[test]
fn the_file_text_and_shorten_jobs_upload_what_they_are_given_and_refuse_bad_input() {
    let (mut r, port, _up) = up_rig(F::empty(), base(), &[], true, |_, _| good("http://h/1"));
    seed(&r, "/in/a.png", b"x");
    job(&mut r, "tasks.job_file", json!({ "file": "/in/a.png" }));
    assert_eq!(port.log.lock().unwrap().uploads[0].file_name, "a.png");
    // The text job uploads the given text as text.
    job(&mut r, "tasks.job_text", json!({ "file": "hello" }));
    assert_eq!(port.log.lock().unwrap().uploads[1].data_type, "text");
    // The shorten job shortens a URL and refuses anything else.
    job(
        &mut r,
        "tasks.job_shorten",
        json!({ "file": "http://long.example/x" }),
    );
    assert_eq!(port.log.lock().unwrap().shortened, vec!["http://long.example/x"]);
    assert!(
        r.k.dispatch_as(
            Origin::Control,
            "tasks.job_shorten",
            json!({ "file": "not a url" })
        )
        .is_err()
    );
    // A file job without a file is refused.
    assert!(
        r.k.dispatch_as(Origin::Control, "tasks.job_file", json!({}))
            .is_err()
    );
}

/// Covers: [F-UP-04]
#[test]
fn configure_upload_changes_the_live_settings_and_a_disabled_upload_sends_nothing() {
    let (mut r, port, _up) = up_rig(F::empty(), base(), &[], true, |_, _| good("http://h/1"));
    seed(&r, "/in/a.png", b"x");
    // The patch reaches the step: uploads are off now.
    job(&mut r, "tasks.configure_upload", json!({ "disableUpload": true }));
    job(&mut r, "tasks.job_file", json!({ "file": "/in/a.png" }));
    assert!(port.log.lock().unwrap().uploads.is_empty());
    // Switching it back on uploads again; absent members stay as they were.
    job(
        &mut r,
        "tasks.configure_upload",
        json!({ "disableUpload": false }),
    );
    job(&mut r, "tasks.job_file", json!({ "file": "/in/a.png" }));
    assert_eq!(port.log.lock().unwrap().uploads.len(), 1);
}

/// Covers: [F-UP-13] [F-UP-15] [F-UP-17]
#[test]
fn the_clipboard_job_uploads_text_files_and_urls_and_the_viewer_variant_asks_first() {
    use sx_platform::clipboard::Clipboard;
    let (mut r, port, _up) = up_rig(F::empty(), base(), &[], true, |_, _| good("http://h/1"));
    // Empty clipboard: nothing to upload, an error.
    assert!(
        r.k.dispatch_as(Origin::Control, "tasks.job_clipboard", json!({}))
            .is_err()
    );
    // Plain text uploads as text.
    r.clipboard.write_text("hello clip").unwrap();
    job(&mut r, "tasks.job_clipboard", json!({}));
    assert_eq!(port.log.lock().unwrap().uploads[0].data_type, "text");
    // A URL on the clipboard with no task settings uploads as text: all four ClipboardUpload* switches default off
    // ($TS upload-tasks-service.ts `processText`, original `UploadManager.ProcessTextUpload`).
    r.clipboard.write_text("http://long.example/x").unwrap();
    job(&mut r, "tasks.job_clipboard", json!({}));
    assert_eq!(port.log.lock().unwrap().uploads[1].data_type, "text");
    assert!(port.log.lock().unwrap().shortened.is_empty());
    // With `UploadSettings.ClipboardUploadShortenURL` on, the same URL is shortened instead (the text upload cleared
    // the clipboard, so the URL goes back first).
    r.clipboard.write_text("http://long.example/x").unwrap();
    job(
        &mut r,
        "tasks.job_clipboard",
        json!({ "taskSettings": { "UploadSettings": { "ClipboardUploadShortenURL": true } } }),
    );
    assert_eq!(port.log.lock().unwrap().shortened, vec!["http://long.example/x"]);
    // Files upload one by one.
    seed(&r, "/in/a.png", b"x");
    r.clipboard
        .write_files(&[Path::new("/in/a.png").to_path_buf()])
        .unwrap();
    job(&mut r, "tasks.job_clipboard", json!({}));
    assert_eq!(port.log.lock().unwrap().uploads[2].file_name, "a.png");
    // The viewer variant uploads nothing until the window is answered.
    r.clipboard.write_text("later").unwrap();
    job(&mut r, "tasks.job_clipboard_viewer", json!({}));
    assert_eq!(port.log.lock().unwrap().uploads.len(), 3);
    assert!(matches!(
        r.state().ui.prompt,
        Some(sx_feature_tasks::state::Prompt::Clipboard(
            sx_feature_tasks::state::ClipboardSnapshot::Text(_)
        ))
    ));
    job(&mut r, "tasks.prompt_answer", json!({ "cancel": true }));
    assert!(r.state().ui.prompt.is_none());
    assert_eq!(port.log.lock().unwrap().uploads.len(), 3);
    // Confirming uploads it.
    job(&mut r, "tasks.job_clipboard_viewer", json!({}));
    job(&mut r, "tasks.prompt_answer", json!({}));
    assert_eq!(port.log.lock().unwrap().uploads.len(), 4);
}

/// Covers: [F-UP-13] [F-UP-17]
#[test]
// Ported: $TS upload-tasks-service.ts `showClipboardViewer(taskSettings, …)` runs `clipboardUpload(taskSettings)` with the
// settings of the job that opened the window; original `UploadManager.ClipboardUploadWithContentViewer(taskSettings)`.
fn the_clipboard_viewer_answer_uses_the_settings_of_the_job_that_opened_it_and_the_next_viewer_does_not_inherit_them()
 {
    use sx_platform::clipboard::Clipboard;
    let (mut r, port, _up) = up_rig(F::empty(), base(), &[], true, |_, _| good("http://h/1"));
    // The viewer opens for a job whose settings shorten a clipboard URL.
    r.clipboard.write_text("http://long.example/x").unwrap();
    job(
        &mut r,
        "tasks.job_clipboard_viewer",
        json!({ "taskSettings": { "UploadSettings": { "ClipboardUploadShortenURL": true } } }),
    );
    // Nothing happens before the window is answered.
    assert!(port.log.lock().unwrap().shortened.is_empty());
    // The answer starts the clipboard job with those settings: the URL is shortened, not uploaded.
    job(&mut r, "tasks.prompt_answer", json!({}));
    assert_eq!(port.log.lock().unwrap().shortened, vec!["http://long.example/x"]);
    assert!(port.log.lock().unwrap().uploads.is_empty());
    // A second viewer without settings starts from the defaults (all off): the same URL uploads as text.
    r.clipboard.write_text("http://long.example/x").unwrap();
    job(&mut r, "tasks.job_clipboard_viewer", json!({}));
    job(&mut r, "tasks.prompt_answer", json!({}));
    assert_eq!(port.log.lock().unwrap().shortened.len(), 1);
    let log = port.log.lock().unwrap();
    assert_eq!(log.uploads.len(), 1);
    assert_eq!(log.uploads[0].data_type, "text");
    assert_eq!(log.uploads[0].data, b"http://long.example/x");
}

/// Covers: [F-UP-15] [F-UP-17]
#[test]
fn the_url_and_text_jobs_ask_for_their_input_and_a_downloaded_file_is_what_uploads() {
    let (mut r, port, _up) = up_rig(F::empty(), base(), &[], true, |_, _| good("http://h/1"));
    // Text without input asks, then the answer uploads it.
    job(&mut r, "tasks.job_text", json!({}));
    assert_eq!(r.state().ui.prompt, Some(sx_feature_tasks::state::Prompt::Text));
    job(&mut r, "tasks.prompt_answer", json!({ "value": "typed" }));
    assert_eq!(port.log.lock().unwrap().uploads[0].data, b"typed");
    // The URL window downloads the file and uploads it under its name.
    job(&mut r, "tasks.job_url", json!({}));
    job(
        &mut r,
        "tasks.prompt_answer",
        json!({ "value": "http://x.example/a/pic.png" }),
    );
    let log = port.log.lock().unwrap();
    assert_eq!(log.uploads[1].file_name, "pic.png");
    assert_eq!(log.uploads[1].data, b"png-bytes");
    drop(log);
    // A bad URL is refused; a dead host fails the task and uploads nothing.
    assert!(
        r.k.dispatch_as(Origin::Control, "tasks.job_url", json!({ "file": "nope" }))
            .is_err()
    );
    job(
        &mut r,
        "tasks.job_url",
        json!({ "file": "http://dead.example/f.png" }),
    );
    assert_eq!(port.log.lock().unwrap().uploads.len(), 2);
    // Answering with no prompt open is refused.
    assert!(
        r.k.dispatch_as(Origin::Control, "tasks.prompt_answer", json!({}))
            .is_err()
    );
}

/// Covers: [F-UP-14]
#[test]
fn the_response_window_is_opened_for_a_task_and_the_response_text_is_kept() {
    // The upload keeps the response text; show_response sets and clears the task of the window
    let (mut r, _port, _up) = up_rig(F::empty(), base(), &[], true, |_, _| {
        Ok(Attempt {
            url: Some("http://h/1".to_owned()),
            response: Some("{\"ok\":true}".to_owned()),
            ..Attempt::default()
        })
    });
    seed(&r, "/in/a.png", b"x");
    job(&mut r, "tasks.job_file", json!({ "file": "/in/a.png" }));
    let id = r.state().queue.records[0].id.0;
    assert_eq!(r.task(id).result.response.as_deref(), Some("{\"ok\":true}"));
    job(&mut r, "tasks.show_response", json!({ "task": id }));
    assert_eq!(r.state().ui.response_task, Some(id));
    job(&mut r, "tasks.show_response", json!({ "task": null }));
    assert_eq!(r.state().ui.response_task, None);
}

/// Covers: [F-UP-14] [S-DEST-05]
/// Ports: `$TS` `upload-service.ts` (`responseStatus`, `responseUrl` and `responseHeaders` of the last attempt stay on the task)
#[test]
fn the_status_address_and_headers_of_the_last_response_stay_on_the_task_with_its_text() {
    // A destination that answers with all four parts of its response
    let (mut r, _port, _up) = up_rig(F::empty(), base(), &[], true, |_, _| {
        Ok(Attempt {
            url: Some("http://h/1".to_owned()),
            response: Some("{\"ok\":true}".to_owned()),
            response_status: Some(201),
            response_url: Some("http://api.example/upload".to_owned()),
            response_headers: vec![("content-type".to_owned(), "application/json".to_owned())],
            ..Attempt::default()
        })
    });
    seed(&r, "/in/a.png", b"x");
    job(&mut r, "tasks.job_file", json!({ "file": "/in/a.png" }));
    let id = r.state().queue.records[0].id.0;
    let result = r.task(id).result.clone();
    assert_eq!(
        (
            result.response_status,
            result.response_url.as_deref(),
            result.response_headers
        ),
        (
            Some(201),
            Some("http://api.example/upload"),
            vec![("content-type".to_owned(), "application/json".to_owned())]
        )
    );
}

/// Covers: [FS-04-01]
/// Failure path: the destination does not answer; Stop (the `StopUploads` job) ends the task at once, because the port
/// gets the task's stop token and the platform client watches it.
#[test]
fn a_stop_reaches_an_upload_that_is_still_in_flight() {
    let (mut r, port, _up) = rig_on_port(F::empty(), base(), &[], true, true, |_, _| good("http://h/1"));
    seed(&r, "/in/a.png", b"x");
    // 1. The upload starts and the destination holds it (no pump: the step is still running)
    r.k.dispatch_as(
        Origin::Control,
        "tasks.add",
        json!({
            "id": 1, "job": "FileUpload", "dataType": "image", "fileName": "a.png",
            "plan": { "fixed": [{ "kind": "upload" }] },
            "filePath": "/in/a.png", "payload": { "job": "FileUpload", "dataType": "image" },
        }),
    )
    .unwrap();
    r.wait("the upload to reach the destination", |_| {
        port.log.lock().unwrap().uploads.len() == 1
    });
    // 2. Stop every task: the held upload ends and the task is Stopped well before the 10 s the port would hold
    let stopped_at = std::time::Instant::now();
    r.k.dispatch_as(Origin::Control, "tasks.stop_all", json!(null))
        .unwrap();
    r.wait("the task to stop", |r| r.task(1).state == TaskState::Stopped);
    assert!(
        stopped_at.elapsed() < std::time::Duration::from_secs(3),
        "{:?}",
        stopped_at.elapsed()
    );
    // 3. A stop is final: the step made no second attempt
    assert_eq!(port.log.lock().unwrap().uploads.len(), 1);
}

/// Covers: [FS-04-01]
/// Failure path: a shortener or a sharing service does not answer; Stop ends the task at once, because the after-upload
/// step hands the task's stop token to the port (`$TS` `service.shorten(url, settings, ctx.signal)` and `service.share`).
#[test]
fn a_stop_reaches_a_shortener_or_sharing_service_that_is_still_in_flight() {
    // One run per way into the services: the shorten task, the share task, and a file upload that shortens its link
    for (job, data_type, file) in [
        ("ShortenUrl", "text", None),
        ("ShareUrl", "text", None),
        ("FileUpload", "image", Some("/in/a.png")),
    ] {
        let mut cfg = base();
        // The file upload shortens the link it got (the upload itself answers at once)
        if file.is_some() {
            cfg.after_upload = U::USE_URL_SHORTENER.bits();
        }
        let (mut r, port, _up) = up_rig(F::empty(), cfg, &[], true, |_, _| good("http://h/1"));
        seed(&r, "/in/a.png", b"x");
        port.links_hold.store(true, Ordering::SeqCst);
        // 1. The task reaches the service and the service holds it (no pump: the step is still running)
        r.k.dispatch_as(
            Origin::Control,
            "tasks.add",
            json!({
                "id": 1, "job": job, "dataType": data_type, "fileName": "a.png",
                "plan": { "fixed": [{ "kind": "upload" }] },
                "filePath": file,
                "payload": { "job": job, "dataType": data_type, "url": "http://long.example/x" },
            }),
        )
        .unwrap();
        r.wait("the service to be asked", |_| {
            let log = port.log.lock().unwrap();
            log.shortened.len() + log.shared.len() == 1
        });
        // 2. Stop every task: the held request ends and the task is Stopped well before the 10 s the port would hold
        let stopped_at = std::time::Instant::now();
        r.k.dispatch_as(Origin::Control, "tasks.stop_all", json!(null))
            .unwrap();
        r.wait("the task to stop", |r| r.task(1).state == TaskState::Stopped);
        assert!(
            stopped_at.elapsed() < std::time::Duration::from_secs(3),
            "{job}: {:?}",
            stopped_at.elapsed()
        );
    }
}

/// Covers: [FS-08-07]
/// Ported: the after-upload gate of `$TS upload-service.ts` (`after-upload-gate`, lines 349-364) and `WorkerTask.ThreadDoWork` of the
/// original: `IsURLExpected && !IsError && URL is empty` is the only way into "URL is empty."; a destination that promises no
/// link (`IsURLExpected = false`: Email, a Dropbox without sharing) ends quietly, without the error and without the after-upload steps.
#[test]
fn a_destination_that_expects_no_url_completes_quietly_without_the_url_is_empty_error() {
    // The task copies the link and opens it when it has one: neither may happen here
    let mut cfg = base();
    cfg.after_upload = (U::COPY_URL_TO_CLIPBOARD | U::OPEN_URL).bits();
    // The destination worked, sent the message and has no link to give back (`IsURLExpected = false`)
    let (mut r, port, _up) = up_rig(F::empty(), cfg, &[], true, |_, _| {
        Ok(Attempt {
            url: None,
            url_expected: false,
            ..Attempt::default()
        })
    });
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    let t = r.task(1);
    // The destination was reached once and the task ended as a success with nothing to show
    assert_eq!(port.log.lock().unwrap().uploads.len(), 1);
    assert_eq!(
        (t.state, t.errors.clone(), t.result.url.clone()),
        (TaskState::Completed, Vec::<String>::new(), None),
        "status text: {:?}",
        t.status_text
    );
    // The closed gate skips the after-upload steps: nothing copied, nothing opened
    assert_eq!((r.clip_text(), r.launcher.calls()), (None, Vec::new()));
}

/// Covers: [FS-08-07]
/// Ported: the same gate, the failure branch (`$TS upload-service.ts:357-361`; original `WorkerTask.cs:345-348`): a destination that
/// promises a link and returns none, without any error, fails the task with the text "URL is empty.".
#[test]
fn a_destination_that_expects_a_url_and_returns_none_fails_with_url_is_empty() {
    // The destination worked (no error) but promises a link and gives none
    let (mut r, _port, _up) = up_rig(F::empty(), base(), &[], true, |_, _| {
        Ok(Attempt {
            url: None,
            url_expected: true,
            ..Attempt::default()
        })
    });
    seed(&r, "/in/a.png", b"x");
    // One file upload job runs to its end
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    // The task fails with the one message of a missing link
    let t = r.task(1);
    assert!(matches!(t.state, TaskState::Failed(_)), "{:?}", t.state);
    assert_eq!(t.errors, vec!["URL is empty."]);
}

/// Covers: [F-UP-16] [FS-08-07]
/// Ported: `WorkerTask.DoAfterUploadJobs` of the original and `shorten-url` of `$TS upload-service.ts:399-406`: a shortener that
/// fails adds its error to the task and leaves `ShortenedURL` empty, so the upload's own link stays the result and is what the
/// share, copy, open and QR steps use (`Result.ToString()` is the short link only when there is one).
#[test]
fn a_failing_shortener_keeps_the_original_url_for_the_result_and_for_every_later_step() {
    let mut cfg = base();
    cfg.after_upload =
        (U::USE_URL_SHORTENER | U::SHARE_URL | U::COPY_URL_TO_CLIPBOARD | U::OPEN_URL | U::SHOW_QR_CODE)
            .bits();
    // The shortener answers with an error and no link
    let (mut r, port, _up) = up_rig(F::empty(), cfg, &[], false, |_, _| good("http://h/orig.png"));
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    let t = r.task(1);
    // 1. The shortener was asked with the upload's link and its error joined the task
    assert_eq!(port.log.lock().unwrap().shortened, vec!["http://h/orig.png"]);
    assert_eq!(t.errors, vec!["shortener down"]);
    // 2. No short link was recorded; the upload's link is still the result
    assert_eq!(
        (t.result.url.as_deref(), t.result.shortened_url.as_deref()),
        (Some("http://h/orig.png"), None)
    );
    // 3. Sharing, copying, opening and the QR code got the original link
    assert_eq!(port.log.lock().unwrap().shared, vec!["http://h/orig.png"]);
    assert_eq!(r.clip_text().as_deref(), Some("http://h/orig.png"));
    assert_eq!(
        r.launcher.calls(),
        vec![LaunchCall::Url("http://h/orig.png".to_owned())]
    );
    assert_eq!(port.log.lock().unwrap().qr, vec!["http://h/orig.png"]);
    // 4. The error sits beside a link that was promised, so the task still completes
    assert_eq!(t.state, TaskState::Completed);
}

/// Covers: [F-UP-16] [FS-08-07]
/// Ported: the same step, the boundary: `Info.Result.ShortenedURL = result.ShortenedURL; Info.Result.Errors.Add(result.Errors)` of the
/// original and `$TS upload-service.ts:403-405` take the short link of a shortener that also reported an error text and add the
/// error; the error does not throw the link away.
#[test]
fn a_shortener_that_reports_an_error_beside_its_link_still_gives_the_short_link() {
    let mut cfg = base();
    cfg.after_upload = (U::USE_URL_SHORTENER | U::COPY_URL_TO_CLIPBOARD).bits();
    let (mut r, port, _up) = up_rig(F::empty(), cfg, &[], true, |_, _| good("http://h/orig.png"));
    port.shorten_warns.store(true, Ordering::SeqCst);
    seed(&r, "/in/a.png", b"x");
    start(
        &mut r,
        1,
        Some("/in/a.png"),
        json!({ "job": "FileUpload", "dataType": "image" }),
    );
    let t = r.task(1);
    // The short link is recorded and copied, and the warning is the task's error text
    assert_eq!(
        (t.result.shortened_url.as_deref(), t.errors.clone(), r.clip_text()),
        (
            Some("http://s.h/warn"),
            vec!["shortener warning".to_owned()],
            Some("http://s.h/warn".to_owned())
        )
    );
}

/// Covers: [FS-08-07]
/// Ported: `UploadResult.IsError` of the original (`Errors.Count > 0 && (!IsURLExpected || string.IsNullOrEmpty(URL))`) and
/// `isResultError` of `$TS upload-service.ts:455`, over the whole table of its inputs.
#[test]
fn an_attempt_is_an_error_only_with_errors_and_either_no_link_expected_or_no_link_given() {
    // (errors, link, link expected) -> is an error
    let cases: [(&[&str], Option<&str>, bool, bool); 10] = [
        // No error: never an error, whatever the link (one of them has no link at all)
        (&[], None, true, false),
        (&[], Some("http://h/1"), true, false),
        (&[], None, false, false),
        (&[], Some("http://h/1"), false, false),
        // Errors beside a promised link are warnings
        (&["w"], Some("http://h/1"), true, false),
        // Errors and no link, or an empty one, are an error
        (&["e"], None, true, true),
        (&["e"], Some(""), true, true),
        // Errors where no link was promised are an error even beside a link
        (&["e"], Some("http://h/1"), false, true),
        (&["e"], None, false, true),
        // Several errors count like one
        (&["e1", "e2"], None, true, true),
    ];
    // Each row is one attempt and what `is_error` must say about it
    for (errors, url, url_expected, want) in cases {
        let attempt = Attempt {
            url: url.map(str::to_owned),
            errors: errors.iter().map(|e| (*e).to_owned()).collect(),
            url_expected,
            ..Attempt::default()
        };
        assert_eq!(
            attempt.is_error(),
            want,
            "errors {errors:?}, link {url:?}, link expected {url_expected}"
        );
    }
}

/// Covers: [F-PIPE-08] [F-PIPE-12]
#[test]
fn a_skipped_save_still_uploads_after_keeping_a_recovery_copy() {
    // Regression: "file exists" set to Cancel, or answered Skip, refused the upload and saved nothing.
    for action in [FileExistAction::Cancel, FileExistAction::Ask] {
        let (mut r, port, _up) = up_rig(
            F::SAVE_IMAGE_TO_FILE | F::UPLOAD_IMAGE_TO_HOST,
            base(),
            &[],
            true,
            |_, _| good("http://h/1"),
        );
        let mut s = settings(F::SAVE_IMAGE_TO_FILE | F::UPLOAD_IMAGE_TO_HOST);
        s.file_exist_action = action;
        r.pipe.configure(s);
        r.fs.seed(std::path::Path::new("/shots/shot.png"), b"old");
        r.capture(1, solid(4, 4));
        // Under Ask, "reject" is the answer that skips the save ("cancel" would stop the whole task).
        if action == FileExistAction::Ask {
            r.answer(1, json!("reject"));
        }
        let t = r.task(1);
        assert_eq!(t.state, TaskState::Completed, "{action:?}: {:?}", t.errors);
        assert_eq!(port.log.lock().unwrap().uploads.len(), 1);
        // The capture was on the disk before the upload, and the old file is untouched.
        assert!(r.exists(&format!("/recovery/{}", t.recovery_name.unwrap())));
        assert_eq!(r.file("/shots/shot.png"), b"old");
    }
}

/// Covers: [F-UP-02] owner review 2026-12-28 #14: an upload with nothing to upload is refused with a text of its own, which the user reads
#[test]
fn an_upload_without_anything_to_upload_says_what_is_missing() {
    let (mut r, port, _up) = up_rig(F::empty(), base(), &[], true, |_, _| good("http://h/1"));
    // (the job, its input, the message)
    for (command, params, key) in [
        ("tasks.job_clipboard", json!({}), "tasks.clipboard_empty"),
        (
            "tasks.job_folder",
            json!({ "file": "/none" }),
            "tasks.folder_empty",
        ),
    ] {
        let refused = r.k.dispatch_as(Origin::Control, command, params).unwrap_err();
        assert!(
            matches!(&refused, sx_kernel::CommandError::Failed { key: k, .. } if k == key),
            "{command}: {refused:?}"
        );
    }
    assert!(port.log.lock().unwrap().uploads.is_empty());
}
