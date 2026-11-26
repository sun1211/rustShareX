//! The name-pattern evaluator: `%y %mo ... %pn`, counters, random tokens, per-type clean-up.
//!
//! Original: `ShareX.HelpersLib` `NameParser.Parse`. The original is a chain of literal replacements, so token order
//! matters (`%mon2` before `%mon` before `%mo`, `%yy` before `%y`); this port keeps that order instead of
//! re-tokenizing. Ported from: `$TS formats/name-pattern/evaluate.ts`.

use crate::clock::NameClock;
use crate::error::NameError;
use crate::file_names::{NamePlatform, SanitizeOptions, sanitize_file_name};
use crate::random::PatternRandom;
use crate::tokens::{
    ALPHANUMERIC, ALPHANUMERIC_INVERSE, BASE56, HEXADECIMAL, MAX_TOKEN_COUNT, NUMBERS, add_zeroes,
    for_each_between, hour_to_12, js_parse_int, js_trim, replace_all_with, replace_literal, to_base,
    to_title_case, truncate,
};
use crate::urls::encode_uri_component;
use crate::word_lists::{ADJECTIVES, ANIMALS, EMOJIS};

/// English month names (`%mon2`, and `%mon` without localized names).
const EN_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// English day names, Sunday first (`%w2`, and `%w` without localized names).
const EN_DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
/// Lower-case hexadecimal digits for `%rx`.
const HEX_LOWER: &str = "0123456789abcdef";

/// What the pattern is for; decides the clean-up of the result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NameParserType {
    /// No clean-up.
    #[default]
    Default,
    /// Free text: `%n` becomes a new line.
    Text,
    /// A file name: illegal characters are removed.
    FileName,
    /// A path: the root and separators are kept, the rest is sanitized.
    FilePath,
    /// A URL path: percent-encoded up to the first `?`.
    Url,
}

/// Reads one random line of a text file; the message of a failure is shown in preview mode.
pub type RandomLineReader<'a> = &'a dyn Fn(&str) -> Result<String, String>;

/// Everything a parse needs besides the pattern and the random source.
#[derive(Clone, Default)]
pub struct NameParserContext<'a> {
    /// Pattern type.
    pub kind: NameParserType,
    /// Date and time in the target zone.
    pub clock: NameClock,
    /// Auto-increment number *before* this parse; the parser increments it only when an increment token is present.
    pub auto_increment_number: i64,
    /// `MaxNameLength`: limit of the final text (0 = none).
    pub max_name_length: usize,
    /// `MaxTitleLength`: limit of the window title only (0 = none).
    pub max_title_length: usize,
    /// Image width for `%width` (0 or less renders empty).
    pub image_width: i64,
    /// Image height for `%height` (0 or less renders empty).
    pub image_height: i64,
    /// Window title for `%t`; `None` leaves `%t` untouched (original behaviour).
    pub window_title: Option<String>,
    /// Process name for `%pn`.
    pub process_name: Option<String>,
    /// User name for `%un`.
    pub user_name: Option<String>,
    /// User domain for `%uln`.
    pub user_domain_name: Option<String>,
    /// Machine name for `%cn`.
    pub machine_name: Option<String>,
    /// Localized month names for `%mon` (English names are used for `%mon2`).
    pub local_month_names: Option<Vec<String>>,
    /// Localized day names for `%w` (English names are used for `%w2`).
    pub local_day_names: Option<Vec<String>>,
    /// New line for `%n` (Text only); default `"\n"`.
    pub new_line: Option<String>,
    /// Target file system; default Linux.
    pub platform: Option<NamePlatform>,
    /// `%rf` reads local files and must only be enabled for trusted patterns.
    pub allow_file_read: bool,
    /// Preview shows read errors as text instead of failing the task.
    pub is_preview_mode: bool,
    /// File reader of `%rf`; supplied by the caller (the library has no file system).
    pub read_random_line: Option<RandomLineReader<'a>>,
}

