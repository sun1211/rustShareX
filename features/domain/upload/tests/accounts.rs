//! Ports of `$TS account-service.test.ts` plus the refresh-before-upload rules of flow 10 (FS-10-02/03/06/07/08).
//!
//! The service is the real code over a scripted [`Replay`] transport, the recording launcher and the fake loopback receiver.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_feature_upload::config::UploadersStore;
use sx_feature_upload::{AccountDeps, AccountService, FAILED_MESSAGE, Flavour, MemoryStore, NO_KEY_MESSAGE};
use sx_platform::fake::{FakeClock, FakeRedirectReceiver, LaunchCall, RecordingLauncher, SeededRandom};
use sx_platform::net::OAuthCallback;
use sx_sharex_json::{Value, read_json};
use sx_uploaders::replay::{Expected, Replay};

/// A token answer.
const TOKEN: &str = r#"{"access_token":"AT","refresh_token":"RT","expires_in":3600,"token_type":"bearer"}"#;
/// The fixed "now" of the fake clock.
const NOW: u64 = 1_700_000_000_000;

/// A scripted answer (the URL is matched without its query).
fn ex(method: &str, url: &str, status: u16, body: &str) -> Expected {
    Expected {
        method: method.to_owned(),
        url: url.to_owned(),
        status,
        response_body: body.as_bytes().to_vec(),
        ..Expected::default()
    }
}

/// Everything a test needs around the service.
struct Rig {
    service: AccountService,
    store: Arc<MemoryStore>,
    replay: Arc<Replay>,
    launcher: RecordingLauncher,
    receiver: FakeRedirectReceiver,
}

/// The service over a default document with `edits` and the scripted `answers`.
fn rig(answers: Vec<Expected>, edits: &[(&str, &str)]) -> Rig {
    let mut doc = sx_config::default_value("UploadersConfig").unwrap();
    // Apply each edit to the top-level member
    for (key, json) in edits {
        doc.as_object_mut()
            .unwrap()
            .insert(*key, read_json(json).unwrap());
    }
    let store = Arc::new(MemoryStore::new(doc));
    let replay = Arc::new(Replay::new(answers));
    let launcher = RecordingLauncher::new();
    let receiver = FakeRedirectReceiver::new();
    let service = AccountService::new(AccountDeps {
        store: store.clone(),
        transport: replay.clone(),
        launcher: Arc::new(launcher.clone()),
        clock: Arc::new(FakeClock::new(NOW, 0)),
        random: Arc::new(SeededRandom::new(7)),
        receiver: Arc::new(receiver.clone()),
    });
    Rig {
        service,
        store,
        replay,
        launcher,
        receiver,
    }
}

