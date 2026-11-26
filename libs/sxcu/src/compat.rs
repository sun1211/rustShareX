//! Old `.sxcu` files and request URLs.
//!
//! Original: `CustomUploaderItem.CheckBackwardCompatibility`, `MigrateOldSyntax`, `CheckRequestURL`. Ported from:
//! `$TS compat.ts`.

use std::cmp::Ordering;

use sx_http_codec::url_encoding::percent_decode;

use crate::error::SxcuError;
use crate::item::Item;

/// The leading number of a version part, as `parseInt` reads it (no digits is 0).
fn leading_number(part: &str) -> u64 {
    let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(0)
}

/// Numeric comparison of dotted versions; missing parts count as 0.
pub fn compare_version(a: &str, b: &str) -> Ordering {
    let left: Vec<u64> = a.split('.').map(leading_number).collect();
    let right: Vec<u64> = b.split('.').map(leading_number).collect();
    // Compare part by part until one differs
    for i in 0..left.len().max(right.len()) {
        let order = left
            .get(i)
            .copied()
            .unwrap_or(0)
            .cmp(&right.get(i).copied().unwrap_or(0));
        // The first differing part decides
        if order != Ordering::Equal {
            // Report which side is greater
            return order;
        }
    }
    Ordering::Equal
}

/// `$name$` becomes `{name}`; literal braces get escaped; a backslash drops the next character.
pub fn migrate_old_syntax(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut start = true;
    let mut chars = input.chars();
    // Walk the characters: `$` toggles between `{` and `}`, escapes are dropped, literal braces are escaped
    while let Some(c) = chars.next() {
        // Each character is syntax, an escape, a brace or plain text
        match c {
            // A dollar sign opens or closes a migrated function
            '$' => {
                // The first `$` opens, the next closes, and so on
                let brace = if start { '{' } else { '}' };
                out.push(brace);
                start = !start;
            }
            // The original skips the escaped character entirely
            '\\' => {
                chars.next();
            }
            // A literal brace must not start or end a function
            '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// A percent-decoded query component (`+` is a space); malformed escapes stay as written.
fn decode_component(text: &str) -> String {
    let spaced = text.replace('+', " ");
    percent_decode(&spaced).unwrap_or(spaced)
}

/// A query string in the request URL becomes `Parameters` (existing keys win), then leaves the URL.
pub fn move_query_to_parameters(item: &Item) -> Item {
    let mut result = item.clone();
    // No query string, nothing to move
    let Some((base, query)) = item.request_url.split_once('?') else {
        return result;
    };
    // Each pair: `key=value` or a bare key (kept with an empty value)
    for pair in query.split('&') {
        // Empty pairs (`a=1&&b=2`) carry nothing
        if pair.is_empty() {
            continue;
        }
        let (raw_key, raw_value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = decode_component(raw_key);
        // An existing key keeps its value
        if result.parameters.iter().any(|(name, _)| *name == key) {
            continue;
        }
        result.parameters.push((key, decode_component(raw_value)));
    }
    result.request_url = base.to_owned();
    result
}

/// Case-insensitive literal replacement of an ASCII `needle`.
pub(crate) fn replace_ignore_case(text: &str, needle: &str, replacement: &str) -> String {
    let lower_text = text.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut from = 0usize;
    // Copy the text between matches (ASCII lowercase keeps byte offsets), then the replacement
    while let Some(found) = lower_text.get(from..).and_then(|rest| rest.find(&lower_needle)) {
        let at = from.saturating_add(found);
        out.push_str(text.get(from..at).unwrap_or_default());
        out.push_str(replacement);
        from = at.saturating_add(needle.len());
    }
    out.push_str(text.get(from..).unwrap_or_default());
    out
}

/// Files from 12.3.1 or older (or without a version) are refused; files up to 13.7.1 get the new syntax; the
/// request URL's query always moves to the parameters. `current_version` is the version written back.
pub fn check_backward_compatibility(item: &Item, current_version: &str) -> Result<Item, SxcuError> {
    let version = item.version.as_deref().unwrap_or("");
    // Unsupported versions are an error naming the uploader
    if version.is_empty() || compare_version(version, "12.3.1") != Ordering::Greater {
        return Err(SxcuError::Unsupported(format!(
            "Unsupported custom uploader: {}",
            item.display_name()
        )));
    }
    let mut result = move_query_to_parameters(item);
    // Newer files are already in the new syntax
    if compare_version(version, "13.7.1") == Ordering::Greater {
        return Ok(result);
    }
    let migrate_pairs = |pairs: &mut Vec<(String, String)>| {
        // Each value is migrated in place
        for (_, value) in pairs.iter_mut() {
            *value = migrate_old_syntax(value);
        }
    };
    result.request_url = migrate_old_syntax(&result.request_url);
    migrate_pairs(&mut result.parameters);
    migrate_pairs(&mut result.headers);
    migrate_pairs(&mut result.arguments);
    // The old `$input$` and `$filename$` placeholders, any letter case
    result.data = replace_ignore_case(
        &replace_ignore_case(&result.data, "$input$", "{input}"),
        "$filename$",
        "{filename}",
    );
    result.url = migrate_old_syntax(&result.url);
    result.thumbnail_url = migrate_old_syntax(&result.thumbnail_url);
    result.deletion_url = migrate_old_syntax(&result.deletion_url);
    result.error_message = migrate_old_syntax(&result.error_message);
    result.version = Some(current_version.to_owned());
    Ok(result)
}
