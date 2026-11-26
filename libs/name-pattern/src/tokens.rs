//! Token alphabets and string helpers of the name parser, with JavaScript semantics where `$TS` relied on them.
//!
//! Original: `HelpersLib/Helpers/Helpers.cs`, `NumberExtensions.ToBase`, `StringExtensions.ForEachBetween`.
//! Ported from: `$TS formats/name-pattern/tokens.ts`.

/// Decimal digits.
pub const NUMBERS: &str = "0123456789";
/// Digits, capitals, then lower-case letters (the original's `Alphanumeric`).
pub const ALPHANUMERIC: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
/// Digits, lower-case letters, then capitals.
pub const ALPHANUMERIC_INVERSE: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
/// Digits and upper-case hex letters.
pub const HEXADECIMAL: &str = "0123456789ABCDEF";
/// Base56: Base58 without "1" and "o"; also drops "0", "O", "I", "l": non-ambiguous characters only.
pub const BASE56: &str = "23456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz";

/// Upper bound for any count or padding taken from a pattern (`%ra{n}`, `%i{pad}`).
///
/// Why: the original has no limit, but an unchecked `%ra{999999999}` would exhaust memory; names this long are
/// refused by every file system anyway (convention §7: checked arithmetic on sizes).
pub const MAX_TOKEN_COUNT: usize = 10_000;

/// One `front…back` span found by [`for_each_between`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Between {
    /// The whole span including both markers.
    pub whole: String,
    /// The text between the markers.
    pub inner: String,
}

/// JavaScript `String.prototype.trim` whitespace (differs from Rust's `char::is_whitespace`: BOM yes, U+0085 no).
fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{000B}' | '\u{000C}' | '\r' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

/// `String.prototype.trim` of JavaScript.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

/// `Number.parseInt(text, 10)` clamped to `i64`; `None` for NaN (no leading digits).
pub fn js_parse_int(text: &str) -> Option<i64> {
    // Leading whitespace is skipped
    let rest = text.trim_start_matches(is_js_whitespace);
    // Optional sign
    let (negative, digits) = match rest.strip_prefix('-') {
        Some(tail) => (true, tail),
        None => (false, rest.strip_prefix('+').unwrap_or(rest)),
    };
    // Only the leading run of ASCII digits counts ("5abc" is 5)
    let run: String = digits.chars().take_while(char::is_ascii_digit).collect();
    // No digits at all is NaN
    if run.is_empty() {
        return None;
    }
    // A run too long for i64 saturates (JS would give a float far beyond any usable count)
    let magnitude = run.parse::<i64>().unwrap_or(i64::MAX);
    // The sign applies to the digit run
    Some(if negative { -magnitude } else { magnitude })
}

/// Length in UTF-16 code units, which is what JavaScript's `String.length` counts.
pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// `text.length > max ? text.slice(0, max) : text` by UTF-16 units; a surrogate pair is dropped whole, never split.
pub fn truncate(text: &str, max_length: usize) -> String {
    let mut units = 0usize;
    let mut out = String::new();
    // Keep whole characters while they fit in `max_length` UTF-16 units
    for c in text.chars() {
        units += c.len_utf16();
        // The next character would cross the limit
        if units > max_length {
            break;
        }
        out.push(c);
    }
    out
}

/// Zero-pads on the left to `digits` characters (`String.padStart(digits, "0")`); the pad is capped by [`MAX_TOKEN_COUNT`].
pub fn add_zeroes(value: &str, digits: usize) -> String {
    let width = digits.min(MAX_TOKEN_COUNT);
    format!("{value:0>width$}")
}

/// Original: `Helpers.HourTo12`: 0 gives "12", above 12 gives zero-padded 1..=11, otherwise zero-padded as is.
pub fn hour_to_12(hour: i32) -> String {
    // Midnight is 12 AM
    if hour == 0 {
        return "12".to_owned();
    }
    // Afternoon hours wrap, morning hours stay
    add_zeroes(&(if hour > 12 { hour - 12 } else { hour }).to_string(), 2)
}