/// An OAuth 2 member with the test client.
fn client(member: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![(member, r#"{"Client_ID":"CID","Client_Secret":"CSEC"}"#)]
}

/// The stored member object.
fn member(r: &Rig, key: &str) -> sx_sharex_json::Object {
    r.store
        .get()
        .as_object()
        .unwrap()
        .get(key)
        .unwrap()
        .as_object()
        .unwrap()
        .clone()
}

/// The text of a member's key.
fn text_of(obj: &sx_sharex_json::Object, key: &str) -> String {
    obj.get(key).and_then(Value::as_str).unwrap_or("").to_owned()
}

/// The access token stored in an OAuth 2 member.
fn access_token(r: &Rig, key: &str) -> String {
    let m = member(r, key);
    m.get("Token")
        .and_then(Value::as_object)
        .map(|t| text_of(t, "access_token"))
        .unwrap_or_default()
}

/// The URLs opened so far.
fn opened(r: &Rig) -> Vec<String> {
    r.launcher
        .calls()
        .into_iter()
        .filter_map(|c| match c {
            LaunchCall::Url(u) => Some(u),
            LaunchCall::Path(_) | LaunchCall::Reveal(_) => None,
        })
        .collect()
}

/// The text of the body of the n-th request sent.
fn sent_body(r: &Rig, n: usize) -> String {
    match &r.replay.sent()[n].body {
        sx_http_codec::Body::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
        sx_http_codec::Body::Empty => String::new(),
    }
}

/// Waits for the browser to open and returns the `state` of its URL.
fn wait_for_state(r: &Rig) -> String {
    // Poll until the service opened the authorization page
    loop {
        // The opened page carries the state to answer
        if let Some(url) = opened(r).first() {
            let query = url.split_once('?').unwrap().1;
            let state = query
                .split('&')
                .find_map(|p| p.strip_prefix("state="))
                .unwrap()
                .to_owned();
            // Stop here: the rest does not apply
            return state;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Delivers `callback` to the listener once the service started one.
fn deliver(r: &Rig, callback: OAuthCallback) {
    // The listener starts inside `connect`, so retry until it exists
    while !r.receiver.deliver(callback.clone()) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Covers: [F-CU-12][F-CU-13][S-DEST-01]
#[test]
fn knows_the_flavour_of_each_account_member_and_nothing_else() {
    // Scenario: one member of each flavour, and a plain setting
    let r = rig(vec![], &[]);
    let got: Vec<Option<Flavour>> = [
        "ImgurOAuth2Info",
        "DropboxOAuth2Info",
        "OneDriveV2OAuth2Info",
        "FlickrOAuthInfo",
        "GoogleDriveOAuth2Info",
        "DropboxUploadPath",
    ]
    .iter()
    .map(|m| r.service.flavour_of(m))
    .collect();
    assert_eq!(
        got,
        vec![
            Some(Flavour::Pin),
            Some(Flavour::Code),
            Some(Flavour::PkceCode),
            Some(Flavour::Oauth1),
            Some(Flavour::Loopback),
            None
        ]
    );
}

/// Covers: [F-CU-12][F-CU-13][S-DEST-01][FS-10-06]
#[test]
fn start_needs_an_application_key_with_one_it_opens_the_providers_authorization_page() {
    // Scenario: no key → message; a key in the settings → Dropbox page with the client id
    assert_eq!(
        rig(vec![], &[]).service.start("DropboxOAuth2Info"),
        Err(NO_KEY_MESSAGE.to_owned())
    );
    let t = rig(vec![], &client("DropboxOAuth2Info"));
    assert_eq!(t.service.start("DropboxOAuth2Info"), Ok(()));
    assert_eq!(
        opened(&t)[0],
        "https://www.dropbox.com/oauth2/authorize?response_type=code&client_id=CID"
    );
    // A loopback account and a non-account do not start this way
    assert_eq!(
        t.service.start("GoogleDriveOAuth2Info"),
        Err(FAILED_MESSAGE.to_owned())
    );
    assert_eq!(
        t.service.start("DropboxUploadPath"),
        Err(FAILED_MESSAGE.to_owned())
    );
}

/// Covers: [F-CU-12][F-CU-14][S-DEST-01][FS-10-06]
#[test]
fn complete_exchanges_the_pasted_code_keeps_the_client_and_stores_the_token_a_refused_or_empty_code_stores_nothing()
 {
    // Scenario: Dropbox ok, Dropbox refused, empty code
    let t = rig(
        vec![
            ex("POST", "https://api.dropboxapi.com/oauth2/token", 200, TOKEN),
            ex("POST", "https://api.dropboxapi.com/oauth2/token", 400, "bad"),
        ],
        &client("DropboxOAuth2Info"),
    );
    assert_eq!(t.service.complete("DropboxOAuth2Info", "  CODE "), Ok(()));
    assert_eq!(access_token(&t, "DropboxOAuth2Info"), "AT");
    assert_eq!(text_of(&member(&t, "DropboxOAuth2Info"), "Client_ID"), "CID");
    assert!(sent_body(&t, 0).contains("CODE"));
    // A refused code fails and keeps the stored token
    assert!(t.service.complete("DropboxOAuth2Info", "X").is_err());
    assert_eq!(access_token(&t, "DropboxOAuth2Info"), "AT");
    assert_eq!(
        t.service.complete("DropboxOAuth2Info", "   "),
        Err(FAILED_MESSAGE.to_owned())
    );
}

/// Covers: [F-CU-12][F-CU-14][F-CU-19][F-CU-20][S-DEST-01][FS-10-06][FS-10-07]
#[test]
fn imgur_takes_a_pin_and_can_refresh_box_and_bitly_exchange_codes() {
    // Scenario: pin → token → refresh gives a new token
    let t = rig(
        vec![
            ex("POST", "https://api.imgur.com/oauth2/token", 200, TOKEN),
            ex(
                "POST",
                "https://api.imgur.com/oauth2/token",
                200,
                r#"{"access_token":"AT2","refresh_token":"RT2","expires_in":3600}"#,
            ),
        ],
        &client("ImgurOAuth2Info"),
    );
    assert_eq!(t.service.complete("ImgurOAuth2Info", "1234"), Ok(()));
    assert!(sent_body(&t, 0).contains("name=\"pin\"\r\n\r\n1234"));
    assert_eq!(t.service.refresh("ImgurOAuth2Info"), Ok(()));
    assert!(sent_body(&t, 1).contains("name=\"grant_type\"\r\n\r\nrefresh_token"));
    assert_eq!(access_token(&t, "ImgurOAuth2Info"), "AT2");
    // Dropbox has no refresh
    assert_eq!(
        rig(vec![], &[]).service.refresh("DropboxOAuth2Info"),
        Err(FAILED_MESSAGE.to_owned())
    );
    let boxed = rig(
        vec![ex("POST", "https://www.box.com/api/oauth2/token", 200, TOKEN)],
        &client("BoxOAuth2Info"),
    );
    assert_eq!(boxed.service.complete("BoxOAuth2Info", "C"), Ok(()));
    // bit.ly answers a query string without expiry
    let bitly = rig(
        vec![ex(
            "POST",
            "https://api-ssl.bitly.com/oauth/access_token",
            200,
            "access_token=BT",
        )],
        &client("BitlyOAuth2Info"),
    );
    assert_eq!(bitly.service.complete("BitlyOAuth2Info", "C"), Ok(()));
    assert_eq!(access_token(&bitly, "BitlyOAuth2Info"), "BT");
}

/// Covers: [F-CU-12][F-CU-14][S-DEST-01][FS-10-06]
#[test]
fn gist_exchanges_the_code_asking_for_a_json_answer() {
    // Scenario: GitHub answers JSON only when asked to
    let t = rig(
        vec![Expected {
            headers: vec![("Accept".to_owned(), "application/json".to_owned())],
            ..ex("POST", "https://github.com/login/oauth/access_token", 200, TOKEN)
        }],
        &client("GistOAuth2Info"),
    );
    assert_eq!(t.service.complete("GistOAuth2Info", "C"), Ok(()));
    assert_eq!(access_token(&t, "GistOAuth2Info"), "AT");
}

/// Covers: [F-CU-12][F-CU-14][F-CU-19][S-DEST-01][FS-10-06]
#[test]
fn onedrive_uses_pkce_the_start_sends_the_challenge_and_the_code_exchange_sends_the_matching_verifier() {
    // Scenario: start, then complete
    let t = rig(
        vec![ex(
            "POST",
            "https://login.microsoftonline.com/common/oauth2/v2.0/token",
            200,
            TOKEN,
        )],
        &client("OneDriveV2OAuth2Info"),
    );
    assert_eq!(t.service.start("OneDriveV2OAuth2Info"), Ok(()));
    let url = opened(&t)[0].clone();
    assert!(url.contains("code_challenge_method=S256"), "{url}");
    let challenge = url
        .split("code_challenge=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap();
    assert!(challenge.len() > 20);
    assert_eq!(t.service.complete("OneDriveV2OAuth2Info", "CODE"), Ok(()));
    let body = sent_body(&t, 0);
    assert!(body.contains("code_verifier="), "{body}");
    // The verifier must hash to the challenge of the start
    let verifier = body
        .split("code_verifier=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap();
    assert_eq!(sx_http_codec::pkce::code_challenge_s256(verifier), challenge);
}

/// Covers: [F-CU-12][F-CU-14][S-DEST-01][FS-10-02]
#[test]
fn google_connects_by_loopback_the_browser_opens_the_state_is_checked_the_token_and_the_profile_are_stored() {
    // Scenario: callback returns the state and a code; token answer; profile answer
    let t = rig(
        vec![
            ex("POST", "https://oauth2.googleapis.com/token", 200, TOKEN),
            ex(
                "GET",
                "https://www.googleapis.com/oauth2/v3/userinfo",
                200,
                r#"{"sub":"1","name":"Ann"}"#,
            ),
        ],
        &client("GoogleDriveOAuth2Info"),
    );
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            let state = wait_for_state(&t);
            deliver(
                &t,
                OAuthCallback {
                    code: Some("GC".into()),
                    state,
                    error: None,
                    params: vec![],
                },
            );
        });
        t.service.connect("GoogleDriveOAuth2Info")
    });
    assert_eq!(result, Ok(()));
    assert!(opened(&t)[0].contains("accounts.google.com"));
    assert!(sent_body(&t, 0).contains("code=GC"));
    assert_eq!(access_token(&t, "GoogleDriveOAuth2Info"), "AT");
    assert_eq!(text_of(&member(&t, "GoogleDriveUserInfo"), "name"), "Ann");
}

/// Covers: [F-CU-12][F-CU-14][S-DEST-01][FS-10-02]
#[test]
fn loopback_reports_a_wrong_state_a_refusal_and_a_cancel_from_the_waiting_window() {
    // Scenario: forged state; denied; cancel while waiting; no key; not a Google account
    let forged = rig(vec![], &client("YouTubeOAuth2Info"));
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            wait_for_state(&forged);
            deliver(
                &forged,
                OAuthCallback {
                    code: Some("x".into()),
                    state: "other".into(),
                    error: None,
                    params: vec![],
                },
            );
        });
        forged.service.connect("YouTubeOAuth2Info")
    });
    assert_eq!(result, Err("state".to_owned()));
    // No token may have been stored for a forged redirect
    assert_eq!(access_token(&forged, "YouTubeOAuth2Info"), "");
    let denied = rig(vec![], &client("YouTubeOAuth2Info"));
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            let state = wait_for_state(&denied);
            deliver(
                &denied,
                OAuthCallback {
                    code: None,
                    state,
                    error: Some("access_denied".into()),
                    params: vec![],
                },
            );
        });
        denied.service.connect("YouTubeOAuth2Info")
    });
    assert_eq!(result, Err("denied".to_owned()));
    let waiting = rig(vec![], &client("GoogleCloudStorageOAuth2Info"));
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            wait_for_state(&waiting);
            waiting.service.cancel();
        });
        waiting.service.connect("GoogleCloudStorageOAuth2Info")
    });
    assert_eq!(result, Err("cancelled".to_owned()));
    assert_eq!(
        rig(vec![], &[]).service.connect("GoogleDriveOAuth2Info"),
        Err(NO_KEY_MESSAGE.to_owned())
    );
    assert_eq!(
        rig(vec![], &[]).service.connect("DropboxOAuth2Info"),
        Err(FAILED_MESSAGE.to_owned())
    );
}

