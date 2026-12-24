//! What a screen recording will do, decided before FFmpeg starts: the effective codec options, the frame rate, the
//! rectangle (inside the screens, even sized), the intermediate files of pause and two-pass encoding, and why a
//! recording cannot start.
//!
//! Ported from: `$TS features/recording/plan.ts`.

use std::collections::HashSet;
use sx_contracts::os::Os;
use sx_ffmpeg::FfmpegOptions;
use sx_ffmpeg::codecs::{
    is_animated_image, is_even_size_required_for, is_source_selected, output_extension, to_even_size,
};
use sx_geometry::{Physical, Rect};

/// GIF or video output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordingOutput {
    /// A video file.
    Video,
    /// An animated GIF.
    Gif,
    /// The raw files of a Studio recording (X19).
    Studio,
}

/// The capture settings the plan reads.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanCapture {
    /// `ScreenRecordFPS`.
    pub screen_record_fps: u32,
    /// `GIFFPS`.
    pub gif_fps: u32,
    /// `ScreenRecordTwoPassEncoding`.
    pub two_pass_encoding: bool,
    /// `ScreenRecordRequireHardwareEncoder`.
    pub require_hardware_encoder: bool,
    /// `ScreenRecordVideoBitrate` in kbit/s.
    pub video_bitrate: f64,
    /// `ScreenRecordStartDelayEnabled`.
    pub start_delay_enabled: bool,
    /// `ScreenRecordStartDelay` in seconds.
    pub start_delay: f64,
    /// `ScreenRecordFixedDuration`.
    pub fixed_duration: bool,
    /// `ScreenRecordDuration` in seconds.
    pub duration: f64,
}

/// Everything the plan needs.
#[derive(Clone, Debug)]
pub struct PlanInput {
    /// GIF or video.
    pub output: RecordingOutput,
    /// The capture settings.
    pub capture: PlanCapture,
    /// The encoder options.
    pub options: FfmpegOptions,
    /// The OS.
    pub platform: Os,
    /// Encoders this FFmpeg reports (`-encoders`); `None` = unknown (every hardware encoder counts as absent).
    pub encoders: Option<HashSet<String>>,
    /// The rectangle to record, physical pixels.
    pub rect: Rect<Physical>,
    /// The union of the screens: the rectangle is cut to it.
    pub virtual_screen: Rect<Physical>,
}

/// Why a recording cannot start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanProblem {
    /// Both sources are none.
    NoSource,
    /// The region is empty.
    EmptyRegion,
}

impl PlanProblem {
    /// The original's message.
    pub fn text(self) -> &'static str {
        // One message per problem
        match self {
            Self::NoSource => "The video and audio source both can't be None.",
            Self::EmptyRegion => "There is nothing to record: the region is empty.",
        }
    }
}

/// The decided recording.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordingPlan {
    /// Effective encoder options.
    pub options: FfmpegOptions,
    /// Frames per second.
    pub fps: u32,
    /// Record a lossless MP4 first and encode it afterwards.
    pub two_pass: bool,
    /// The rectangle to record.
    pub rect: Rect<Physical>,
    /// Extension of the recorded file (mp4 for the lossless intermediate).
    pub extension: String,
    /// Extension of the final file.
    pub final_extension: String,
    /// Start delay in seconds.
    pub start_delay_seconds: f64,
    /// Seconds, 0 = until stopped.
    pub duration_seconds: f64,
    /// A hardware encoder was required but none is available, so x264 is used.
    pub hardware_fallback: bool,
    /// Audio-only recording.
    pub audio_only: bool,
}

/// Hardware H.264 encoders to try per OS, best first.
pub fn hardware_encoders(platform: Os) -> &'static [&'static str] {
    // One list per OS
    match platform {
        Os::Windows => &["h264_nvenc", "h264_amf", "h264_qsv"],
        Os::Macos => &["h264_videotoolbox"],
        Os::Linux => &["h264_nvenc", "h264_qsv"],
    }
}

/// Puts the bitrate setting into the field of the hardware family that was picked.
fn with_bitrate(mut options: FfmpegOptions, codec: &str, kbps: f64) -> FfmpegOptions {
    // Each hardware family has its own bitrate field
    match codec {
        "h264_nvenc" => options.nvenc_bitrate = kbps,
        "h264_amf" => options.amf_bitrate = kbps,
        "h264_qsv" => options.qsv_bitrate = kbps,
        _ => {}
    }
    options
}

