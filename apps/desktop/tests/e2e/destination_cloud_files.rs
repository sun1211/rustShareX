//! Cloud file destinations on the real app (flow 10, F-DST-023, 026, 029, 030, 031) of `$TS`
//! `destination-cloud-files.test.ts`: each service is picked as the file destination, a small binary file `report.bin` is
//! uploaded with an already connected account and the case checks the request sequence that reached the service host
//! (`mockProviders` sends it to the mock host as `/__host/<host><path>`): each call of the service's protocol in order, with
//! the credential it wants in a header; the link is what the clipboard holds afterwards.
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
    Call, body_reply, call, call_with, check_sequence, copy_link_after_upload, in_one_hour, run_case,
    set_application, status_reply, wait_for_link, write_input_file,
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
    /// The link that must be on the clipboard.
    link: &'static str,
}

/// A connected OAuth 2 account whose token is valid for an hour (`$TS` `account(token)`).
fn account(token: &str) -> Value {
    json!({
        "Client_ID": "cid", "Client_Secret": "csec",
        "Token": {
            "access_token": token, "refresh_token": "r", "expires_in": 3600, "token_type": "Bearer",
            "ExpireDate": in_one_hour()
        }
    })
}

/// Uploads `report.bin` to the case's service with a connected account; checks the link on the clipboard and the calls the
/// service received.
fn run(test: &str, case: &Case) {
    run_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        "destination_cloud_files",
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
            // 2. The scripted service host, the connected account and the destination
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

/// Covers: [F-DST-023] OneDrive: an upload session is created with the bearer token, the file is put to the session URL, the share link is created with the bearer token, and its web URL is copied
/// Ported: $TS destination-cloud-files.test.ts:51
#[test]
fn onedrive_creates_the_upload_session_puts_the_file_then_creates_the_share_link_and_copies_it() {
    run(
        "onedrive",
        &Case {
            destination: "OneDrive",
            config: json!({
                "OneDriveV2OAuth2Info": account("od-token"),
                "OneDriveAutoCreateShareableLink": true, "OneDriveUseDirectLink": false
            }),
            routes: vec![
                (
                    "POST /__host/graph.microsoft.com/v1.0/me/drive/root:/report.bin:/createUploadSession",
                    body_reply(&json!({ "uploadUrl": "https://upload.od.example/session1" }).to_string()),
                ),
                (
                    "PUT /__host/upload.od.example/session1",
                    status_reply(
                        201,
                        &json!({ "id": "item1", "webUrl": "https://1drv.ms/page" }).to_string(),
                    ),
                ),
                (
                    "POST /__host/graph.microsoft.com/v1.0/me/drive/items/item1/createLink",
                    body_reply(&json!({ "link": { "webUrl": "https://1drv.ms/u/shared" } }).to_string()),
                ),
            ],
            sequence: vec![
                call_with(
                    "POST /__host/graph.microsoft.com/v1.0/me/drive/root:/report.bin:/createUploadSession",
                    "authorization",
                    "Bearer od-token",
                ),
                call("PUT /__host/upload.od.example/session1"),
                call_with(
                    "POST /__host/graph.microsoft.com/v1.0/me/drive/items/item1/createLink",
                    "authorization",
                    "Bearer od-token",
                ),
            ],
            link: "https://1drv.ms/u/shared",
        },
    );
}

/// Covers: [F-DST-026] Box: the file is posted to the upload host with the bearer token, the shared link is set on the answered file id, and its URL is copied
/// Ported: $TS destination-cloud-files.test.ts:66
#[test]
fn box_posts_the_file_with_the_bearer_token_then_shares_the_answered_file_and_copies_the_link() {
    run(
        "box",
        &Case {
            destination: "Box",
            config: json!({
                "BoxOAuth2Info": account("box-token"), "BoxShare": true, "BoxShareAccessLevel": "Open",
                "BoxSelectedFolder": { "id": "0", "name": "Root" }
            }),
            routes: vec![
                (
                    "POST /__host/upload.box.com/api/2.0/files/content*",
                    body_reply(
                        &json!({ "entries": [{ "id": "file9", "parent": { "id": "0" } }] }).to_string(),
                    ),
                ),
                (
                    "PUT /__host/api.box.com/2.0/files/file9",
                    body_reply(&json!({ "shared_link": { "url": "https://app.box.com/s/abc" } }).to_string()),
                ),
            ],
            sequence: vec![
                call_with(
                    "POST /__host/upload.box.com/api/2.0/files/content",
                    "authorization",
                    "Bearer box-token",
                ),
                call_with(
                    "PUT /__host/api.box.com/2.0/files/file9",
                    "authorization",
                    "Bearer box-token",
                ),
            ],
            link: "https://app.box.com/s/abc",
        },
    );
}

/// Covers: [F-DST-029] Google Cloud Storage: the object is posted to the bucket's upload route with the bearer token, and the link is the bucket's public URL of the object
/// Ported: $TS destination-cloud-files.test.ts:76
#[test]
fn google_cloud_storage_posts_the_object_with_the_bearer_token_and_copies_the_public_object_url() {
    run(
        "google_cloud_storage",
        &Case {
            destination: "GoogleCloudStorage",
            config: json!({
                "GoogleCloudStorageOAuth2Info": account("gcs-token"), "GoogleCloudStorageBucket": "my-bucket",
                "GoogleCloudStorageDomain": "", "GoogleCloudStorageObjectPrefix": ""
            }),
            routes: vec![(
                "POST /__host/www.googleapis.com/upload/storage/v1/b/my-bucket/o*",
                body_reply(&json!({ "name": "report.bin" }).to_string()),
            )],
            sequence: vec![call_with(
                "POST /__host/www.googleapis.com/upload/storage/v1/b/my-bucket/o",
                "authorization",
                "Bearer gcs-token",
            )],
            link: "https://storage.googleapis.com/my-bucket/report.bin",
        },
    );
}

/// Covers: [F-DST-030] Azure Storage: the blob is put with a SharedKey signature made from the base64 account key, and the link is the blob's URL
/// Ported: $TS destination-cloud-files.test.ts:83
#[test]
fn azure_storage_puts_the_blob_signed_with_the_shared_key_and_copies_the_blob_url() {
    run(
        "azure_storage",
        &Case {
            destination: "AzureStorage",
            // The account key is base64("e2e-azure-key"): the request is signed with it (SharedKey)
            config: json!({
                "AzureStorageAccountName": "acct", "AzureStorageAccountAccessKey": "ZTJlLWF6dXJlLWtleQ==",
                "AzureStorageContainer": "shots", "AzureStorageEnvironment": "blob.core.windows.net",
                "AzureStorageUploadPath": ""
            }),
            routes: vec![(
                "PUT /__host/acct.blob.core.windows.net/shots/report.bin",
                status_reply(201, ""),
            )],
            sequence: vec![call_with(
                "PUT /__host/acct.blob.core.windows.net/shots/report.bin",
                "authorization",
                "SharedKey acct:",
            )],
            link: "https://acct.blob.core.windows.net/shots/report.bin",
        },
    );
}

/// Covers: [F-DST-031] Backblaze B2: the account is authorized with basic authentication, the bucket is looked up, an upload URL is asked, the file is posted with the upload token, and the download URL's file link is copied
/// Ported: $TS destination-cloud-files.test.ts:91
#[test]
fn backblaze_b2_authorizes_looks_up_the_bucket_asks_the_upload_url_posts_the_file_and_copies_the_download_link()
 {
    run(
        "backblaze_b2",
        &Case {
            destination: "BackblazeB2",
            config: json!({
                "B2ApplicationKeyId": "keyid", "B2ApplicationKey": "appkey", "B2BucketName": "bucket1",
                "B2UploadPath": "", "B2UseCustomUrl": false
            }),
            routes: vec![
                (
                    "GET /__host/api.backblazeb2.com/b2api/v1/b2_authorize_account",
                    body_reply(
                        &json!({
                            "accountId": "acc", "apiUrl": "https://api001.b2.example",
                            "authorizationToken": "auth-tok", "downloadUrl": "https://f001.b2.example"
                        })
                        .to_string(),
                    ),
                ),
                (
                    "POST /__host/api001.b2.example/b2api/v1/b2_list_buckets",
                    body_reply(
                        &json!({ "buckets": [{ "bucketName": "bucket1", "bucketId": "bid1" }] }).to_string(),
                    ),
                ),
                (
                    "POST /__host/api001.b2.example/b2api/v1/b2_get_upload_url",
                    body_reply(
                        &json!({
                            "bucketId": "bid1", "uploadUrl": "https://pod.b2.example/upload/1",
                            "authorizationToken": "up-tok"
                        })
                        .to_string(),
                    ),
                ),
                (
                    "POST /__host/pod.b2.example/upload/1",
                    body_reply(&json!({ "fileName": "report.bin" }).to_string()),
                ),
            ],
            sequence: vec![
                // Basic base64("keyid:appkey")
                call_with(
                    "GET /__host/api.backblazeb2.com/b2api/v1/b2_authorize_account",
                    "authorization",
                    "Basic a2V5aWQ6YXBwa2V5",
                ),
                call_with(
                    "POST /__host/api001.b2.example/b2api/v1/b2_list_buckets",
                    "authorization",
                    "auth-tok",
                ),
                call_with(
                    "POST /__host/api001.b2.example/b2api/v1/b2_get_upload_url",
                    "authorization",
                    "auth-tok",
                ),
                call_with("POST /__host/pod.b2.example/upload/1", "authorization", "up-tok"),
            ],
            link: "https://f001.b2.example/file/bucket1/report.bin",
        },
    );
}
