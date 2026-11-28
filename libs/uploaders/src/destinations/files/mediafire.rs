//! MediaFire: a signed session, a simple upload and a poll until the file is processed.
//!
//! Original: `FileUploaders/MediaFire.cs`. Ported from: `$TS destinations/account-hosts.ts` (MediaFire).

use serde_json::Value;
use sx_http_codec::HttpMethod;
use sx_http_codec::hash::{DigestAlgorithm, digest_hex};
use sx_http_codec::url_encoding::url_encode;

use crate::destinations::cloud::dropbox::expand_folder_pattern;
use crate::destinations::common::{combine_url, flag, non_empty, now_i64, setting, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, FileOptions, create_query_string};
use crate::types::{ConfigSource, UploadResult};

const API: &str = "https://www.mediafire.com/api/";

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    non_empty(config, "MediaFireUsername").is_some() && non_empty(config, "MediaFirePassword").is_some()
}

/// Why an upload stopped: MediaFire's own failure text, or the user's stop.
enum Stop {
    /// A failure to report on the result.
    Failure(String),
    /// The user stopped the upload.
    Cancelled,
}

impl From<Cancelled> for Stop {
    fn from(_: Cancelled) -> Self {
        Stop::Cancelled
    }
}

/// The request signature state of one upload.
struct Signing {
    /// The time the session token came with.
    time: String,
    /// The secret key, rotated when the service says so.
    key: i64,
}

impl Signing {
    /// Original: `GetSignature`: MD5 over the key (mod 256), the time and the unescaped request.
    fn sign(&self, suffix: &str, args: &[(&str, &str)]) -> String {
        let query = args
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&");
        let text = format!("{}{}/api/{suffix}?{query}", self.key % 256, self.time);
        digest_hex(DigestAlgorithm::Md5, text.as_bytes())
    }

    /// Original: `EnsureSuccess`: a failed call is an error; "new_key" advances the signature key.
    fn ensure_success(&mut self, response: &Value) -> Result<(), Stop> {
        // Anything but "Success" is a failure with the service's message
        if response.get("result").and_then(Value::as_str) != Some("Success") {
            let message = response
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Unknown error");
            // The API said no: its own message becomes the upload error
            return Err(Stop::Failure(format!("Could not upload the file: {message}")));
        }
        // The key rotates when the service says so (a Lehmer step)
        if response.get("new_key").and_then(Value::as_str) == Some("yes") {
            self.key = (self.key * 16807) % 2_147_483_647;
        }
        Ok(())
    }
}

/// Original: `DeserializeResponse`: the payload sits under `response`.
fn response_of(text: Option<&str>) -> Value {
    text.and_then(try_parse_json)
        .and_then(|a| a.get("response").cloned())
        .unwrap_or(Value::Null)
}

/// A text member of a JSON object.
fn text_of<'a>(value: &'a Value, name: &str) -> Option<&'a str> {
    value.get(name).and_then(Value::as_str)
}

