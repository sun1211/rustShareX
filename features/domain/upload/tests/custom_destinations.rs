//! `$TS` `custom-uploader/uploaders.test.ts` ported: the five custom destinations over a fake HTTP server.
//!
//! Original: `CustomImageUploader`, `CustomTextUploader`, `CustomFileUploader`, `CustomURLShortener`, `CustomURLSharingService`.
//! Ported from: `$TS packages/core/test/custom-uploader/uploaders.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::VecDeque;
use std::sync::Mutex;

use serde_json::{Value, json};
use sx_feature_upload::custom_destinations::ENTRIES;
use sx_http_codec::{Body, HttpRequest, HttpResponse};
use sx_uploaders::destinations::Action;
use sx_uploaders::destinations::Env;
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::ports::{Asked, EmailDetails, Ports, Prompts, TrustRequest, VideoDetails};
use sx_uploaders::request::{Reply, Requester, Transport, TransportError};
use sx_uploaders::types::{MapConfig, UploadResult};

/// One scripted answer of the fake server.
struct Answer {
    status: u16,
    body: String,
}

/// A 200 answer with a body.
fn ok(body: &str) -> Answer {
    status(200, body)
}

/// An answer with a status and a body.
fn status(code: u16, body: &str) -> Answer {
    Answer {
        status: code,
        body: body.to_owned(),
    }
}

/// A request as the destination sent it.
struct Sent {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    bytes: Vec<u8>,
}

impl Sent {
    /// The body as text.
    fn body(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }

    /// A header by case-insensitive name.
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// The fake server: answers in order (200 with an empty body when the script runs out) and records every request.
struct Script {
    answers: Mutex<VecDeque<Answer>>,
    sent: Mutex<Vec<Sent>>,
}

impl Script {
    fn sent(&self) -> std::sync::MutexGuard<'_, Vec<Sent>> {
        self.sent.lock().unwrap()
    }
}

impl Transport for Script {
    fn send(
        &self,
        request: &HttpRequest,
        _progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Reply, TransportError> {
        // Only byte bodies exist in these fakes
        let bytes = match &request.body {
            Body::Bytes(b) => (**b).clone(),
            Body::Empty => Vec::new(),
        };
        self.sent.lock().unwrap().push(Sent {
            method: request.method.as_str().to_owned(),
            url: request.url.clone(),
            headers: request.headers.clone(),
            bytes,
        });
        let answer = self.answers.lock().unwrap().pop_front().unwrap_or_else(|| ok(""));
        Ok(Reply {
            response: HttpResponse {
                status: answer.status,
                headers: Vec::new(),
                body: answer.body.into_bytes(),
            },
            url: request.url.clone(),
        })
    }
}

/// The settings, the fake server and the clock of one run.
struct Harness {
    script: Script,
    config: MapConfig,
    now_ms: u64,
}

impl Harness {
    fn new(answers: Vec<Answer>, config: &[(&str, &str)]) -> Self {
        Self {
            script: Script {
                answers: Mutex::new(answers.into()),
                sent: Mutex::new(Vec::new()),
            },
            config: MapConfig::from_pairs(config),
            now_ms: 1_700_000_000_000,
        }
    }

    /// Runs `f` with an env over the fake server, no sleeping and nothing saved.
    fn run_with<R>(&self, ports: Ports<'_>, f: impl FnOnce(&Env<'_>) -> R) -> R {
        // The requester of one operation over the fake server, with a fixed random source and no waiting
        let requester = Requester::new(&self.script, || 0.0);
        let keys = ApiKeys::default();
        let random = || 0.5_f64;
        let sleep = |_: u64| {};
        let save = |_: &str, _: &str| {};
        f(&Env {
            requester: &requester,
            config: &self.config,
            keys: &keys,
            now_ms: self.now_ms,
            random: &random,
            sleep: &sleep,
            save: &save,
            on_early_url: None,
            on_progress: None,
            ports,
        })
    }

