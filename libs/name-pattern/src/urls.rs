//! URL helpers: prefix fixing, validation and query building.
//!
//! Original: `HelpersLib/Helpers/URLHelpers.cs`, `ShareX/URLInputValidation.cs`.
//! Ported from: `$TS domain/rules/urls.ts` (which relied on the WHATWG `URL` parser; this module implements the part
//! of it the rules need: scheme, authority, host and port).

use crate::tokens::js_trim;

/// Schemes the WHATWG parser treats as "special" (host required, backslash is a slash).
const SPECIAL_SCHEMES: [&str; 6] = ["http", "https", "ftp", "ws", "wss", "file"];

/// What the rules need from a parsed absolute URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedUrl {
    /// Lower-case scheme without the colon.
    pub scheme: String,
    /// Host as `URL.hostname` reports it (IPv6 in brackets, IPv4 normalized); empty when the URL has no host.
    pub hostname: String,
}

/// True when `url` starts with `scheme://` (`^[a-zA-Z][a-zA-Z0-9+.-]*://`).
fn has_scheme(url: &str) -> bool {
    let mut chars = url.char_indices();
    // The first character must be a letter
    if !chars.next().is_some_and(|(_, c)| c.is_ascii_alphabetic()) {
        return false;
    }
    // Then scheme characters until the colon
    for (i, c) in chars {
        // The colon must be followed by two slashes
        if c == ':' {
            return url.get(i + 1..).is_some_and(|rest| rest.starts_with("//"));
        }
        // Anything else outside the scheme alphabet means there is no scheme
        if !(c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')) {
            return false;
        }
    }
    false
}

/// Adds `prefix` (default `"https://"` at call sites) when no scheme is present (`URLHelpers.FixPrefix`).
pub fn fix_prefix(url: &str, prefix: &str) -> String {
    let trimmed = js_trim(url);
    // Empty text, a scheme, or a protocol-relative "//host" already have a prefix
    if trimmed.is_empty() || has_scheme(trimmed) || trimmed.starts_with("//") {
        return trimmed.to_owned();
    }
    format!("{prefix}{trimmed}")
}

/// Parses an IPv4 number part (decimal, `0x` hex or leading-zero octal); `None` when it is not a number.
fn parse_ipv4_number(part: &str) -> Option<u64> {
    // Hex with a 0x/0X prefix
    if let Some(hex) = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X")) {
        return if hex.is_empty() {
            Some(0)
        } else {
            u64::from_str_radix(hex, 16).ok()
        };
    }
    // Octal with a leading zero
    if part.len() > 1 && part.starts_with('0') {
        return u64::from_str_radix(part.get(1..)?, 8).ok();
    }
    // Plain decimal digits only (no sign)
    if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

/// True when the last label looks numeric, which obliges the host to be a valid IPv4 address.
fn ends_in_a_number(host: &str) -> bool {
    let mut labels: Vec<&str> = host.split('.').collect();
    // One trailing dot is ignored
    if labels.last() == Some(&"") && labels.len() > 1 {
        labels.pop();
    }
    // An empty label list has no last label
    let Some(last) = labels.last() else { return false };
    // All digits, or a 0x hex number
    !last.is_empty()
        && (last.chars().all(|c| c.is_ascii_digit())
            || parse_ipv4_number(last).is_some_and(|_| last.starts_with("0x") || last.starts_with("0X")))
}

