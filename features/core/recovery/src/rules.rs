//! Pure rules of the recovery feature.
//!
//! Original: none. Ported from: `$TS apps/desktop/src/main/crash-recovery.ts` (`windowOfUrl`, `onRendererGone`,
//! `logUnhandledRejection`). `valid_name` is new: the recovery folder only ever holds single files.

use sx_kernel::redact::redact;

/// What the shell must do after a window's renderer ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RendererAction {
    /// Nothing: the window was closed on purpose.
    None,
    /// An overlay page died: end its pending request as cancelled and make its window again (display id).
    RecoverOverlay(String),
    /// Any other window: load its page again.
    Reload,
}

/// Decodes `%XX` escapes (`decodeURIComponent`); an escape that is not valid stays as written, so a malformed URL
/// never fails the whole lookup.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    // Walk the bytes; `%` followed by two hex digits becomes one byte, anything else is copied.
    while let Some(&byte) = bytes.get(i) {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            // `from_str_radix` would also take a sign (`%+f`), so both characters must be hex digits.
            .filter(|pair| pair.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        // Decide per byte whether it is an escape.
        match hex {
            // A complete escape: take the decoded byte and skip its three characters.
            Some(decoded) if byte == b'%' => {
                out.push(decoded);
                i += 3;
            }
            // Any other byte (or a `%` without two hex digits) is copied as it is.
            _ => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The page kind of a window URL (`?window=overlay:1` → `overlay:1`); `None` for a URL without one.
pub fn window_of_url(url: &str) -> Option<String> {
    let decoded = percent_decode(url);
    // The value of the `window` query parameter: after `?` or `&`, up to the next `&` or `#`.
    let at = decoded
        .match_indices("window=")
        .find(|(start, _)| {
            // The key must start right after `?` or `&`, so `xwindow=` is not the parameter.
            start
                .checked_sub(1)
                .and_then(|before| decoded.as_bytes().get(before))
                .is_some_and(|b| *b == b'?' || *b == b'&')
        })
        .map(|(start, key)| start + key.len())?;
    let value: String = decoded[at..]
        .chars()
        .take_while(|c| *c != '&' && *c != '#')
        .collect();
    // An empty value names no window.
    (!value.is_empty()).then_some(value)
}

/// What to do for a renderer that ended (`render-process-gone`) at `url` for `reason`.
pub fn renderer_gone(url: &str, reason: &str) -> RendererAction {
    // A window closed on purpose is not a crash.
    if reason == "clean-exit" {
        return RendererAction::None;
    }
    let window = window_of_url(url);
    // An overlay is pre-created and waited on: it must be made again, not reloaded (its request is gone with the page).
    // An overlay without a display id cannot be named, so it is reloaded like any other page.
    match window.as_deref().and_then(|w| w.strip_prefix("overlay:")) {
        Some(display) if !display.is_empty() => RendererAction::RecoverOverlay(display.to_owned()),
        _ => RendererAction::Reload,
    }
}

/// The log line of a failure nobody handled, redacted (convention §13).
pub fn rejection_line(text: &str) -> String {
    format!("Unhandled promise rejection: {}", redact(text))
}

/// Whether `name` is one file directly inside the recovery folder: no separator, no `.`/`..`, no control character.
pub fn valid_name(name: &str) -> bool {
    // Empty and the two folder entries name no file.
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    // A separator of either kind would leave the folder; control characters (NUL, newline) hide the real name.
    !name.chars().any(|c| c == '/' || c == '\\' || c.is_control())
}