    fn run<R>(&self, f: impl FnOnce(&Env<'_>) -> R) -> R {
        self.run_with(Ports::default(), f)
    }
}

/// The user's windows of the item's functions: the first value, `title:text`, and a record of what the output box showed.
#[derive(Default)]
struct FakePrompts {
    shown: Mutex<Vec<String>>,
}

impl Prompts for FakePrompts {
    fn email_window(&self, _defaults: &EmailDetails) -> Asked<EmailDetails> {
        Asked::Unavailable
    }

    fn youtube_options(&self, _defaults: &VideoDetails) -> Asked<VideoDetails> {
        Asked::Unavailable
    }

    fn trust_server(&self, _request: &TrustRequest) -> Asked<bool> {
        Asked::Unavailable
    }

    fn confirm(&self, _title: &str, _text: &str) -> Asked<bool> {
        Asked::Unavailable
    }

    fn select(&self, values: &[String]) -> Option<String> {
        // The first value is the user's pick
        values.first().cloned()
    }

    fn input_box(&self, title: &str, text: &str) -> Option<String> {
        Some(format!("{title}:{text}"))
    }

    fn output_box(&self, title: &str, text: &str) {
        self.shown.lock().unwrap().push(format!("{title}|{text}"));
    }
}

/// The five destinations by kind.
const KINDS: [&str; 5] = ["image", "file", "text", "shortener", "sharing"];
const BODIES: [&str; 6] = [
    "None",
    "MultipartFormData",
    "FormURLEncoded",
    "JSON",
    "XML",
    "Binary",
];

/// The registry id of the custom destination of a kind.
fn id_of(kind: &str) -> &'static str {
    // One id per kind
    match kind {
        "image" => "image:CustomImageUploader",
        "file" => "file:CustomFileUploader",
        "text" => "text:CustomTextUploader",
        "shortener" => "shortener:CustomURLShortener",
        _ => "sharing:CustomURLSharingService",
    }
}

/// The selected-index setting of a kind.
fn selected_key(kind: &str) -> &'static str {
    // One key per kind
    match kind {
        "image" => "CustomImageUploaderSelected",
        "file" => "CustomFileUploaderSelected",
        "text" => "CustomTextUploaderSelected",
        "shortener" => "CustomURLShortenerSelected",
        _ => "CustomURLSharingServiceSelected",
    }
}

/// An item with the given members over the `baseItem` defaults of the `$TS` helpers.
fn item(over: Value) -> Value {
    let mut base =
        json!({ "Version": "21.0.0", "DestinationType": "None", "RequestMethod": "POST", "Body": "None" });
    // The members of `over` replace the defaults
    for (key, value) in over.as_object().unwrap() {
        base[key] = value.clone();
    }
    base
}

/// What a run needs besides the item.
#[derive(Default)]
struct Run<'a> {
    file_name: Option<&'a str>,
    input: &'a str,
    answers: Vec<Answer>,
    prompts: Option<&'a FakePrompts>,
    now_ms: Option<u64>,
}

/// Runs the item as a destination of `kind` against the scripted answers: the result and the harness that recorded the requests.
fn run_item(item: &Value, kind: &str, options: Run<'_>) -> (UploadResult, Harness) {
    let list = Value::Array(vec![item.clone()]).to_string();
    let config = [("CustomUploadersList", list.as_str()), (selected_key(kind), "0")];
    let mut h = Harness::new(options.answers, &config);
    // The test clock
    if let Some(now) = options.now_ms {
        h.now_ms = now;
    }
    let entry = ENTRIES.iter().find(|e| e.id == id_of(kind)).unwrap();
    let ports = Ports {
        prompts: options
            .prompts
            .map(|p| p as &dyn sx_uploaders::destinations::ports::Prompts),
        ..Ports::default()
    };
    // File destinations take the content, address destinations the address
    let result = match entry.action {
        Action::File(run) => {
            // An empty input stands for the sample file content
            let text = if options.input.is_empty() {
                "FILEBYTES"
            } else {
                options.input
            };
            h.run_with(ports, |env| {
                run(env, options.file_name.unwrap_or("shot.png"), text.as_bytes())
            })
        }
        Action::Url(run) => h.run_with(ports, |env| run(env, options.input)),
    }
    .unwrap();
    (result, h)
}

