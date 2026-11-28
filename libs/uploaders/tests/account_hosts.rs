//! `$TS` `destinations/account-hosts.test.ts` ported: puush, Hostr, MediaFire, SendSpace and Pushbullet, over a fake HTTP server.
//!
//! Original: `FileUploaders/{Puush,Hostr,MediaFire,SendSpace,SendSpaceManager,Pushbullet}.cs`. Ported from: `$TS packages/core/test/uploaders/destinations/account-hosts.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::sync::Mutex;

use common::{Harness, NOW, field_of, ok, status};
use serde_json::json;
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::files::{hostr, mediafire, pushbullet, puush, sendspace};
use sx_uploaders::types::MapConfig;

/// The text of every error of a result.
fn errors_of(result: &sx_uploaders::types::UploadResult) -> String {
    result.errors.to_text()
}

mod puush_tests {
    use super::*;

    /// Covers: [F-DST-025]
    #[test]
    fn uploads_with_the_key_and_user_agent_and_maps_the_url_negative_statuses_have_their_texts() {
        // Scenario: success, then each negative status
        let good = Harness::new(
            vec![ok("0,http://puu.sh/abc,123,1000")],
            &[("PuushAPIKey", "KEY"), ("UserAgent", "ShareX/21")],
        );
        let result = good.run(|env| puush::upload(env, "shot.png", b"P")).unwrap();
        let sent = good.script.sent();
        assert_eq!(sent[0].url, "https://puush.me/api/up");
        let body = sent[0].body();
        assert_eq!(
            [field_of(&body, "k").unwrap(), field_of(&body, "z").unwrap()],
            ["KEY", "ShareX/21"]
        );
        assert!(body.contains("name=\"f\"; filename=\"shot.png\""));
        assert_eq!(result.url.as_deref(), Some("http://puu.sh/abc"));
        // Each status must give its own text
        for (code, text) in [
            ("-1", "Authentication failed."),
            ("-2", "Connection error."),
            ("-3", "Checksum error."),
            ("-4", "The account does not have enough storage remaining."),
            ("oops", "Connection error."),
        ] {
            let bad = Harness::new(vec![ok(code)], &[("PuushAPIKey", "K")]);
            let result = bad.run(|env| puush::upload(env, "shot.png", b"P")).unwrap();
            assert_eq!(errors_of(&result), text, "{code}");
        }
    }

    /// Covers: [F-DST-025]
    #[test]
    fn login_returns_the_api_key_of_a_non_negative_status_delete_reads_the_first_line() {
        // Scenario: login ok/refused; delete ok/refused; the empty config fails the check
        let login = |body: &str| {
            let h = Harness::new(vec![ok(body)], &[]);
            h.run(|env| puush::login(env, "a@b.c", "pw")).unwrap()
        };
        assert_eq!(login("0,APIKEY,2030,5").as_deref(), Some("APIKEY"));
        assert_eq!(login("-1"), None);
        let delete = |body: &str| {
            let h = Harness::new(vec![ok(body)], &[]);
            h.run(|env| puush::delete_file(env, "K", "5")).unwrap()
        };
        assert!(delete("0\nitem1\nitem2"));
        assert!(!delete("-1"));
        assert!(!puush::check_config(&MapConfig::from_pairs(&[])));
    }
}

mod hostr_tests {
    use super::*;

    fn answer() -> common::Answer {
        ok(
            json!({ "id": "ID1", "name": "shot.png", "href": "https://hostr.co/ID1",
                   "direct": { "150x": "https://hostr.co/150/ID1", "930x": "x" } })
            .to_string(),
        )
    }

