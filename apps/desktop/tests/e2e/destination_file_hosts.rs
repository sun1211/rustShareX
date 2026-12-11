//! Simple file destinations on the real app (flow 10, F-DST-025, 037..041, 044..046) of `$TS`
//! `destination-file-hosts.test.ts`: each service is picked as the file destination, a small binary file `report.bin` is
//! uploaded and the case checks the request that reached the service host (`mockProviders` sends it to the mock host as
//! `/__host/<host><path>`): its method, the `name=value` arguments in the query or the multipart form, a credential in a
//! header and the file's name; the link the service answered is what the clipboard holds afterwards.
//!
//! The `$TS` table has nine rows; each is its own test here. The settings are in the spelling of the Rust documents
//! (`UploadersConfig.json`, `ApplicationConfig.json`).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use sx_e2e_client::destinations::patch_uploaders;
use sx_e2e_client::harness::{trigger_job, when_idle};
use sx_e2e_client::service_hosts::{
    body_reply, copy_link_after_upload, has_arg, header_of, multipart_file_name, run_case, set_application,
    wait_for_link, wait_for_request, write_input_file,
};
use sx_e2e_client::session::{FileSession, Session};

static APP: FileSession = OnceLock::new();

/// One row of the `$TS` table.
struct Case {
    /// The destination name of the file destination setting.
    destination: &'static str,
    /// The members of the uploaders document the service reads.
    config: Value,
    /// The scripted route (`METHOD path`) and its answer.
    route: &'static str,
    /// The scripted answer's body.
    answer: String,
    /// The method the service is called with.
    method: &'static str,
    /// The path of the request at the mock host (its prefix).
    path: &'static str,
    /// The `name=value` arguments (query parameter or form field) and the bare fragments (a part header) the request holds.
    contains: &'static [&'static str],
    /// A header the request must carry: lower-case name and a part of its value.
    header: Option<(&'static str, &'static str)>,
    /// The link the service answered, which must be on the clipboard.
    link: &'static str,
}

/// Uploads `report.bin` to the case's service; checks the request at the service host and the link on the clipboard.
fn run(test: &str, case: &Case) {
    run_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        "destination_file_hosts",
        test,
        |s: &mut Session| {
            // 1. A small file to upload, the link copied afterwards and no warnings in the way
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
            s.server.reply(case.route, body_reply(&case.answer));
            patch_uploaders(&mut s.client, &case.config)?;
            set_application(
                &mut s.client,
                &[("DefaultTaskSettings.FileDestination", json!(case.destination))],
            )?;
            // 3. Upload the file
            trigger_job(
                &mut s.client,
                "jobs.run",
                json!({ "job": "FileUpload", "file": file.to_string_lossy() }),
            )?;
            // 4. The request arrived with the service's method, path, parameters and credentials
            let request = wait_for_request(&s.server, case.path)?;
            assert_eq!(request.method, case.method, "the upload's method");
            // Every expected `name=value` is a query parameter or a multipart form field (the service chooses; the value is the same)
            for part in case.contains {
                assert!(
                    has_arg(&request.url, &request.body, part),
                    "{part} is neither in the query {} nor a form field",
                    request.url
                );
            }
            // A credential the service wants in a header
            if let Some((name, value)) = case.header {
                let got = header_of(&request, name);
                assert!(
                    got.contains(value),
                    "header {name} is `{got}`, expected it to contain `{value}`"
                );
            }
            // 5. The file's name is what the service received (a body without a multipart part has none), and the link it answered is copied
            assert_eq!(
                multipart_file_name(&request.body).unwrap_or_else(|| "report.bin".to_owned()),
                "report.bin",
                "the file's name"
            );
            when_idle(&mut s.client)?;
            wait_for_link(&mut s.client, &s.server, case.link, 5)
        },
    )
    .unwrap();
}

/// Covers: [F-DST-025] puush: the file is posted to `api/up` with the API key as `k`, and the link is the second field of the answer
/// Ported: $TS destination-file-hosts.test.ts:50
#[test]
fn puush_posts_the_file_with_the_api_key_and_copies_the_answered_link() {
    run(
        "puush",
        &Case {
            destination: "Puush",
            config: json!({ "PuushAPIKey": "pk1" }),
            route: "POST /__host/puush.me/api/up",
            answer: "0,http://puush.me/abc,1,2".to_owned(),
            method: "POST",
            path: "/__host/puush.me/api/up",
            contains: &["k=pk1"],
            header: None,
            link: "http://puush.me/abc",
        },
    );
}

/// Covers: [F-DST-037] Hostr (Localhostr): the file is posted to `file` with basic authentication, and the answered `href` is copied
/// Ported: $TS destination-file-hosts.test.ts:51
#[test]
fn hostr_posts_the_file_with_basic_authentication_and_copies_the_answered_href() {
    run(
        "hostr",
        &Case {
            destination: "Localhostr",
            config: json!({
                "LocalhostrEmail": "me@example.org", "LocalhostrPassword": "pw", "LocalhostrDirectURL": false
            }),
            route: "POST /__host/api.hostr.co/file",
            answer: json!({ "id": "h1", "name": "report.bin", "href": "https://hostr.co/h1" }).to_string(),
            method: "POST",
            path: "/__host/api.hostr.co/file",
            contains: &[],
            // Basic base64("me@example.org:pw")
            header: Some(("authorization", "Basic bWVAZXhhbXBsZS5vcmc6cHc=")),
            link: "https://hostr.co/h1",
        },
    );
}

