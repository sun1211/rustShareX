//! `$TS` `destinations/sharing.test.ts` ported: the URL sharing services (browser pages, email, Pushbullet).
//!
//! Original: `URLSharingServices/*.cs`. Ported from: `$TS packages/core/test/uploaders/destinations/sharing.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::sync::Mutex;

use common::{FakeMailer, FakePrompts, Harness, ok};
use serde_json::json;
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::ports::{EmailDetails, Ports};
use sx_uploaders::destinations::services::sharing;
use sx_uploaders::destinations::{Action, Uploaded, entries};
use sx_uploaders::types::MapConfig;

const URL: &str = "https://example.com/a b/ü?x=1&y=2#f";
const ENCODED: &str = "https%3A%2F%2Fexample.com%2Fa%20b%2F%C3%BC%3Fx%3D1%26y%3D2%23f";

/// Runs a registered sharing service by its id over `ports`.
fn share(h: &Harness, id: &str, ports: Ports<'_>) -> Uploaded {
    let entry = entries().into_iter().find(|e| e.id == id).unwrap();
    // Only URL destinations can be run with an address
    let Action::Url(run) = entry.action else {
        panic!("{id} is not a URL destination");
    };
    h.run_with(ports, |env| run(env, URL))
}

mod template_services {
    use super::*;

    /// Covers: [F-DST-067]
    #[test]
    fn the_address_is_fully_percent_encoded_upper_case_hex_utf_8_into_the_template_also_when_the_template_uses_it_twice()
     {
        // Scenario: spaces, unicode and reserved characters
        let template = |name: &str| sharing::TEMPLATES.iter().find(|(n, _)| *n == name).unwrap().1;
        assert_eq!(
            sharing::share_page_url(template("Facebook"), URL),
            format!("https://www.facebook.com/sharer/sharer.php?u={ENCODED}")
        );
        assert_eq!(
            sharing::share_page_url(template("Pinterest"), URL),
            format!("https://pinterest.com/pin/create/button/?url={ENCODED}&media={ENCODED}")
        );
        assert_eq!(
            sharing::share_page_url(template("BingVisualSearch"), "https://x/y.png"),
            "https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:https%3A%2F%2Fx%2Fy.png"
        );
    }

    /// Covers: [F-DST-068]
    #[test]
    fn opens_the_page_through_the_host_and_returns_the_shared_address_without_expecting_a_url() {
        // Scenario: one opened address
        let opened = Mutex::new(Vec::<String>::new());
        let open = |url: &str| opened.lock().unwrap().push(url.to_owned());
        let h = Harness::new(vec![], &[]);
        let result = share(
            &h,
            "sharing:Reddit",
            Ports {
                open_url: Some(&open),
                ..Ports::default()
            },
        )
        .unwrap();
        assert_eq!(
            *opened.lock().unwrap(),
            vec![format!("https://www.reddit.com/submit?url={ENCODED}")]
        );
        assert_eq!(
            (result.url.as_deref(), result.is_url_expected),
            (Some(URL), false)
        );
    }

