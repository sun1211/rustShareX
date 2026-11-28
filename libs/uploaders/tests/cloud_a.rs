//! `$TS` `destinations/cloud-a.test.ts` ported: Dropbox, OneDrive, Google Drive and Box, over a fake HTTP server (no code
//! under test is mocked).
//!
//! Original: `FileUploaders/{Dropbox,OneDrive,GoogleDrive,Box}.cs`. Ported from: `$TS packages/core/test/uploaders/destinations/cloud-a.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Answer, Harness, NOW, iso_at, ok, status};
use serde_json::{Value, json};
use sx_http_codec::oauth2::{OAuth2Info, OAuth2Token};
use sx_http_codec::pkce::{code_challenge_s256, create_code_verifier};
use sx_uploaders::destinations::cloud::{box_com, dropbox, google_drive, onedrive};

/// The settings of a connected account under `member`; `expire` moves the token's end from now.
fn connected(member: &str, expire: i64) -> Vec<(String, String)> {
    let rows = [
        ("Client_ID", "CID".to_owned()),
        ("Client_Secret", "CS".to_owned()),
        ("Token.access_token", "AT".to_owned()),
        ("Token.refresh_token", "RT".to_owned()),
        ("Token.expires_in", "3600".to_owned()),
        ("Token.ExpireDate", iso_at(expire)),
    ];
    rows.into_iter()
        .map(|(name, value)| (format!("{member}.{name}"), value))
        .collect()
}

/// A harness over an account plus the destination's own settings.
fn harness(answers: Vec<Answer>, account: Vec<(String, String)>, extra: &[(&str, &str)]) -> Harness {
    let mut all: Vec<(&str, &str)> = account.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    all.extend_from_slice(extra);
    Harness::new(answers, &all)
}

/// The account as the OAuth value the helpers take.
fn info(expire: i64) -> OAuth2Info {
    OAuth2Info {
        client_id: "CID".into(),
        client_secret: "CS".into(),
        token: Some(OAuth2Token {
            access_token: "AT".into(),
            refresh_token: Some("RT".into()),
            expires_in: 3600,
            token_type: None,
            scope: None,
            expire_date: Some(iso_at(expire)),
        }),
        needs_reauth: false,
    }
}

/// The token answer of a refresh.
fn new_token() -> Answer {
    ok(json!({ "access_token": "NEW", "expires_in": 3600 }).to_string())
}

/// The sent JSON body.
fn json_of(sent: &common::Sent) -> Value {
    serde_json::from_str(&sent.body()).unwrap()
}

mod dropbox_tests {
    use super::*;

    /// The upload settings that switch links on or off.
    fn options(
        path: &'static str,
        link: &'static str,
        direct: &'static str,
    ) -> [(&'static str, &'static str); 3] {
        [
            ("DropboxUploadPath", path),
            ("DropboxAutoCreateShareableLink", link),
            ("DropboxUseDirectLink", direct),
        ]
    }

    /// Covers: [F-DST-021]
    #[test]
    fn verify_path_normalises_slashes_and_appends_the_file_name() {
        // The original's cases in one list
        let got = [
            dropbox::verify_path("ShareX/2026", ""),
            dropbox::verify_path("\\a\\b\\ ", ""),
            dropbox::verify_path("/a/", "f.png"),
            dropbox::verify_path("", "f.png"),
            dropbox::verify_path("", ""),
        ];
        assert_eq!(got, ["/ShareX/2026", "/a/b", "/a/f.png", "f.png", ""]);
    }

