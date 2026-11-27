//! Pure value logic of the widgets: number parsing and stepping, list navigation, hex colours, tooltips.
//! No `Ui` here, so the drawing code stays free of decisions (convention §8).

use egui::Color32;

/// Parses user text into a finite number; `None` for empty, junk, NaN and infinities.
pub fn parse_number(text: &str) -> Option<f64> {
    let t = text.trim();
    // Only ASCII digits and number punctuation: rejects words (NaN, inf), spaces and non-ASCII digits up front
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || "+-.,eE".contains(c)) {
        return None;
    }
    let commas = t.matches(',').count();
    // A single comma without a point is a decimal comma; any other comma use is ambiguous
    let normalised = if commas == 1 && !t.contains('.') {
        t.replace(',', ".")
    } else if commas == 0 {
        t.to_owned()
    } else {
        // Neither one comma nor none: not a number
        return None;
    };
    normalised.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Clamps into `min..=max`; NaN becomes `min`; an inverted range collapses to `min`.
pub fn clamp_number(value: f64, min: f64, max: f64) -> f64 {
    // NaN compares false everywhere, so it is handled before clamping
    if value.is_nan() {
        return min;
    }
    // `max`/`min` (not `clamp`) never panic on inverted or NaN bounds
    value.max(min).min(max.max(min))
}

/// Rounds to `decimals` digits to remove float noise such as `0.30000000000000004`.
fn round_to(value: f64, decimals: usize) -> f64 {
    let scale = 10f64.powi(i32::try_from(decimals).unwrap_or(6));
    (value * scale).round() / scale
}

/// Moves `value` by `steps` multiples of `step`, snapped to the step grid from `min`, then clamped.
pub fn step_number(value: f64, steps: i32, step: f64, min: f64, max: f64) -> f64 {
    // A bad step counts as 1; an unbounded minimum puts the grid origin at 0
    let step = if step.is_finite() && step > 0.0 { step } else { 1.0 };
    let origin = if min.is_finite() { min } else { 0.0 };
    let value = clamp_number(value, min, max);
    // No movement keeps the clamped value
    if steps == 0 {
        return value;
    }
    let position = (value - origin) / step;
    let nearest = position.round();
    // On-grid values (within float noise) move from where they are; off-grid values move to the next grid point
    let base = if (position - nearest).abs() < 1e-9 {
        nearest
    } else if steps > 0 {
        position.floor()
    } else {
        position.ceil()
    };
    let decimals = decimals_for_step(step).max(decimals_for_step(origin.abs()));
    let moved = origin + (base + f64::from(steps)) * step;
    clamp_number(round_to(moved, decimals), min, max)
}

/// The value after the user commits `text`: the parsed number clamped, or `current` when the text is not a number.
pub fn commit_number(text: &str, current: f64, min: f64, max: f64) -> f64 {
    // Junk keeps the previous value (clamped, in case that was out of range or NaN)
    clamp_number(parse_number(text).unwrap_or(current), min, max)
}

/// Number of decimals needed to show multiples of `step` exactly (capped at 6).
pub fn decimals_for_step(step: f64) -> usize {
    // Steps that are not positive numbers show whole numbers
    if !step.is_finite() || step <= 0.0 {
        return 0;
    }
    // Rust prints the shortest exact decimal form: count the digits after the point
    format!("{step}")
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len())
        .min(6)
}

/// Text of a number with `decimals` digits; NaN is empty and negative zero is plain zero.
pub fn format_number(value: f64, decimals: usize) -> String {
    // NaN and infinities have no field text
    if !value.is_finite() {
        return String::new();
    }
    let text = format!("{value:.decimals$}");
    // "-0" and "-0.0" (from -0.0 or tiny negatives) lose the sign
    match text.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_owned(),
        Some(_) | None => text,
    }
}

/// The index after moving `delta` rows without wrapping; `None` for an empty list.
pub fn step_index(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    // Nothing to select in an empty list
    if len == 0 {
        return None;
    }
    let last = len - 1;
    // No selection yet: forward starts at the top, backward at the bottom
    let Some(current) = current else {
        return Some(if delta >= 0 { 0 } else { last }); // direction picks the edge
    };
    let current = current.min(last);
    // Saturating moves never wrap and never overflow
    Some(if delta < 0 {
        current.saturating_sub(delta.unsigned_abs())
    } else {
        current.saturating_add(delta.unsigned_abs()).min(last)
    })
}

/// The next enabled index in `delta` direction, wrapping around; `None` when nothing is enabled.
pub fn cycle_index(current: usize, enabled: &[bool], delta: isize) -> Option<usize> {
    let len = enabled.len();
    // No entries, nothing to select
    if len == 0 {
        return None;
    }
    let start = current % len;
    let is_enabled = |i: usize| enabled.get(i).copied().unwrap_or(false);
    // Zero delta keeps the entry when it is usable
    if delta == 0 {
        return is_enabled(start).then_some(start);
    }
    let forward = delta > 0;
    // Visit every entry once, ending on the start itself, and take the first enabled one
    (1..=len)
        .map(|k| {
            // Direction decides which neighbour comes next, wrapping at the ends
            if forward {
                (start + k) % len
            } else {
                (start + len - k) % len
            }
        })
        .find(|&i| is_enabled(i))
}

