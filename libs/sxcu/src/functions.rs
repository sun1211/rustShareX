//! The 14 template functions and the parser that calls them.
//!
//! Original: `CustomUploader/Functions/*.cs`, `ShareXCustomUploaderSyntaxParser.cs`. Ported from:
//! `$TS functions.ts`.

use regex::Regex;
use serde_json::Value;
use sx_http_codec::base64::to_base64;
use sx_http_codec::url_encoding::url_encode;

use crate::error::SxcuError;
use crate::jsonpath::select_token;
use crate::syntax::parse_syntax;
use crate::xpath::select_first;

/// Only this many characters of an input are searched by `{regex:…}` (a hostile response must not run for long).
const MAX_REGEX_INPUT: usize = 1_000_000;

/// How many backtracking steps a pattern may take before it is stopped (the original's budget is time, not steps).
const REGEX_BACKTRACK_LIMIT: usize = 1_000_000;

/// Every name a template may use, aliases included (for the syntax help).
pub const FUNCTION_NAMES: [&str; 14] = [
    "response",
    "responseurl",
    "header",
    "json",
    "xml",
    "regex",
    "filename",
    "input",
    "random",
    "select",
    "inputbox",
    "prompt",
    "outputbox",
    "base64",
];

/// The user interactions a template can trigger.
pub trait Prompts {
    /// `{select:a|b}`: the chosen value, `None` when cancelled.
    fn select(&mut self, values: &[String]) -> Option<String>;
    /// `{inputbox:title|text}`: the typed text, `None` when cancelled.
    fn input_box(&mut self, title: &str, text: &str) -> Option<String>;
    /// `{outputbox:title|text}`: shows text.
    fn output_box(&mut self, title: &str, text: &str);
}

/// Prompts that answer nothing (headless runs and tests that need no interaction).
pub struct NoPrompts;

impl Prompts for NoPrompts {
    fn select(&mut self, _values: &[String]) -> Option<String> {
        None
    }
    fn input_box(&mut self, _title: &str, _text: &str) -> Option<String> {
        None
    }
    fn output_box(&mut self, _title: &str, _text: &str) {}
}

/// The answer of the server as the functions see it.
#[derive(Clone, Debug, Default)]
pub struct ResponseInfo {
    /// Whether the status code is a success.
    pub is_success: bool,
    /// The body as text.
    pub response_text: String,
    /// The final URL after redirects.
    pub response_url: String,
    /// Header name and value pairs; names are matched case-insensitively.
    pub headers: Vec<(String, String)>,
}

/// What a template is parsed against.
pub struct ParserOptions<'a> {
    /// `{filename}`.
    pub file_name: &'a str,
    /// `{input}`.
    pub input: &'a str,
    /// `{response}`, `{json:…}`, `{header:…}`…
    pub response: Option<&'a ResponseInfo>,
    /// Only the file name and the input are URL encoded.
    pub url_encode: bool,
    /// The name pattern expander (`%y`, `%ra{10}`…) run before the syntax; `None` skips it.
    pub name_pattern: Option<&'a dyn Fn(&str) -> String>,
    /// Four random bytes as a number, for `{random:…}`.
    pub random: &'a mut dyn FnMut() -> u32,
    /// The user interactions.
    pub prompts: &'a mut dyn Prompts,
}

/// The name pattern pass keeps `\\` and `\%` out of the expander's reach.
fn expand_name_pattern(text: &str, expand: &dyn Fn(&str) -> String) -> String {
    let backslash = "\u{1}ESCAPED_BACKSLASH\u{1}";
    let percent = "\u{1}ESCAPED_PERCENT\u{1}";
    // 1. Placeholders protect the escapes, 2. the expander runs, 3. the escapes come back
    let protected = text.replace("\\\\", backslash).replace("\\%", percent);
    expand(&protected)
        .replace(percent, "\\%")
        .replace(backslash, "\\\\")
}

/// The template with name patterns (when set) and then the syntax applied.
pub fn parse_template(text: &str, options: &mut ParserOptions<'_>) -> Result<String, SxcuError> {
    // The name pattern runs first on templates that allow it
    let source = match options.name_pattern {
        Some(expand) if !text.is_empty() => expand_name_pattern(text, expand),
        Some(_) | None => text.to_owned(),
    };
    parse_syntax(&source, &mut |name, parameters| {
        call_function(name, parameters, options)
    })
}

/// The smallest parameter count a function needs.
fn min_parameters(name: &str) -> usize {
    match name {
        "random" => 2,
        "header" | "json" | "xml" | "regex" | "select" | "outputbox" | "base64" => 1,
        _ => 0,
    }
}

