//! What the three task suites share (`$TS` `support/harness.ts` and `support/capture.ts` as `task-toast-actions`,
//! `task-completion` and `task-actions` use them): the custom uploaders on the mock host, the settings every case flips,
//! an upload that ends with a link, and the toast window read and clicked through the control channel.
//!
//! Everything is read from the real app: the toast is its own window (`toast` viewport) whose labels and buttons are
//! read from its tree, a button is clicked with the pointer, and the effects are read from the clipboard, launcher and
//! sound fakes, the task list and the files on disk.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::history_fixture::solid_png;
use sx_e2e_client::main_window::{node_in, tasks_of};
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::pipeline::close_pipeline_windows;
use sx_e2e_client::screens::texts_in;
use sx_e2e_client::session::{Session, SessionOptions};

/// The route the image uploader posts to on the mock host (the host name is rewritten to `/__host/<name>`).
pub const IMG_ROUTE: &str = "POST /__host/uploads.example.test/img";
/// The route of the file uploader.
pub const FILE_ROUTE: &str = "POST /__host/uploads.example.test/file";
/// The route of the URL shortener.
pub const SHORTEN_ROUTE: &str = "POST /__host/uploads.example.test/shorten";

/// The twelve toast actions in the order of `$TS` `ALL_ACTIONS`.
pub const ALL_ACTIONS: [&str; 12] = [
    "CloseNotification",
    "AnnotateImage",
    "CopyImageToClipboard",
    "CopyFile",
    "CopyFilePath",
    "CopyUrl",
    "OpenFile",
    "OpenFolder",
    "OpenUrl",
    "Upload",
    "PinToScreen",
    "DeleteFile",
];

/// The custom uploaders of the suites (`$TS` `customUploadersList`): an image host that answers a link, a thumbnail
/// link and a deletion link, a file host, and a URL shortener. The host names are rewritten to the mock host.
pub fn uploaders_document() -> String {
    let upload = |name: &str, kind: &str, route: &str| {
        json!({
            "Version": "17.0.0", "Name": name, "DestinationType": kind,
            "RequestMethod": "POST", "RequestURL": format!("https://uploads.example.test/{route}"),
            "Body": "MultipartFormData", "FileFormName": "file",
            "URL": "{json:link}", "ThumbnailURL": "{json:thumb}", "DeletionURL": "{json:del}"
        })
    };
    let shortener = json!({
        "Version": "17.0.0", "Name": "Shortener", "DestinationType": "URLShortener",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/shorten",
        "Body": "MultipartFormData", "Arguments": { "url": "{input}" }, "URL": "{json:short}"
    });
    json!({
        "CustomUploadersList": [
            upload("Images", "ImageUploader", "img"),
            upload("Files", "FileUploader, TextUploader", "file"),
            shortener,
        ],
        "CustomImageUploaderSelected": 0,
        "CustomFileUploaderSelected": 1,
        "CustomTextUploaderSelected": 1,
        "CustomURLShortenerSelected": 2,
    })
    .to_string()
}

/// The app of the task suites: the one-display fake screen, the custom uploaders and the provider mock.
pub fn options(app: &str) -> SessionOptions {
    let layout = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/single")
        .canonicalize()
        .expect("the fixture folder exists");
    SessionOptions {
        app: app.into(),
        env: vec![(
            "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
            layout.to_string_lossy().into_owned(),
        )],
        seed: vec![("UploadersConfig.json".to_owned(), uploaders_document())],
        mock_providers: true,
        ..SessionOptions::default()
    }
}

/// Sets application settings by their path in the document (`$TS` `patchSettings(app, "application", ...)`), one
/// `settings.set` per entry, exactly as the settings window writes them.
pub fn set(s: &mut Session, edits: &[(&str, Value)]) -> Result<(), String> {
    // Each entry is one edit of the application document
    for (path, value) in edits {
        trigger_job(
            &mut s.client,
            "settings.set",
            json!({ "section": "application", "path": path, "value": value }),
        )
        // The path names which edit the app refused
        .map_err(|e| format!("settings.set {path} = {value}: {e}"))?;
    }
    Ok(())
}

