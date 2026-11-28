//! `$TS` `destinations/text-hosts.test.ts` and `gist-privatebin.test.ts` ported: Pastebin, Paste.ee, Hastebin,
//! OneTimeSecret, Paste2, Slexy, Pastie, uPaste, GitHub Gist and PrivateBin, over a fake HTTP server.
//!
//! Original: `TextUploaders/*`. Ported from: `$TS packages/core/test/uploaders/destinations/{text-hosts,gist-privatebin}.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Harness, NOW, ok, status, with_url};
use serde_json::{Value, json};
use sx_http_codec::aes::aes_cbc_no_padding;
use sx_http_codec::base58;
use sx_http_codec::base64::{base64_to_bytes, to_base64};
use sx_http_codec::oauth2::OAuth2Info;
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::common::combine_url;
use sx_uploaders::destinations::text::{
    gist, hastebin, onetimesecret, paste_ee, paste2, pastebin, pastebin_syntax, pastie, privatebin, slexy,
    upaste,
};
use sx_uploaders::types::MapConfig;

mod pastebin_tests {
    use super::*;

    /// Covers: [F-DST-009]
    #[test]
    fn posts_the_paste_with_its_options_and_maps_the_address_the_raw_option_uses_raw_id() {
        // Scenario: unlisted (default), never expires, then raw URL with a user key
        let base = [
            ("PastebinSettings.Title", "T"),
            ("PastebinSettings.TextFormat", "csharp"),
        ];
        let page = Harness::new(vec![ok("https://pastebin.com/AbC123")], &base).with_keys(ApiKeys {
            pastebin_key: "DEV".into(),
            ..ApiKeys::default()
        });
        let result = page.run(|env| pastebin::upload(env, "a.txt", b"hello")).unwrap();
        let sent = page.script.sent();
        assert_eq!(sent[0].url, "https://pastebin.com/api/api_post.php");
        let fields: Vec<_> = [
            "api_dev_key",
            "api_paste_code",
            "api_paste_private",
            "api_paste_expire_date",
            "api_paste_format",
        ]
        .iter()
        .map(|name| sent[0].field(name).unwrap())
        .collect();
        assert_eq!(fields, ["DEV", "hello", "1", "N", "csharp"]);
        // A guest paste carries no user key
        assert!(!sent[0].body().contains("api_user_key"));
        assert_eq!(result.url.as_deref(), Some("https://pastebin.com/AbC123"));
        let raw_settings = [
            ("PastebinSettings.RawURL", "true"),
            ("PastebinSettings.UserKey", "UK"),
            ("PastebinSettings.Exposure", "Private"),
            ("PastebinSettings.Expiration", "M10"),
        ];
        let raw = Harness::new(vec![ok("https://pastebin.com/AbC123")], &raw_settings);
        let raw_result = raw.run(|env| pastebin::upload(env, "a.txt", b"x")).unwrap();
        assert_eq!(raw_result.url.as_deref(), Some("https://pastebin.com/raw/AbC123"));
        let sent = raw.script.sent();
        let got: Vec<_> = ["api_user_key", "api_paste_private", "api_paste_expire_date"]
            .iter()
            .map(|name| sent[0].field(name).unwrap())
            .collect();
        assert_eq!(got, ["UK", "2", "10M"]);
    }

    /// Covers: [F-DST-009]
    #[test]
    fn an_answer_that_is_not_an_address_is_an_error_an_empty_text_sends_nothing() {
        // Scenario: Pastebin's "Bad API request" text, then an empty text
        let bad = Harness::new(vec![ok("Bad API request, invalid api_dev_key")], &[]);
        let result = bad.run(|env| pastebin::upload(env, "a.txt", b"x")).unwrap();
        assert_eq!(result.url, None);
        assert!(result.errors.to_text().contains("Bad API request"));
        let none = Harness::new(vec![], &[]);
        none.run(|env| pastebin::upload(env, "a.txt", b"")).unwrap();
        assert!(none.script.sent().is_empty());
    }

