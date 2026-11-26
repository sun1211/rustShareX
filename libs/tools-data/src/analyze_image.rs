//! Analyze image: the AI providers' requests and answers (pure) and the service that runs them over injected IO.
//!
//! Original: `OpenAIProvider`, `OpenAILegacyProvider`, `GeminiProvider`, `OpenRouterProvider`, `AnalyzeImageService`.
//! Ported from: `$TS packages/core/src/features/tools/analyze-image/providers.ts` and
//! `packages/core/src/services/image-analysis-service.ts`. API keys live in the secret store only (convention §13).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use sx_http_codec::base64::to_base64;

/// The providers of "Analyze image".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiProvider {
    /// OpenAI responses API.
    OpenAi,
    /// Google Gemini.
    Gemini,
    /// OpenRouter chat completions.
    OpenRouter,
    /// OpenAI chat completions.
    OpenAiLegacy,
}

/// Every provider in the original's order.
pub const AI_PROVIDERS: [AiProvider; 4] = [
    AiProvider::OpenAi,
    AiProvider::Gemini,
    AiProvider::OpenRouter,
    AiProvider::OpenAiLegacy,
];

/// The page each provider hands out API keys on.
pub fn api_key_page(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::OpenAi | AiProvider::OpenAiLegacy => "https://platform.openai.com/api-keys",
        AiProvider::Gemini => "https://aistudio.google.com/app/apikey",
        AiProvider::OpenRouter => "https://openrouter.ai/keys",
    }
}

/// The model list of the options window before "Load models".
pub fn suggested_models(provider: AiProvider) -> &'static [&'static str] {
    match provider {
        AiProvider::OpenAi | AiProvider::OpenAiLegacy => {
            &["gpt-5.2", "gpt-5.1", "gpt-5", "gpt-5-mini", "gpt-5-nano"]
        }
        AiProvider::Gemini => &[
            "gemini-2.5-flash",
            "gemini-2.5-pro",
            "gemini-2.0-flash",
            "gemini-2.0-flash-lite",
        ],
        AiProvider::OpenRouter => &[
            "openai/gpt-4o",
            "anthropic/claude-3.5-sonnet",
            "google/gemini-2.5-flash",
        ],
    }
}

/// The prompt presets of the window (Original: `PresetPrompts`).
pub const PRESET_PROMPTS: [&str; 4] = [
    "What is in this image?",
    "Thoroughly describe this image.",
    "Transcribe the image's text. Do not write anything else.",
    "Translate this text into English. Do not write anything else.",
];

/// The reasoning efforts the OpenAI options offer.
pub const OPENAI_REASONING_EFFORTS: [&str; 5] = ["none", "minimal", "low", "medium", "high"];
/// The verbosities the OpenAI options offer.
pub const OPENAI_VERBOSITIES: [&str; 3] = ["low", "medium", "high"];

/// The AI options (Original: `AIOptions`). The three plaintext key fields only exist to migrate old settings.
#[derive(Clone, Debug, PartialEq)]
pub struct AiOptions {
    /// The provider in use.
    pub provider: AiProvider,
    /// OpenAI model id.
    pub openai_model: String,
    /// OpenAI reasoning effort, `None` when unset.
    pub openai_reasoning_effort: Option<String>,
    /// OpenAI verbosity; empty means "medium".
    pub openai_verbosity: String,
    /// Gemini model id.
    pub gemini_model: String,
    /// OpenRouter model id.
    pub openrouter_model: String,
    /// OpenAI-compatible base URL; `None` or blank means the official host.
    pub openai_custom_url: Option<String>,
    /// The remembered prompt.
    pub input: String,
    /// Plaintext OpenAI key from old settings.
    pub openai_api_key: Option<String>,
    /// Plaintext Gemini key from old settings.
    pub gemini_api_key: Option<String>,
    /// Plaintext OpenRouter key from old settings.
    pub openrouter_api_key: Option<String>,
}

impl Default for AiOptions {
    /// Original: `createAIOptions`.
    fn default() -> Self {
        Self {
            provider: AiProvider::OpenAi,
            openai_model: "gpt-5-mini".into(),
            openai_reasoning_effort: Some("minimal".into()),
            openai_verbosity: "medium".into(),
            gemini_model: "gemini-1.5-flash-latest".into(),
            openrouter_model: "google/gemini-flash-1.5".into(),
            openai_custom_url: None,
            input: "What is in this image?".into(),
            openai_api_key: None,
            gemini_api_key: None,
            openrouter_api_key: None,
        }
    }
}