/// Result of a parse.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NameParseResult {
    /// The evaluated text.
    pub text: String,
    /// The auto-increment number after parsing; the caller persists it.
    pub auto_increment_number: i64,
}

/// Original: `NameParser.SanitizeInput`: trim, spaces to underscores, file-name safe for file types.
fn sanitize_input(input: &str, ctx: &NameParserContext<'_>) -> String {
    // Spaces become underscores
    let trimmed = js_trim(input).replace(' ', "_");
    // File names and paths lose characters the OS forbids
    if matches!(ctx.kind, NameParserType::FileName | NameParserType::FilePath) {
        return sanitize_file_name(&trimmed, &file_options(ctx));
    }
    trimmed
}

/// Sanitizer options of the parser: the context's platform and an empty replacement (illegal characters vanish).
fn file_options<'a>(ctx: &NameParserContext<'_>) -> SanitizeOptions<'a> {
    SanitizeOptions {
        platform: ctx.platform.unwrap_or(NamePlatform::Linux),
        max_length: None,
        replacement: Some(""),
    }
}

/// `"5,2"` gives `[5, 2]`; missing or non-numeric entries are 0 and at least `elements` values are returned.
fn arg_values(inner: &str, elements: usize) -> Vec<i64> {
    let parts: Vec<&str> = inner.split(',').collect();
    // At least `elements` values, 0 when missing
    (0..parts.len().max(elements))
        // int.TryParse failure leaves 0 in the original
        .map(|i| parts.get(i).and_then(|p| js_parse_int(p)).unwrap_or(0))
        .collect()
}

/// A count or pad from a pattern: negative is 0, huge is capped.
fn as_count(value: i64) -> usize {
    usize::try_from(value).unwrap_or(0).min(MAX_TOKEN_COUNT)
}

/// Replaces `%token{n}` (with count) and then bare `%token`, mirroring the original's two-step replacement.
fn replace_with_value(text: &str, token: &str, make: impl Fn(usize) -> String, bare: &str) -> String {
    let mut out = text.to_owned();
    // Step 1: every "%token{n}" occurrence with its argument
    let entries = for_each_between(&out, &format!("{token}{{"), "}");
    // Replace each braced occurrence with its argument-driven value
    for entry in entries {
        let first = arg_values(&entry.inner, 1).first().copied().unwrap_or(0);
        out = replace_literal(&out, &entry.whole, &make(as_count(first)));
    }
    // Step 2: the remaining bare "%token"
    replace_literal(&out, token, bare)
}

/// JavaScript `n.toString(16)`: a minus sign for negatives, never two's complement.
fn hex_string(n: i64, upper: bool) -> String {
    // Upper or lower case hex digits of the magnitude
    let digits = if upper {
        format!("{:X}", n.unsigned_abs())
    } else {
        format!("{:x}", n.unsigned_abs())
    };
    // JS prints a minus sign instead of two's complement
    if n < 0 { format!("-{digits}") } else { digits }
}

/// `toBase` over a fixed, valid radix.
fn base_text(n: i64, radix: i64, digits: &str) -> String {
    to_base(n, radix, digits).unwrap_or_default()
}

