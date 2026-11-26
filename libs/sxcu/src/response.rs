//! The response of a custom uploader mapped to result URLs and errors.
//!
//! Original: `CustomUploaderItem.ParseResponse` / `TryParseResponse`. Ported from: `$TS response.ts`.

use crate::error::SxcuError;
use crate::functions::{ParserOptions, ResponseInfo, parse_template};
use crate::item::{Item, host_name_of_url};
use crate::request::{Env, InputValues};

/// What a response maps to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedResponse {
    /// The URL (not set for a shortener).
    pub url: Option<String>,
    /// The shortened URL (shorteners only).
    pub shortened_url: Option<String>,
    /// The thumbnail URL.
    pub thumbnail_url: String,
    /// The deletion URL.
    pub deletion_url: String,
    /// False when the URL template shows an output box and yields nothing on purpose.
    pub is_url_expected: bool,
    /// Error texts, the most relevant first.
    pub errors: Vec<String>,
}

/// On success the URL templates fill the result (the whole body when `URL` is empty); on failure the parsed
/// `ErrorMessage` becomes the first error.
pub fn parse_response(
    item: &Item,
    response: &ResponseInfo,
    input: &InputValues<'_>,
    env: &mut Env<'_>,
    is_shortened_url: bool,
) -> Result<ParsedResponse, SxcuError> {
    let mut parsed = ParsedResponse {
        url: None,
        shortened_url: None,
        thumbnail_url: String::new(),
        deletion_url: String::new(),
        is_url_expected: true,
        errors: Vec::new(),
    };
    // Only the file name and the input of the request are known, and only they are URL encoded
    let mut parse = |text: &str| -> Result<String, SxcuError> {
        let mut options = ParserOptions {
            file_name: input.file_name,
            input: "",
            response: Some(response),
            url_encode: true,
            name_pattern: None,
            random: &mut *env.random,
            prompts: &mut *env.prompts,
        };
        parse_template(text, &mut options)
    };
    // A failed request maps the error message
    if !response.is_success {
        let message = parse(&item.error_message)?;
        // Nothing to say is not an error
        if !message.is_empty() {
            parsed.errors.insert(0, message);
        }
        // A failed request has no URLs to map
        return Ok(parsed);
    }
    // An empty URL template means the body is the URL
    let url = if item.url.is_empty() {
        response.response_text.clone()
    } else {
        let value = parse(&item.url)?;
        // A template that shows an output box yields no URL on purpose
        if value.is_empty() && item.url.contains("{output:") {
            parsed.is_url_expected = false;
        }
        value
    };
    // A shortener keeps the result as the shortened URL
    if is_shortened_url {
        parsed.shortened_url = Some(url);
    } else {
        parsed.url = Some(url);
    }
    parsed.thumbnail_url = parse(&item.thumbnail_url)?;
    parsed.deletion_url = parse(&item.deletion_url)?;
    Ok(parsed)
}

/// Like [`parse_response`], but a template or response problem becomes an error text instead of an `Err`.
pub fn try_parse_response(
    item: &Item,
    response: &ResponseInfo,
    input: &InputValues<'_>,
    env: &mut Env<'_>,
    is_shortened_url: bool,
) -> ParsedResponse {
    // A failure is turned into an error text
    match parse_response(item, response, input, env, is_shortened_url) {
        Ok(parsed) => parsed,
        Err(error) => {
            let host = host_name_of_url(&item.request_url);
            // JSON that does not parse is told apart from every other problem
            let text = match &error {
                SxcuError::JsonResponse(detail) => {
                    format!("Invalid JSON response from {host}\n\nJsonResponseError: {detail}")
                }
                SxcuError::Syntax(detail) | SxcuError::Unsupported(detail) => {
                    format!("Unable to parse response from {host}\n\nSyntaxError: {detail}")
                }
            };
            ParsedResponse {
                url: None,
                shortened_url: None,
                thumbnail_url: String::new(),
                deletion_url: String::new(),
                is_url_expected: true,
                errors: vec![text],
            }
        }
    }
}
