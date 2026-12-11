//! Image destinations on the real app (flow 10, F-DST-003..006) of `$TS` `destination-image-hosts.test.ts`: each service is
//! picked as the image destination, a full-screen capture is saved and uploaded, and the case checks the request that
//! reached the service host (`mockProviders` sends it to the mock host as `/__host/<host><path>`): its method, the picture
//! under the service's form field with the fixed name `shot.png`, and the query or form arguments the service wants. The
//! link the service answered is what the clipboard holds afterwards.
//!
//! The `$TS` table has four rows; each is its own test here. The settings are in the spelling of the Rust documents
//! (`UploadersConfig.json`, `ApplicationConfig.json`), and the capture job names its after-capture tasks itself because the
//! jobs feature runs with the schema's default task settings, not the document's (as `uploads.rs` does).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use sx_e2e_client::destinations::patch_uploaders;
use sx_e2e_client::harness::when_idle;
use sx_e2e_client::pipeline::{capture_with, configure_pipeline};
use sx_e2e_client::service_hosts::{
    body_reply, copy_link_after_upload, has_arg, latin1, multipart_file_name, run_case, set_application,
    wait_for_link, wait_for_request,
};
use sx_e2e_client::session::{FileSession, Session};

static APP: FileSession = OnceLock::new();

/// One row of the `$TS` table.
struct Case {
    /// The destination name of the image destination setting.
    destination: &'static str,
    /// The members of the uploaders document the service reads.
    config: Value,
    /// The scripted routes (`METHOD path` and answer), in the order the service calls them.
    routes: Vec<(&'static str, String)>,
    /// The upload request: its path at the mock host, its form field and the `name=value` fragments of its query or form.
    upload_path: &'static str,
    /// The form field the picture is sent under.
    field: &'static str,
    /// The `name=value` fragments the query or the form must hold.
    contains: &'static [&'static str],
    /// The link the service answered, which must be on the clipboard.
    link: &'static str,
}

/// The OAuth 1 account of the Flickr and Photobucket rows (`$TS` `OAUTH1`, in the document's spelling).
fn oauth1() -> Value {
    json!({
        "Description": "e2e", "OAuthVersion": "OAuth1", "ConsumerKey": "ck", "ConsumerSecret": "cs",
        "SignatureMethod": "HMAC_SHA1", "UserToken": "ut", "UserSecret": "us"
    })
}

/// A full-screen capture, saved as `shot.png` and uploaded to the case's service; checks the request at the service host and
/// the link on the clipboard.
fn run(test: &str, case: &Case) {
    run_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        "destination_image_hosts",
        test,
        |s: &mut Session| {
            // 1. Uploads on and unasked, the capture saved under a fixed name, the link copied afterwards
            when_idle(&mut s.client)?;
            set_application(
                &mut s.client,
                &[
                    ("ShowLargeFileSizeWarning", json!(0)),
                    ("DisableUpload", json!(false)),
                ],
            )?;
            configure_pipeline(&mut s.client, &s.personal_folder, &json!({}))?;
            copy_link_after_upload(&mut s.client)?;
            // 2. The scripted service host, the service's configuration and the destination
            for (route, answer) in &case.routes {
                s.server.reply(route, body_reply(answer));
            }
            patch_uploaders(&mut s.client, &case.config)?;
            set_application(
                &mut s.client,
                &[("DefaultTaskSettings.ImageDestination", json!(case.destination))],
            )?;
            // 3. Capture the screen: saved, then uploaded
            capture_with(&mut s.client, "SaveImageToFile, UploadImageToHost")?;
            // 4. The upload request: the picture under the service's form field, its parameters in the query or the form
            let request = wait_for_request(&s.server, case.upload_path)?;
            assert_eq!(request.method, "POST", "the upload's method");
            assert_eq!(
                multipart_file_name(&request.body).as_deref(),
                Some("shot.png"),
                "the picture's name"
            );
            assert!(
                latin1(&request.body).contains(&format!("name=\"{}\"", case.field)),
                "no form field {} in the body",
                case.field
            );
            // Every parameter is in the query, or a form field with that value
            for part in case.contains {
                assert!(
                    has_arg(&request.url, &request.body, part),
                    "{part} is neither in the query {} nor a form field",
                    request.url
                );
            }
            // 5. The link the service answered is what the user gets
            when_idle(&mut s.client)?;
            wait_for_link(&mut s.client, &s.server, case.link, 5)
        },
    )
    .unwrap();
}