/// Secret store key of a provider's API key (the OpenAI family shares one).
pub fn api_key_name(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::OpenAi | AiProvider::OpenAiLegacy => "ai.OpenAI",
        AiProvider::Gemini => "ai.Gemini",
        AiProvider::OpenRouter => "ai.OpenRouter",
    }
}

/// HTTP verbs the providers use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiMethod {
    /// GET.
    Get,
    /// POST.
    Post,
}

/// One HTTP request, built but not sent.
#[derive(Clone, Debug, PartialEq)]
pub struct AiRequest {
    /// The verb.
    pub method: AiMethod,
    /// The full URL.
    pub url: String,
    /// Headers in order.
    pub headers: Vec<(String, String)>,
    /// The JSON body of a POST.
    pub body: Option<String>,
}

/// The picture as the provider receives it.
#[derive(Clone, Debug, PartialEq)]
pub struct AiImage {
    /// Base64 without a `data:` prefix.
    pub base64: String,
    /// `image/jpeg` for the OpenAI family, `image/png` for the others.
    pub mime: String,
}

/// Original: `URLHelpers.CombineURL`: exactly one slash between the parts.
pub fn combine_ai_url(base: &str, path: &str) -> String {
    format!("{}/{}", base.trim_end_matches('/'), path.trim_start_matches('/'))
}

/// Which picture encoding a provider is sent.
pub fn image_mime_for(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::OpenAi | AiProvider::OpenAiLegacy => "image/jpeg",
        AiProvider::Gemini | AiProvider::OpenRouter => "image/png",
    }
}

/// The OpenAI host: the custom URL when it has text, else the official one.
fn openai_base(options: &AiOptions) -> String {
    match options.openai_custom_url.as_deref().map(str::trim) {
        // A blank custom URL is no custom URL
        Some(url) if !url.is_empty() => url.to_owned(),
        Some(_) | None => "https://api.openai.com".to_owned(),
    }
}

/// The URL ends with the endpoint path already (a custom URL may include it), else it is appended.
fn with_path(url: &str, path: &str) -> String {
    // A URL that already ends with the path is used as is
    if url.ends_with(path) {
        url.to_owned()
    } else {
        combine_ai_url(url, path)
    }
}

/// gpt-5.x models spell "minimal" (or nothing) as "none"; older ones default to "minimal".
pub fn reasoning_effort_for(model: &str, effort: Option<&str>) -> String {
    // gpt-5.1 and later
    if model.to_lowercase().starts_with("gpt-5.") {
        // Unset and "minimal" both mean no reasoning on gpt-5.x
        return match effort {
            None => "none".to_owned(),
            Some(e) if e.eq_ignore_ascii_case("minimal") => "none".to_owned(),
            Some(e) => e.to_owned(),
        };
    }
    effort.unwrap_or("minimal").to_owned()
}

/// The JSON content-type header every POST carries.
fn json_header() -> (String, String) {
    ("Content-Type".to_owned(), "application/json".to_owned())
}

