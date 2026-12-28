//! The five destinations that run a custom uploader item (`.sxcu`): image, text and file uploaders, URL shortener and URL
//! sharing service. The body type of the item decides how the request is built; the matrix is flow 09 §3.
//!
//! Original: `CustomImageUploader`, `CustomTextUploader`, `CustomFileUploader`, `CustomURLShortener`, `CustomURLSharingService`.
//! Ported from: `$TS features/custom-uploader/uploaders.ts`.
//!
//! Settings keys: `CustomUploadersList` (a JSON array of the items), the five `Custom…Selected` indexes, and the optional
//! `CustomUploaderIndex` that a workflow sets to use its own item (clamped into the list).

use serde_json::Value;
use sx_http_codec::HttpMethod;
use sx_http_codec::content_types::get_mime_type;
use sx_sxcu::{
    Body, InputValues, Item, Prompts as ItemPrompts, ResponseInfo as ItemResponse, SxcuError, content_type,
    decode_sxcu, file_form_name, request_arguments, request_data, request_headers, request_url,
    try_parse_response,
};

use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::cloud::dropbox::expand_folder_pattern;
use sx_uploaders::destinations::common::{Env, non_empty, number, setting, try_parse_json};
use sx_uploaders::destinations::ports::Prompts as HostPrompts;
use sx_uploaders::destinations::{Action, Entry, Uploaded};
use sx_uploaders::request::{Cancelled, FileOptions, RequestOptions, Requester};
use sx_uploaders::types::{ConfigSource, UploadResult};

/// Why a request stopped before the answer.
enum Stop {
    /// The user cancelled.
    Cancelled,
    /// The item or the template is wrong; the text is what the user sees.
    Problem(String),
}

impl From<Cancelled> for Stop {
    fn from(_: Cancelled) -> Self {
        Stop::Cancelled
    }
}

impl From<SxcuError> for Stop {
    fn from(error: SxcuError) -> Self {
        Stop::Problem(error.to_string())
    }
}

/// The windows of the host as the item's `{select}`, `{inputbox}` and `{outputbox}` functions.
struct Windows<'a>(Option<&'a dyn HostPrompts>);

impl ItemPrompts for Windows<'_> {
    fn select(&mut self, values: &[String]) -> Option<String> {
        // A host without windows cancels the function
        self.0.and_then(|prompts| prompts.select(values))
    }

    fn input_box(&mut self, title: &str, text: &str) -> Option<String> {
        // A host without windows cancels the function
        self.0.and_then(|prompts| prompts.input_box(title, text))
    }

    fn output_box(&mut self, title: &str, text: &str) {
        // A host without windows shows nothing
        if let Some(prompts) = self.0 {
            prompts.output_box(title, text);
        }
    }
}

/// Runs `f` with the template environment of this operation: the name pattern, randomness and the windows.
fn with_templates<R>(env: &Env<'_>, f: impl FnOnce(&mut sx_sxcu::Env<'_>) -> R) -> R {
    // The folder date codes stand in for the name pattern engine of the layer above
    let pattern = |text: &str| expand_folder_pattern(text, i64::try_from(env.now_ms).unwrap_or(i64::MAX));
    // Four random bytes as a number: the unit float spread over the 32-bit range
    let mut random = || (((env.random)() * 4_294_967_296.0) as u64).min(u64::from(u32::MAX)) as u32;
    let mut windows = Windows(env.ports.prompts);
    f(&mut sx_sxcu::Env {
        name_pattern: Some(&pattern),
        random: &mut random,
        prompts: &mut windows,
    })
}

/// The selected item of the destination: a workflow's own index (clamped), else the selected one.
fn pick(config: &dyn ConfigSource, selected_key: &str) -> Option<Item> {
    // The list of the items is a JSON array
    let Some(Value::Array(list)) = try_parse_json(setting(config, "CustomUploadersList")) else {
        return None;
    };
    let last = i64::try_from(list.len()).unwrap_or(i64::MAX) - 1;
    // A workflow override picks its own index; otherwise the selected one counts
    let index = match non_empty(config, "CustomUploaderIndex") {
        Some(text) => text.trim().parse::<i64>().unwrap_or(0).max(0).min(last),
        None => number(config, selected_key, -1),
    };
    // An index outside the list selects nothing
    let position = usize::try_from(index).ok()?;
    decode_sxcu(&list.get(position)?.to_string()).ok()
}

