//! Analyze image: provider requests and answers, and the service over fake IO.
//!
//! Ported from: `$TS packages/core/test/features/tools/analyze-image.test.ts` and
//! `packages/core/test/services/image-analysis-service.test.ts`.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use serde_json::{Value, json};
use sx_tools_data::analyze_image::{
    AiHttp, AiImage, AiMethod, AiOptions, AiOptionsStore, AiProvider, AiRequest, AiSecrets, AnalysisResult,
    Clock, ConnectionResult, HttpAnswer, ImageAnalysisService, ImageConverter, ImageFormat, KeyUpdates,
    ModelsResult, api_key_name, build_analyze_request, build_models_request, combine_ai_url, has_api_key,
    image_mime_for, missing_key_message, parse_analyze_response, parse_model_ids, reasoning_effort_for,
};

/// A picture as the providers receive it.
fn image() -> AiImage {
    AiImage {
        base64: "QUJD".into(),
        mime: "image/jpeg".into(),
    }
}

/// The request body parsed back to JSON.
fn body_json(request: &AiRequest) -> Value {
    serde_json::from_str(request.body.as_deref().unwrap_or("")).unwrap_or(Value::Null)
}

/// A header value by name.
fn header<'a>(request: &'a AiRequest, name: &str) -> Option<&'a str> {
    request
        .headers
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

/// Default options with one change applied.
fn options(change: impl FnOnce(&mut AiOptions)) -> AiOptions {
    let mut o = AiOptions::default();
    change(&mut o);
    o
}

/// Covers: [F-T-07] [FS-15-07]
#[test]
fn openai_responses_request_shape() {
    // Ported: "OpenAI responses request: bearer key, reasoning, verbosity, input_text + input_image data URI, store false"
    let request = build_analyze_request(&AiOptions::default(), "sk-test", &image(), "Describe");
    assert_eq!(request.method, AiMethod::Post);
    assert_eq!(request.url, "https://api.openai.com/v1/responses");
    assert_eq!(
        request.headers,
        vec![
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("Authorization".to_owned(), "Bearer sk-test".to_owned())
        ]
    );
    assert_eq!(
        body_json(&request),
        json!({
            "model": "gpt-5-mini", "reasoning": {"effort": "minimal"}, "store": false, "text": {"verbosity": "medium"},
            "input": [{"role": "user", "content": [
                {"type": "input_text", "text": "Describe"},
                {"type": "input_image", "image_url": "data:image/jpeg;base64,QUJD"}]}]
        })
    );
}

/// Covers: [F-T-07] [FS-15-07]
#[test]
fn custom_url_path_appended_once_and_empty_prompt_default() {
    // Ported: "a custom OpenAI URL is used with the path appended once, and an empty prompt falls back"
    let with_url = |url: &str| options(|o| o.openai_custom_url = Some(url.into()));
    let url_of = |o: &AiOptions| build_analyze_request(o, "k", &image(), "").url;
    assert_eq!(
        url_of(&with_url("http://localhost:1234/")),
        "http://localhost:1234/v1/responses"
    );
    assert_eq!(
        url_of(&with_url("http://x/v1/responses")),
        "http://x/v1/responses"
    );
    // A blank custom URL means the official host
    assert_eq!(url_of(&with_url("   ")), "https://api.openai.com/v1/responses");
    let body = body_json(&build_analyze_request(&AiOptions::default(), "k", &image(), ""));
    assert_eq!(body["input"][0]["content"][0]["text"], "What is in this image?");
    assert_eq!(combine_ai_url("http://a//", "//b"), "http://a/b");
}

/// Covers: [F-T-07] [FS-15-07]
#[test]
fn reasoning_effort_rules() {
    // Ported: "gpt-5.x models turn minimal or missing effort into none; others keep or default it"
    let got = [
        reasoning_effort_for("gpt-5.2", Some("minimal")),
        reasoning_effort_for("gpt-5.2", None),
        reasoning_effort_for("gpt-5.1", Some("high")),
        reasoning_effort_for("gpt-5-mini", None),
        reasoning_effort_for("gpt-5-mini", Some("low")),
    ];
    assert_eq!(got, ["none", "none", "high", "minimal", "low"]);
}

