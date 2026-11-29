//! The screen recording options window's rules: the choices of every combo box with their texts, which settings
//! panel a codec shows, the numeric ranges, the source lists per OS and the command preview. The window only draws
//! these and writes the chosen values.
//!
//! Original: `FFmpegOptionsWindow` code-behind (S-REC-03). Ported from: `$TS features/recording/options-model.ts`.

use crate::devices::DeviceCatalog;
use std::collections::HashSet;
use sx_contracts::os::Os;
use sx_ffmpeg::codecs::{is_animated_image, output_extension};
use sx_ffmpeg::recording::{AvfoundationSource, DdagrabSource};
use sx_ffmpeg::{CaptureRect, FfmpegOptions, PlatformSources, RecordingArgsInput, build_recording_args};

/// One entry of a fixed combo box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The stored value.
    pub value: &'static str,
    /// The text shown.
    pub label: &'static str,
}

/// Builds a fixed list from `(value, label)` pairs.
const fn choice(value: &'static str, label: &'static str) -> Choice {
    Choice { value, label }
}

/// Which settings panel a video codec shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodecPanel {
    /// x264 and x265 options.
    X264,
    /// VP8 and VP9 options.
    Vpx,
    /// Xvid options.
    Xvid,
    /// NVENC options.
    Nvenc,
    /// AMF options.
    Amf,
    /// Quick Sync options.
    Qsv,
    /// GIF options.
    Gif,
    /// No codec options.
    None,
}

/// A video codec row of the combo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoCodecInfo {
    /// The stored value.
    pub value: &'static str,
    /// The summary under the combo.
    pub title: &'static str,
    /// The hint under the combo.
    pub hint: &'static str,
    /// The panel it shows.
    pub panel: CodecPanel,
    /// The encoder name FFmpeg must list for a hardware choice to be offered; `None` for software and image codecs.
    pub encoder: Option<&'static str>,
}

/// A software or image row (no encoder to look for).
const fn soft(
    value: &'static str,
    title: &'static str,
    hint: &'static str,
    panel: CodecPanel,
) -> VideoCodecInfo {
    VideoCodecInfo {
        value,
        title,
        hint,
        panel,
        encoder: None,
    }
}

/// A hardware row: offered only when FFmpeg lists the encoder named like the value.
const fn hard(
    value: &'static str,
    title: &'static str,
    hint: &'static str,
    panel: CodecPanel,
) -> VideoCodecInfo {
    VideoCodecInfo {
        value,
        title,
        hint,
        panel,
        encoder: Some(value),
    }
}

/// The summary and hint under the encoder combo, in the combo's order.
pub const VIDEO_CODECS: [VideoCodecInfo; 14] = [
    soft(
        "libx264",
        "H.264 software encoding",
        "The best default for broad playback compatibility.",
        CodecPanel::X264,
    ),
    soft(
        "libx265",
        "H.265 software encoding",
        "Smaller files than H.264, with slower encoding and less playback support.",
        CodecPanel::X264,
    ),
    soft(
        "libvpx",
        "VP8 software encoding",
        "Creates WebM files for web-focused workflows.",
        CodecPanel::Vpx,
    ),
    soft(
        "libvpx_vp9",
        "VP9 software encoding",
        "Efficient WebM output with higher CPU usage.",
        CodecPanel::Vpx,
    ),
    soft(
        "libxvid",
        "MPEG-4 / Xvid",
        "A legacy encoder for AVI compatibility.",
        CodecPanel::Xvid,
    ),
    hard(
        "h264_nvenc",
        "H.264 NVIDIA encoding",
        "Uses a supported NVIDIA GPU to reduce CPU usage.",
        CodecPanel::Nvenc,
    ),
    hard(
        "hevc_nvenc",
        "HEVC NVIDIA encoding",
        "Efficient GPU encoding with more limited playback compatibility.",
        CodecPanel::Nvenc,
    ),
    hard(
        "h264_amf",
        "H.264 AMD encoding",
        "Uses a supported AMD GPU to reduce CPU usage.",
        CodecPanel::Amf,
    ),
    hard(
        "hevc_amf",
        "HEVC AMD encoding",
        "Efficient GPU encoding with more limited playback compatibility.",
        CodecPanel::Amf,
    ),
    hard(
        "h264_qsv",
        "H.264 Intel Quick Sync",
        "Uses supported Intel graphics hardware to reduce CPU usage.",
        CodecPanel::Qsv,
    ),
    hard(
        "hevc_qsv",
        "HEVC Intel Quick Sync",
        "Efficient Intel hardware encoding with more limited playback compatibility.",
        CodecPanel::Qsv,
    ),
    soft(
        "gif",
        "Animated GIF",
        "Widely supported, but produces larger files and does not include audio.",
        CodecPanel::Gif,
    ),
    soft(
        "libwebp",
        "Animated WebP",
        "Compact animated images with no audio track.",
        CodecPanel::None,
    ),
    soft(
        "apng",
        "Animated PNG",
        "High-quality animation with large files and no audio track.",
        CodecPanel::None,
    ),
];