    /// Covers: [F-DST-021]
    #[test]
    fn uploads_with_the_arg_in_the_query_overwrite_mode_a_name_pattern_folder_and_a_shared_link() {
        let h = harness(
            vec![
                ok(json!({ "path_display": "/ShareX/2023/shot.png" }).to_string()),
                ok(json!({ "url": "https://www.dropbox.com/scl/fi/abc/shot.png?rlkey=1&dl=0" }).to_string()),
            ],
            connected("DropboxOAuth2Info", 3_600_000),
            &options("ShareX/%y", "true", "false"),
        );
        let result = h.run(|env| dropbox::upload(env, "shot.png", b"x")).unwrap();
        let sent = h.script.sent();
        // The argument rides in the query, the token in the header
        assert!(
            sent[0]
                .url
                .starts_with("https://content.dropboxapi.com/2/files/upload?arg=")
        );
        assert_eq!(sent[0].header("Authorization"), Some("Bearer AT"));
        let arg =
            sx_http_codec::url_encoding::percent_decode(sent[0].url.split("arg=").nth(1).unwrap()).unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&arg).unwrap(),
            json!({ "path": "/ShareX/2023/shot.png", "mode": "overwrite", "autorename": false, "mute": true })
        );
        assert_eq!(
            json_of(&sent[1]),
            json!({ "path": "/ShareX/2023/shot.png", "settings": { "requested_visibility": "public" } })
        );
        assert_eq!(
            result.url.as_deref(),
            Some("https://www.dropbox.com/scl/fi/abc/shot.png?rlkey=1&dl=0")
        );
    }

    /// Covers: [F-DST-021]
    #[test]
    fn direct_link_rewrites_new_style_links_old_style_links_have_none_no_link_option_expects_no_url() {
        let direct = harness(
            vec![
                ok(json!({ "path_display": "/a.png" }).to_string()),
                ok(json!({ "url": "https://www.dropbox.com/scl/fi/abc/a.png?rlkey=1" }).to_string()),
            ],
            connected("DropboxOAuth2Info", 3_600_000),
            &options("", "true", "true"),
        );
        let url = direct.run(|env| dropbox::upload(env, "a.png", b"x")).unwrap().url;
        assert_eq!(
            url.as_deref(),
            Some("https://dl.dropboxusercontent.com/scl/fi/abc/a.png?rlkey=1")
        );
        // An old-style link has no direct form
        let old = harness(
            vec![
                ok(json!({ "path_display": "/a.png" }).to_string()),
                ok(json!({ "url": "https://www.dropbox.com/s/abc/a.png" }).to_string()),
            ],
            connected("DropboxOAuth2Info", 3_600_000),
            &options("", "true", "true"),
        );
        assert_eq!(
            old.run(|env| dropbox::upload(env, "a.png", b"x")).unwrap().url,
            None
        );
        // Links off: nothing but the upload is sent and no URL is expected
        let off = harness(
            vec![ok(json!({ "path_display": "/a.png" }).to_string())],
            connected("DropboxOAuth2Info", 3_600_000),
            &options("", "false", "false"),
        );
        let result = off.run(|env| dropbox::upload(env, "a.png", b"x")).unwrap();
        assert_eq!((result.url, result.is_url_expected), (None, false));
        assert_eq!(off.script.sent().len(), 1);
    }

    /// Covers: [F-DST-021]
    #[test]
    fn an_existing_shared_link_is_looked_up_after_dropbox_refuses_a_second_one() {
        let h = harness(
            vec![
                ok(json!({ "path_display": "/a.png" }).to_string()),
                status(
                    409,
                    r#"{"error_summary":"shared_link_already_exists/..","error":{".tag":"shared_link_already_exists"}}"#,
                ),
                ok(
                    json!({ "links": [{ "url": "https://www.dropbox.com/scl/fi/zzz/a.png?rlkey=2" }] })
                        .to_string(),
                ),
            ],
            connected("DropboxOAuth2Info", 3_600_000),
            &options("", "true", "false"),
        );
        let result = h.run(|env| dropbox::upload(env, "a.png", b"x")).unwrap();
        assert_eq!(
            json_of(&h.script.sent()[2]),
            json!({ "path": "/a.png", "direct_only": true })
        );
        assert_eq!(
            result.url.as_deref(),
            Some("https://www.dropbox.com/scl/fi/zzz/a.png?rlkey=2")
        );
    }

    /// Covers: [F-DST-021]
    #[test]
    fn refuses_a_file_over_the_150_mb_limit_before_sending_anything() {
        let h = harness(
            vec![],
            connected("DropboxOAuth2Info", 3_600_000),
            &options("", "false", "false"),
        );
        // One byte over the limit
        let big = vec![0_u8; 150_000_001];
        let result = h.run(|env| dropbox::upload(env, "big.bin", &big)).unwrap();
        assert_eq!(
            result.errors.to_text(),
            "Uploads through the API have a 150 MB limit."
        );
        assert!(h.script.sent().is_empty());
    }

    /// Covers: [F-DST-021]
    #[test]
    fn authorization_token_exchange_and_the_account_helpers() {
        assert_eq!(
            dropbox::authorization_url("CID"),
            "https://www.dropbox.com/oauth2/authorize?response_type=code&client_id=CID"
        );
        let code = Harness::new(
            vec![ok(
                json!({ "access_token": "T", "token_type": "bearer" }).to_string()
            )],
            &[],
        );
        let account = OAuth2Info {
            client_id: "CID".into(),
            client_secret: "CS".into(),
            ..OAuth2Info::default()
        };
        let got = code
            .run(|env| dropbox::access_token(env.requester, &account, "CODE", NOW as i64))
            .unwrap()
            .unwrap();
        assert_eq!(got.token.unwrap().access_token, "T");
        // A deleted entry does not exist; a file does
        let present = Harness::new(vec![ok(json!({ ".tag": "file" }).to_string())], &[]);
        assert!(
            present
                .run(|env| dropbox::exists(env.requester, &info(3_600_000), "/a"))
                .unwrap()
        );
        let gone = Harness::new(vec![ok(json!({ ".tag": "deleted" }).to_string())], &[]);
        assert!(
            !gone
                .run(|env| dropbox::exists(env.requester, &info(3_600_000), "/a"))
                .unwrap()
        );
        // Without an account nothing is sent
        let none = Harness::new(vec![], &[]);
        assert_eq!(
            none.run(|env| dropbox::list_shared_links(env.requester, &OAuth2Info::default(), "/a", false))
                .unwrap(),
            None
        );
        assert!(!dropbox::check_config(&none.config));
    }
}

