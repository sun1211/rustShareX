//! Port of `$TS` `apps/desktop/e2e/integration-cli.test.ts` (flow 18, F-INT-02 and F-INT-03): a running first instance
//! receives what a second launch forwards (a bare file, a bare URL, `-NativeMessagingInput <file>`) and acts on it.
//!
//! The mock host is every destination: the custom uploader of `https://uploads.example.test/…` answers on the mock
//! server (`SHAREX_E2E_UPLOAD_SERVER`), so a request that reaches it proves the upload really started.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use sx_e2e_client::harness::wait_for;
use sx_e2e_client::mock_http::{MockReply, MockServer};
use sx_e2e_client::pipeline::wait_for_dialog;
use sx_e2e_client::screens::{test_ids_in, texts_in};
use sx_e2e_client::session::{Session, SessionOptions};

/// The route of the custom uploader of images, files and text (`SHAREX_E2E_UPLOAD_SERVER` rewrites the host).
const UPLOAD_ROUTE: &str = "POST /__host/uploads.example.test/file";
/// The route of the custom URL shortener.
const SHORTEN_ROUTE: &str = "POST /__host/uploads.example.test/shorten";
/// A 1 x 1 PNG: the smallest picture the image pipeline decodes.
const TINY_PNG_BASE64: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

/// The settings files: the custom uploader is the destination of images, files and text, a second one shortens URLs, uploads
/// are on and unasked, and a captured or received picture only uploads.
fn seed() -> Vec<(String, String)> {
    let host = json!({
        "Version": "20.0.0", "Name": "Mock host", "DestinationType": "ImageUploader, FileUploader, TextUploader",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/file",
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    });
    let shortener = json!({
        "Version": "20.0.0", "Name": "Mock shortener", "DestinationType": "URLShortener",
        "RequestMethod": "POST", "RequestURL": "https://uploads.example.test/shorten",
        "Body": "MultipartFormData", "Arguments": { "url": "{input}" }, "URL": "{json:short}"
    });
    vec![
        (
            "UploadersConfig.json".to_owned(),
            json!({
                "CustomUploadersList": [host, shortener],
                "CustomImageUploaderSelected": 0, "CustomFileUploaderSelected": 0,
                "CustomTextUploaderSelected": 0, "CustomURLShortenerSelected": 1
            })
            .to_string(),
        ),
        (
            "ApplicationConfig.json".to_owned(),
            json!({
                "ShowLargeFileSizeWarning": 0, "ShowMultiUploadWarning": false,
                "DefaultTaskSettings": {
                    "ImageDestination": "CustomImageUploader", "FileDestination": "CustomFileUploader",
                    "TextDestination": "CustomTextUploader", "URLShortenerDestination": "CustomURLShortener",
                    "AfterCaptureJob": "UploadImageToHost", "AfterUploadJob": "None"
                }
            })
            .to_string(),
        ),
    ]
}

/// The first instance: single-instance lock on, the mock host answering the upload and shorten routes.
fn first_instance() -> Session {
    let app = Session::start(&SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        single_instance: true,
        seed: seed(),
        mock_providers: true,
        ..SessionOptions::default()
    })
    .unwrap();
    // The host answers with a link the URL templates read
    app.server.reply(
        UPLOAD_ROUTE,
        MockReply {
            body: br#"{"link":"https://cdn.example.test/uploaded"}"#.to_vec(),
            ..MockReply::default()
        },
    );
    app.server.reply(
        SHORTEN_ROUTE,
        MockReply {
            body: br#"{"short":"https://cdn.example.test/s/1"}"#.to_vec(),
            ..MockReply::default()
        },
    );
    app
}