    /// Covers: [F-DST-009]
    #[test]
    fn login_returns_the_user_key_a_bad_login_or_missing_credentials_add_the_originals_error() {
        // Scenario: good login, "Bad API request" login, no password
        let good = Harness::new(vec![ok("USERKEY")], &[]);
        assert_eq!(
            good.run(|env| pastebin::login(env.requester, "DEV", "u", "p"))
                .unwrap()
                .as_deref(),
            Some("USERKEY")
        );
        let bad = Harness::new(vec![ok("Bad API request, invalid login")], &[]);
        // The requester of one run holds the error, so both are read inside it
        let (key, errors) = bad.run(|env| {
            (
                pastebin::login(env.requester, "DEV", "u", "p").unwrap(),
                env.requester.errors().to_text(),
            )
        });
        assert_eq!(key, None);
        assert!(errors.contains("Pastebin login failed."));
        let none = Harness::new(vec![], &[]);
        assert_eq!(
            none.run(|env| pastebin::login(env.requester, "DEV", "u", ""))
                .unwrap(),
            None
        );
        assert!(none.script.sent().is_empty());
    }

    /// Covers: [F-DST-009]
    #[test]
    fn the_service_fills_an_empty_syntax_from_the_tasks_text_format_the_syntax_list_has_none_first() {
        // Scenario: settings without a format + task format "python"
        let h = Harness::new(
            vec![ok("https://pastebin.com/x")],
            &[("PastebinSettings.TextFormat", ""), ("Task.TextFormat", "python")],
        );
        h.run(|env| pastebin::upload(env, "a.txt", b"x")).unwrap();
        assert_eq!(
            h.script.sent()[0].field("api_paste_format").as_deref(),
            Some("python")
        );
        let list = pastebin_syntax::list();
        assert_eq!((list[0].name.as_str(), list[0].value.as_str()), ("None", "text"));
        assert!(list.iter().any(|s| s.name == "C#" && s.value == "csharp"));
        assert!(list.len() > 250);
    }
}

mod small_text_hosts {
    use super::*;

    /// Covers: [F-DST-012]
    #[test]
    fn paste_ee_posts_json_with_the_auth_token_header_and_maps_the_link_a_missing_key_is_an_error() {
        // Scenario: key present, then blank
        let h = Harness::new(
            vec![ok(
                json!({ "id": "1", "link": "https://paste.ee/p/1" }).to_string()
            )],
            &[("Paste_eeUserKey", "KEY"), ("Paste_eeEncryptPaste", "true")],
        );
        let result = h.run(|env| paste_ee::upload(env, "a.txt", b"hello")).unwrap();
        let sent = h.script.sent();
        assert_eq!(sent[0].header("X-Auth-Token"), Some("KEY"));
        let body: Value = serde_json::from_str(&sent[0].body()).unwrap();
        assert_eq!(
            body,
            json!({ "encrypted": true, "description": "", "expiration": "never", "sections": [{ "name": "", "syntax": "autodetect", "contents": "hello" }] })
        );
        assert_eq!(result.url.as_deref(), Some("https://paste.ee/p/1"));
        let blank = Harness::new(vec![], &[]);
        let missing = blank.run(|env| paste_ee::upload(env, "a.txt", b"x")).unwrap();
        assert_eq!(missing.errors.to_text(), "API key is missing.");
        assert!(blank.script.sent().is_empty());
        // The application's key stands in for a blank user key
        let app = Harness::new(vec![ok("{}")], &[]).with_keys(ApiKeys {
            paste_ee_application_key: "APP".into(),
            ..ApiKeys::default()
        });
        app.run(|env| paste_ee::upload(env, "a.txt", b"x")).unwrap();
        assert_eq!(app.script.sent()[0].header("X-Auth-Token"), Some("APP"));
    }