/// The codecs the combo offers: hardware rows only when this FFmpeg lists the encoder (the stored codec always stays
/// visible).
pub fn available_video_codecs(encoders: Option<&HashSet<String>>, current: &str) -> Vec<VideoCodecInfo> {
    VIDEO_CODECS
        .iter()
        .filter(|codec| match codec.encoder {
            // Software and image codecs are always offered
            None => true,
            // A hardware row shows when it is the stored one or FFmpeg lists its encoder
            Some(encoder) => codec.value == current || encoders.is_some_and(|set| set.contains(encoder)),
        })
        .copied()
        .collect()
}

/// A codec value that is not in the table shows as plain "Video encoding" (the default case of the original).
const UNKNOWN_CODEC: VideoCodecInfo = soft("", "Video encoding", "", CodecPanel::None);

/// The info of a codec value; an unknown stored value falls back to [`UNKNOWN_CODEC`] with its own value.
pub fn video_codec_info(value: &str) -> VideoCodecInfo {
    VIDEO_CODECS
        .iter()
        .find(|c| c.value == value)
        .copied()
        .unwrap_or(UNKNOWN_CODEC)
}

/// The audio codec combo.
pub const AUDIO_CODECS: [Choice; 4] = [
    choice("libvoaacenc", "AAC"),
    choice("libopus", "Opus"),
    choice("libvorbis", "Vorbis"),
    choice("libmp3lame", "MP3"),
];

/// Which settings panel an audio codec shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioPanel {
    /// AAC bitrate.
    Aac,
    /// Opus bitrate.
    Opus,
    /// Vorbis quality.
    Vorbis,
    /// MP3 quality.
    Mp3,
}

/// The audio panel of a codec; anything unknown shows the AAC panel.
pub fn audio_panel(codec: &str) -> AudioPanel {
    match codec {
        "libopus" => AudioPanel::Opus,
        "libvorbis" => AudioPanel::Vorbis,
        "libmp3lame" => AudioPanel::Mp3,
        // AAC is the default of the original
        _ => AudioPanel::Aac,
    }
}

/// The x264/x265 preset combo.
pub const X264_PRESETS: [Choice; 10] = [
    choice("ultrafast", "Ultra fast"),
    choice("superfast", "Super fast"),
    choice("veryfast", "Very fast"),
    choice("faster", "Faster"),
    choice("fast", "Fast"),
    choice("medium", "Medium"),
    choice("slow", "Slow"),
    choice("slower", "Slower"),
    choice("veryslow", "Very slow"),
    choice("placebo", "Placebo"),
];

/// Presets slower than "fast" can drop frames while recording (the warning under the combo).
pub fn is_slow_x264_preset(preset: &str) -> bool {
    ["medium", "slow", "slower", "veryslow", "placebo"].contains(&preset)
}

/// The GIF palette statistics combo.
pub const GIF_STATS_MODES: [Choice; 3] = [
    choice("full", "Full frame"),
    choice("diff", "Changed regions only"),
    choice("single", "Each frame separately"),
];

/// The GIF dither combo.
pub const GIF_DITHERS: [Choice; 9] = [
    choice("none", "None"),
    choice("bayer", "bayer"),
    choice("heckbert", "heckbert"),
    choice("floyd_steinberg", "floyd_steinberg"),
    choice("sierra2", "sierra2"),
    choice("sierra2_4a", "sierra2_4a"),
    choice("sierra3", "sierra3"),
    choice("burkes", "burkes"),
    choice("atkinson", "atkinson"),
];

/// The Bayer scale only matters for the bayer dither.
pub fn uses_bayer_scale(dither: &str) -> bool {
    dither == "bayer"
}