/// Decides the recording, or says why it cannot start.
pub fn plan_recording(input: &PlanInput) -> Result<RecordingPlan, PlanProblem> {
    let capture = &input.capture;
    let mut options = input.options.clone();
    // 1. GIF output forces the gif codec; the animated codecs are always two-pass
    if input.output == RecordingOutput::Gif {
        options.video_codec = "gif".to_owned();
    }
    let studio = input.output == RecordingOutput::Studio;
    // The Studio edits the picture frame by frame: an animated image becomes a video, sounds come as tracks
    if studio {
        options.audio_source = String::new();
        // The other codecs all fit into the container
        if is_animated_image(&options.video_codec) {
            options.video_codec = "libx264".to_owned();
        }
    }
    let two_pass = !studio && (capture.two_pass_encoding || is_animated_image(&options.video_codec));
    // GIF has its own frame rate
    let fps = if input.output == RecordingOutput::Gif {
        capture.gif_fps
    } else {
        capture.screen_record_fps
    };
    // 2. Something must be recorded: a video source or an audio source
    // Nothing selected means nothing to record
    if !is_source_selected(&options.audio_source, &options.video_source, &options.video_codec) {
        return Err(PlanProblem::NoSource);
    }
    let mut hardware_fallback = false;
    // 3. Only x264 video that is not two-pass is replaced by a hardware encoder; a missing one falls back to x264
    if capture.require_hardware_encoder
        && !options.video_source.is_empty()
        && options.video_codec == "libx264"
        && !two_pass
    {
        let found = hardware_encoders(input.platform)
            .iter()
            .find(|e| input.encoders.as_ref().is_some_and(|set| set.contains(**e)));
        // No encoder available: keep x264 and tell the caller
        match found {
            None => hardware_fallback = true,
            Some(encoder) => {
                options.video_codec = (*encoder).to_owned();
                options = with_bitrate(options, encoder, capture.video_bitrate);
            }
        }
    }
    // 4. The rectangle: inside the screens; audio-only recordings have no picture to size
    let audio_only = options.video_source.is_empty();
    let mut rect = input.rect.intersect(&input.virtual_screen);
    // Even sizes for the codecs that need them
    if is_even_size_required_for(&options.video_codec) {
        let (w, h) = to_even_size(rect.width as i32, rect.height as i32);
        rect = Rect::new(rect.x, rect.y, f64::from(w), f64::from(h));
    }
    // A picture recording needs something to record
    if !audio_only && (rect.width <= 0.0 || rect.height <= 0.0) {
        // Nothing left of the region
        return Err(PlanProblem::EmptyRegion);
    }
    let extension = output_extension(
        &options.video_source,
        &options.audio_source,
        &options.video_codec,
        &options.audio_codec,
    );
    // Matroska keeps what was written when the recording is interrupted
    let final_extension = if studio { "mkv" } else { extension }.to_owned();
    Ok(RecordingPlan {
        // The intermediate of a two-pass recording is always mp4
        extension: if two_pass {
            "mp4".to_owned()
        } else {
            final_extension.clone()
        },
        final_extension,
        options,
        fps,
        two_pass,
        rect,
        // The delay and the duration count only when enabled
        start_delay_seconds: if capture.start_delay_enabled {
            capture.start_delay
        } else {
            0.0
        },
        // Zero means until stopped
        duration_seconds: if capture.fixed_duration {
            capture.duration
        } else {
            0.0
        },
        hardware_fallback,
        audio_only,
    })
}

/// Splits a path into stem and extension (the dot must be in the last path element).
fn split_extension(path: &str) -> (&str, &str) {
    let last_separator = path.rfind(['/', '\\']);
    // A dot counts only after the last separator
    match path.rfind('.') {
        Some(dot) if last_separator.is_none_or(|s| dot > s) => path.split_at(dot),
        _ => (path, ""),
    }
}

/// Where a segment lives (pause ends a segment; a resume starts the next): `.partN` before the extension.
pub fn segment_path(output_path: &str, index: u32) -> String {
    let (stem, ext) = split_extension(output_path);
    format!("{stem}.part{index}{ext}")
}

/// The joined file keeps the output's extension too, since FFmpeg picks the container by it.
pub fn joined_path(output_path: &str) -> String {
    let (stem, ext) = split_extension(output_path);
    format!("{stem}.joined{ext}")
}

/// The lines of the concat demuxer's list file; quotes in paths are escaped.
pub fn concat_list(segments: &[String]) -> String {
    let lines: Vec<String> = segments
        .iter()
        .map(|p| format!("file '{}'", p.replace('\'', "'\\''")))
        .collect();
    lines.join("\n")
}

/// Like [`concat_list`], and segment `n` ends after `ends_ms[n]` milliseconds, however long its file is.
pub fn concat_list_until(segments: &[String], ends_ms: &[f64]) -> String {
    let mut lines = Vec::new();
    // Every file, and its end when that is known
    for (index, segment) in segments.iter().enumerate() {
        lines.push(concat_list(std::slice::from_ref(segment)));
        lines.extend(
            ends_ms
                .get(index)
                .map(|ms| format!("outpoint {:.3}", ms / 1000.0)),
        );
    }
    lines.join("\n")
}