/// Original: `int.ToBase(radix, digits)`; the value 0 gives an empty string, as in the original.
///
/// Returns `None` when the radix is below 2 or larger than the alphabet.
pub fn to_base(value: i64, radix: i64, digits: &str) -> Option<String> {
    // The radix needs enough digits and at least two
    let r = radix.unsigned_abs();
    let alphabet: Vec<char> = digits.chars().collect();
    // Radix below 2 or beyond the alphabet is invalid
    if r < 2 || usize::try_from(r).ok()? > alphabet.len() {
        // Invalid radix: no digits to produce
        return None;
    }
    // Repeated division: each remainder is the next digit, least significant first
    let mut quotient = value.unsigned_abs();
    let mut reversed = Vec::new();
    // Peel off one digit per round
    while quotient > 0 {
        let index = usize::try_from(quotient % r).ok()?;
        reversed.push(alphabet.get(index).copied()?);
        quotient /= r;
    }
    Some(reversed.into_iter().rev().collect())
}

/// Original: `StringExtensions.ForEachBetween`: every `front…back` span with its inner text, scanning left to right.
pub fn for_each_between(text: &str, front: &str, back: &str) -> Vec<Between> {
    let mut found = Vec::new();
    let mut from = 0usize;
    // Scan left to right for opening markers
    while from < text.len() {
        // Next opening marker; none left means done
        let Some(open) = text.get(from..).and_then(|t| t.find(front)).map(|i| i + from) else {
            break;
        };
        // Its closing marker; an unclosed opener ends the scan
        let search_from = open + front.len();
        // No closing marker: the scan ends
        let Some(close) = text
            .get(search_from..)
            .and_then(|t| t.find(back))
            .map(|i| i + search_from)
        else {
            break;
        };
        // Whole span and the text between the markers
        let end = close + back.len();
        let whole = text.get(open..end).unwrap_or_default();
        let inner = text.get(search_from..close).unwrap_or_default();
        found.push(Between {
            whole: whole.to_owned(),
            inner: inner.to_owned(),
        });
        // Continue right after the opening marker, as the original does (nested openers are found too)
        from = open + front.len();
    }
    found
}

/// Replaces every occurrence of `search`, calling `replace` each time so random tokens differ per occurrence.
///
/// Scanning continues after the inserted text, so a replacement that contains `search` cannot loop forever.
pub fn replace_all_with<E>(
    text: &str,
    search: &str,
    mut replace: impl FnMut() -> Result<String, E>,
) -> Result<String, E> {
    // An empty search would match everywhere
    if search.is_empty() {
        return Ok(text.to_owned());
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    // Replace one occurrence at a time so each replacement can differ
    while let Some(at) = rest.find(search) {
        out.push_str(rest.get(..at).unwrap_or_default());
        out.push_str(&replace()?);
        rest = rest.get(at + search.len()..).unwrap_or_default();
    }
    out.push_str(rest);
    Ok(out)
}

/// `String.Replace(all, literal)` without regex special-casing; an empty search leaves the text alone.
pub fn replace_literal(text: &str, search: &str, replacement: &str) -> String {
    // The empty search is a no-op in the original
    if search.is_empty() {
        return text.to_owned();
    }
    text.replace(search, replacement)
}

/// "light blue" becomes "Light Blue" (random adjective/animal words): `/\w\S*/g` with first upper, rest lower.
pub fn to_title_case(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_word = false;
    // Walk the text once, tracking whether the current word already got its capital
    for c in text.chars() {
        // Inside a word everything up to the next whitespace is lower-cased
        if in_word && !is_js_whitespace(c) {
            out.extend(c.to_lowercase());
        // A word starts at a \w character (ASCII letter, digit or underscore)
        } else if !in_word && (c.is_ascii_alphanumeric() || c == '_') {
            in_word = true;
            out.extend(c.to_uppercase());
        // Whitespace (or a non-word start) is copied and ends the word
        } else {
            in_word = false;
            out.push(c);
        }
    }
    out
}
