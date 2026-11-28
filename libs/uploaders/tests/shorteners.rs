//! `$TS` `destinations/shorteners.test.ts` ported: the URL shorteners over a fake HTTP server.
//!
//! Original: `URLShorteners/*.cs`. Ported from: `$TS packages/core/test/uploaders/destinations/shorteners.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Harness, field_of, ok, status};
use serde_json::{Value, json};
use sx_http_codec::oauth2::OAuth2Info;
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::services::shorteners;
use sx_uploaders::destinations::{Action, entries};
use sx_uploaders::types::{MapConfig, UploadResult};

const LONG: &str = "https://example.com/a very/long?x=1&y=2";
/// The connected bit.ly account of the tests.
const CONNECTED: &[(&str, &str)] = &[
    ("BitlyOAuth2Info.Client_ID", "C"),
    ("BitlyOAuth2Info.Client_Secret", "S"),
    ("BitlyOAuth2Info.Token.access_token", "BTOK"),
    ("BitlyOAuth2Info.Token.expires_in", "0"),
];

/// The JSON body a request carried.
fn json_body(sent: &common::Sent) -> Value {
    serde_json::from_slice(&sent.bytes).unwrap()
}

/// Runs a registered shortener by its id (the path the pipeline takes).
fn by_id(h: &Harness, id: &str, url: &str) -> UploadResult {
    let entry = entries().into_iter().find(|e| e.id == id).unwrap();
    // Only URL destinations can be run with an address
    let Action::Url(run) = entry.action else {
        panic!("{id} is not a URL destination");
    };
    h.run(|env| run(env, url)).unwrap()
}

mod bitly_tests {
    use super::*;

    /// Covers: [F-DST-052]
    #[test]
    fn shortens_with_the_bearer_token_and_the_default_domain_a_domain_setting_replaces_it_no_link_maps_nothing()
     {
        // Scenario: default and custom domains, and an answer without a link
        // Assert the request and the mapped result
        // Scenario: default domain, custom domain, answer without a link
        let a = Harness::new(
            vec![ok(
                json!({ "link": "https://bit.ly/abc", "id": "abc" }).to_string()
            )],
            CONNECTED,
        );
        let result = a.run(|env| shorteners::bitly(env, LONG)).unwrap();
        let sent = a.script.sent();
        assert_eq!(
            (sent[0].method.as_str(), sent[0].url.as_str()),
            ("POST", "https://api-ssl.bitly.com/v4/shorten")
        );
        assert_eq!(sent[0].header("Authorization"), Some("Bearer BTOK"));
        assert_eq!(
            json_body(&sent[0]),
            json!({ "long_url": LONG, "domain": "bit.ly" })
        );
        assert_eq!(
            (result.url.as_deref(), result.shortened_url.as_deref()),
            (Some(LONG), Some("https://bit.ly/abc"))
        );
        let mut custom = CONNECTED.to_vec();
        custom.push(("BitlyDomain", "my.example"));
        let b = Harness::new(
            vec![ok(json!({ "link": "https://my.example/x" }).to_string())],
            &custom,
        );
        b.run(|env| shorteners::bitly(env, LONG)).unwrap();
        assert_eq!(json_body(&b.script.sent()[0])["domain"], "my.example");
        let none = Harness::new(
            vec![status(403, json!({ "message": "FORBIDDEN" }).to_string())],
            CONNECTED,
        );
        let refused = none.run(|env| shorteners::bitly(env, LONG)).unwrap();
        assert_eq!(refused.shortened_url, None);
    }