/// The upload steps; a failure ends them with its text.
fn run(env: &Env<'_>, file_name: &str, data: &[u8]) -> Result<UploadResult, Stop> {
    let config = env.config;
    let digest = |algorithm: DigestAlgorithm, text: &str| digest_hex(algorithm, text.as_bytes());
    let (user, password) = (
        setting(config, "MediaFireUsername"),
        setting(config, "MediaFirePassword"),
    );
    let (app_id, api_key) = (&env.keys.media_fire_app_id, &env.keys.media_fire_api_key);
    // 1. A session token: the first signature is SHA-1 over user, password, app id and API key
    let first = digest(
        DigestAlgorithm::Sha1,
        &format!("{user}{password}{app_id}{api_key}"),
    );
    let reply = env.requester.send_multipart(
        &format!("{API}user/get_session_token.php"),
        &[
            ("email", user),
            ("password", password),
            ("application_id", app_id),
            ("token_version", "2"),
            ("response_format", "json"),
            ("signature", &first),
        ],
        &[],
        HttpMethod::Post,
    )?;
    let session = response_of(reply.as_deref());
    let mut signing = Signing {
        time: String::new(),
        key: 0,
    };
    signing.ensure_success(&session)?;
    // The reply must carry the token, the signing time and the secret key
    let (Some(token), Some(time), Some(secret)) = (
        text_of(&session, "session_token"),
        text_of(&session, "time"),
        session.get("secret_key").and_then(Value::as_i64),
    ) else {
        // A session answer without token, time or secret key cannot sign any request
        return Err(Stop::Failure("Invalid response".to_owned()));
    };
    signing.time = time.to_owned();
    signing.key = secret;
    // 2. The simple upload, signed over its own query
    let path = expand_folder_pattern(setting(config, "MediaFirePath"), now_i64(env));
    let mut args: Vec<(&str, &str)> = vec![
        ("session_token", token),
        ("path", &path),
        ("response_format", "json"),
    ];
    let signature = signing.sign("upload/simple.php", &args);
    args.push(("signature", &signature));
    let uploaded = env.requester.send_file(
        &format!("{API}upload/simple.php?{}", create_query_string(&args, false)),
        data,
        file_name,
        "Filedata",
        &FileOptions::default(),
    )?;
    // A failed request already reported why
    if !uploaded.is_success {
        return Err(Stop::Failure(env.requester.errors().to_text()));
    }
    let simple = response_of(uploaded.response.as_deref());
    signing.ensure_success(&simple)?;
    let doupload = simple.get("doupload");
    // The upload must have been accepted and carry its key
    let (Some(0), Some(upload_key)) = (
        doupload.and_then(|d| d.get("result")).and_then(Value::as_i64),
        doupload.and_then(|d| text_of(d, "key")),
    ) else {
        // The upload answer needs both a result code and the upload key to continue
        return Err(Stop::Failure("Invalid response".to_owned()));
    };
    // 3. Poll until the file is processed (status 99), once a second
    loop {
        let mut poll_args: Vec<(&str, &str)> = vec![
            ("session_token", token),
            ("key", upload_key),
            ("filename", file_name),
            ("response_format", "json"),
        ];
        let signature = signing.sign("upload/poll_upload.php", &poll_args);
        poll_args.push(("signature", &signature));
        let reply = env.requester.send_multipart(
            &format!("{API}upload/poll_upload.php"),
            &poll_args,
            &[],
            HttpMethod::Post,
        )?;
        let poll = response_of(reply.as_deref());
        signing.ensure_success(&poll)?;
        let status = poll.get("doupload").cloned().unwrap_or(Value::Null);
        // The poll must say how it went
        let (Some(result_code), Some(state)) = (
            status.get("result").and_then(Value::as_i64),
            status.get("status").and_then(Value::as_i64),
        ) else {
            // A status answer without result and status cannot be polled further
            return Err(Stop::Failure("Invalid response".to_owned()));
        };
        // A rejected file carries the service's description
        if result_code != 0 || status.get("fileerror").is_some() {
            let description = text_of(&status, "description").unwrap_or("Unknown error");
            return Err(Stop::Failure(format!("Could not upload the file: {description}")));
        }
        // Status 99 means done: the file's quick key makes the address
        if state == 99 {
            // A finished file must have its quick key
            let Some(quick_key) = text_of(&status, "quickkey") else {
                return Err(Stop::Failure("Invalid response".to_owned()));
            };
            let view = combine_url("http://www.mediafire.com/view", quick_key);
            let mut result = UploadResult::new();
            result.is_success = true;
            // The long link ends with the file name, the short one is the bare view page
            result.url = Some(if flag(config, "MediaFireUseLongLink") {
                combine_url(
                    &view,
                    &url_encode(text_of(&status, "filename").unwrap_or(""), false),
                )
            } else {
                view
            });
            result.errors = env.requester.errors();
            // Finished: the successful result with the link
            return Ok(result);
        }
        (env.sleep)(1000);
    }
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    // Only MediaFire's own failures are reported; a stop keeps going up
    match run(env, file_name, data) {
        Ok(result) => Ok(result),
        Err(Stop::Cancelled) => Err(Cancelled),
        Err(Stop::Failure(message)) => {
            env.requester.add_error(&message);
            let mut result = UploadResult::new();
            result.errors = env.requester.errors();
            Ok(result)
        }
    }
}