/// The mock image host answers `link` (plus the thumbnail and deletion links) to every upload.
pub fn image_host_answers(s: &Session, link: &str) {
    let base = s.server.url();
    s.server.reply(
        IMG_ROUTE,
        MockReply {
            body: json!({ "link": link, "thumb": format!("{base}/o/thumb.png"), "del": format!("{base}/o/del") })
                .to_string()
                .into_bytes(),
            ..MockReply::default()
        },
    );
}

/// A scratch file `name` with `bytes` in the personal folder's `e2e-input` folder.
pub fn input_file(s: &Session, name: &str, bytes: &[u8]) -> PathBuf {
    // The folder is made on first use
    let folder = s.personal_folder.join("e2e-input");
    std::fs::create_dir_all(&folder).expect("the input folder");
    // The file holds exactly the bytes the case asked for
    let path = folder.join(name);
    std::fs::write(&path, bytes).expect("the input file");
    path
}

/// A numbered name so the files of the cases of one file stay apart.
pub fn unique(prefix: &str, extension: &str) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    format!("{prefix}-{}.{extension}", NEXT.fetch_add(1, Ordering::SeqCst))
}

/// A real 4 x 4 red PNG named `name`, so the picture actions have a picture.
pub fn red_png(s: &Session, name: &str) -> PathBuf {
    input_file(s, name, &solid_png(4, 4, [255, 0, 0, 255]).expect("a png"))
}

/// Starts the `FileUpload` job on `file` (`$TS` `triggerJobOnFile(app, "FileUpload", file)`).
pub fn upload_file(s: &mut Session, file: &std::path::Path) -> Result<(), String> {
    trigger_job(
        &mut s.client,
        "jobs.run",
        json!({ "job": "FileUpload", "file": file.to_string_lossy() }),
    )
    .map(|_| ())
}

/// The state slice of the notifications feature.
fn notifications(s: &mut Session) -> Result<Value, String> {
    let state = s.client.call("state.inspect", json!({}))?;
    Ok(state["slices"]["sx_feature_notifications::state::NotificationsState"].clone())
}

/// How many toasts the feature has shown since the app started (`NotificationsState.shown`).
pub fn toasts_shown(s: &mut Session) -> Result<u64, String> {
    notifications(s)?["shown"]
        .as_u64()
        .ok_or_else(|| "no shown counter".to_owned())
}

/// Waits until `toasts_shown` reaches `count`. A completion raises its toast in the same step as its sound decision, so
/// this is the moment "no sound" can be asserted.
pub fn wait_toasts_shown(s: &mut Session, count: u64) -> Result<(), String> {
    wait_for(
        Duration::from_secs(15),
        &format!("{count} toast(s) shown"),
        || (notifications(s).ok()?["shown"].as_u64()? >= count).then_some(()),
    )
}

/// The toast window's tree, while a toast is on screen.
pub fn toast_tree(s: &mut Session) -> Option<Value> {
    s.client.inspect("toast").ok()
}

/// The labels of the toast window now (empty while none is open).
pub fn toast_texts(s: &mut Session) -> Vec<String> {
    toast_tree(s).map(|t| texts_in(&t)).unwrap_or_default()
}

/// Waits until the toast window shows `text` as one of its labels and returns the toast's labels.
pub fn wait_toast_text(s: &mut Session, text: &str) -> Result<Vec<String>, String> {
    let mut last = Vec::new();
    // A timeout names what the toast showed instead, and the tasks and the toast counters the app held
    wait_for(Duration::from_secs(20), &format!("the toast `{text}`"), || {
        let texts = toast_texts(s);
        last.clone_from(&texts);
        texts.iter().any(|t| t == text).then_some(texts)
    })
    .map_err(|e| {
        let tasks = tasks_of(&mut s.client).unwrap_or_default();
        let toasts = notifications(s).unwrap_or_default();
        format!("{e}; toast labels {last:?}; notifications {toasts}; tasks {tasks:?}")
    })
}

/// Waits until no toast is on screen: the feature holds none and the window is gone.
pub fn wait_toast_closed(s: &mut Session) -> Result<(), String> {
    wait_for(Duration::from_secs(10), "the toast closed", || {
        let held = notifications(s).ok()?["currentId"].is_null();
        (held && toast_tree(s).is_none()).then_some(())
    })
}

