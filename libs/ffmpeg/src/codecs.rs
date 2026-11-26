//! Codec tables and source rules.
//!
//! Original: `FFmpegOptions.Extension`, `IsAnimatedImage`, `IsEvenSizeRequired`.
//! Ported from: `$TS packages/core/src/formats/ffmpeg/codecs.ts` and `domain/rules/video.ts`.

use sx_contracts::os::Os;

/// Codecs that write an animated image (no audio, any size).
pub const ANIMATED_IMAGE_CODECS: [&str; 3] = ["gif", "libwebp", "apng"];

/// HEVC encoders: they need the `hvc1` tag for Apple players.
pub const HEVC_CODECS: [&str; 4] = ["libx265", "hevc_nvenc", "hevc_amf", "hevc_qsv"];

/// Whether the codec writes an animated image.
pub fn is_animated_image(video_codec: &str) -> bool {
    ANIMATED_IMAGE_CODECS.contains(&video_codec)
}

/// Original: `IsEvenSizeRequired = !IsAnimatedImage`.
pub fn is_even_size_required_for(video_codec: &str) -> bool {
    !is_animated_image(video_codec)
}

/// A video source is selected when its name is not empty.
pub fn is_video_source_selected(video_source: &str) -> bool {
    !video_source.is_empty()
}

/// Audio is used when set and either there is no video or the video codec is not an animated image.
pub fn is_audio_source_selected(audio_source: &str, video_source: &str, video_codec: &str) -> bool {
    !audio_source.is_empty() && (!is_video_source_selected(video_source) || !is_animated_image(video_codec))
}

/// Any usable source: video, or audio that is not dropped by an animated image codec.
pub fn is_source_selected(audio_source: &str, video_source: &str, video_codec: &str) -> bool {
    is_video_source_selected(video_source)
        || is_audio_source_selected(audio_source, video_source, video_codec)
}

/// Container of a video codec.
fn video_extension(video_codec: &str) -> &'static str {
    match video_codec {
        "libvpx" | "libvpx_vp9" => "webm",
        "libxvid" => "avi",
        "gif" => "gif",
        "libwebp" => "webp",
        "apng" => "apng",
        // x264/x265 and the hardware encoders (and anything unknown) use mp4
        _ => "mp4",
    }
}

/// Container of an audio-only codec.
fn audio_extension(audio_codec: &str) -> &'static str {
    match audio_codec {
        "libopus" => "opus",
        "libvorbis" => "ogg",
        "libmp3lame" => "mp3",
        "libvoaacenc" => "m4a",
        // Unknown audio codecs fall back to mp4 like the table in `$TS`
        _ => "mp4",
    }
}

/// Output extension (flow 11 §3.1): by video codec when a video source is set, else by audio codec (audio-only), else mp4.
pub fn output_extension(
    video_source: &str,
    audio_source: &str,
    video_codec: &str,
    audio_codec: &str,
) -> &'static str {
    // A video source decides the container by video codec
    if !video_source.is_empty() {
        return video_extension(video_codec);
    }
    // Audio-only recording uses the audio codec's container
    if !audio_source.is_empty() {
        return audio_extension(audio_codec);
    }
    "mp4"
}

/// The `-c:v` name: the enum member `libvpx_vp9` is spelled `libvpx-vp9` by FFmpeg.
pub fn ffmpeg_codec_name(codec: &str) -> &str {
    // The VP9 encoder is named libvpx-vp9 on the command line
    if codec == "libvpx_vp9" {
        "libvpx-vp9"
    } else {
        codec
    }
}

/// Rounds dimensions down to even numbers (never grows past the captured area).
pub fn to_even_size(width: i32, height: i32) -> (i32, i32) {
    (width - (width % 2), height - (height % 2))
}

/// `Path.ChangeExtension` for either separator style.
pub fn change_extension(path: &str, ext: &str) -> String {
    // The extension starts at the last dot that is after the last separator
    let sep = path.rfind(['/', '\\']);
    let dot = path.rfind('.').filter(|dot| sep.is_none_or(|sep| *dot > sep));
    let stem = dot.and_then(|dot| path.get(..dot)).unwrap_or(path);
    // A leading dot is dropped so ".mp4" and "mp4" give the same extension
    format!("{stem}.{}", ext.strip_prefix('.').unwrap_or(ext))
}

/// Maps a stored video source (older versions, other OSes) to this OS's capture device.
pub fn resolve_video_source(source: &str, os: Os) -> String {
    let lower = source.to_lowercase();
    // 1. "None" and empty mean no video
    if lower.is_empty() || lower == "none" {
        return String::new();
    }
    // 2. The old "GDI grab" label becomes the platform's screen device
    if lower == "gdi grab" {
        return screen_device(os).to_owned();
    }
    // 3. Windows keeps every device name as stored
    if os == Os::Windows {
        return source.to_owned();
    }
    // gdigrab / ddagrab / screen-capture-recorder exist only on Windows
    if matches!(lower.as_str(), "gdigrab" | "ddagrab" | "screen-capture-recorder") {
        return screen_device(os).to_owned();
    }
    source.to_owned()
}

