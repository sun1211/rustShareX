//! .NET number formatting as the en-US culture writes it (custom formats such as `0.00`, `0.###`, `{0:n0}`).
//!
//! Original: `System.Double.ToString` / custom numeric formats.
//! Ported from: `$TS packages/core/src/formats/number-format.ts`.

/// `Math.round` of JS for halves: up (toward +infinity).
pub(crate) fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// Adds one to a string of ASCII decimal digits (the carry may add a leading digit).
fn increment_digits(digits: &str) -> String {
    let mut out: Vec<u8> = digits.bytes().collect();
    // Walk from the last digit, turning 9 into 0 while the carry lasts
    let mut carried = true;
    // Each digit takes the carry or stops the walk
    for slot in out.iter_mut().rev() {
        // Nothing left to carry
        if !carried {
            break;
        }
        // 9 + 1 carries into the next digit, anything else absorbs the carry
        if *slot == b'9' {
            *slot = b'0';
        } else {
            *slot = slot.saturating_add(1);
            carried = false;
        }
    }
    let mut text = String::from_utf8_lossy(&out).into_owned();
    // A carry out of the first digit adds a new leading 1
    if carried {
        text.insert(0, '1');
    }
    text
}

/// `format!("{:.14e}")` split into its 15 digits and decimal exponent.
fn fifteen_digits(abs: f64) -> (String, i64) {
    let text = format!("{abs:.14e}");
    let (mantissa, exponent) = text.split_once('e').unwrap_or((text.as_str(), "0"));
    (mantissa.replace('.', ""), exponent.parse::<i64>().unwrap_or(0))
}

/// .NET custom format `0.00`: the double is first reduced to 15 significant digits, then rounded half away from zero.
/// `format!("{:.2}")` would round the exact binary value instead (1.005 gives "1.00" where .NET gives "1.01").
pub(crate) fn to_decimal_string(value: f64, decimal_places: usize) -> String {
    let places = decimal_places;
    // Zero prints as 0 / 0.00 whatever its sign
    if value == 0.0 {
        return if places > 0 {
            format!("0.{}", "0".repeat(places))
        } else {
            "0".to_owned()
        };
    }
    // NaN and the infinities keep their .NET names
    if !value.is_finite() {
        return dot_net_double(value);
    }
    let negative = value < 0.0;
    // 1. 15 significant digits as plain digits + exponent
    let (digits, exponent) = fifteen_digits(value.abs());
    // 2. Place the decimal point from the exponent and pad so enough digits exist after it
    let point_at = exponent.saturating_add(1);
    // A point at or before the first digit needs leading zeros; otherwise the integer part comes from the digits
    let (padded, int_len) = if point_at <= 0 {
        let zeros = usize::try_from(1_i64.saturating_sub(point_at)).unwrap_or(0);
        (format!("{}{digits}", "0".repeat(zeros)), 1_usize)
    } else {
        (digits, usize::try_from(point_at).unwrap_or(0))
    };
    let keep = int_len.saturating_add(places);
    let mut all = padded;
    // Pad with zeros up to one digit past the kept ones
    while all.len() <= keep {
        all.push('0');
    }
    // 3. Keep integer + requested decimals as one integer, rounding up when the next digit is 5 or more
    let kept_part = all.get(..keep).unwrap_or("");
    let round_up = all.as_bytes().get(keep).is_some_and(|&b| b >= b'5');
    // Round half up: a following digit of 5 or more increments the kept digits
    let kept = if round_up {
        increment_digits(kept_part)
    } else {
        kept_part.to_owned()
    };
    let trimmed = kept.trim_start_matches('0');
    let is_zero = trimmed.is_empty();
    // 4. Re-insert the decimal point (padding keeps a leading "0." for values below 1)
    let mut text = if is_zero {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    };
    // Pad on the left so the integer part exists
    while text.len() < places.saturating_add(1) {
        text.insert(0, '0');
    }
    let split = text.len().saturating_sub(places);
    let whole = text.get(..split).unwrap_or("0");
    let frac = text.get(split..).unwrap_or("");
    // The point only appears when decimals are requested
    let result = if places > 0 {
        format!("{whole}.{frac}")
    } else {
        whole.to_owned()
    };
    // A negative value that rounds to zero prints without a sign
    if negative && !is_zero {
        format!("-{result}")
    } else {
        result
    }
}

/// .NET `{0:n0}` in en-US: thousands separated by commas.
pub(crate) fn format_count(n: i128) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    // Insert a comma before every group of three digits counted from the right
    for (i, ch) in digits.chars().enumerate() {
        // A comma goes before each group of three digits (not before the first digit)
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    // Negative numbers get a leading minus
    if n < 0 { format!("-{out}") } else { out }
}