/// The request that analyzes a picture with the provider chosen in the options.
pub fn build_analyze_request(options: &AiOptions, api_key: &str, image: &AiImage, prompt: &str) -> AiRequest {
    // An empty prompt asks the default question
    let text = if prompt.is_empty() {
        "What is in this image?"
    } else {
        prompt
    };
    let data_uri = format!("data:{};base64,{}", image.mime, image.base64);
    let bearer = ("Authorization".to_owned(), format!("Bearer {api_key}"));
    // One request shape per provider
    match options.provider {
        AiProvider::OpenAi => {
            // An empty verbosity falls back to medium
            let verbosity = if options.openai_verbosity.is_empty() {
                "medium"
            } else {
                &options.openai_verbosity
            };
            let body = json!({
                "model": options.openai_model,
                "reasoning": {"effort": reasoning_effort_for(&options.openai_model, options.openai_reasoning_effort.as_deref())},
                "input": [{"role": "user", "content": [
                    {"type": "input_text", "text": text},
                    {"type": "input_image", "image_url": data_uri}]}],
                "text": {"verbosity": verbosity},
                "store": false,
            });
            AiRequest {
                method: AiMethod::Post,
                url: with_path(&openai_base(options), "/v1/responses"),
                headers: vec![json_header(), bearer],
                body: Some(body.to_string()),
            }
        }
        AiProvider::OpenAiLegacy => {
            let body = json!({
                "model": options.openai_model,
                "messages": [{"role": "user", "content": [
                    {"type": "text", "text": text},
                    {"type": "image_url", "image_url": {"url": data_uri}}]}],
            });
            AiRequest {
                method: AiMethod::Post,
                url: with_path(&openai_base(options), "/v1/chat/completions"),
                headers: vec![json_header(), bearer],
                body: Some(body.to_string()),
            }
        }
        AiProvider::Gemini => {
            let body = json!({"contents": [{"parts": [
                {"text": text},
                {"inline_data": {"mime_type": image.mime, "data": image.base64}}]}]});
            AiRequest {
                method: AiMethod::Post,
                url: format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={api_key}",
                    options.gemini_model
                ),
                headers: vec![json_header()],
                body: Some(body.to_string()),
            }
        }
        AiProvider::OpenRouter => {
            let body = json!({
                "model": options.openrouter_model,
                "messages": [{"role": "user", "content": [
                    {"type": "text", "text": text},
                    {"type": "image_url", "image_url": {"url": data_uri}}]}],
                "max_tokens": 1024,
            });
            AiRequest {
                method: AiMethod::Post,
                url: "https://openrouter.ai/api/v1/chat/completions".to_owned(),
                headers: vec![json_header(), bearer],
                body: Some(body.to_string()),
            }
        }
    }
}

/// The text of `value[path...]` where each step is an object key or an array index; `None` when any step is missing.
fn dig<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    let mut current = value;
    // Walk one step at a time; a missing step ends the walk
    for step in path {
        // A numeric step indexes an array, anything else is an object key
        current = match step.parse::<usize>() {
            // A numeric step indexes an array
            Ok(index) => current.as_array()?.get(index)?,
            // Anything else is an object key
            Err(_) => current.as_object()?.get(*step)?,
        };
    }
    Some(current)
}

/// The answer text of a provider response ("" when it has none).
pub fn parse_analyze_response(provider: AiProvider, body: &Value) -> String {
    // One response shape per provider
    match provider {
        AiProvider::OpenAi => {
            // The first output item whose first content part has non-empty text
            let items = body.get("output").and_then(Value::as_array);
            items
                .into_iter()
                .flatten()
                .filter_map(|item| dig(item, &["content", "0", "text"]).and_then(Value::as_str))
                .find(|text| !text.is_empty())
                .unwrap_or("")
                .to_owned()
        }
        AiProvider::Gemini => dig(body, &["candidates", "0", "content", "parts", "0", "text"])
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        AiProvider::OpenRouter | AiProvider::OpenAiLegacy => {
            dig(body, &["choices", "0", "message", "content"])
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        }
    }
}

/// A provider's key is the one of its family; empty or blank means none.
pub fn has_api_key(keys: &BTreeMap<String, String>, provider: AiProvider) -> bool {
    keys.get(api_key_name(provider))
        .is_some_and(|key| !key.trim().is_empty())
}

/// Percent-encodes everything but the unreserved characters (`encodeURIComponent` for a key).
pub(crate) fn encode_component(text: &str) -> String {
    let mut out = String::new();
    // Each byte is kept when unreserved, else written as %XX
    for byte in text.bytes() {
        // Unreserved characters stay, everything else is percent-encoded
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The request that lists models; it doubles as the connection test.
pub fn build_models_request(options: &AiOptions, api_key: &str) -> AiRequest {
    let key = api_key.trim();
    // One endpoint per provider
    match options.provider {
        AiProvider::OpenAi | AiProvider::OpenAiLegacy => AiRequest {
            method: AiMethod::Get,
            url: combine_ai_url(&openai_base(options), "v1/models"),
            headers: vec![("Authorization".to_owned(), format!("Bearer {key}"))],
            body: None,
        },
        AiProvider::Gemini => AiRequest {
            method: AiMethod::Get,
            url: format!(
                "https://generativelanguage.googleapis.com/v1beta/models?key={}",
                encode_component(key)
            ),
            headers: Vec::new(),
            body: None,
        },
        AiProvider::OpenRouter => AiRequest {
            method: AiMethod::Get,
            url: "https://openrouter.ai/api/v1/models".to_owned(),
            headers: vec![("Authorization".to_owned(), format!("Bearer {key}"))],
            body: None,
        },
    }
}

/// The `data[].id` values, blanks dropped, sorted ignoring case.
pub fn parse_model_ids(body: &Value) -> Vec<String> {
    let mut ids: Vec<String> = body
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item.get("id").and_then(Value::as_str))
        // A blank id is no model
        .filter(|id| !id.trim().is_empty())
        .map(str::to_owned)
        .collect();
    // A stable sort on the folded name keeps equal names in answer order
    ids.sort_by_key(|id| id.to_lowercase());
    ids
}

/// The message for a missing key.
pub fn missing_key_message(provider: AiProvider) -> &'static str {
    match provider {
        AiProvider::Gemini => "Enter a Gemini API key first.",
        AiProvider::OpenRouter => "Enter an OpenRouter API key first.",
        AiProvider::OpenAi | AiProvider::OpenAiLegacy => "Enter an OpenAI API key first.",
    }
}