/// The NVENC preset combo.
pub const NVENC_PRESETS: [Choice; 7] = [
    choice("p1", "Fastest (lowest quality)"),
    choice("p2", "Faster (lower quality)"),
    choice("p3", "Fast (low quality)"),
    choice("p4", "Medium (medium quality)"),
    choice("p5", "Slow (good quality)"),
    choice("p6", "Slower (better quality)"),
    choice("p7", "Slowest (best quality)"),
];

/// The NVENC tune combo.
pub const NVENC_TUNES: [Choice; 4] = [
    choice("hq", "High quality"),
    choice("ll", "Low latency"),
    choice("ull", "Ultra low latency"),
    choice("lossless", "Lossless"),
];

/// The AMF usage combo.
pub const AMF_USAGES: [Choice; 6] = [
    choice("transcoding", "Generic transcoding"),
    choice("ultralowlatency", "Ultra low latency transcoding"),
    choice("lowlatency", "Low latency transcoding"),
    choice("webcam", "Webcam"),
    choice("high_quality", "High quality transcoding"),
    choice("lowlatency_high_quality", "Low latency, high quality transcoding"),
];

/// The AMF quality combo.
pub const AMF_QUALITIES: [Choice; 3] = [
    choice("speed", "Prefer speed"),
    choice("balanced", "Balanced"),
    choice("quality", "Prefer quality"),
];

/// The Quick Sync preset combo.
pub const QSV_PRESETS: [Choice; 7] = [
    choice("veryfast", "Very fast"),
    choice("faster", "Faster"),
    choice("fast", "Fast"),
    choice("medium", "Medium"),
    choice("slow", "Slow"),
    choice("slower", "Slower"),
    choice("veryslow", "Very slow"),
];

/// AAC bitrates: `Enumerable.Range(2, 9) * 32` of the original.
pub fn aac_bitrates() -> Vec<u32> {
    (2..11).map(|i| i * 32).collect()
}

/// Opus bitrates: `Enumerable.Range(1, 16) * 32`.
pub fn opus_bitrates() -> Vec<u32> {
    (1..17).map(|i| i * 32).collect()
}

/// Vorbis qualities: `Enumerable.Range(0, 11)`.
pub fn vorbis_qualities() -> Vec<u32> {
    (0..11).collect()
}

/// MP3 qualities: `Enumerable.Range(0, 10)` reversed (9 is the lowest quality).
pub fn mp3_qualities() -> Vec<u32> {
    (0..10).rev().collect()
}

/// The number boxes with a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionRange {
    /// x264 constant rate factor.
    Crf,
    /// Bitrate in kbit/s.
    Bitrate,
    /// Xvid quality scale.
    Xvid,
    /// Bayer scale of the GIF dither.
    Bayer,
}

impl OptionRange {
    /// The smallest and largest value of the box.
    pub const fn bounds(self) -> (f64, f64) {
        match self {
            OptionRange::Crf => (0.0, 51.0),
            OptionRange::Bitrate => (100.0, 100_000.0),
            OptionRange::Xvid => (1.0, 31.0),
            OptionRange::Bayer => (0.0, 5.0),
        }
    }
}

/// Keeps a number inside its range (fraction cut off); a broken value counts as the minimum.
pub fn clamp_option(kind: OptionRange, value: f64) -> f64 {
    let (min, max) = kind.bounds();
    // NaN and infinities are broken values
    if !value.is_finite() {
        return min;
    }
    value.trunc().clamp(min, max)
}

/// A combo of numbers shows the stored value when it is in the list, else the default (`SelectNumberOrDefault`).
pub fn number_or_default(list: &[u32], value: u32, fallback: u32) -> u32 {
    // Only a listed value can be shown
    if list.contains(&value) { value } else { fallback }
}

/// The audio tab's warning: animated image formats carry no audio.
pub fn is_audio_unavailable(video_codec: &str) -> bool {
    is_animated_image(video_codec)
}

/// One entry of a source combo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceChoice {
    /// The stored value.
    pub value: String,
    /// The text shown.
    pub label: String,
}

fn source(value: &str, label: &str) -> SourceChoice {
    SourceChoice {
        value: value.to_owned(),
        label: label.to_owned(),
    }
}

