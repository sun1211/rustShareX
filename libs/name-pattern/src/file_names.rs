//! File-name rules per target platform.
//!
//! Original: `HelpersLib/Helpers/FileHelpers.cs` `SanitizeFileName` / `GetValidFileName`.
//! Ported from: `$TS domain/rules/file-names.ts`; deviation X14 (Windows reserved names, trailing dots and spaces).

use crate::tokens::{js_trim, utf16_len};

/// The file system rules a name is sanitized for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamePlatform {
    /// NTFS/FAT: many forbidden characters, reserved device names, no trailing dot or space.
    Windows,
    /// APFS/HFS+: ":" and "/" are forbidden.
    Macos,
    /// Only "/" and NUL are forbidden.
    Linux,
}

/// Options of [`sanitize_file_name`].
#[derive(Clone, Copy, Debug)]
pub struct SanitizeOptions<'a> {
    /// Target platform.
    pub platform: NamePlatform,
    /// `NamePatternMaxLength`: maximum characters of the base name (the extension is kept); `None` = no limit.
    pub max_length: Option<usize>,
    /// What replaces an invalid character; `None` = `"_"`.
    pub replacement: Option<&'a str>,
}

impl<'a> SanitizeOptions<'a> {
    /// Options for `platform` with no length limit and the default replacement.
    pub fn new(platform: NamePlatform) -> Self {
        Self {
            platform,
            max_length: None,
            replacement: None,
        }
    }
}

/// Windows device names that are invalid as a base name even with an extension.
const WINDOWS_RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
    "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// True when `c` is invalid in a file name of `platform` (control characters are invalid on Windows).
fn is_invalid_char(platform: NamePlatform, c: char) -> bool {
    match platform {
        // Windows forbids these and every control character
        NamePlatform::Windows => {
            matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c <= '\u{1f}'
        }
        // macOS forbids ":" in Finder-visible names and "/" everywhere
        NamePlatform::Macos => matches!(c, ':' | '/' | '\0'),
        // Linux only forbids "/" and NUL
        NamePlatform::Linux => matches!(c, '/' | '\0'),
    }
}

/// Splits `name` at the last dot; a leading dot (".hidden") is part of the base name, not an extension.
fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        // The dot must not be the first character
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    }
}

/// Makes `name` valid for the target platform.
pub fn sanitize_file_name(name: &str, options: &SanitizeOptions<'_>) -> String {
    let replacement = options.replacement.unwrap_or("_");
    // 1. Replace characters the target platform forbids
    let mut replaced = String::with_capacity(name.len());
    // Each forbidden character becomes the replacement
    for c in name.chars() {
        // Each forbidden character becomes the replacement
        if is_invalid_char(options.platform, c) {
            replaced.push_str(replacement);
        } else {
            replaced.push(c);
        }
    }
    // Original: Trim() on the result, so leading and trailing whitespace never reaches the file system (review RF-14)
    let mut cleaned = js_trim(&replaced);
    // Windows only: names may not end with a dot or space; Windows strips them silently, which breaks later lookups
    if options.platform == NamePlatform::Windows {
        cleaned = cleaned.trim_end_matches(['.', ' ']);
    }
    // 2. Work on the base name only; the extension is kept as is
    let (base, ext) = split_extension(cleaned);
    let mut base = base.to_owned();
    // Windows reserved device names (CON, NUL, COM1...) are invalid even with an extension: check the base alone
    if options.platform == NamePlatform::Windows && WINDOWS_RESERVED.contains(&base.to_uppercase().as_str()) {
        base = format!("{replacement}{base}");
    }
    // 3. NamePatternMaxLength limits the base name
    if let Some(max) = options.max_length {
        // The limit is measured in UTF-16 units like the original, but cuts by code points so an emoji is never split
        if utf16_len(&base) > max {
            base = base.chars().take(max).collect();
        }
    }
    // 4. Never return an empty name
    let result = format!("{base}{ext}");
    // Never hand back an empty name
    if result.is_empty() {
        replacement.to_owned()
    } else {
        result
    }
}

/// Original: `FileHelpers.GetUniqueFilePath`: `a.png` becomes `a (2).png` (the counter starts at 1 and increments
/// before use); a name that already ends in ` (n)` continues from n.
pub fn unique_file_name(file_name: &str, exists: impl Fn(&str) -> bool) -> String {
    // Free name: unchanged
    if !exists(file_name) {
        return file_name.to_owned();
    }
    // Split into stem and extension (a leading dot is part of the stem)
    let (stem, ext) = split_extension(file_name);
    // "a (3)" continues counting from 3 instead of becoming "a (3) (2)"
    let (base, mut n) = match split_counter(stem) {
        Some((base, n)) => (base, n),
        None => (stem, 1u64),
    };
    // Count up until a free name is found
    loop {
        n = n.saturating_add(1);
        let candidate = format!("{base} ({n}){ext}");
        // First unused candidate wins (a saturated counter would repeat; it ends at u64::MAX names)
        if !exists(&candidate) || n == u64::MAX {
            return candidate;
        }
    }
}

/// Splits `"name (12)"` into `("name", 12)`; `None` when the stem has no ` (n)` suffix or `name` would be empty.
fn split_counter(stem: &str) -> Option<(&str, u64)> {
    // The suffix is " (" digits ")"
    let without_close = stem.strip_suffix(')')?;
    let open = without_close.rfind(" (")?;
    let digits = without_close.get(open + 2..)?;
    // Digits only, at least one (a regex `\d+`), and a non-empty base before the suffix
    if open == 0 || digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((stem.get(..open)?, digits.parse().unwrap_or(u64::MAX)))
}