/// An HTTP answer.
#[derive(Clone, Debug, PartialEq)]
pub struct HttpAnswer {
    /// The status code.
    pub status: u16,
    /// The body text.
    pub body: String,
}

/// Sends a request; `Err` is a transport failure.
pub trait AiHttp {
    /// Sends `request` with a timeout.
    fn send(&self, request: &AiRequest, timeout_ms: u64) -> Result<HttpAnswer, String>;
}

/// The secret store (`SecureStore`).
pub trait AiSecrets {
    /// A stored secret.
    fn get(&self, name: &str) -> Option<String>;
    /// Stores a secret.
    fn set(&self, name: &str, value: &str);
    /// Deletes a secret.
    fn delete(&self, name: &str);
}

/// Where the AI options are saved.
pub trait AiOptionsStore {
    /// The current options.
    fn get(&self) -> AiOptions;
    /// Replaces the options.
    fn set(&self, options: AiOptions);
}

/// The picture formats a provider is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    /// JPEG, quality 90.
    Jpeg,
    /// PNG.
    Png,
}

/// Converts any picture to the provider's format.
pub trait ImageConverter {
    /// The converted bytes, `None` when the picture cannot be read.
    fn convert(&self, bytes: &[u8], format: ImageFormat) -> Option<Vec<u8>>;
}

/// A millisecond clock.
pub trait Clock {
    /// Epoch milliseconds.
    fn now(&self) -> i64;
}

/// The options as the window sees them: whether a key is stored, never its text.
#[derive(Clone, Debug, PartialEq)]
pub struct AnalysisOptionsView {
    /// The options without plaintext keys.
    pub options: AiOptions,
    /// Which keys exist.
    pub keys: KeyPresence,
}

/// Which provider families have a stored key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyPresence {
    /// OpenAI (and legacy).
    pub openai: bool,
    /// Gemini.
    pub gemini: bool,
    /// OpenRouter.
    pub openrouter: bool,
}

/// New key values from the options window: `None` leaves the key, empty text deletes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyUpdates {
    /// OpenAI key.
    pub openai: Option<String>,
    /// Gemini key.
    pub gemini: Option<String>,
    /// OpenRouter key.
    pub openrouter: Option<String>,
}

/// The result of an analysis.
#[derive(Clone, Debug, PartialEq)]
pub enum AnalysisResult {
    /// The answer and how long it took.
    Done {
        /// The answer text.
        text: String,
        /// Milliseconds spent on the request.
        milliseconds: i64,
    },
    /// A key-free message.
    Failed {
        /// The message.
        message: String,
    },
}

/// The result of the connection test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectionResult {
    /// Whether the service answered successfully.
    pub ok: bool,
    /// The message to show.
    pub message: String,
}

/// The result of loading the model list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelsResult {
    /// The sorted model ids.
    Loaded(Vec<String>),
    /// A key-free message.
    Failed {
        /// The message.
        message: String,
    },
}

/// The message of an unreachable service.
const UNREACHABLE: &str = "The AI service could not be reached. Check your internet connection.";

