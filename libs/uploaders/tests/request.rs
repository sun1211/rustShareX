//! `$TS` `uploaders/framework.test.ts` › "request helpers" ported to the Rust [`Requester`].
//!
//! Original: none. Ported from: `$TS packages/core/test/uploaders/framework.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Mutex;

use sx_http_codec::{Body, HttpMethod, HttpRequest, HttpResponse};
use sx_uploaders::request::{
    Cancelled, FileOptions, RangeError, Reply, RequestOptions, Requester, Transport, TransportError,
    create_query_string, http_utility_url_encode, with_query,
};

/// A scripted transport: each call pops the next answer and records the request.
struct Script {
    answers: RefCell<VecDeque<Result<(u16, &'static str), TransportError>>>,
    sent: Mutex<Vec<HttpRequest>>,
}

impl Script {
    fn new(answers: Vec<Result<(u16, &'static str), TransportError>>) -> Self {
        Self {
            answers: RefCell::new(answers.into()),
            sent: Mutex::new(Vec::new()),
        }
    }

    fn body(&self, index: usize) -> String {
        // The recorded body as text
        match &self.sent.lock().unwrap()[index].body {
            Body::Bytes(bytes) => String::from_utf8_lossy(bytes).into_owned(),
            Body::Empty => String::new(),
        }
    }

    fn header(&self, index: usize, name: &str) -> Option<String> {
        self.sent.lock().unwrap()[index].header(name).map(str::to_owned)
    }
}

impl Transport for Script {
    fn send(
        &self,
        request: &HttpRequest,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Reply, TransportError> {
        self.sent.lock().unwrap().push(request.clone());
        // The whole body goes out in one step
        if let Body::Bytes(bytes) = &request.body {
            progress(bytes.len() as u64, bytes.len() as u64);
        }
        // No answer left is a network failure, as in the `$TS` fake
        let answer = self
            .answers
            .borrow_mut()
            .pop_front()
            .unwrap_or(Err(TransportError::Failed("no exchange left".into())))?;
        Ok(Reply {
            response: HttpResponse {
                status: answer.0,
                headers: Vec::new(),
                body: answer.1.as_bytes().to_vec(),
            },
            url: request.url.clone(),
        })
    }
}

/// Covers: [F-UP-03]
#[test]
fn query_strings_follow_the_original() {
    // Scenario: HttpUtility.UrlEncode keeps !*()-_. , uses + for space and lower-case hex
    assert_eq!(http_utility_url_encode("a b/é~(x)!"), "a+b%2f%c3%a9%7e(x)!");
    assert_eq!(
        create_query_string(&[("a", "1"), ("b", ""), ("c", "x y")], false),
        "a=1&b&c=x+y"
    );
    assert_eq!(create_query_string(&[("c", "x y")], true), "c=x%20y");
    assert_eq!(with_query("https://h/p", &[("a", "1")], false), "https://h/p?a=1");
    assert_eq!(
        with_query("https://h/p?x=1", &[("a", "1")], false),
        "https://h/p?x=1&a=1"
    );
    assert_eq!(with_query("https://h/p", &[], false), "https://h/p");
}

/// Covers: [F-UP-03]
#[test]
fn success_returns_text_and_failure_collects_an_error() {
    // Scenario: 200 then 500 with a body
    let script = Script::new(vec![Ok((200, "fine")), Ok((500, "boom"))]);
    let requester = Requester::new(&script, || 0.0);
    let ok = requester.send_text(HttpMethod::Get, "https://h/ok", &RequestOptions::default());
    assert_eq!(ok, Ok(Some("fine".to_owned())));
    let bad = requester.send_text(HttpMethod::Get, "https://h/bad", &RequestOptions::default());
    assert_eq!(bad, Ok(None));
    assert_eq!(requester.errors().count(), 1);
    let text = requester.errors().to_text();
    assert!(text.contains("Response status code does not indicate success: 500 (Internal Server Error)."));
    assert!(text.contains("boom"));
    assert_eq!(requester.last().unwrap().status_code, 500);
}

/// Covers: [F-UP-03]
#[test]
fn allow_non_2xx_cookies_and_network_failure() {
    // Scenario: 404 allowed, cookies, then no exchange left
    let script = Script::new(vec![Ok((404, "gone"))]);
    let requester = Requester::new(&script, || 0.0);
    let options = RequestOptions {
        allow_non_2xx: true,
        headers: vec![("Cookie".into(), "a=1".into())],
        cookies: vec![("b".into(), "2".into())],
        ..RequestOptions::default()
    };
    let info = requester
        .send(HttpMethod::Get, "https://h/x", &options)
        .unwrap()
        .unwrap();
    assert_eq!(info.status_code, 404);
    assert_eq!(requester.errors().count(), 0);
    assert_eq!(script.header(0, "Cookie").as_deref(), Some("a=1; b=2"));
    // The transport has no exchange left: an error text, not a panic
    let next = requester.send_text(HttpMethod::Get, "https://h/y", &RequestOptions::default());
    assert_eq!(next, Ok(None));
    assert_eq!(requester.errors().count(), 1);
}

/// Covers: [F-UP-03]
#[test]
fn url_encoded_and_multipart_bodies() {
    // Scenario: POST a form, then multipart text fields
    let script = Script::new(vec![Ok((200, "ok")), Ok((200, "ok"))]);
    let requester = Requester::new(&script, || 0.0);
    let form = requester.send_url_encoded(HttpMethod::Post, "https://h/f", &[("a", "1"), ("b", "x y")], &[]);
    assert_eq!(form, Ok(Some("ok".to_owned())));
    assert_eq!(script.body(0), "a=1&b=x+y");
    assert_eq!(
        script.header(0, "Content-Type").as_deref(),
        Some("application/x-www-form-urlencoded")
    );
    let multi = requester.send_multipart("https://h/m", &[("k", "v")], &[], HttpMethod::Post);
    assert_eq!(multi, Ok(Some("ok".to_owned())));
    let expected = format!(
        "multipart/form-data; boundary={}{}",
        "-".repeat(20),
        "0".repeat(32)
    );
    assert_eq!(script.header(1, "Content-Type"), Some(expected));
}

/// Covers: [F-UP-03]
#[test]
fn send_file_posts_fields_and_file_and_related_sends_metadata_first() {
    // Scenario: 10 bytes with one field, then a related upload
    let script = Script::new(vec![Ok((200, "{\"id\":1}")), Ok((200, "done"))]);
    let reported = Mutex::new(Vec::new());
    let listener = |sent: u64, total: u64| reported.lock().unwrap().push((sent, total));
    let requester = Requester::new(&script, || 0.0).with_progress(&listener);
    let options = FileOptions {
        args: vec![("key".into(), "v".into())],
        ..FileOptions::default()
    };
    let result = requester
        .send_file("https://h/up", b"0123456789", "a.png", "file", &options)
        .unwrap();
    assert!(result.is_success);
    assert_eq!(result.response.as_deref(), Some("{\"id\":1}"));
    let sent = script.body(0);
    assert!(sent.contains("name=\"key\""));
    assert!(sent.contains("name=\"file\"; filename=\"a.png\""));
    assert!(sent.contains("Content-Type: image/png"));
    assert!(sent.contains("0123456789"));
    let related = FileOptions {
        related_data: Some("{\"name\":\"a.png\"}".into()),
        ..FileOptions::default()
    };
    let second = requester
        .send_file("https://h/rel", b"DATA", "a.png", "file", &related)
        .unwrap();
    assert!(second.is_success);
    let body = script.body(1);
    assert!(body.find("{\"name\":\"a.png\"}").unwrap() < body.find("DATA").unwrap());
    assert!(
        script
            .header(1, "Content-Type")
            .unwrap()
            .starts_with("multipart/related; boundary=")
    );
    // The progress report ran to the end of the first body
    let first = reported.lock().unwrap()[0];
    assert_eq!(first.0, first.1);
}

/// Covers: [F-UP-03]
#[test]
fn failed_file_upload_keeps_the_response_only_when_asked() {
    // Scenario: 400 with a body, twice
    let first_script = Script::new(vec![Ok((400, "reason"))]);
    let first = Requester::new(&first_script, || 0.0);
    let plain = first
        .send_file("https://h/up", &[1], "a.bin", "f", &FileOptions::default())
        .unwrap();
    assert_eq!(plain.response, None);
    let second_script = Script::new(vec![Ok((400, "reason"))]);
    let mut second = Requester::new(&second_script, || 0.0);
    second.return_response_on_error = true;
    let kept = second
        .send_file("https://h/up", &[1], "a.bin", "f", &FileOptions::default())
        .unwrap();
    assert_eq!(
        (kept.is_success, kept.response.as_deref(), kept.errors.count()),
        (false, Some("reason"), 1)
    );
}

/// Covers: [F-UP-03]
#[test]
fn a_stopped_upload_is_returned_not_collected() {
    // Scenario: the transport reports a cancel
    let script = Script::new(vec![Err(TransportError::Cancelled)]);
    let requester = Requester::new(&script, || 0.0);
    let out = requester.send_text(HttpMethod::Get, "https://h/x", &RequestOptions::default());
    assert_eq!(out, Err(Cancelled));
    assert_eq!(requester.errors().count(), 0);
}

/// Covers: [F-UP-03]
#[test]
fn range_upload_sets_content_range_and_rejects_a_range_outside() {
    // Scenario: bytes 2..6 of 10, the rest from 8, then a start past the end
    let script = Script::new(vec![Ok((200, "a")), Ok((200, "b"))]);
    let requester = Requester::new(&script, || 0.0);
    let data = b"0123456789";
    requester
        .send_file_range("https://h/r", data, "a.bin", 2, 4, &FileOptions::default())
        .unwrap();
    assert_eq!(script.body(0), "2345");
    assert_eq!(script.header(0, "Content-Range").as_deref(), Some("bytes 2-5/10"));
    assert_eq!(script.sent.lock().unwrap()[0].method, HttpMethod::Put);
    requester
        .send_file_range("https://h/r", data, "a.bin", 8, -1, &FileOptions::default())
        .unwrap();
    assert_eq!(script.header(1, "Content-Range").as_deref(), Some("bytes 8-9/10"));
    let outside = requester.send_file_range("https://h/r", data, "a.bin", 11, 1, &FileOptions::default());
    assert_eq!(outside.unwrap_err(), RangeError::Outside);
}

/// Covers: [F-UP-03]
#[test]
fn download_returns_bytes_and_collects_a_failed_status() {
    // Scenario: 200 bytes, then 404
    let script = Script::new(vec![Ok((200, "BIN")), Ok((404, "no"))]);
    let requester = Requester::new(&script, || 0.0);
    let ok = requester.download(HttpMethod::Get, "https://h/d", &RequestOptions::default());
    assert_eq!(ok, Ok(Some(b"BIN".to_vec())));
    let bad = requester.download(HttpMethod::Get, "https://h/d", &RequestOptions::default());
    assert_eq!(bad, Ok(None));
    assert_eq!(requester.errors().count(), 1);
}