/// FFmpeg argv that joins the segments without re-encoding.
pub fn concat_args(list_file: &str, output: &str) -> Vec<String> {
    [
        "-hide_banner",
        "-f",
        "concat",
        "-safe",
        "0",
        "-i",
        list_file,
        "-c",
        "copy",
        "-y",
        output,
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capture() -> PlanCapture {
        PlanCapture {
            screen_record_fps: 30,
            gif_fps: 15,
            two_pass_encoding: false,
            require_hardware_encoder: false,
            video_bitrate: 4000.0,
            start_delay_enabled: false,
            start_delay: 0.0,
            fixed_duration: false,
            duration: 0.0,
        }
    }

    fn options() -> FfmpegOptions {
        FfmpegOptions {
            video_source: "screen-capture-recorder".into(),
            audio_source: String::new(),
            video_codec: "libx264".into(),
            ..FfmpegOptions::default()
        }
    }

    fn base() -> PlanInput {
        PlanInput {
            output: RecordingOutput::Video,
            capture: capture(),
            options: options(),
            platform: Os::Linux,
            encoders: None,
            rect: Rect::new(10.0, 10.0, 101.0, 51.0),
            virtual_screen: Rect::new(0.0, 0.0, 1920.0, 1080.0),
        }
    }

    fn plan(input: PlanInput) -> RecordingPlan {
        plan_recording(&input).unwrap_or_else(|p| panic!("unexpected problem {p:?}"))
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect<Physical> {
        Rect::new(x, y, w, h)
    }

    fn encoders(names: &[&str]) -> Option<HashSet<String>> {
        Some(names.iter().map(|n| (*n).to_owned()).collect())
    }

    /// Covers: [F-REC-03]
    #[test]
    fn cuts_the_rectangle_to_the_screens_and_to_even_size() {
        // Ported: plan.test.ts "cuts the rectangle to the screens and to even size; animated codecs keep odd sizes"
        assert_eq!(plan(base()).rect, rect(10.0, 10.0, 100.0, 50.0));
        let edge = PlanInput {
            rect: rect(1900.0, 1000.0, 100.0, 100.0),
            ..base()
        };
        assert_eq!(plan(edge).rect, rect(1900.0, 1000.0, 20.0, 80.0));
        let gif = PlanInput {
            output: RecordingOutput::Gif,
            ..base()
        };
        assert_eq!(plan(gif).rect, rect(10.0, 10.0, 101.0, 51.0));
    }

    /// Covers: [F-REC-02], [F-REC-11], [FS-11-03]
    #[test]
    fn gif_forces_the_codec_frame_rate_and_two_pass() {
        // Ported: plan.test.ts "GIF forces the gif codec, the GIF frame rate and two-pass with an mp4 intermediate"
        let c = PlanCapture {
            gif_fps: 12,
            screen_record_fps: 30,
            ..capture()
        };
        let gif = plan(PlanInput {
            output: RecordingOutput::Gif,
            capture: c,
            ..base()
        });
        assert_eq!(
            (gif.options.video_codec.as_str(), gif.fps, gif.two_pass),
            ("gif", 12, true)
        );
        assert_eq!(
            (gif.extension.as_str(), gif.final_extension.as_str()),
            ("mp4", "gif")
        );
        let video = plan(PlanInput {
            capture: PlanCapture {
                screen_record_fps: 24,
                ..capture()
            },
            ..base()
        });
        assert_eq!(
            (video.fps, video.two_pass, video.extension.as_str()),
            (24, false, "mp4")
        );
        let webp = FfmpegOptions {
            video_codec: "libwebp".into(),
            ..options()
        };
        assert!(
            plan(PlanInput {
                options: webp,
                ..base()
            })
            .two_pass
        );
        let vp9 = FfmpegOptions {
            video_codec: "libvpx_vp9".into(),
            ..options()
        };
        let two = PlanInput {
            capture: PlanCapture {
                two_pass_encoding: true,
                ..capture()
            },
            options: vp9,
            ..base()
        };
        let p = plan(two);
        assert_eq!(
            (p.extension.as_str(), p.final_extension.as_str()),
            ("mp4", "webm")
        );
    }

    /// Covers: [F-REC-07]
    #[test]
    fn reads_the_delay_and_duration_only_when_enabled() {
        // Both switches on, then both off with the same values
        let on = PlanCapture {
            start_delay_enabled: true,
            start_delay: 3.0,
            fixed_duration: true,
            duration: 20.0,
            ..capture()
        };
        let p = plan(PlanInput {
            capture: on.clone(),
            ..base()
        });
        assert_eq!((p.start_delay_seconds, p.duration_seconds), (3.0, 20.0));
        let off = PlanCapture {
            start_delay_enabled: false,
            fixed_duration: false,
            ..on
        };
        let p = plan(PlanInput {
            capture: off,
            ..base()
        });
        assert_eq!((p.start_delay_seconds, p.duration_seconds), (0.0, 0.0));
    }

    /// Covers: [F-REC-25], [FS-11-05], [FS-11-07]
    #[test]
    fn reports_the_problems_and_audio_only_needs_no_region() {
        // No source, a region off screen, and an audio-only recording with an empty region
        let none = FfmpegOptions {
            video_source: String::new(),
            audio_source: String::new(),
            ..options()
        };
        assert_eq!(
            plan_recording(&PlanInput {
                options: none,
                ..base()
            })
            .err(),
            Some(PlanProblem::NoSource)
        );
        let outside = PlanInput {
            rect: rect(5000.0, 5000.0, 10.0, 10.0),
            ..base()
        };
        assert_eq!(plan_recording(&outside).err(), Some(PlanProblem::EmptyRegion));
        let audio = FfmpegOptions {
            video_source: String::new(),
            audio_source: "default".into(),
            audio_codec: "libopus".into(),
            ..options()
        };
        let p = plan(PlanInput {
            options: audio,
            rect: rect(5000.0, 5000.0, 0.0, 0.0),
            ..base()
        });
        assert_eq!((p.audio_only, p.extension.as_str()), (true, "opus"));
        assert!(PlanProblem::NoSource.text().contains("can't be None"));
    }

    /// Covers: [F-REC-20], [FS-11-12]
    #[test]
    fn the_hardware_setting_picks_the_first_available_encoder_or_falls_back() {
        // Ported: plan.test.ts "the hardware-encoder setting picks the first available H.264 encoder of the OS"
        let hw = PlanCapture {
            require_hardware_encoder: true,
            video_bitrate: 8000.0,
            ..capture()
        };
        let win = |enc| PlanInput {
            capture: hw.clone(),
            platform: Os::Windows,
            encoders: enc,
            ..base()
        };
        let nv = plan(win(encoders(&["h264_amf", "h264_nvenc"])));
        assert_eq!(
            (
                nv.options.video_codec.as_str(),
                nv.options.nvenc_bitrate,
                nv.hardware_fallback
            ),
            ("h264_nvenc", 8000.0, false)
        );
        assert_eq!(plan(win(encoders(&["h264_amf"]))).options.amf_bitrate, 8000.0);
        let mac = PlanInput {
            capture: hw.clone(),
            platform: Os::Macos,
            encoders: encoders(&["h264_videotoolbox"]),
            ..base()
        };
        assert_eq!(plan(mac).options.video_codec, "h264_videotoolbox");
        let none = plan(win(encoders(&[])));
        assert_eq!(
            (none.options.video_codec.as_str(), none.hardware_fallback),
            ("libx264", true)
        );
        // Unknown encoder list counts as none available
        assert!(plan(win(None)).hardware_fallback);
        // Setting off, or two-pass: not replaced
        let off = PlanInput {
            platform: Os::Windows,
            encoders: encoders(&["h264_nvenc"]),
            ..base()
        };
        assert_eq!(plan(off).options.video_codec, "libx264");
        let two = PlanCapture {
            two_pass_encoding: true,
            ..hw
        };
        let two = PlanInput {
            capture: two,
            platform: Os::Windows,
            encoders: encoders(&["h264_nvenc"]),
            ..base()
        };
        assert_eq!(plan(two).options.video_codec, "libx264");
    }

    /// Covers: [F-REC-08]
    #[test]
    fn segment_names_keep_the_extension_and_the_concat_list_escapes_quotes() {
        // Ported: plan.test.ts "segment names keep the output's extension; the concat list escapes quotes"
        assert_eq!(segment_path("/out/a.mp4", 0), "/out/a.part0.mp4");
        assert_eq!(segment_path("/out/a.mp4", 2), "/out/a.part2.mp4");
        assert_eq!(segment_path("/out.d/a", 1), "/out.d/a.part1");
        assert_eq!(joined_path("/out/a.mp4"), "/out/a.joined.mp4");
        assert_eq!(joined_path("/o.d/a"), "/o.d/a.joined");
        // Windows separators count too
        assert_eq!(segment_path("C:\\o.d\\a", 1), "C:\\o.d\\a.part1");
        assert_eq!(
            concat_list(&["/o/a.part0.mp4".into(), "/o/it's.mp4".into()]),
            "file '/o/a.part0.mp4'\nfile '/o/it'\\''s.mp4'"
        );
        let args = concat_args("/l.txt", "/o.mp4");
        assert_eq!(
            args[args.len() - 6..],
            ["-i", "/l.txt", "-c", "copy", "-y", "/o.mp4"]
        );
    }
}