    /// Covers: [F-DST-052]
    #[test]
    fn an_empty_url_sends_nothing_authorization_and_the_code_exchange_a_query_string_answer_without_expiry() {
        // Scenario: empty; URL; token
        let empty = Harness::new(vec![], CONNECTED);
        let result = empty.run(|env| shorteners::bitly(env, "")).unwrap();
        assert_eq!(result.shortened_url, None);
        assert_eq!(empty.script.sent().len(), 0);
        assert_eq!(
            shorteners::bitly_authorization_url("CID", &shorteners::callback_url("")),
            "https://bitly.com/oauth/authorize?client_id=CID&redirect_uri=https%3a%2f%2fgetsharex.com%2fcallback%2f"
        );
        let env = Harness::new(vec![ok("access_token=NEWTOK&login=me")], &[]);
        let info = OAuth2Info {
            client_id: "C".into(),
            client_secret: "S".into(),
            ..OAuth2Info::default()
        };
        let exchanged = env
            .run(|e| {
                shorteners::bitly_access_token(e.requester, &info, "CODE", &shorteners::callback_url(""))
            })
            .unwrap()
            .unwrap();
        assert_eq!(exchanged.token.unwrap().access_token, "NEWTOK");
        assert!(env.script.sent()[0].body().contains("code=CODE"));
        let bad = Harness::new(vec![ok("error=bad")], &[]);
        let nothing = bad
            .run(|e| {
                shorteners::bitly_access_token(
                    e.requester,
                    &OAuth2Info::default(),
                    "X",
                    &shorteners::callback_url(""),
                )
            })
            .unwrap();
        assert!(nothing.is_none());
        // The registry row needs a connected account
        let entry = entries().into_iter().find(|e| e.id == "shortener:BITLY").unwrap();
        assert!(!(entry.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
        assert!((entry.check)(
            &MapConfig::from_pairs(CONNECTED),
            &ApiKeys::default()
        ));
    }
}

mod gd_tests {
    use super::*;

    /// Covers: [F-DST-053], [F-DST-054]
    #[test]
    fn is_gd_and_v_gd_ask_for_the_simple_format_over_https_an_error_answer_is_not_a_short_address() {
        // Scenario: success on is.gd, the Error: text, v.gd through its registry row
        let good = Harness::new(vec![ok("https://is.gd/abc")], &[]);
        let result = good
            .run(|env| shorteners::isgd_with(env, LONG, "https://is.gd/create.php"))
            .unwrap();
        assert_eq!(
            good.script.sent()[0].url,
            "https://is.gd/create.php?format=simple&url=https%3a%2f%2fexample.com%2fa+very%2flong%3fx%3d1%26y%3d2"
        );
        assert_eq!(result.shortened_url.as_deref(), Some("https://is.gd/abc"));
        let bad = Harness::new(vec![ok("Error: Please enter a valid URL to shorten")], &[]);
        let failed = bad
            .run(|env| shorteners::isgd_with(env, LONG, "https://is.gd/create.php"))
            .unwrap();
        assert_eq!(failed.shortened_url, None);
        let vgd = Harness::new(vec![ok("https://v.gd/x")], &[]);
        by_id(&vgd, "shortener:VGD", LONG);
        assert!(vgd.script.sent()[0].url.starts_with("https://v.gd/create.php?"));
        let entry = entries().into_iter().find(|e| e.id == "shortener:ISGD").unwrap();
        assert!((entry.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
    }

    /// Covers: [F-DST-055]
    #[test]
    fn tinyurl_returns_the_answer_as_the_short_address() {
        // Scenario: one request
        let h = Harness::new(vec![ok("https://tinyurl.com/y1")], &[]);
        let result = h.run(|env| shorteners::tinyurl(env, LONG)).unwrap();
        assert!(
            h.script.sent()[0]
                .url
                .starts_with("https://tinyurl.com/api-create.php?url=")
        );
        assert_eq!(result.shortened_url.as_deref(), Some("https://tinyurl.com/y1"));
        let entry = entries()
            .into_iter()
            .find(|e| e.id == "shortener:TINYURL")
            .unwrap();
        assert!((entry.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
    }
}

mod small_services {
    use super::*;

    /// Covers: [F-DST-056]
    #[test]
    fn turl_ca_success_builds_the_address_error_reports_the_text() {
        // Scenario: both answers
        let good = Harness::new(vec![ok("SUCCESS:abc")], &[]);
        let result = good.run(|env| shorteners::turl(env, LONG)).unwrap();
        assert_eq!(result.shortened_url.as_deref(), Some("http://turl.ca/abc"));
        let bad = Harness::new(vec![ok("ERROR:Invalid URL")], &[]);
        let failed = bad.run(|env| shorteners::turl(env, LONG)).unwrap();
        assert_eq!(
            (failed.shortened_url, failed.errors.to_text()),
            (None, "Invalid URL".to_owned())
        );
    }

    /// Covers: [F-DST-058], [F-DST-059], [F-DST-060]
    #[test]
    fn qr_net_and_2_gp_read_the_json_url_vurl_treats_invalid_url_as_no_result() {
        // Scenario: QR.net, 2.gp and a VURL error
        // Assert the parsed addresses
        // Scenario: JSON answers; the vurl text
        let qr = Harness::new(
            vec![ok(
                json!({ "url": "http://qr.net/abc", "host": "qr.net" }).to_string()
            )],
            &[],
        );
        let result = qr
            .run(|env| shorteners::qr_net_with(env, LONG, "http://qr.net/api/short"))
            .unwrap();
        assert_eq!(result.shortened_url.as_deref(), Some("http://qr.net/abc"));
        assert!(
            qr.script.sent()[0]
                .url
                .starts_with("http://qr.net/api/short?longurl=")
        );
        let gp = Harness::new(vec![ok(json!({ "url": "http://2.gp/z" }).to_string())], &[]);
        by_id(&gp, "shortener:TwoGP", LONG);
        assert!(
            gp.script.sent()[0]
                .url
                .starts_with("http://2.gp/api/short?longurl=")
        );
        let v = Harness::new(vec![ok("http://vurl.com/xyz")], &[]);
        let result = v.run(|env| shorteners::vurl(env, LONG)).unwrap();
        assert_eq!(result.shortened_url.as_deref(), Some("http://vurl.com/xyz"));
        let invalid = Harness::new(vec![ok("Invalid URL")], &[]);
        let result = invalid.run(|env| shorteners::vurl(env, LONG)).unwrap();
        assert_eq!(result.shortened_url, None);
    }
}

mod yourls_tests {
    use super::*;

    const API: (&str, &str) = ("YourlsAPIURL", "https://y.example.com/yourls-api.php");

    /// Covers: [F-DST-057]
    #[test]
    fn posts_the_shorturl_action_with_the_signature_or_with_a_user_name_and_password() {
        // Scenario: signature wins; credentials
        let sig = Harness::new(
            vec![ok("https://y.example.com/ab")],
            &[
                API,
                ("YourlsSignature", "SIG"),
                ("YourlsUsername", "u"),
                ("YourlsPassword", "p"),
            ],
        );
        let result = sig.run(|env| shorteners::yourls(env, LONG)).unwrap();
        let body = sig.script.sent()[0].body();
        let fields = ["signature", "action", "format", "url"].map(|n| field_of(&body, n).unwrap());
        assert_eq!(fields, ["SIG", "shorturl", "simple", LONG]);
        assert_eq!(field_of(&body, "username"), None);
        assert_eq!(result.shortened_url.as_deref(), Some("https://y.example.com/ab"));
        let user = Harness::new(
            vec![ok("https://y.example.com/cd")],
            &[API, ("YourlsUsername", "u"), ("YourlsPassword", "p")],
        );
        user.run(|env| shorteners::yourls(env, LONG)).unwrap();
        let body = user.script.sent()[0].body();
        assert_eq!(
            [
                field_of(&body, "username").unwrap(),
                field_of(&body, "password").unwrap()
            ],
            ["u", "p"]
        );
    }

    /// Covers: [F-DST-057]
    #[test]
    fn missing_credentials_are_reported_without_a_request_the_destination_needs_the_address_and_a_login() {
        // Scenario: no credentials; config checks
        let none = Harness::new(vec![], &[API]);
        let result = none.run(|env| shorteners::yourls(env, LONG)).unwrap();
        assert_eq!(
            (result.errors.to_text(), none.script.sent().len()),
            ("The signature or username/password is missing.".to_owned(), 0)
        );
        let entry = entries()
            .into_iter()
            .find(|e| e.id == "shortener:YOURLS")
            .unwrap();
        let check =
            |pairs: &[(&str, &str)]| (entry.check)(&MapConfig::from_pairs(pairs), &ApiKeys::default());
        assert!(check(&[("YourlsAPIURL", "x"), ("YourlsSignature", "s")]));
        assert!(!check(&[("YourlsAPIURL", "x"), ("YourlsUsername", "u")]));
    }
}

mod polr_tests {
    use super::*;

    /// Covers: [F-DST-061]
    #[test]
    fn api_v2_sends_key_and_url_is_secret_on_request_v1_sends_apikey_and_the_shorten_action_the_host_gets_https()
     {
        // Scenario: Polr API v2 and v1
        // Assert the key placement and the https host
        // Scenario: both API versions
        let v2 = Harness::new(
            vec![ok("https://polr.example/abc")],
            &[
                ("PolrAPIHostname", "polr.example/api/v2/action/shorten"),
                ("PolrAPIKey", "K"),
                ("PolrIsSecret", "true"),
                ("PolrUseAPIv1", "false"),
            ],
        );
        let result = v2.run(|env| shorteners::polr(env, LONG)).unwrap();
        let url = v2.script.sent()[0].url.clone();
        assert!(url.starts_with("https://polr.example/api/v2/action/shorten?key=K&url="));
        assert!(url.ends_with("&is_secret=true"));
        assert_eq!(result.shortened_url.as_deref(), Some("https://polr.example/abc"));
        let v1 = Harness::new(
            vec![ok("https://polr.example/z")],
            &[
                ("PolrAPIHostname", "https://polr.example/api/shorten"),
                ("PolrAPIKey", "K"),
                ("PolrIsSecret", "true"),
                ("PolrUseAPIv1", "true"),
            ],
        );
        v1.run(|env| shorteners::polr(env, LONG)).unwrap();
        let url = v1.script.sent()[0].url.clone();
        assert!(url.starts_with("https://polr.example/api/shorten?apikey=K&action=shorten&url="));
        assert!(!url.contains("is_secret"));
        let entry = entries().into_iter().find(|e| e.id == "shortener:Polr").unwrap();
        assert!(!(entry.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
    }
}

mod firebase_tests {
    use super::*;

    /// Covers: [F-DST-062]
    #[test]
    fn posts_the_domain_without_scheme_and_the_link_short_suffix_on_request_the_answers_short_link() {
        // Scenario: short on
        let h = Harness::new(
            vec![ok(json!({ "shortLink": "https://x.page.link/ab" }).to_string())],
            &[
                ("FirebaseWebAPIKey", "KEY"),
                ("FirebaseDynamicLinkDomain", "https://x.page.link"),
                ("FirebaseIsShort", "true"),
            ],
        );
        let result = h.run(|env| shorteners::firebase(env, LONG)).unwrap();
        let sent = h.script.sent();
        assert_eq!(
            sent[0].url,
            "https://firebasedynamiclinks.googleapis.com/v1/shortLinks?key=KEY&fields=shortLink"
        );
        assert_eq!(
            json_body(&sent[0]),
            json!({ "dynamicLinkInfo": { "dynamicLinkDomain": "x.page.link", "link": LONG }, "suffix": { "option": "SHORT" } })
        );
        assert_eq!(result.shortened_url.as_deref(), Some("https://x.page.link/ab"));
        let entry = entries()
            .into_iter()
            .find(|e| e.id == "shortener:FirebaseDynamicLinks")
            .unwrap();
        assert!((entry.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
    }
}

mod kutt_tests {
    use super::*;

    const SETTINGS: &[(&str, &str)] = &[
        ("KuttSettings.Host", "https://kutt.it"),
        ("KuttSettings.APIKey", "AK"),
        ("KuttSettings.Password", ""),
        ("KuttSettings.Reuse", "false"),
        ("KuttSettings.Domain", ""),
    ];

    /// Covers: [F-DST-063]
    #[test]
    fn posts_the_target_with_the_api_key_header_password_reuse_and_domain_are_sent_when_set_the_host_gets_https()
     {
        // Scenario: Kutt with and without optional settings
        // Assert the header, body and host
        // Scenario: defaults, then all options with a bare host
        let a = Harness::new(
            vec![ok(json!({ "id": "1", "link": "https://kutt.it/abc" }).to_string())],
            SETTINGS,
        );
        let result = a.run(|env| shorteners::kutt(env, LONG)).unwrap();
        let sent = a.script.sent();
        assert_eq!(
            (sent[0].method.as_str(), sent[0].url.as_str()),
            ("POST", "https://kutt.it/api/v2/links")
        );
        assert_eq!(sent[0].header("X-API-KEY"), Some("AK"));
        assert_eq!(json_body(&sent[0]), json!({ "target": LONG, "reuse": false }));
        assert_eq!(result.shortened_url.as_deref(), Some("https://kutt.it/abc"));
        let full = [
            ("KuttSettings.Host", "s.example"),
            ("KuttSettings.APIKey", "AK"),
            ("KuttSettings.Password", "pw"),
            ("KuttSettings.Reuse", "true"),
            ("KuttSettings.Domain", "d.example"),
        ];
        let b = Harness::new(
            vec![ok(json!({ "link": "https://s.example/x" }).to_string())],
            &full,
        );
        b.run(|env| shorteners::kutt(env, LONG)).unwrap();
        let sent = b.script.sent();
        assert_eq!(sent[0].url, "https://s.example/api/v2/links");
        assert_eq!(
            json_body(&sent[0]),
            json!({ "target": LONG, "reuse": true, "password": "pw", "domain": "d.example" })
        );
        let empty = Harness::new(vec![ok("{}")], &[("KuttSettings.APIKey", "AK")]);
        empty.run(|env| shorteners::kutt(env, LONG)).unwrap();
        assert_eq!(empty.script.sent()[0].url, "https://kutt.it/api/v2/links");
        let entry = entries().into_iter().find(|e| e.id == "shortener:Kutt").unwrap();
        assert!((entry.check)(
            &MapConfig::from_pairs(SETTINGS),
            &ApiKeys::default()
        ));
        assert!(!(entry.check)(&MapConfig::from_pairs(&[]), &ApiKeys::default()));
    }
}

mod zero_width_tests {
    use super::*;

    /// Covers: [F-DST-064]
    #[test]
    fn posts_the_url_to_the_default_host_without_a_token_the_answers_url_or_the_short_code_on_the_default_host()
     {
        // Scenario: short code answer; full url answer with a token on a custom host
        let a = Harness::new(vec![ok(json!({ "short": "abc" }).to_string())], &[]);
        let result = a.run(|env| shorteners::zero_width(env, LONG)).unwrap();
        let sent = a.script.sent();
        assert_eq!(
            (sent[0].method.as_str(), sent[0].url.as_str()),
            ("POST", "https://api.zws.im")
        );
        assert_eq!(sent[0].header("Authorization"), None);
        assert_eq!(json_body(&sent[0]), json!({ "url": LONG }));
        assert_eq!(result.shortened_url.as_deref(), Some("https://zws.im/abc"));
        let b = Harness::new(
            vec![ok(json!({ "url": "https://z.example/full" }).to_string())],
            &[
                ("ZeroWidthShortenerURL", "https://z.example/api"),
                ("ZeroWidthShortenerToken", "TOK"),
            ],
        );
        let custom = b.run(|env| shorteners::zero_width(env, LONG)).unwrap();
        assert_eq!(b.script.sent()[0].header("Authorization"), Some("Bearer TOK"));
        assert_eq!(custom.shortened_url.as_deref(), Some("https://z.example/full"));
    }
}

mod callback_tests {
    use super::*;

    /// Covers: [FS-10-01]
    #[test]
    fn the_owners_https_callback_page_replaces_the_default_in_every_authorization_url_non_https_values_are_ignored()
     {
        // Scenario: an insecure page is ignored; an own page is used in the URL
        assert_eq!(
            shorteners::callback_url("http://insecure.example/cb"),
            "https://getsharex.com/callback/"
        );
        assert_eq!(
            shorteners::bitly_authorization_url("CID", &shorteners::callback_url("https://own.example/cb/")),
            "https://bitly.com/oauth/authorize?client_id=CID&redirect_uri=https%3a%2f%2fown.example%2fcb%2f"
        );
    }
}
