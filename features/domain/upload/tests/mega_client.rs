//! The MEGA client of the settings page over the platform HTTP client: login, the two-factor code and the folder list run the
//! real protocol code of `sx-uploaders` against a replayed MEGA API.
//!
//! Covers: [F-DST-027] the settings page's MEGA actions use the protocol of R7-10.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::sync::Arc;
use sx_feature_upload::mega::{MegaClient, MegaSession};
use sx_feature_upload::platform_mega::PlatformMega;
use sx_http_codec::aes::aes_ecb;
use sx_http_codec::base64::to_base64_url;
use sx_platform::fake::{Exchange, FakeClock, ReplayHttpClient};
use sx_platform::time::Random;

const API: &str = "https://g.api.mega.co.nz/cs";
/// The PBKDF2-SHA512 of "correct horse" with the salt below (python `hashlib.pbkdf2_hmac`, 100 000 rounds).
const DERIVED_KEY: [u8; 16] = [
    0xc4, 0x32, 0x16, 0x0c, 0x36, 0x36, 0xe1, 0x88, 0xbd, 0xfc, 0x6e, 0x77, 0x77, 0xe4, 0xe6, 0xe2,
];
const SALT: &str = "ZoWkw-IBID9efZy72vkYNw";

/// Entropy of zeros: the sequence number of the API starts at 0, so the first command is `id=1`.
struct Zeros;

impl Random for Zeros {
    fn fill(&self, buf: &mut [u8]) {
        buf.fill(0);
    }
}

fn client(exchanges: Vec<Exchange>) -> (PlatformMega, ReplayHttpClient) {
    let http = ReplayHttpClient::new(exchanges);
    let mega = PlatformMega::new(
        Arc::new(http.clone()),
        Arc::new(FakeClock::new(1, 0)),
        Arc::new(Zeros),
    );
    (mega, http)
}

fn answer(url: &str, body: &str) -> Exchange {
    Exchange::ok("POST", url, 200, body.as_bytes())
}

#[test]
fn login_derives_the_keys_and_returns_the_session_with_the_master_key() {
    // Criterion: pre-login, the password proof and a temporary session that verifies against the master key
    let master: Vec<u8> = (0..16u8).map(|i| i.wrapping_mul(7)).collect();
    let challenge: Vec<u8> = (0..16u8).map(|i| i.wrapping_mul(3)).collect();
    let tsid = [challenge.clone(), aes_ecb(&master, &challenge, true).unwrap()].concat();
    let wrapped = to_base64_url(&aes_ecb(&DERIVED_KEY, &master, true).unwrap());
    let (mega, http) = client(vec![
        answer(API, &format!("[{{\"v\":2,\"s\":\"{SALT}\"}}]")),
        answer(
            API,
            &format!("[{{\"k\":\"{wrapped}\",\"tsid\":\"{}\"}}]", to_base64_url(&tsid)),
        ),
    ]);
    let session = mega
        .login("user@example.com", "correct horse", None)
        .expect("logged in");
    assert_eq!(session.session_id, to_base64_url(&tsid));
    assert_eq!(session.master_key, to_base64_url(&master));
    // Every scripted exchange was used
    assert!(http.unused().is_empty());
}

#[test]
fn a_two_factor_account_reports_code_26_and_a_bad_answer_reports_its_text() {
    // Criterion: the code and the sentence reach the page so it can ask for the second factor
    let (mega, _) = client(vec![
        answer(API, &format!("[{{\"v\":2,\"s\":\"{SALT}\"}}]")),
        answer(API, "[-26]"),
    ]);
    let error = mega.login("user@example.com", "correct horse", None).unwrap_err();
    assert_eq!(error.code, -26);
    assert_eq!(error.message, "MEGA requires a two-factor authentication code.");
    // Edge: an answer that is not JSON is a local failure with code -1
    let (broken, _) = client(vec![answer(API, "<html>")]);
    let error = broken.login("user@example.com", "x", None).unwrap_err();
    assert_eq!(error.code, -1);
}

#[test]
fn folders_lists_the_children_of_the_root_and_a_missing_login_is_refused() {
    // Criterion: the root (type 2) is the default parent; a folder whose name cannot be read is listed unnamed
    let master = vec![9u8; 16];
    let nodes = r#"[{"f":[{"h":"ROOT","t":2},{"h":"F1","p":"ROOT","t":1,"a":"AAAA","k":"x:AAAAAAAAAAAAAAAAAAAAAA"}]}]"#;
    let (mega, _) = client(vec![answer(API, nodes)]);
    let session = MegaSession {
        session_id: "S".to_owned(),
        master_key: to_base64_url(&master),
    };
    let folders = mega.folders(&session, "").expect("listed");
    assert_eq!(folders.len(), 1);
    assert_eq!((folders[0].id.as_str(), folders[0].name.as_str()), ("F1", ""));
    // Edge: no session id means the login is required, without any request
    let (none, http) = client(vec![]);
    let empty = MegaSession {
        session_id: String::new(),
        master_key: String::new(),
    };
    let error = none.folders(&empty, "").unwrap_err();
    assert!(error.message.contains("MEGA login is required."));
    assert!(http.unused().is_empty());
}