    /// Covers: [F-DST-015]
    #[test]
    fn hastebin_builds_the_address_from_the_key_the_domain_and_the_highlighting_extension_wins_except_txt() {
        // Scenario: default domain with "hs"; a .cs file with the extension option; a .txt file keeps the setting
        let key = || ok(json!({ "key": "abc" }).to_string());
        let a = Harness::new(
            vec![key()],
            &[
                ("HastebinCustomDomain", ""),
                ("HastebinSyntaxHighlighting", "hs"),
                ("HastebinUseFileExtension", "false"),
            ],
        );
        assert_eq!(
            a.run(|env| hastebin::upload(env, "a.cs", b"x"))
                .unwrap()
                .url
                .as_deref(),
            Some("https://hastebin.com/abc.hs")
        );
        assert_eq!(a.script.sent()[0].url, "https://hastebin.com/documents");
        let b = Harness::new(
            vec![key()],
            &[
                ("HastebinCustomDomain", "https://h.example/"),
                ("HastebinSyntaxHighlighting", "hs"),
                ("HastebinUseFileExtension", "true"),
            ],
        );
        assert_eq!(
            b.run(|env| hastebin::upload(env, "A.CS", b"x"))
                .unwrap()
                .url
                .as_deref(),
            Some("https://h.example/abc.cs")
        );
        let c = Harness::new(
            vec![key()],
            &[
                ("HastebinCustomDomain", "https://h.example"),
                ("HastebinSyntaxHighlighting", ""),
                ("HastebinUseFileExtension", "true"),
            ],
        );
        assert_eq!(
            c.run(|env| hastebin::upload(env, "n.txt", b"x"))
                .unwrap()
                .url
                .as_deref(),
            Some("https://h.example/abc")
        );
    }

    /// Covers: [F-DST-016]
    #[test]
    fn one_time_secret_is_anonymous_without_credentials_basic_with_them_the_secret_key_is_the_address() {
        // Scenario: both modes
        let anon = Harness::new(vec![ok(json!({ "secret_key": "SK" }).to_string())], &[]);
        let result = anon
            .run(|env| onetimesecret::upload(env, "a.txt", b"shh"))
            .unwrap();
        assert_eq!(anon.script.sent()[0].header("Authorization"), None);
        assert_eq!(anon.script.sent()[0].field("secret").as_deref(), Some("shh"));
        assert_eq!(result.url.as_deref(), Some("https://onetimesecret.com/secret/SK"));
        let user = Harness::new(
            vec![ok(json!({ "secret_key": "SK" }).to_string())],
            &[("OneTimeSecretAPIUsername", "me"), ("OneTimeSecretAPIKey", "key")],
        );
        user.run(|env| onetimesecret::upload(env, "a.txt", b"x")).unwrap();
        let expected = format!("Basic {}", to_base64(b"me:key"));
        assert_eq!(
            user.script.sent()[0].header("Authorization"),
            Some(expected.as_str())
        );
    }

    /// Covers: [F-DST-010][F-DST-011][F-DST-017]
    #[test]
    fn paste2_slexy_and_pastie_each_take_the_address_the_form_redirected_to() {
        // Scenario: a scripted final URL for each request
        let p2 = Harness::new(
            vec![with_url(ok("ok"), "https://paste2.org/abc")],
            &[("Task.TextFormat", "text")],
        );
        assert_eq!(
            p2.run(|env| paste2::upload(env, "a.txt", b"x"))
                .unwrap()
                .url
                .as_deref(),
            Some("https://paste2.org/abc")
        );
        assert_eq!(p2.script.sent()[0].field("lang").as_deref(), Some("text"));
        let sl = Harness::new(vec![with_url(ok("ok"), "http://slexy.org/view/x")], &[]);
        // The service uses the original's defaults with the task's format; the privacy and line numbers are turned off here
        let settings = slexy::Settings {
            is_private: false,
            line_numbers: false,
            ..slexy::Settings::new("csharp")
        };
        assert_eq!(
            sl.run(|env| slexy::upload_with(env, "a.txt", b"x", &settings))
                .unwrap()
                .url
                .as_deref(),
            Some("http://slexy.org/view/x")
        );
        let sent = sl.script.sent();
        let got: Vec<_> = ["language", "permissions", "linenumbers", "expire", "tabtype"]
            .iter()
            .map(|n| sent[0].field(n).unwrap())
            .collect();
        assert_eq!(got, ["csharp", "0", "0", "2592000", "real"]);
        let pa = Harness::new(
            vec![with_url(ok("ok"), "http://pastie.org/pastes/9")],
            &[("PastieIsPublic", "true")],
        );
        assert_eq!(
            pa.run(|env| pastie::upload(env, "a.txt", b"x"))
                .unwrap()
                .url
                .as_deref(),
            Some("http://pastie.org/pastes/9")
        );
        let body = pa.script.sent()[0].body();
        assert!(
            body.contains("paste%5Bbody%5D=x") || body.contains("paste[body]=x"),
            "{body}"
        );
        assert!(
            body.contains("restricted%5D=0") || body.contains("paste[restricted]=0"),
            "{body}"
        );
        assert!(
            body.contains("authorization%5D=burger") || body.contains("paste[authorization]=burger"),
            "{body}"
        );
    }

