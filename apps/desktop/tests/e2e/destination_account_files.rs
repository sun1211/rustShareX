//! Account file destinations on the real app (flow 10, F-DST-034, 035, 036) of `$TS` `destination-account-files.test.ts`:
//! MediaFire, Pushbullet and SendSpace are picked as the file destination, a small binary file `report.bin` is uploaded and
//! the case checks the request sequence that reached the service host (`mockProviders` sends it to the mock host as
//! `/__host/<host><path>`): each call of the service's protocol in order, with the credential it wants in a header where it
//! has one; the link is what the clipboard holds afterwards.
//!
//! The `$TS` table has three rows; each is its own test here. The settings are in the spelling of the Rust documents
//! (`UploadersConfig.json`, `ApplicationConfig.json`).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use sx_e2e_client::destinations::patch_uploaders;
use sx_e2e_client::harness::{trigger_job, when_idle};
use sx_e2e_client::service_hosts::{
    Call, body_reply, call, call_with, check_sequence, copy_link_after_upload, run_case, set_application,
    wait_for_link, write_input_file,
};
use sx_e2e_client::session::{FileSession, Session};

static APP: FileSession = OnceLock::new();

/// One row of the `$TS` table.
struct Case {
    /// The destination name of the file destination setting.
    destination: &'static str,
    /// The members of the uploaders document the service reads.
    config: Value,
    /// The scripted routes (`METHOD path`) and the body each answers with.
    routes: Vec<(&'static str, String)>,
    /// The requests the service must receive, in order, each with a header it must carry where it has one.
    sequence: Vec<Call>,
    /// The link that must be on the clipboard.
    link: &'static str,
}

/// Uploads `report.bin` to the case's service; checks the link on the clipboard and the calls the service received.
fn run(test: &str, case: &Case) {
    run_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        "destination_account_files",
        test,
        |s: &mut Session| {
            // 1. A small binary file, the link copied afterwards, no warnings
            when_idle(&mut s.client)?;
            let file = write_input_file(&s.personal_folder)?;
            set_application(
                &mut s.client,
                &[
                    ("ShowLargeFileSizeWarning", json!(0)),
                    ("ShowMultiUploadWarning", json!(false)),
                    ("DisableUpload", json!(false)),
                ],
            )?;
            copy_link_after_upload(&mut s.client)?;
            // 2. The scripted service host, the account and the destination
            for (route, body) in &case.routes {
                s.server.reply(route, body_reply(body));
            }
            patch_uploaders(&mut s.client, &case.config)?;
            set_application(
                &mut s.client,
                &[("DefaultTaskSettings.FileDestination", json!(case.destination))],
            )?;
            // 3. Upload the file and wait for the link
            trigger_job(
                &mut s.client,
                "jobs.run",
                json!({ "job": "FileUpload", "file": file.to_string_lossy() }),
            )?;
            when_idle(&mut s.client)?;
            wait_for_link(&mut s.client, &s.server, case.link, 15)?;
            // 4. The service saw each call of its protocol, in order, with the credential it wants
            check_sequence(&s.server, &case.sequence)
        },
    )
    .unwrap();
}