/// Calls one function by its case-insensitive name or alias.
fn call_function(
    name: &str,
    parameters: Option<&[String]>,
    options: &mut ParserOptions<'_>,
) -> Result<Option<String>, SxcuError> {
    // An empty name is a template error
    if name.is_empty() {
        return Err(SxcuError::Syntax("Function name cannot be empty.".to_owned()));
    }
    let lower = name.to_lowercase();
    // The function must exist
    if !FUNCTION_NAMES.contains(&lower.as_str()) {
        return Err(SxcuError::Syntax(format!("Invalid function name: {name}")));
    }
    // `prompt` is an alias of `inputbox`
    let canonical = if lower == "prompt" {
        "inputbox"
    } else {
        lower.as_str()
    };
    let params = parameters.unwrap_or(&[]);
    // Too few parameters is a template error
    let needed = min_parameters(canonical);
    // The smallest parameter count is checked before any function runs
    if needed > 0 && params.len() < needed {
        // Name the function and how many parameters it needs
        return Err(SxcuError::Syntax(format!(
            "{canonical} function needs at least {needed} parameter(s)."
        )));
    }
    let first = params.first().map_or("", String::as_str);
    let second = params.get(1).map_or("", String::as_str);
    let response_text = options.response.map_or("", |r| r.response_text.as_str());
    // One arm per function, each a single call
    match canonical {
        "response" => Ok(options.response.map(|r| r.response_text.clone())),
        "responseurl" => Ok(options.response.map(|r| r.response_url.clone())),
        // The header lookup is case-insensitive
        "header" => Ok(options.response.and_then(|r| {
            r.headers
                .iter()
                .find(|(header, _)| header.eq_ignore_ascii_case(first))
                .map(|(_, value)| value.clone())
        })),
        "json" => {
            // {json:input|path} or {json:path} over the response
            let (input, path) = if params.len() > 1 {
                (first, second)
            } else {
                (response_text, first)
            };
            json_function(input, path)
        }
        "xml" => {
            // {xml:input|expression} or {xml:expression} over the response
            let (input, expression) = if params.len() > 1 {
                (first, second)
            } else {
                (response_text, first)
            };
            // Nothing to select from or with
            if input.is_empty() || expression.is_empty() {
                return Ok(None);
            }
            Ok(select_first(input, expression))
        }
        "regex" => regex_function(params, response_text),
        // Only these two are URL encoded when the template is a URL
        "filename" => {
            // Encoded in URL mode, as written otherwise
            let text = if options.url_encode {
                url_encode(options.file_name, false)
            } else {
                options.file_name.to_owned()
            };
            Ok(Some(text))
        }
        "input" => {
            // Encoded in URL mode, as written otherwise
            let text = if options.url_encode {
                url_encode(options.input, false)
            } else {
                options.input.to_owned()
            };
            Ok(Some(text))
        }
        "random" => {
            // Four random bytes pick one of the parameters
            let pick = usize::try_from((options.random)()).unwrap_or(0) % params.len().max(1);
            Ok(params.get(pick).cloned())
        }
        "select" => {
            // Only non-empty values are offered
            let values: Vec<String> = params.iter().filter(|v| !v.is_empty()).cloned().collect();
            // Nothing to offer means nothing to ask
            if values.is_empty() {
                // No prompt is shown
                return Ok(None);
            }
            Ok(options.prompts.select(&values))
        }
        "inputbox" => {
            let title = params.first().map_or("Input", String::as_str);
            Ok(options.prompts.input_box(title, second))
        }
        "outputbox" => {
            // {outputbox:title|text} or {outputbox:text}
            let (title, text) = if params.len() > 1 {
                (first, second)
            } else {
                ("", first)
            };
            // Empty text shows nothing
            if !text.is_empty() {
                // An empty title falls back to the default one
                let shown_title = if title.is_empty() { "Output" } else { title };
                options.prompts.output_box(shown_title, text);
            }
            Ok(None)
        }
        "base64" => {
            // Empty text has nothing to encode
            let encoded = if first.is_empty() {
                None
            } else {
                Some(to_base64(first.as_bytes()))
            };
            Ok(encoded)
        }
        // The names were checked above
        _ => Err(SxcuError::Syntax(format!("Invalid function name: {name}"))),
    }
}