    /// Covers: [F-DST-014]
    #[test]
    fn upaste_success_maps_the_link_an_error_status_reports_the_error_text_the_key_is_a_bearer_token() {
        // Scenario: success with a key, then an error answer
        let good = Harness::new(
            vec![ok(
                json!({ "status": "Success", "paste": { "link": "https://upaste.me/abc" } }).to_string(),
            )],
            &[("UpasteUserKey", "UK"), ("UpasteIsPublic", "true")],
        );
        let result = good.run(|env| upaste::upload(env, "a.txt", b"x")).unwrap();
        assert_eq!(good.script.sent()[0].header("Authorization"), Some("Bearer UK"));
        assert_eq!(good.script.sent()[0].field("privacy").as_deref(), Some("0"));
        assert_eq!(result.url.as_deref(), Some("https://upaste.me/abc"));
        let bad = Harness::new(
            vec![ok(json!({ "status": "error", "error": "Too big" }).to_string())],
            &[],
        );
        let failed = bad.run(|env| upaste::upload(env, "a.txt", b"x")).unwrap();
        assert_eq!(
            (failed.url, failed.errors.to_text()),
            (None, "Too big".to_owned())
        );
    }

    /// Covers: [F-DST-018]
    #[test]
    fn combine_url_keeps_one_slash_and_base58_matches_the_known_vectors() {
        // Scenario: the original's URL join cases and Bitcoin-alphabet vectors
        assert_eq!(
            [
                combine_url("a/", "/b"),
                combine_url("a", "b"),
                combine_url("", "b"),
                combine_url("a", "")
            ],
            ["a/b", "a/b", "b", "a"]
        );
        assert_eq!(base58::encode(b"Hello World!"), "2NEpo7TZRRrLZSi2U");
        assert_eq!(base58::encode(&[0, 0, 1]), "112");
        assert_eq!(base58::encode(&[]), "");
    }
}

/// The account of the `$TS` Gist tests.
const GIST_ACCOUNT: [(&str, &str); 3] = [
    ("GistOAuth2Info.Client_ID", "CID"),
    ("GistOAuth2Info.Client_Secret", "CS"),
    ("GistOAuth2Info.Token.access_token", "TOK"),
];

/// The answer of the gists API.
fn gist_answer() -> String {
    json!({ "html_url": "https://gist.github.com/u/1", "files": { "a.txt": { "filename": "a.txt", "raw_url": "https://gist.githubusercontent.com/raw/1" } } }).to_string()
}

mod gist_tests {
    use super::*;

