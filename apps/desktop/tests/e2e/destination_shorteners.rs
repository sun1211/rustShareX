//! URL shortener destinations on the real app (flow 10, F-DST-052..064) of `$TS` `destination-shorteners.test.ts`: each service
//! is picked as the shortener, a URL goes through the "Shorten URL" window and the case checks the request that reached the
//! service host (`mockProviders` sends it to the mock host as `/__host/<host><path>`): its method, and the fragments the query
//! or body must hold. The short link the service answered is what the clipboard holds afterwards.
//!
//! The `$TS` table has thirteen rows; each is its own test here, with its route, configuration and expected values written
//! out as in `$TS`. The settings are in the spelling of the Rust documents (`UploadersConfig.json`, `ApplicationConfig.json`:
//! `yourlsAPIURL` is `YourlsAPIURL`, `kuttSettings.apiKey` is `KuttSettings.APIKey`, `bitlyOAuth2Info.token.expireDate` is
//! `BitlyOAuth2Info.Token.ExpireDate`); every key of the table has its counterpart. The jobs feature runs with the schema's
//! default task settings, not the document's, so the shortener and the copy-URL task are also set on the upload step
//! (`tasks.configure_upload`), as `custom_uploader.rs` does.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::sync::OnceLock;
use sx_e2e_client::destinations::{patch_uploaders, text_of};
use sx_e2e_client::harness::{trigger_job, when_idle};
use sx_e2e_client::pipeline::wait_for_dialog;
use sx_e2e_client::service_hosts::{
    body_reply, copy_link_after_upload, decode_uri_component, run_case, set_application, wait_for_link,
    wait_for_request,
};
use sx_e2e_client::session::{FileSession, Session};

static APP: FileSession = OnceLock::new();

/// The URL on the clipboard that every case shortens (`$TS` `LONG`).
const LONG: &str = "https://example.com/a/very/long/url";

/// One row of the `$TS` table.
struct Case {
    /// The shortener's name in the destination setting (`$TS` `destination`).
    destination: &'static str,
    /// The members of the uploaders document the service reads (`$TS` `config`).
    config: Value,
    /// The scripted route, `METHOD path` at the mock host (`$TS` `route`).
    route: &'static str,
    /// The scripted answer's body (`$TS` `answer`).
    answer: String,
    /// The method of the request at the service host (`$TS` `request.method`).
    method: &'static str,
    /// The path of that request, its prefix (`$TS` `request.path`).
    path: &'static str,
    /// The fragments the query or body must hold, in decoded form (`$TS` `request.contains`).
    contains: &'static [&'static str],
    /// The short link that must be on the clipboard (`$TS` `short`).
    short: &'static str,
}

/// Shortens `LONG` through the window with the case's service; checks the request at the service host and the link on the
/// clipboard.
fn run(test: &str, case: &Case) {
    run_case(
        &APP,
        env!("CARGO_BIN_EXE_sharex-desktop"),
        "destination_shorteners",
        test,
        |s: &mut Session| {
            let outcome = shorten(s, case);
            // A window left open by a failed step is cancelled, so the next case starts without one
            let _ = s.client.call(
                "ui.clickId",
                json!({ "id": "s-upl-url-cancel", "viewport": "url-upload" }),
            );
            outcome
        },
    )
    .unwrap();
}