/// Applies every auto-increment token with the (already incremented) counter `n`.
fn apply_increments(input: &str, n: i64) -> String {
    let mut sb = input.to_owned();
    // 1. Base with arbitrary radix: %ib{radix,pad} over the inverse alphabet, %iB{radix,pad} over the normal one
    for (token, digits) in [("%ib", ALPHANUMERIC_INVERSE), ("%iB", ALPHANUMERIC)] {
        let entries = for_each_between(&sb, &format!("{token}{{"), "}");
        // Each %ib{radix,pad} / %iB{radix,pad} occurrence
        for entry in entries {
            let args = arg_values(&entry.inner, 2);
            let radix = args.first().copied().unwrap_or(0);
            let pad = as_count(args.get(1).copied().unwrap_or(0));
            // Original swallows an invalid radix: the entry stays in the text untouched
            if let Some(text) = to_base(n, radix, digits) {
                sb = replace_literal(&sb, &entry.whole, &add_zeroes(&text, pad));
            }
        }
    }
    // 2. Base 62, base 36 (lower/upper), hex (lower/upper), decimal: each with an optional {pad} form, longest first
    let base62 = base_text(n, 62, ALPHANUMERIC);
    sb = replace_with_value(&sb, "%iAa", |pad| add_zeroes(&base62, pad), &base62);
    let base62_inverse = base_text(n, 62, ALPHANUMERIC_INVERSE);
    sb = replace_with_value(
        &sb,
        "%iaA",
        |pad| add_zeroes(&base62_inverse, pad),
        &base62_inverse,
    );
    let base36 = base_text(n, 36, ALPHANUMERIC);
    sb = replace_with_value(
        &sb,
        "%ia",
        |pad| add_zeroes(&base36, pad).to_lowercase(),
        &base36.to_lowercase(),
    );
    sb = replace_with_value(
        &sb,
        "%iA",
        |pad| add_zeroes(&base36, pad).to_uppercase(),
        &base36.to_uppercase(),
    );
    let hex_lower = hex_string(n, false);
    sb = replace_with_value(&sb, "%ix", |pad| add_zeroes(&hex_lower, pad), &hex_lower);
    let hex_upper = hex_string(n, true);
    sb = replace_with_value(&sb, "%iX", |pad| add_zeroes(&hex_upper, pad), &hex_upper);
    let decimal = n.to_string();
    replace_with_value(&sb, "%i", |pad| add_zeroes(&decimal, pad), &decimal)
}