    /// Covers: [F-DST-013]
    #[test]
    fn posts_the_file_as_a_gist_with_the_token_public_flag_and_raw_address_are_options() {
        // Scenario: page address, then raw address with a public gist on a custom API
        let page = Harness::new(vec![ok(gist_answer())], &GIST_ACCOUNT);
        let result = page.run(|env| gist::upload(env, "a.txt", b"code")).unwrap();
        let sent = page.script.sent();
        assert_eq!(
            (sent[0].method.as_str(), sent[0].url.as_str()),
            ("POST", "https://api.github.com/gists")
        );
        assert_eq!(sent[0].header("Authorization"), Some("token TOK"));
        let body: Value = serde_json::from_str(&sent[0].body()).unwrap();
        assert_eq!(
            body,
            json!({ "description": "", "public": false, "files": { "a.txt": { "content": "code" } } })
        );
        assert_eq!(result.url.as_deref(), Some("https://gist.github.com/u/1"));
        // The second run reads the raw address of a public gist on a custom API
        let mut pairs = GIST_ACCOUNT.to_vec();
        pairs.extend([
            ("GistPublishPublic", "true"),
            ("GistRawURL", "true"),
            ("GistCustomURL", "https://ghe.example/api/v3/"),
        ]);
        let raw = Harness::new(vec![ok(gist_answer())], &pairs);
        let raw_result = raw.run(|env| gist::upload(env, "a.txt", b"code")).unwrap();
        assert_eq!(raw.script.sent()[0].url, "https://ghe.example/api/v3/gists");
        assert_eq!(
            raw_result.url.as_deref(),
            Some("https://gist.githubusercontent.com/raw/1")
        );
    }

    /// Covers: [F-DST-013]
    #[test]
    fn authorization_asks_for_the_gist_scope_the_code_is_exchanged_with_an_accept_json_header() {
        // Scenario: build the address, then exchange
        assert_eq!(
            gist::authorization_url("CID"),
            "https://github.com/login/oauth/authorize?client_id=CID&redirect_uri=https%3a%2f%2fgetsharex.com%2fcallback%2f&scope=gist"
        );
        let h = Harness::new(
            vec![ok(
                json!({ "access_token": "NEW", "token_type": "bearer", "scope": "gist" }).to_string(),
            )],
            &[],
        );
        let start = OAuth2Info {
            client_id: "CID".into(),
            client_secret: "CS".into(),
            ..OAuth2Info::default()
        };
        let info = h
            .run(|env| gist::access_token(env.requester, &start, "CODE", NOW as i64))
            .unwrap()
            .unwrap();
        assert_eq!(h.script.sent()[0].header("Accept"), Some("application/json"));
        assert_eq!(info.token.map(|t| t.access_token), Some("NEW".to_owned()));
        let bad = Harness::new(
            vec![ok(json!({ "error": "bad_verification_code" }).to_string())],
            &[],
        );
        assert!(
            bad.run(|env| gist::access_token(env.requester, &start, "X", NOW as i64))
                .unwrap()
                .is_none()
        );
    }

    /// Covers: [F-DST-013]
    #[test]
    fn is_configured_only_with_a_connected_account() {
        // Scenario: default config, then a connected one
        assert!(!gist::check_config(&MapConfig::from_pairs(&[])));
        assert!(gist::check_config(&MapConfig::from_pairs(&GIST_ACCOUNT)));
    }
}

/// The inverse of PBKDF2-HMAC-SHA256 with one block: what the PrivateBin page derives.
fn decrypt_paste(payload: &Value, key_bytes: &[u8], password: &str) -> String {
    // Same steps as the page: split the parameters, derive the key from fragment key + password, decrypt
    let params = payload["adata"][0].as_array().unwrap();
    let iv = base64_to_bytes(params[0].as_str().unwrap()).unwrap();
    let salt = base64_to_bytes(params[1].as_str().unwrap()).unwrap();
    let iterations = params[2].as_u64().unwrap() as u32;
    let mut material = key_bytes.to_vec();
    material.extend_from_slice(password.as_bytes());
    let key = privatebin::pbkdf2_sha256(&material, &salt, iterations, 32);
    let cipher = base64_to_bytes(payload["ct"].as_str().unwrap()).unwrap();
    let iv: [u8; 16] = iv.try_into().unwrap();
    let mut plain = aes_cbc_no_padding(&key, &iv, &cipher, false).unwrap();
    // PKCS#7: the last byte is the pad length
    let pad = usize::from(*plain.last().unwrap());
    plain.truncate(plain.len() - pad);
    let text: Value = serde_json::from_slice(&plain).unwrap();
    text["paste"].as_str().unwrap().to_owned()
}

mod privatebin_tests {
    use super::*;

    fn accepted() -> common::Answer {
        ok(json!({ "status": 0, "id": "PID", "url": "/?PID", "deletetoken": "DT" }).to_string())
    }

