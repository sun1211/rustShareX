//! `$TS` `destinations/file-hosts-a.test.ts` ported: Pomf, Uguu, transfer.sh, s-ul, Lambda, img.fish, LobFile, Streamable,
//! ownCloud, Seafile, Immich and Plik, over a fake HTTP server (no code under test is mocked).
//!
//! Original: `FileUploaders/*`. Ported from: `$TS packages/core/test/uploaders/destinations/file-hosts-a.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Harness, field_of, ok, status, with_header};
use serde_json::json;
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::common::{force_prefix, has_url_prefix};
use sx_uploaders::destinations::files::small_hosts::KeyFetch;
use sx_uploaders::destinations::files::{immich, owncloud, plik, seafile, small_hosts, streamable};

/// A harness over settings pairs.
fn over(answers: Vec<common::Answer>, config: &[(&str, &str)]) -> Harness {
    Harness::new(answers, config)
}

mod small {
    use super::*;

    /// Covers: [F-DST-040]
    #[test]
    fn pomf_maps_the_first_file_a_relative_address_gets_the_hosts_result_address_failures_map_nothing() {
        // Scenario: relative with ResultURL, absolute, success=false
        let relative = over(
            vec![ok(
                json!({ "success": true, "files": [{ "url": "abc.png" }] }).to_string()
            )],
            &[
                ("PomfUploader.UploadURL", "https://pomf.example/upload.php"),
                ("PomfUploader.ResultURL", "files.example/"),
            ],
        );
        let result = relative
            .run(|env| small_hosts::pomf_upload(env, "shot.png", b"PIXELS"))
            .unwrap();
        let sent = relative.script.sent();
        assert_eq!(sent[0].url, "https://pomf.example/upload.php");
        assert!(sent[0].body().contains("name=\"files[]\"; filename=\"shot.png\""));
        assert_eq!(result.url.as_deref(), Some("https://files.example/abc.png"));
        let absolute = over(
            vec![ok(
                json!({ "success": true, "files": [{ "url": "https://cdn.example/x.png" }] }).to_string(),
            )],
            &[("PomfUploader.UploadURL", "https://p/u")],
        );
        let result = absolute
            .run(|env| small_hosts::pomf_upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(result.url.as_deref(), Some("https://cdn.example/x.png"));
        let failed = over(
            vec![ok(json!({ "success": false, "files": [] }).to_string())],
            &[("PomfUploader.UploadURL", "https://p/u")],
        );
        let result = failed
            .run(|env| small_hosts::pomf_upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(result.url, None);
    }

    /// Covers: [F-DST-041][F-DST-046]
    #[test]
    fn uguu_takes_the_text_answer_as_the_address_transfer_sh_trims_it() {
        // Scenario: one request each
        let uguu = over(vec![ok("https://a.uguu.se/x.png")], &[]);
        let result = uguu
            .run(|env| small_hosts::uguu_upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(result.url.as_deref(), Some("https://a.uguu.se/x.png"));
        assert_eq!(
            uguu.script.sent()[0].url,
            "https://uguu.se/upload.php?output=text"
        );
        let sh = over(vec![ok("https://transfer.sh/abc/shot.png\n")], &[]);
        let result = sh
            .run(|env| small_hosts::transfersh_upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(result.url.as_deref(), Some("https://transfer.sh/abc/shot.png"));
        assert!(
            sh.script.sent()[0]
                .body()
                .contains("name=\"file\"; filename=\"shot.png\"")
        );
    }

    /// Covers: [F-DST-044]
    #[test]
    fn s_ul_builds_the_address_and_deletion_link_an_error_text_or_missing_protocol_is_an_error() {
        // Scenario: success, error text, generic
        let good = over(
            vec![ok(json!({ "protocol": "https://", "domain": "s-ul.eu", "filename": "abc", "extension": ".png" }).to_string())],
            &[("SulAPIKey", "KEY")],
        );
        let result = good
            .run(|env| small_hosts::sul_upload(env, "shot.png", b"P"))
            .unwrap();
        // The form fields the host expects
        let sent = good.script.sent();
        assert_eq!(sent[0].url, "https://s-ul.eu/api/v1/upload");
        let body = sent[0].body();
        assert_eq!(
            ["wizard", "key", "client"].map(|n| field_of(&body, n).unwrap()),
            ["true", "KEY", "sharex-native"]
        );
        assert_eq!(result.url.as_deref(), Some("https://s-ul.eu/abc.png"));
        assert_eq!(
            result.deletion_url.as_deref(),
            Some("https://s-ul.eu/delete.php?key=KEY&file=abc")
        );
        let bad = over(
            vec![ok(json!({ "error": "Invalid key" }).to_string())],
            &[("SulAPIKey", "K")],
        );
        let result = bad
            .run(|env| small_hosts::sul_upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(result.errors.to_text(), "Invalid key");
        let generic = over(vec![ok("{}")], &[("SulAPIKey", "K")]);
        let result = generic
            .run(|env| small_hosts::sul_upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(
            result.errors.to_text(),
            "A generic error occurred. Contact support@s-ul.eu."
        );
    }

    /// Covers: [F-DST-038]
    #[test]
    fn lambda_puts_with_the_api_key_and_joins_the_host_with_the_answers_address_failures_list_the_hosts_errors()
     {
        // Scenario: success, error list, no answer
        let good = over(
            vec![ok(json!({ "url": "abc.png" }).to_string())],
            &[("LambdaSettings.UserAPIKey", "K")],
        );
        let result = good
            .run(|env| small_hosts::lambda_upload(env, "shot.png", b"P"))
            .unwrap();
        let sent = good.script.sent();
        assert_eq!(
            (sent[0].method.as_str(), sent[0].url.as_str()),
            ("PUT", "https://lbda.net/api/upload")
        );
        assert_eq!(field_of(&sent[0].body(), "api_key").as_deref(), Some("K"));
        assert_eq!(result.url.as_deref(), Some("https://lbda.net/abc.png"));
        let none = over(vec![status(401, "no")], &[("LambdaSettings.UserAPIKey", "K")]);
        let result = none
            .run(|env| small_hosts::lambda_upload(env, "shot.png", b"P"))
            .unwrap();
        assert!(result.errors.to_text().contains("Check your API key."));
        // A refused upload that still answers lists the host's own errors
        let listed = over(
            vec![ok(json!({ "errors": ["Too big", "Bad type"] }).to_string())],
            &[("LambdaSettings.UserAPIKey", "K")],
        );
        let result = listed
            .run(|env| small_hosts::lambda_upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(result.url.as_deref(), Some("https://lbda.net/"));
    }

    /// Covers: [F-DST-038]
    #[test]
    fn the_old_lambda_pw_address_is_corrected_to_lbda_net_and_an_empty_key_fails_the_check() {
        // Scenario: the entry's upload with the old host, then the default config's check
        let h = over(
            vec![ok(json!({ "url": "x" }).to_string())],
            &[
                ("LambdaSettings.UserAPIKey", "K"),
                ("LambdaSettings.UploadURL", "https://λ.pw/"),
            ],
        );
        let result = h
            .run(|env| small_hosts::lambda_upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(result.url.as_deref(), Some("https://lbda.net/x"));
        let entry = sx_uploaders::destinations::entries()
            .into_iter()
            .find(|e| e.id == "file:Lambda")
            .unwrap();
        assert!(!(entry.check)(
            &sx_uploaders::types::MapConfig::from_pairs(&[]),
            &ApiKeys::default()
        ));
    }

    /// Covers: [F-DST-039]
    #[test]
    fn img_fish_sends_the_id_length_and_the_api_key_maps_link_and_destroy_address_error_and_empty_answers_fail()
     {
        // Scenario: success with key, without key, error text, missing link, not JSON
        let good = over(
            vec![ok(
                json!({ "link": "https://img.fish/abc", "destroy": "https://img.fish/d/abc" }).to_string(),
            )],
            &[
                ("ImgFishSettings.APIKey", "K"),
                ("ImgFishSettings.FileIDLength", "12"),
            ],
        );
        let result = good
            .run(|env| small_hosts::imgfish_upload(env, "shot.png", b"P"))
            .unwrap();
        let sent = good.script.sent();
        assert_eq!(sent[0].url, "https://img.fish/up");
        assert_eq!(field_of(&sent[0].body(), "length").as_deref(), Some("12"));
        assert_eq!(
            (sent[0].header("Accept"), sent[0].header("x-api-key")),
            (Some("application/json"), Some("K"))
        );
        assert_eq!(result.url.as_deref(), Some("https://img.fish/abc"));
        assert_eq!(result.deletion_url.as_deref(), Some("https://img.fish/d/abc"));
        let anon = over(vec![ok(json!({ "link": "l" }).to_string())], &[]);
        anon.run(|env| small_hosts::imgfish_upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(anon.script.sent()[0].header("x-api-key"), None);
        assert_eq!(
            field_of(&anon.script.sent()[0].body(), "length").as_deref(),
            Some("8")
        );
        let error = over(vec![ok(json!({ "error": "Too big" }).to_string())], &[]);
        let failed = error
            .run(|env| small_hosts::imgfish_upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(
            (failed.is_success, failed.errors.to_text().as_str()),
            (false, "Too big")
        );
        // Both an empty object and non-JSON text give the generic error
        for body in ["{}", "<html>"] {
            let odd = over(vec![ok(body)], &[]);
            let failed = odd
                .run(|env| small_hosts::imgfish_upload(env, "shot.png", b"P"))
                .unwrap();
            assert_eq!(failed.errors.to_text(), "Unknown error");
        }
    }

    /// Covers: [F-DST-045]
    #[test]
    fn lobfile_maps_the_url_on_success_and_the_hosts_error_otherwise_fetching_the_key_reports_the_hosts_error()
     {
        // Scenario: upload ok/refused, key fetch ok/refused/empty
        let good = over(
            vec![ok(
                json!({ "Success": true, "URL": "https://lobfile.com/f/abc" }).to_string()
            )],
            &[("LithiioSettings.UserAPIKey", "K")],
        );
        let result = good
            .run(|env| small_hosts::lobfile_upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(result.url.as_deref(), Some("https://lobfile.com/f/abc"));
        let sent = good.script.sent();
        assert_eq!(sent[0].url, "https://lobfile.com/api/v3/upload");
        // The key rides in the form
        assert_eq!(field_of(&sent[0].body(), "api_key").as_deref(), Some("K"));
        let refused = over(
            vec![ok(json!({ "Success": false, "Error": "Quota" }).to_string())],
            &[("LithiioSettings.UserAPIKey", "K")],
        );
        let result = refused
            .run(|env| small_hosts::lobfile_upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(result.errors.to_text(), "Quota");
        let key = over(
            vec![ok(json!({ "Success": true, "API_Key": "NEWKEY" }).to_string())],
            &[],
        );
        let fetched = key
            .run(|env| small_hosts::fetch_lobfile_api_key(env, "a@b.c", "pw"))
            .unwrap();
        assert_eq!(fetched, KeyFetch::Key("NEWKEY".into()));
        let denied = over(
            vec![ok(json!({ "Success": false, "Error": "Bad login" }).to_string())],
            &[],
        );
        let fetched = denied
            .run(|env| small_hosts::fetch_lobfile_api_key(env, "a@b.c", "pw"))
            .unwrap();
        assert_eq!(fetched, KeyFetch::Refused("Bad login".into()));
        let failed = over(vec![status(500, "")], &[]);
        let fetched = failed
            .run(|env| small_hosts::fetch_lobfile_api_key(env, "a", "b"))
            .unwrap();
        assert_eq!(fetched, KeyFetch::Missing);
    }
}

mod streamable_tests {
    use super::*;

    fn created() -> common::Answer {
        ok(json!({ "shortcode": "sc1", "status": 1 }).to_string())
    }

    fn mp4_ready() -> common::Answer {
        ok(json!({ "status": 2, "url": "streamable.com/sc1", "files": { "mp4": { "url": "//cdn.example/sc1.mp4" } } }).to_string())
    }

    const ACCOUNT: &[(&str, &str)] = &[("StreamableUsername", "me@x.y"), ("StreamablePassword", "pw")];

    /// Covers: [F-DST-043]
    #[test]
    fn uploads_with_basic_authentication_polls_the_status_once_a_second_and_returns_the_page_address() {
        // Scenario: status 1 at 30 %, then 2 with a page url; progress reaches 100
        let h = over(
            vec![
                created(),
                ok(json!({ "status": 1, "percent": 30 }).to_string()),
                mp4_ready(),
            ],
            ACCOUNT,
        );
        let result = h
            .run(|env| streamable::upload(env, "clip.mp4", b"VIDEO"))
            .unwrap();
        let sent = h.script.sent();
        assert_eq!(sent[0].url, "https://api.streamable.com/upload");
        // me@x.y:pw in Base64
        assert_eq!(sent[0].header("Authorization"), Some("Basic bWVAeC55OnB3"));
        assert_eq!(
            sent[1..].iter().map(|r| r.url.as_str()).collect::<Vec<_>>(),
            [
                "https://api.streamable.com/videos/sc1",
                "https://api.streamable.com/videos/sc1"
            ]
        );
        assert_eq!(*h.waits.lock().unwrap(), vec![1000]);
        assert_eq!(h.progress.lock().unwrap().last(), Some(&(100, 100)));
        assert_eq!(result.url.as_deref(), Some("https://streamable.com/sc1"));
    }

    /// Covers: [F-DST-043]
    #[test]
    fn the_direct_option_prefers_the_mp4_file_a_status_above_2_reports_the_message_no_shortcode_fails() {
        // Scenario: direct url forced to https; failure status 3; no shortcode
        let mut config = ACCOUNT.to_vec();
        config.push(("StreamableUseDirectURL", "true"));
        let direct = over(vec![created(), mp4_ready()], &config);
        let result = direct
            .run(|env| streamable::upload(env, "clip.mp4", b"V"))
            .unwrap();
        assert_eq!(result.url.as_deref(), Some("https://cdn.example/sc1.mp4"));
        let failing = over(
            vec![
                created(),
                ok(json!({ "status": 3, "message": "Transcoding failed" }).to_string()),
            ],
            ACCOUNT,
        );
        let failed = failing
            .run(|env| streamable::upload(env, "clip.mp4", b"V"))
            .unwrap();
        assert_eq!(
            (failed.is_success, failed.errors.to_text().as_str()),
            (false, "Transcoding failed")
        );
        let none = over(vec![ok(json!({ "status": 0 }).to_string())], ACCOUNT);
        let failed = none.run(|env| streamable::upload(env, "clip.mp4", b"V")).unwrap();
        assert_eq!(failed.errors.to_text(), "Could not create the video.");
    }

    /// Covers: [F-DST-043]
    #[test]
    fn a_stop_during_the_wait_ends_the_upload_without_an_address() {
        // Scenario: the user stops once the video was created; the status poll sees the stop
        let transport = common::StopAfter::new(vec![created()]);
        let config = sx_uploaders::types::MapConfig::from_pairs(ACCOUNT);
        let outcome = common::run_over(&transport, &config, &ApiKeys::default(), |env| {
            streamable::upload(env, "clip.mp4", b"V")
        });
        assert!(outcome.is_err());
    }
}

mod owncloud_tests {
    use super::*;

    fn settings(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
        let mut config = vec![
            ("OwnCloudHost", "cloud.example.com"),
            ("OwnCloudUsername", "u"),
            ("OwnCloudPassword", "p"),
            ("OwnCloudPath", "/Shots"),
            ("OwnCloudCreateShare", "true"),
            ("OwnCloud81Compatibility", "true"),
            ("OwnCloudExpiryTime", "7"),
        ];
        // An override replaces the base value of the same key
        for (key, value) in extra {
            config.retain(|(k, _)| k != key);
            config.push((key, value));
        }
        config
    }

    fn shared() -> common::Answer {
        ok(json!({ "ocs": { "meta": { "status": "ok", "statuscode": 100, "message": "OK" }, "data": { "url": "https://cloud.example.com/s/tok" } } }).to_string())
    }

    /// Covers: [F-DST-032]
    #[test]
    fn puts_to_webdav_with_the_encoded_name_then_creates_a_public_read_share_with_the_plain_path() {
        // Scenario: file with a space
        let h = over(vec![status(201, ""), shared()], &settings(&[]));
        let result = h
            .run(|env| owncloud::upload(env, "my shot.png", b"PIXELS"))
            .unwrap();
        let sent = h.script.sent();
        assert_eq!(
            (sent[0].method.as_str(), sent[0].url.as_str()),
            (
                "PUT",
                "https://cloud.example.com/remote.php/webdav/Shots/my%20shot.png"
            )
        );
        // u:p in Base64
        assert_eq!(sent[0].header("Authorization"), Some("Basic dTpw"));
        assert_eq!(sent[0].header("OCS-APIREQUEST"), Some("true"));
        assert_eq!(sent[0].header("Content-Type"), Some("image/png"));
        assert_eq!(
            sent[1].url,
            "https://cloud.example.com/ocs/v1.php/apps/files_sharing/api/v1/shares?format=json"
        );
        let body = sent[1].body();
        assert_eq!(
            ["path", "shareType", "permissions"].map(|n| field_of(&body, n).unwrap()),
            ["/Shots/my shot.png", "3", "1"]
        );
        assert_eq!(result.url.as_deref(), Some("https://cloud.example.com/s/tok"));
    }

    /// Covers: [F-DST-032]
    #[test]
    fn link_forms_preview_for_pictures_download_8_1_or_download_with_the_file_name_appended_on_request() {
        // Scenario: each option combination
        let run = |extra: &[(&'static str, &'static str)], name: &str| {
            let h = over(vec![status(201, ""), shared()], &settings(extra));
            h.run(|env| owncloud::upload(env, name, b"P"))
                .unwrap()
                .url
                .unwrap()
        };
        assert_eq!(
            run(&[("OwnCloudUsePreviewLinks", "true")], "a b.png"),
            "https://cloud.example.com/s/tok/preview"
        );
        assert_eq!(
            run(&[("OwnCloudUsePreviewLinks", "true")], "notes.zip"),
            "https://cloud.example.com/s/tok"
        );
        assert_eq!(
            run(&[("OwnCloudDirectLink", "true")], "a b.png"),
            "https://cloud.example.com/s/tok/download"
        );
        assert_eq!(
            run(
                &[
                    ("OwnCloudDirectLink", "true"),
                    ("OwnCloud81Compatibility", "false")
                ],
                "a b.png"
            ),
            "https://cloud.example.com/s/tok&download"
        );
        assert_eq!(
            run(
                &[
                    ("OwnCloudDirectLink", "true"),
                    ("OwnCloudAppendFileNameToURL", "true")
                ],
                "a b.png"
            ),
            "https://cloud.example.com/s/tok/download/a%20b.png"
        );
    }

    /// Covers: [F-DST-032]
    #[test]
    fn no_share_expects_no_url_an_expiry_date_is_sent_invalid_expiry_ocs_errors_and_missing_settings_are_reported()
     {
        // Scenario: createShare off; autoExpire 7 days from the fixed clock; expire 0; OCS failure; no host; no credentials
        let off = over(
            vec![status(201, "")],
            &settings(&[("OwnCloudCreateShare", "false")]),
        );
        let no_share = off.run(|env| owncloud::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(
            (no_share.url, no_share.is_url_expected, off.script.sent().len()),
            (None, false, 1)
        );
        let expiring = over(
            vec![status(201, ""), shared()],
            &settings(&[("OwnCloudAutoExpire", "true")]),
        );
        expiring
            .run(|env| owncloud::upload(env, "shot.png", b"P"))
            .unwrap();
        // 2023-11-14 + 7 days
        assert_eq!(
            field_of(&expiring.script.sent()[1].body(), "expireDate").as_deref(),
            Some("2023-11-21")
        );
        let zero = over(
            vec![status(201, "")],
            &settings(&[("OwnCloudAutoExpire", "true"), ("OwnCloudExpiryTime", "0")]),
        );
        let result = zero.run(|env| owncloud::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(
            result.errors.to_text(),
            "The ownCloud automatic expiration time is invalid."
        );
        let ocs_error = over(
            vec![
                status(201, ""),
                ok(
                    json!({ "ocs": { "meta": { "status": "failure", "statuscode": 403, "message": "No" } } })
                        .to_string(),
                ),
            ],
            &settings(&[]),
        );
        let result = ocs_error
            .run(|env| owncloud::upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(
            result.errors.to_text(),
            "Status: failure\nStatus code: 403\nMessage: No"
        );
        let no_host = over(vec![], &settings(&[("OwnCloudHost", "")]));
        let result = no_host
            .run(|env| owncloud::upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(result.errors.to_text(), "The ownCloud host is empty.");
        let no_password = over(vec![], &settings(&[("OwnCloudPassword", "")]));
        let result = no_password
            .run(|env| owncloud::upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(
            result.errors.to_text(),
            "The ownCloud username or password is empty."
        );
        assert_eq!(no_password.script.sent().len(), 0);
    }

    /// Covers: [F-DST-032]
    #[test]
    fn a_failed_put_stops_before_the_share() {
        // Scenario: 403 on the PUT
        let h = over(vec![status(403, "Forbidden")], &settings(&[]));
        let result = h.run(|env| owncloud::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(h.script.sent().len(), 1);
        assert_eq!(result.url, None);
    }
}

mod seafile_tests {
    use super::*;

    fn settings(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
        let mut config = vec![
            ("SeafileAPIURL", "seafile.example.com/api2"),
            ("SeafileAuthToken", "TOK"),
            ("SeafileRepoID", "REPO"),
            ("SeafilePath", "Shots"),
        ];
        // An override replaces the base value of the same key
        for (key, value) in extra {
            config.retain(|(k, _)| k != key);
            config.push((key, value));
        }
        config
    }

    /// Covers: [F-DST-042]
    #[test]
    fn asks_for_an_upload_link_sends_the_file_with_the_folder_then_reads_the_shared_link_from_location() {
        // Scenario: upload-link JSON string, upload, share PUT answering Location
        let h = over(
            vec![
                ok("\"https://seafile.example.com/seafhttp/upload-api/abc\""),
                ok("ok"),
                with_header(status(201, ""), "location", "https://seafile.example.com/f/xyz/"),
            ],
            &settings(&[]),
        );
        let result = h.run(|env| seafile::upload(env, "shot.png", b"P")).unwrap();
        let sent = h.script.sent();
        assert_eq!(
            (sent[0].method.as_str(), sent[0].url.as_str()),
            (
                "GET",
                "https://seafile.example.com/api2/repos/REPO/upload-link/?format=json"
            )
        );
        assert_eq!(sent[0].header("Authorization"), Some("Token TOK"));
        assert_eq!(sent[1].url, "https://seafile.example.com/seafhttp/upload-api/abc");
        let body = sent[1].body();
        assert_eq!(
            ["filename", "parent_dir"].map(|n| field_of(&body, n).unwrap()),
            ["shot.png", "Shots/"]
        );
        assert_eq!(
            (sent[2].method.as_str(), sent[2].url.as_str()),
            (
                "PUT",
                "https://seafile.example.com/api2/repos/REPO/file/shared-link/"
            )
        );
        assert_eq!(sent[2].body(), "p=Shots%2fshot.png&share_type=download");
        assert_eq!(result.url.as_deref(), Some("https://seafile.example.com/f/xyz/"));
    }

    /// Covers: [F-DST-042]
    #[test]
    fn share_password_and_expiry_go_into_the_request_the_raw_option_adds_raw_1_an_encrypted_library_or_no_sharing_expects_no_url()
     {
        // Scenario: password + 3 days + raw; encrypted; sharing off
        let shared = over(
            vec![
                ok("\"https://s/up\""),
                ok("ok"),
                with_header(status(201, ""), "Location", "https://seafile.example.com/f/xyz/"),
            ],
            &settings(&[
                ("SeafileSharePassword", "pw"),
                ("SeafileShareDaysToExpire", "3"),
                ("SeafileCreateShareableURLRaw", "true"),
            ]),
        );
        let result = shared.run(|env| seafile::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(
            shared.script.sent()[2].body(),
            "p=Shots%2fshot.png&share_type=download&password=pw&expire=3"
        );
        assert_eq!(
            result.url.as_deref(),
            Some("https://seafile.example.com/f/xyz/?raw=1")
        );
        // Each case ends the upload without a link: an encrypted library cannot share, and sharing may be switched off
        for change in [
            ("SeafileIsLibraryEncrypted", "true"),
            ("SeafileCreateShareableURL", "false"),
        ] {
            let env = over(vec![ok("\"https://s/up\""), ok("ok")], &settings(&[change]));
            let plain = env.run(|env| seafile::upload(env, "shot.png", b"P")).unwrap();
            assert_eq!((plain.is_url_expected, plain.url), (false, None));
            assert_eq!(env.script.sent().len(), 2);
        }
    }

    /// Covers: [F-DST-042]
    #[test]
    fn missing_settings_are_reported_the_account_helpers_read_their_endpoints() {
        // Scenario: empty URL and token; auth token, ping, account info, libraries, default library, path check, decrypt
        let no_url = over(vec![], &settings(&[("SeafileAPIURL", "")]));
        let result = no_url.run(|env| seafile::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(result.errors.to_text(), "The Seafile API URL is empty.");
        let no_token = over(vec![], &settings(&[("SeafileAuthToken", "")]));
        let result = no_token
            .run(|env| seafile::upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(
            result.errors.to_text(),
            "The Seafile authentication token is empty."
        );
        // The account helpers run over one scripted session
        let h = over(
            vec![
                ok(json!({ "token": "NEW" }).to_string()),
                ok("\"pong\""),
                ok("\"pong\""),
                ok(json!({ "email": "a@b.c", "usage": 1, "total": 2 }).to_string()),
                ok(json!([{ "id": "R1", "name": "Lib" }]).to_string()),
                ok(json!({ "repo_id": "DEF" }).to_string()),
                ok("{}"),
                ok("\"success\""),
            ],
            &settings(&[]),
        );
        h.run(|env| {
            assert_eq!(seafile::auth_token(env, "u", "p").unwrap(), "NEW");
            assert!(seafile::check_api_url(env).unwrap());
            assert!(seafile::check_auth_token(env).unwrap());
            assert_eq!(seafile::account_info(env).unwrap().unwrap().email, "a@b.c");
            assert_eq!(seafile::libraries(env).unwrap().unwrap()[0].name, "Lib");
            assert_eq!(
                seafile::default_library(env, None).unwrap().as_deref(),
                Some("DEF")
            );
            assert!(seafile::validate_path(env, "/Shots").unwrap());
            assert!(seafile::decrypt_library(env, "libpw").unwrap());
        });
        let tails: Vec<String> = h
            .script
            .sent()
            .iter()
            .map(|r| r.url.split("/api2/").nth(1).unwrap().to_owned())
            .collect();
        assert_eq!(
            tails,
            [
                "auth-token/?format=json",
                "ping/?format=json",
                "auth/ping/?format=json",
                "account/info/?format=json",
                "repos/?format=json",
                "default-repo/?format=json",
                "repos/REPO/dir/?p=/Shots&format=json",
                "repos/REPO/?format=json"
            ]
        );
    }
}

mod immich_tests {
    use super::*;

    const CONFIG: &[(&str, &str)] = &[
        ("ImmichURL", "https://photos.example.com"),
        ("ImmichAPIKey", "KEY"),
        ("ImmichAutoCreateShareableLink", "false"),
    ];

    /// Covers: [F-DST-033]
    #[test]
    fn the_three_address_forms_resolve_to_the_same_upload_web_and_shared_link_urls() {
        // Scenario: root, /api, /api/assets (with trailing slash)
        for url in [
            "https://p.example.com",
            "https://p.example.com/",
            "https://p.example.com/api",
            "https://p.example.com/api/assets/",
        ] {
            assert_eq!(
                [
                    immich::upload_url(url),
                    immich::web_url(url),
                    immich::shared_links_url(url)
                ],
                [
                    "https://p.example.com/api/assets",
                    "https://p.example.com",
                    "https://p.example.com/api/shared-links"
                ]
            );
        }
        assert_eq!(
            [
                immich::is_configured("https://x.example", "k"),
                immich::is_configured("ftp://x.example", "k"),
                immich::is_configured("nope", "k"),
                immich::is_configured("https://x.example", " ")
            ],
            [true, false, false, false]
        );
    }

    /// Covers: [F-DST-033]
    #[test]
    fn uploads_the_asset_with_the_key_and_its_identity_fields_the_address_is_the_photo_page() {
        // Scenario: fixed clock → .NET round-trip timestamp
        let h = over(
            vec![ok(json!({ "id": "ASSET", "status": "created" }).to_string())],
            CONFIG,
        );
        let result = h.run(|env| immich::upload(env, "shot.png", b"P")).unwrap();
        let sent = h.script.sent();
        assert_eq!(sent[0].url, "https://photos.example.com/api/assets");
        assert_eq!(
            (sent[0].header("x-api-key"), sent[0].header("Accept")),
            (Some("KEY"), Some("application/json"))
        );
        // The multipart fields carry the identity
        let body = sent[0].body();
        let field = |name: &str| field_of(&body, name).unwrap();
        assert_eq!(field("deviceId"), "ShareX");
        assert_eq!(field("fileCreatedAt"), "2023-11-14T22:13:20.0000000+00:00");
        assert_eq!(field("fileModifiedAt"), "2023-11-14T22:13:20.0000000+00:00");
        assert_eq!(
            (field("isFavorite"), field("filename")),
            ("false".to_owned(), "shot.png".to_owned())
        );
        let asset_id = field("deviceAssetId");
        assert!(
            asset_id.strip_prefix("ShareX-").is_some_and(|hex| hex.len() == 32
                && hex
                    .chars()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())),
            "{asset_id}"
        );
        assert!(body.contains("name=\"assetData\"; filename=\"shot.png\""));
        assert_eq!(
            result.url.as_deref(),
            Some("https://photos.example.com/photos/ASSET")
        );
    }

    /// Covers: [F-DST-033]
    #[test]
    fn a_shared_link_replaces_the_page_address_a_failed_link_or_an_answer_without_an_id_fails_the_upload() {
        // Scenario: link ok, link empty, no id
        let linked = over(
            vec![
                ok(json!({ "id": "A" }).to_string()),
                ok(json!({ "key": "SHAREKEY" }).to_string()),
            ],
            &[
                ("ImmichURL", "https://photos.example.com"),
                ("ImmichAPIKey", "KEY"),
                ("ImmichAutoCreateShareableLink", "true"),
                ("ImmichShowMetadata", "true"),
            ],
        );
        let result = linked.run(|env| immich::upload(env, "shot.png", b"P")).unwrap();
        let request: serde_json::Value = serde_json::from_str(&linked.script.sent()[1].body()).unwrap();
        assert_eq!(
            request,
            json!({ "type": "INDIVIDUAL", "assetIds": ["A"], "allowUpload": false, "allowDownload": true, "showMetadata": true })
        );
        assert_eq!(
            (result.url.as_deref(), result.is_success),
            (Some("https://photos.example.com/share/SHAREKEY"), true)
        );
        let empty = over(
            vec![ok(json!({ "id": "A" }).to_string()), ok("{}")],
            &[
                ("ImmichURL", "https://photos.example.com"),
                ("ImmichAPIKey", "KEY"),
            ],
        );
        let no_link = empty.run(|env| immich::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!((no_link.url, no_link.is_success), (None, false));
        let no_id = over(vec![ok(json!({ "status": "x" }).to_string())], CONFIG);
        let result = no_id.run(|env| immich::upload(env, "shot.png", b"P")).unwrap();
        assert!(!result.is_success);
    }
}

mod plik_tests {
    use super::*;

    const CONFIG: &[(&str, &str)] = &[
        ("PlikSettings.URL", "https://plik.example.com"),
        ("PlikSettings.APIKey", "PK"),
    ];

    fn meta() -> common::Answer {
        ok(json!({ "id": "UP1", "uploadToken": "UT", "files": { "f1": { "id": "F1", "fileName": "my shot.png" } } }).to_string())
    }

    /// Covers: [F-DST-047]
    #[test]
    fn creates_the_upload_with_its_lifetime_and_options_then_sends_the_file_to_its_slot() {
        // Scenario: 30 minutes default → 1800 s; comment and password protection
        let mut config = CONFIG.to_vec();
        config.extend_from_slice(&[
            ("PlikSettings.HasComment", "true"),
            ("PlikSettings.Comment", "hi"),
            ("PlikSettings.IsSecured", "true"),
            ("PlikSettings.Login", "l"),
            ("PlikSettings.Password", "pw"),
            ("PlikSettings.Removable", "true"),
        ]);
        let h = over(vec![meta(), ok("{}")], &config);
        let result = h.run(|env| plik::upload(env, "my shot.png", b"PIXELS")).unwrap();
        let sent = h.script.sent();
        assert_eq!(
            (sent[0].method.as_str(), sent[0].url.as_str()),
            ("POST", "https://plik.example.com/upload")
        );
        assert_eq!(sent[0].header("X-PlikToken"), Some("PK"));
        let request: serde_json::Value = serde_json::from_str(&sent[0].body()).unwrap();
        assert_eq!(
            request,
            json!({ "ttl": 1800, "removable": true, "oneShot": false, "comments": "hi", "login": "l", "password": "pw",
                    "files": { "0": { "fileName": "my shot.png", "fileType": "image/png", "fileSize": 6 } } })
        );
        assert_eq!(
            (sent[1].method.as_str(), sent[1].url.as_str()),
            ("POST", "https://plik.example.com/file/UP1/F1/my shot.png")
        );
        assert_eq!(sent[1].header("x-uploadtoken"), Some("UT"));
        assert_eq!(
            result.url.as_deref(),
            Some("https://plik.example.com/file/UP1/F1/my%20shot.png")
        );
    }

    /// Covers: [F-DST-047]
    #[test]
    fn lifetime_units_convert_to_seconds_unit_3_never_expires_halves_round_to_even_like_net() {
        // Scenario: days, hours, minutes, never; 0.5 s cases
        assert_eq!(
            [
                plik::ttl_seconds(1.0, 0),
                plik::ttl_seconds(2.0, 1),
                plik::ttl_seconds(30.0, 2),
                plik::ttl_seconds(5.0, 3)
            ],
            [86400, 7200, 1800, -1]
        );
        assert_eq!([plik::ttl_seconds(0.025, 2), plik::ttl_seconds(0.075, 2)], [2, 4]);
        assert_eq!(
            [
                plik::multiply_index(2, 0),
                plik::multiply_index(2, 1),
                plik::multiply_index(0, 1),
                plik::multiply_index(1, 2),
                plik::multiply_index(1, 1)
            ],
            [1440.0, 60.0, 1.0 / 24.0, 1.0 / 60.0, 1.0]
        );
    }

    /// Covers: [F-DST-047]
    #[test]
    fn an_empty_host_is_reported_a_metadata_answer_that_is_not_an_upload_stops_before_the_file() {
        // Scenario: no host; an HTML error answer
        let none = over(vec![], &[("PlikSettings.APIKey", "PK")]);
        let result = none.run(|env| plik::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(result.errors.to_text(), "The Plik host is empty.");
        let html = over(vec![ok("<html>")], CONFIG);
        let result = html.run(|env| plik::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!((result.url, html.script.sent().len()), (None, 1));
    }
}

mod url_helpers {
    use super::*;

    /// Covers: [F-DST-040]
    #[test]
    fn has_url_prefix_and_force_prefix_follow_the_originals_prefix_list() {
        // Scenario: schemes, protocol-relative and bare addresses
        assert_eq!(
            [
                has_url_prefix("HTTPS://a"),
                has_url_prefix("//a"),
                has_url_prefix("a.com")
            ],
            [true, true, false]
        );
        assert_eq!(
            [
                force_prefix("http://a.com/x", "https://"),
                force_prefix("//a.com", "https://"),
                force_prefix("a.com", "https://"),
                force_prefix("", "https://")
            ],
            ["https://a.com/x", "https://a.com", "https://a.com", ""]
        );
    }
}