/// The steps of one row of the `$TS` table.
fn shorten(s: &mut Session, case: &Case) -> Result<(), String> {
    when_idle(&mut s.client)?;
    // 1. Scripted service host, the service's own configuration and the destination
    s.server.reply(case.route, body_reply(&case.answer));
    patch_uploaders(&mut s.client, &case.config)?;
    set_application(
        &mut s.client,
        &[
            (
                "DefaultTaskSettings.URLShortenerDestination",
                json!(case.destination),
            ),
            ("DefaultTaskSettings.AfterUploadJob", json!("CopyURLToClipboard")),
        ],
    )?;
    // The upload step is what the job reads: the shortener, and the link copied afterwards
    trigger_job(
        &mut s.client,
        "tasks.configure_upload",
        json!({ "shortenerDestination": case.destination }),
    )?;
    copy_link_after_upload(&mut s.client)?;
    // 2. Shorten through the window: the clipboard URL is prefilled, Enter submits
    s.client
        .call("platform.fake.clipboard.write", json!({ "text": LONG }))?;
    trigger_job(&mut s.client, "jobs.run", json!({ "job": "ShortenURL" }))?;
    let window = wait_for_dialog(&mut s.client, "url-upload", "s-upl-url-input")?;
    let prefilled = text_of(&window, "s-upl-url-input");
    // The field holds the clipboard URL before anything is typed
    if prefilled.as_deref() != Some(LONG) {
        return Err(format!("the URL field holds {prefilled:?}, expected {LONG:?}"));
    }
    // Focus the field, then Enter submits it
    s.client.call(
        "ui.clickId",
        json!({ "id": "s-upl-url-input", "viewport": "url-upload" }),
    )?;
    s.client
        .call("ui.key", json!({ "key": "Enter", "viewport": "url-upload" }))?;
    // 3. The request arrived at the service host as the service expects it
    let request = wait_for_request(&s.server, case.path)?;
    assert_eq!(request.method, case.method, "the request's method");
    let text = decode_uri_component(&format!(
        "{}{}",
        request.url,
        String::from_utf8_lossy(&request.body)
    ));
    // Every expected fragment (decoded form) is in the query or body
    for part in case.contains {
        assert!(
            text.contains(part),
            "`{part}` is not in the request {} {text}",
            request.url
        );
    }
    // 4. The short link the service answered is what the user gets
    when_idle(&mut s.client)?;
    wait_for_link(&mut s.client, &s.server, case.short, 5)
}

/// Covers: [F-DST-053] is.gd: the URL is a GET to create.php with `format=simple` and the long URL, and the answered short link is copied
/// Ported: $TS destination-shorteners.test.ts:37
#[test]
fn isgd_gets_the_simple_format_with_the_url_and_copies_the_answered_short_link() {
    run(
        "isgd",
        &Case {
            destination: "ISGD",
            config: json!({}),
            route: "GET /__host/is.gd/create.php*",
            answer: "https://is.gd/abc".to_owned(),
            method: "GET",
            path: "/__host/is.gd/create.php",
            contains: &["format=simple", "url=https://example.com"],
            short: "https://is.gd/abc",
        },
    );
}

/// Covers: [F-DST-054] v.gd: the URL is a GET to create.php with `format=simple`, and the answered short link is copied
/// Ported: $TS destination-shorteners.test.ts:38
#[test]
fn vgd_gets_the_simple_format_and_copies_the_answered_short_link() {
    run(
        "vgd",
        &Case {
            destination: "VGD",
            config: json!({}),
            route: "GET /__host/v.gd/create.php*",
            answer: "https://v.gd/xyz".to_owned(),
            method: "GET",
            path: "/__host/v.gd/create.php",
            contains: &["format=simple"],
            short: "https://v.gd/xyz",
        },
    );
}

/// Covers: [F-DST-055] TinyURL: the URL is a GET to api-create.php with the long URL, and the answered short link is copied
/// Ported: $TS destination-shorteners.test.ts:39
#[test]
fn tinyurl_gets_the_url_and_copies_the_answered_short_link() {
    run(
        "tinyurl",
        &Case {
            destination: "TINYURL",
            config: json!({}),
            route: "GET /__host/tinyurl.com/api-create.php*",
            answer: "https://tinyurl.com/t1".to_owned(),
            method: "GET",
            path: "/__host/tinyurl.com/api-create.php",
            contains: &["url=https://example.com"],
            short: "https://tinyurl.com/t1",
        },
    );
}