/// A kind of random draw for the `%r*` tokens.
#[derive(Clone, Copy)]
enum Draw {
    /// One character of an alphabet.
    Char(&'static str),
    /// One emoji.
    Emoji,
}

/// One draw through the injected random source.
fn draw(random: &mut dyn PatternRandom, kind: Draw) -> String {
    match kind {
        // alphabet.charAt(nextInt(length)); the alphabets are ASCII
        Draw::Char(alphabet) => alphabet
            .chars()
            .nth(random.next_int(alphabet.len()))
            .map(String::from)
            .unwrap_or_default(),
        // Uniform pick from the emoji list
        Draw::Emoji => EMOJIS
            .get(random.next_int(EMOJIS.len()))
            .copied()
            .unwrap_or_default()
            .to_owned(),
    }
}

/// Uniform pick from a word list through the injected random source.
fn pick(random: &mut dyn PatternRandom, list: &[&'static str]) -> &'static str {
    list.get(random.next_int(list.len())).copied().unwrap_or_default()
}

/// Name of month/day `index` from the localized list, else the English one, else empty.
fn name_at(local: Option<&[String]>, english: &[&str], index: i32) -> String {
    // A negative index has no name
    let Ok(i) = usize::try_from(index) else {
        // No entry for a negative index
        return String::new();
    };
    // Localized names win when the list has the entry
    if let Some(name) = local.and_then(|l| l.get(i)) {
        return name.clone();
    }
    english.get(i).copied().unwrap_or_default().to_owned()
}

/// Replaces each `%token{n}` with `n` draws, then every remaining bare `%token` with one draw (each its own value).
fn replace_random(
    text: &str,
    token: &str,
    kind: Draw,
    random: &mut dyn PatternRandom,
) -> Result<String, NameError> {
    let mut result = text.to_owned();
    // "%ra{10}": a repeated draw, the count comes from the braces (default 0)
    for entry in for_each_between(text, &format!("{token}{{"), "}") {
        let count = as_count(arg_values(&entry.inner, 1).first().copied().unwrap_or(0));
        result = replace_all_with(&result, &entry.whole, || {
            Ok::<_, NameError>((0..count).map(|_| draw(random, kind)).collect::<String>())
        })?;
    }
    Ok(result)
}

/// Replaces every bare `token` occurrence with its own draw.
fn replace_bare(
    text: &str,
    token: &str,
    kind: Draw,
    random: &mut dyn PatternRandom,
) -> Result<String, NameError> {
    replace_all_with(text, token, || Ok::<_, NameError>(draw(random, kind)))
}

/// `%rf{file}`: a random line from a text file, only for trusted patterns.
fn replace_random_files(text: &str, ctx: &NameParserContext<'_>) -> Result<String, NameError> {
    let mut result = text.to_owned();
    // Each distinct %rf{...} entry in the text
    for entry in for_each_between(text, "%rf{", "}") {
        // File reads are off for untrusted patterns: drop the token
        if !ctx.allow_file_read {
            result = replace_literal(&result, &entry.whole, "");
            continue;
        }
        let path = entry.inner.split(',').next().unwrap_or_default();
        result = replace_all_with(&result, &entry.whole, || {
            // Without a reader the token fails like an unreadable file
            let read = match ctx.read_random_line {
                Some(reader) => reader(path),
                None => Err("File reading is not available".to_owned()),
            };
            // Preview shows the message as text; a real run fails the task
            match read {
                Ok(line) => Ok(line),
                // Preview shows the message; real runs fail the task (original: catch when IsPreviewMode)
                Err(message) if ctx.is_preview_mode => Ok(message),
                Err(message) => Err(NameError::FileRead(message)),
            }
        })?;
    }
    Ok(result)
}

/// The root of a path as `Path.GetPathRoot` sees it: `C:\`, `C:`, `\\server\share\`, a leading separator, or "".
pub fn path_root_of(path: &str) -> &str {
    // Separators are ASCII, so byte positions are always character boundaries
    let bytes = path.as_bytes();
    let seps_at = |i: usize| bytes.get(i).is_some_and(|b| matches!(b, b'/' | b'\\'));
    // Length of the run of non-separator bytes starting at `from`
    let run = |from: usize| {
        bytes
            .iter()
            .skip(from)
            .take_while(|b| !matches!(b, b'/' | b'\\'))
            .count()
    };
    // A UNC root "\\server\share" with an optional separator after it wins over the drive and single-separator forms
    if seps_at(0) && seps_at(1) {
        let server = run(2);
        // Needs a non-empty server, a separator and a non-empty share
        if server > 0 && seps_at(2 + server) {
            let share = run(3 + server);
            // The share segment must be non-empty too
            if share > 0 {
                let end = 3 + server + share + usize::from(seps_at(3 + server + share));
                // Root includes the optional separator after the share
                return path.get(..end).unwrap_or_default();
            }
        }
    }
    // A drive root "C:" with an optional separator after it is next
    if bytes.first().is_some_and(u8::is_ascii_alphabetic) && bytes.get(1) == Some(&b':') {
        return path.get(..2 + usize::from(seps_at(2))).unwrap_or_default();
    }
    // A single leading separator is the root of a rooted path
    if seps_at(0) {
        path.get(..1).unwrap_or_default()
    } else {
        ""
    }
}

/// Sanitizes a path without touching its root or separators (original: `FileHelpers.SanitizePath`).
fn sanitize_path(path: &str, ctx: &NameParserContext<'_>) -> String {
    // The root (C:\, \\server\share\, /) is kept; only the rest is sanitized with separators kept
    let root = path_root_of(path);
    let options = file_options(ctx);
    let mut out = root.to_owned();
    let mut part = String::new();
    // Each separator ends one part, which is sanitized on its own
    for c in path.get(root.len()..).unwrap_or_default().chars() {
        // A separator ends the current part
        if c == '/' || c == '\\' {
            out.push_str(&sanitize_file_name(&part, &options));
            out.push(c);
            part.clear();
        } else {
            part.push(c);
        }
    }
    out.push_str(&sanitize_file_name(&part, &options));
    out
}

/// Percent-encodes like `HttpUtility.UrlPathEncode`: encodes spaces and non-ASCII, leaves reserved path characters.
fn url_path_encode(text: &str) -> String {
    // 1. UrlPathEncode leaves the query string (everything from the first "?") untouched (review RF-15)
    let (path, query) = text.split_at(text.find('?').unwrap_or(text.len()));
    // 2. Encode only the path part: non-ASCII and control characters as UTF-8, spaces as %20
    let mut out = String::with_capacity(text.len());
    // Walk every character of the path part
    for c in path.chars() {
        // Printable ASCII (0x21..=0x7e) stays as it is
        if ('\u{21}'..='\u{7e}').contains(&c) {
            out.push(c);
        } else {
            out.push_str(&encode_uri_component(&c.to_string()));
        }
    }
    out.push_str(query);
    out
}

/// Evaluates `pattern` (original: `NameParser.Parse`).
///
/// Fails only when a `%rf` file read fails outside preview mode.
pub fn parse_name_pattern(
    pattern: &str,
    ctx: &NameParserContext<'_>,
    random: &mut dyn PatternRandom,
) -> Result<NameParseResult, NameError> {
    let mut auto = ctx.auto_increment_number;
    // Empty pattern gives empty text, counter untouched
    if pattern.is_empty() {
        return Ok(NameParseResult {
            text: String::new(),
            auto_increment_number: auto,
        });
    }
    let mut sb = pattern.to_owned();
    let clock = &ctx.clock;

    // 1. Window and process names (sanitized for file types)
    if let Some(title) = ctx.window_title.as_deref() {
        let mut title = sanitize_input(title, ctx);
        // MaxTitleLength limits the window title only, not the whole name
        if ctx.max_title_length > 0 {
            title = truncate(&title, ctx.max_title_length);
        }
        sb = replace_literal(&sb, "%t", &title);
    }
    // Process names are sanitized like titles
    if let Some(process) = ctx.process_name.as_deref() {
        sb = replace_literal(&sb, "%pn", &sanitize_input(process, ctx));
    }
    // Zero or negative sizes (no image yet) render as empty
    let size = |v: i64| if v > 0 { v.to_string() } else { String::new() };
    sb = replace_literal(&sb, "%width", &size(ctx.image_width));
    sb = replace_literal(&sb, "%height", &size(ctx.image_height));

    // 2. Date and time tokens; longer tokens first (%mon2 before %mon before %mo, %yy before %y)
    let local_month = name_at(
        ctx.local_month_names.as_deref(),
        &EN_MONTHS,
        clock.month.saturating_sub(1),
    );
    let local_day = name_at(ctx.local_day_names.as_deref(), &EN_DAYS, clock.day_of_week);
    sb = replace_literal(
        &sb,
        "%mon2",
        &name_at(None, &EN_MONTHS, clock.month.saturating_sub(1)),
    );
    sb = replace_literal(&sb, "%mon", &local_month);
    sb = replace_literal(&sb, "%yy", &add_zeroes(&(clock.year % 100).to_string(), 2));
    sb = replace_literal(&sb, "%y", &clock.year.to_string());
    sb = replace_literal(&sb, "%mo", &add_zeroes(&clock.month.to_string(), 2));
    sb = replace_literal(&sb, "%d", &add_zeroes(&clock.day.to_string(), 2));
    // %pm switches %h to the 12-hour clock
    let hour = if sb.contains("%pm") {
        hour_to_12(clock.hour)
    } else {
        add_zeroes(&clock.hour.to_string(), 2)
    };
    sb = replace_literal(&sb, "%h", &hour);
    sb = replace_literal(&sb, "%mi", &add_zeroes(&clock.minute.to_string(), 2));
    sb = replace_literal(&sb, "%ms", &add_zeroes(&clock.millisecond.to_string(), 3));
    sb = replace_literal(&sb, "%s", &add_zeroes(&clock.second.to_string(), 2));
    sb = replace_literal(&sb, "%wy", &clock.week_of_year.to_string());
    sb = replace_literal(&sb, "%w2", &name_at(None, &EN_DAYS, clock.day_of_week));
    sb = replace_literal(&sb, "%w", &local_day);
    // %pm renders AM before noon and PM from 12:00
    sb = replace_literal(&sb, "%pm", if clock.hour >= 12 { "PM" } else { "AM" });
    sb = replace_literal(&sb, "%unix", &clock.unix_seconds.to_string());

    // 3. Auto-increment tokens: every increment token starts with "%i", so one check covers them all
    if sb.contains("%i") {
        // The counter advances once per parse that uses any increment token
        auto = auto.saturating_add(1);
        sb = apply_increments(&sb, auto);
    }

    // 4. Machine and user names; %n (new line) is only meaningful for text
    sb = replace_literal(&sb, "%uln", ctx.user_domain_name.as_deref().unwrap_or_default());
    sb = replace_literal(&sb, "%un", ctx.user_name.as_deref().unwrap_or_default());
    sb = replace_literal(&sb, "%cn", ctx.machine_name.as_deref().unwrap_or_default());
    // Only text patterns have line breaks
    if ctx.kind == NameParserType::Text {
        sb = replace_literal(&sb, "%n", ctx.new_line.as_deref().unwrap_or("\n"));
    }

    // 5. Random tokens: every occurrence draws its own value
    let mut result = replace_all_with(&sb, "%radjective", || {
        Ok::<_, NameError>(to_title_case(pick(random, ADJECTIVES)))
    })?;
    result = replace_all_with(&result, "%ranimal", || {
        Ok::<_, NameError>(to_title_case(pick(random, ANIMALS)))
    })?;
    // %rf{file}: a random line from a text file
    result = replace_random_files(&result, ctx)?;

    // 6. Random characters: "%ra{10}" repeats a draw n times, the bare form draws one
    let counted = [
        ("%rna", Draw::Char(BASE56)),
        ("%rn", Draw::Char(NUMBERS)),
        ("%ra", Draw::Char(ALPHANUMERIC)),
        ("%rx", Draw::Char(HEX_LOWER)),
        ("%rX", Draw::Char(HEXADECIMAL)),
        ("%remoji", Draw::Emoji),
    ];
    // Braced forms first so "%rn{3}" is not mistaken for a bare "%rn"
    for (token, kind) in counted {
        result = replace_random(&result, token, kind, random)?;
    }
    // Bare forms: one draw each, in the original's order (%rna before %rn)
    for (token, kind) in counted.iter().take(5) {
        result = replace_bare(&result, token, *kind, random)?;
    }
    result = replace_all_with(&result, "%guid", || {
        Ok::<_, NameError>(random.guid().to_lowercase())
    })?;
    result = replace_all_with(&result, "%GUID", || {
        Ok::<_, NameError>(random.guid().to_uppercase())
    })?;
    result = replace_bare(&result, "%remoji", Draw::Emoji, random)?;

    // 7. Type-specific clean-up: file names lose illegal characters, paths keep separators, URLs are percent-encoded
    result = match ctx.kind {
        NameParserType::FileName => sanitize_file_name(&result, &file_options(ctx)),
        NameParserType::FilePath => sanitize_path(&result, ctx),
        NameParserType::Url => url_path_encode(&result),
        NameParserType::Default | NameParserType::Text => result,
    };

    // 8. MaxNameLength limits the final text
    if ctx.max_name_length > 0 {
        result = truncate(&result, ctx.max_name_length);
    }
    Ok(NameParseResult {
        text: result,
        auto_increment_number: auto,
    })
}