    /// Covers: [F-DST-018]
    #[test]
    fn pbkdf2_sha256_matches_the_rfc_7914_vector() {
        // Scenario: "passwd" / "salt", one iteration, 64 bytes
        let derived = privatebin::pbkdf2_sha256(b"passwd", b"salt", 1, 64);
        let hex: String = derived.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc49ca9cccf179b645991664b39d77ef317c71b845b1e30bd509112041d3a19783"
        );
    }

    /// Covers: [F-DST-018]
    #[test]
    fn encrypts_on_this_machine_the_key_is_only_in_the_address_fragment_and_decrypts_the_sent_text() {
        // Scenario: burn after reading, a markdown paste, a paste password; decrypt with the fragment key + password
        let h = Harness::new(
            vec![accepted()],
            &[
                ("PrivateBinSettings.CustomUrl", "https://bin.example/"),
                ("PrivateBinSettings.BurnAfterReading", "true"),
                ("PrivateBinSettings.Format", "Markdown"),
                ("PrivateBinSettings.Expiration", "H1"),
                ("PrivateBinSettings.PastePassword", "pw"),
            ],
        );
        let result = h
            .run(|env| privatebin::upload(env, "a.txt", "top secret ✓".as_bytes()))
            .unwrap();
        let sent = h.script.sent();
        assert_eq!(sent[0].header("X-Requested-With"), Some("JSONHttpRequest"));
        let payload: Value = serde_json::from_str(&sent[0].body()).unwrap();
        assert_eq!(
            (
                payload["v"].clone(),
                payload["meta"].clone(),
                payload["adata"][1].clone(),
                payload["adata"][2].clone(),
                payload["adata"][3].clone()
            ),
            (
                json!(2),
                json!({ "expire": "1hour" }),
                json!("markdown"),
                json!(0),
                json!(1)
            )
        );
        assert_eq!(
            payload["adata"][0].as_array().unwrap()[2..],
            [
                json!(100_000),
                json!(256),
                json!(128),
                json!("aes"),
                json!("cbc"),
                json!("none")
            ]
        );
        assert!(!sent[0].body().contains("top secret"));
        // The address carries the key after the fragment mark only
        let url = result.url.unwrap();
        assert!(url.starts_with("https://bin.example/?PID#"), "{url}");
        assert_eq!(
            result.deletion_url.as_deref(),
            Some("https://bin.example/?pasteid=PID&deletetoken=DT")
        );
        let key = base58::decode(url.split('#').nth(1).unwrap()).unwrap();
        assert_eq!(decrypt_paste(&payload, &key, "pw"), "top secret ✓");
    }

    /// Covers: [F-DST-018]
    #[test]
    fn basic_authentication_a_server_error_message_and_401() {
        // Scenario: credentials → header; status 1 → message; 401
        let auth = Harness::new(
            vec![accepted()],
            &[
                ("PrivateBinSettings.Username", "u"),
                ("PrivateBinSettings.Password", "p"),
            ],
        );
        auth.run(|env| privatebin::upload(env, "a.txt", b"x")).unwrap();
        let expected = format!("Basic {}", to_base64(b"u:p"));
        assert_eq!(
            auth.script.sent()[0].header("Authorization"),
            Some(expected.as_str())
        );
        let refused = Harness::new(
            vec![ok(json!({ "status": 1, "message": "Invalid data." }).to_string())],
            &[],
        );
        let result = refused.run(|env| privatebin::upload(env, "a.txt", b"x")).unwrap();
        assert_eq!(
            (result.url, result.errors.to_text()),
            (None, "Invalid data.".to_owned())
        );
        let denied = Harness::new(vec![status(401, "no")], &[]);
        let result = denied.run(|env| privatebin::upload(env, "a.txt", b"x")).unwrap();
        assert!(
            result
                .errors
                .to_text()
                .contains("The server requires authorization.")
        );
        // An empty text sends nothing
        let empty = Harness::new(vec![], &[]);
        empty.run(|env| privatebin::upload(env, "a.txt", b"")).unwrap();
        assert!(empty.script.sent().is_empty());
    }
}