/// The screen-capture device of an OS.
fn screen_device(os: Os) -> &'static str {
    match os {
        Os::Windows => "gdigrab",
        Os::Macos => "avfoundation",
        Os::Linux => "x11grab",
    }
}

/// Maps a stored audio source to this OS (`virtual-audio-capturer` is a Windows DirectShow device).
pub fn resolve_audio_source(source: &str, os: Os) -> String {
    let lower = source.to_lowercase();
    // "None" and empty mean no audio
    if lower.is_empty() || lower == "none" {
        return String::new();
    }
    // System audio is a loopback/monitor device elsewhere (P6-06a), so the Windows device is dropped
    if lower == "virtual-audio-capturer" && os != Os::Windows {
        return String::new();
    }
    source.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [FS-11]
    #[test]
    fn makes_sizes_even_except_for_animated_images() {
        // Ported: args.test.ts "makes sizes even except for animated images"
        assert_eq!(to_even_size(801, 601), (800, 600));
        assert!(!is_even_size_required_for("libwebp"));
        assert!(is_even_size_required_for("libx265"));
    }

    /// Covers: [FS-11]
    #[test]
    fn video_codec_decides_the_extension() {
        // Ported: args.test.ts "extensions and audio-only" (video rows; Original: FFmpegOptions.Extension)
        let rows = [
            ("libx264", "mp4"),
            ("libx265", "mp4"),
            ("h264_nvenc", "mp4"),
            ("hevc_nvenc", "mp4"),
            ("h264_amf", "mp4"),
            ("hevc_amf", "mp4"),
            ("h264_qsv", "mp4"),
            ("hevc_qsv", "mp4"),
            ("libvpx", "webm"),
            ("libvpx_vp9", "webm"),
            ("libxvid", "avi"),
            ("gif", "gif"),
            ("libwebp", "webp"),
            ("apng", "apng"),
        ];
        // One row per codec
        for (codec, ext) in rows {
            assert_eq!(
                output_extension("gdigrab", "", codec, "libvoaacenc"),
                ext,
                "{codec}"
            );
        }
    }

    /// Covers: [F-REC-25] [FS-11-07]
    #[test]
    fn audio_only_uses_the_audio_codec_container_else_mp4() {
        // Ported: args.test.ts "[F-REC-25][FS-11-07] audio-only %s → .%s" and "falls back to mp4"
        for (codec, ext) in [
            ("libvoaacenc", "m4a"),
            ("libopus", "opus"),
            ("libvorbis", "ogg"),
            ("libmp3lame", "mp3"),
        ] {
            assert_eq!(output_extension("", "Mic", "libx264", codec), ext, "{codec}");
        }
        assert_eq!(output_extension("", "", "libx264", "libopus"), "mp4");
    }

    /// Covers: [FS-11]
    #[test]
    fn animated_images_ignore_the_audio_source() {
        // Ported: args.test.ts "animated images ignore the audio source"
        assert!(!is_audio_source_selected("Mic", "gdigrab", "gif"));
        assert!(is_audio_source_selected("Mic", "", "gif"));
        assert!(is_source_selected("", "gdigrab", "gif"));
        assert!(!is_source_selected("", "", "libx264"));
    }

    /// Covers: [FS-11]
    #[test]
    fn change_extension_handles_both_separators_and_dots_in_folders() {
        // Ported: args.test.ts "changeExtension handles both separators and dots in folders"
        assert_eq!(change_extension("C:\\a.b\\clip", "mp4"), "C:\\a.b\\clip.mp4");
        assert_eq!(change_extension("/a/clip.old.mkv", "webm"), "/a/clip.old.webm");
        // Edge: a leading dot on the extension, and no separator at all
        assert_eq!(change_extension("clip.mp4", ".gif"), "clip.gif");
        assert_eq!(change_extension("clip", "gif"), "clip.gif");
    }

    /// Covers: [FS-11]
    #[test]
    fn legacy_source_ids_map_to_the_platform_device() {
        // Ported: args.test.ts "macOS maps legacy Windows source ids to avfoundation and drops virtual-audio-capturer"
        assert_eq!(resolve_video_source("GDI grab", Os::Linux), "x11grab");
        assert_eq!(resolve_video_source("None", Os::Windows), "");
        assert_eq!(resolve_video_source("gdigrab", Os::Macos), "avfoundation");
        assert_eq!(
            resolve_video_source("Integrated Camera", Os::Macos),
            "Integrated Camera"
        );
        assert_eq!(resolve_audio_source("virtual-audio-capturer", Os::Linux), "");
        assert_eq!(
            resolve_audio_source("virtual-audio-capturer", Os::Windows),
            "virtual-audio-capturer"
        );
        assert_eq!(ffmpeg_codec_name("libvpx_vp9"), "libvpx-vp9");
    }
}