/// A short, key-free summary of a failed response (the first 200 characters of the body).
fn failure(status: u16, raw: &str) -> String {
    let text = raw.trim();
    // An empty body adds nothing; a long one is cut at 200 characters
    let detail = if text.is_empty() {
        String::new()
    } else if text.chars().count() > 200 {
        format!(": {}...", text.chars().take(200).collect::<String>())
    } else {
        format!(": {text}")
    };
    format!("The AI service returned an error (HTTP {status}){detail}")
}

/// The options with the three plaintext key fields dropped (keys live in the secret store).
fn without_keys(mut options: AiOptions) -> AiOptions {
    options.openai_api_key = None;
    options.gemini_api_key = None;
    options.openrouter_api_key = None;
    options
}

/// Analyze image over injected IO.
pub struct ImageAnalysisService<'a> {
    /// Sends requests.
    http: &'a dyn AiHttp,
    /// The secret store.
    secrets: &'a dyn AiSecrets,
    /// The saved options.
    options: &'a dyn AiOptionsStore,
    /// Picture conversion.
    converter: &'a dyn ImageConverter,
    /// The clock.
    clock: &'a dyn Clock,
}

impl<'a> ImageAnalysisService<'a> {
    /// A service over the given IO.
    pub fn new(
        http: &'a dyn AiHttp,
        secrets: &'a dyn AiSecrets,
        options: &'a dyn AiOptionsStore,
        converter: &'a dyn ImageConverter,
        clock: &'a dyn Clock,
    ) -> Self {
        Self {
            http,
            secrets,
            options,
            converter,
            clock,
        }
    }

    /// The key to use: a typed one wins over the stored one (for the test before saving).
    fn key_of(&self, provider: AiProvider, updates: Option<&KeyUpdates>) -> String {
        let typed = updates.and_then(|u| match provider {
            AiProvider::OpenAi | AiProvider::OpenAiLegacy => u.openai.as_deref(),
            AiProvider::Gemini => u.gemini.as_deref(),
            AiProvider::OpenRouter => u.openrouter.as_deref(),
        });
        match typed {
            Some(t) if !t.is_empty() => t.to_owned(),
            Some(_) | None => self.secrets.get(api_key_name(provider)).unwrap_or_default(),
        }
    }

    /// Moves plaintext keys of the settings into the secret store and blanks them in the settings.
    fn migrate(&self) -> AiOptions {
        let current = self.options.get();
        let found = [
            ("OpenAI", current.openai_api_key.clone()),
            ("Gemini", current.gemini_api_key.clone()),
            ("OpenRouter", current.openrouter_api_key.clone()),
        ];
        // Only entries that hold a key are moved
        for (name, value) in &found {
            // Only non-blank keys move to the secret store
            if let Some(v) = value.as_deref().filter(|v| !v.trim().is_empty()) {
                self.secrets.set(&format!("ai.{name}"), v.trim());
            }
        }
        // Blank the settings copies; they would otherwise stay in the JSON
        if found
            .iter()
            .any(|(_, v)| v.as_deref().is_some_and(|v| !v.is_empty()))
        {
            let rest = without_keys(current);
            self.options.set(rest.clone());
            // The settings no longer hold a key: write the stripped copy back
            return rest;
        }
        current
    }

    /// The options (migrating plaintext keys first) and which keys exist.
    pub fn view(&self) -> AnalysisOptionsView {
        let options = self.migrate();
        AnalysisOptionsView {
            options,
            keys: KeyPresence {
                openai: self.secrets.get("ai.OpenAI").is_some(),
                gemini: self.secrets.get("ai.Gemini").is_some(),
                openrouter: self.secrets.get("ai.OpenRouter").is_some(),
            },
        }
    }

    /// Saves the options and the key updates; keys never go into the settings.
    pub fn save(&self, options: AiOptions, keys: &KeyUpdates) -> AnalysisOptionsView {
        let updates = [
            ("OpenAI", &keys.openai),
            ("Gemini", &keys.gemini),
            ("OpenRouter", &keys.openrouter),
        ];
        // Each key: untouched stays, empty deletes, text replaces
        for (name, value) in updates {
            // Untouched keys stay, blank ones are deleted, text replaces
            match value {
                None => {}
                Some(v) if v.trim().is_empty() => self.secrets.delete(&format!("ai.{name}")),
                Some(v) => self.secrets.set(&format!("ai.{name}"), v.trim()),
            }
        }
        self.options.set(without_keys(options));
        self.view()
    }

