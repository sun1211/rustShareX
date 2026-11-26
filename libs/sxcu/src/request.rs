//! The request an item builds for one input.
//!
//! Original: `CustomUploaderItem.GetRequestURL`, `GetArguments`, `GetHeaders`, `GetData`… Ported from: `$TS item.ts`.

use sx_http_codec::forms::append_query;

use crate::compat::replace_ignore_case;
use crate::error::SxcuError;
use crate::functions::{ParserOptions, Prompts, parse_template};
use crate::item::{Body, Item};

/// The file name and text the request is built for.
#[derive(Clone, Copy, Debug, Default)]
pub struct InputValues<'a> {
    /// `{filename}`.
    pub file_name: &'a str,
    /// `{input}`.
    pub input: &'a str,
}

/// What templates may need besides the input: the name pattern expander, randomness and prompts.
pub struct Env<'a> {
    /// The name pattern expander (never allowed to read files); `None` skips name patterns.
    pub name_pattern: Option<&'a dyn Fn(&str) -> String>,
    /// Four random bytes as a number.
    pub random: &'a mut dyn FnMut() -> u32,
    /// The user interactions.
    pub prompts: &'a mut dyn Prompts,
}

/// Parser options over `env` for one template.
fn options_for<'e>(
    env: &'e mut Env<'_>,
    input: &InputValues<'e>,
    url_encode: bool,
    use_name_pattern: bool,
) -> ParserOptions<'e> {
    // The name pattern applies only when the caller asks for it
    let name_pattern = if use_name_pattern { env.name_pattern } else { None };
    ParserOptions {
        file_name: input.file_name,
        input: input.input,
        response: None,
        url_encode,
        name_pattern,
        random: &mut *env.random,
        prompts: &mut *env.prompts,
    }
}

/// A `https://` scheme unless the URL has one of the known schemes or starts with `//`.
fn fix_url_prefix(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    // Known schemes and protocol-relative URLs stay as they are
    let has_scheme = ["http://", "https://", "ftp://", "ftps://", "file://", "//"]
        .iter()
        .any(|p| lower.starts_with(p));
    // Keep the URL or add the default scheme
    if has_scheme {
        url.to_owned()
    } else {
        format!("https://{url}")
    }
}

/// Name pattern and syntax over each value of a dictionary.
fn parse_dictionary(
    pairs: &[(String, String)],
    input: &InputValues<'_>,
    env: &mut Env<'_>,
) -> Result<Vec<(String, String)>, SxcuError> {
    let mut out = Vec::with_capacity(pairs.len());
    // Each value is parsed with the name pattern first
    for (key, value) in pairs {
        let mut options = options_for(env, input, false, true);
        out.push((key.clone(), parse_template(value, &mut options)?));
    }
    Ok(out)
}

/// The request URL: the template with the file name and input URL encoded, a scheme added, then the parameters.
pub fn request_url(item: &Item, input: &InputValues<'_>, env: &mut Env<'_>) -> Result<String, SxcuError> {
    // The original refuses to send without an address
    if item.request_url.is_empty() {
        return Err(SxcuError::Syntax("Request URL must be configured.".to_owned()));
    }
    let parsed = {
        let mut options = options_for(env, input, true, false);
        parse_template(&item.request_url, &mut options)?
    };
    let url = fix_url_prefix(&parsed);
    let parameters = parse_dictionary(&item.parameters, input, env)?;
    let borrowed: Vec<(&str, &str)> = parameters.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    Ok(append_query(&url, &borrowed))
}

/// The form arguments, parsed.
pub fn request_arguments(
    item: &Item,
    input: &InputValues<'_>,
    env: &mut Env<'_>,
) -> Result<Vec<(String, String)>, SxcuError> {
    parse_dictionary(&item.arguments, input, env)
}

/// The headers, parsed; `None` when the item has none.
pub fn request_headers(
    item: &Item,
    input: &InputValues<'_>,
    env: &mut Env<'_>,
) -> Result<Option<Vec<(String, String)>>, SxcuError> {
    // No headers is not an empty list
    if item.headers.is_empty() {
        return Ok(None);
    }
    parse_dictionary(&item.headers, input, env).map(Some)
}

/// The content type of the body kind.
pub fn content_type(item: &Item) -> Option<&'static str> {
    match item.body {
        Body::MultipartFormData => Some("multipart/form-data"),
        Body::FormUrlEncoded => Some("application/x-www-form-urlencoded"),
        Body::Json => Some("application/json"),
        Body::Xml => Some("application/xml"),
        Body::Binary => Some("application/octet-stream"),
        Body::None => None,
    }
}

/// The multipart name of the file part; a file upload needs one.
pub fn file_form_name(item: &Item) -> Result<&str, SxcuError> {
    // Without a name the server cannot find the file part
    if item.file_form_name.is_empty() {
        return Err(SxcuError::Syntax("File form name must be configured.".to_owned()));
    }
    Ok(&item.file_form_name)
}

/// The text as it sits inside a JSON string.
fn json_encode(text: &str) -> String {
    let quoted = serde_json::to_string(text).unwrap_or_default();
    quoted
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or_default()
        .to_owned()
}

/// `SecurityElement.Escape`.
fn xml_encode(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// The JSON or XML body: the name pattern first, then only `{input}` and `{filename}`, escaped for the body kind.
pub fn request_data(item: &Item, input: &InputValues<'_>, env: &Env<'_>) -> String {
    let encode = |text: &str| -> String {
        // Empty text has nothing to escape; other text is escaped for its body
        match item.body {
            _ if text.is_empty() => String::new(),
            Body::Json => json_encode(text),
            Body::Xml => xml_encode(text),
            Body::None | Body::MultipartFormData | Body::FormUrlEncoded | Body::Binary => text.to_owned(),
        }
    };
    let expanded = env
        .name_pattern
        .map_or_else(|| item.data.clone(), |expand| expand(&item.data));
    // Case-insensitive literal replacement of the two placeholders
    let with_input = replace_ignore_case(&expanded, "{input}", &encode(input.input));
    replace_ignore_case(&with_input, "{filename}", &encode(input.file_name))
}