/// The video source combo: None, the platform's screen grabbers and the cameras the OS reports.
pub fn video_source_choices(platform: Os, catalog: Option<&DeviceCatalog>) -> Vec<SourceChoice> {
    let mut list = vec![source("", "None")];
    // Each OS has its own screen grabbers
    match platform {
        Os::Windows => {
            list.push(source("gdigrab", "Desktop capture (GDI)"));
            list.push(source("ddagrab", "Desktop capture (Desktop Duplication API)"));
        }
        Os::Macos => list.push(source("avfoundation", "Screen capture (AVFoundation)")),
        Os::Linux => list.push(source("x11grab", "Screen capture (X11)")),
    }
    // Then the cameras
    if let Some(catalog) = catalog {
        list.extend(catalog.cameras.iter().map(|d| source(&d.id, &d.name)));
    }
    list
}

/// The audio source combo: None, then microphones and system-audio sources.
pub fn audio_source_choices(catalog: Option<&DeviceCatalog>) -> Vec<SourceChoice> {
    // "None" first, then microphones, then loopback sources (the original's order)
    let mut list = vec![source("", "None")];
    // Without a catalog only "None" is offered
    if let Some(catalog) = catalog {
        list.extend(catalog.microphones.iter().map(|d| source(&d.id, &d.name)));
        list.extend(catalog.system_audio.iter().map(|d| source(&d.id, &d.name)));
    }
    list
}

/// A stored source that the lists lack stays selectable (opening the window never silently changes the setting).
pub fn with_stored_choice(mut list: Vec<SourceChoice>, stored: &str) -> Vec<SourceChoice> {
    // An empty stored value is "None", already listed; a listed one matches without regard to case
    let known = stored.is_empty()
        || list
            .iter()
            .any(|c| c.value.to_lowercase() == stored.to_lowercase());
    // Append the stored value so the combo can still show it
    if !known {
        list.push(source(stored, stored));
    }
    list
}

/// The state of the device search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceStatus {
    /// The listing runs.
    Looking,
    /// FFmpeg could not list.
    Failed,
    /// The listing finished with this many devices.
    Found(usize),
}

/// The status line under the source combos (`RefreshSourcesAsync`).
pub fn device_status_text(status: DeviceStatus) -> String {
    match status {
        DeviceStatus::Looking => "Looking for capture devices...".to_owned(),
        DeviceStatus::Failed => {
            "FFmpeg could not list the capture devices. Screen capture is still available.".to_owned()
        }
        DeviceStatus::Found(0) => "No capture devices found. Screen capture is ready.".to_owned(),
        DeviceStatus::Found(1) => "1 capture device found.".to_owned(),
        DeviceStatus::Found(count) => format!("{count} capture devices found."),
    }
}

/// Counts the devices that came with the catalog.
pub fn catalog_device_count(catalog: &DeviceCatalog) -> usize {
    catalog.cameras.len() + catalog.microphones.len() + catalog.system_audio.len()
}

/// Quotes an argument for display only when it has spaces or quotes (the real run never goes through a shell).
fn display_arg(arg: &str) -> String {
    // Whitespace or a quote needs quoting to stay one token on screen
    if arg.chars().any(|c| c.is_whitespace() || c == '"') {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_owned()
    }
}

