//! Media info from `ffmpeg -i file` stderr (no ffprobe needed).
//!
//! Original: `FFmpegCLIManager.GetVideoInfo`.
//! Ported from: `$TS packages/core/src/formats/ffmpeg/media-info-parser.ts`.

use std::sync::OnceLock;

use super::{cached, parse_float_prefix, parse_int_prefix};

/// What `ffmpeg -i` reports about a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaInfo {
    /// Duration in milliseconds.
    pub duration_ms: u64,
    /// Overall bitrate in kb/s.
    pub bitrate_kbps: u64,
    /// Video codec name.
    pub video_codec: Option<String>,
    /// Video width in pixels.
    pub width: Option<u32>,
    /// Video height in pixels.
    pub height: Option<u32>,
    /// Frame rate.
    pub fps: Option<f64>,
    /// Audio codec name.
    pub audio_codec: Option<String>,
}

/// Parses the stderr of `ffmpeg -i file`; `None` without a duration line (not a readable media file).
pub fn parse_media_info(output: &str) -> Option<MediaInfo> {
    static INPUT: OnceLock<Option<regex::Regex>> = OnceLock::new();
    static VIDEO: OnceLock<Option<regex::Regex>> = OnceLock::new();
    static AUDIO: OnceLock<Option<regex::Regex>> = OnceLock::new();
    // Matches "Duration: 00:01:02.50, start: 0.0, bitrate: 1234 kb/s" → h, m, s, centiseconds, bitrate;
    // a WAV file has no start
    let input = cached(
        &INPUT,
        r"(?i)Duration: (\d{2}):(\d{2}):(\d{2})\.(\d{2})(?:,.+?start: \d+\.\d+)?,.+?bitrate: (\d+) kb/s",
    )?
    .captures(output)?;
    let num = |i: usize| {
        input
            .get(i)
            .and_then(|m| parse_int_prefix(m.as_str()))
            .and_then(|n| u64::try_from(n).ok())
    };
    // Hours and minutes to seconds, then milliseconds; centiseconds are ×10 (all fields are two digits: no overflow)
    let seconds = (num(1)?.saturating_mul(60).saturating_add(num(2)?))
        .saturating_mul(60)
        .saturating_add(num(3)?);
    let duration_ms = seconds
        .saturating_mul(1000)
        .saturating_add(num(4)?.saturating_mul(10));
    let mut info = MediaInfo {
        duration_ms,
        bitrate_kbps: num(5)?,
        ..MediaInfo::default()
    };

    // Matches "Stream #0:0: Video: h264 (…), …, 1920x1080 …, 30 fps" → codec, width, height, fps;
    // FFmpeg 5+ adds a stream id ("#0:0[0x1](und)"), and a codec without a profile has no bracket ("vp8, yuv420p(tv), 64x48")
    let video_re = cached(
        &VIDEO,
        r"(?i)Stream #\d+:\d+(?:\[\w+\])?(?:\(.+?\))?: Video: ([^ ,(]+).*?, (\d+)x(\d+)\b.*?, (\d+(?:\.\d+)?) fps",
    );
    // Streams without a video line (audio-only files) leave the video fields empty
    if let Some(video) = video_re.and_then(|re| re.captures(output)) {
        info.video_codec = video.get(1).map(|m| m.as_str().to_owned());
        info.width = video
            .get(2)
            .and_then(|m| parse_int_prefix(m.as_str()))
            .and_then(|n| u32::try_from(n).ok());
        info.height = video
            .get(3)
            .and_then(|m| parse_int_prefix(m.as_str()))
            .and_then(|n| u32::try_from(n).ok());
        info.fps = video.get(4).and_then(|m| parse_float_prefix(m.as_str()));
    }
    // Matches "Stream #0:1: Audio: aac (LC)," → codec (with or without the stream id)
    let audio_re = cached(
        &AUDIO,
        r"(?i)Stream #\d+:\d+(?:\[\w+\])?(?:\(.+?\))?: Audio: (.+?)(?: \(|,)",
    );
    info.audio_codec = audio_re
        .and_then(|re| re.captures(output))
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_owned());
    Some(info)
}

/// The name of a sound track that has no title: nobody said what is in it.
pub const MIXED_TRACK: &str = "mixed";