/// WHATWG IPv4 parser; `None` for an invalid address.
fn parse_ipv4(host: &str) -> Option<String> {
    let mut parts: Vec<&str> = host.split('.').collect();
    // One trailing dot is ignored
    if parts.last() == Some(&"") && parts.len() > 1 {
        parts.pop();
    }
    // At most four parts
    if parts.len() > 4 {
        return None;
    }
    let numbers: Vec<u64> = parts
        .iter()
        .map(|p| parse_ipv4_number(p))
        .collect::<Option<_>>()?;
    let (last, head) = numbers.split_last()?;
    // Every part but the last must fit a byte
    if head.iter().any(|n| *n > 255) {
        return None;
    }
    // The last part fills the remaining bytes
    let remaining = u32::try_from(4 - head.len()).ok()?;
    // The last part must fit the bytes it fills
    if *last >= 256u64.checked_pow(remaining)? {
        // Too large for the remaining bytes
        return None;
    }
    let mut value = *last;
    // Earlier parts are the high bytes
    for (i, n) in head.iter().enumerate() {
        value = value.checked_add(n.checked_mul(256u64.checked_pow(u32::try_from(3 - i).ok()?)?)?)?;
    }
    Some(format!(
        "{}.{}.{}.{}",
        value >> 24 & 255,
        value >> 16 & 255,
        value >> 8 & 255,
        value & 255
    ))
}