/// Covers: [F-DST-056] TURL: the URL is a GET to api.php, and the answer `SUCCESS:q9` becomes the link `http://turl.ca/q9`
/// Ported: $TS destination-shorteners.test.ts:40
#[test]
fn turl_gets_the_url_and_copies_the_link_built_from_the_success_code() {
    run(
        "turl",
        &Case {
            destination: "TURL",
            config: json!({}),
            route: "GET /__host/turl.ca/api.php*",
            answer: "SUCCESS:q9".to_owned(),
            method: "GET",
            path: "/__host/turl.ca/api.php",
            contains: &["url="],
            short: "http://turl.ca/q9",
        },
    );
}

/// Covers: [F-DST-057] YOURLS: the URL is a POST to the configured API with the signature and the `shorturl` action, and the answered short link is copied
/// Ported: $TS destination-shorteners.test.ts:41
#[test]
fn yourls_posts_the_signature_and_the_shorturl_action_and_copies_the_answered_short_link() {
    run(
        "yourls",
        &Case {
            destination: "YOURLS",
            config: json!({
                "YourlsAPIURL": "https://y.example.org/yourls-api.php", "YourlsSignature": "sig1"
            }),
            route: "POST /__host/y.example.org/yourls-api.php",
            answer: "https://y.example.org/k".to_owned(),
            method: "POST",
            path: "/__host/y.example.org/yourls-api.php",
            contains: &["sig1", "shorturl"],
            short: "https://y.example.org/k",
        },
    );
}

/// Covers: [F-DST-058] qr.net: the URL is a GET to api/short with `longurl`, and the `url` of the answered JSON is copied
/// Ported: $TS destination-shorteners.test.ts:42
#[test]
fn qr_net_gets_the_longurl_and_copies_the_url_of_the_answered_json() {
    run(
        "qr_net",
        &Case {
            destination: "QRnet",
            config: json!({}),
            route: "GET /__host/qr.net/api/short*",
            answer: json!({ "url": "http://qr.net/q" }).to_string(),
            method: "GET",
            path: "/__host/qr.net/api/short",
            contains: &["longurl="],
            short: "http://qr.net/q",
        },
    );
}

/// Covers: [F-DST-059] vurl: the URL is a GET to api.php, and the answered short link is copied
/// Ported: $TS destination-shorteners.test.ts:43
#[test]
fn vurl_gets_the_url_and_copies_the_answered_short_link() {
    run(
        "vurl",
        &Case {
            destination: "VURL",
            config: json!({}),
            route: "GET /__host/vurl.com/api.php*",
            answer: "http://vurl.com/v1".to_owned(),
            method: "GET",
            path: "/__host/vurl.com/api.php",
            contains: &["url="],
            short: "http://vurl.com/v1",
        },
    );
}

/// Covers: [F-DST-060] 2.gp: the URL is a GET to api/short with `longurl`, and the `url` of the answered JSON is copied
/// Ported: $TS destination-shorteners.test.ts:44
#[test]
fn two_gp_gets_the_longurl_and_copies_the_url_of_the_answered_json() {
    run(
        "two_gp",
        &Case {
            destination: "TwoGP",
            config: json!({}),
            route: "GET /__host/2.gp/api/short*",
            answer: json!({ "url": "http://2.gp/g" }).to_string(),
            method: "GET",
            path: "/__host/2.gp/api/short",
            contains: &["longurl="],
            short: "http://2.gp/g",
        },
    );
}

/// Covers: [F-DST-061] Polr: the URL is a GET to the configured API with the key and the URL, and the answered short link is copied
/// Ported: $TS destination-shorteners.test.ts:45
#[test]
fn polr_gets_the_key_and_the_url_from_the_configured_api_and_copies_the_answered_short_link() {
    run(
        "polr",
        &Case {
            destination: "Polr",
            config: json!({
                "PolrAPIHostname": "https://polr.example.org/api/v2/action/shorten", "PolrAPIKey": "pk"
            }),
            route: "GET /__host/polr.example.org/api/v2/action/shorten*",
            answer: "https://polr.example.org/p".to_owned(),
            method: "GET",
            path: "/__host/polr.example.org/api/v2/action/shorten",
            contains: &["key=pk", "url="],
            short: "https://polr.example.org/p",
        },
    );
}

