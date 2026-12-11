//! `$TS` `destinations/imgur.test.ts` and `destinations/image-hosts.test.ts` ported: Imgur, vgy.me, Chevereto,
//! ImageShack, Flickr and Photobucket, over a fake HTTP server (no code under test is mocked).
//!
//! Original: `ImageUploaders/*`. Ported from: `$TS packages/core/test/uploaders/destinations/{imgur,image-hosts}.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Harness, NOW, iso_at, ok, replay_of, status};
use serde_json::json;
use sx_http_codec::oauth1_flow::OAuth1Info;
use sx_http_codec::oauth2::{OAuth2Info, OAuth2Token, mark_needs_reauth, needs_reauth};
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::image::{chevereto, flickr, imageshack, imgur, photobucket, vgyme};
use sx_uploaders::types::MapConfig;

/// The registrations of the `$TS` Imgur tests.
fn keys() -> ApiKeys {
    ApiKeys {
        imgur_client_id: "CID".into(),
        imgur_client_secret: "CSECRET".into(),
        ..ApiKeys::default()
    }
}

/// An Imgur answer with an image.
fn imgur_ok(link: &str, extra: serde_json::Value) -> common::Answer {
    let mut data = json!({ "id": "abc", "link": link, "deletehash": "DH" });
    // Extra members (gifv) join the image data
    if let (Some(map), Some(more)) = (data.as_object_mut(), extra.as_object()) {
        map.extend(more.clone());
    }
    ok(json!({ "data": data, "success": true, "status": 200 }).to_string())
}

