//! Text destinations on the real app (flow 10, F-DST-010..018) of `$TS` `destination-text-hosts.test.ts`: each service is
//! picked as the text destination, the clipboard text is uploaded straight to it (no content window) and the case checks the
//! request that reached the service host (`mockProviders` sends it to the mock host as `/__host/<host><path>`): its method,
//! the text and the form fields or JSON members the service wants in the query or body, and a credential in a header. Where
//! the answer carries the link, the link is what the clipboard holds afterwards.
//!
//! The `$TS` table has nine rows; each is its own test here. The settings are in the spelling of the Rust documents
//! (`UploadersConfig.json`, `ApplicationConfig.json`).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use sx_e2e_client::destinations::patch_uploaders;
use sx_e2e_client::harness::{trigger_job, when_idle};
use sx_e2e_client::main_window::tasks_of;
use sx_e2e_client::service_hosts::{
    body_reply, copy_link_after_upload, decoded_request, header_of, run_case, set_application, wait_for_link,
    wait_for_request,
};
use sx_e2e_client::session::{FileSession, Session};

static APP: FileSession = OnceLock::new();

/// The text on the clipboard that every case uploads (`$TS` `TEXT`).
const TEXT: &str = "hello destination";

/// One row of the `$TS` table.
struct Case {
    /// The destination name of the text destination setting.
    destination: &'static str,
    /// The members of the uploaders document the service reads.
    config: Value,
    /// The scripted route (`METHOD path`) and its answer.
    route: &'static str,
    /// The scripted answer's body.
    answer: String,
    /// The path of the request at the mock host (its prefix).
    path: &'static str,
    /// The fragments the query or the body must hold (a `+` stands for a space in both the request and the fragment).
    contains: &'static [&'static str],
    /// A header the request must carry: lower-case name and a part of its value.
    header: Option<(&'static str, &'static str)>,
    /// The link that must be copied; `None` when the service's link is the page it redirects to (the mock cannot redirect).
    link: Option<&'static str>,
}