/// Original: `CheckConfig`: the selected index lies inside the list.
fn index_is_valid(config: &dyn ConfigSource, selected_key: &str) -> bool {
    // Only an array has positions
    let Some(Value::Array(list)) = try_parse_json(setting(config, "CustomUploadersList")) else {
        return false;
    };
    let index = number(config, selected_key, -1);
    usize::try_from(index).is_ok_and(|position| position < list.len())
}

/// The verb of the item.
fn method_of(name: &str) -> HttpMethod {
    // One arm per verb; an unknown name keeps the default
    match name.to_ascii_uppercase().as_str() {
        "GET" => HttpMethod::Get,
        "PUT" => HttpMethod::Put,
        "PATCH" => HttpMethod::Patch,
        "DELETE" => HttpMethod::Delete,
        "HEAD" => HttpMethod::Head,
        "OPTIONS" => HttpMethod::Options,
        _ => HttpMethod::Post,
    }
}

/// Name and value pairs as the borrowed pairs the requester wants.
fn borrowed(pairs: &[(String, String)]) -> Vec<(&str, &str)> {
    pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect()
}

/// What the text-like destinations may send besides the arguments.
struct Allow<'a> {
    /// Text uploads: the text as a file part (name and content) when the item has a file form name.
    multipart_file: Option<(&'a str, &'a [u8])>,
    /// Text uploads: the text as the binary body.
    binary: Option<&'a [u8]>,
}

/// A request without a file: the body types text, shorteners and sharers share (the common branches of the original).
fn send_textual(
    env: &Env<'_>,
    item: &Item,
    input: &InputValues<'_>,
    allow: &Allow<'_>,
) -> Result<Option<String>, Stop> {
    let requester = env.requester;
    let url = with_templates(env, |e| request_url(item, input, e))?;
    let headers = with_templates(env, |e| request_headers(item, input, e))?.unwrap_or_default();
    let method = method_of(&item.request_method);
    // One branch per body type (the matrix of flow 09 §3)
    match item.body {
        Body::None => Ok(requester.send_text(
            method,
            &url,
            &RequestOptions {
                headers,
                ..RequestOptions::default()
            },
        )?),
        Body::MultipartFormData => {
            let args = with_templates(env, |e| request_arguments(item, input, e))?;
            // A text upload with a file form name sends the text as a file part; without it only the arguments go
            if let (Some((name, bytes)), false) = (allow.multipart_file, item.file_form_name.is_empty()) {
                let options = FileOptions {
                    args,
                    headers,
                    method: Some(method),
                    ..FileOptions::default()
                };
                let sent = requester.send_file(&url, bytes, name, file_form_name(item)?, &options)?;
                // The response of the file part is the answer of the text upload
                return Ok(sent.response);
            }
            Ok(requester.send_multipart(&url, &borrowed(&args), &borrowed(&headers), method)?)
        }
        Body::FormUrlEncoded => {
            let args = with_templates(env, |e| request_arguments(item, input, e))?;
            Ok(requester.send_url_encoded(method, &url, &borrowed(&args), &borrowed(&headers))?)
        }
        Body::Json | Body::Xml => {
            let data = with_templates(env, |e| request_data(item, input, e));
            let options = RequestOptions {
                body: data.into_bytes().into(),
                content_type: content_type(item).unwrap_or_default().to_owned(),
                headers,
                ..RequestOptions::default()
            };
            Ok(requester.send_text(method, &url, &options)?)
        }
        Body::Binary => {
            // Only text uploads can send a binary body
            let Some(bytes) = allow.binary else {
                return Err(Stop::Problem(format!(
                    "Unsupported request format: {}",
                    item.body.name()
                )));
            };
            let options = RequestOptions {
                body: bytes.to_vec().into(),
                content_type: get_mime_type(input.file_name).to_owned(),
                headers,
                ..RequestOptions::default()
            };
            Ok(requester.send_text(method, &url, &options)?)
        }
    }
}