/// Decodes `%XX` escapes of a host (invalid escapes stay as they are), as UTF-8.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    // Walk the bytes, turning each valid %XX into one byte
    while let Some(&b) = bytes.get(i) {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        // A valid escape consumes three bytes
        if let (b'%', Some(value)) = (b, hex) {
            out.push(value);
            i += 3;
        } else {
            out.push(b);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// RFC 3492 Punycode of one label (non-ASCII input); `None` on arithmetic overflow.
fn punycode_encode(label: &str) -> Option<String> {
    const BASE: u32 = 36;
    const T_MIN: u32 = 1;
    const T_MAX: u32 = 26;
    const SKEW: u32 = 38;
    const DAMP: u32 = 700;
    // Digit 0..25 is a..z, 26..35 is 0..9
    let digit = |d: u32| {
        // Digits 0..25 map to a..z, 26..35 to 0..9
        char::from_u32(if d < 26 {
            d + u32::from(b'a')
        } else {
            d - 26 + u32::from(b'0')
        })
    };
    // Bias adaptation of the RFC
    let adapt = |mut delta: u32, points: u32, first: bool| {
        // The first adaptation divides by DAMP, later ones by 2
        delta = if first { delta / DAMP } else { delta / 2 };
        delta += delta / points;
        let mut k = 0;
        // Scale the delta down until it fits the digit range
        while delta > ((BASE - T_MIN) * T_MAX) / 2 {
            delta /= BASE - T_MIN;
            k += BASE;
        }
        k + (BASE - T_MIN + 1) * delta / (delta + SKEW)
    };
    let points: Vec<u32> = label.chars().map(u32::from).collect();
    // The ASCII code points come first, then a delimiter when there are any
    let mut out: String = label.chars().filter(char::is_ascii).collect();
    let basic = u32::try_from(out.len()).ok()?;
    // The delimiter separates the ASCII prefix from the encoded rest
    if basic > 0 {
        out.push('-');
    }
    let (mut n, mut delta, mut bias, mut handled) = (128u32, 0u32, 72u32, basic);
    let total = u32::try_from(points.len()).ok()?;
    // Insert the non-basic code points in ascending order
    while handled < total {
        let m = points.iter().copied().filter(|c| *c >= n).min()?;
        delta = delta.checked_add((m - n).checked_mul(handled + 1)?)?;
        n = m;
        // Visit every code point once per round
        for c in &points {
            // Each smaller code point shifts the delta
            if *c < n {
                delta = delta.checked_add(1)?;
            }
            // An equal code point emits the delta as a variable-length integer
            if *c == n {
                let mut q = delta;
                let mut k = BASE;
                // Emit the delta as a variable-length integer, least significant digit first
                loop {
                    // Threshold of this digit position
                    let t = if k <= bias {
                        T_MIN
                    } else if k >= bias + T_MAX {
                        T_MAX
                    } else {
                        k - bias
                    };
                    // The last digit of the integer is below its threshold
                    if q < t {
                        break;
                    }
                    out.push(digit(t + (q - t) % (BASE - t))?);
                    q = (q - t) / (BASE - t);
                    k += BASE;
                }
                out.push(digit(q)?);
                bias = adapt(delta, handled + 1, handled == basic);
                delta = 0;
                handled += 1;
            }
        }
        delta = delta.checked_add(1)?;
        n = n.checked_add(1)?;
    }
    Some(out)
}

/// Maps a decoded, lower-cased host to ASCII: non-ASCII labels become `xn--` Punycode.
///
/// Gap: full UTS46 mapping (NFC, deviation characters) is not applied; only lower-casing and Punycode.
fn host_to_ascii(host: &str) -> Option<String> {
    let mut labels = Vec::new();
    // Each dot-separated label is converted on its own
    for label in host.split('.') {
        // ASCII labels are kept as they are
        if label.is_ascii() {
            labels.push(label.to_owned());
        } else {
            labels.push(format!("xn--{}", punycode_encode(label)?));
        }
    }
    Some(labels.join("."))
}

/// Host of a special scheme: decode, lower-case, reject forbidden code points, normalize IPv4.
fn parse_special_host(raw: &str) -> Option<String> {
    // Bracketed IPv6: only hex digits, colons and dots inside
    if let Some(inner) = raw.strip_prefix('[') {
        let inner = inner.strip_suffix(']')?;
        let valid = !inner.is_empty()
            && inner
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
            && inner.contains(':');
        // Only hex digits, colons and dots are valid inside the brackets
        return valid.then(|| format!("[{}]", inner.to_ascii_lowercase()));
    }
    // Percent-decoding comes first, then the forbidden-code-point check
    let decoded = percent_decode(raw).to_lowercase();
    // An empty host is invalid for special schemes
    if decoded.is_empty() {
        return None;
    }
    // Forbidden domain code points: controls, space and the URL delimiters
    let forbidden = |c: char| {
        c <= '\u{20}'
            || c == '\u{7f}'
            || matches!(
                c,
                '#' | '/' | ':' | '<' | '>' | '?' | '@' | '[' | '\\' | ']' | '^' | '|' | '%'
            )
    };
    // Forbidden code points make the host invalid
    if decoded.chars().any(forbidden) {
        // Invalid host
        return None;
    }
    // Non-ASCII labels become Punycode before the numeric check
    let decoded = host_to_ascii(&decoded)?;
    // A numeric last label means the host must be a valid IPv4 address
    if ends_in_a_number(&decoded) {
        return parse_ipv4(&decoded);
    }
    Some(decoded)
}

/// Parses an absolute URL the way `new URL(text)` does for the parts the rules use; `None` where `URL` would throw.
pub fn parse_url(text: &str) -> Option<ParsedUrl> {
    // Leading/trailing C0 controls and spaces are stripped, tabs and newlines removed anywhere
    let cleaned: String = text
        .trim_matches(|c: char| c <= '\u{20}')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    // The scheme: a letter, then letters/digits/+/-/. up to a colon
    let colon = cleaned.find(':')?;
    let scheme = cleaned.get(..colon)?;
    let mut scheme_chars = scheme.chars();
    // A scheme starts with a letter and continues with letters, digits, +, - and .
    if !scheme_chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        || !scheme_chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        // Not a valid scheme
        return None;
    }
    let scheme = scheme.to_ascii_lowercase();
    let special = SPECIAL_SCHEMES.contains(&scheme.as_str());
    let after = cleaned.get(colon + 1..)?;
    // A slash for special schemes may also be a backslash
    let is_slash = |c: char| c == '/' || (special && c == '\\');
    // file: URLs have an authority only after exactly "//" (file:///C:/x has an empty host and a path)
    if scheme == "file" {
        // Without "//" a file URL has no host
        let hostname = match after.strip_prefix("//") {
            Some(rest) => {
                let end = rest
                    .find(|c: char| is_slash(c) || c == '?' || c == '#')
                    .unwrap_or(rest.len());
                let host = rest.get(..end)?;
                // The empty host and "localhost" both mean the local machine
                if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
                    String::new()
                } else {
                    parse_special_host(host)?
                }
            }
            None => String::new(),
        };
        // file: URLs are done: host only
        return Some(ParsedUrl { scheme, hostname });
    }
    // Special schemes skip any run of slashes; others need exactly "//" to have an authority
    let authority_start = if special {
        after.trim_start_matches(is_slash)
    } else if after.starts_with("//") {
        after.get(2..)?
    } else {
        // Opaque or path-only URL: valid, but without a host
        return Some(ParsedUrl {
            scheme,
            hostname: String::new(),
        });
    };
    // The authority ends at the first path, query or fragment delimiter
    let end = authority_start
        .find(|c: char| is_slash(c) || c == '?' || c == '#')
        .unwrap_or(authority_start.len());
    let authority = authority_start.get(..end)?;
    // Userinfo is everything before the last "@"
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, rest)| rest);
    // Credentials without a host are invalid
    if host_port.is_empty() && authority.contains('@') {
        return None;
    }
    // Split host and port: the colon after a bracketed IPv6 or the first colon otherwise
    let (host, port) = if host_port.starts_with('[') {
        let close = host_port.find(']')?;
        let (host, rest) = host_port.split_at(close + 1);
        (
            host,
            // Nothing after the closing bracket means no port
            if rest.is_empty() {
                None
            } else {
                Some(rest.strip_prefix(':')?)
            },
        )
    } else {
        // The first colon starts the port
        match host_port.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (host_port, None),
        }
    };
    // The port is digits only and at most 65535 (an empty port is allowed)
    if let Some(port) = port
        && (!port.chars().all(|c| c.is_ascii_digit())
            || (!port.is_empty() && !port.parse::<u32>().is_ok_and(|p| p <= 65535)))
    {
        // Invalid port or credentials without a host
        return None;
    }
    // Special schemes validate the host; other schemes keep an opaque host as written
    let hostname = if special {
        parse_special_host(host)?
    } else {
        host.to_owned()
    };
    Some(ParsedUrl { scheme, hostname })
}