/// Covers: [F-DST-062] Firebase Dynamic Links: the URL is a POST to shortLinks with the web API key and the link domain, and the answered `shortLink` is copied
/// Ported: $TS destination-shorteners.test.ts:46
#[test]
fn firebase_posts_the_key_and_the_link_domain_and_copies_the_answered_short_link() {
    run(
        "firebase",
        &Case {
            destination: "FirebaseDynamicLinks",
            config: json!({
                "FirebaseWebAPIKey": "fk", "FirebaseDynamicLinkDomain": "https://x.page.link"
            }),
            route: "POST /__host/firebasedynamiclinks.googleapis.com/v1/shortLinks*",
            answer: json!({ "shortLink": "https://x.page.link/f" }).to_string(),
            method: "POST",
            path: "/__host/firebasedynamiclinks.googleapis.com/v1/shortLinks",
            contains: &["key=fk", "x.page.link"],
            short: "https://x.page.link/f",
        },
    );
}

/// Covers: [F-DST-063] Kutt: the URL is a JSON POST with `target` to the host's v2 links API, and the answered `link` is copied
/// Ported: $TS destination-shorteners.test.ts:47
#[test]
fn kutt_posts_the_target_to_the_hosts_links_api_and_copies_the_answered_link() {
    run(
        "kutt",
        &Case {
            destination: "Kutt",
            config: json!({
                "KuttSettings": { "Host": "https://kutt.example.org", "APIKey": "kk", "Reuse": false }
            }),
            route: "POST /__host/kutt.example.org/api/v2/links",
            answer: json!({ "link": "https://kutt.example.org/k" }).to_string(),
            method: "POST",
            path: "/__host/kutt.example.org/api/v2/links",
            contains: &["\"target\""],
            short: "https://kutt.example.org/k",
        },
    );
}

/// Covers: [F-DST-064] Zero Width Shortener: the URL is a JSON POST with `url` to the default API, and the answered `short` code becomes `https://zws.im/zw`
/// Ported: $TS destination-shorteners.test.ts:48
#[test]
fn zero_width_posts_the_url_to_the_default_api_and_copies_the_link_built_from_the_short_code() {
    run(
        "zero_width",
        &Case {
            destination: "ZeroWidthShortener",
            config: json!({ "ZeroWidthShortenerURL": "" }),
            route: "POST /__host/api.zws.im/",
            answer: json!({ "short": "zw" }).to_string(),
            method: "POST",
            path: "/__host/api.zws.im/",
            contains: &["\"url\""],
            short: "https://zws.im/zw",
        },
    );
}

/// Covers: [F-DST-052] Bitly: the URL is a JSON POST with `long_url` and the domain to v4/shorten with the account's token, and the answered `link` is copied
/// Ported: $TS destination-shorteners.test.ts:49
#[test]
fn bitly_posts_the_long_url_and_the_domain_with_the_account_and_copies_the_answered_link() {
    run(
        "bitly",
        &Case {
            destination: "BITLY",
            config: json!({
                "BitlyOAuth2Info": {
                    "Client_ID": "c", "Client_Secret": "s",
                    "Token": { "access_token": "bit-token", "token_type": "Bearer", "ExpireDate": "2099-01-01T00:00:00Z" }
                },
                "BitlyDomain": ""
            }),
            route: "POST /__host/api-ssl.bitly.com/v4/shorten",
            answer: json!({ "link": "https://bit.ly/b1" }).to_string(),
            method: "POST",
            path: "/__host/api-ssl.bitly.com/v4/shorten",
            contains: &["long_url", "bit.ly"],
            short: "https://bit.ly/b1",
        },
    );
}