/// Image and file destinations: multipart with the file part, or the file as the binary body.
fn send_file_item(
    env: &Env<'_>,
    item: &Item,
    input: &InputValues<'_>,
    data: &[u8],
) -> Result<UploadResult, Stop> {
    // The requester collects the transport errors of this operation
    let requester = env.requester;
    // Multipart sends the file as a form part; binary sends it as the body; nothing else carries a file
    match item.body {
        Body::MultipartFormData => {
            let url = with_templates(env, |e| request_url(item, input, e))?;
            let form_name = file_form_name(item)?;
            let args = with_templates(env, |e| request_arguments(item, input, e))?;
            let headers = with_templates(env, |e| request_headers(item, input, e))?.unwrap_or_default();
            let options = FileOptions {
                args,
                headers,
                method: Some(method_of(&item.request_method)),
                ..FileOptions::default()
            };
            Ok(requester.send_file(&url, data, input.file_name, form_name, &options)?)
        }
        Body::Binary => {
            let url = with_templates(env, |e| request_url(item, input, e))?;
            let headers = with_templates(env, |e| request_headers(item, input, e))?.unwrap_or_default();
            let options = RequestOptions {
                body: data.to_vec().into(),
                content_type: get_mime_type(input.file_name).to_owned(),
                headers,
                ..RequestOptions::default()
            };
            let mut result = UploadResult::new();
            result.response = requester.send_text(method_of(&item.request_method), &url, &options)?;
            result.is_success = result.response.as_deref().is_some_and(|text| !text.is_empty());
            Ok(result)
        }
        Body::None | Body::FormUrlEncoded | Body::Json | Body::Xml => Err(Stop::Problem(format!(
            "Unsupported request format: {}",
            item.body.name()
        ))),
    }
}

/// Maps the last response onto the result (the original's `TryParseResponse`) and collects the errors.
fn finish(
    env: &Env<'_>,
    item: &Item,
    input: &InputValues<'_>,
    mut result: UploadResult,
    shortened: bool,
) -> UploadResult {
    let requester: &Requester<'_> = env.requester;
    // Without a response there is nothing to map
    if let Some(info) = requester.last() {
        let response = ItemResponse {
            is_success: info.is_success,
            response_text: info.response_text.clone(),
            response_url: info.response_url.clone(),
            headers: info.headers.clone(),
        };
        result.response_info = Some(info);
        let parsed = with_templates(env, |e| try_parse_response(item, &response, input, e, shortened));
        // A mapped URL replaces what the request gave
        if parsed.url.is_some() {
            result.url = parsed.url;
        }
        // A shortener keeps its result here
        if parsed.shortened_url.is_some() {
            result.shortened_url = parsed.shortened_url;
        }
        // Empty templates map to no address
        if !parsed.thumbnail_url.is_empty() {
            result.thumbnail_url = Some(parsed.thumbnail_url);
        }
        // Empty templates map to no address
        if !parsed.deletion_url.is_empty() {
            result.deletion_url = Some(parsed.deletion_url);
        }
        // Only an output box that shows the answer lifts the expectation; the default stays
        if !parsed.is_url_expected {
            result.is_url_expected = false;
        }
        // The parsed problems go before the transport's own errors, the first one first
        for text in parsed.errors.iter().rev() {
            requester.add_error_first(text);
        }
    }
    result.errors = requester.errors();
    result
}

/// A result that carries only the reason the request was not sent.
fn refused(env: &Env<'_>, text: &str) -> UploadResult {
    env.requester.add_error(text);
    let mut result = UploadResult::new();
    result.errors = env.requester.errors();
    result
}

/// Runs the build of a request and turns a user's stop into `Err`, a problem into an error text.
fn settle(env: &Env<'_>, built: Result<UploadResult, Stop>) -> Uploaded {
    // The outcome of the request
    match built {
        Ok(result) => Ok(result),
        Err(Stop::Cancelled) => Err(Cancelled),
        Err(Stop::Problem(text)) => Ok(refused(env, &text)),
    }
}

/// The text shown when the destination has no item.
const NO_ITEM: &str = "No custom uploader is selected.";

/// Image and file uploads.
fn upload_file(env: &Env<'_>, selected_key: &str, file_name: &str, data: &[u8]) -> Uploaded {
    // Without an item there is nothing to run
    let Some(item) = pick(env.config, selected_key) else {
        return Ok(refused(env, NO_ITEM));
    };
    let input = InputValues { file_name, input: "" };
    let built =
        send_file_item(env, &item, &input, data).map(|result| finish(env, &item, &input, result, false));
    settle(env, built)
}