/// The error texts of a result.
fn errors_of(result: &UploadResult) -> Vec<String> {
    result.errors.list().iter().map(|e| e.text.clone()).collect()
}

mod body_matrix {
    use super::*;

    /// Covers: [F-CU-06] [FS-09-03]
    #[test]
    fn every_kind_with_every_body_is_sent_or_refused_as_the_matrix_of_flow_09_says() {
        // Scenario: one cell of the matrix with a form name, one argument and a data template
        let supported = |kind: &str, body: &str| match kind {
            "image" | "file" => matches!(body, "MultipartFormData" | "Binary"),
            "text" => true,
            _ => body != "Binary",
        };
        // Every kind with every body
        for kind in KINDS {
            // Every body of the matrix
            for body in BODIES {
                let spec = item(json!({
                    "Body": body, "RequestURL": "https://h/up", "FileFormName": "file",
                    "Arguments": { "a": "1" }, "Data": "{\"v\":\"{input}\"}", "URL": "{response}",
                }));
                let (result, h) = run_item(
                    &spec,
                    kind,
                    Run {
                        input: "IN",
                        answers: vec![ok("RESPONSE")],
                        ..Run::default()
                    },
                );
                let sent = h.script.sent();
                // A refused cell says so and sends nothing
                if !supported(kind, body) {
                    assert_eq!(
                        (sent.len(), errors_of(&result)),
                        (0, vec![format!("Unsupported request format: {body}")]),
                        "{kind} with a {body} body"
                    );
                    continue;
                }
                assert_eq!(sent.len(), 1, "{kind} with a {body} body");
                assert_eq!(sent[0].url, "https://h/up", "{kind} with a {body} body");
                // The mapped URL comes from the response; a shortener keeps it as the shortened URL
                let mapped = if kind == "shortener" {
                    &result.shortened_url
                } else {
                    &result.url
                };
                assert_eq!(mapped.as_deref(), Some("RESPONSE"), "{kind} with a {body} body");
            }
        }
    }
}

mod multipart_rules {
    use super::*;

    /// Covers: [F-CU-06] [FS-09-04]
    #[test]
    fn an_image_or_file_upload_without_a_file_form_name_is_an_error_a_text_upload_without_it_sends_the_arguments_only()
     {
        // Scenario: no FileFormName on each kind
        let spec = item(
            json!({ "Body": "MultipartFormData", "RequestURL": "https://h/up", "Arguments": { "k": "v" } }),
        );
        // Image and file uploads need the name of the file part
        for kind in ["image", "file"] {
            let (result, h) = run_item(&spec, kind, Run::default());
            assert_eq!(
                (h.script.sent().len(), errors_of(&result)),
                (0, vec!["File form name must be configured.".to_owned()]),
                "{kind}"
            );
        }
        let (_, h) = run_item(
            &spec,
            "text",
            Run {
                input: "TEXT",
                ..Run::default()
            },
        );
        let body = h.script.sent()[0].body();
        assert!(body.contains("name=\"k\""));
        assert!(!body.contains("filename="));
        assert!(!body.contains("TEXT"));
    }

    /// Covers: [F-CU-06] [FS-09-04]
    #[test]
    fn a_text_upload_with_a_file_form_name_sends_the_text_as_a_file_part_named_like_the_upload() {
        // Scenario: FileFormName "text"
        let spec = item(json!({
            "Body": "MultipartFormData", "RequestURL": "https://h/up", "FileFormName": "text", "Arguments": { "k": "v" },
        }));
        let (_, h) = run_item(
            &spec,
            "text",
            Run {
                input: "HELLO",
                file_name: Some("note.txt"),
                ..Run::default()
            },
        );
        let body = h.script.sent()[0].body();
        assert!(body.contains("name=\"text\"; filename=\"note.txt\""));
        assert!(body.contains("HELLO"));
        assert!(body.contains("name=\"k\""));
    }