/// The names of the sound tracks `ffmpeg -i file` lists, in their order: their titles, each of them once.
pub fn audio_track_names(output: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut lines = output.lines().map(str::trim_start).peekable();
    // Each track, with the lines about it below
    while let Some(line) = lines.next() {
        // Only sound tracks
        if !(line.starts_with("Stream #") && line.contains(": Audio: ")) {
            continue;
        }
        let mut title = None;
        // The lines up to the next stream describe this one
        while let Some(detail) = lines.next_if(|line| !line.starts_with("Stream #")) {
            // `title           : system`
            let value = detail.split_once(':').filter(|(key, _)| key.trim() == "title");
            title = title.or(value.map(|(_, value)| value.trim()));
        }
        let title = title.filter(|title| !title.is_empty()).unwrap_or(MIXED_TRACK);
        let twins = names.iter().filter(|name| {
            let rest = name.strip_prefix(title).map(|rest| rest.trim_start_matches(' '));
            rest.is_some_and(|rest| rest.is_empty() || rest.parse::<u32>().is_ok())
        });
        // A name that is taken gets a number
        names.push(match twins.count() {
            0 => title.to_owned(),
            taken => format!("{title} {}", taken + 1),
        });
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FFmpeg names no start for a WAV or AAC file. Covers: [F-RL-TL-07]
    #[test]
    fn a_file_without_a_start_has_a_length() {
        let info = parse_media_info("  Duration: 00:00:04.00, bitrate: 705 kb/s\n").unwrap();
        assert_eq!((info.duration_ms, info.bitrate_kbps), (4000, 705));
    }

    /// Some codecs have no profile, so no bracket follows their name: VP8 in a WebM file and FFV1 (lines of FFmpeg 9). Covers: [F-RL-LK-01]
    #[test]
    fn a_codec_without_a_profile_is_read() {
        let head = "  Duration: 00:00:01.00, start: 0.000000, bitrate: 9 kb/s\n  Stream #0:0: Video: ";
        // What FFmpeg printed, the name and the size
        for (line, codec, size) in [
            (
                "vp8, yuv420p(tv, progressive), 64x48, SAR 1:1 DAR 4:3, 25 fps, 25 tbr, 1k tbn",
                "vp8",
                (64, 48),
            ),
            (
                "ffv1, gray(pc, progressive), 320x180, SAR 1:1 DAR 16:9, 25 fps, 25 tbr, 1k tbn",
                "ffv1",
                (320, 180),
            ),
        ] {
            let info = parse_media_info(&format!("{head}{line}")).unwrap();
            assert_eq!(info.video_codec.as_deref(), Some(codec));
            assert_eq!(
                (info.width, info.height, info.fps),
                (Some(size.0), Some(size.1), Some(25.0))
            );
        }
    }

    /// Covers: [F-RL-EX-08]
    #[test]
    fn every_sound_track_is_counted() {
        let log = "  Stream #0:0: Video: h264, 500x300, 30 fps\n  Stream #0:1: Audio: aac (LC), 48000 Hz\n      title : a: Audio: b\n\
                   \x20 Stream #0:2(eng): Audio: aac (LC), 48000 Hz";
        assert_eq!(audio_track_names(log), ["a: Audio: b", MIXED_TRACK]);
        assert!(audio_track_names("").is_empty());
        // Without titles every name is still its own
        let twins = "Stream #0:1: Audio: aac\n  Stream #0:2: Audio: aac";
        assert_eq!(audio_track_names(twins), [MIXED_TRACK, "mixed 2"]);
    }

    /// A picture size directly before the frame rate keeps all its digits (a recording written by the Studio).
    /// Covers: [F-RL-AP-07]
    #[test]
    fn a_size_without_an_aspect_ratio_is_read_whole() {
        let info = parse_media_info(
            "  Duration: 00:00:06.03, start: 0.000000, bitrate: 12 kb/s\n\
             \x20 Stream #0:0: Video: h264 (Main), yuv420p(tv, progressive), 500x300, 30 fps, 30 tbr, 1k tbn",
        )
        .unwrap();
        assert_eq!(
            (info.width, info.height, info.fps),
            (Some(500), Some(300), Some(30.0))
        );
    }

    fn expected(duration_ms: u64, bitrate_kbps: u64, w: u32, h: u32, fps: f64) -> MediaInfo {
        MediaInfo {
            duration_ms,
            bitrate_kbps,
            video_codec: Some("h264".to_owned()),
            width: Some(w),
            height: Some(h),
            fps: Some(fps),
            audio_codec: Some("aac".to_owned()),
        }
    }

    /// Covers: [F-REC-23]
    #[test]
    fn parses_media_info() {
        // Ported: parsers.test.ts "version and media info › parses media info"
        let out = [
            "  Duration: 00:01:02.50, start: 0.000000, bitrate: 1200 kb/s",
            "  Stream #0:0(und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv), 1920x1080 [SAR 1:1 DAR 16:9], 1100 kb/s, 30 fps, 30 tbr",
            "  Stream #0:1(und): Audio: aac (LC) (mp4a / 0x6134706D), 44100 Hz, stereo, fltp, 96 kb/s",
        ]
        .join("\n");
        assert_eq!(
            parse_media_info(&out),
            Some(expected(62500, 1200, 1920, 1080, 30.0))
        );
        assert_eq!(parse_media_info("Invalid data"), None);
    }

    /// Covers: [F-REC-23]
    #[test]
    fn parses_media_info_with_the_stream_ids_of_ffmpeg_5() {
        // Ported: parsers.test.ts "parses media info with the stream ids of FFmpeg 5+"
        let out = [
            "  Duration: 00:00:12.00, start: 0.000000, bitrate: 85 kb/s",
            "  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(progressive), 64x48 [SAR 1:1 DAR 4:3], 16 kb/s, 10 fps, 10 tbr, 10240 tbn (default)",
            "  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 44100 Hz, mono, fltp, 69 kb/s (default)",
        ]
        .join("\n");
        assert_eq!(parse_media_info(&out), Some(expected(12000, 85, 64, 48, 10.0)));
    }

    /// Covers: [F-REC-23]
    #[test]
    fn audio_only_and_empty_inputs() {
        // Edge: no video stream leaves the video fields empty; empty text is not media
        let out =
            "  Duration: 00:00:01.05, start: 0.0, bitrate: 128 kb/s\n  Stream #0:0: Audio: mp3, 44100 Hz";
        let info = parse_media_info(out);
        assert_eq!(info.as_ref().map(|i| i.duration_ms), Some(1050));
        assert_eq!(info.as_ref().and_then(|i| i.width), None);
        assert_eq!(info.and_then(|i| i.audio_codec), Some("mp3".to_owned()));
        assert_eq!(parse_media_info(""), None);
    }
}
