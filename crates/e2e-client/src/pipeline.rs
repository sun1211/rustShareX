//! Pipeline helpers of the E2E suites (`$TS` `support/pipeline.ts` and the clipboard, shell and sound reads of
//! `support/harness.ts`): configure the after-capture pipeline, run a capture and read what the app's fakes recorded.
//!
//! The fakes are the recording clipboard, launcher and sound player the e2e build puts into the platform bundle; the
//! control channel reads them with `platform.fake.*` and empties them with `app.reset`.

use crate::client::Client;
use crate::harness::{trigger_job, when_idle};
use serde_json::{Value, json};
use std::path::Path;

/// What the clipboard fake holds (`$TS` `readClipboard`, plus the file list and the HTML).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipboardView {
    /// The text, when the clipboard holds text.
    pub text: Option<String>,
    /// Whether the clipboard holds a picture.
    pub has_image: bool,
    /// The size of that picture.
    pub image_size: Option<(u32, u32)>,
    /// The file paths, when the clipboard holds files.
    pub files: Vec<String>,
}

/// One call the launcher fake recorded: `url`, `path` or `reveal`, and its target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellCall {
    /// `url`, `path` or `reveal`.
    pub kind: String,
    /// The URL or the path.
    pub target: String,
}

/// The clipboard fake's content.
pub fn read_clipboard(client: &mut Client) -> Result<ClipboardView, String> {
    let reply = client.call("platform.fake.clipboard.read", json!({}))?;
    // The image size is two numbers or null
    let size = reply["imageSize"].as_object().and_then(|o| {
        Some((
            u32::try_from(o.get("width")?.as_u64()?).ok()?,
            u32::try_from(o.get("height")?.as_u64()?).ok()?,
        ))
    });
    Ok(ClipboardView {
        text: reply["text"].as_str().map(str::to_owned),
        has_image: reply["hasImage"].as_bool().unwrap_or(false),
        image_size: size,
        files: reply["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f.as_str().map(str::to_owned))
            .collect(),
    })
}

/// The calls the launcher fake recorded since the last reset (`$TS` `shellLog`).
pub fn shell_log(client: &mut Client) -> Result<Vec<ShellCall>, String> {
    let reply = client.call("platform.fake.shell.log", json!({}))?;
    Ok(reply
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| ShellCall {
            kind: e["kind"].as_str().unwrap_or_default().to_owned(),
            target: e["target"].as_str().unwrap_or_default().to_owned(),
        })
        .collect())
}

/// The sounds the sound fake played since the last reset, as `builtin:<name>` or `file:<path>` (`$TS` `soundLog`).
pub fn sound_log(client: &mut Client) -> Result<Vec<String>, String> {
    let reply = client.call("platform.fake.sound.log", json!({}))?;
    Ok(reply
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e.as_str().map(str::to_owned))
        .collect())
}

/// The accelerators registered with the OS fake, as spelled by the hotkeys feature (`$TS` `acceleratorsOf`).
pub fn accelerators_of(client: &mut Client) -> Result<Vec<String>, String> {
    let reply = client.call("platform.fake.hotkeys.list", json!({}))?;
    Ok(reply
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e.as_str().map(str::to_owned))
        .collect())
}

/// Presses a registered accelerator on the OS fake; false when none matches (`$TS` `pressAccelerator`).
pub fn press_accelerator(client: &mut Client, accelerator: &str) -> Result<bool, String> {
    let reply = client.call(
        "platform.fake.hotkeys.press",
        json!({ "accelerator": accelerator }),
    )?;
    Ok(reply["pressed"].as_bool().unwrap_or(false))
}

/// The pipeline settings every test starts from: save only, a fixed capture name `shot`, nothing else acting.
pub fn base_settings(personal: &Path) -> Value {
    json!({
        "afterCapture": 0,
        "saveDir": personal.join("Screenshots").to_string_lossy(),
        "recoveryDir": personal.join("Recovery").to_string_lossy(),
        "namePattern": "shot",
        "fileExistAction": "UniqueName",
        "imageFormat": "PNG",
        "autoUseJpeg": false,
        "autoUseJpegSize": 2048,
        "autoJpegQuality": false,
        "thumbnailWidth": 200,
        "thumbnailHeight": 0,
        "thumbnailName": "-thumbnail",
        "thumbnailCheckSize": false,
        "playSound": false,
        "showToast": false,
    })
}