/// .NET custom numeric format made of `min_int` integer digits and `min_dec`..`max_dec` decimals, e.g. `0.###`
/// (1, 0, 3), `0.0#` (1, 1, 2), `00.###` (2, 0, 3). Rounds like `to_decimal_string`, then drops optional zeros.
pub fn format_custom(value: f64, min_dec: usize, max_dec: usize, min_int: usize) -> String {
    let fixed = to_decimal_string(value.abs(), max_dec);
    let (whole_part, frac_part) = fixed.split_once('.').unwrap_or((fixed.as_str(), ""));
    let mut frac = frac_part.to_owned();
    // 1. Optional decimals (the `#` positions) disappear when they are trailing zeros
    while frac.len() > min_dec && frac.ends_with('0') {
        frac.pop();
    }
    // 2. Required integer digits are zero padded
    let mut whole = whole_part.to_owned();
    // Pad with zeros up to the minimum integer digits
    while whole.len() < min_int {
        whole.insert(0, '0');
    }
    // No fraction digits: no point
    let text = if frac.is_empty() {
        whole
    } else {
        format!("{whole}.{frac}")
    };
    // 3. A negative value that rounds to zero prints without a sign, like .NET
    if value < 0.0 && text.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        format!("-{text}")
    } else {
        text
    }
}

/// .NET `double.ToString()` (shortest round-trip, invariant culture): plain digits for exponents from -4 to 14,
/// otherwise `d.dddE+XX` / `d.dddE-XX` with at least two exponent digits. `NaN`/`Infinity` keep their .NET names.
pub fn dot_net_double(value: f64) -> String {
    // NaN and the infinities have fixed .NET names
    if value.is_nan() {
        return "NaN".to_owned();
    }
    // Infinities have fixed names
    if value.is_infinite() {
        // The sign picks which one
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    // Zero keeps its sign only for -0
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }
    // Rust's `{:e}` gives the shortest round-trip digits; take them apart and lay them out the .NET way
    let text = format!("{:e}", value.abs());
    let (mantissa, exponent_text) = text.split_once('e').unwrap_or((text.as_str(), "0"));
    let digits = mantissa.replace('.', "");
    let exponent = exponent_text.parse::<i64>().unwrap_or(0);
    // Sign of the digits (zero was handled above)
    let sign = if value < 0.0 { "-" } else { "" };
    // Scientific form for exponents outside -4..14, like .NET's "R" formatting
    if !(-4..15).contains(&exponent) {
        let lead = digits.get(..1).unwrap_or("0");
        let rest = digits.get(1..).unwrap_or("");
        // .NET always prints the exponent sign
        let exp_sign = if exponent < 0 { '-' } else { '+' };
        // A single digit has no point
        let dot = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        // Exponent has at least two digits
        return format!("{sign}{lead}{dot}E{exp_sign}{:02}", exponent.abs());
    }
    // Small values: leading "0." and zeros before the digits
    if exponent < 0 {
        let zeros = usize::try_from(-exponent - 1).unwrap_or(0);
        return format!("{sign}0.{}{digits}", "0".repeat(zeros));
    }
    let int_len = usize::try_from(exponent).unwrap_or(0) + 1;
    // Whole numbers: pad with zeros up to the exponent
    if digits.len() <= int_len {
        return format!("{sign}{digits}{}", "0".repeat(int_len - digits.len()));
    }
    format!(
        "{sign}{}.{}",
        digits.get(..int_len).unwrap_or(""),
        digits.get(int_len..).unwrap_or("")
    )
}

/// Duration text used by several readers: `m:ss.fff`, or `h:mm:ss.fff` from one hour on.
///
/// Original: `TimeSpan.FromSeconds(s).ToString(@"m\:ss\.fff")` / `@"h\:mm\:ss\.fff"`.
/// Ported from: `$TS packages/core/src/formats/metadata/duration.ts`.
pub(crate) fn format_duration(seconds: f64) -> String {
    // A non-finite duration has no text form; show zero instead of a nonsense number
    if !seconds.is_finite() {
        return "0:00.000".to_owned();
    }
    // TimeSpan.FromSeconds rounds to the nearest millisecond; the cast saturates for absurd values
    let total_ms = js_round(seconds * 1000.0).clamp(-9.0e15, 9.0e15) as i64;
    let negative = total_ms < 0;
    let abs_ms = total_ms.unsigned_abs();
    let ms = abs_ms % 1000;
    let s = (abs_ms / 1000) % 60;
    let m = (abs_ms / 60_000) % 60;
    let h = abs_ms / 3_600_000;
    // Negative durations keep a leading minus
    let sign = if negative { "-" } else { "" };
    // The hours form starts at exactly one hour
    if seconds >= 3600.0 {
        format!("{sign}{h}:{m:02}:{s:02}.{ms:03}")
    } else {
        format!("{sign}{}:{s:02}.{ms:03}", abs_ms / 60_000)
    }
}