/// Covers: [F-DST-034] MediaFire: a session token is asked, the file is posted to the simple upload, the upload is polled, and the quick-key view link is copied
/// Ported: $TS destination-account-files.test.ts:43
#[test]
fn mediafire_gets_a_session_token_posts_the_file_polls_the_upload_and_copies_the_quick_key_link() {
    run(
        "mediafire",
        &Case {
            destination: "MediaFire",
            config: json!({
                "MediaFireUsername": "me@example.org", "MediaFirePassword": "pw", "MediaFirePath": "",
                "MediaFireUseLongLink": false
            }),
            routes: vec![
                (
                    "POST /__host/www.mediafire.com/api/user/get_session_token.php",
                    json!({ "response": {
                        "result": "Success", "session_token": "mf-session", "time": "123.4", "secret_key": 7
                    } })
                    .to_string(),
                ),
                (
                    "POST /__host/www.mediafire.com/api/upload/simple.php*",
                    json!({ "response": { "result": "Success", "doupload": { "result": 0, "key": "upkey" } } })
                        .to_string(),
                ),
                (
                    "POST /__host/www.mediafire.com/api/upload/poll_upload.php",
                    json!({ "response": { "result": "Success", "doupload": {
                        "result": 0, "status": 99, "quickkey": "qk1", "filename": "report.bin"
                    } } })
                    .to_string(),
                ),
            ],
            sequence: vec![
                call("POST /__host/www.mediafire.com/api/user/get_session_token.php"),
                call("POST /__host/www.mediafire.com/api/upload/simple.php"),
                call("POST /__host/www.mediafire.com/api/upload/poll_upload.php"),
            ],
            link: "http://www.mediafire.com/view/qk1",
        },
    );
}

/// Covers: [F-DST-035] Pushbullet: an upload request is made with the API key as basic authentication, the file is posted to the answered slot, a push is created with the same credential, and the push link is copied
/// Ported: $TS destination-account-files.test.ts:53
#[test]
fn pushbullet_requests_the_upload_posts_the_file_to_the_slot_then_pushes_it_and_copies_the_push_link() {
    run(
        "pushbullet",
        &Case {
            destination: "Pushbullet",
            config: json!({
                "PushbulletSettings": {
                    "UserAPIKey": "pbk", "DeviceList": [{ "Key": "dev1", "Name": "Phone" }], "SelectedDevice": 0
                }
            }),
            routes: vec![
                (
                    "POST /__host/api.pushbullet.com/v2/upload-request",
                    json!({
                        "file_type": "application/octet-stream", "file_url": "https://files.pb.example/f",
                        "upload_url": "https://up.pb.example/slot", "data": { "key": "k" }
                    })
                    .to_string(),
                ),
                ("POST /__host/up.pb.example/slot", String::new()),
                (
                    "POST /__host/api.pushbullet.com/v2/pushes",
                    json!({ "iden": "push1" }).to_string(),
                ),
            ],
            sequence: vec![
                // Basic base64("pbk:")
                call_with(
                    "POST /__host/api.pushbullet.com/v2/upload-request",
                    "authorization",
                    "Basic cGJrOg==",
                ),
                call("POST /__host/up.pb.example/slot"),
                call_with(
                    "POST /__host/api.pushbullet.com/v2/pushes",
                    "authorization",
                    "Basic cGJrOg==",
                ),
            ],
            link: "https://www.pushbullet.com/pushes?push_iden=push1",
        },
    );
}

/// Covers: [F-DST-036] SendSpace: an anonymous upload info is asked from the REST API, the file is posted to the answered upload URL, and the file page link is copied
/// Ported: $TS destination-account-files.test.ts:67
#[test]
fn sendspace_asks_the_anonymous_upload_info_then_posts_the_file_and_copies_the_file_page_link() {
    run(
        "sendspace",
        &Case {
            destination: "SendSpace",
            config: json!({ "SendSpaceAccountType": "Anonymous" }),
            routes: vec![
                (
                    "GET /__host/api.sendspace.com/rest/*",
                    "<result method=\"anonymous.uploadGetInfo\" status=\"ok\"><upload url=\"https://ss-up.example/up\" max_file_size=\"314572800\" upload_identifier=\"uid1\" extra_info=\"ex1\"/></result>".to_owned(),
                ),
                (
                    "POST /__host/ss-up.example/up",
                    "upload_status=ok\nfile_id=abc123\n".to_owned(),
                ),
            ],
            sequence: vec![
                call("GET /__host/api.sendspace.com/rest/"),
                call("POST /__host/ss-up.example/up"),
            ],
            link: "http://www.sendspace.com/file/abc123",
        },
    );
}