    /// Covers: [F-CU-06] [FS-09-04]
    #[test]
    fn a_file_upload_sends_the_arguments_parsed_the_file_part_and_the_headers_with_the_items_method() {
        // Scenario: PUT multipart with a header and a name-pattern argument, on 2026-06-01
        let spec = item(json!({
            "Body": "MultipartFormData", "RequestMethod": "PUT", "RequestURL": "https://h/{filename}", "FileFormName": "f",
            "Arguments": { "year": "%y", "name": "{filename}" }, "Headers": { "X-Token": "t" },
        }));
        let (_, h) = run_item(
            &spec,
            "file",
            Run {
                file_name: Some("a b.png"),
                now_ms: Some(1_780_272_000_000),
                ..Run::default()
            },
        );
        let sent = &h.script.sent()[0];
        // The verb and the address come from the item, the name encoded in the address only
        assert_eq!(
            (sent.method.as_str(), sent.url.as_str()),
            ("PUT", "https://h/a%20b.png")
        );
        assert_eq!(sent.header("X-Token"), Some("t"));
        let body = sent.body();
        assert!(body.contains("name=\"year\"\r\n\r\n2026"));
        assert!(body.contains("name=\"name\"\r\n\r\na b.png"));
        assert!(body.contains("name=\"f\"; filename=\"a b.png\""));
        assert!(body.contains("FILEBYTES"));
    }
}

mod data_body {
    use super::*;

    /// Covers: [F-CU-07] [FS-09-05]
    #[test]
    fn a_json_text_upload_posts_the_escaped_data_with_the_content_type_and_maps_the_url() {
        // Scenario: full request with quotes in the text
        let spec = item(json!({
            "Body": "JSON", "RequestURL": "https://h/paste", "Data": "{\"c\":\"{input}\"}", "URL": "{json:id}",
        }));
        let (result, h) = run_item(
            &spec,
            "text",
            Run {
                input: "hi \"there\"",
                answers: vec![ok("{\"id\":\"abc\"}")],
                ..Run::default()
            },
        );
        let sent = &h.script.sent()[0];
        assert_eq!(
            (sent.method.as_str(), sent.url.as_str(), sent.body().as_str()),
            ("POST", "https://h/paste", "{\"c\":\"hi \\\"there\\\"\"}")
        );
        assert_eq!(sent.header("Content-Type"), Some("application/json"));
        assert_eq!(result.url.as_deref(), Some("abc"));
    }
}

mod response_mapping {
    use super::*;

    fn multipart(over: Value) -> Value {
        let mut base =
            item(json!({ "Body": "MultipartFormData", "RequestURL": "https://h/u", "FileFormName": "f" }));
        // The members of `over` replace the multipart defaults
        for (key, value) in over.as_object().unwrap() {
            base[key] = value.clone();
        }
        base
    }

    /// Covers: [F-CU-08] [FS-09-11]
    #[test]
    fn success_with_an_empty_url_template_uses_the_whole_body_templates_map_url_thumbnail_and_deletion() {
        // Scenario: both forms
        let (plain, _) = run_item(
            &multipart(json!({})),
            "file",
            Run {
                answers: vec![ok("https://h/raw")],
                ..Run::default()
            },
        );
        assert_eq!(plain.url.as_deref(), Some("https://h/raw"));
        let spec = multipart(
            json!({ "URL": "{json:u}", "ThumbnailURL": "{json:t}", "DeletionURL": "https://h/del/{json:d}" }),
        );
        let (mapped, _) = run_item(
            &spec,
            "file",
            Run {
                answers: vec![ok("{\"u\":\"U\",\"t\":\"T\",\"d\":\"D\"}")],
                ..Run::default()
            },
        );
        assert_eq!(
            (
                mapped.url.as_deref(),
                mapped.thumbnail_url.as_deref(),
                mapped.deletion_url.as_deref()
            ),
            (Some("U"), Some("T"), Some("https://h/del/D"))
        );
    }

