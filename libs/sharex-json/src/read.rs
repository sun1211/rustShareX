//! Tolerant reader matching Newtonsoft's defaults: line and block comments, trailing commas, single-quoted strings,
//! unquoted property names and a leading BOM. Property order is preserved (unknown keys must round-trip).
//!
//! Ported from: `$TS packages/core/src/formats/sharex-json/read.ts`.

use crate::error::{JsonError, Syntax};
use crate::limits::{MAX_DEPTH, MAX_FILE_BYTES, MAX_STRING_BYTES};
use crate::value::{Number, Object, Value};

/// UTF-8 byte order mark.
const BOM: &str = "\u{feff}";

/// Parses one JSON value; only whitespace and comments may follow it.
pub fn read_json(text: &str) -> Result<Value, JsonError> {
    // Size limit first: nothing is allocated for an oversized file
    if text.len() > MAX_FILE_BYTES {
        return Err(JsonError::TooLarge {
            len: text.len(),
            max: MAX_FILE_BYTES,
        });
    }
    // A leading BOM is skipped (Newtonsoft's StreamReader does the same)
    let start = if text.starts_with(BOM) { BOM.len() } else { 0 };
    let mut reader = Reader { text, pos: start };
    // One top-level value, then only whitespace/comments may follow
    let value = reader.read_value(0)?;
    reader.skip()?;
    // Anything left is trailing content
    if reader.pos < text.len() {
        return Err(reader.fail(Syntax::TrailingContent));
    }
    Ok(value)
}

/// Cursor over the input; `pos` is always on a UTF-8 character boundary.
struct Reader<'a> {
    text: &'a str,
    pos: usize,
}

