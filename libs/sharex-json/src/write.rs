//! Newtonsoft `Formatting.Indented` writer: 2-space indent, `"key": value`, empty containers as `{}` / `[]`.
//!
//! Ported from: `$TS packages/core/src/formats/sharex-json/write.ts`.

use crate::error::JsonError;
use crate::limits::MAX_DEPTH;
use crate::value::{Object, Value};

/// Line ending of the written text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Eol {
    /// `\n` (the default).
    #[default]
    Lf,
    /// `\r\n`: what Newtonsoft writes on Windows (`Environment.NewLine`).
    CrLf,
}

impl Eol {
    /// The line-ending characters.
    fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
        }
    }
}

/// Options of [`write_json`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WriteOptions {
    /// The line ending.
    pub eol: Eol,
}

/// Writes a value in Newtonsoft's indented format.
pub fn write_json(value: &Value, options: WriteOptions) -> Result<String, JsonError> {
    let mut out = String::new();
    write_value(value, 0, options.eol.as_str(), &mut out)?;
    Ok(out)
}

/// Appends `depth` levels of two-space indentation.
fn indent(out: &mut String, depth: usize) {
    out.extend(std::iter::repeat_n("  ", depth));
}

/// Appends one value at the given container depth.
fn write_value(value: &Value, depth: usize, eol: &str, out: &mut String) -> Result<(), JsonError> {
    // Containers deeper than the reader accepts are refused instead of recursing without bound
    if depth > MAX_DEPTH {
        return Err(JsonError::TooDeep { max: MAX_DEPTH });
    }
    let inner = depth.saturating_add(1);
    // Scalars write their text; containers recurse
    match value {
        // Scalars first: null, booleans, numbers (literal text) and strings
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }), // keyword literal
        Value::Number(number) => out.push_str(number.text()),
        Value::String(text) => write_string(text, out),
        // An empty array stays on one line
        Value::Array(items) if items.is_empty() => out.push_str("[]"),
        Value::Array(items) => {
            out.push('[');
            // One item per line, comma at the end of every line but the last
            for (index, item) in items.iter().enumerate() {
                // Every item after the first is preceded by a comma
                if index > 0 {
                    out.push(',');
                }
                out.push_str(eol);
                indent(out, inner);
                write_value(item, inner, eol, out)?;
            }
            out.push_str(eol);
            indent(out, depth);
            out.push(']');
        }
        Value::Object(object) => write_object(object, depth, eol, out)?,
    }
    Ok(())
}

/// Appends an object: `{}` when empty, else one `"key": value` member per line.
fn write_object(object: &Object, depth: usize, eol: &str, out: &mut String) -> Result<(), JsonError> {
    // An empty object stays on one line
    if object.is_empty() {
        out.push_str("{}");
        return Ok(());
    }
    let inner = depth.saturating_add(1);
    out.push('{');
    // One member per line, comma at the end of every line but the last
    for (index, (key, child)) in object.iter().enumerate() {
        // Every member after the first is preceded by a comma
        if index > 0 {
            out.push(',');
        }
        out.push_str(eol);
        indent(out, inner);
        write_string(key, out);
        out.push_str(": ");
        write_value(child, inner, eol, out)?;
    }
    out.push_str(eol);
    indent(out, depth);
    out.push('}');
    Ok(())
}

/// Appends a quoted string.
///
/// Newtonsoft escapes quotes, backslash and control characters (U+0000–U+001F); everything else (including `<>&'`
/// and non-ASCII) is written as is.
fn write_string(text: &str, out: &mut String) {
    out.push('"');
    // Escape character by character
    for c in text.chars() {
        // Quote, backslash and control characters have escapes; everything else is literal
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            // Other control characters become \u00xx with lowercase hex
            c if c < ' ' => {
                out.push_str("\\u00");
                // `c` is below 0x20 so the high nibble is 0 or 1 and the low nibble a single hex digit
                let code = u32::from(c);
                out.push(char::from_digit(code >> 4, 16).unwrap_or('0'));
                out.push(char::from_digit(code & 0xf, 16).unwrap_or('0'));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}