    /// Covers: [F-DST-066]
    #[test]
    fn every_service_is_registered_under_its_id_the_https_forms_replace_the_originals_http_where_supported() {
        // Scenario: ids and templates
        let ids: Vec<&str> = entries()
            .into_iter()
            .map(|e| e.id)
            .filter(|id| id.starts_with("sharing:"))
            .collect();
        assert_eq!(
            ids,
            [
                "sharing:Email",
                "sharing:Facebook",
                "sharing:Reddit",
                "sharing:Pinterest",
                "sharing:Tumblr",
                "sharing:LinkedIn",
                "sharing:StumbleUpon",
                "sharing:Delicious",
                "sharing:VK",
                "sharing:GoogleImageSearch",
                "sharing:BingVisualSearch",
                "sharing:Pushbullet",
            ]
        );
        let plain: Vec<&str> = sharing::TEMPLATES
            .iter()
            .filter(|(_, t)| t.starts_with("http://"))
            .map(|(n, _)| *n)
            .collect();
        assert_eq!(plain, ["StumbleUpon"]);
        let facebook = entries()
            .into_iter()
            .find(|e| e.id == "sharing:Facebook")
            .unwrap();
        assert!((facebook.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
    }

    /// Each registered service opens its own page: (id, service, page with `X` for the encoded address).
    const PAGES: &[(&str, &str, &str)] = &[
        (
            "F-DST-067",
            "Facebook",
            "https://www.facebook.com/sharer/sharer.php?u=X",
        ),
        ("F-DST-068", "Reddit", "https://www.reddit.com/submit?url=X"),
        (
            "F-DST-069",
            "Pinterest",
            "https://pinterest.com/pin/create/button/?url=X&media=X",
        ),
        ("F-DST-070", "Tumblr", "https://www.tumblr.com/share?v=3&u=X"),
        (
            "F-DST-071",
            "LinkedIn",
            "https://www.linkedin.com/shareArticle?url=X",
        ),
        (
            "F-DST-072",
            "StumbleUpon",
            "http://www.stumbleupon.com/submit?url=X",
        ),
        ("F-DST-073", "Delicious", "https://delicious.com/save?v=5&url=X"),
        ("F-DST-074", "VK", "https://vk.com/share.php?url=X"),
        (
            "F-DST-076",
            "GoogleImageSearch",
            "https://lens.google.com/uploadbyurl?url=X",
        ),
        (
            "F-DST-077",
            "BingVisualSearch",
            "https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:X",
        ),
    ];

    /// Covers: [F-DST-069], [F-DST-070], [F-DST-071], [F-DST-072], [F-DST-073], [F-DST-074], [F-DST-076], [F-DST-077]
    #[test]
    fn each_service_opens_its_page_with_the_encoded_address() {
        // Scenario: the registered entry (not the raw template) shares one address
        for (id, name, page) in PAGES {
            let opened = Mutex::new(Vec::<String>::new());
            let open = |url: &str| opened.lock().unwrap().push(url.to_owned());
            let h = Harness::new(vec![], &[]);
            share(
                &h,
                &format!("sharing:{name}"),
                Ports {
                    open_url: Some(&open),
                    ..Ports::default()
                },
            )
            .unwrap();
            assert_eq!(
                *opened.lock().unwrap(),
                vec![page.replace('X', ENCODED)],
                "[{id}] {name}"
            );
        }
    }
}

mod silent_completion {
    use super::*;

    /// Covers: [F-UP-18]
    #[test]
    fn every_sharing_service_finishes_silently_the_shared_address_comes_back_with_no_error_and_no_new_address_expected()
     {
        // Scenario: each browser service over a host that opens pages
        let open = |_: &str| {};
        // Browser sharing services only; mail and Pushbullet have their own tests
        for entry in entries().into_iter().filter(|e| {
            e.id.starts_with("sharing:") && e.id != "sharing:Email" && e.id != "sharing:Pushbullet"
        }) {
            let h = Harness::new(vec![], &[]);
            let result = share(
                &h,
                entry.id,
                Ports {
                    open_url: Some(&open),
                    ..Ports::default()
                },
            )
            .unwrap();
            assert_eq!(
                (
                    result.url.as_deref(),
                    result.errors.count(),
                    result.is_url_expected,
                    h.script.sent().len()
                ),
                (Some(URL), 0, false, 0),
                "{}",
                entry.id
            );
        }
        // A host with no browser reports it instead of failing silently
        let h = Harness::new(vec![], &[]);
        let result = share(&h, "sharing:Reddit", Ports::default()).unwrap();
        assert_eq!(
            result.errors.to_text(),
            "Opening a browser is not available on this platform."
        );
    }
}

mod email_sharing {
    use super::*;

    const CONFIGURED: &[(&str, &str)] = &[
        ("EmailSmtpServer", "smtp.example.com"),
        ("EmailSmtpPort", "587"),
        ("EmailFrom", "me@example.com"),
        ("EmailPassword", "pw"),
        ("EmailDefaultSubject", "Subj"),
        ("EmailDefaultBody", "Ignored body"),
    ];

    /// The settings plus extra pairs.
    fn with(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
        let mut pairs = CONFIGURED.to_vec();
        pairs.extend_from_slice(extra);
        pairs
    }

    /// Covers: [F-DST-066]
    #[test]
    fn automatic_send_mails_the_address_as_the_body_the_window_pre_fills_the_body_with_the_address_and_remembers_the_recipient()
     {
        // Scenario: automatic send and the pre-filled window
        // Assert the mail and the remembered recipient
        // Scenario: both paths; the window's answer replaces the automatic recipient
        let mailer = FakeMailer::new(None);
        let h = Harness::new(
            vec![],
            &with(&[
                ("EmailAutomaticSend", "true"),
                ("EmailAutomaticSendTo", "you@example.com"),
            ]),
        );
        let result = share(
            &h,
            "sharing:Email",
            Ports {
                mail: Some(&mailer),
                ..Ports::default()
            },
        )
        .unwrap();
        let sent = mailer.sent.lock().unwrap();
        assert_eq!(
            (
                sent[0].0.to.as_str(),
                sent[0].0.subject.as_str(),
                sent[0].0.text.as_str()
            ),
            ("you@example.com", "Subj", URL)
        );
        assert_eq!((result.is_url_expected, result.errors.count()), (false, 0));
        let window = FakeMailer::new(None);
        let prompts = FakePrompts {
            email: Some(Some(EmailDetails {
                to: "typed@example.com".into(),
                subject: "S".into(),
                body: "B".into(),
            })),
            ..FakePrompts::default()
        };
        let b = Harness::new(
            vec![],
            &with(&[
                ("EmailRememberLastTo", "true"),
                ("EmailLastTo", "last@example.com"),
            ]),
        );
        share(
            &b,
            "sharing:Email",
            Ports {
                mail: Some(&window),
                prompts: Some(&prompts),
                ..Ports::default()
            },
        )
        .unwrap();
        assert_eq!(
            *prompts.asked.lock().unwrap(),
            vec![format!("email last@example.com|Subj|{URL}")]
        );
        let mail = window.sent.lock().unwrap()[0].0.clone();
        assert_eq!(
            (mail.to.as_str(), mail.subject.as_str(), mail.text.as_str()),
            ("typed@example.com", "S", "B")
        );
        assert_eq!(b.saved("EmailLastTo").as_deref(), Some("typed@example.com"));
    }

    /// Covers: [F-DST-066]
    #[test]
    fn a_closed_window_stops_the_task_a_missing_window_or_sender_and_a_failing_send_are_error_texts() {
        // Scenario: closed window, missing ports and a failing send
        // Assert each error text
        // Scenario: cancel; no window; no mail; SMTP error
        let mailer = FakeMailer::new(None);
        let closed = FakePrompts {
            email: Some(None),
            ..FakePrompts::default()
        };
        let h = Harness::new(vec![], CONFIGURED);
        let stopped = share(
            &h,
            "sharing:Email",
            Ports {
                mail: Some(&mailer),
                prompts: Some(&closed),
                ..Ports::default()
            },
        );
        assert!(stopped.is_err());
        let no_window = share(
            &h,
            "sharing:Email",
            Ports {
                mail: Some(&mailer),
                ..Ports::default()
            },
        )
        .unwrap();
        assert_eq!(no_window.errors.to_text(), "The email window is not available.");
        let auto = with(&[("EmailAutomaticSend", "true"), ("EmailAutomaticSendTo", "a@b.c")]);
        let none = Harness::new(vec![], &auto);
        let no_mail = share(&none, "sharing:Email", Ports::default()).unwrap();
        assert_eq!(
            no_mail.errors.to_text(),
            "Email is not available on this platform."
        );
        let failing = FakeMailer::new(Some("550 relay denied"));
        let failed = share(
            &none,
            "sharing:Email",
            Ports {
                mail: Some(&failing),
                ..Ports::default()
            },
        )
        .unwrap();
        assert_eq!(failed.errors.to_text(), "550 relay denied");
        let entry = entries().into_iter().find(|e| e.id == "sharing:Email").unwrap();
        assert!((entry.check)(
            &MapConfig::from_pairs(CONFIGURED),
            &ApiKeys::default()
        ));
        assert!(!(entry.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
    }
}

mod pushbullet_sharing {
    use super::*;

    const SETTINGS: &[(&str, &str)] = &[
        ("PushbulletSettings.UserAPIKey", "PB"),
        (
            "PushbulletSettings.DeviceList",
            r#"[{"Key":"D0","Name":"Phone"}]"#,
        ),
        ("PushbulletSettings.SelectedDevice", "0"),
    ];

    /// Covers: [F-DST-075]
    #[test]
    fn pushes_the_address_as_a_link_titled_share_x_url_share_to_the_selected_device() {
        // Scenario: one push
        let h = Harness::new(vec![ok(json!({ "iden": "P1" }).to_string())], SETTINGS);
        let result = share(&h, "sharing:Pushbullet", Ports::default()).unwrap();
        let sent = h.script.sent();
        assert_eq!(sent[0].url, "https://api.pushbullet.com/v2/pushes");
        let body = sent[0].body();
        assert!(body.contains("name=\"title\"\r\n\r\nShareX: URL share"));
        assert!(body.contains("name=\"type\"\r\n\r\nlink"));
        assert_eq!(
            (result.url.as_deref(), result.is_url_expected),
            (Some(URL), false)
        );
        let entry = entries()
            .into_iter()
            .find(|e| e.id == "sharing:Pushbullet")
            .unwrap();
        assert!((entry.check)(
            &MapConfig::from_pairs(SETTINGS),
            &ApiKeys::default()
        ));
        assert!(!(entry.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
    }
}