/// Covers: [F-T-07] [FS-15-07]
#[test]
fn legacy_request_is_chat_completion() {
    // Ported: "the legacy OpenAI request is a chat completion with text + image_url"
    let request = build_analyze_request(
        &options(|o| o.provider = AiProvider::OpenAiLegacy),
        "k",
        &image(),
        "Q",
    );
    assert_eq!(request.url, "https://api.openai.com/v1/chat/completions");
    assert_eq!(
        body_json(&request),
        json!({"model": "gpt-5-mini", "messages": [{"role": "user", "content": [
            {"type": "text", "text": "Q"}, {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64,QUJD"}}]}]})
    );
}

/// Covers: [F-T-07] [FS-15-07]
#[test]
fn gemini_and_openrouter_requests() {
    // Ported: "Gemini puts the key in the URL and sends inline_data; OpenRouter is a bearer chat completion"
    let png = AiImage {
        base64: "QUJD".into(),
        mime: "image/png".into(),
    };
    let gemini = build_analyze_request(
        &options(|o| {
            o.provider = AiProvider::Gemini;
            o.gemini_model = "gemini-2.5-flash".into();
        }),
        "gk",
        &png,
        "Q",
    );
    // Gemini: key in the URL, one JSON content type header
    assert_eq!(
        gemini.url,
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent?key=gk"
    );
    assert_eq!(
        gemini.headers,
        vec![("Content-Type".to_owned(), "application/json".to_owned())]
    );
    assert_eq!(
        body_json(&gemini),
        json!({"contents": [{"parts": [{"text": "Q"}, {"inline_data": {"mime_type": "image/png", "data": "QUJD"}}]}]})
    );
    let router = build_analyze_request(
        &options(|o| {
            o.provider = AiProvider::OpenRouter;
            o.openrouter_model = "openai/gpt-4o".into();
        }),
        "rk",
        &png,
        "Q",
    );
    assert_eq!(router.url, "https://openrouter.ai/api/v1/chat/completions");
    assert_eq!(header(&router, "Authorization"), Some("Bearer rk"));
    let body = body_json(&router);
    assert_eq!(body["model"], "openai/gpt-4o");
    assert_eq!(body["max_tokens"], 1024);
    assert_eq!(
        [
            image_mime_for(AiProvider::OpenAi),
            image_mime_for(AiProvider::OpenAiLegacy),
            image_mime_for(AiProvider::Gemini),
            image_mime_for(AiProvider::OpenRouter)
        ],
        ["image/jpeg", "image/jpeg", "image/png", "image/png"]
    );
}

/// Covers: [F-T-07] [FS-15-07]
#[test]
fn answers_per_provider_and_odd_answers() {
    // Ported: "each provider's answer text is found; empty or odd answers give an empty text"
    let openai =
        json!({"output": [{"type": "reasoning"}, {"content": [{"type": "output_text", "text": "A cat"}]}]});
    assert_eq!(parse_analyze_response(AiProvider::OpenAi, &openai), "A cat");
    assert_eq!(
        parse_analyze_response(
            AiProvider::OpenAi,
            &json!({"output": [{"content": [{"text": ""}]}]})
        ),
        ""
    );
    let chat = |t: &str| json!({"choices": [{"message": {"content": t}}]});
    assert_eq!(
        parse_analyze_response(AiProvider::OpenAiLegacy, &chat("Legacy")),
        "Legacy"
    );
    assert_eq!(
        parse_analyze_response(
            AiProvider::Gemini,
            &json!({"candidates": [{"content": {"parts": [{"text": "Gem"}]}}]})
        ),
        "Gem"
    );
    assert_eq!(
        parse_analyze_response(AiProvider::OpenRouter, &chat("Router")),
        "Router"
    );
    // Empty object, plain text and nothing at all
    assert_eq!(parse_analyze_response(AiProvider::Gemini, &json!({})), "");
    assert_eq!(parse_analyze_response(AiProvider::OpenRouter, &json!("text")), "");
    assert_eq!(parse_analyze_response(AiProvider::OpenAi, &Value::Null), "");
}

/// Covers: [F-T-07] [FS-15-07]
#[test]
fn models_requests_and_sorted_ids() {
    // Ported: "model requests use each provider's endpoint; ids come back sorted ignoring case"
    let req = build_models_request(&AiOptions::default(), " k ");
    assert_eq!(req.method, AiMethod::Get);
    assert_eq!(req.url, "https://api.openai.com/v1/models");
    assert_eq!(
        req.headers,
        vec![("Authorization".to_owned(), "Bearer k".to_owned())]
    );
    assert!(req.body.is_none());
    // Custom OpenAI URL, Gemini key in the query (percent-encoded), OpenRouter endpoint
    let custom = options(|o| o.openai_custom_url = Some("http://h/".into()));
    assert_eq!(build_models_request(&custom, "k").url, "http://h/v1/models");
    let gem = options(|o| o.provider = AiProvider::Gemini);
    assert_eq!(
        build_models_request(&gem, "a b").url,
        "https://generativelanguage.googleapis.com/v1beta/models?key=a%20b"
    );
    let router = options(|o| o.provider = AiProvider::OpenRouter);
    assert_eq!(
        build_models_request(&router, "k").url,
        "https://openrouter.ai/api/v1/models"
    );
    // Blank, missing and unsorted ids are filtered and sorted ignoring case
    let body = json!({"data": [{"id": "b"}, {"id": "A"}, {"id": ""}, {"nope": 1}, {"id": "a2"}]});
    assert_eq!(parse_model_ids(&body), ["A", "a2", "b"]);
    assert!(parse_model_ids(&json!("junk")).is_empty());
}

/// Covers: [F-T-07] [FS-15-07]
#[test]
fn key_names_and_helpers() {
    // Ported: "key names and helpers"
    assert_eq!(
        [
            api_key_name(AiProvider::OpenAi),
            api_key_name(AiProvider::OpenAiLegacy),
            api_key_name(AiProvider::Gemini),
            api_key_name(AiProvider::OpenRouter)
        ],
        ["ai.OpenAI", "ai.OpenAI", "ai.Gemini", "ai.OpenRouter"]
    );
    let keys = |k: &str, v: &str| BTreeMap::from([(k.to_owned(), v.to_owned())]);
    assert!(has_api_key(&keys("ai.Gemini", " x "), AiProvider::Gemini));
    assert!(!has_api_key(&keys("ai.Gemini", " "), AiProvider::Gemini));
    assert!(!has_api_key(&BTreeMap::new(), AiProvider::OpenAi));
    assert_eq!(
        missing_key_message(AiProvider::Gemini),
        "Enter a Gemini API key first."
    );
    assert_eq!(
        missing_key_message(AiProvider::OpenRouter),
        "Enter an OpenRouter API key first."
    );
    assert_eq!(
        missing_key_message(AiProvider::OpenAiLegacy),
        "Enter an OpenAI API key first."
    );
}

/// The recorded effects and scripted answers of the fake IO.
struct Fakes {
    /// Requests seen: url, headers, body.
    requests: RefCell<Vec<AiRequest>>,
    /// The scripted answer.
    status: u16,
    /// The scripted answer body.
    reply: String,
    /// Fail every request like a dropped connection.
    throws: bool,
    /// The converter returns nothing.
    convert_fails: bool,
    /// Stored secrets.
    secrets: RefCell<BTreeMap<String, String>>,
    /// The saved options.
    options: RefCell<AiOptions>,
    /// The fake clock; each request advances it 30 ms.
    clock: Cell<i64>,
}

impl Fakes {
    /// The defaults of the `$TS` `setup`.
    fn new() -> Self {
        Self {
            requests: RefCell::new(Vec::new()),
            status: 200,
            reply: r#"{"output":[{"content":[{"text":"A dog"}]}]}"#.into(),
            throws: false,
            convert_fails: false,
            secrets: RefCell::new(BTreeMap::new()),
            options: RefCell::new(AiOptions::default()),
            clock: Cell::new(100),
        }
    }

    /// One secret pre-stored.
    fn with_key(self, name: &str, value: &str) -> Self {
        self.secrets.borrow_mut().insert(name.into(), value.into());
        self
    }

    /// The service over these fakes.
    fn service(&self) -> ImageAnalysisService<'_> {
        ImageAnalysisService::new(self, self, self, self, self)
    }
}

impl AiHttp for Fakes {
    fn send(&self, request: &AiRequest, _timeout_ms: u64) -> Result<HttpAnswer, String> {
        self.requests.borrow_mut().push(request.clone());
        self.clock.set(self.clock.get() + 30);
        // A dropped connection names the URL, as the TS double did
        if self.throws {
            return Err(format!("network down for {}", request.url));
        }
        Ok(HttpAnswer {
            status: self.status,
            body: self.reply.clone(),
        })
    }
}

impl AiSecrets for Fakes {
    fn get(&self, name: &str) -> Option<String> {
        self.secrets.borrow().get(name).cloned()
    }
    fn set(&self, name: &str, value: &str) {
        self.secrets.borrow_mut().insert(name.into(), value.into());
    }
    fn delete(&self, name: &str) {
        self.secrets.borrow_mut().remove(name);
    }
}

impl AiOptionsStore for Fakes {
    fn get(&self) -> AiOptions {
        self.options.borrow().clone()
    }
    fn set(&self, options: AiOptions) {
        *self.options.borrow_mut() = options;
    }
}

impl ImageConverter for Fakes {
    fn convert(&self, bytes: &[u8], format: ImageFormat) -> Option<Vec<u8>> {
        // The fake can refuse the conversion
        if self.convert_fails {
            return None;
        }
        let mut out = bytes.to_vec();
        // The marker byte tells which format was asked for
        out.push(if format == ImageFormat::Jpeg { 1 } else { 2 });
        Some(out)
    }
}

impl Clock for Fakes {
    fn now(&self) -> i64 {
        self.clock.get()
    }
}

/// Covers: [F-T-07] [FS-15-07] [S-TOOL-13]
#[test]
fn analyze_sends_converted_picture_and_reports_time() {
    // Ported: "analyzes with the stored key, sends the converted picture and reports the answer and the time"
    let fakes = Fakes::new().with_key("ai.OpenAI", "sk-secret");
    let result = fakes.service().analyze(&[65, 66], "What is it?");
    assert_eq!(
        result,
        AnalysisResult::Done {
            text: "A dog".into(),
            milliseconds: 30
        }
    );
    let requests = fakes.requests.borrow();
    assert_eq!(requests.len(), 1);
    assert_eq!(header(&requests[0], "Authorization"), Some("Bearer sk-secret"));
    // 65, 66 + marker 1 -> "QUIB"
    assert_eq!(
        body_json(&requests[0])["input"][0]["content"][1]["image_url"],
        "data:image/jpeg;base64,QUIB"
    );
}

/// Covers: [F-T-07] [FS-15-07] [S-TOOL-13]
#[test]
fn analyze_failures_become_key_free_messages() {
    // Ported: "without a key nothing is sent; an unreadable picture, an HTTP error and a network failure ..."
    let no_key = Fakes::new();
    // Either outcome carries one text
    let message = |r: AnalysisResult| match r {
        AnalysisResult::Failed { message } => message,
        AnalysisResult::Done { text, .. } => text,
    };
    assert_eq!(
        message(no_key.service().analyze(&[1], "q")),
        "Configure an API key in Options before analyzing."
    );
    assert!(no_key.requests.borrow().is_empty());
    let mut bad_image = Fakes::new().with_key("ai.OpenAI", "k");
    bad_image.convert_fails = true;
    assert_eq!(
        message(bad_image.service().analyze(&[1], "q")),
        "The image could not be read."
    );
    let mut http = Fakes::new().with_key("ai.OpenAI", "sk-secret");
    http.status = 401;
    http.reply = r#"{"error":"bad key"}"#.into();
    let failed = message(http.service().analyze(&[1], "q"));
    assert_eq!(
        failed,
        r#"The AI service returned an error (HTTP 401): {"error":"bad key"}"#
    );
    let mut down = Fakes::new().with_key("ai.Gemini", "gem-secret");
    down.options.borrow_mut().provider = AiProvider::Gemini;
    down.throws = true;
    let offline = message(down.service().analyze(&[1], "q"));
    assert_eq!(
        offline,
        "The AI service could not be reached. Check your internet connection."
    );
    // The key never reaches a message, not even through the transport error
    assert!(!format!("{failed}{offline}").contains("secret"));
}

/// Covers: [F-T-07] [FS-15-07]
#[test]
fn long_error_bodies_are_cut_at_200() {
    // Ported: "long error bodies are cut at 200 characters"
    let mut fakes = Fakes::new().with_key("ai.OpenAI", "k");
    fakes.status = 500;
    fakes.reply = "x".repeat(500);
    let message = failure_message(fakes.service().analyze(&[1], "q"));
    assert_eq!(
        message,
        format!(
            "The AI service returned an error (HTTP 500): {}...",
            "x".repeat(200)
        )
    );
    // Exactly 200 characters is not cut
    fakes.reply = "y".repeat(200);
    let message = failure_message(fakes.service().analyze(&[1], "q"));
    assert!(message.ends_with(&"y".repeat(200)) && !message.ends_with("..."));
}

/// The failure text, or a marker that no expected text equals.
fn failure_message(result: AnalysisResult) -> String {
    // A failure yields its message
    if let AnalysisResult::Failed { message } = result {
        message
    } else {
        "<not a failure>".to_owned()
    }
}

/// Covers: [F-T-07] [FS-15-07] [S-TOOL-13]
#[test]
fn plaintext_keys_migrate_and_save_never_writes_keys() {
    // Ported: "plaintext keys found in settings move to the SecureStore and are removed from the settings"
    let fakes = Fakes::new();
    {
        let mut o = fakes.options.borrow_mut();
        o.openai_api_key = Some(" sk-old ".into());
        o.gemini_api_key = Some("gem".into());
    }
    // The first view migrates the plaintext keys
    let service = fakes.service();
    let view = service.view();
    assert_eq!(
        (view.keys.openai, view.keys.gemini, view.keys.openrouter),
        (true, true, false)
    );
    // The secret store holds the trimmed key and the settings lost it
    assert_eq!(
        fakes.secrets.borrow().get("ai.OpenAI").map(String::as_str),
        Some("sk-old")
    );
    assert!(fakes.options.borrow().openai_api_key.is_none());
    // A save with a leaking key and mixed updates: set, delete, set
    let mut leaking = fakes.options.borrow().clone();
    leaking.openai_api_key = Some("leak".into());
    let saved = service.save(
        leaking,
        &KeyUpdates {
            openai: Some("sk-new".into()),
            gemini: Some(String::new()),
            openrouter: Some("or-key".into()),
        },
    );
    assert_eq!(
        (saved.keys.openai, saved.keys.gemini, saved.keys.openrouter),
        (true, false, true)
    );
    assert_eq!(
        fakes.secrets.borrow().get("ai.OpenAI").map(String::as_str),
        Some("sk-new")
    );
    assert!(fakes.options.borrow().openai_api_key.is_none());
    service.set_prompt("Describe it");
    assert_eq!(fakes.options.borrow().input, "Describe it");
}

/// Covers: [F-T-07] [FS-15-07]
#[test]
fn connection_test_and_model_loading() {
    // Ported: "test connection and load models use the typed key before saving; the other providers list no models"
    let mut models = Fakes::new();
    models.reply = r#"{"data":[{"id":"gpt-b"},{"id":"gpt-a"}]}"#.into();
    let typed = KeyUpdates {
        openai: Some("typed".into()),
        ..KeyUpdates::default()
    };
    let opts = models.options.borrow().clone();
    assert_eq!(
        models.service().test_connection(&opts, &typed),
        ConnectionResult {
            ok: true,
            message: "Connection OK.".into()
        }
    );
    assert_eq!(
        header(&models.requests.borrow()[0], "Authorization"),
        Some("Bearer typed")
    );
    assert_eq!(
        models.service().load_models(&opts, &typed),
        ModelsResult::Loaded(vec!["gpt-a".into(), "gpt-b".into()])
    );
    let mut bad = Fakes::new();
    bad.status = 403;
    bad.reply = "no".into();
    let opts = bad.options.borrow().clone();
    let k = KeyUpdates {
        openai: Some("k".into()),
        ..KeyUpdates::default()
    };
    assert_eq!(
        bad.service().test_connection(&opts, &k),
        ConnectionResult {
            ok: false,
            message: "The AI service returned an error (HTTP 403): no".into()
        }
    );
    assert!(matches!(
        bad.service().load_models(&opts, &k),
        ModelsResult::Failed { .. }
    ));
    // No typed key and nothing stored
    let none = KeyUpdates::default();
    assert_eq!(
        bad.service().test_connection(&opts, &none).message,
        "Enter an OpenAI API key first."
    );
    assert_eq!(
        bad.service().load_models(&opts, &none),
        ModelsResult::Failed {
            message: "Enter an OpenAI API key first.".into()
        }
    );
    // Only the OpenAI family lists models
    let gem = Fakes::new();
    gem.options.borrow_mut().provider = AiProvider::Gemini;
    let gopts = gem.options.borrow().clone();
    let g = KeyUpdates {
        gemini: Some("g".into()),
        ..KeyUpdates::default()
    };
    assert_eq!(
        gem.service().load_models(&gopts, &g),
        ModelsResult::Loaded(Vec::new())
    );
    let mut offline = Fakes::new();
    offline.throws = true;
    let opts = offline.options.borrow().clone();
    assert_eq!(
        offline.service().test_connection(&opts, &k).message,
        "The AI service could not be reached. Check your internet connection."
    );
    assert!(matches!(
        offline.service().load_models(&opts, &k),
        ModelsResult::Failed { .. }
    ));
}