/// The first label at or after `from` (wrapping) that starts with `prefix`, ignoring case.
pub fn find_by_prefix(labels: &[&str], prefix: &str, from: usize) -> Option<usize> {
    let len = labels.len();
    // An empty prefix or list matches nothing
    if len == 0 || prefix.is_empty() {
        return None;
    }
    let prefix = prefix.to_lowercase();
    // Scan from `from`, wrapping once around the list
    (0..len).map(|k| (from % len + k) % len).find(|&i| {
        labels
            .get(i)
            .is_some_and(|label| label.to_lowercase().starts_with(&prefix))
    })
}

/// Indices of the options containing `query` (case-insensitive), prefix matches first, at most `limit`.
pub fn filter_suggestions(options: &[String], query: &str, limit: usize) -> Vec<usize> {
    let query = query.to_lowercase();
    let mut prefix = Vec::new();
    let mut inner = Vec::new();
    // Split the matches into prefix hits and substring hits, keeping list order in each
    for (i, option) in options.iter().enumerate() {
        let lower = option.to_lowercase();
        // Prefix hits rank ahead of substring hits
        if lower.starts_with(&query) {
            prefix.push(i);
        } else if lower.contains(&query) {
            inner.push(i);
        }
    }
    prefix.into_iter().chain(inner).take(limit).collect()
}

/// Slider value of a pointer position `fraction` (0..=1) along the track, snapped to `step`.
pub fn value_from_fraction(fraction: f32, min: f64, max: f64, step: f64) -> f64 {
    let max = max.max(min);
    // NaN is the left end; positions outside the track clamp to its ends
    let fraction = if fraction.is_nan() {
        0.0
    } else {
        f64::from(fraction.clamp(0.0, 1.0))
    };
    let raw = min + (max - min) * fraction;
    // No usable step means a continuous slider
    if !(step.is_finite() && step > 0.0) {
        return raw;
    }
    let snapped = min + ((raw - min) / step).round() * step;
    clamp_number(round_to(snapped, decimals_for_step(step)), min, max)
}

/// Position 0..=1 of `value` along the track; NaN and an empty range are 0.
pub fn fraction_from_value(value: f64, min: f64, max: f64) -> f32 {
    let span = max - min;
    // A NaN span is as empty as a zero one
    if value.is_nan() || span.is_nan() || span <= 0.0 {
        return 0.0;
    }
    ((value - min) / span).clamp(0.0, 1.0) as f32
}

/// Parses `#RGB`, `#RRGGBB` or `#RRGGBBAA` (the `#` is optional).
pub fn parse_hex_color(text: &str) -> Option<Color32> {
    let t = text.trim();
    let digits = t.strip_prefix('#').unwrap_or(t);
    // Hex digits only: this also rejects non-ASCII text before any byte slicing
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = |s: &str| u8::from_str_radix(s, 16).ok();
    // `#RGB` doubles each digit
    let double = |c: char| value(&format!("{c}{c}"));
    let bytes: Vec<char> = digits.chars().collect();
    // The `#RGB` shorthand, six digits, or eight digits with alpha
    match bytes.as_slice() {
        [r, g, b] => Some(Color32::from_rgb(double(*r)?, double(*g)?, double(*b)?)),
        [_, _, _, _, _, _] => Some(Color32::from_rgb(
            value(&digits[0..2])?,
            value(&digits[2..4])?,
            value(&digits[4..6])?,
        )),
        [_, _, _, _, _, _, _, _] => Some(Color32::from_rgba_unmultiplied(
            value(&digits[0..2])?,
            value(&digits[2..4])?,
            value(&digits[4..6])?,
            value(&digits[6..8])?,
        )),
        _ => None,
    }
}

/// `#RRGGBB`, or `#RRGGBBAA` when not opaque.
pub fn format_hex_color(color: Color32) -> String {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    // Opaque colours omit the alpha byte
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

/// The next enabled index in `delta` direction without wrapping (select boxes); `current` stays when none is left.
pub fn step_enabled(current: Option<usize>, enabled: &[bool], delta: isize) -> Option<usize> {
    let is_enabled = |i: usize| enabled.get(i).copied().unwrap_or(false);
    // Visit the rows in the direction of travel from the one after `current` (or from the end for no selection)
    let candidates: Vec<usize> = match (current, delta >= 0) {
        (Some(c), true) => (c.saturating_add(1)..enabled.len()).collect(),
        (Some(c), false) => (0..c.min(enabled.len())).rev().collect(),
        (None, true) => (0..enabled.len()).collect(),
        (None, false) => (0..enabled.len()).rev().collect(),
    };
    candidates.into_iter().find(|&i| is_enabled(i)).or(current)
}

/// The first enabled index, or `None`.
pub fn first_enabled(enabled: &[bool]) -> Option<usize> {
    enabled.iter().position(|&e| e)
}

/// The last enabled index, or `None`.
pub fn last_enabled(enabled: &[bool]) -> Option<usize> {
    enabled.iter().rposition(|&e| e)
}

/// Tooltip text: the label, plus the shortcut in parentheses when there is one.
pub fn tooltip_text(label: &str, shortcut: Option<&str>) -> String {
    // Empty shortcuts count as none
    match shortcut.filter(|s| !s.is_empty()) {
        Some(shortcut) if label.is_empty() => shortcut.to_owned(),
        Some(shortcut) => format!("{label} ({shortcut})"),
        None => label.to_owned(),
    }
}