impl Reader<'_> {
    /// An error at the current position.
    fn fail(&self, syntax: Syntax) -> JsonError {
        JsonError::Invalid {
            offset: self.pos,
            syntax,
        }
    }

    /// The unread input.
    fn rest(&self) -> &str {
        self.text.get(self.pos..).unwrap_or("")
    }

    /// The byte at `pos + ahead`.
    fn byte(&self, ahead: usize) -> Option<u8> {
        self.text.as_bytes().get(self.pos.saturating_add(ahead)).copied()
    }

    /// Moves forward by `count` bytes (callers only skip ASCII or whole characters).
    fn advance(&mut self, count: usize) {
        self.pos = self.pos.saturating_add(count);
    }

    /// Skips whitespace and both comment styles.
    fn skip(&mut self) -> Result<(), JsonError> {
        // Repeat until the next character is neither whitespace nor the start of a comment
        loop {
            // Whitespace, line comments and block comments are all skipped
            match (self.byte(0), self.byte(1)) {
                (Some(b' ' | b'\t' | b'\n' | b'\r'), _) => self.advance(1),
                (Some(b'/'), Some(b'/')) => {
                    // A line comment runs to the end of the line
                    let line = self.rest().find('\n').unwrap_or(self.rest().len());
                    self.advance(line);
                }
                (Some(b'/'), Some(b'*')) => {
                    // A block comment must be closed
                    let Some(end) = self.rest().get(2..).and_then(|r| r.find("*/")) else {
                        // No closing "*/" anywhere in the rest of the input
                        return Err(self.fail(Syntax::UnterminatedComment));
                    };
                    self.advance(end.saturating_add(4));
                }
                // Anything else is real content: stop skipping
                _ => return Ok(()),
            }
        }
    }

    /// Reads one value; `depth` is the number of enclosing containers.
    fn read_value(&mut self, depth: usize) -> Result<Value, JsonError> {
        self.skip()?;
        // Dispatch on the first character: object, array, string, number or literal
        match self.byte(0) {
            Some(b'{') => self.read_object(depth),
            Some(b'[') => self.read_array(depth),
            Some(quote @ (b'"' | b'\'')) => Ok(Value::String(self.read_string(quote)?)),
            _ => self.read_scalar(),
        }
    }

    /// Reads a number or one of the literals `true`, `false`, `null`.
    fn read_scalar(&mut self) -> Result<Value, JsonError> {
        // A number: the literal text is kept verbatim so `1.0` and `0.10` survive a rewrite
        if let Some(length) = number_length(self.rest().as_bytes()) {
            let literal = self.rest().get(..length).unwrap_or("");
            let number = Number::from_literal(literal);
            self.advance(length);
            // The literal is complete: no other reading applies
            return Ok(Value::Number(number));
        }
        // Literals
        for (word, value) in [
            ("true", Value::Bool(true)),
            ("false", Value::Bool(false)),
            ("null", Value::Null),
        ] {
            // The word must match at the current position
            if self.rest().starts_with(word) {
                self.advance(word.len());
                return Ok(value);
            }
        }
        // Nothing matched: end of input or a character that cannot start a value
        match self.rest().chars().next() {
            None => Err(self.fail(Syntax::EndOfInput)),
            Some(c) => Err(self.fail(Syntax::UnexpectedChar(c))),
        }
    }

    /// Reads a string; `quote` is the opening quote character (`"` or `'`).
    fn read_string(&mut self, quote: u8) -> Result<String, JsonError> {
        self.advance(1); // opening quote
        let mut out = String::new();
        // Copy characters until the closing quote
        loop {
            // Copy the plain run up to the next quote or backslash in one go (both are ASCII)
            let run = self
                .rest()
                .bytes()
                .position(|b| b == quote || b == b'\\')
                .unwrap_or(self.rest().len());
            out.push_str(self.rest().get(..run).unwrap_or(""));
            self.advance(run);
            // A string past the limit stops here instead of growing further
            if out.len() > MAX_STRING_BYTES {
                return Err(JsonError::StringTooLong {
                    len: out.len(),
                    max: MAX_STRING_BYTES,
                });
            }
            // What stopped the run: end of input, the closing quote or a backslash
            match self.byte(0) {
                // End of input inside a string
                None => return Err(self.fail(Syntax::UnterminatedString)),
                // Closing quote ends the string
                Some(b) if b == quote => {
                    self.advance(1);
                    // The finished string
                    return Ok(out);
                }
                // Escape sequence: JSON escapes plus \uXXXX; any other escaped character stands for itself
                _ => self.read_escape(&mut out)?,
            }
        }
    }

    /// Reads the escape sequence at the backslash and appends its character.
    fn read_escape(&mut self, out: &mut String) -> Result<(), JsonError> {
        self.advance(1); // the backslash
        // The character after the backslash decides the escape
        let Some(escaped) = self.rest().chars().next() else {
            // A backslash at the very end of the input
            return Err(self.fail(Syntax::UnterminatedEscape));
        };
        self.advance(escaped.len_utf8());
        // Single-character escapes
        match escaped {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            'u' => out.push(self.read_unicode_escape()?),
            // \" \\ \/ \' and any other escaped char
            other => out.push(other),
        }
        Ok(())
    }

    /// Reads the four hex digits after `\u` (and a following `\uXXXX` low surrogate when needed).
    fn read_unicode_escape(&mut self) -> Result<char, JsonError> {
        let first = self.read_hex4()?;
        // A high surrogate must pair with a following \uXXXX low surrogate
        if (0xD800..0xDC00).contains(&first) && self.rest().starts_with("\\u") {
            let save = self.pos;
            self.advance(2);
            let second = self.read_hex4()?;
            // A valid pair combines into one supplementary-plane character
            if (0xDC00..0xE000).contains(&second) {
                let high = first.saturating_sub(0xD800);
                let low = second.saturating_sub(0xDC00);
                let code = 0x1_0000u32
                    .saturating_add(high.saturating_mul(0x400))
                    .saturating_add(low);
                // Surrogate pair → one supplementary-plane scalar value
                return Ok(char::from_u32(code).unwrap_or('\u{fffd}'));
            }
            // Not a pair: the high surrogate stands alone and the second escape is read again
            self.pos = save;
        }
        // Lone surrogates cannot live in a Rust string: they read as U+FFFD
        Ok(char::from_u32(first).unwrap_or('\u{fffd}'))
    }

    /// Reads exactly four hex digits.
    fn read_hex4(&mut self) -> Result<u32, JsonError> {
        let digits = self.rest().get(..4);
        // \u needs exactly four hex digits
        let Some(value) = digits
            .filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|d| u32::from_str_radix(d, 16).ok())
        else {
            // Fewer than four digits or a non-hex character
            return Err(self.fail(Syntax::BadUnicodeEscape));
        };
        self.advance(4);
        Ok(value)
    }

    /// Reads an object; the cursor is on `{`.
    fn read_object(&mut self, depth: usize) -> Result<Value, JsonError> {
        let depth = enter(depth)?;
        self.advance(1); // {
        let mut object = Object::new();
        // Members until the closing brace
        loop {
            self.skip()?;
            // "}" ends the object (also after a trailing comma)
            if self.byte(0) == Some(b'}') {
                self.advance(1);
                return Ok(Value::Object(object));
            }
            let key = self.read_name()?;
            self.skip()?;
            // A colon must follow the name
            if self.byte(0) != Some(b':') {
                return Err(self.fail(Syntax::ExpectedColon));
            }
            self.advance(1);
            // Later duplicates win, as in Newtonsoft's default
            let value = self.read_value(depth)?;
            object.insert(key, value);
            // A comma or the closing brace must follow; the brace itself is handled at the top of the loop
            self.read_separator(b'}')?;
        }
    }

    /// Reads a property name: quoted (double or single) or a bare identifier.
    fn read_name(&mut self) -> Result<String, JsonError> {
        // Quoted name
        if let Some(quote @ (b'"' | b'\'')) = self.byte(0) {
            return self.read_string(quote);
        }
        // A bare identifier: letter, "_" or "$", then word characters
        let length = self
            .rest()
            .bytes()
            .enumerate()
            .take_while(|(index, b)| {
                b.is_ascii_alphabetic() || *b == b'_' || *b == b'$' || (*index > 0 && b.is_ascii_digit())
            })
            .count();
        // No identifier characters at all
        if length == 0 {
            return Err(self.fail(Syntax::ExpectedName));
        }
        let name = self.rest().get(..length).unwrap_or("").to_owned();
        self.advance(length);
        Ok(name)
    }

    /// After a member or item: consumes one comma (a trailing one is fine) or requires `close` to be next.
    fn read_separator(&mut self, close: u8) -> Result<(), JsonError> {
        self.skip()?;
        // Only a comma or the closing bracket may follow
        match self.byte(0) {
            // A comma separates (and may trail before the closing bracket)
            Some(b',') => {
                self.advance(1);
                Ok(())
            }
            // The closing bracket is consumed by the caller's loop
            Some(b) if b == close => Ok(()),
            // Original: Newtonsoft rejects a missing comma between members
            _ => Err(self.fail(Syntax::ExpectedCommaOrClose)),
        }
    }

    /// Reads an array; the cursor is on `[`.
    fn read_array(&mut self, depth: usize) -> Result<Value, JsonError> {
        let depth = enter(depth)?;
        self.advance(1); // [
        let mut items = Vec::new();
        // Elements until the closing bracket
        loop {
            self.skip()?;
            // "]" ends the array (also after a trailing comma)
            if self.byte(0) == Some(b']') {
                self.advance(1);
                return Ok(Value::Array(items));
            }
            items.push(self.read_value(depth)?);
            // A comma or the closing bracket must follow; the bracket itself is handled at the top of the loop
            self.read_separator(b']')?;
        }
    }
}

