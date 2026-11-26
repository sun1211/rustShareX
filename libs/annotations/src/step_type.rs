//! The label of a step number.
//!
//! Original: `StepTypeFormatter`. Ported from: `$TS .../annotations/step-type.ts`.

use crate::types::StepType;

/// Roman numeral symbols, largest first.
const ROMAN: [(i32, &str); 13] = [
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
];

/// A, B ... Z, AA, AB ... (bijective base 26); `value` is positive.
fn format_alphabetic(value: i32, upper: bool) -> String {
    let mut text = String::new();
    let mut current = i64::from(value);
    // Peel off one letter per round: value 27 is "AA"
    while current > 0 {
        current -= 1;
        // `current % 26` is 0..=25, so the letter is always A..Z
        let letter = char::from(b'A' + (current % 26) as u8);
        text.insert(0, letter);
        current /= 26;
    }
    // Lower case on request
    if upper { text } else { text.to_lowercase() }
}

/// Roman numerals for a positive value.
fn format_roman(value: i32, upper: bool) -> String {
    let mut text = String::new();
    let mut remaining = value;
    // Greedy: the largest symbol first
    for (roman_value, symbol) in ROMAN {
        // Repeat the symbol while it fits
        while remaining >= roman_value {
            text.push_str(symbol);
            remaining -= roman_value;
        }
    }
    // Lower case on request
    if upper { text } else { text.to_lowercase() }
}

/// Original: `StepTypeFormatter.Format`: values of 0 or less print as plain numbers.
pub fn format_step(value: i32, step_type: StepType) -> String {
    // Letters and numerals only exist for positive values
    if value <= 0 {
        return value.to_string();
    }
    // Each style has its own formatter
    match step_type {
        StepType::UppercaseLetter => format_alphabetic(value, true),
        StepType::LowercaseLetter => format_alphabetic(value, false),
        StepType::UppercaseRoman => format_roman(value, true),
        StepType::LowercaseRoman => format_roman(value, false),
        StepType::Numeric => value.to_string(),
    }
}

/// Original: `StepTypeFormatter.GetPreviewText`.
pub fn step_preview_text(step_type: StepType) -> &'static str {
    match step_type {
        StepType::UppercaseLetter => "A, B, C ...",
        StepType::LowercaseLetter => "a, b, c ...",
        StepType::UppercaseRoman => "I, II, III ...",
        StepType::LowercaseRoman => "i, ii, iii ...",
        StepType::Numeric => "1, 2, 3 ...",
    }
}