    /// The prompt is remembered in the options as the user types.
    pub fn set_prompt(&self, prompt: &str) {
        let mut options = self.options.get();
        options.input = prompt.to_owned();
        self.options.set(options);
    }

    /// Sends a request; `Err` is the unreachable message (the transport text may hold the key's URL).
    fn send(&self, request: &AiRequest) -> Result<HttpAnswer, &'static str> {
        self.http.send(request, 120_000).map_err(|_| UNREACHABLE)
    }

    /// Analyzes a picture with the saved options.
    pub fn analyze(&self, image: &[u8], prompt: &str) -> AnalysisResult {
        let options = self.options.get();
        let provider = options.provider;
        self.migrate();
        let key = self.key_of(provider, None);
        // No key, no request
        if key.trim().is_empty() {
            return AnalysisResult::Failed {
                message: "Configure an API key in Options before analyzing.".into(),
            };
        }
        // Pictures are sent as JPEG or PNG depending on the provider
        let format = if image_mime_for(provider) == "image/jpeg" {
            ImageFormat::Jpeg
        } else {
            ImageFormat::Png
        };
        // A picture that cannot be converted cannot be sent
        let Some(converted) = self.converter.convert(image, format) else {
            return AnalysisResult::Failed {
                message: "The image could not be read.".into(),
            };
        };
        let started = self.clock.now();
        let picture = AiImage {
            base64: to_base64(&converted),
            mime: image_mime_for(provider).to_owned(),
        };
        let request = build_analyze_request(&options, key.trim(), &picture, prompt);
        // A transport error is a failed result, a response goes on
        let answer = match self.send(&request) {
            Ok(a) => a,
            Err(message) => {
                // The fixed message carries no key
                return AnalysisResult::Failed {
                    message: message.into(),
                };
            }
        };
        // A non-2xx answer is an error with a short, key-free summary
        if !(200..300).contains(&answer.status) {
            return AnalysisResult::Failed {
                message: failure(answer.status, &answer.body),
            };
        }
        // Answers are JSON; anything else has no text
        let parsed = serde_json::from_str::<Value>(&answer.body).unwrap_or(Value::Null);
        AnalysisResult::Done {
            text: parse_analyze_response(provider, &parsed),
            milliseconds: (self.clock.now() - started).max(0),
        }
    }

    /// The connection test: the models request with the typed or stored key.
    pub fn test_connection(&self, options: &AiOptions, keys: &KeyUpdates) -> ConnectionResult {
        let provider = options.provider;
        let key = self.key_of(provider, Some(keys));
        // No key, nothing to test
        if key.trim().is_empty() {
            return ConnectionResult {
                ok: false,
                message: missing_key_message(provider).into(),
            };
        }
        // Transport errors fail the test, 2xx passes, other statuses report their code
        match self.send(&build_models_request(options, &key)) {
            Err(message) => ConnectionResult {
                ok: false,
                message: message.into(),
            },
            Ok(a) if (200..300).contains(&a.status) => ConnectionResult {
                ok: true,
                message: "Connection OK.".into(),
            },
            Ok(a) => ConnectionResult {
                ok: false,
                message: failure(a.status, &a.body),
            },
        }
    }

    /// Loads the model ids (OpenAI family only).
    pub fn load_models(&self, options: &AiOptions, keys: &KeyUpdates) -> ModelsResult {
        let provider = options.provider;
        // Only the OpenAI family lists models
        if !matches!(provider, AiProvider::OpenAi | AiProvider::OpenAiLegacy) {
            return ModelsResult::Loaded(Vec::new());
        }
        let key = self.key_of(provider, Some(keys));
        // No key, nothing to load
        if key.trim().is_empty() {
            return ModelsResult::Failed {
                message: missing_key_message(provider).into(),
            };
        }
        // A transport error is a failed result, a response goes on
        let answer = match self.send(&build_models_request(options, &key)) {
            Ok(a) => a,
            Err(message) => {
                // The fixed message carries no key
                return ModelsResult::Failed {
                    message: message.into(),
                };
            }
        };
        // A non-2xx answer is an error with a short, key-free summary
        if !(200..300).contains(&answer.status) {
            return ModelsResult::Failed {
                message: failure(answer.status, &answer.body),
            };
        }
        let parsed = serde_json::from_str::<Value>(&answer.body).unwrap_or(Value::Null);
        ModelsResult::Loaded(parse_model_ids(&parsed))
    }
}