/// Counts one more container level, refusing nesting past [`MAX_DEPTH`].
fn enter(depth: usize) -> Result<usize, JsonError> {
    let next = depth.saturating_add(1);
    // Deeper nesting is refused before it can exhaust the stack
    if next > MAX_DEPTH {
        return Err(JsonError::TooDeep { max: MAX_DEPTH });
    }
    Ok(next)
}

/// Length of the JSON number at the start of `bytes`: `-?digits(.digits)?([eE][+-]?digits)?`.
fn number_length(bytes: &[u8]) -> Option<usize> {
    let mut index = usize::from(bytes.first() == Some(&b'-'));
    // The integer part needs at least one digit
    let int_digits = digits_at(bytes, index);
    // The integer part must not be empty
    if int_digits == 0 {
        // No digits (a lone "-" or a letter): not a number
        return None;
    }
    index = index.saturating_add(int_digits);
    // Optional fraction: a dot followed by at least one digit (a bare "1." stops before the dot)
    if bytes.get(index) == Some(&b'.') {
        let fraction = digits_at(bytes, index.saturating_add(1));
        // Only a dot with digits after it belongs to the number
        if fraction > 0 {
            index = index.saturating_add(1).saturating_add(fraction);
        }
    }
    // Optional exponent: e/E, optional sign, at least one digit
    if matches!(bytes.get(index), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(index.saturating_add(1)), Some(b'+' | b'-')));
        let start = index.saturating_add(1).saturating_add(sign);
        let exponent = digits_at(bytes, start);
        // An "e" without digits is not part of the number
        if exponent > 0 {
            index = start.saturating_add(exponent);
        }
    }
    Some(index)
}

/// Number of ASCII digits starting at `from`.
fn digits_at(bytes: &[u8], from: usize) -> usize {
    bytes
        .get(from..)
        .map_or(0, |tail| tail.iter().take_while(|b| b.is_ascii_digit()).count())
}