/// The FFmpeg command the options would run, for the Advanced tab; empty when nothing would be recorded.
pub fn ffmpeg_command_preview(options: &FfmpegOptions, platform: Os) -> String {
    // A 1920x1080 area at the origin stands in for the real selection
    let area = CaptureRect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let extension = output_extension(
        &options.video_source,
        &options.audio_source,
        &options.video_codec,
        &options.audio_codec,
    );
    let input = RecordingArgsInput {
        options: options.clone(),
        platform,
        is_recording: true,
        is_lossless: false,
        input_path: None,
        output_path: format!("output.{extension}"),
        fps: 30.0,
        capture_area: area,
        draw_cursor: true,
        duration: None,
        sources: Some(PlatformSources {
            ddagrab: Some(DdagrabSource {
                output_index: 0,
                area,
            }),
            avfoundation: Some(AvfoundationSource {
                screen_index: 1,
                screen_origin: (0, 0),
            }),
            x11_display: Some(":0.0".to_owned()),
        }),
        extras: None,
    };
    // Both sources set to None: nothing would be recorded
    let Some(argv) = build_recording_args(&input) else {
        return String::new();
    };
    format!(
        "ffmpeg {}",
        argv.iter().map(|a| display_arg(a)).collect::<Vec<_>>().join(" ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::{DeviceListings, build_device_catalog};

    fn values(list: &[VideoCodecInfo]) -> Vec<&'static str> {
        list.iter().map(|c| c.value).collect()
    }

    fn set(items: &[&str]) -> HashSet<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    /// Covers: [F-REC-13], [S-REC-03]
    // Ported: options-model.test.ts "hardware encoders are offered only when this FFmpeg lists them"
    #[test]
    fn hardware_encoders_are_offered_only_when_listed_but_the_stored_codec_stays() {
        // Scenario: no list, an NVENC-only list, a stored AMD codec without AMD support
        assert!(!values(&available_video_codecs(None, "libx264")).contains(&"h264_nvenc"));
        assert!(
            values(&available_video_codecs(
                Some(&set(&["h264_nvenc", "libx264"])),
                "libx264"
            ))
            .contains(&"h264_nvenc")
        );
        assert!(
            !values(&available_video_codecs(Some(&set(&["h264_nvenc"])), "libx264")).contains(&"h264_amf")
        );
        assert!(values(&available_video_codecs(None, "h264_amf")).contains(&"h264_amf"));
        assert_eq!(
            values(&available_video_codecs(None, "libx264")),
            [
                "libx264",
                "libx265",
                "libvpx",
                "libvpx_vp9",
                "libxvid",
                "gif",
                "libwebp",
                "apng"
            ]
        );
    }

    /// Covers: [F-REC-13], [S-REC-03]
    // Ported: options-model.test.ts "each codec shows its own panel and text; unknown codecs fall back"
    #[test]
    fn each_codec_shows_its_own_panel_and_unknown_codecs_fall_back() {
        // Scenario: panels and hints from the original
        let panels: Vec<_> = ["libx264", "libvpx_vp9", "libxvid", "hevc_qsv", "gif", "apng"]
            .iter()
            .map(|c| video_codec_info(c).panel)
            .collect();
        assert_eq!(
            panels,
            [
                CodecPanel::X264,
                CodecPanel::Vpx,
                CodecPanel::Xvid,
                CodecPanel::Qsv,
                CodecPanel::Gif,
                CodecPanel::None
            ]
        );
        assert_eq!(
            video_codec_info("libx264").hint,
            "The best default for broad playback compatibility."
        );
        let unknown = video_codec_info("mystery");
        assert_eq!(
            (unknown.title, unknown.panel),
            ("Video encoding", CodecPanel::None)
        );
        assert_eq!(
            [
                audio_panel("libvoaacenc"),
                audio_panel("libopus"),
                audio_panel("libvorbis"),
                audio_panel("libmp3lame")
            ],
            [
                AudioPanel::Aac,
                AudioPanel::Opus,
                AudioPanel::Vorbis,
                AudioPanel::Mp3
            ]
        );
    }

    /// Covers: [F-REC-13], [S-REC-03]
    // Ported: options-model.test.ts "warns about slow presets and unavailable audio, and shows the Bayer scale only for bayer"
    #[test]
    fn warns_about_slow_presets_and_unavailable_audio_and_bayer_scale() {
        assert_eq!(
            [
                is_slow_x264_preset("fast"),
                is_slow_x264_preset("medium"),
                is_slow_x264_preset("placebo")
            ],
            [false, true, true]
        );
        assert_eq!(
            [is_audio_unavailable("gif"), is_audio_unavailable("libx264")],
            [true, false]
        );
        assert_eq!(
            [uses_bayer_scale("bayer"), uses_bayer_scale("sierra2_4a")],
            [true, false]
        );
    }

    /// Covers: [F-REC-13], [S-REC-03]
    // Ported: options-model.test.ts "number boxes clamp and the audio combos hold the original's lists"
    #[test]
    fn number_boxes_clamp_and_the_audio_lists_match_the_original() {
        let got = [
            clamp_option(OptionRange::Crf, 99.0),
            clamp_option(OptionRange::Crf, -1.0),
            clamp_option(OptionRange::Bitrate, 5.0),
            clamp_option(OptionRange::Bitrate, 1e9),
            clamp_option(OptionRange::Xvid, 0.0),
            clamp_option(OptionRange::Bayer, 7.0),
            clamp_option(OptionRange::Crf, f64::NAN),
        ];
        assert_eq!(got, [51.0, 0.0, 100.0, 100_000.0, 1.0, 5.0, 0.0]);
        // A fraction is cut off
        assert_eq!(clamp_option(OptionRange::Crf, 23.9), 23.0);
        let (aac, opus, vorbis, mp3) = (
            aac_bitrates(),
            opus_bitrates(),
            vorbis_qualities(),
            mp3_qualities(),
        );
        assert_eq!(
            (
                aac[0],
                aac.last().copied(),
                opus[0],
                opus.last().copied(),
                vorbis.len(),
                mp3[0],
                mp3.last().copied()
            ),
            (64, Some(320), 32, Some(512), 11, 9, Some(0))
        );
        assert_eq!(
            (
                number_or_default(&aac, 192, 128),
                number_or_default(&aac, 100, 128)
            ),
            (192, 128)
        );
    }

    /// Covers: [F-REC-13], [S-REC-03]
    // Ported: options-model.test.ts "builds the source lists per OS; a stored source the lists lack stays selectable"
    #[test]
    fn source_lists_per_os_and_a_stored_source_stays_selectable() {
        let listings = DeviceListings {
            dshow: Some("[dshow @ 0x1]  \"Cam\"  (video)\n[dshow @ 0x1]  \"Mic\" (audio)".into()),
            ..DeviceListings::default()
        };
        let win = build_device_catalog(Os::Windows, &listings);
        let value_of = |list: Vec<SourceChoice>| list.into_iter().map(|c| c.value).collect::<Vec<_>>();
        assert_eq!(
            value_of(video_source_choices(Os::Windows, Some(&win))),
            ["", "gdigrab", "ddagrab", "Cam"]
        );
        assert_eq!(
            value_of(video_source_choices(Os::Macos, None)),
            ["", "avfoundation"]
        );
        assert_eq!(value_of(video_source_choices(Os::Linux, None)), ["", "x11grab"]);
        assert_eq!(value_of(audio_source_choices(Some(&win))), ["", "Mic"]);
        let gone = with_stored_choice(audio_source_choices(Some(&win)), "Gone Mic");
        assert_eq!(gone.last(), Some(&source("Gone Mic", "Gone Mic")));
        // A case-insensitive match and the empty value add nothing
        assert_eq!(
            with_stored_choice(audio_source_choices(Some(&win)), "mic").len(),
            2
        );
        assert_eq!(with_stored_choice(audio_source_choices(Some(&win)), "").len(), 2);
    }

    /// Covers: [F-REC-13], [S-REC-03]
    // Ported: options-model.test.ts "describes the device search in the original's words"
    #[test]
    fn describes_the_device_search_in_the_originals_words() {
        // Scenario: each status
        assert_eq!(
            device_status_text(DeviceStatus::Looking),
            "Looking for capture devices..."
        );
        assert_eq!(
            device_status_text(DeviceStatus::Found(0)),
            "No capture devices found. Screen capture is ready."
        );
        assert_eq!(
            device_status_text(DeviceStatus::Found(1)),
            "1 capture device found."
        );
        assert_eq!(
            device_status_text(DeviceStatus::Found(3)),
            "3 capture devices found."
        );
        assert!(device_status_text(DeviceStatus::Failed).contains("could not list"));
        let linux = build_device_catalog(
            Os::Linux,
            &DeviceListings {
                pulse: Some("0\ta\n1\tb.monitor\n".into()),
                v4l2_nodes: vec!["/dev/video0".into()],
                ..DeviceListings::default()
            },
        );
        assert_eq!(catalog_device_count(&linux), 3);
    }

    /// Covers: [F-REC-13], [S-REC-03]
    // Ported: options-model.test.ts "previews the command the options would run"
    #[test]
    fn previews_the_command_the_options_would_run() {
        // Scenario: default Windows options, audio-only on Linux, nothing selected
        // Default options record the desktop with libx264 into mp4
        let options = FfmpegOptions::default();
        let win = ffmpeg_command_preview(&options, Os::Windows);
        assert!(win.starts_with("ffmpeg "), "{win}");
        assert!(win.contains("gdigrab"));
        assert!(win.contains("libx264"));
        assert!(win.ends_with("output.mp4"));
        let none = FfmpegOptions {
            video_source: String::new(),
            audio_source: String::new(),
            ..options.clone()
        };
        assert_eq!(ffmpeg_command_preview(&none, Os::Linux), "");
        let audio_only = FfmpegOptions {
            audio_source: "mic.monitor".into(),
            ..none
        };
        assert!(ffmpeg_command_preview(&audio_only, Os::Linux).contains("pulse"));
        // An argument with a space or a quote is quoted for display only
        assert_eq!(display_arg("a b"), "\"a b\"");
        assert_eq!(display_arg("a\"b"), "\"a\\\"b\"");
        assert_eq!(display_arg("plain"), "plain");
    }
}