/// Covers: [F-DST-038] Lambda: the file is put to `api/upload` with the API key as `api_key`, and the link is the upload URL plus the answered path
/// Ported: $TS destination-file-hosts.test.ts:52
#[test]
fn lambda_puts_the_file_with_the_api_key_and_copies_the_upload_url_with_the_answered_path() {
    run(
        "lambda",
        &Case {
            destination: "Lambda",
            config: json!({ "LambdaSettings": { "UserAPIKey": "lk", "UploadURL": "https://lbda.net/" } }),
            route: "PUT /__host/lbda.net/api/upload*",
            answer: json!({ "url": "f/abc" }).to_string(),
            method: "PUT",
            path: "/__host/lbda.net/api/upload",
            contains: &["api_key=lk"],
            header: None,
            link: "https://lbda.net/f/abc",
        },
    );
}

/// Covers: [F-DST-039] img.fish: the file is posted to `up` with the ID length and the API key as `X-API-Key`, and the answered link is copied
/// Ported: $TS destination-file-hosts.test.ts:53
#[test]
fn imgfish_posts_the_file_with_the_id_length_and_the_api_key_header_and_copies_the_answered_link() {
    run(
        "imgfish",
        &Case {
            destination: "ImgFish",
            config: json!({ "ImgFishSettings": { "APIKey": "ik", "FileIDLength": 10 } }),
            route: "POST /__host/img.fish/up*",
            answer: json!({ "link": "https://img.fish/abc", "destroy": "https://img.fish/d/abc" })
                .to_string(),
            method: "POST",
            path: "/__host/img.fish/up",
            contains: &["length=10"],
            header: Some(("x-api-key", "ik")),
            link: "https://img.fish/abc",
        },
    );
}

/// Covers: [F-DST-040] Pomf: the file is posted to the configured upload URL as `files[]`, and the link is the result URL plus the answered file
/// Ported: $TS destination-file-hosts.test.ts:54
#[test]
fn pomf_posts_the_file_as_files_and_copies_the_result_url_with_the_answered_file() {
    run(
        "pomf",
        &Case {
            destination: "Pomf",
            config: json!({
                "PomfUploader": {
                    "UploadURL": "https://pomf.example.org/upload.php", "ResultURL": "https://cdn.example.org"
                }
            }),
            route: "POST /__host/pomf.example.org/upload.php",
            answer: json!({ "success": true, "files": [{ "url": "abc.txt" }] }).to_string(),
            method: "POST",
            path: "/__host/pomf.example.org/upload.php",
            contains: &["name=\"files[]\""],
            header: None,
            link: "https://cdn.example.org/abc.txt",
        },
    );
}

/// Covers: [F-DST-041] Uguu: the file is posted to `upload.php` as `files[]` with `output=text`, and the answered text is copied
/// Ported: $TS destination-file-hosts.test.ts:55
#[test]
fn uguu_posts_the_file_as_files_with_the_text_output_and_copies_the_answered_text() {
    run(
        "uguu",
        &Case {
            destination: "Uguu",
            config: json!({}),
            route: "POST /__host/uguu.se/upload.php*",
            answer: "https://a.uguu.se/abc.txt".to_owned(),
            method: "POST",
            path: "/__host/uguu.se/upload.php",
            contains: &["output=text", "name=\"files[]\""],
            header: None,
            link: "https://a.uguu.se/abc.txt",
        },
    );
}

/// Covers: [F-DST-044] s-ul.eu: the file is posted with the API key and `wizard=true`, and the link is built from the answered protocol, domain, name and extension
/// Ported: $TS destination-file-hosts.test.ts:56
#[test]
fn sul_posts_the_file_with_the_api_key_and_wizard_and_copies_the_link_built_from_the_answer() {
    run(
        "sul",
        &Case {
            destination: "Sul",
            config: json!({ "SulAPIKey": "sk" }),
            route: "POST /__host/s-ul.eu/api/v1/upload*",
            answer:
                json!({ "protocol": "https://", "domain": "s-ul.eu", "filename": "ab", "extension": ".txt" })
                    .to_string(),
            method: "POST",
            path: "/__host/s-ul.eu/api/v1/upload",
            contains: &["key=sk", "wizard=true"],
            header: None,
            link: "https://s-ul.eu/ab.txt",
        },
    );
}

/// Covers: [F-DST-045] LobFile (Lithiio): the file is posted to `api/v3/upload` with the API key as `api_key`, and the answered URL is copied
/// Ported: $TS destination-file-hosts.test.ts:57
#[test]
fn lobfile_posts_the_file_with_the_api_key_and_copies_the_answered_url() {
    run(
        "lobfile",
        &Case {
            destination: "Lithiio",
            config: json!({ "LithiioSettings": { "UserAPIKey": "lbk" } }),
            route: "POST /__host/lobfile.com/api/v3/upload*",
            answer: json!({ "Success": true, "URL": "https://lobfile.com/f/1" }).to_string(),
            method: "POST",
            path: "/__host/lobfile.com/api/v3/upload",
            contains: &["api_key=lbk"],
            header: None,
            link: "https://lobfile.com/f/1",
        },
    );
}

/// Covers: [F-DST-046] transfer.sh: the file is posted to the site's root as `file`, and the answered link is copied
/// Ported: $TS destination-file-hosts.test.ts:58
#[test]
fn transfersh_posts_the_file_as_file_and_copies_the_answered_link() {
    run(
        "transfersh",
        &Case {
            destination: "Transfersh",
            config: json!({}),
            route: "POST /__host/transfer.sh/",
            answer: "https://transfer.sh/abc/report.bin\n".to_owned(),
            method: "POST",
            path: "/__host/transfer.sh/",
            contains: &["name=\"file\""],
            header: None,
            link: "https://transfer.sh/abc/report.bin",
        },
    );
}