/// The ids of the buttons the toast window draws now, as `s-shell-08-button-<action>`.
pub fn toast_buttons(s: &mut Session) -> Vec<String> {
    toast_tree(s)
        .map(|tree| {
            sx_e2e_client::screens::test_ids_in(&tree)
                .into_iter()
                .filter(|id| id.starts_with("s-shell-08-button-"))
                .collect()
        })
        .unwrap_or_default()
}

/// Moves the pointer onto the toast (its buttons only exist while the pointer is over it) and returns once they are drawn.
pub fn hover_toast(s: &mut Session) -> Result<(), String> {
    // The toast's root node has no bounds, so the pointer goes to the middle of its first drawn label (inside the window)
    let tree = toast_tree(s).ok_or("no toast to hover")?;
    let (x, y) = tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n["role"] == "Label")
        .find_map(|n| {
            let b = &n["bounds"];
            Some((
                (b[0].as_f64()? + b[2].as_f64()?) / 2.0,
                (b[1].as_f64()? + b[3].as_f64()?) / 2.0,
            ))
        })
        .ok_or("the toast has no label with bounds")?;
    s.client
        .call("ui.hover", json!({ "viewport": "toast", "x": x, "y": y }))?;
    // The button row is drawn on the frame after the pointer arrives
    wait_for(Duration::from_secs(10), "the toast buttons", || {
        (!toast_buttons(s).is_empty()).then_some(())
    })
    .map(|_| ())
}

/// The accessibility id of the button of `action`.
pub fn button_id(action: &str) -> String {
    format!("s-shell-08-button-{}", action.to_lowercase())
}

/// Clicks the button of `action` on the toast (`$TS` `clickAction`: hover, then click the button).
pub fn click_action(s: &mut Session, action: &str) -> Result<(), String> {
    hover_toast(s)?;
    let id = button_id(action);
    // The button must be on the toast before it can be pressed
    let tree = toast_tree(s).ok_or("no toast")?;
    node_in(&tree, &id).ok_or_else(|| format!("the toast has no `{action}` button"))?;
    s.client
        .call("ui.clickId", json!({ "viewport": "toast", "id": id }))
        .map(|_| ())
}

/// `begin_with` with every action as a button (`$TS` `beforeEach`).
pub fn begin(s: &mut Session) -> Result<(), String> {
    begin_with(s, &ALL_ACTIONS)
}

/// The settings every case of the toast and completion suites starts from: the earlier case's tasks and toast are gone,
/// the image host answers a link, uploads are on and the toast stays long with `actions` as its buttons, each keeping the
/// toast open, so one toast serves one click. A case that presses a button asks for that one alone: the toast window is
/// 320 points wide and a row of twelve does not fit it (case `fs_16_04`).
pub fn begin_with(s: &mut Session, actions: &[&str]) -> Result<(), String> {
    // 1. The earlier case's toast (an open toast keeps the app repainting, so it goes first), tasks and dialogs
    trigger_job(
        &mut s.client,
        "notifications.close_active",
        json!({ "autoHide": true }),
    )?;
    wait_toast_closed(s).map_err(|e| format!("begin: {e}"))?;
    // A pin window of the earlier case also keeps the app repainting
    trigger_job(&mut s.client, "pin.close_all", json!({}))?;
    close_pipeline_windows(&mut s.client).map_err(|e| format!("begin: the queue never went idle: {e}"))?;
    // 2. The image host answers with a link
    let link = format!("{}/out/img", s.server.url());
    image_host_answers(s, &link);
    // 3. Uploads on, no warnings, an image destination, a long toast with every button
    let buttons: Vec<Value> = actions
        .iter()
        .map(|a| json!({ "Action": a, "DismissNotification": false }))
        .collect();
    set(
        s,
        &[
            ("ShowLargeFileSizeWarning", json!(0)),
            ("ShowMultiUploadWarning", json!(false)),
            ("DisableUpload", json!(false)),
            ("MaxUploadFailRetry", json!(0)),
            (
                "DefaultTaskSettings.AfterCaptureJob",
                json!("SaveImageToFile, UploadImageToHost"),
            ),
            ("DefaultTaskSettings.AfterUploadJob", json!("None")),
            (
                "DefaultTaskSettings.ImageDestination",
                json!("CustomImageUploader"),
            ),
            ("DefaultTaskSettings.FileDestination", json!("CustomFileUploader")),
            ("DefaultTaskSettings.TextDestination", json!("FileUploader")),
            (
                "DefaultTaskSettings.TextFileDestination",
                json!("CustomFileUploader"),
            ),
            (
                "DefaultTaskSettings.GeneralSettings.ShowToastNotificationAfterTaskCompleted",
                json!(true),
            ),
            (
                "DefaultTaskSettings.GeneralSettings.ToastWindowDuration",
                json!(60),
            ),
            (
                "DefaultTaskSettings.GeneralSettings.ToastWindowFadeDuration",
                json!(0),
            ),
            (
                "DefaultTaskSettings.GeneralSettings.ToastWindowAutoHide",
                json!(false),
            ),
            (
                "DefaultTaskSettings.GeneralSettings.DisableNotificationsOnFullscreen",
                json!(false),
            ),
            (
                "DefaultTaskSettings.GeneralSettings.ToastWindowButtons",
                json!(buttons),
            ),
            (
                "DefaultTaskSettings.AdvancedSettings.BalloonTipContentFormat",
                json!("$result"),
            ),
        ],
    )
}

