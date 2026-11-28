//! The size a text annotation takes (the core keeps its box; the host measures the text, as the original's text box did).
//!
//! Ported from `$TS packages/ui-dom/src/editor/canvas/text-measure.ts`.

use sx_annotations::FALLBACK_FONT_FAMILIES;

/// Line height factor (Original: Skia's default line spacing for the text annotation).
pub const LINE_HEIGHT: f64 = 1.25;

/// The font of a text.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Family name.
    pub font_family: String,
    /// Size in pixels.
    pub font_size: f64,
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
}

/// The family and the renderer's fallbacks as a CSS list, so the box is measured in the face the text is drawn with.
fn css_families(family: &str) -> String {
    std::iter::once(family)
        .chain(FALLBACK_FONT_FAMILIES)
        .filter(|name| !name.trim().is_empty())
        .map(|name| format!("\"{name}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

/// CSS font shorthand of a style.
#[must_use]
pub fn css_font(style: &TextStyle) -> String {
    format!(
        "{}{}{}px {}, sans-serif",
        if style.italic { "italic " } else { "" },
        if style.bold { "bold " } else { "" },
        style.font_size,
        css_families(&style.font_family)
    )
}

/// Breaks one paragraph at spaces into lines no wider than `max_width`; a word wider than that stays on its own line.
fn wrap_paragraph(
    paragraph: &str,
    font: &str,
    max_width: f64,
    measure: &dyn Fn(&str, &str) -> f64,
) -> Vec<String> {
    // Already fits: one line
    if measure(paragraph, font) <= max_width {
        return vec![paragraph.to_owned()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    // Greedy: add words while the line stays within the width
    for word in paragraph.split(' ') {
        // The first word starts the line
        let candidate = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        // The word fits (or the line is empty and the word must go somewhere)
        if current.is_empty() || measure(&candidate, font) <= max_width {
            current = candidate;
        } else {
            lines.push(std::mem::replace(&mut current, word.to_owned()));
        }
    }
    lines.push(current);
    lines
}

/// The box of the text, `(width, height)`: the widest line by the number of lines (empty lines count); with `max_width` the lines wrap.
#[must_use]
pub fn measure_text_box(
    text: &str,
    style: &TextStyle,
    measure: &dyn Fn(&str, &str) -> f64,
    max_width: Option<f64>,
) -> (f64, f64) {
    let font = css_font(style);
    // `lines()` splits at LF and CRLF but drops a trailing empty line, which still counts here
    let paragraphs: Vec<&str> = text
        .split('\n')
        .map(|p| p.strip_suffix('\r').unwrap_or(p))
        .collect();
    // Without a width limit every paragraph is one line
    let lines: Vec<String> = paragraphs
        .iter()
        // Without a width each paragraph is one line
        .flat_map(|paragraph| match max_width {
            Some(limit) if limit > 0.0 => wrap_paragraph(paragraph, &font, limit, measure),
            _ => vec![(*paragraph).to_owned()],
        })
        .collect();
    let width = lines.iter().map(|line| measure(line, &font)).fold(0.0, f64::max);
    (
        width.ceil(),
        (lines.len() as f64 * style.font_size * LINE_HEIGHT).ceil(),
    )
}