/// Original: `CustomImageUploader.Upload`.
pub fn upload_image(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    upload_file(env, "CustomImageUploaderSelected", file_name, data)
}

/// Original: `CustomFileUploader.Upload`.
pub fn upload_file_host(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    upload_file(env, "CustomFileUploaderSelected", file_name, data)
}

/// Original: `CustomTextUploader.Upload`: the text is `{input}`; the body type decides how it travels.
pub fn upload_text(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    // Without an item there is nothing to run
    let Some(item) = pick(env.config, "CustomTextUploaderSelected") else {
        return Ok(refused(env, NO_ITEM));
    };
    let text = String::from_utf8_lossy(data).into_owned();
    let input = InputValues {
        file_name,
        input: &text,
    };
    let allow = Allow {
        multipart_file: Some((file_name, data)),
        binary: Some(data),
    };
    let built = send_textual(env, &item, &input, &allow).map(|response| {
        let mut result = UploadResult::new();
        result.is_success = response.as_deref().is_some_and(|body| !body.is_empty());
        result.response = response;
        finish(env, &item, &input, result, false)
    });
    settle(env, built)
}

/// Original: `CustomURLShortener.ShortenURL`.
pub fn shorten(env: &Env<'_>, url: &str) -> Uploaded {
    // Without an item there is nothing to run
    let Some(item) = pick(env.config, "CustomURLShortenerSelected") else {
        return Ok(refused(env, NO_ITEM));
    };
    let input = InputValues {
        file_name: "",
        input: url,
    };
    let allow = Allow {
        multipart_file: None,
        binary: None,
    };
    let built = send_textual(env, &item, &input, &allow).map(|response| {
        let mut result = UploadResult::new();
        result.url = Some(url.to_owned());
        result.response = response;
        finish(env, &item, &input, result, true)
    });
    settle(env, built)
}

/// Original: `CustomURLSharingService.ShareURL`: the response is not expected to carry an address.
pub fn share(env: &Env<'_>, url: &str) -> Uploaded {
    // Without an item there is nothing to run
    let Some(item) = pick(env.config, "CustomURLSharingServiceSelected") else {
        return Ok(refused(env, NO_ITEM));
    };
    let input = InputValues {
        file_name: "",
        input: url,
    };
    let allow = Allow {
        multipart_file: None,
        binary: None,
    };
    let built = send_textual(env, &item, &input, &allow).map(|response| {
        let mut result = UploadResult::new();
        result.url = Some(url.to_owned());
        result.is_url_expected = false;
        result.response = response;
        finish(env, &item, &input, result, false)
    });
    settle(env, built)
}

/// Original: `CheckConfig` of the image destination.
fn check_image(config: &dyn ConfigSource, _keys: &ApiKeys) -> bool {
    index_is_valid(config, "CustomImageUploaderSelected")
}

/// Original: `CheckConfig` of the text destination.
fn check_text(config: &dyn ConfigSource, _keys: &ApiKeys) -> bool {
    index_is_valid(config, "CustomTextUploaderSelected")
}

/// Original: `CheckConfig` of the file destination.
fn check_file(config: &dyn ConfigSource, _keys: &ApiKeys) -> bool {
    index_is_valid(config, "CustomFileUploaderSelected")
}

/// Original: `CheckConfig` of the shortener.
fn check_shortener(config: &dyn ConfigSource, _keys: &ApiKeys) -> bool {
    index_is_valid(config, "CustomURLShortenerSelected")
}

/// Original: `CheckConfig` of the sharing service.
fn check_sharing(config: &dyn ConfigSource, _keys: &ApiKeys) -> bool {
    index_is_valid(config, "CustomURLSharingServiceSelected")
}

/// The registry rows of the five custom destinations.
pub const ENTRIES: &[Entry] = &[
    Entry {
        id: "image:CustomImageUploader",
        check: check_image,
        action: Action::File(upload_image),
    },
    Entry {
        id: "text:CustomTextUploader",
        check: check_text,
        action: Action::File(upload_text),
    },
    Entry {
        id: "file:CustomFileUploader",
        check: check_file,
        action: Action::File(upload_file_host),
    },
    Entry {
        id: "shortener:CustomURLShortener",
        check: check_shortener,
        action: Action::Url(shorten),
    },
    Entry {
        id: "sharing:CustomURLSharingService",
        check: check_sharing,
        action: Action::Url(share),
    },
];
