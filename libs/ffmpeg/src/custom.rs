//! Custom FFmpeg command template (`UseCustomCommands`).
//!
//! Original: `ScreenRecordingOptions.UseCustomCommands`.
//! Ported from: `$TS packages/core/src/formats/ffmpeg/recording-args.ts` (`buildCustomCommandArgs`).

use crate::builder::split_user_args;
use crate::recording::CaptureRect;

/// The values the template tokens expand to.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomCommandValues {
    /// Frames per second (`$fps$`).
    pub fps: f64,
    /// Capture area (`$area_x$ $area_y$ $area_width$ $area_height$`).
    pub area: CaptureRect,
    /// Draw the mouse cursor (`$cursor$` = 1 or 0).
    pub draw_cursor: bool,
    /// Duration in seconds (`$duration$`, one decimal).
    pub duration: f64,
    /// Output file path (`$output$`).
    pub output: String,
}

/// Why a custom command was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomCommandError {
    /// The output path starts with `-`, so FFmpeg would read it as an option.
    OptionLikeOutput,
}

impl std::fmt::Display for CustomCommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // One variant today; the message names the rule so the UI can show it
        match self {
            Self::OptionLikeOutput => f.write_str("the output path must not start with '-'"),
        }
    }
}

impl std::error::Error for CustomCommandError {}

/// Replaces every case-insensitive occurrence of an ASCII `token` with `value` (the value is not rescanned).
fn replace_token(text: &str, token: &str, value: &str) -> String {
    // ASCII lowercase keeps byte offsets, so positions found in the copy are valid in the original
    let lower = text.to_ascii_lowercase();
    let token = token.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    // Copy the text between matches and write the value in place of each match
    while let Some(found) = lower.get(at..).and_then(|rest| rest.find(&token)) {
        let start = at + found;
        out.push_str(text.get(at..start).unwrap_or_default());
        out.push_str(value);
        at = start + token.len();
    }
    out.push_str(text.get(at..).unwrap_or_default());
    out
}

/// One decimal like JS `toFixed(1)` (ties round up, e.g. 0.25 → "0.3"; Rust alone rounds ties to even).
pub(crate) fn fixed1(value: f64) -> String {
    // Only x.25 and x.75 are exact ties in binary; nudging by 0.05 makes them round up
    let is_tie = (value * 4.0).fract() == 0.0 && (value * 2.0).fract() != 0.0;
    format!("{:.1}", if is_tie { value + 0.05 } else { value })
}

/// Expands the template. It is tokenized into argv *first* (`split_user_args`), then the tokens
/// `$fps$ $area_x$ $area_y$ $area_width$ $area_height$ $cursor$ $duration$ $output$` are expanded inside each element
/// (case-insensitive), so an output path with spaces can never split and a value is never re-expanded.
///
/// An output path that starts with `-` is refused: it would be read as an FFmpeg option.
pub fn build_custom_command_args(
    template: &str,
    values: &CustomCommandValues,
) -> Result<Vec<String>, CustomCommandError> {
    // Option-looking output: FFmpeg would take it as a flag, not as the file to write
    if values.output.starts_with('-') {
        return Err(CustomCommandError::OptionLikeOutput);
    }
    // $output$ is last, so no earlier value can inject a token into it and its own text is never rescanned
    let replacements = [
        ("$fps$", values.fps.to_string()),
        ("$area_x$", values.area.x.to_string()),
        ("$area_y$", values.area.y.to_string()),
        ("$area_width$", values.area.width.to_string()),
        ("$area_height$", values.area.height.to_string()),
        // $cursor$ is 1 when the cursor is drawn
        ("$cursor$", if values.draw_cursor { "1" } else { "0" }.to_owned()),
        ("$duration$", fixed1(values.duration)),
        ("$output$", values.output.clone()),
    ];
    // Expand per element after tokenizing
    Ok(split_user_args(template)
        .into_iter()
        .map(|element| {
            replacements
                .iter()
                .fold(element, |text, (token, value)| replace_token(&text, token, value))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values() -> CustomCommandValues {
        CustomCommandValues {
            fps: 30.0,
            area: CaptureRect {
                x: 1,
                y: 2,
                width: 300,
                height: 200,
            },
            draw_cursor: true,
            duration: 5.0,
            output: "C:\\My Videos\\out.mp4".into(),
        }
    }

    /// Covers: [F-REC-15]
    #[test]
    fn tokenizes_first_then_expands_per_element_so_the_output_path_stays_whole() {
        // Ported: args.test.ts "[F-REC-15] tokenizes first, then expands per element …"
        let template = "-f gdigrab -framerate $fps$ -offset_x $area_x$ -offset_y $AREA_Y$ -video_size \
                        $area_width$x$area_height$ -draw_mouse $cursor$ -i desktop -t $duration$ -y \"$output$\"";
        assert_eq!(
            build_custom_command_args(template, &values()).unwrap(),
            [
                "-f",
                "gdigrab",
                "-framerate",
                "30",
                "-offset_x",
                "1",
                "-offset_y",
                "2",
                "-video_size",
                "300x200",
                "-draw_mouse",
                "1",
                "-i",
                "desktop",
                "-t",
                "5.0",
                "-y",
                "C:\\My Videos\\out.mp4"
            ]
        );
    }

    /// Covers: [F-REC-15]
    #[test]
    fn does_not_re_expand_tokens_inside_substituted_values() {
        // Ported: args.test.ts "[F-REC-15] does not re-expand tokens that appear inside substituted values"
        let v = CustomCommandValues {
            output: "a$fps$b".into(),
            ..values()
        };
        assert_eq!(build_custom_command_args("$output$", &v).unwrap(), ["a$fps$b"]);
    }

    /// Covers: [F-REC-15]
    #[test]
    fn refuses_an_option_looking_output_path() {
        // Card R2-10 step 3: option-looking values are rejected
        let v = CustomCommandValues {
            output: "-f".into(),
            ..values()
        };
        assert_eq!(
            build_custom_command_args("-y $output$", &v),
            Err(CustomCommandError::OptionLikeOutput)
        );
        // A negative multi-monitor offset is a legitimate number, not an option-looking path
        let neg = CustomCommandValues {
            area: CaptureRect {
                x: -1920,
                y: 0,
                width: 4,
                height: 4,
            },
            ..values()
        };
        assert_eq!(build_custom_command_args("$area_x$", &neg).unwrap(), ["-1920"]);
    }

    /// Covers: [F-REC-15]
    #[test]
    fn duration_has_one_decimal_with_ties_rounding_up() {
        // Edge: JS toFixed(1) semantics
        assert_eq!(fixed1(12.34), "12.3");
        assert_eq!(fixed1(0.25), "0.3");
        assert_eq!(fixed1(0.75), "0.8");
        assert_eq!(fixed1(5.0), "5.0");
    }
}