    /// Covers: [F-CU-08] [FS-09-11]
    #[test]
    fn a_failed_request_puts_the_parsed_error_message_first_invalid_json_and_other_parse_problems_have_their_own_messages()
     {
        // Scenario: 400 with an error field; success with non-JSON; success with an unknown function
        let failing = multipart(json!({
            "RequestURL": "https://www.h.com/u", "URL": "{json:u}", "ErrorMessage": "Server said: {json:error}",
        }));
        let (failed, _) = run_item(
            &failing,
            "file",
            Run {
                answers: vec![status(400, "{\"error\":\"too big\"}")],
                ..Run::default()
            },
        );
        assert_eq!(errors_of(&failed)[0], "Server said: too big");
        // The transport's own error follows the parsed message
        assert!(failed.errors.count() > 1);
        let (invalid, _) = run_item(
            &failing,
            "file",
            Run {
                answers: vec![ok("<html>")],
                ..Run::default()
            },
        );
        assert!(
            errors_of(&invalid)[0].starts_with("Invalid JSON response from h.com"),
            "{:?}",
            errors_of(&invalid)
        );
        let mut bogus = failing.clone();
        bogus["URL"] = json!("{bogus}");
        let (unknown, _) = run_item(
            &bogus,
            "file",
            Run {
                answers: vec![ok("{}")],
                ..Run::default()
            },
        );
        let first = errors_of(&unknown)[0].clone();
        // The generic parse failure names the host and the problem
        assert!(
            first.starts_with("Unable to parse response from h.com\n\n"),
            "{first}"
        );
        assert!(first.contains("Invalid function name: bogus"), "{first}");
    }

    /// Covers: [F-CU-08] [FS-09-11]
    #[test]
    fn an_output_box_url_gives_an_empty_url_shorteners_fill_the_shortened_url_sharers_expect_none() {
        // Scenario: outputbox template; shortener; sharer. The original only lifts the URL expectation for the literal text
        // "{output:", which is not a function, so an `{outputbox:…}` URL stays "expected" and is simply empty (ported quirk).
        let prompts = FakePrompts::default();
        let (output, _) = run_item(
            &multipart(json!({ "URL": "{outputbox:{json:text}}" })),
            "file",
            Run {
                answers: vec![ok("{\"text\":\"hi\"}")],
                prompts: Some(&prompts),
                ..Run::default()
            },
        );
        assert_eq!(
            (
                output.url.as_deref(),
                output.is_url_expected,
                prompts.shown.lock().unwrap().clone()
            ),
            (Some(""), true, vec!["Output|hi".to_owned()])
        );
        let shortener = item(json!({
            "Body": "FormURLEncoded", "RequestURL": "https://s/api", "Arguments": { "url": "{input}" }, "URL": "{json:short}",
        }));
        let (short, h) = run_item(
            &shortener,
            "shortener",
            Run {
                input: "https://long/x?y=1",
                answers: vec![ok("{\"short\":\"https://s/a1\"}")],
                ..Run::default()
            },
        );
        assert_eq!(
            (short.shortened_url.as_deref(), h.script.sent()[0].body()),
            (
                Some("https://s/a1"),
                "url=https%3a%2f%2flong%2fx%3fy%3d1".to_owned()
            )
        );
        let sharer = item(json!({ "Body": "None", "RequestURL": "https://share/?u={input}" }));
        let (shared, h) = run_item(
            &sharer,
            "sharing",
            Run {
                input: "https://p/1",
                answers: vec![ok("")],
                ..Run::default()
            },
        );
        assert_eq!(
            (shared.is_url_expected, h.script.sent()[0].url.clone()),
            (false, "https://share/?u=https%3A%2F%2Fp%2F1".to_owned())
        );
    }

