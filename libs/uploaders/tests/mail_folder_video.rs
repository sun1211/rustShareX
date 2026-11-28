//! `$TS` `destinations/mail-folder-video.test.ts` ported: email, shared folder and YouTube.
//!
//! Original: `Email.cs`, `SharedFolderUploader.cs`, `YouTube.cs`. Ported from:
//! `$TS packages/core/test/uploaders/destinations/mail-folder-video.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;
use std::sync::Mutex;

use common::{FakeMailer, FakePrompts, Harness, iso_at, ok};
use serde_json::{Value, json};
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::ports::{EmailDetails, LocalFiles, PortError, Ports, VideoDetails};
use sx_uploaders::destinations::services::shared_folder::{self, LocalhostAccount};
use sx_uploaders::destinations::{Action, Uploaded, entries};
use sx_uploaders::types::MapConfig;

const BASE_EMAIL: &[(&str, &str)] = &[
    ("EmailSmtpServer", "smtp.example.com"),
    ("EmailSmtpPort", "587"),
    ("EmailFrom", "me@example.com"),
    ("EmailPassword", "pw"),
    ("EmailRememberLastTo", "true"),
    ("EmailLastTo", "last@example.com"),
    ("EmailDefaultSubject", "Subj"),
    ("EmailDefaultBody", "Body"),
];

/// The settings of the email tests plus `extra`.
fn email_config(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let mut pairs = BASE_EMAIL.to_vec();
    pairs.extend_from_slice(extra);
    pairs
}

/// Runs a registered file destination by its id.
fn upload(h: &Harness, id: &str, ports: Ports<'_>, name: &str, data: &[u8]) -> Uploaded {
    let entry = entries().into_iter().find(|e| e.id == id).unwrap();
    // Only file destinations can be run with bytes
    let Action::File(run) = entry.action else {
        panic!("{id} is not a file destination");
    };
    h.run_with(ports, |env| run(env, name, data))
}

mod email {
    use super::*;

    /// Covers: [F-DST-050]
    #[test]
    fn automatic_send_mails_the_configured_recipient_with_the_file_attached_and_expects_no_url() {
        // Scenario: automaticSend with a recipient; STARTTLS on 587
        let mailer = FakeMailer::new(None);
        let h = Harness::new(
            vec![],
            &email_config(&[
                ("EmailAutomaticSend", "true"),
                ("EmailAutomaticSendTo", "you@example.com"),
            ]),
        );
        let ports = Ports {
            mail: Some(&mailer),
            ..Ports::default()
        };
        let result = upload(&h, "file:Email", ports, "shot.png", b"PIXELS").unwrap();
        let sent = mailer.sent.lock().unwrap();
        let (mail, server) = &sent[0];
        assert_eq!(
            [
                mail.from.as_str(),
                mail.to.as_str(),
                mail.subject.as_str(),
                mail.text.as_str()
            ],
            ["me@example.com", "you@example.com", "Subj", "Body"]
        );
        assert_eq!(mail.attachment, Some(("shot.png".to_owned(), b"PIXELS".to_vec())));
        assert_eq!(
            (
                server.host.as_str(),
                server.port,
                server.username.as_str(),
                server.password.as_str(),
                server.secure.as_str()
            ),
            ("smtp.example.com", 587, "me@example.com", "pw", "starttls")
        );
        assert_eq!(
            (result.is_url_expected, result.errors.count(), result.is_success),
            (false, 0, true)
        );
    }