/// Covers: [F-CU-12][F-CU-15][S-DEST-01][FS-10-08]
#[test]
fn flickr_the_request_token_step_opens_the_authorize_page_the_verifier_completes_the_access_token() {
    // Scenario: start (request token), complete (access token)
    let t = rig(
        vec![
            ex(
                "GET",
                "https://www.flickr.com/services/oauth/request_token",
                200,
                "oauth_token=RT&oauth_token_secret=RS&oauth_callback_confirmed=true",
            ),
            ex(
                "GET",
                "https://www.flickr.com/services/oauth/access_token",
                200,
                "fullname=Ann&oauth_token=AT&oauth_token_secret=AS&user_nsid=1",
            ),
        ],
        &[("FlickrOAuthInfo", r#"{"ConsumerKey":"CK","ConsumerSecret":"CS"}"#)],
    );
    assert_eq!(t.service.start("FlickrOAuthInfo"), Ok(()));
    let url = opened(&t)[0].clone();
    assert!(url.contains("flickr.com/services/oauth/authorize"), "{url}");
    assert!(url.contains("perms=write"), "{url}");
    // The request token was signed with the consumer key and asked for the callback
    assert!(t.replay.sent()[0].url.contains("oauth_consumer_key=CK"));
    assert!(t.replay.sent()[0].url.contains("oauth_callback="));
    assert_eq!(t.service.complete("FlickrOAuthInfo", "VER"), Ok(()));
    // The access request carries the verifier
    assert!(t.replay.sent()[1].url.contains("oauth_verifier=VER"));
    let flickr = member(&t, "FlickrOAuthInfo");
    assert_eq!(text_of(&flickr, "UserToken"), "AT");
    assert_eq!(text_of(&flickr, "UserSecret"), "AS");
    // A second completion has no request token any more
    assert_eq!(
        t.service.complete("FlickrOAuthInfo", "VER2"),
        Err(FAILED_MESSAGE.to_owned())
    );
}

/// Covers: [F-CU-15][S-DEST-01][FS-10-08]
#[test]
fn photobucket_signs_with_post_and_stores_the_account_subdomain() {
    // Scenario: request token by POST, access token by POST naming the sub-domain
    let t = rig(
        vec![
            ex(
                "POST",
                "http://api.photobucket.com/login/request",
                200,
                "oauth_token=RT&oauth_token_secret=RS",
            ),
            ex(
                "POST",
                "http://api.photobucket.com/login/access",
                200,
                "oauth_token=AT&oauth_token_secret=AS&subdomain=api99.photobucket.com&username=ann",
            ),
        ],
        &[(
            "PhotobucketOAuthInfo",
            r#"{"ConsumerKey":"CK","ConsumerSecret":"CS"}"#,
        )],
    );
    assert_eq!(t.service.start("PhotobucketOAuthInfo"), Ok(()));
    assert_eq!(t.service.complete("PhotobucketOAuthInfo", "V"), Ok(()));
    let account = member(&t, "PhotobucketAccountInfo");
    assert_eq!(text_of(&account, "Subdomain"), "api99.photobucket.com");
    assert_eq!(text_of(&account, "AlbumID"), "ann");
    assert_eq!(text_of(&member(&t, "PhotobucketOAuthInfo"), "UserToken"), "AT");
    // Every scripted exchange was used
    assert!(t.replay.unused().is_empty());
}

/// Covers: [F-CU-14][FS-10-03][FS-10-07]
#[test]
fn an_expired_token_is_refreshed_before_use_and_a_refused_refresh_flags_the_account() {
    // Scenario: expired Imgur token → refreshed; second account refuses → text and needs-reauth flag
    let expired = r#"{"Client_ID":"CID","Client_Secret":"CSEC","Token":{"access_token":"OLD","refresh_token":"RT","expires_in":3600,"ExpireDate":"2001-01-01T00:00:00.0000000Z"}}"#;
    let t = rig(
        vec![ex("POST", "https://api.imgur.com/oauth2/token", 200, TOKEN)],
        &[("ImgurOAuth2Info", expired)],
    );
    let info = t
        .service
        .authorize_for_upload("ImgurOAuth2Info", "Imgur")
        .unwrap();
    assert_eq!(info.token.unwrap().access_token, "AT");
    assert_eq!(access_token(&t, "ImgurOAuth2Info"), "AT");
    let refused = rig(
        vec![ex("POST", "https://api.imgur.com/oauth2/token", 400, "bad")],
        &[("ImgurOAuth2Info", expired)],
    );
    assert_eq!(
        refused.service.authorize_for_upload("ImgurOAuth2Info", "Imgur"),
        Err("Refreshing the access token failed.".to_owned())
    );
    assert_eq!(
        member(&refused, "ImgurOAuth2Info").get("NeedsReauth"),
        Some(&Value::Bool(true))
    );
    // Not connected at all names the service
    assert_eq!(
        rig(vec![], &[])
            .service
            .authorize_for_upload("ImgurOAuth2Info", "Imgur"),
        Err("Imgur login is required.".to_owned())
    );
}