/// Replaces the pipeline settings with the base plus `patch` (`$TS` `patchSettings` of the task settings).
pub fn configure_pipeline(client: &mut Client, personal: &Path, patch: &Value) -> Result<(), String> {
    let mut settings = base_settings(personal);
    // The patch's keys win over the base
    if let (Some(target), Some(source)) = (settings.as_object_mut(), patch.as_object()) {
        // Copy each patch key over the base
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
        }
    }
    trigger_job(client, "tasks.configure_pipeline", settings).map(|_| ())
}

/// A full-screen capture whose after-capture flags are `flags` (names as in the original, `A, B`), then the queue is
/// idle (`$TS` `captureWith`: the job, then `whenIdle`).
pub fn capture_with(client: &mut Client, flags: &str) -> Result<(), String> {
    let settings = json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": flags });
    trigger_job(client, "capture.fullscreen", json!({ "settings": settings }))?;
    when_idle(client)
}

/// Base names of the pictures under the screenshots folder, sorted (`$TS` `savedNames`).
pub fn saved_names(personal: &Path) -> Vec<String> {
    let mut names: Vec<String> = crate::harness::screenshot_files(personal)
        .iter()
        .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    names.sort();
    names
}

/// Starts a full-screen capture without waiting for the queue: the task may stop at a dialog (`$TS` `captureToDialog`
/// starts the job, then waits for the window).
pub fn start_capture(client: &mut Client, flags: &str) -> Result<(), String> {
    let settings = json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": flags });
    trigger_job(client, "capture.fullscreen", json!({ "settings": settings })).map(|_| ())
}

/// Waits until the dialog `viewport` shows the widget `id` (`$TS` `dialogPage`), then returns its inspect reply.
pub fn wait_for_dialog(client: &mut Client, viewport: &str, id: &str) -> Result<Value, String> {
    let mut last = String::from("no reply");
    crate::harness::wait_for(std::time::Duration::from_secs(10), "the dialog opens", || {
        // The tree holds the widget once the window has drawn
        match client.inspect(viewport) {
            Ok(tree) if crate::screens::test_ids_in(&tree).iter().any(|i| i == id) => Some(tree),
            Ok(tree) => {
                last = format!("{viewport} has {:?}", crate::screens::test_ids_in(&tree));
                None
            }
            Err(error) => {
                last = error;
                None
            }
        }
    })
    .map_err(|e| format!("{e} (last: {last})"))
}

/// The button that ends each question window of an upload without answering it: Cancel of the input box (S-COM-02), Close of
/// the output box (S-COM-03), Cancel of the email (S-DEST-03) and YouTube (S-DEST-04) windows and of the server trust prompt
/// (S-NEW-10).
const QUESTION_CLOSERS: [&str; 5] = [
    "s-com-02-cancel",
    "s-com-03-close",
    "s-dest-03-cancel",
    "s-dest-04-cancel",
    "s-new-10-cancel",
];

/// Ends every question an upload still waits at, by pressing the closing button of the one that shows (a case that failed
/// half-way leaves one open). `tasks.stop_all` does not do this: the upload thread stays parked until its question is answered,
/// so the app is never idle again and every later case of the file fails at its first settle.
pub fn dismiss_questions(client: &mut Client) {
    // A few rounds: the next question of the queue opens when the shown one is answered
    for _ in 0..6 {
        // No tree: no question window is open
        let Ok(tree) = client.inspect("dialog") else {
            return;
        };
        let ids = crate::screens::test_ids_in(&tree);
        // The closing button of the question that shows; none means nothing to end
        let Some(closer) = QUESTION_CLOSERS.iter().find(|c| ids.iter().any(|i| i == *c)) else {
            return;
        };
        // Pressed once; a window that closes under us is not an error
        let _ = client.call("ui.clickId", json!({ "id": closer, "viewport": "dialog" }));
        let _ = client.settle(std::time::Duration::from_secs(3));
    }
}

/// Stops every task that waits at a dialog and forgets the ended ones, so a test that failed with a window open cannot
/// leave it to the next test (`$TS` `closePipelineWindows`, run after each test there and before each one here).
pub fn close_pipeline_windows(client: &mut Client) -> Result<(), String> {
    // A stopped task closes the dialog it waited at
    trigger_job(client, "tasks.stop_all", json!({}))?;
    // The task list starts empty, so a count taken in the test is its own
    trigger_job(client, "tasks.clear", json!({}))?;
    when_idle(client)
}