/// Starts a second copy the way the OS does: a plain process that forwards its arguments to the first one and ends. Its exit
/// code; a launch still running after 15 s is killed and gives `None`.
fn second_launch(first: &Session, args: &[&str]) -> Option<i32> {
    let mut second = Command::new(env!("CARGO_BIN_EXE_sharex-desktop"))
        .args(args)
        .env("SHAREX_PERSONAL_FOLDER", &first.personal_folder)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    // Poll for the exit; a launch that stays running is killed
    loop {
        // Exited: done
        if let Some(status) = second.try_wait().unwrap() {
            return status.code();
        }
        // Out of time: the launch is stopped and reported as not ended
        if Instant::now() > deadline {
            let _ = second.kill();
            let _ = second.wait();
            // No exit code to report
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The bodies of the requests the host got on `route`, as text (a file's bytes are inside the multipart body).
fn bodies_on(server: &MockServer, route: &str) -> Vec<String> {
    let (method, url) = route.split_once(' ').unwrap();
    server
        .received()
        .into_iter()
        .filter(|r| r.method == method && r.url == url)
        .map(|r| String::from_utf8_lossy(&r.body).into_owned())
        .collect()
}

/// Waits until the host got `count` requests on `route`, and returns their bodies.
fn wait_for_requests(server: &MockServer, route: &str, count: usize) -> Vec<String> {
    wait_for(Duration::from_secs(30), "the requests to reach the host", || {
        let bodies = bodies_on(server, route);
        (bodies.len() >= count).then_some(bodies)
    })
    .unwrap()
}

/// A scratch folder for the files a test hands to the app; removed when it goes out of scope.
struct Scratch(PathBuf);

impl Scratch {
    /// A new empty folder.
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("sharex-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    /// Writes `content` to `name` inside the folder and returns its path.
    fn file(&self, name: &str, content: &[u8]) -> String {
        let path = self.0.join(name);
        std::fs::write(&path, content).unwrap();
        path.to_string_lossy().into_owned()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Covers: [F-INT-02][FS-18-01] a bare file forwarded by a second launch is uploaded by the first instance under its own name
/// Ported: $TS integration-cli.test.ts "a bare file and a bare URL are uploaded by the first instance" (file half)
#[test]
fn a_bare_file_is_uploaded_by_the_first_instance() {
    let mut first = first_instance();
    let scratch = Scratch::new("bare-file");
    let file = scratch.file("bare.bin", b"BARE-FILE-PAYLOAD");
    // 1. The second launch forwards the path and ends with code 0
    assert_eq!(
        second_launch(&first, &[&file]),
        Some(0),
        "second launch exit code"
    );
    // 2. The host got the file, under its own name
    let bodies = wait_for_requests(&first.server, UPLOAD_ROUTE, 1);
    assert!(bodies[0].contains("BARE-FILE-PAYLOAD"), "{}", bodies[0]);
    assert!(bodies[0].contains("filename=\"bare.bin\""), "{}", bodies[0]);
    first.close();
}

/// Covers: [F-INT-02][FS-18-01] a bare URL is downloaded by the first instance and what it got is uploaded
/// Ported: $TS integration-cli.test.ts "a bare file and a bare URL are uploaded by the first instance" (URL half)
#[test]
fn a_bare_url_is_downloaded_and_uploaded_by_the_first_instance() {
    let mut first = first_instance();
    // 1. The URL serves a file
    first.server.reply(
        "GET /dl/fetched.bin",
        MockReply {
            body: b"FETCHED-PAYLOAD".to_vec(),
            headers: vec![("Content-Type".into(), "application/octet-stream".into())],
            ..MockReply::default()
        },
    );
    let url = format!("{}/dl/fetched.bin", first.server.url());
    // 2. The second launch forwards the URL
    assert_eq!(second_launch(&first, &[&url]), Some(0), "second launch exit code");
    // 3. The first instance fetched it and uploaded what it got
    let bodies = wait_for_requests(&first.server, UPLOAD_ROUTE, 1);
    assert!(bodies[0].contains("FETCHED-PAYLOAD"), "{}", bodies[0]);
    assert!(
        first
            .server
            .received()
            .iter()
            .any(|r| r.method == "GET" && r.url == "/dl/fetched.bin")
    );
    first.close();
}

/// Writes the message file the native host would leave and forwards `-NativeMessagingInput <file>`; returns the file's path.
fn send_message(first: &Session, scratch: &Scratch, name: &str, message: &serde_json::Value) -> String {
    let file = scratch.file(name, message.to_string().as_bytes());
    assert_eq!(
        second_launch(first, &["-NativeMessagingInput", &file]),
        Some(0),
        "second launch exit code"
    );
    file
}

/// Covers: [F-INT-03][FS-18-04] UploadText from the browser uploads the text, not the message file, and deletes the message file
/// Ported: $TS integration-cli.test.ts "UploadText, ShortenURL, UploadImage (data URL) and an unknown action ..." (step 1)
#[test]
fn a_native_message_upload_text_uploads_the_text_and_deletes_the_message_file() {
    let mut first = first_instance();
    let scratch = Scratch::new("native-text");
    // 1. The message asks for a text upload
    let file = send_message(
        &first,
        &scratch,
        "message.json",
        &json!({ "Action": "UploadText", "Text": "from the browser" }),
    );
    // 2. The text reached the host; the message file was not uploaded as a file
    let bodies = wait_for_requests(&first.server, UPLOAD_ROUTE, 1);
    assert!(bodies[0].contains("from the browser"), "{}", bodies[0]);
    assert!(!bodies[0].contains("filename=\"message.json\""), "{}", bodies[0]);
    // 3. The message file is gone
    wait_for(Duration::from_secs(5), "the message file to be deleted", || {
        (!std::path::Path::new(&file).exists()).then_some(())
    })
    .unwrap();
    first.close();
}

/// Covers: [F-INT-03][FS-18-04] ShortenURL from the browser sends the link to the URL shortener
/// Ported: $TS integration-cli.test.ts "UploadText, ShortenURL, UploadImage (data URL) and an unknown action ..." (step 2)
#[test]
fn a_native_message_shorten_url_sends_the_link_to_the_shortener() {
    let mut first = first_instance();
    let scratch = Scratch::new("native-shorten");
    send_message(
        &first,
        &scratch,
        "message.json",
        &json!({ "Action": "ShortenURL", "URL": "https://example.com/long/page" }),
    );
    // The shortener got the link as its `url` argument
    let bodies = wait_for_requests(&first.server, SHORTEN_ROUTE, 1);
    assert!(
        bodies[0].contains("https://example.com/long/page"),
        "{}",
        bodies[0]
    );
    first.close();
}

/// Covers: [F-INT-03][FS-18-04] UploadImage with a data URL decodes the picture and runs it as an image task
/// Ported: $TS integration-cli.test.ts "UploadText, ShortenURL, UploadImage (data URL) and an unknown action ..." (step 3)
#[test]
fn a_native_message_upload_image_with_a_data_url_uploads_the_decoded_picture() {
    let mut first = first_instance();
    let scratch = Scratch::new("native-image");
    send_message(
        &first,
        &scratch,
        "message.json",
        &json!({ "Action": "UploadImage", "URL": format!("data:image/png;base64,{TINY_PNG_BASE64}") }),
    );
    // The host got a PNG (its signature is in the multipart body)
    let bodies = wait_for_requests(&first.server, UPLOAD_ROUTE, 1);
    assert!(bodies[0].contains("PNG"), "{}", bodies[0]);
    first.close();
}

/// Covers: [F-INT-03][FS-18-04] an unknown action that carries text uploads the text (the original's default)
/// Ported: $TS integration-cli.test.ts "UploadText, ShortenURL, UploadImage (data URL) and an unknown action ..." (step 4)
#[test]
fn a_native_message_with_an_unknown_action_and_text_uploads_the_text() {
    let mut first = first_instance();
    let scratch = Scratch::new("native-unknown");
    // 1. An action the app does not know, with a text
    send_message(
        &first,
        &scratch,
        "message.json",
        &json!({ "Action": "SomethingElse", "Text": "default text path" }),
    );
    // 2. The text went to the text destination
    let bodies = wait_for_requests(&first.server, UPLOAD_ROUTE, 1);
    assert!(bodies[0].contains("default text path"), "{}", bodies[0]);
    first.close();
}

/// Covers: [F-INT-03][FS-18-04] a message file that is not a message is deleted and starts nothing
/// Ported: $TS native-messaging-service.test.ts "an unreadable file does nothing"
#[test]
fn a_native_message_file_that_is_no_message_is_deleted_and_uploads_nothing() {
    let mut first = first_instance();
    let scratch = Scratch::new("native-junk");
    let file = scratch.file("junk.json", b"this is not json");
    assert_eq!(
        second_launch(&first, &["-NativeMessagingInput", &file]),
        Some(0),
        "second launch exit code"
    );
    // The file is deleted whether or not it was a message
    wait_for(Duration::from_secs(5), "the message file to be deleted", || {
        (!std::path::Path::new(&file).exists()).then_some(())
    })
    .unwrap();
    // Nothing reached the host
    std::thread::sleep(Duration::from_secs(2));
    assert!(first.server.received().iter().all(|r| r.method != "POST"));
    first.close();
}

/// Writes the `.sxie` package `name` (a ZIP whose `Config.json` holds one preset with the Inverse effect) into `scratch`.
fn write_package(scratch: &Scratch, name: &str, preset: &str) -> String {
    // 1. The archive holds the one entry the importer reads
    let path = scratch.0.join(name);
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    zip.start_file("Config.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    // 2. The preset: a name and one enabled effect, spelled as the original stores it
    std::io::Write::write_all(
        &mut zip,
        json!({
            "Name": preset,
            "Effects": [{ "$type": "ShareX.ImageEffectsLib.Inverse, ShareX.ImageEffectsLib", "Enabled": true }]
        })
        .to_string()
        .as_bytes(),
    )
    .unwrap();
    zip.finish().unwrap();
    path.to_string_lossy().into_owned()
}

/// Whether the shell's question window shows `text` as its message.
fn question_is(app: &mut Session, text: &str) -> bool {
    // A closed dialog has no tree to inspect
    app.client.inspect("dialog").ok().is_some_and(|tree| {
        test_ids_in(&tree).iter().any(|i| i == "s-com-01-message")
            && texts_in(&tree).iter().any(|t| t == text)
    })
}

/// Presses the button `part` of the question window.
fn press_question(app: &mut Session, part: &str) {
    app.client
        .call(
            "ui.clickId",
            json!({ "viewport": "dialog", "id": format!("s-com-01-{part}") }),
        )
        .unwrap();
}

/// Covers: [F-FX-05][F-INT-02][FS-18-03][FS-14-04] `-ImageEffect <file.sxie>` asks first, Yes adds the preset to the saved settings
/// and a second question offers to enable the effects; a file with another extension is skipped
/// Ported: $TS integration-cli.test.ts "a .sxie asks first and adds the preset on Yes; a file with another extension is ignored"
#[test]
fn image_effect_asks_before_it_adds_the_preset_and_then_offers_to_enable_the_effects() {
    let mut first = first_instance();
    let scratch = Scratch::new("image-effect");
    let package = write_package(&scratch, "FromCli.sxie", "FromCli");
    let wrong = scratch.0.join("FromCli.txt");
    std::fs::copy(&package, &wrong).unwrap();
    // 1. Another extension is skipped: no question appears
    assert_eq!(
        second_launch(&first, &["-ImageEffect", &wrong.to_string_lossy()]),
        Some(0),
        "second launch exit code"
    );
    std::thread::sleep(Duration::from_millis(1500));
    assert!(
        first.client.inspect("dialog").is_err(),
        "a question opened for a .txt file"
    );
    // 2. The package asks the question of the original
    assert_eq!(
        second_launch(&first, &["-ImageEffect", &package]),
        Some(0),
        "second launch exit code"
    );
    wait_for_dialog(&mut first.client, "dialog", "s-com-01-message").unwrap();
    assert!(question_is(
        &mut first,
        "Do you want to add the image effect \"FromCli.sxie\"?"
    ));
    // 3. Yes adds the preset, and the effects are off in the default tasks, so the second question follows
    press_question(&mut first, "yes");
    wait_for(Duration::from_secs(20), "the enable question", || {
        question_is(
            &mut first,
            "Would you like to enable image effects?\n\nYou can later disable it from \"After capture tasks\" menu.",
        )
        .then_some(())
    })
    .unwrap();
    press_question(&mut first, "yes");
    // 4. The saved settings hold the preset and the AddImageEffects flag
    let config = first.personal_folder.join("ApplicationConfig.json");
    wait_for(
        Duration::from_secs(20),
        "the preset in the saved settings",
        || {
            let text = std::fs::read_to_string(&config).ok()?;
            (text.contains("FromCli") && text.contains("AddImageEffects")).then_some(())
        },
    )
    .unwrap();
    first.close();
}

/// Covers: [F-FX-05][FS-14-04] answering No to the first question adds nothing and asks nothing more
#[test]
fn image_effect_answered_no_adds_nothing() {
    let mut first = first_instance();
    let scratch = Scratch::new("image-effect-no");
    let package = write_package(&scratch, "Declined.sxie", "Declined");
    // 1. The question appears
    assert_eq!(
        second_launch(&first, &["-ImageEffect", &package]),
        Some(0),
        "second launch exit code"
    );
    wait_for_dialog(&mut first.client, "dialog", "s-com-01-message").unwrap();
    // 2. No closes it and nothing is saved
    press_question(&mut first, "no");
    std::thread::sleep(Duration::from_secs(3));
    assert!(
        first.client.inspect("dialog").is_err(),
        "a second question opened after No"
    );
    let config =
        std::fs::read_to_string(first.personal_folder.join("ApplicationConfig.json")).unwrap_or_default();
    assert!(!config.contains("Declined"), "the preset was added after No");
    first.close();
}