/// Covers: [F-DST-003] Flickr: the upload carries the photo field, `shot.png`, the OAuth and title parameters, and the largest size's link is copied
/// Ported: $TS destination-image-hosts.test.ts:42
#[test]
fn flickr_uploads_the_photo_with_oauth_and_title_and_copies_the_largest_size_link() {
    run(
        "flickr",
        &Case {
            destination: "Flickr",
            config: json!({
                "FlickrOAuthInfo": oauth1(),
                "FlickrSettings": { "DirectLink": true, "Title": "My shot" }
            }),
            routes: vec![
                (
                    "POST /__host/up.flickr.com/services/upload/*",
                    r#"<rsp stat="ok"><photoid>42</photoid></rsp>"#.to_owned(),
                ),
                (
                    "GET /__host/api.flickr.com/services/rest*",
                    json!({ "sizes": { "size": [
                        { "source": "https://farm.example/small.png", "url": "https://flickr.com/s" },
                        { "source": "https://farm.example/big.png", "url": "https://flickr.com/b" }
                    ] } })
                    .to_string(),
                ),
            ],
            upload_path: "/__host/up.flickr.com/services/upload/",
            field: "photo",
            contains: &["oauth_consumer_key=ck", "oauth_token=ut", "title=My shot"],
            link: "https://farm.example/big.png",
        },
    );
}

/// Covers: [F-DST-004] Photobucket: the upload carries the uploadfile field, the album id, `type=image` and the OAuth key, and the image link is copied
/// Ported: $TS destination-image-hosts.test.ts:50
#[test]
fn photobucket_uploads_to_the_account_subdomain_with_album_and_type_and_copies_the_image_link() {
    run(
        "photobucket",
        &Case {
            destination: "Photobucket",
            config: json!({
                "PhotobucketOAuthInfo": oauth1(),
                "PhotobucketAccountInfo": {
                    "Subdomain": "api1.pb.example.org", "AlbumList": ["album1"], "ActiveAlbumID": 0
                }
            }),
            routes: vec![(
                "POST /__host/api1.pb.example.org/album/!/upload*",
                "<response><status>OK</status><content><url>https://pb.example.org/i.png</url><thumb>https://pb.example.org/t.png</thumb></content></response>".to_owned(),
            )],
            upload_path: "/__host/api1.pb.example.org/album/!/upload",
            field: "uploadfile",
            contains: &["id=album1", "type=image", "oauth_consumer_key=ck"],
            link: "https://pb.example.org/i.png",
        },
    );
}

/// Covers: [F-DST-005] Chevereto: the upload carries the source field, `key=chk` and `format=json`, and the direct image link is copied
/// Ported: $TS destination-image-hosts.test.ts:55
#[test]
fn chevereto_uploads_the_source_with_key_and_format_and_copies_the_direct_image_link() {
    run(
        "chevereto",
        &Case {
            destination: "Chevereto",
            config: json!({
                "CheveretoUploader": { "UploadURL": "https://chev.example.org/api/1/upload", "APIKey": "chk" },
                "CheveretoDirectURL": true
            }),
            routes: vec![(
                "POST /__host/chev.example.org/api/1/upload*",
                json!({ "image": { "url": "https://chev.example.org/i.png", "url_viewer": "https://chev.example.org/v/i" } })
                    .to_string(),
            )],
            upload_path: "/__host/chev.example.org/api/1/upload",
            field: "source",
            contains: &["key=chk", "format=json"],
            link: "https://chev.example.org/i.png",
        },
    );
}

/// Covers: [F-DST-006] vgy.me: the upload carries the file field and `userkey=vk`, and the image link is copied
/// Ported: $TS destination-image-hosts.test.ts:60
#[test]
fn vgyme_uploads_the_file_with_the_user_key_and_copies_the_image_link() {
    run(
        "vgyme",
        &Case {
            destination: "Vgyme",
            config: json!({ "VgymeUserKey": "vk" }),
            routes: vec![(
                "POST /__host/vgy.me/upload*",
                json!({ "error": false, "image": "https://i.vgy.me/abc.png", "delete": "https://vgy.me/d" })
                    .to_string(),
            )],
            upload_path: "/__host/vgy.me/upload",
            field: "file",
            contains: &["userkey=vk"],
            link: "https://i.vgy.me/abc.png",
        },
    );
}
