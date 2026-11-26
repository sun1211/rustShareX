//! The template syntax: `{name}` or `{name:param1|param2|…}`; parameters are parsed recursively and `\` escapes the
//! next character.
//!
//! Original: `ShareXSyntaxParser.cs`. Ported from: `$TS syntax-parser.ts`.

use crate::error::SxcuError;

/// How deep `{…{…}…}` may nest before the template is refused (hostile input must not overflow the stack).
const MAX_DEPTH: usize = 64;

/// Calls the function a `{name:…}` names; `None` parameters means no `:` followed the name.
pub type FunctionCaller<'a> = dyn FnMut(&str, Option<&[String]>) -> Result<Option<String>, SxcuError> + 'a;

/// The text with every `{…}` replaced by its function's result. Like the original, an unescaped `}` or `|` outside
/// a function ends the text early.
pub fn parse_syntax(text: &str, call: &mut FunctionCaller<'_>) -> Result<String, SxcuError> {
    // Nothing to parse
    if text.is_empty() {
        return Ok(String::new());
    }
    let chars: Vec<char> = text.chars().collect();
    // The top scope is plain text, not a function
    let (out, _) = parse_scope(&chars, false, 0, 0, call)?;
    Ok(out)
}

/// Parses from `start`; `is_function` is true inside `{…}`. Returns the text and the index where it stopped.
fn parse_scope(
    chars: &[char],
    is_function: bool,
    start: usize,
    depth: usize,
    call: &mut FunctionCaller<'_>,
) -> Result<(String, usize), SxcuError> {
    // A template nested this deep is hostile
    if depth > MAX_DEPTH {
        return Err(SxcuError::Syntax("Template is nested too deeply.".to_owned()));
    }
    let mut output = String::new();
    let mut escape = false;
    let mut i = start;
    // Walk the characters, handling escapes, nested functions and the delimiters
    while let Some(&c) = chars.get(i) {
        // Escaped characters are never syntax
        if !escape {
            // A nested function: its result joins the output
            if c == '{' {
                let (nested, end) =
                    parse_scope(chars, true, i.saturating_add(1), depth.saturating_add(1), call)?;
                output.push_str(&nested);
                i = end.saturating_add(1);
                continue;
            }
            // The end of this scope
            if c == '}' || c == '|' {
                break;
            }
            // The next character is literal
            if c == '\\' {
                escape = true;
                i = i.saturating_add(1);
                continue;
            }
            // Parameters follow the function name
            if is_function && c == ':' {
                let mut parameters: Vec<String> = Vec::new();
                let mut position = i;
                // One parameter per delimiter; each is parsed on its own
                loop {
                    let (parameter, end) = parse_scope(
                        chars,
                        false,
                        position.saturating_add(1),
                        depth.saturating_add(1),
                        call,
                    )?;
                    parameters.push(parameter);
                    position = end;
                    // Another parameter follows only after a delimiter
                    if chars.get(position) != Some(&'|') {
                        break;
                    }
                }
                let value = call(&output, Some(&parameters))?.unwrap_or_default();
                // The function is complete; hand back its value and position
                return Ok((value, position));
            }
        }
        escape = false;
        output.push(c);
        i = i.saturating_add(1);
    }
    // A function without parameters ends at its closing brace
    if is_function {
        let value = call(&output, None)?.unwrap_or_default();
        return Ok((value, i));
    }
    Ok((output, i))
}