/// `{json:input|path}`.
fn json_function(input: &str, path: &str) -> Result<Option<String>, SxcuError> {
    // Nothing to select from or with
    if input.is_empty() || path.is_empty() {
        return Ok(None);
    }
    // Newtonsoft needs the `$.` root; the original adds it when missing
    let full = if path.starts_with("$.") {
        path.to_owned()
    } else {
        format!("$.{path}")
    };
    // A body that is not JSON is the "invalid JSON response" case
    let json: Value = serde_json::from_str(input).map_err(|e| SxcuError::JsonResponse(e.to_string()))?;
    let found = select_token(&json, &full)?;
    // SelectToken: nothing → null, several → an error
    match found.as_slice() {
        [] => Ok(None),
        [one] => token_to_string(one),
        [_, _, ..] => Err(SxcuError::Syntax("Path returned multiple tokens.".to_owned())),
    }
}

/// `(string)token`: strings as they are, numbers and booleans in .NET's form, null as nothing.
fn token_to_string(value: &Value) -> Result<Option<String>, SxcuError> {
    // Each JSON kind has its own text form
    match value {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text.clone())),
        Value::Bool(flag) => {
            // .NET writes booleans capitalised
            let text = if *flag { "True" } else { "False" };
            Ok(Some(text.to_owned()))
        }
        Value::Number(number) => {
            // A whole double prints without a fraction, as .NET does
            let text = match number.as_f64() {
                Some(f) if number.is_f64() && f.fract() == 0.0 && f.abs() < 1e15 => format!("{f:.0}"),
                Some(_) | None => number.to_string(),
            };
            Ok(Some(text))
        }
        // Objects and arrays cannot be cast
        Value::Array(_) | Value::Object(_) => Err(SxcuError::Syntax(
            "Cannot cast a JSON object or array to a string.".to_owned(),
        )),
    }
}

/// The pattern .NET accepts, rewritten for the engine: apostrophe named groups become `(?<name>`.
fn translate_pattern(pattern: &str) -> String {
    // Matches .NET named groups written with apostrophes
    match Regex::new(r"\(\?'([A-Za-z_]\w*)'") {
        Ok(named) => named.replace_all(pattern, "(?<$1>").into_owned(),
        Err(_) => pattern.to_owned(),
    }
}

/// A group that repeats something unbounded and is itself repeated, e.g. `(a+)+`, is refused before it runs.
fn is_nested_repetition(pattern: &str) -> bool {
    // A group holding `+` or `*` that is itself followed by `+`, `*` or `{n,}`
    Regex::new(r"\((?:[^()\\]|\\.)*[+*](?:[^()\\]|\\.)*\)(?:[+*]|\{\d+,\})")
        .is_ok_and(|shape| shape.is_match(pattern))
}

/// `{regex:input|pattern|group}`, `{regex:pattern|group}` or `{regex:pattern}`.
fn regex_function(params: &[String], response_text: &str) -> Result<Option<String>, SxcuError> {
    let at = |i: usize| params.get(i).map_or("", String::as_str);
    // Three parameters: input, pattern and group; otherwise the response is the input
    let (input, pattern, group) = if params.len() > 2 {
        (at(0), at(1), at(2))
    } else {
        (response_text, at(0), at(1))
    };
    // Nothing to match or with
    if input.is_empty() || pattern.is_empty() {
        return Ok(None);
    }
    // Only the first MAX_REGEX_INPUT characters are searched
    let bounded: String = input.chars().take(MAX_REGEX_INPUT).collect();
    // The classic catastrophic shape is refused outright
    if is_nested_repetition(pattern) {
        return Err(SxcuError::Syntax(
            "Regular expression is too expensive to run (nested repetition).".to_owned(),
        ));
    }
    let regex = fancy_regex::RegexBuilder::new(&translate_pattern(pattern))
        .backtrack_limit(REGEX_BACKTRACK_LIMIT)
        .build()
        .map_err(|e| SxcuError::Syntax(e.to_string()))?;
    // A runaway pattern is an error in the file, not an empty value
    let captures = regex
        .captures(&bounded)
        .map_err(|_| SxcuError::Syntax("Regular expression took too long and was stopped.".to_owned()))?;
    // No match
    let Some(captures) = captures else {
        return Ok(None);
    };
    // No group asked: the whole match
    if group.is_empty() {
        return Ok(captures.get(0).map(|m| m.as_str().to_owned()));
    }
    // A number picks a group by index, a name by name; a missing group is empty
    let found = if group.chars().all(|c| c.is_ascii_digit()) {
        group.parse::<usize>().ok().and_then(|index| captures.get(index))
    } else {
        captures.name(group)
    };
    Ok(Some(found.map_or_else(String::new, |m| m.as_str().to_owned())))
}