/// Accepts "example.com" by adding https:// first; a host without a dot (and not `localhost`) is almost always a typo.
pub fn is_valid_url(url: &str) -> bool {
    let fixed = fix_prefix(url, "https://");
    // A parse failure is simply "not valid"
    match parse_url(&fixed) {
        Some(parsed) => parsed.hostname.contains('.') || parsed.hostname == "localhost",
        None => false,
    }
}

/// Original: `URLInputValidation.IsSupported`: an absolute http, https or ftp URL (what the URL upload and shorten
/// windows accept).
pub fn is_supported_input_url(url: &str) -> bool {
    // Only absolute URLs parse without a base
    parse_url(url).is_some_and(|p| matches!(p.scheme.as_str(), "http" | "https" | "ftp"))
}

/// The host name of `url` after prefix fixing, `None` when it does not parse.
pub fn get_host_name(url: &str) -> Option<String> {
    parse_url(&fix_prefix(url, "https://")).map(|p| p.hostname)
}

/// Replaces a leading `http://` (any case) with `https://`.
pub fn force_https(url: &str) -> String {
    // Case-insensitive prefix check on the first seven bytes
    match url.get(..7) {
        Some(head) if head.eq_ignore_ascii_case("http://") => {
            format!("https://{}", url.get(7..).unwrap_or_default())
        }
        _ => url.to_owned(),
    }
}

/// JavaScript `encodeURIComponent`.
pub fn encode_uri_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    // Unreserved marks stay, everything else becomes UTF-8 percent escapes
    for b in text.bytes() {
        // Unreserved marks of encodeURIComponent stay as they are
        if b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')')
        {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Builds `k=v&k2=v2`; a `None` value means "omit", so optional parameters never produce `key=undefined`.
pub fn build_query(params: &[(&str, Option<&str>)]) -> String {
    let mut parts = Vec::new();
    // Each defined parameter becomes one encoded key=value pair
    for (key, value) in params {
        // A None value means omit
        if let Some(value) = value {
            parts.push(format!(
                "{}={}",
                encode_uri_component(key),
                encode_uri_component(value)
            ));
        }
    }
    parts.join("&")
}
