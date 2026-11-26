//! The encoders an FFmpeg build lists (`ffmpeg -hide_banner -encoders`).
//!
//! Ported from: `$TS packages/core/src/formats/ffmpeg/encoders-parser.ts`.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use super::cached;

/// Names of the video, audio and subtitle encoders in the output; the legend lines at the top are skipped.
pub fn parse_encoders(output: &str) -> BTreeSet<String> {
    static LINE: OnceLock<Option<regex::Regex>> = OnceLock::new();
    let mut names = BTreeSet::new();
    // Matches a six-character flags column (V, A or S first) followed by the encoder name
    let Some(re) = cached(&LINE, r"^\s*([VAS][.FSXBD]{5})\s+(\S+)") else {
        return names;
    };
    // Each encoder line is "<flags> <name> <description>"
    for line in output.lines() {
        // Lines that are not encoder lines are skipped
        let Some(name) = re.captures(line).and_then(|c| c.get(2)) else {
            continue;
        };
        // The legend ("V..... = Video") has an equals sign where the name would be
        if name.as_str() != "=" {
            names.insert(name.as_str().to_owned());
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-REC-20]
    #[test]
    fn lists_encoder_names_and_skips_the_legend() {
        // Ported: parsers.test.ts encoders case (legend lines skipped)
        let out = "Encoders:\n V..... = Video\n A..... = Audio\n ------\n V....D libx264              H.264\n A....D aac                  AAC\n V.S... h264_nvenc           NVENC\n";
        let names = parse_encoders(out);
        assert_eq!(
            names.iter().map(String::as_str).collect::<Vec<_>>(),
            ["aac", "h264_nvenc", "libx264"]
        );
        // Edge: empty and noise
        assert!(parse_encoders("").is_empty());
        assert!(parse_encoders("V.... short\nX....D nope\n").is_empty());
    }
}