    /// Covers: [F-DST-050]
    #[test]
    fn the_email_window_supplies_recipient_subject_and_body_pre_filled_with_the_last_recipient_and_the_recipient_is_remembered()
     {
        // Scenario: window answers; saved config gets EmailLastTo; port 465 uses TLS
        let mailer = FakeMailer::new(None);
        let prompts = FakePrompts {
            email: Some(Some(EmailDetails {
                to: "new@example.com".into(),
                subject: "S2".into(),
                body: "B2".into(),
            })),
            ..FakePrompts::default()
        };
        let h = Harness::new(vec![], &email_config(&[("EmailSmtpPort", "465")]));
        let ports = Ports {
            mail: Some(&mailer),
            prompts: Some(&prompts),
            ..Ports::default()
        };
        upload(&h, "file:Email", ports, "a.png", b"X").unwrap();
        assert_eq!(
            *prompts.asked.lock().unwrap(),
            ["email last@example.com|Subj|Body"]
        );
        let sent = mailer.sent.lock().unwrap();
        assert_eq!(
            (
                sent[0].0.to.as_str(),
                sent[0].0.subject.as_str(),
                sent[0].0.text.as_str(),
                sent[0].1.secure.as_str()
            ),
            ("new@example.com", "S2", "B2", "tls")
        );
        assert_eq!(h.saved("EmailLastTo").as_deref(), Some("new@example.com"));
    }

    /// Covers: [F-DST-050]
    #[test]
    fn closing_the_window_stops_the_task_no_window_or_no_sender_are_reported_a_send_failure_is_an_error_text()
    {
        // Scenario: the three ways the mail step stops
        // Assert the error text of each
        // Scenario: window cancelled; no window API; no mail sender; SMTP error
        let mailer = FakeMailer::new(None);
        let closed = FakePrompts {
            email: Some(None),
            ..FakePrompts::default()
        };
        let h = Harness::new(vec![], BASE_EMAIL);
        let ports = Ports {
            mail: Some(&mailer),
            prompts: Some(&closed),
            ..Ports::default()
        };
        assert!(upload(&h, "file:Email", ports, "a.png", b"X").is_err());
        let ports = Ports {
            mail: Some(&mailer),
            ..Ports::default()
        };
        let no_window = upload(&h, "file:Email", ports, "a.png", b"X").unwrap();
        assert_eq!(no_window.errors.to_text(), "The email window is not available.");
        let auto = Harness::new(
            vec![],
            &email_config(&[("EmailAutomaticSend", "true"), ("EmailAutomaticSendTo", "a@b.c")]),
        );
        let no_mail = upload(&auto, "file:Email", Ports::default(), "a.png", b"X").unwrap();
        assert_eq!(
            no_mail.errors.to_text(),
            "Email is not available on this platform."
        );
        let failing = FakeMailer::new(Some("535 Authentication failed"));
        let ports = Ports {
            mail: Some(&failing),
            ..Ports::default()
        };
        let failed = upload(&auto, "file:Email", ports, "a.png", b"X").unwrap();
        assert_eq!(failed.errors.to_text(), "535 Authentication failed");
    }

    /// Covers: [F-DST-050]
    #[test]
    fn is_configured_with_server_port_sender_and_password() {
        // Scenario: default then complete
        let entry = entries().into_iter().find(|e| e.id == "file:Email").unwrap();
        assert!(!(entry.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
        assert!((entry.check)(
            &MapConfig::from_pairs(BASE_EMAIL),
            &ApiKeys::default()
        ));
    }
}

/// A file system that keeps written files, or fails with a text.
struct MemoryFiles {
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    fail_with: Option<String>,
}

impl LocalFiles for MemoryFiles {
    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), PortError> {
        // A scripted failure stands in for a permission error
        if let Some(text) = &self.fail_with {
            return Err(PortError::new(text));
        }
        self.files.lock().unwrap().insert(path.to_owned(), data.to_vec());
        Ok(())
    }
}

/// An account rooted at `/srv/www`, changed by `f`.
fn folder(f: impl FnOnce(&mut LocalhostAccount)) -> LocalhostAccount {
    let mut a = LocalhostAccount::new("/srv/www");
    f(&mut a);
    a
}

mod shared_folder_tests {
    use super::*;