/// The settings of a connected Imgur account (token valid for an hour unless `expire_delta` says otherwise).
fn connected(expire_delta: i64) -> Vec<(String, String)> {
    let expire = iso_at(expire_delta);
    [
        ("ImgurOAuth2Info.Client_ID", "CID"),
        ("ImgurOAuth2Info.Client_Secret", "CSECRET"),
        ("ImgurOAuth2Info.Token.access_token", "AT"),
        ("ImgurOAuth2Info.Token.refresh_token", "RT"),
        ("ImgurOAuth2Info.Token.expires_in", "3600"),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .chain(std::iter::once((
        "ImgurOAuth2Info.Token.ExpireDate".to_owned(),
        expire,
    )))
    .collect()
}

/// A harness over settings given as owned pairs.
fn harness(answers: Vec<common::Answer>, pairs: &[(String, String)], extra: &[(&str, &str)]) -> Harness {
    let mut all: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    all.extend_from_slice(extra);
    Harness::new(answers, &all).with_keys(keys())
}

mod imgur_tests {
    use super::*;

    /// Covers: [F-DST-001]
    #[test]
    fn anonymous_posts_the_image_with_the_client_id_and_maps_page_link_thumbnail_and_deletion_url() {
        // Scenario: defaults — page link, small-square thumbnail
        let h = harness(
            vec![imgur_ok("https://i.imgur.com/abc.png", json!({}))],
            &[],
            &[
                ("ImgurAccountType", "Anonymous"),
                ("ImgurDirectLink", "false"),
                ("ImgurThumbnailType", "Small_Square"),
            ],
        );
        let result = h.run(|env| imgur::upload(env, "shot.png", b"PIXELS")).unwrap();
        let sent = h.script.sent();
        assert_eq!(
            (sent[0].method.as_str(), sent[0].url.as_str()),
            ("POST", "https://api.imgur.com/3/upload")
        );
        assert_eq!(sent[0].header("Authorization"), Some("Client-ID CID"));
        assert!(sent[0].body().contains("name=\"image\"; filename=\"shot.png\""));
        assert_eq!(
            (result.url, result.thumbnail_url, result.deletion_url),
            (
                Some("https://imgur.com/abc".into()),
                Some("https://i.imgur.com/abcs.jpg".into()),
                Some("https://imgur.com/delete/DH".into())
            )
        );
    }

    /// Covers: [F-DST-001]
    #[test]
    fn the_recorded_anonymous_exchange_replays_to_the_same_urls() {
        // Golden: fixtures/http/imgur/anonymous.json is the request and answer of the case above
        let replay = replay_of("imgur");
        let config = MapConfig::from_pairs(&[
            ("ImgurAccountType", "Anonymous"),
            ("ImgurDirectLink", "false"),
            ("ImgurThumbnailType", "Small_Square"),
        ]);
        let result = common::run_over(&replay, &config, &keys(), |env| {
            imgur::upload(env, "shot.png", b"PIXELS")
        })
        .unwrap();
        assert_eq!(result.url.as_deref(), Some("https://imgur.com/abc"));
        assert_eq!(
            result.deletion_url.as_deref(),
            Some("https://imgur.com/delete/DH")
        );
        // Every recorded exchange was asked for
        assert!(replay.unused().is_empty());
        assert!(result.errors.list().is_empty(), "{:?}", result.errors);
    }

    /// Covers: [F-DST-001]
    #[test]
    fn direct_link_uses_the_file_link_or_the_gifv_link_and_each_thumbnail_type_has_its_letter() {
        // Scenario: direct, direct + gifv, webm with the trailing dot
        let h = harness(
            vec![imgur_ok("https://i.imgur.com/abc.webm.", json!({}))],
            &[],
            &[
                ("ImgurAccountType", "Anonymous"),
                ("ImgurDirectLink", "true"),
                ("ImgurThumbnailType", "Huge_Thumbnail"),
            ],
        );
        let plain = h.run(|env| imgur::upload(env, "clip.webm", b"V")).unwrap();
        assert_eq!(
            (plain.url.as_deref(), plain.thumbnail_url.as_deref()),
            (
                Some("https://i.imgur.com/abc.webm"),
                Some("https://i.imgur.com/abch.jpg")
            )
        );
        assert!(h.script.sent()[0].body().contains("name=\"video\""));
        let gifv = harness(
            vec![imgur_ok(
                "https://i.imgur.com/abc.gif",
                json!({ "gifv": "https://i.imgur.com/abc.gifv" }),
            )],
            &[],
            &[
                ("ImgurAccountType", "Anonymous"),
                ("ImgurDirectLink", "true"),
                ("ImgurUseGIFV", "true"),
            ],
        );
        let result = gifv.run(|env| imgur::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(result.url.as_deref(), Some("https://i.imgur.com/abc.gifv"));
        // Each thumbnail type has its own suffix letter
        for (kind, letter) in [
            ("Big_Square", "b"),
            ("Small_Thumbnail", "t"),
            ("Medium_Thumbnail", "m"),
            ("Large_Thumbnail", "l"),
        ] {
            let c = harness(
                vec![imgur_ok("https://i.imgur.com/abc.png", json!({}))],
                &[],
                &[("ImgurAccountType", "Anonymous"), ("ImgurThumbnailType", kind)],
            );
            let r = c.run(|env| imgur::upload(env, "shot.png", b"P")).unwrap();
            assert_eq!(
                r.thumbnail_url,
                Some(format!("https://i.imgur.com/abc{letter}.jpg"))
            );
        }
    }

    /// Covers: [F-DST-001]
    #[test]
    fn an_account_uses_the_bearer_token_and_the_selected_album() {
        // Scenario: User upload into an album
        let h = harness(
            vec![imgur_ok("https://i.imgur.com/abc.png", json!({}))],
            &connected(3_600_000),
            &[
                ("ImgurAccountType", "User"),
                ("ImgurUploadSelectedAlbum", "true"),
                ("ImgurSelectedAlbum.id", "ALBUM"),
            ],
        );
        h.run(|env| imgur::upload(env, "shot.png", b"P")).unwrap();
        let sent = h.script.sent();
        assert_eq!(sent[0].header("Authorization"), Some("Bearer AT"));
        assert_eq!(sent[0].field("album").as_deref(), Some("ALBUM"));
    }

    /// Covers: [F-DST-001]
    #[test]
    fn an_expired_token_is_refreshed_first_and_saved_a_failed_refresh_or_no_login_explains_itself() {
        // Scenario: expired → refresh → upload; expired + refresh fails; not connected
        let refreshing = harness(
            vec![
                ok(json!({ "access_token": "NEW", "refresh_token": "RT2", "expires_in": 3600 }).to_string()),
                imgur_ok("https://i.imgur.com/abc.png", json!({})),
            ],
            &connected(-1000),
            &[("ImgurAccountType", "User"), ("ImgurDirectLink", "false")],
        );
        let uploaded = refreshing
            .run(|env| imgur::upload(env, "shot.png", b"P"))
            .unwrap();
        let sent = refreshing.script.sent();
        assert_eq!(sent[0].url, "https://api.imgur.com/oauth2/token");
        assert_eq!(sent[0].field("grant_type").as_deref(), Some("refresh_token"));
        assert_eq!(sent[0].field("refresh_token").as_deref(), Some("RT"));
        assert_eq!(sent[1].header("Authorization"), Some("Bearer NEW"));
        assert_eq!(uploaded.url.as_deref(), Some("https://imgur.com/abc"));
        assert_eq!(
            refreshing.saved("ImgurOAuth2Info.Token.access_token").as_deref(),
            Some("NEW")
        );
        // A refresh that is refused saves the reconnect flag and reports why
        let failing = harness(
            vec![status(400, "{}")],
            &connected(-1000),
            &[("ImgurAccountType", "User")],
        );
        let failed = failing.run(|env| imgur::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(
            failed.errors.list().last().map(|e| e.text.as_str()),
            Some("Refreshing the access token failed.")
        );
        // An account that is not connected cannot upload at all
        let anonymous_user = harness(vec![], &[], &[("ImgurAccountType", "User")]);
        let none = anonymous_user
            .run(|env| imgur::upload(env, "shot.png", b"P"))
            .unwrap();
        assert_eq!(none.errors.to_text(), "Imgur login is required.");
    }

    /// Covers: [F-DST-001]
    #[test]
    fn an_invalid_token_error_refreshes_once_and_uploads_again_other_errors_are_reported_first() {
        // Scenario: invalid token → refresh → success; plain failure
        let retry = harness(
            vec![
                status(403, json!({ "data": { "error": "The access token provided is invalid.", "request": "/3/upload" }, "success": false, "status": 403 }).to_string()),
                ok(json!({ "access_token": "N2", "expires_in": 3600 }).to_string()),
                imgur_ok("https://i.imgur.com/abc.png", json!({})),
            ],
            &connected(3_600_000),
            &[("ImgurAccountType", "User"), ("ImgurDirectLink", "false")],
        );
        let result = retry.run(|env| imgur::upload(env, "shot.png", b"P")).unwrap();
        let sent = retry.script.sent();
        assert_eq!(
            (sent.len(), sent[2].header("Authorization")),
            (3, Some("Bearer N2"))
        );
        assert_eq!(result.url.as_deref(), Some("https://imgur.com/abc"));
        let bad = harness(
            vec![status(400, json!({ "data": { "error": { "message": "Image too large", "code": 1 } }, "success": false, "status": 400 }).to_string())],
            &[],
            &[("ImgurAccountType", "Anonymous")],
        );
        let failed = bad.run(|env| imgur::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(
            failed.errors.list()[0].text,
            "Imgur upload failed: (400) Image too large"
        );
        assert_eq!(failed.url, None);
    }

    /// Covers: [F-DST-001, FS-10-07]
    #[test]
    fn a_refresh_that_fails_flags_the_account_for_reconnecting_a_later_good_refresh_clears_the_flag() {
        // Scenario: expired token, refresh answers 400 → NeedsReauth saved; then a good refresh on a flagged account
        let failing = harness(
            vec![status(400, "{}")],
            &connected(-1000),
            &[("ImgurAccountType", "User")],
        );
        failing.run(|env| imgur::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(
            failing.saved("ImgurOAuth2Info.NeedsReauth").as_deref(),
            Some("true")
        );
        let mut flagged = connected(-1000);
        flagged.push(("ImgurOAuth2Info.NeedsReauth".into(), "true".into()));
        let good = harness(
            vec![
                ok(json!({ "access_token": "NEW", "refresh_token": "RT2", "expires_in": 3600 }).to_string()),
                imgur_ok("https://i.imgur.com/abc.png", json!({})),
            ],
            &flagged,
            &[("ImgurAccountType", "User"), ("ImgurDirectLink", "false")],
        );
        good.run(|env| imgur::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(
            good.saved("ImgurOAuth2Info.NeedsReauth").as_deref(),
            Some("false")
        );
        // The flag helpers agree with the stored value
        assert!(needs_reauth(Some(&mark_needs_reauth(OAuth2Info::default()))));
    }

    /// Covers: [F-DST-001]
    #[test]
    fn the_pin_page_url_pin_exchange_and_album_listing() {
        // Scenario: authorize URL, exchange, two album pages (100 then 1)
        assert_eq!(
            imgur::authorization_url("CID"),
            "https://api.imgur.com/oauth2/authorize?client_id=CID&response_type=pin"
        );
        let exchange = harness(
            vec![ok(
                json!({ "access_token": "A", "refresh_token": "R", "expires_in": 3600 }).to_string(),
            )],
            &[],
            &[],
        );
        // The PIN exchange starts from the registered client
        let start = OAuth2Info {
            client_id: "CID".into(),
            client_secret: "S".into(),
            ..OAuth2Info::default()
        };
        let info = exchange
            .run(|env| imgur::exchange_pin(env.requester, &start, "1234", NOW as i64))
            .unwrap()
            .unwrap();
        let sent = exchange.script.sent();
        assert_eq!(info.token.map(|t| t.access_token), Some("A".to_owned()));
        assert_eq!(
            (
                sent[0].field("grant_type").as_deref(),
                sent[0].field("pin").as_deref()
            ),
            (Some("pin"), Some("1234"))
        );
        // One page of albums with `n` entries
        let page = |n: usize| {
            ok(json!({ "data": (0..n).map(|i| json!({ "id": format!("a{i}") })).collect::<Vec<_>>(), "success": true, "status": 200 }).to_string())
        };
        let albums = harness(vec![page(100), page(1)], &[], &[]);
        let account = OAuth2Info {
            client_id: "CID".into(),
            client_secret: "CSECRET".into(),
            token: Some(OAuth2Token {
                access_token: "AT".into(),
                ..OAuth2Token::default()
            }),
            needs_reauth: false,
        };
        let listed = albums
            .run(|env| imgur::get_albums(env.requester, &account, 10, 100))
            .unwrap()
            .unwrap();
        assert_eq!(listed.len(), 101);
        let urls: Vec<String> = albums.script.sent().iter().map(|s| s.url.clone()).collect();
        assert_eq!(
            urls,
            [
                "https://api.imgur.com/3/account/me/albums?page=0&perPage=100",
                "https://api.imgur.com/3/account/me/albums?page=1&perPage=100"
            ]
        );
        let refresh = harness(vec![status(400, "{}")], &[], &[]);
        let plain = OAuth2Info {
            client_id: "a".into(),
            client_secret: "b".into(),
            ..OAuth2Info::default()
        };
        assert!(
            refresh
                .run(|env| imgur::refresh_token(env.requester, &plain, NOW as i64))
                .unwrap()
                .is_none()
        );
    }

    /// Covers: [F-DST-001]
    #[test]
    fn the_definition_checks_the_account_anonymous_always_user_only_when_connected() {
        // Scenario: both account types
        let check = |pairs: &[(String, String)], kind: &str| {
            let mut all: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            all.push(("ImgurAccountType", kind));
            imgur::check_config(&MapConfig::from_pairs(&all), &keys())
        };
        assert_eq!(
            [
                check(&[], "Anonymous"),
                check(&[], "User"),
                check(&connected(3_600_000), "User")
            ],
            [true, false, true]
        );
    }
}

mod small_hosts {
    use super::*;

    /// Covers: [F-DST-006]
    #[test]
    fn vgyme_posts_the_file_with_the_user_key_and_maps_image_and_delete_links_an_error_maps_nothing() {
        // Scenario: a good answer, then error:true
        let good = Harness::new(vec![ok(json!({ "error": false, "image": "https://vgy.me/u/abc", "delete": "https://vgy.me/delete/abc" }).to_string())], &[("VgymeUserKey", "KEY")]);
        let result = good.run(|env| vgyme::upload(env, "shot.png", b"P")).unwrap();
        let sent = good.script.sent();
        assert!(sent[0].url.contains("https://vgy.me/upload"));
        assert!(sent[0].body().contains("name=\"userkey\""));
        assert_eq!(
            (result.url.as_deref(), result.deletion_url.as_deref()),
            (Some("https://vgy.me/u/abc"), Some("https://vgy.me/delete/abc"))
        );
        let bad = Harness::new(vec![ok(json!({ "error": true, "image": "x" }).to_string())], &[]);
        assert_eq!(
            bad.run(|env| vgyme::upload(env, "shot.png", b"P")).unwrap().url,
            None
        );
        // Without a key no field is sent
        assert!(!bad.script.sent()[0].body().contains("userkey"));
    }

    /// Covers: [F-DST-005]
    #[test]
    fn chevereto_reads_direct_url_or_viewer_page_with_key_and_format_fields_and_the_https_prefix_fixed() {
        // Scenario: the same answer read with directUrl on and off
        let body = json!({ "image": { "url": "https://c/i.png", "url_viewer": "https://c/view", "thumb": { "url": "https://c/t.png" } } }).to_string();
        let direct = Harness::new(
            vec![ok(body.clone())],
            &[
                ("CheveretoUploader.UploadURL", "c.example/api/1/upload"),
                ("CheveretoUploader.APIKey", "K"),
                ("CheveretoDirectURL", "true"),
            ],
        );
        let a = direct
            .run(|env| chevereto::upload(env, "shot.png", b"P"))
            .unwrap();
        let sent = direct.script.sent();
        assert_eq!(sent[0].url, "https://c.example/api/1/upload");
        assert_eq!(
            (
                sent[0].field("key").as_deref(),
                sent[0].field("format").as_deref()
            ),
            (Some("K"), Some("json"))
        );
        assert_eq!(
            (a.url.as_deref(), a.thumbnail_url.as_deref()),
            (Some("https://c/i.png"), Some("https://c/t.png"))
        );
        let page = Harness::new(
            vec![ok(body)],
            &[
                ("CheveretoUploader.UploadURL", "https://c/up"),
                ("CheveretoUploader.APIKey", "K"),
                ("CheveretoDirectURL", "false"),
            ],
        );
        assert_eq!(
            page.run(|env| chevereto::upload(env, "shot.png", b"P"))
                .unwrap()
                .url
                .as_deref(),
            Some("https://c/view")
        );
        // Both the address and the key are required
        assert!(!chevereto::check_config(&MapConfig::from_pairs(&[(
            "CheveretoUploader.UploadURL",
            "x"
        )])));
    }

    /// The address the Chevereto upload is sent to when the user configured `upload_url` (one request, answered empty).
    fn chevereto_request_url(upload_url: &str) -> String {
        let host = Harness::new(
            vec![ok("{}")],
            &[
                ("CheveretoUploader.UploadURL", upload_url),
                ("CheveretoUploader.APIKey", "K"),
            ],
        );
        // The answer is not under test here: only the address the request went to
        let _ = host.run(|env| chevereto::upload(env, "shot.png", b"P"));
        let sent = host.script.sent();
        // Exactly one request leaves, so the first record is the upload
        assert_eq!(sent.len(), 1);
        sent[0].url.clone()
    }

    /// Covers: [F-DST-005]
    #[test]
    fn chevereto_keeps_the_http_scheme_the_user_typed() {
        // Original `Chevereto.cs:69` `URLHelpers.FixPrefix(Uploader.UploadURL)`: `http://` is a known prefix (`URLHelpers.cs:47`),
        // so `FixPrefix` (`URLHelpers.cs:434-437`) leaves the address alone; the address must not be turned into https
        assert_eq!(
            chevereto_request_url("http://c.example/api/1/upload"),
            "http://c.example/api/1/upload"
        );
    }

    /// Covers: [F-DST-005]
    #[test]
    fn chevereto_keeps_the_https_scheme_the_user_typed() {
        // `https://` is a known prefix (`URLHelpers.cs:47`): `FixPrefix` returns the address unchanged
        assert_eq!(
            chevereto_request_url("https://c.example/api/1/upload"),
            "https://c.example/api/1/upload"
        );
    }

    /// Covers: [F-DST-005]
    #[test]
    fn chevereto_adds_https_to_an_address_without_a_scheme() {
        // `FixPrefix(string url, string prefix = "https://")` (`URLHelpers.cs:434`) adds the default `https://` when `HasPrefix` is false
        assert_eq!(
            chevereto_request_url("c.example/api/1/upload"),
            "https://c.example/api/1/upload"
        );
    }

    /// Covers: [F-DST-005]
    #[test]
    fn chevereto_recognises_a_known_scheme_whatever_its_letter_case_and_leaves_the_address_as_typed() {
        // `HasPrefix` compares with `StringComparison.OrdinalIgnoreCase` (`URLHelpers.cs:426`), and `FixPrefix` returns the
        // original text, so `HTTP://` is neither re-prefixed nor lower-cased
        assert_eq!(
            chevereto_request_url("HTTP://c.example/api/1/upload"),
            "HTTP://c.example/api/1/upload"
        );
    }

    /// Covers: [F-DST-005]
    #[test]
    fn chevereto_leaves_an_ftp_scheme_as_typed() {
        // `URLPrefixes` (`URLHelpers.cs:47`) also lists `ftp://`: `FixPrefix` adds nothing to it
        assert_eq!(
            chevereto_request_url("ftp://c.example/api/1/upload"),
            "ftp://c.example/api/1/upload"
        );
    }

    /// Covers: [F-DST-005]
    #[test]
    fn chevereto_leaves_a_protocol_relative_address_as_typed() {
        // `URLPrefixes` (`URLHelpers.cs:47`) also lists `//`: `FixPrefix` adds nothing to it
        assert_eq!(
            chevereto_request_url("//c.example/api/1/upload"),
            "//c.example/api/1/upload"
        );
    }

    /// Covers: [F-DST-002]
    #[test]
    fn imageshack_maps_the_image_and_thumbnail_addresses_an_error_answer_is_reported_with_its_code() {
        // Scenario: success, then the API's error object
        let settings = [
            ("ImageShackSettings.Auth_token", "TOK"),
            ("ImageShackSettings.IsPublic", "true"),
            ("ImageShackSettings.ThumbnailWidth", "100"),
            ("ImageShackSettings.ThumbnailHeight", "50"),
        ];
        let good = Harness::new(vec![ok(json!({ "success": true, "result": { "images": [{ "server": 5, "bucket": 6, "filename": "a.png" }] } }).to_string())], &settings)
            .with_keys(ApiKeys { image_shack_key: "DEV".into(), ..ApiKeys::default() });
        let result = good.run(|env| imageshack::upload(env, "shot.png", b"P")).unwrap();
        let sent = good.script.sent();
        assert_eq!(
            (
                sent[0].field("api_key").as_deref(),
                sent[0].field("public").as_deref()
            ),
            (Some("DEV"), Some("y"))
        );
        assert_eq!(
            (result.url.as_deref(), result.thumbnail_url.as_deref()),
            (
                Some("https://imagizer.imageshack.com/a/img5/6/a.png"),
                Some("https://imagizer.imageshack.us/v2/100x50q90/5/a.png")
            )
        );
        let bad = Harness::new(
            vec![ok(
                json!({ "success": false, "error": { "error_code": 7, "error_message": "Nope" } })
                    .to_string(),
            )],
            &settings,
        );
        let failed = bad.run(|env| imageshack::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(failed.url, None);
        assert!(failed.errors.to_text().contains("Error code: 7"));
    }

    /// Covers: [F-DST-002]
    #[test]
    fn imageshack_login_needs_both_user_name_and_password_and_returns_the_token() {
        // Scenario: missing password → no request; then a good login
        let none = Harness::new(vec![], &[]);
        assert_eq!(
            none.run(|env| imageshack::login(env.requester, "u", "")).unwrap(),
            None
        );
        assert!(none.script.sent().is_empty());
        let good = Harness::new(
            vec![ok(json!({ "result": { "auth_token": "T2" } }).to_string())],
            &[],
        );
        assert_eq!(
            good.run(|env| imageshack::login(env.requester, "u", "p"))
                .unwrap()
                .as_deref(),
            Some("T2")
        );
    }
}

/// An OAuth 1 account of the `$TS` tests.
fn oauth(connected: bool) -> OAuth1Info {
    // An account with or without its user token
    OAuth1Info {
        consumer_key: "CK".into(),
        consumer_secret: "CS".into(),
        // The user token and secret only exist for a connected account
        user_token: if connected { "UT".into() } else { String::new() },
        // Same for the secret
        user_secret: if connected { "US".into() } else { String::new() },
        ..OAuth1Info::default()
    }
}

/// The settings of a connected Flickr account.
const FLICKR_ACCOUNT: [(&str, &str); 4] = [
    ("FlickrOAuthInfo.ConsumerKey", "CK"),
    ("FlickrOAuthInfo.ConsumerSecret", "CS"),
    ("FlickrOAuthInfo.UserToken", "UT"),
    ("FlickrOAuthInfo.UserSecret", "US"),
];

mod flickr_tests {
    use super::*;

    /// The sizes answer of the `$TS` tests.
    fn sizes() -> String {
        json!({ "sizes": { "size": [{ "source": "https://s/small.jpg", "url": "https://p/small" }, { "source": "https://s/big.jpg", "url": "https://p/big" }] } }).to_string()
    }

    /// Covers: [F-DST-003]
    #[test]
    fn signs_the_upload_as_form_fields_reads_the_photo_id_and_asks_for_the_sizes_the_last_size_is_the_result()
    {
        // Scenario: upload answer with a photo id, then the getSizes JSON
        let mut pairs = FLICKR_ACCOUNT.to_vec();
        pairs.extend([
            ("FlickrSettings.DirectLink", "true"),
            ("FlickrSettings.Title", "T"),
            ("FlickrSettings.IsPublic", "1"),
        ]);
        let h = Harness::new(
            vec![ok("<rsp stat=\"ok\"><photoid>123</photoid></rsp>"), ok(sizes())],
            &pairs,
        );
        let result = h.run(|env| flickr::upload(env, "shot.png", b"P")).unwrap();
        let sent = h.script.sent();
        assert_eq!(sent[0].url, "https://up.flickr.com/services/upload/");
        assert!(sent[0].field("oauth_signature").is_some());
        assert_eq!(sent[0].field("title").as_deref(), Some("T"));
        assert!(!sent[0].body().contains("name=\"description\""));
        assert!(sent[1].url.contains("photo_id=123"));
        assert_eq!(result.url.as_deref(), Some("https://s/big.jpg"));
        // The page address when direct links are off
        let mut page_pairs = FLICKR_ACCOUNT.to_vec();
        page_pairs.push(("FlickrSettings.DirectLink", "false"));
        let page = Harness::new(
            vec![ok("<rsp stat=\"ok\"><photoid>1</photoid></rsp>"), ok(sizes())],
            &page_pairs,
        );
        assert_eq!(
            page.run(|env| flickr::upload(env, "shot.png", b"P"))
                .unwrap()
                .url
                .as_deref(),
            Some("https://p/big")
        );
    }

    /// Covers: [F-DST-003]
    #[test]
    fn a_failed_answer_carries_flickrs_message_and_no_url() {
        // Scenario: stat=fail with an err element
        let h = Harness::new(
            vec![ok(
                "<rsp stat=\"fail\"><err code=\"98\" msg=\"Login failed\"/></rsp>",
            )],
            &FLICKR_ACCOUNT,
        );
        let result = h.run(|env| flickr::upload(env, "shot.png", b"P")).unwrap();
        assert_eq!(result.url, None);
        assert!(result.errors.to_text().contains("Login failed"));
    }

    /// Covers: [F-DST-003]
    #[test]
    fn authorization_asks_for_write_permission_and_the_access_step_stores_the_user_token() {
        // Scenario: request token, then access token
        let first = Harness::new(vec![ok("oauth_token=RT&oauth_token_secret=RS")], &[]);
        let (url, info) = first
            .run(|env| flickr::authorization_url(env, &oauth(false)))
            .unwrap()
            .unwrap();
        assert_eq!(
            url,
            "https://www.flickr.com/services/oauth/authorize?oauth_token=RT&perms=write"
        );
        assert_eq!(
            (info.auth_token.as_str(), info.auth_secret.as_str()),
            ("RT", "RS")
        );
        assert!(first.script.sent()[0].url.contains("oauth_callback="));
        let second = Harness::new(vec![ok("oauth_token=UT2&oauth_token_secret=US2")], &[]);
        let start = OAuth1Info {
            auth_token: "RT".into(),
            auth_secret: "RS".into(),
            ..oauth(false)
        };
        let info = second
            .run(|env| flickr::access_token(env, &start, "VER"))
            .unwrap()
            .unwrap();
        assert_eq!(
            (info.user_token.as_str(), info.user_secret.as_str()),
            ("UT2", "US2")
        );
    }

    /// Covers: [F-DST-003]
    #[test]
    fn the_definition_needs_a_connected_account() {
        // Scenario: consumer only, then connected
        assert!(!flickr::check_config(&MapConfig::from_pairs(&[(
            "FlickrOAuthInfo.ConsumerKey",
            "CK"
        )])));
        assert!(flickr::check_config(&MapConfig::from_pairs(&FLICKR_ACCOUNT)));
    }
}

mod photobucket_tests {
    use super::*;

    /// The settings of a connected Photobucket account in the sub-domain `api123`.
    const ACCOUNT: [(&str, &str); 7] = [
        ("PhotobucketOAuthInfo.ConsumerKey", "CK"),
        ("PhotobucketOAuthInfo.ConsumerSecret", "CS"),
        ("PhotobucketOAuthInfo.UserToken", "UT"),
        ("PhotobucketOAuthInfo.UserSecret", "US"),
        ("PhotobucketAccountInfo.Subdomain", "api123.photobucket.com"),
        ("PhotobucketAccountInfo.AlbumList.0", "alb"),
        ("PhotobucketAccountInfo.ActiveAlbumID", "0"),
    ];

    /// Covers: [F-DST-004]
    #[test]
    fn uploads_to_the_accounts_sub_domain_into_the_active_album_and_maps_url_and_thumbnail() {
        // Scenario: XML answer with content/url and content/thumb
        let h = Harness::new(
            vec![ok(
                "<response><content><url>https://i/a.png</url><thumb>https://i/t.png</thumb></content></response>",
            )],
            &ACCOUNT,
        );
        let result = h.run(|env| photobucket::upload(env, "shot.png", b"P")).unwrap();
        let sent = h.script.sent();
        assert!(
            sent[0]
                .url
                .contains("http://api123.photobucket.com/album/!/upload"),
            "{}",
            sent[0].url
        );
        assert!(sent[0].url.contains("id=alb"));
        assert_eq!(
            (result.url.as_deref(), result.thumbnail_url.as_deref()),
            (Some("https://i/a.png"), Some("https://i/t.png"))
        );
    }

    /// Covers: [F-DST-004]
    #[test]
    fn authorization_signs_the_request_token_with_post_the_access_answer_names_the_sub_domain() {
        // Scenario: request token (POST), then an access answer with subdomain and username
        let first = Harness::new(vec![ok("oauth_token=RT&oauth_token_secret=RS")], &[]);
        let (url, _) = first
            .run(|env| photobucket::authorization_url(env, &oauth(false)))
            .unwrap()
            .unwrap();
        assert_eq!(first.script.sent()[0].method, "POST");
        assert_eq!(url, "http://photobucket.com/apilogin/login?oauth_token=RT");
        let second = Harness::new(
            vec![ok(
                "oauth_token=UT2&oauth_token_secret=US2&subdomain=api9.photobucket.com&username=bob",
            )],
            &[],
        );
        let start = OAuth1Info {
            auth_token: "RT".into(),
            auth_secret: "RS".into(),
            ..oauth(false)
        };
        let access = second
            .run(|env| photobucket::access_token(env, &start, "VER"))
            .unwrap()
            .unwrap();
        assert_eq!(
            (
                access.info.user_token.as_str(),
                access.subdomain.as_str(),
                access.album_id.as_deref()
            ),
            ("UT2", "api9.photobucket.com", Some("bob"))
        );
        // An answer without a sub-domain is an incomplete login
        let partial = Harness::new(vec![ok("oauth_token=UT2&oauth_token_secret=US2")], &[]);
        assert!(
            partial
                .run(|env| photobucket::access_token(env, &start, "VER"))
                .unwrap()
                .is_none()
        );
    }

    /// Covers: [F-DST-004]
    #[test]
    fn creating_an_album_succeeds_on_status_ok() {
        // Scenario: OK answer, then an error answer
        let account = photobucket::Account {
            subdomain: "api123.photobucket.com".into(),
        };
        let good = Harness::new(vec![ok("<response><status>OK</status></response>")], &[]);
        assert!(
            good.run(|env| photobucket::create_album(env, &oauth(true), &account, "alb", "Name"))
                .unwrap()
        );
        let bad = Harness::new(vec![ok("<response><status>Exception</status></response>")], &[]);
        assert!(
            !bad.run(|env| photobucket::create_album(env, &oauth(true), &account, "alb", "Name"))
                .unwrap()
        );
    }
}
