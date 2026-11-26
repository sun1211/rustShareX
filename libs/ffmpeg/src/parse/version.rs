//! Version banner of `ffmpeg -version`.
//!
//! Ported from: `$TS packages/core/src/formats/ffmpeg/version-parser.ts`.

use std::sync::OnceLock;

use super::{cached, parse_int_prefix};

/// A parsed `ffmpeg version …` banner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FfmpegVersion {
    /// The version token, e.g. `6.1.1` or `N-113456-gabcdef`.
    pub version: String,
    /// True for git builds, which have no comparable release number.
    pub is_git_build: bool,
    /// The major release number, when the token is a release.
    pub major: Option<u32>,
}

/// Parses the banner; `None` when the text is not an FFmpeg banner.
pub fn parse_ffmpeg_version(output: &str) -> Option<FfmpegVersion> {
    static BANNER: OnceLock<Option<regex::Regex>> = OnceLock::new();
    static RELEASE: OnceLock<Option<regex::Regex>> = OnceLock::new();
    static GIT: OnceLock<Option<regex::Regex>> = OnceLock::new();
    // Matches "ffmpeg version 6.1.1 Copyright" at a line start → version token
    let banner = cached(&BANNER, r"(?im)^ffmpeg version (\S+)")?;
    let version = banner.captures(output)?.get(1)?.as_str().to_owned();
    // Matches release builds "6.1" / "n6.1" → major
    let major = cached(&RELEASE, r"(?i)^n?(\d+)\.(\d+)")
        .and_then(|re| re.captures(&version))
        .and_then(|c| c.get(1))
        .and_then(|m| parse_int_prefix(m.as_str()))
        .and_then(|n| u32::try_from(n).ok());
    // Git builds are "git-…" or "N-12345-g…"
    let is_git_build = cached(&GIT, r"(?i)git|^N-").is_some_and(|re| re.is_match(&version));
    Some(FfmpegVersion {
        version,
        is_git_build,
        major,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-REC-23]
    #[test]
    fn parses_release_and_git_versions() {
        // Ported: parsers.test.ts "version and media info › parses release and git versions"
        assert_eq!(
            parse_ffmpeg_version("ffmpeg version 6.1.1 Copyright (c)"),
            Some(FfmpegVersion {
                version: "6.1.1".to_owned(),
                is_git_build: false,
                major: Some(6)
            })
        );
        assert_eq!(
            parse_ffmpeg_version("ffmpeg version N-113456-gabcdef Copyright")
                .map(|v| (v.is_git_build, v.major)),
            Some((true, None))
        );
        assert_eq!(parse_ffmpeg_version("garbage"), None);
    }

    /// Covers: [F-REC-23]
    #[test]
    fn edge_cases() {
        // Edge: empty, banner not at a line start, banner after other lines, a huge major number
        assert_eq!(parse_ffmpeg_version(""), None);
        assert_eq!(parse_ffmpeg_version("x ffmpeg version 6.0"), None);
        assert_eq!(
            parse_ffmpeg_version("noise\nffmpeg version n7.0.2 x").and_then(|v| v.major),
            Some(7)
        );
        assert_eq!(
            parse_ffmpeg_version("ffmpeg version 99999999999.1").and_then(|v| v.major),
            None
        );
    }
}