    /// Covers: [F-DST-049]
    #[test]
    fn file_addresses_follow_the_uri_absolute_uri_form_for_drive_unc_and_posix_paths() {
        // Scenario: each path style, with a space
        assert_eq!(
            [
                shared_folder::file_uri("C:\\Inetpub\\www root"),
                shared_folder::file_uri("\\\\server\\share\\a"),
                shared_folder::file_uri("/srv/my www"),
            ],
            [
                "file:///C:/Inetpub/www%20root",
                "file://server/share/a",
                "file:///srv/my%20www"
            ]
        );
    }

    /// Covers: [F-DST-049]
    #[test]
    fn the_local_path_is_root_plus_sub_folder_plus_file_the_address_uses_the_web_home_the_port_and_the_encoded_names()
     {
        // Scenario: local paths and web home addresses
        // Assert the encoded forms
        // Scenario: no home (file address), home with port and folder, deprecated @ home, no extension
        let h = Harness::new(vec![], &[]);
        h.run(|env| {
            let path = |a: &LocalhostAccount, n: &str| shared_folder::localhost_path(a, env, n);
            let uri = |a: &LocalhostAccount, n: &str| shared_folder::localhost_uri_path(a, env, n);
            assert_eq!(
                path(&folder(|a| a.sub_folder_path = "shots/%y".into()), "a.png"),
                "/srv/www/shots/2023/a.png"
            );
            assert_eq!(path(&folder(|a| a.root.clear()), "a.png"), "");
            assert_eq!(
                uri(&folder(|a| a.sub_folder_path = "shots".into()), "my shot.png"),
                "file:///srv/www/shots/my%20shot.png"
            );
            let home = |f: fn(&mut LocalhostAccount)| {
                folder(|a| {
                    a.http_home_path = "https://intranet.example.com/pics".into();
                    a.sub_folder_path = "2023".into();
                    a.remote_protocol = "https".into();
                    a.port = 8080;
                    f(a);
                })
            };
            assert_eq!(
                uri(&home(|_| {}), "a.png"),
                "https://intranet.example.com/pics:8080/2023/a.png"
            );
            let at = home(|a| {
                a.http_home_path = "@intranet.example.com/pics".into();
                a.port = 80;
            });
            assert_eq!(uri(&at, "a.png"), "https://intranet.example.com/pics/a.png");
            assert_eq!(
                uri(
                    &home(|a| {
                        a.no_extension = true;
                        a.port = 80;
                    }),
                    "a.png"
                ),
                "https://intranet.example.com/pics/2023/a"
            );
            assert_eq!(
                shared_folder::localhost_http_home(&folder(|a| a.http_home_path = "@x/y".into()), env),
                ("x/y".to_owned(), false)
            );
            assert_eq!(uri(&folder(|a| a.root.clear()), "a.png"), "");
        });
    }

    /// Covers: [F-DST-049]
    #[test]
    fn copies_the_file_over_an_existing_one_and_returns_the_address_a_write_failure_is_an_error_text() {
        // Scenario: an existing target file and a write failure
        // Assert the copy and the error text
        // Scenario: memory file system; replace; failure; no file system
        let fs = MemoryFiles {
            files: Mutex::new(BTreeMap::new()),
            fail_with: None,
        };
        let list = Value::Array(vec![
            json!({ "Name": "A", "LocalhostRoot": "/srv/www", "SubFolderPath": "shots" }),
        ])
        .to_string();
        let h = Harness::new(vec![], &[("LocalhostAccountList", list.as_str())]);
        let ports = Ports {
            files: Some(&fs),
            ..Ports::default()
        };
        let first = upload(&h, "file:SharedFolder", ports, "a.png", b"ONE").unwrap();
        upload(&h, "file:SharedFolder", ports, "a.png", b"TWO").unwrap();
        assert_eq!(fs.files.lock().unwrap()["/srv/www/shots/a.png"], b"TWO");
        assert_eq!(first.url.as_deref(), Some("file:///srv/www/shots/a.png"));
        let broken = MemoryFiles {
            files: Mutex::new(BTreeMap::new()),
            fail_with: Some("EACCES: permission denied".into()),
        };
        let ports = Ports {
            files: Some(&broken),
            ..Ports::default()
        };
        let failed = upload(&h, "file:SharedFolder", ports, "a.png", b"X").unwrap();
        assert_eq!(failed.errors.to_text(), "EACCES: permission denied");
        let none = upload(&h, "file:SharedFolder", Ports::default(), "a.png", b"X").unwrap();
        assert_eq!(
            none.errors.to_text(),
            "Shared folders are not available on this platform."
        );
    }

