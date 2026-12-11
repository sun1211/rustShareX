//! Self-hosted and account file destinations on the real app (flow 10, F-DST-032, 033, 042, 043, 047) of `$TS`
//! `destination-hosted-files.test.ts`: each service is picked as the file destination, a small binary file `report.bin` is
//! uploaded and the case checks the whole request sequence that reached the service host (`mockProviders` sends it to the
//! mock host as `/__host/<host><path>`): each call of the service's protocol in order, with the credential it wants in a
//! header; the link the service answered is what the clipboard holds afterwards.
//!
//! The `$TS` table has five rows; each is its own test here. The settings are in the spelling of the Rust documents
//! (`UploadersConfig.json`, `ApplicationConfig.json`).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use sx_e2e_client::destinations::patch_uploaders;
use sx_e2e_client::harness::{trigger_job, when_idle};
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::service_hosts::{
    Call, body_reply, call, call_with, check_sequence, copy_link_after_upload, header_reply, run_case,
    set_application, wait_for_link, write_input_file,
};
use sx_e2e_client::session::{FileSession, Session};

static APP: FileSession = OnceLock::new();

/// One row of the `$TS` table.
struct Case {
    /// The destination name of the file destination setting.
    destination: &'static str,
    /// The members of the uploaders document the service reads.
    config: Value,
    /// The scripted routes (`METHOD path`) and their answers.
    routes: Vec<(&'static str, MockReply)>,
    /// The requests the service must receive, in order, each with a header it must carry.
    sequence: Vec<Call>,
    /// The link the service answered, which must be on the clipboard.
    link: &'static str,
}

/// Uploads `report.bin` to the case's service; checks the link on the clipboard and the calls the service received.
fn run(test: &str, case: &Case) {
    run_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        "destination_hosted_files",
        test,
        |s: &mut Session| {
            // 1. A small binary file (a text file would go to the text destination), the link copied afterwards, no warnings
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
            // 2. The scripted service host, the service's configuration and the destination
            for (route, reply) in &case.routes {
                s.server.reply(route, reply.clone());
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

/// Covers: [F-DST-032] ownCloud: the file is put to the WebDAV path with basic authentication, a share is created with the OCS header, and the answered share URL is copied
/// Ported: $TS destination-hosted-files.test.ts:50
#[test]
fn owncloud_puts_the_file_with_basic_authentication_then_creates_the_share_and_copies_its_url() {
    run(
        "owncloud",
        &Case {
            destination: "OwnCloud",
            config: json!({
                "OwnCloudHost": "https://cloud.example.org", "OwnCloudUsername": "me", "OwnCloudPassword": "pw",
                "OwnCloudPath": "/Shots", "OwnCloudCreateShare": true, "OwnCloudDirectLink": false,
                "OwnCloudUsePreviewLinks": false, "OwnCloudAutoExpire": false
            }),
            routes: vec![
                (
                    "PUT /__host/cloud.example.org/remote.php/webdav/Shots/report.bin",
                    body_reply(""),
                ),
                (
                    "POST /__host/cloud.example.org/ocs/v1.php/apps/files_sharing/api/v1/shares*",
                    body_reply(
                        &json!({ "ocs": {
                            "meta": { "status": "ok", "statuscode": 100 },
                            "data": { "url": "https://cloud.example.org/s/tok" }
                        } })
                        .to_string(),
                    ),
                ),
            ],
            sequence: vec![
                // Basic base64("me:pw")
                call_with(
                    "PUT /__host/cloud.example.org/remote.php/webdav/Shots/report.bin",
                    "authorization",
                    "Basic bWU6cHc=",
                ),
                call_with(
                    "POST /__host/cloud.example.org/ocs/v1.php/apps/files_sharing/api/v1/shares",
                    "ocs-apirequest",
                    "true",
                ),
            ],
            link: "https://cloud.example.org/s/tok",
        },
    );
}

/// Covers: [F-DST-033] Immich: the file is posted to `api/assets` with the API key header, and the link is the photo page of the answered asset id
/// Ported: $TS destination-hosted-files.test.ts:60
#[test]
fn immich_posts_the_asset_with_the_api_key_and_copies_the_photo_page_of_the_asset_id() {
    run(
        "immich",
        &Case {
            destination: "Immich",
            config: json!({
                "ImmichURL": "https://photos.example.org", "ImmichAPIKey": "imk", "ImmichAutoCreateShareableLink": false
            }),
            routes: vec![(
                "POST /__host/photos.example.org/api/assets*",
                body_reply(&json!({ "id": "asset-1" }).to_string()),
            )],
            sequence: vec![call_with(
                "POST /__host/photos.example.org/api/assets",
                "x-api-key",
                "imk",
            )],
            link: "https://photos.example.org/photos/asset-1",
        },
    );
}

/// Covers: [F-DST-042] Seafile: the upload link is asked with the token, the file is posted to it, the shared link is created, and its `Location` is copied
/// Ported: $TS destination-hosted-files.test.ts:67
#[test]
fn seafile_asks_the_upload_link_posts_the_file_then_creates_the_shared_link_and_copies_its_location() {
    run(
        "seafile",
        &Case {
            destination: "Seafile",
            config: json!({
                "SeafileAPIURL": "https://sea.example.org/api2", "SeafileAuthToken": "tok", "SeafileRepoID": "repo1",
                "SeafilePath": "/", "SeafileCreateShareableURL": true, "SeafileCreateShareableURLRaw": false,
                "SeafileIsLibraryEncrypted": false
            }),
            routes: vec![
                (
                    "GET /__host/sea.example.org/api2/repos/repo1/upload-link/*",
                    body_reply("\"https://sea.example.org/seafhttp/upload-api/abc\""),
                ),
                (
                    "POST /__host/sea.example.org/seafhttp/upload-api/abc*",
                    body_reply("\"id1\""),
                ),
                (
                    "PUT /__host/sea.example.org/api2/repos/repo1/file/shared-link/",
                    header_reply("", "Location", "https://sea.example.org/f/shared1/"),
                ),
            ],
            sequence: vec![
                call_with(
                    "GET /__host/sea.example.org/api2/repos/repo1/upload-link/",
                    "authorization",
                    "Token tok",
                ),
                call("POST /__host/sea.example.org/seafhttp/upload-api/abc"),
                call("PUT /__host/sea.example.org/api2/repos/repo1/file/shared-link/"),
            ],
            link: "https://sea.example.org/f/shared1/",
        },
    );
}

/// Covers: [F-DST-043] Streamable: the video is posted with basic authentication, its status is polled by shortcode, and the answered page URL is copied
/// Ported: $TS destination-hosted-files.test.ts:78
#[test]
fn streamable_posts_the_video_with_basic_authentication_then_polls_the_shortcode_and_copies_the_page_url() {
    run(
        "streamable",
        &Case {
            destination: "Streamable",
            config: json!({
                "StreamableUsername": "me@example.org", "StreamablePassword": "pw", "StreamableUseDirectURL": false
            }),
            routes: vec![
                (
                    "POST /__host/api.streamable.com/upload*",
                    body_reply(&json!({ "shortcode": "sc1" }).to_string()),
                ),
                (
                    "GET /__host/api.streamable.com/videos/sc1",
                    body_reply(&json!({ "status": 2, "url": "https://streamable.com/sc1" }).to_string()),
                ),
            ],
            sequence: vec![
                // Basic base64("me@example.org:pw")
                call_with(
                    "POST /__host/api.streamable.com/upload",
                    "authorization",
                    "Basic bWVAZXhhbXBsZS5vcmc6cHc=",
                ),
                call("GET /__host/api.streamable.com/videos/sc1"),
            ],
            link: "https://streamable.com/sc1",
        },
    );
}

/// Covers: [F-DST-047] Plik: the upload is created with the API token, the file is posted with the upload token, and the file URL is copied
/// Ported: $TS destination-hosted-files.test.ts:88
#[test]
fn plik_creates_the_upload_with_the_api_token_then_posts_the_file_with_the_upload_token_and_copies_the_file_url()
 {
    run(
        "plik",
        &Case {
            destination: "Plik",
            config: json!({ "PlikSettings": { "URL": "https://plik.example.org", "APIKey": "plk" } }),
            routes: vec![
                (
                    "POST /__host/plik.example.org/upload",
                    body_reply(
                        &json!({
                            "id": "up1", "uploadToken": "utok",
                            "files": { "0": { "id": "f1", "fileName": "report.bin" } }
                        })
                        .to_string(),
                    ),
                ),
                (
                    "POST /__host/plik.example.org/file/up1/f1/report.bin",
                    body_reply("{}"),
                ),
            ],
            sequence: vec![
                call_with("POST /__host/plik.example.org/upload", "x-pliktoken", "plk"),
                call_with(
                    "POST /__host/plik.example.org/file/up1/f1/report.bin",
                    "x-uploadtoken",
                    "utok",
                ),
            ],
            link: "https://plik.example.org/file/up1/f1/report.bin",
        },
    );
}