/// What `complete_upload` made: the file and the link of the upload.
pub struct Done {
    /// The uploaded file.
    pub file: PathBuf,
    /// The link the host answered.
    pub url: String,
}

/// Waits until every task of the list is completed and at least `count` exist.
pub fn wait_tasks_completed(s: &mut Session, count: usize) -> Result<Vec<Value>, String> {
    // A toast keeps the app repainting, so the queue is read, not settled
    wait_for(Duration::from_secs(30), "the tasks completed", || {
        let list = tasks_of(&mut s.client).ok()?;
        (list.len() >= count && list.iter().all(|t| t["phase"] == "completed")).then_some(list)
    })
}

/// Uploads a fresh PNG and returns once the toast of its completion shows the link (`$TS` `completeUpload`).
pub fn complete_upload(s: &mut Session) -> Result<Done, String> {
    // 1. A real PNG so the image actions have a picture; 2. upload it
    let file = red_png(s, &unique("toast", "png"));
    upload_file(s, &file)?;
    // 3. The toast of its completion shows the link ($result is the link)
    let url = format!("{}/out/img", s.server.url());
    wait_toast_text(s, &url)?;
    Ok(Done { file, url })
}

/// Raises an informational tip with no file and no link (`$TS`: the tip of a custom-window capture that finds nothing; the
/// Rust capture reports a missing window in the main window, so the tip is raised by the command a feature would call).
pub fn raise_tip(s: &mut Session, text: &str) -> Result<(), String> {
    // The caller of a tip hands it the user's toast settings: a long toast with every action as a button
    let buttons: Vec<Value> = ALL_ACTIONS
        .iter()
        .map(|a| json!({ "action": a, "dismissNotification": false }))
        .collect();
    trigger_job(
        &mut s.client,
        "notifications.show_tip",
        json!({
            "text": text,
            "settings": {
                "toastWindowDuration": 60.0,
                "toastWindowFadeDuration": 0.0,
                "toastWindowButtons": buttons,
            },
        }),
    )
    .map(|_| ())
}

/// Answers "save the changes?" with "Discard" when the Studio asks it, because the test before left a changed project open.
pub fn discard_changes(s: &mut Session) -> Option<()> {
    let tree = s.client.inspect("dialog").ok()?;
    let nodes = tree["nodes"].as_array()?;
    let node = nodes.iter().find(|node| node["id"] == "s-com-05-opt-1")?;
    // The same list has other questions
    let label = node["label"].as_str().or_else(|| node["value"].as_str())?;
    label.contains("Don't Save").then_some(())?;
    let click = serde_json::json!({ "viewport": "dialog", "id": "s-com-05-opt-1" });
    s.client.call("ui.clickId", click).ok().map(|_| ())
}