    /// Covers: [F-DST-049]
    #[test]
    fn the_account_depends_on_the_kind_of_data_the_destination_needs_the_selected_file_account() {
        // Scenario: image/text/file indexes
        let list = Value::Array(
            ["A", "B", "C"]
                .iter()
                .map(|n| json!({ "Name": n, "LocalhostRoot": "/srv/www" }))
                .collect(),
        )
        .to_string();
        let config = MapConfig::from_pairs(&[
            ("LocalhostAccountList", list.as_str()),
            ("LocalhostSelectedImages", "2"),
            ("LocalhostSelectedText", "1"),
            ("LocalhostSelectedFiles", "0"),
        ]);
        let entry = entries()
            .into_iter()
            .find(|e| e.id == "file:SharedFolder")
            .unwrap();
        assert!(!(entry.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
        assert!((entry.check)(&config, &ApiKeys::default()));
        assert_eq!(
            [
                shared_folder::account_index(&config, Some("image"), None),
                shared_folder::account_index(&config, Some("text"), None),
                shared_folder::account_index(&config, Some("file"), None),
                shared_folder::account_index(&config, Some("image"), Some(9)),
            ],
            [2, 1, 0, 0]
        );
    }
}

mod youtube {
    use super::*;

    /// The connected account's settings; the token expires `expire` ms from the fixed clock.
    fn connected(expire: i64, extra: &[(&'static str, String)]) -> Vec<(&'static str, String)> {
        let mut pairs = vec![
            ("YouTubeOAuth2Info.Client_ID", "C".to_owned()),
            ("YouTubeOAuth2Info.Client_Secret", "S".to_owned()),
            ("YouTubeOAuth2Info.Token.access_token", "AT".to_owned()),
            ("YouTubeOAuth2Info.Token.refresh_token", "RT".to_owned()),
            ("YouTubeOAuth2Info.Token.expires_in", "3600".to_owned()),
            ("YouTubeOAuth2Info.Token.ExpireDate", iso_at(expire)),
            ("YouTubePrivacyType", "Unlisted".to_owned()),
        ];
        pairs.extend_from_slice(extra);
        pairs
    }

    /// A harness over `answers` with the account settings.
    fn harness(answers: Vec<common::Answer>, pairs: &[(&'static str, String)]) -> Harness {
        let borrowed: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
        Harness::new(answers, &borrowed)
    }

    fn uploaded() -> common::Answer {
        ok(json!({ "id": "VID", "status": { "uploadStatus": "uploaded" } }).to_string())
    }

    /// Covers: [F-DST-048]
    #[test]
    fn uploads_multipart_related_with_the_title_from_the_file_name_and_the_default_privacy_the_address_is_the_watch_page_or_the_short_link()
     {
        // Scenario: both link forms
        let h = harness(vec![uploaded()], &connected(3_600_000, &[]));
        let result = upload(&h, "file:YouTube", Ports::default(), "my clip.mp4", b"VIDEO").unwrap();
        let sent = h.script.sent();
        assert_eq!(
            sent[0].url,
            "https://www.googleapis.com/upload/youtube/v3/videos?part=id,snippet,status"
        );
        assert_eq!(sent[0].header("Authorization"), Some("Bearer AT"));
        assert!(
            sent[0]
                .header("Content-Type")
                .unwrap()
                .starts_with("multipart/related; boundary=")
        );
        assert!(sent[0].body().contains(
            r#"{"snippet":{"title":"my clip","description":""},"status":{"privacyStatus":"Unlisted"}}"#
        ));
        assert_eq!(result.url.as_deref(), Some("https://www.youtube.com/watch?v=VID"));
        let short = harness(
            vec![uploaded()],
            &connected(3_600_000, &[("YouTubeUseShortenedLink", "true".to_owned())]),
        );
        let result = upload(&short, "file:YouTube", Ports::default(), "c.mp4", b"V").unwrap();
        assert_eq!(result.url.as_deref(), Some("https://youtu.be/VID"));
    }

    /// Covers: [F-DST-048]
    #[test]
    fn the_options_window_can_change_title_description_and_privacy_or_cancel_the_upload() {
        // Scenario: dialog on; answered; cancelled
        let dialog = [("YouTubeShowDialog", "true".to_owned())];
        let answering = FakePrompts {
            video: Some(Some(VideoDetails {
                title: "c!".into(),
                description: "desc".into(),
                visibility: "Private".into(),
            })),
            ..FakePrompts::default()
        };
        let h = harness(vec![uploaded()], &connected(3_600_000, &dialog));
        let ports = Ports {
            prompts: Some(&answering),
            ..Ports::default()
        };
        upload(&h, "file:YouTube", ports, "c.mp4", b"V").unwrap();
        assert!(h.script.sent()[0].body().contains(
            r#"{"snippet":{"title":"c!","description":"desc"},"status":{"privacyStatus":"Private"}}"#
        ));
        assert_eq!(*answering.asked.lock().unwrap(), ["video c|Unlisted"]);
        let closed = FakePrompts {
            video: Some(None),
            ..FakePrompts::default()
        };
        let c = harness(vec![uploaded()], &connected(3_600_000, &dialog));
        let ports = Ports {
            prompts: Some(&closed),
            ..Ports::default()
        };
        assert!(upload(&c, "file:YouTube", ports, "c.mp4", b"V").is_err());
        assert_eq!(c.script.sent().len(), 0);
    }

    /// Covers: [F-DST-048]
    #[test]
    fn youtubes_failed_and_rejected_statuses_become_errors_an_expired_token_is_refreshed_first_a_missing_login_explains_itself()
     {
        // Scenario: failed and rejected statuses and an expired token
        // Assert the errors and the refresh
        // Scenario: each status; refresh; no account
        let failed = harness(
            vec![ok(
                json!({ "id": "V", "status": { "uploadStatus": "failed", "failureReason": "conversion" } })
                    .to_string(),
            )],
            &connected(3_600_000, &[]),
        );
        let result = upload(&failed, "file:YouTube", Ports::default(), "c.mp4", b"V").unwrap();
        assert_eq!(result.errors.to_text(), "Upload failed: conversion");
        let rejected = harness(
            vec![ok(json!({ "id": "V", "status": { "uploadStatus": "rejected", "rejectionReason": "duplicate" } }).to_string())],
            &connected(3_600_000, &[]),
        );
        let result = upload(&rejected, "file:YouTube", Ports::default(), "c.mp4", b"V").unwrap();
        assert_eq!(result.errors.to_text(), "Upload rejected: duplicate");
        let refreshing = harness(
            vec![
                ok(json!({ "access_token": "NEW", "expires_in": 3600 }).to_string()),
                uploaded(),
            ],
            &connected(-1000, &[]),
        );
        upload(&refreshing, "file:YouTube", Ports::default(), "c.mp4", b"V").unwrap();
        assert_eq!(
            refreshing.script.sent()[0].url,
            "https://oauth2.googleapis.com/token"
        );
        assert_eq!(
            refreshing
                .saved("YouTubeOAuth2Info.Token.access_token")
                .as_deref(),
            Some("NEW")
        );
        let none = Harness::new(vec![], &[]);
        let result = upload(&none, "file:YouTube", Ports::default(), "c.mp4", b"V").unwrap();
        assert_eq!(result.errors.to_text(), "Login is required.");
        let entry = entries().into_iter().find(|e| e.id == "file:YouTube").unwrap();
        assert!(!(entry.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
    }
}