mod onedrive_tests {
    use super::*;

    /// The upload settings.
    fn options(
        folder: &'static str,
        link: &'static str,
        direct: &'static str,
    ) -> [(&'static str, &'static str); 3] {
        [
            ("OneDriveV2SelectedFolder.id", folder),
            ("OneDriveAutoCreateShareableLink", link),
            ("OneDriveUseDirectLink", direct),
        ]
    }

    /// Covers: [F-DST-023]
    #[test]
    fn creates_a_session_sends_the_segments_with_content_range_and_returns_an_embed_or_view_link() {
        let h = harness(
            vec![
                ok(json!({ "uploadUrl": "https://upload.example/s1" }).to_string()),
                status(202, "{}"),
                status(202, "{}"),
                status(
                    201,
                    json!({ "id": "ITEM", "webUrl": "https://1drv.ms/x" }).to_string(),
                ),
                ok(json!({ "link": { "webUrl": "https://1drv.ms/embed" } }).to_string()),
            ],
            connected("OneDriveV2OAuth2Info", 3_600_000),
            &options("FOLDER", "true", "true"),
        );
        let result = h
            .run(|env| onedrive::upload_with(env, "my shot.png", b"0123456789", 4))
            .unwrap();
        let sent = h.script.sent();
        assert_eq!(
            sent[0].url,
            "https://graph.microsoft.com/v1.0/me/drive/items/FOLDER:/my%20shot.png:/createUploadSession"
        );
        assert_eq!(
            json_of(&sent[0]),
            json!({ "item": { "@microsoft.graph.conflictBehavior": "replace" } })
        );
        // Three segments of the 10 bytes
        let segments: Vec<(String, String, Option<String>, String)> = sent[1..4]
            .iter()
            .map(|r| {
                (
                    r.method.clone(),
                    r.url.clone(),
                    r.header("Content-Range").map(str::to_owned),
                    r.body(),
                )
            })
            .collect();
        let range = |text: &str, body: &str| {
            (
                "PUT".to_owned(),
                "https://upload.example/s1".to_owned(),
                Some(text.to_owned()),
                body.to_owned(),
            )
        };
        assert_eq!(
            segments,
            vec![
                range("bytes 0-3/10", "0123"),
                range("bytes 4-7/10", "4567"),
                range("bytes 8-9/10", "89")
            ]
        );
        assert_eq!(
            json_of(&sent[4]),
            json!({ "type": "embed", "scope": "anonymous" })
        );
        assert_eq!(result.url.as_deref(), Some("https://1drv.ms/embed"));
    }

