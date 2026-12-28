//! The recorded-exchange loader and the replay transport, exercised through the Requester (card C-5, plan App. C §I6).
//!
//! Original: none. Ported from: `$TS packages/core/test/uploaders/framework.test.ts` (the exchanges moved to `fixtures/http/framework/`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{replay_case, zero};
use sx_http_codec::HttpMethod;
use sx_test_support::http::exchanges;
use sx_uploaders::request::{RequestOptions, Requester};

/// Covers: [F-UP-03]
#[test]
fn a_recorded_form_post_replays_and_leaves_nothing_unused() {
    let cases = exchanges("framework").unwrap();
    assert_eq!(cases.len(), 1);
    let replay = replay_case(&cases[0]);
    let requester = Requester::new(&replay, zero);
    let text = requester.send_url_encoded(
        HttpMethod::Post,
        "https://h/f?b=2",
        &[("a", "1"), ("b", "x y")],
        &[],
    );
    // The query of the URL is `b=2`; the fixture pins `a=1&b=2`, so the argument form is what makes it match
    assert_eq!(
        text,
        Ok(None),
        "a differing query must be a mismatch, collected as an error"
    );
    assert!(requester.errors().to_text().contains("request mismatch"));
    // The same request built with both arguments in the query matches
    let replay = replay_case(&cases[0]);
    let requester = Requester::new(&replay, zero);
    let options = RequestOptions {
        args: vec![("a".into(), "1".into()), ("b".into(), "2".into())],
        body: b"a=1&b=x+y".to_vec().into(),
        content_type: "application/x-www-form-urlencoded".into(),
        ..RequestOptions::default()
    };
    let text = requester.send_text(HttpMethod::Post, "https://h/f", &options);
    assert_eq!(text, Ok(Some("ok".to_owned())));
    assert!(replay.unused().is_empty());
}

/// Covers: [F-UP-03]
#[test]
fn a_request_with_a_different_body_or_verb_is_a_mismatch() {
    let cases = exchanges("framework").unwrap();
    let replay = replay_case(&cases[0]);
    let requester = Requester::new(&replay, zero);
    // A GET where the fixture records a POST
    let out = requester.send_text(HttpMethod::Get, "https://h/f?a=1&b=2", &RequestOptions::default());
    assert_eq!(out, Ok(None));
    assert!(requester.errors().to_text().contains("expected POST got GET"));
}