    /// Covers: [F-DST-037]
    #[test]
    fn uploads_with_basic_authentication_the_direct_option_gives_the_file_address_and_the_150_px_thumbnail() {
        // Scenario: page link, then direct, then no credentials
        let page = Harness::new(
            vec![answer()],
            &[
                ("LocalhostrEmail", "a@b.c"),
                ("LocalhostrPassword", "pw"),
                ("LocalhostrDirectURL", "false"),
            ],
        );
        let result = page.run(|env| hostr::upload(env, "shot.png", b"P")).unwrap();
        let sent = page.script.sent();
        assert_eq!(sent[0].url, "https://api.hostr.co/file");
        // a@b.c:pw in Base64
        assert_eq!(sent[0].header("Authorization"), Some("Basic YUBiLmM6cHc="));
        assert_eq!(result.url.as_deref(), Some("https://hostr.co/ID1"));
        let direct = Harness::new(
            vec![answer()],
            &[
                ("LocalhostrEmail", "a@b.c"),
                ("LocalhostrPassword", "pw"),
                ("LocalhostrDirectURL", "true"),
            ],
        );
        let result = direct.run(|env| hostr::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(
            (result.url.as_deref(), result.thumbnail_url.as_deref()),
            (
                Some("http://hostr.co/file/ID1/shot.png"),
                Some("https://hostr.co/150/ID1")
            )
        );
        let none = Harness::new(vec![], &[]);
        none.run(|env| hostr::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(none.script.sent().len(), 0);
    }
}

mod mediafire_tests {
    use super::*;

    const CONFIG: &[(&str, &str)] = &[
        ("MediaFireUsername", "me@x.y"),
        ("MediaFirePassword", "pw"),
        ("MediaFirePath", "ShareX"),
    ];

    fn keys() -> ApiKeys {
        ApiKeys {
            media_fire_app_id: "APP".into(),
            media_fire_api_key: "KEY".into(),
            ..ApiKeys::default()
        }
    }

    fn session() -> common::Answer {
        ok(json!({ "response": { "result": "Success", "session_token": "TOKEN", "time": "T1", "secret_key": 1000 } }).to_string())
    }

    fn simple() -> common::Answer {
        ok(
            json!({ "response": { "result": "Success", "doupload": { "result": 0, "key": "UK" } } })
                .to_string(),
        )
    }

    fn poll(doupload: serde_json::Value, new_key: bool) -> common::Answer {
        let mut response = json!({ "result": "Success", "doupload": doupload });
        // The key rotates only when the service says so
        if new_key {
            response["new_key"] = json!("yes");
        }
        ok(json!({ "response": response }).to_string())
    }

    fn run(
        answers: Vec<common::Answer>,
        config: &[(&str, &str)],
    ) -> (Harness, sx_uploaders::types::UploadResult) {
        let h = Harness::new(answers, config).with_keys(keys());
        let result = h.run(|env| mediafire::upload(env, "shot.png", b"P")).unwrap();
        (h, result)
    }

    /// Covers: [F-DST-034]
    #[test]
    fn signs_the_session_request_sha_1_and_each_call_md5_over_the_key_time_and_query_rotating_the_key_on_new_key()
     {
        // Scenario: signatures recomputed independently; the poll waits once, then the file is done
        let (h, result) = run(
            vec![
                session(),
                simple(),
                poll(json!({ "result": 0, "status": 1 }), true),
                poll(
                    json!({ "result": 0, "status": 99, "quickkey": "QK", "filename": "my shot.png" }),
                    false,
                ),
            ],
            CONFIG,
        );
        let sent = h.script.sent();
        assert_eq!(
            sent[0].url,
            "https://www.mediafire.com/api/user/get_session_token.php"
        );
        assert_eq!(
            field_of(&sent[0].body(), "signature").as_deref(),
            Some("187325490f6f440ce3ed1a63705a1fed8d7dcdb0")
        );
        assert_eq!(
            sent[1].url,
            "https://www.mediafire.com/api/upload/simple.php?session_token=TOKEN&path=ShareX&response_format=json&signature=9193c6fea7cc0bb12b062576c0dac405"
        );
        assert!(
            sent[1]
                .body()
                .contains("name=\"Filedata\"; filename=\"shot.png\"")
        );
        // The first poll uses key 232 and answers new_key, so the second poll is signed with 16807000 % 256 = 88
        assert_eq!(
            field_of(&sent[3].body(), "signature").as_deref(),
            Some("ebab6ee1023e9937a26e9fa480b42eec")
        );
        assert_eq!(*h.waits.lock().unwrap(), vec![1000]);
        assert_eq!(result.url.as_deref(), Some("http://www.mediafire.com/view/QK"));
    }

    /// Covers: [F-DST-034]
    #[test]
    fn the_long_link_appends_the_encoded_file_name_the_path_is_a_name_pattern() {
        // Scenario: long link on, a pattern in the path
        let (h, result) = run(
            vec![
                session(),
                simple(),
                poll(
                    json!({ "result": 0, "status": 99, "quickkey": "QK", "filename": "my shot.png" }),
                    false,
                ),
            ],
            &[
                ("MediaFireUsername", "me@x.y"),
                ("MediaFirePassword", "pw"),
                ("MediaFireUseLongLink", "true"),
                ("MediaFirePath", "ShareX/%y"),
            ],
        );
        assert_eq!(
            result.url.as_deref(),
            Some("http://www.mediafire.com/view/QK/my%20shot.png")
        );
        assert!(h.script.sent()[1].url.contains("path=ShareX%2f2023"));
    }

    /// Covers: [F-DST-034]
    #[test]
    fn failures_carry_the_services_text_a_refused_login_a_rejected_upload_a_processing_error_an_invalid_answer()
     {
        // Scenario: each failure
        let message = |answers: Vec<common::Answer>| errors_of(&run(answers, CONFIG).1);
        assert_eq!(
            message(vec![ok(
                json!({ "response": { "result": "Error", "message": "Bad login" } }).to_string()
            )]),
            "Could not upload the file: Bad login"
        );
        assert_eq!(
            message(vec![ok(json!({ "response": { "result": "Error" } }).to_string())]),
            "Could not upload the file: Unknown error"
        );
        assert_eq!(
            message(vec![ok(
                json!({ "response": { "result": "Success" } }).to_string()
            )]),
            "Invalid response"
        );
        assert_eq!(
            message(vec![
                session(),
                simple(),
                poll(
                    json!({ "result": 0, "status": 2, "fileerror": 5, "description": "Virus" }),
                    false
                )
            ]),
            "Could not upload the file: Virus"
        );
        assert!(message(vec![session(), status(500, "x")]).contains("500"));
        let entry = sx_uploaders::destinations::entries()
            .into_iter()
            .find(|e| e.id == "file:MediaFire")
            .unwrap();
        assert!(!(entry.check)(&MapConfig::from_pairs(&[]), &keys()));
    }
}

mod sendspace_tests {
    use super::*;

    fn token() -> common::Answer {
        ok(r#"<result method="auth.createToken" status="ok"><token>TOK</token></result>"#)
    }

    fn login() -> common::Answer {
        ok(
            r#"<result method="auth.login" status="ok"><session_key>SESS</session_key><user_name>u</user_name></result>"#,
        )
    }

    fn info() -> common::Answer {
        ok(
            r#"<result method="upload.getInfo" status="ok"><upload url="https://fs.example/upload" progress_url="p" max_file_size="1000" upload_identifier="UID" extra_info="EX"/></result>"#,
        )
    }

    const USER: &[(&str, &str)] = &[
        ("SendSpaceAccountType", "User"),
        ("SendSpaceUsername", "u"),
        ("SendSpacePassword", "secret"),
    ];

    fn keys() -> ApiKeys {
        ApiKeys {
            send_space_key: "APIK".into(),
            ..ApiKeys::default()
        }
    }

    fn upload(h: &Harness, sessions: &Mutex<sendspace::Sessions>) -> sx_uploaders::types::UploadResult {
        h.run(|env| sendspace::upload_with(env, "shot.png", b"P", sessions))
            .unwrap()
    }

    /// Covers: [F-DST-036]
    #[test]
    fn an_account_token_tokened_password_login_md5_of_token_and_md5_of_password_upload_info_then_the_upload()
    {
        // Scenario: the tokened password recomputed independently; the account answer carries the file id
        let h = Harness::new(
            vec![token(), login(), info(), ok("upload_status=ok&file_id=abc123")],
            USER,
        )
        .with_keys(keys());
        let result = upload(&h, &Mutex::new(sendspace::Sessions::default()));
        // The requests as they went over the wire
        let sent = h.script.sent();
        assert_eq!(sent[0].url, "http://api.sendspace.com/rest/");
        let first = sent[0].body();
        assert_eq!(
            ["method", "api_key", "api_version"].map(|n| field_of(&first, n).unwrap()),
            ["auth.createToken", "APIK", "1.0"]
        );
        let second = sent[1].body();
        assert_eq!(
            ["method", "token", "tokened_password"].map(|n| field_of(&second, n).unwrap()),
            ["auth.login", "TOK", "3a18f9b7d8b6d814c8c34c0cbe135d04"]
        );
        assert_eq!(
            sent[2].url,
            "http://api.sendspace.com/rest/?method=upload.getInfo&session_key=SESS&speed_limit=0"
        );
        assert_eq!(sent[3].url, "https://fs.example/upload");
        let body = sent[3].body();
        assert_eq!(
            ["MAX_FILE_SIZE", "UPLOAD_IDENTIFIER", "extra_info"].map(|n| field_of(&body, n).unwrap()),
            ["1000", "UID", "EX"]
        );
        assert_eq!(
            result.url.as_deref(),
            Some("http://www.sendspace.com/file/abc123")
        );
    }

    /// Covers: [F-DST-036]
    #[test]
    fn the_token_and_session_are_reused_for_30_minutes_then_the_session_is_renewed() {
        // Scenario: two uploads close together share the login; a third 31 minutes later logs in again
        let sessions = Mutex::new(sendspace::Sessions::default());
        let first = Harness::new(
            vec![token(), login(), info(), ok("upload_status=ok&file_id=a")],
            USER,
        )
        .with_keys(keys());
        upload(&first, &sessions);
        let second = Harness::new(vec![info(), ok("upload_status=ok&file_id=b")], USER).with_keys(keys());
        upload(&second, &sessions);
        let methods: Vec<String> = second
            .script
            .sent()
            .iter()
            .map(|r| {
                r.url
                    .split("method=")
                    .nth(1)
                    .and_then(|m| m.split('&').next())
                    .unwrap_or("upload")
                    .to_owned()
            })
            .collect();
        assert_eq!(methods, ["upload.getInfo", "upload"]);
        sessions.lock().unwrap().logged_in_at = NOW as i64 - 31 * 60_000;
        let third =
            Harness::new(vec![login(), info(), ok("upload_status=ok&file_id=c")], USER).with_keys(keys());
        upload(&third, &sessions);
        assert_eq!(
            field_of(&third.script.sent()[0].body(), "method").as_deref(),
            Some("auth.login")
        );
    }

    /// Covers: [F-DST-036]
    #[test]
    fn anonymous_uploads_ask_for_anonymous_info_and_read_the_xml_answers_download_and_delete_addresses() {
        // Scenario: anonymous account type
        let anon = ok(
            r#"<result method="anonymous.uploadGetInfo" status="ok"><upload url="https://fs.example/up" max_file_size="9" upload_identifier="U" extra_info="E"/></result>"#,
        );
        let uploaded = ok(
            "<upload><status>ok</status><download_url>http://www.sendspace.com/file/zzz</download_url><delete_url>http://www.sendspace.com/delete/zzz</delete_url></upload>",
        );
        let h =
            Harness::new(vec![anon, uploaded], &[("SendSpaceAccountType", "Anonymous")]).with_keys(keys());
        let result = upload(&h, &Mutex::new(sendspace::Sessions::default()));
        assert_eq!(
            h.script.sent()[0].url,
            "http://api.sendspace.com/rest/?method=anonymous.uploadGetInfo&speed_limit=0&api_key=APIK&api_version=1.0&app_version=1.0"
        );
        assert_eq!(
            (result.url.as_deref(), result.deletion_url.as_deref()),
            (
                Some("http://www.sendspace.com/file/zzz"),
                Some("http://www.sendspace.com/delete/zzz")
            )
        );
    }

    /// Covers: [F-DST-036]
    #[test]
    fn failures_api_errors_with_code_and_text_a_missing_token_session_or_upload_information() {
        // Scenario: each failure; the helpers called directly use the same parsing as the upload
        let sessions = || Mutex::new(sendspace::Sessions::default());
        let run = |answers: Vec<common::Answer>, config: &[(&str, &str)]| {
            let h = Harness::new(answers, config).with_keys(keys());
            errors_of(&upload(&h, &sessions()))
        };
        let refused = run(
            vec![
                token(),
                ok(
                    r#"<result method="auth.login" status="fail"><error code="105" text="Bad credentials"/></result>"#,
                ),
            ],
            USER,
        );
        assert!(
            refused.contains("Code: 105, Method: auth.login\r\nText: Bad credentials"),
            "{refused}"
        );
        let no_token = run(
            vec![ok(
                r#"<result method="auth.createToken" status="fail"><error code="1" text="No"/></result>"#,
                // A missing token stops before the login
            )],
            USER,
        );
        assert!(no_token.contains("The token is missing."));
        let no_session = run(
            vec![
                token(),
                ok(r#"<result method="auth.login" status="ok"></result>"#),
            ],
            USER,
        );
        assert!(no_session.contains("The session key is missing."));
        let no_info = run(
            vec![ok(
                r#"<result method="anonymous.uploadGetInfo" status="fail"><error code="2" text="No"/></result>"#,
            )],
            &[("SendSpaceAccountType", "Anonymous")],
        );
        assert!(no_info.contains("Upload information is missing."));
        let h = Harness::new(vec![token(), login()], &[]);
        h.run(|env| {
            assert_eq!(sendspace::create_token(env, "K").unwrap().as_deref(), Some("TOK"));
            assert_eq!(
                sendspace::login(env, "T", "u", "p").unwrap().as_deref(),
                Some("SESS")
            );
        });
        let entry = sx_uploaders::destinations::entries()
            .into_iter()
            .find(|e| e.id == "file:SendSpace")
            .unwrap();
        let anonymous = MapConfig::from_pairs(&[("SendSpaceAccountType", "Anonymous")]);
        assert!((entry.check)(&anonymous, &keys()));
        assert!(!(entry.check)(
            &MapConfig::from_pairs(&[("SendSpaceAccountType", "User")]),
            &keys()
        ));
    }
}

mod pushbullet_tests {
    use super::*;

    fn config() -> Vec<(&'static str, &'static str)> {
        vec![
            ("PushbulletSettings.UserAPIKey", "PBKEY"),
            (
                "PushbulletSettings.DeviceList",
                r#"[{"Key":"DEV0","Name":"Phone"},{"Key":"DEV1","Name":"Tablet"}]"#,
            ),
            ("PushbulletSettings.SelectedDevice", "1"),
        ]
    }

    fn with(change: (&'static str, &'static str)) -> Vec<(&'static str, &'static str)> {
        let mut config = config();
        config.retain(|(k, _)| *k != change.0);
        config.push(change);
        config
    }

    fn slot() -> common::Answer {
        ok(json!({ "file_type": "image/png", "file_url": "https://dl.pushbullet.com/f.png", "upload_url": "https://s3.example/up",
                   "data": { "awsaccesskeyid": "AK", "acl": "public-read", "key": "K", "signature": "SIG", "policy": "POL", "content-type": "image/png" } })
        .to_string())
    }

    /// Covers: [F-DST-035]
    #[test]
    fn requests_an_upload_slot_sends_the_file_with_the_slots_form_fields_then_pushes_it_to_the_selected_device()
     {
        // Scenario: three requests in order; the push page address is the result
        let h = Harness::new(
            vec![slot(), ok(""), ok(json!({ "iden": "PUSH1" }).to_string())],
            &config(),
        );
        let result = h.run(|env| pushbullet::upload(env, "shot.png", b"P")).unwrap();
        let sent = h.script.sent();
        assert_eq!(
            (sent[0].method.as_str(), sent[0].url.as_str()),
            ("POST", "https://api.pushbullet.com/v2/upload-request")
        );
        // PBKEY: in Base64
        assert_eq!(sent[0].header("Authorization"), Some("Basic UEJLRVk6"));
        assert_eq!(
            field_of(&sent[0].body(), "file_name").as_deref(),
            Some("shot.png")
        );
        assert_eq!(sent[1].url, "https://s3.example/up");
        let form = sent[1].body();
        assert_eq!(
            [
                "awsaccesskeyid",
                "acl",
                "key",
                "signature",
                "policy",
                "content-type"
            ]
            .map(|n| field_of(&form, n).unwrap()),
            ["AK", "public-read", "K", "SIG", "POL", "image/png"]
        );
        let push = sent[2].body();
        assert_eq!(
            [
                "file_name",
                "device_iden",
                "type",
                "file_url",
                "body",
                "file_type"
            ]
            .map(|n| field_of(&push, n).unwrap()),
            [
                "shot.png",
                "DEV1",
                "file",
                "https://dl.pushbullet.com/f.png",
                "Sent via ShareX",
                "image/png"
            ]
        );
        assert_eq!(
            result.url.as_deref(),
            Some("https://www.pushbullet.com/pushes?push_iden=PUSH1")
        );
    }

    /// Covers: [F-DST-035]
    #[test]
    fn missing_key_device_or_device_key_are_reported_before_any_request() {
        // Scenario: each missing piece
        let check = |config: Vec<(&'static str, &'static str)>| {
            let h = Harness::new(vec![], &config);
            let result = h.run(|env| pushbullet::upload(env, "shot.png", b"P")).unwrap();
            assert_eq!(h.script.sent().len(), 0);
            errors_of(&result)
        };
        assert_eq!(
            check(with(("PushbulletSettings.UserAPIKey", ""))),
            "API key is missing."
        );
        assert_eq!(
            check(with(("PushbulletSettings.SelectedDevice", "9"))),
            "No device is selected for the push."
        );
        // A device without a key is as good as none
        let mut keyless = with(("PushbulletSettings.SelectedDevice", "0"));
        keyless.retain(|(k, _)| *k != "PushbulletSettings.DeviceList");
        keyless.push(("PushbulletSettings.DeviceList", r#"[{"Key":"","Name":"x"}]"#));
        assert_eq!(check(keyless), "The device key is missing.");
        let entry = sx_uploaders::destinations::entries()
            .into_iter()
            .find(|e| e.id == "file:Pushbullet")
            .unwrap();
        assert!((entry.check)(
            &MapConfig::from_pairs(&config()),
            &ApiKeys::default()
        ));
        assert!(!(entry.check)(
            &MapConfig::from_pairs(&with(("PushbulletSettings.SelectedDevice", "5"))),
            &ApiKeys::default()
        ));
    }

    /// Covers: [F-DST-035]
    #[test]
    fn notes_and_links_are_pushed_with_their_title_the_device_list_keeps_only_nicknamed_devices() {
        // Scenario: link → url + body = link; note → body; devices
        let link = Harness::new(vec![ok(json!({ "iden": "L1" }).to_string())], &config());
        let url = link
            .run(|env| pushbullet::push_link(env, "https://x.example", "Title"))
            .unwrap();
        assert_eq!(
            url.as_deref(),
            Some("https://www.pushbullet.com/pushes?push_iden=L1")
        );
        let body = link.script.sent()[0].body();
        assert_eq!(
            ["type", "title", "url", "body", "device_iden"].map(|n| field_of(&body, n).unwrap()),
            ["link", "Title", "https://x.example", "https://x.example", "DEV1"]
        );
        let note = Harness::new(vec![ok(json!({ "iden": "N1" }).to_string())], &config());
        note.run(|env| pushbullet::push_note(env, "hello", "T")).unwrap();
        let body = note.script.sent()[0].body();
        assert_eq!(
            ["type", "body"].map(|n| field_of(&body, n).unwrap()),
            ["note", "hello"]
        );
        let devices = Harness::new(
            vec![ok(json!({ "devices": [{ "iden": "A", "nickname": "Phone" }, { "iden": "B" }, { "iden": "C", "nickname": "" }] }).to_string())],
            &config(),
        );
        let list = devices.run(pushbullet::devices).unwrap();
        assert_eq!(
            list.iter()
                .map(|d| (d.key.as_str(), d.name.as_str()))
                .collect::<Vec<_>>(),
            [("A", "Phone")]
        );
    }
}