    /// Covers: [F-DST-023]
    #[test]
    fn a_failed_segment_deletes_the_session_without_links_the_items_page_is_the_url_the_root_is_used_without_a_folder()
     {
        let bad = harness(
            vec![
                ok(json!({ "uploadUrl": "https://upload.example/s2" }).to_string()),
                status(202, "{}"),
                status(500, "boom"),
                ok(""),
            ],
            connected("OneDriveV2OAuth2Info", 3_600_000),
            &options("", "false", "false"),
        );
        let failed = bad
            .run(|env| onedrive::upload_with(env, "a.bin", b"01234567", 4))
            .unwrap();
        let sent = bad.script.sent();
        assert!(
            sent[0]
                .url
                .contains("/v1.0/me/drive/root:/a.bin:/createUploadSession")
        );
        // The last request drops the session
        let last = sent.last().unwrap();
        assert_eq!(
            (last.method.as_str(), last.url.as_str()),
            ("DELETE", "https://upload.example/s2")
        );
        assert_eq!((failed.is_success, failed.url), (false, None));
        // A single segment without a link gives the item's page
        let good = harness(
            vec![
                ok(json!({ "uploadUrl": "https://upload.example/s3" }).to_string()),
                status(
                    201,
                    json!({ "id": "I", "webUrl": "https://1drv.ms/page" }).to_string(),
                ),
            ],
            connected("OneDriveV2OAuth2Info", 3_600_000),
            &options("", "false", "false"),
        );
        assert_eq!(
            good.run(|env| onedrive::upload(env, "a.bin", b"xy"))
                .unwrap()
                .url
                .as_deref(),
            Some("https://1drv.ms/page")
        );
    }

    /// Covers: [F-DST-023]
    #[test]
    fn an_expired_token_is_refreshed_and_saved_first_a_missing_login_explains_itself() {
        let refreshing = harness(
            vec![
                new_token(),
                ok(json!({ "uploadUrl": "https://upload.example/s4" }).to_string()),
                status(
                    201,
                    json!({ "id": "I", "webUrl": "https://1drv.ms/p" }).to_string(),
                ),
            ],
            connected("OneDriveV2OAuth2Info", -1000),
            &options("", "false", "false"),
        );
        refreshing
            .run(|env| onedrive::upload(env, "a.bin", b"x"))
            .unwrap();
        let sent = refreshing.script.sent();
        assert_eq!(
            sent[0].url,
            "https://login.microsoftonline.com/common/oauth2/v2.0/token"
        );
        assert_eq!(sent[1].header("Authorization"), Some("Bearer NEW"));
        assert_eq!(
            refreshing
                .saved("OneDriveV2OAuth2Info.Token.access_token")
                .as_deref(),
            Some("NEW")
        );
        // No account at all
        let none = harness(vec![], vec![], &options("", "false", "false"));
        let result = none.run(|env| onedrive::upload(env, "a.bin", b"x")).unwrap();
        assert_eq!(result.errors.to_text(), "Login is required.");
    }

    /// Covers: [F-DST-023]
    #[test]
    fn authorization_url_with_and_without_pkce_code_exchange_links_and_the_folder_list() {
        assert_eq!(
            onedrive::authorization_url("CID", None),
            "https://login.microsoftonline.com/common/oauth2/v2.0/authorize?client_id=CID&scope=offline_access+files.readwrite&response_type=code&redirect_uri=https%3a%2f%2fgetsharex.com%2fcallback%2f"
        );
        // The proof key from a fixed random source
        let verifier = create_code_verifier(&[3_u8; 64]).unwrap();
        let proof = onedrive::ProofKey {
            code_challenge: code_challenge_s256(&verifier),
            code_verifier: verifier,
            challenge_method: "S256".into(),
        };
        assert!(
            onedrive::authorization_url("CID", Some(&proof)).contains(&format!(
                "code_challenge={}&code_challenge_method=S256",
                proof.code_challenge
            ))
        );
        let exchange = Harness::new(vec![new_token()], &[]);
        let account = OAuth2Info {
            client_id: "CID".into(),
            client_secret: "CS".into(),
            ..OAuth2Info::default()
        };
        let got = exchange
            .run(|env| onedrive::access_token(env.requester, &account, "CODE", NOW as i64, Some(&proof)))
            .unwrap()
            .unwrap();
        // HttpUtility-style encoding writes the tilde as %7e
        let verifier_sent = proof.code_verifier.replace('~', "%7e");
        assert!(
            exchange.script.sent()[0]
                .body()
                .contains(&format!("code_verifier={verifier_sent}"))
        );
        assert_eq!(got.token.unwrap().access_token, "NEW");
        // The link kind defaults to view
        let link = Harness::new(
            vec![ok(
                json!({ "link": { "webUrl": "https://1drv.ms/v" } }).to_string()
            )],
            &[],
        );
        assert_eq!(
            link.run(|env| onedrive::create_link(env.requester, &info(3_600_000), "I", "view"))
                .unwrap()
                .as_deref(),
            Some("https://1drv.ms/v")
        );
        assert_eq!(json_of(&link.script.sent()[0])["type"], "view");
        // Folders use select and filter
        let folders = Harness::new(
            vec![ok(json!({ "value": [{ "id": "1", "name": "Docs" }] }).to_string())],
            &[],
        );
        let list = folders
            .run(|env| onedrive::folders(env.requester, &info(3_600_000), "", NOW as i64))
            .unwrap();
        assert_eq!(list, Some(vec![("1".to_owned(), "Docs".to_owned())]));
        assert!(
            folders.script.sent()[0]
                .url
                .contains("/me/drive/root/children?select=id%2cname&filter=folder+ne+null")
        );
        assert!(!onedrive::check_config(&folders.config));
    }
}