/// Uploads the clipboard text to the case's service; checks the request at the service host, the link on the clipboard
/// when the answer carries one, and that the task has a name.
fn run(test: &str, case: &Case) {
    run_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        "destination_text_hosts",
        test,
        |s: &mut Session| {
            // 1. Clipboard text goes straight to the destination (no content window) and the link is copied afterwards
            when_idle(&mut s.client)?;
            set_application(
                &mut s.client,
                &[
                    ("ShowClipboardContentViewer", json!(false)),
                    ("ShowLargeFileSizeWarning", json!(0)),
                ],
            )?;
            copy_link_after_upload(&mut s.client)?;
            // 2. The scripted service host, the service's configuration and the destination
            s.server.reply(case.route, body_reply(&case.answer));
            patch_uploaders(&mut s.client, &case.config)?;
            set_application(
                &mut s.client,
                &[("DefaultTaskSettings.TextDestination", json!(case.destination))],
            )?;
            // 3. Upload the clipboard text
            s.client
                .call("platform.fake.clipboard.write", json!({ "text": TEXT }))?;
            trigger_job(&mut s.client, "jobs.run", json!({ "job": "ClipboardUpload" }))?;
            // 4. The request arrived with the service's method, path, payload and credentials
            let request = wait_for_request(&s.server, case.path)?;
            assert_eq!(request.method, "POST", "the upload's method");
            // Form bodies are URL-encoded with "+" for spaces: compare in the decoded form
            let sent = decoded_request(&request);
            // Every expected fragment is in the query or body
            for part in case.contains {
                assert!(
                    sent.contains(&part.replace('+', " ")),
                    "`{part}` is not in the request {} {sent}",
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
            when_idle(&mut s.client)?;
            // 5. Where the answer carries the link it is copied; the task ends well either way
            if let Some(link) = case.link {
                wait_for_link(&mut s.client, &s.server, link, 5)?;
            }
            let tasks = tasks_of(&mut s.client)?;
            let named = tasks
                .last()
                .and_then(|t| t["name"].as_str())
                .is_some_and(|n| !n.is_empty());
            assert!(named, "the last task has no name: {tasks:?}");
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [F-DST-010] Paste2: the clipboard text is posted to the site's root with the `lang` form field
/// Ported: $TS destination-text-hosts.test.ts:38
#[test]
fn paste2_posts_the_text_with_the_lang_field() {
    run(
        "paste2",
        &Case {
            destination: "Paste2",
            config: json!({}),
            route: "POST /__host/paste2.org/",
            answer: "ok".to_owned(),
            path: "/__host/paste2.org/",
            contains: &[TEXT, "name=\"lang\""],
            header: None,
            link: None,
        },
    );
}

/// Covers: [F-DST-011] Slexy: the clipboard text is posted to the submit page with the `raw_paste` and `permissions` form fields
/// Ported: $TS destination-text-hosts.test.ts:39
#[test]
fn slexy_posts_the_text_with_the_raw_paste_and_permissions_fields() {
    run(
        "slexy",
        &Case {
            destination: "Slexy",
            config: json!({}),
            route: "POST /__host/slexy.org/index.php/submit",
            answer: "ok".to_owned(),
            path: "/__host/slexy.org/index.php/submit",
            contains: &[TEXT, "name=\"raw_paste\"", "name=\"permissions\""],
            header: None,
            link: None,
        },
    );
}

/// Covers: [F-DST-012] Paste.ee: the text is posted as JSON `sections` with the user key as `X-Auth-Token`, and the answered link is copied
/// Ported: $TS destination-text-hosts.test.ts:40
#[test]
fn paste_ee_posts_the_sections_with_the_auth_token_and_copies_the_answered_link() {
    run(
        "paste_ee",
        &Case {
            destination: "Paste_ee",
            config: json!({ "Paste_eeUserKey": "pe-key" }),
            route: "POST /__host/api.paste.ee/v1/pastes",
            answer: json!({ "link": "https://paste.ee/p/abc" }).to_string(),
            path: "/__host/api.paste.ee/v1/pastes",
            contains: &[TEXT, "\"sections\""],
            header: Some(("x-auth-token", "pe-key")),
            link: Some("https://paste.ee/p/abc"),
        },
    );
}

/// Covers: [F-DST-013] GitHub Gist: the text is posted as a public gist with the OAuth token, and the answered gist link is copied
/// Ported: $TS destination-text-hosts.test.ts:41
#[test]
fn gist_posts_a_public_gist_with_the_token_and_copies_the_answered_link() {
    run(
        "gist",
        &Case {
            destination: "Gist",
            config: json!({
                "GistOAuth2Info": {
                    "Client_ID": "cid", "Client_Secret": "sec",
                    "Token": { "access_token": "gh-token", "token_type": "bearer" }
                },
                "GistPublishPublic": true
            }),
            route: "POST /__host/api.github.com/gists",
            answer: json!({ "html_url": "https://gist.github.com/u/1" }).to_string(),
            path: "/__host/api.github.com/gists",
            contains: &[TEXT, "\"public\":true"],
            header: Some(("authorization", "token gh-token")),
            link: Some("https://gist.github.com/u/1"),
        },
    );
}

/// Covers: [F-DST-014] Upaste: the text is posted with the `privacy` form field and the user key as `Authorization`, and the answered link is copied
/// Ported: $TS destination-text-hosts.test.ts:42
#[test]
fn upaste_posts_the_text_with_the_privacy_field_and_the_user_key_and_copies_the_answered_link() {
    run(
        "upaste",
        &Case {
            destination: "Upaste",
            config: json!({ "UpasteUserKey": "up-key", "UpasteIsPublic": true }),
            route: "POST /__host/upaste.me/api/v2/paste",
            answer: json!({ "status": "success", "paste": { "link": "https://upaste.me/abc" } }).to_string(),
            path: "/__host/upaste.me/api/v2/paste",
            contains: &[TEXT, "name=\"privacy\""],
            header: Some(("authorization", "up-key")),
            link: Some("https://upaste.me/abc"),
        },
    );
}

/// Covers: [F-DST-015] Hastebin: the text is posted to the custom domain's `documents` route, and the link is the domain plus the answered key
/// Ported: $TS destination-text-hosts.test.ts:43
#[test]
fn hastebin_posts_the_text_to_the_custom_domain_and_copies_the_domain_with_the_answered_key() {
    run(
        "hastebin",
        &Case {
            destination: "Hastebin",
            config: json!({
                "HastebinCustomDomain": "https://haste.example.org", "HastebinSyntaxHighlighting": ""
            }),
            route: "POST /__host/haste.example.org/documents",
            answer: json!({ "key": "kkk" }).to_string(),
            path: "/__host/haste.example.org/documents",
            contains: &[TEXT],
            header: None,
            link: Some("https://haste.example.org/kkk"),
        },
    );
}

/// Covers: [F-DST-016] OneTimeSecret: the text is posted as the `secret` form field with basic authentication, and the link is the secret page of the answered key
/// Ported: $TS destination-text-hosts.test.ts:44
#[test]
fn onetimesecret_posts_the_secret_with_basic_authentication_and_copies_the_secret_page_link() {
    run(
        "onetimesecret",
        &Case {
            destination: "OneTimeSecret",
            config: json!({ "OneTimeSecretAPIUsername": "me@example.org", "OneTimeSecretAPIKey": "otk" }),
            route: "POST /__host/onetimesecret.com/api/v1/share",
            answer: json!({ "secret_key": "sk1" }).to_string(),
            path: "/__host/onetimesecret.com/api/v1/share",
            contains: &[TEXT, "name=\"secret\""],
            // Basic base64("me@example.org:otk")
            header: Some(("authorization", "Basic bWVAZXhhbXBsZS5vcmc6b3Rr")),
            link: Some("https://onetimesecret.com/secret/sk1"),
        },
    );
}

/// Covers: [F-DST-017] Pastie: the text is posted as `paste[body]` with `paste[restricted]=1` for a private paste
/// Ported: $TS destination-text-hosts.test.ts:45
#[test]
fn pastie_posts_the_body_and_restricted_form_fields_for_a_private_paste() {
    run(
        "pastie",
        &Case {
            destination: "Pastie",
            config: json!({ "PastieIsPublic": false }),
            route: "POST /__host/pastie.org/pastes",
            answer: "ok".to_owned(),
            path: "/__host/pastie.org/pastes",
            contains: &["paste[body]=hello+destination", "paste[restricted]=1"],
            header: None,
            link: None,
        },
    );
}

/// Covers: [F-DST-018] PrivateBin: the text is posted as an encrypted v2 paste with the one-week expiry and the `X-Requested-With` header
/// Ported: $TS destination-text-hosts.test.ts:46
#[test]
fn privatebin_posts_an_encrypted_v2_paste_with_the_one_week_expiry_and_the_json_request_header() {
    run(
        "privatebin",
        &Case {
            destination: "PrivateBin",
            config: json!({
                "PrivateBinSettings": {
                    "CustomUrl": "https://bin.example.org/", "Expiration": "W1", "Format": "PlainText",
                    "BurnAfterReading": false, "PastePassword": "", "Username": "", "Password": ""
                }
            }),
            route: "POST /__host/bin.example.org/",
            answer: json!({ "status": 0, "id": "pid", "url": "/?pid", "deletetoken": "d" }).to_string(),
            path: "/__host/bin.example.org/",
            contains: &["\"v\":2", "\"ct\"", "\"expire\":\"1week\""],
            header: Some(("x-requested-with", "JSONHttpRequest")),
            link: None,
        },
    );
}