    /// Covers: [F-CU-08] [FS-09-11]
    #[test]
    fn a_binary_file_upload_sends_the_bytes_with_the_files_mime_type() {
        // Scenario: PUT binary
        let spec = item(json!({
            "Body": "Binary", "RequestMethod": "PUT", "RequestURL": "https://h/{filename}", "URL": "https://h/{filename}",
        }));
        let (result, h) = run_item(
            &spec,
            "file",
            Run {
                file_name: Some("pic.png"),
                answers: vec![ok("ok")],
                ..Run::default()
            },
        );
        let sent = &h.script.sent()[0];
        assert_eq!(
            (sent.method.as_str(), sent.url.as_str(), sent.body().as_str()),
            ("PUT", "https://h/pic.png", "FILEBYTES")
        );
        assert_eq!(sent.header("Content-Type"), Some("image/png"));
        assert_eq!(result.url.as_deref(), Some("https://h/pic.png"));
    }
}

mod registry {
    use super::*;

    /// Covers: [F-CU-17] [F-DST-007] [F-DST-019] [F-DST-051] [F-DST-065] [F-DST-078] [FS-10-04]
    #[test]
    fn the_five_destinations_check_their_selected_index_and_honour_a_workflow_override_clamped() {
        // Scenario: two uploaders in the list; the selected indexes 1, 5, 0, 0 and -1
        let list = Value::Array(vec![
            item(json!({ "Name": "A", "RequestURL": "https://a/" })),
            item(json!({ "Name": "B", "RequestURL": "https://b/" })),
        ])
        .to_string();
        let pairs = [
            ("CustomUploadersList", list.as_str()),
            ("CustomImageUploaderSelected", "1"),
            ("CustomTextUploaderSelected", "5"),
            ("CustomFileUploaderSelected", "0"),
            ("CustomURLShortenerSelected", "0"),
            ("CustomURLSharingServiceSelected", "-1"),
        ];
        let config = MapConfig::from_pairs(&pairs);
        let checks: Vec<bool> = KINDS
            .iter()
            .map(|kind| {
                let entry = ENTRIES.iter().find(|e| e.id == id_of(kind)).unwrap();
                (entry.check)(&config, &ApiKeys::default())
            })
            .collect();
        // image, file, text, shortener, sharing
        assert_eq!(checks, [true, true, false, true, false]);
        // A text run with no valid selection sends nothing and says why
        let h = Harness::new(vec![], &pairs);
        let entry = ENTRIES
            .iter()
            .find(|e| e.id == "text:CustomTextUploader")
            .unwrap();
        // The text destination is a file destination
        let Action::File(run) = entry.action else {
            panic!("text is a file destination")
        };
        let none = h.run(|env| run(env, "n.txt", b"x")).unwrap();
        assert_eq!(
            (h.script.sent().len(), errors_of(&none)),
            (0, vec!["No custom uploader is selected.".to_owned()])
        );
        // A workflow override picks its own item, clamped into the list
        let mut with_override = pairs.to_vec();
        with_override.push(("CustomUploaderIndex", "99"));
        let h = Harness::new(vec![ok("done")], &with_override);
        h.run(|env| run(env, "n.txt", b"x")).unwrap();
        assert_eq!(h.script.sent()[0].url, "https://b/");
        // An empty list stays unusable even with an override
        let empty = [("CustomUploadersList", "[]"), ("CustomUploaderIndex", "99")];
        let h = Harness::new(vec![], &empty);
        let result = h.run(|env| run(env, "n.txt", b"x")).unwrap();
        assert_eq!(
            (h.script.sent().len(), errors_of(&result)),
            (0, vec!["No custom uploader is selected.".to_owned()])
        );
    }
}