mod google_drive_tests {
    use super::*;

    /// The file answer of an upload.
    fn file_answer() -> Answer {
        ok(json!({
            "id": "FID",
            "webViewLink": "https://drive.google.com/file/d/FID/view",
            "webContentLink": "https://drive.google.com/uc?id=FID&export=download",
        })
        .to_string())
    }

    /// The upload settings.
    fn options<'a>(
        public: &'a str,
        direct: &'a str,
        folder: &'a str,
        drive: &'a str,
    ) -> [(&'a str, &'a str); 5] {
        [
            ("GoogleDriveIsPublic", public),
            ("GoogleDriveDirectLink", direct),
            (
                "GoogleDriveUseFolder",
                // Only a chosen folder turns the folder setting on
                if folder.is_empty() { "false" } else { "true" },
            ),
            ("GoogleDriveFolderID", folder),
            ("GoogleDriveSelectedDrive.id", drive),
        ]
    }

    /// Covers: [F-DST-024]
    #[test]
    fn sends_metadata_and_file_as_multipart_related_public_files_get_the_reader_anyone_permission() {
        let h = harness(
            vec![file_answer(), ok("")],
            connected("GoogleDriveOAuth2Info", 3_600_000),
            &options("true", "false", "FOLDER", "DRIVE"),
        );
        let result = h.run(|env| google_drive::upload(env, "a.png", b"x")).unwrap();
        let sent = h.script.sent();
        assert_eq!(
            sent[0].url,
            "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id,webViewLink,webContentLink&supportsAllDrives=true"
        );
        assert!(
            sent[0]
                .header("Content-Type")
                .unwrap()
                .starts_with("multipart/related; boundary=")
        );
        assert!(
            sent[0]
                .body()
                .contains(r#"{"name":"a.png","driveId":"DRIVE","parents":["FOLDER"]}"#)
        );
        assert_eq!(
            sent[1].url,
            "https://www.googleapis.com/drive/v3/files/FID/permissions?supportsAllDrives=true"
        );
        // .NET's bool text
        assert_eq!(
            json_of(&sent[1]),
            json!({ "role": "reader", "type": "anyone", "allowFileDiscovery": "False" })
        );
        assert_eq!(
            result.url.as_deref(),
            Some("https://drive.google.com/file/d/FID/view")
        );
    }

    /// Covers: [F-DST-024]
    #[test]
    fn direct_link_drops_the_export_parameter_metadata_falls_back_to_the_drive_as_parent_or_just_the_name() {
        let h = harness(
            vec![file_answer()],
            connected("GoogleDriveOAuth2Info", 3_600_000),
            &options("false", "true", "", ""),
        );
        // One request: no permission call without the public flag
        let result = h.run(|env| google_drive::upload(env, "shot.png", b"x")).unwrap();
        assert_eq!(h.script.sent().len(), 1);
        assert_eq!(result.url.as_deref(), Some("https://drive.google.com/uc?id=FID"));
        assert_eq!(
            google_drive::direct_link("https://x.example/u?a=1&export=view&b=2"),
            "https://x.example/u?a=1&b=2"
        );
        assert_eq!(google_drive::metadata("n", "", ""), r#"{"name":"n"}"#);
        assert_eq!(
            google_drive::metadata("n", "", "D"),
            r#"{"name":"n","driveId":"D","parents":["D"]}"#
        );
    }

    /// Covers: [F-DST-024]
    #[test]
    fn refreshes_an_expired_token_with_the_google_endpoint_a_missing_login_explains_itself() {
        let refreshing = harness(
            vec![new_token(), file_answer()],
            connected("GoogleDriveOAuth2Info", -1000),
            &options("false", "false", "", ""),
        );
        // The expired token is refreshed before the upload
        refreshing
            .run(|env| google_drive::upload(env, "a.png", b"x"))
            .unwrap();
        assert_eq!(
            refreshing.script.sent()[0].url,
            "https://oauth2.googleapis.com/token"
        );
        assert_eq!(
            refreshing
                .saved("GoogleDriveOAuth2Info.Token.access_token")
                .as_deref(),
            Some("NEW")
        );
        let none = harness(vec![], vec![], &options("false", "false", "", ""));
        let result = none.run(|env| google_drive::upload(env, "a.png", b"x")).unwrap();
        assert_eq!(result.errors.to_text(), "Login is required.");
        assert!(!google_drive::check_config(&none.config));
    }

    /// Covers: [F-DST-024]
    #[test]
    fn lists_writable_folders_and_shared_drives_across_pages() {
        let folders = Harness::new(
            vec![
                ok(json!({ "files": [{ "id": "1", "name": "A" }], "nextPageToken": "P2" }).to_string()),
                ok(json!({ "files": [{ "id": "2", "name": "B" }] }).to_string()),
            ],
            &[],
        );
        let got = folders
            .run(|env| google_drive::folders(env.requester, &info(3_600_000), NOW as i64, "", false, true))
            .unwrap()
            .unwrap();
        assert_eq!(got.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["1", "2"]);
        let sent = folders.script.sent();
        let query = sx_http_codec::url_encoding::percent_decode(&sent[0].url.replace('+', " ")).unwrap();
        assert!(query.contains(
            "q=mimeType = 'application/vnd.google-apps.folder' and trashed = false and 'me' in writers"
        ));
        assert!(sent[1].url.contains("pageToken=P2"));
        // A shared drive has its own corpus and no writers filter
        let shared = Harness::new(vec![ok(json!({ "files": [] }).to_string())], &[]);
        shared
            .run(|env| {
                google_drive::folders(env.requester, &info(3_600_000), NOW as i64, "DRIVE", false, true)
            })
            .unwrap();
        let url = shared.script.sent()[0].url.clone();
        assert!(
            url.contains("driveId=DRIVE&corpora=drive&supportsAllDrives=true&includeItemsFromAllDrives=true")
        );
        let decoded = sx_http_codec::url_encoding::percent_decode(&url.replace('+', " ")).unwrap();
        assert!(!decoded.contains("'me' in writers"));
        // Two pages of shared drives
        let drives = Harness::new(
            vec![
                ok(json!({ "drives": [{ "id": "D1", "name": "Team" }], "nextPageToken": "N" }).to_string()),
                ok(json!({ "drives": [{ "id": "D2", "name": "Ops" }] }).to_string()),
            ],
            &[],
        );
        let all = drives
            .run(|env| google_drive::drives(env.requester, &info(3_600_000), NOW as i64))
            .unwrap()
            .unwrap();
        assert_eq!(
            all.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
            ["D1", "D2"]
        );
    }
}

mod box_tests {
    use super::*;

    /// The upload answer with one entry.
    fn uploaded() -> Answer {
        ok(json!({ "entries": [{ "id": "F1", "parent": { "id": "P1" } }] }).to_string())
    }

    /// The upload settings.
    fn options<'a>(folder: &'a str, share: &'a str, level: &'a str) -> [(&'a str, &'a str); 3] {
        [
            ("BoxSelectedFolder.id", folder),
            ("BoxShare", share),
            ("BoxShareAccessLevel", level),
        ]
    }

    /// Covers: [F-DST-026]
    #[test]
    fn uploads_into_the_folder_root_by_default_and_creates_a_shared_link_with_the_lower_case_access_level() {
        let h = harness(
            vec![
                uploaded(),
                ok(json!({ "shared_link": { "url": "https://app.box.com/s/abc" } }).to_string()),
            ],
            connected("BoxOAuth2Info", 3_600_000),
            &options("", "true", "Company"),
        );
        // The upload goes to the root folder with the file name as the form field
        let result = h.run(|env| box_com::upload(env, "shot.png", b"x")).unwrap();
        let sent = h.script.sent();
        assert_eq!(sent[0].url, "https://upload.box.com/api/2.0/files/content");
        assert!(sent[0].body().contains("name=\"parent_id\"\r\n\r\n0"));
        assert!(
            sent[0]
                .body()
                .contains("name=\"filename\"; filename=\"shot.png\"")
        );
        assert_eq!(
            (sent[1].method.as_str(), sent[1].url.as_str(), sent[1].body()),
            (
                "PUT",
                "https://api.box.com/2.0/files/F1",
                r#"{"shared_link": {"access": "company"}}"#.to_owned()
            )
        );
        assert_eq!(result.url.as_deref(), Some("https://app.box.com/s/abc"));
    }

    /// Covers: [F-DST-026]
    #[test]
    fn without_sharing_the_url_is_the_files_page_in_the_web_app() {
        let h = harness(
            vec![uploaded()],
            connected("BoxOAuth2Info", 3_600_000),
            &options("42", "false", "Open"),
        );
        assert_eq!(
            h.run(|env| box_com::upload(env, "shot.png", b"x"))
                .unwrap()
                .url
                .as_deref(),
            Some("https://app.box.com/files/0/f/P1/1/f_F1")
        );
    }

    /// Covers: [F-DST-026]
    #[test]
    fn refreshes_an_expired_token_the_new_refresh_token_replaces_the_old_one_a_missing_login_names_box() {
        let refreshing = harness(
            vec![
                ok(json!({ "access_token": "NEW", "refresh_token": "RT2", "expires_in": 3600 }).to_string()),
                uploaded(),
            ],
            connected("BoxOAuth2Info", -1000),
            &options("0", "false", "Open"),
            // The expired token is refreshed through a multipart form
        );
        refreshing.run(|env| box_com::upload(env, "a.png", b"x")).unwrap();
        let sent = refreshing.script.sent();
        assert!(
            sent[0]
                .body()
                .contains("name=\"grant_type\"\r\n\r\nrefresh_token")
        );
        assert_eq!(sent[1].header("Authorization"), Some("Bearer NEW"));
        assert_eq!(
            refreshing.saved("BoxOAuth2Info.Token.refresh_token").as_deref(),
            Some("RT2")
        );
        let none = harness(vec![], vec![], &options("0", "false", "Open"));
        let result = none.run(|env| box_com::upload(env, "a.png", b"x")).unwrap();
        assert_eq!(result.errors.to_text(), "Box login is required.");
        assert!(!box_com::check_config(&none.config));
    }

    /// Covers: [F-DST-026]
    #[test]
    fn authorization_url_the_code_exchange_and_a_refresh_without_a_refresh_token() {
        assert_eq!(
            box_com::authorization_url("CID"),
            "https://www.box.com/api/oauth2/authorize?response_type=code&client_id=CID"
        );
        let exchange = Harness::new(
            vec![ok(
                json!({ "access_token": "T", "refresh_token": "R", "expires_in": 100 }).to_string(),
            )],
            &[],
        );
        let account = OAuth2Info {
            client_id: "CID".into(),
            client_secret: "CS".into(),
            ..OAuth2Info::default()
        };
        let got = exchange
            .run(|env| box_com::access_token(env.requester, &account, "PIN", NOW as i64))
            .unwrap()
            .unwrap();
        assert_eq!(got.token.unwrap().refresh_token.as_deref(), Some("R"));
        // No refresh token: nothing is sent
        let none = Harness::new(vec![], &[]);
        let mut bare = info(3_600_000);
        bare.token.as_mut().unwrap().refresh_token = Some(String::new());
        assert_eq!(
            none.run(|env| box_com::refresh_token(env.requester, &bare, NOW as i64))
                .unwrap(),
            None
        );
        assert!(none.script.sent().is_empty());
    }
}
