//! Recording and encoding argv.
//!
//! Original: `ScreenRecordingOptions.GetFFmpegArgs`. Windows inputs follow the original line by line; macOS and Linux
//! inputs are the documented avfoundation / x11grab / pulse equivalents (spike S3 to confirm on those systems).
//! Ported from: `$TS packages/core/src/formats/ffmpeg/recording-args.ts`.

use sx_contracts::os::Os;

use crate::builder::{ArgumentBuilder, split_user_args};
use crate::camera::{CameraOverlay, build_camera_overlay_filter};
use crate::codecs::{
    HEVC_CODECS, change_extension, ffmpeg_codec_name, is_animated_image, is_audio_source_selected,
    is_even_size_required_for, is_video_source_selected, output_extension, resolve_audio_source,
    resolve_video_source, to_even_size,
};
use crate::custom::fixed1;
use crate::gif::build_gif_palette_filter;
use crate::mix::{ExtraAudioInput, build_audio_mix_filter};
use crate::options::FfmpegOptions;

/// A rectangle in physical pixels of the virtual screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaptureRect {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

/// Windows `ddagrab`: the DXGI output index and the area inside that output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DdagrabSource {
    /// DXGI output index.
    pub output_index: i32,
    /// Area inside that output.
    pub area: CaptureRect,
}

/// macOS: the avfoundation screen device and the screen's origin for cropping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AvfoundationSource {
    /// Device index (e.g. 1 for "Capture screen 0").
    pub screen_index: i32,
    /// Origin of that screen in virtual-screen coordinates.
    pub screen_origin: (i32, i32),
}

/// Per-OS capture details that come from the platform layer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlatformSources {
    /// Windows `ddagrab` output.
    pub ddagrab: Option<DdagrabSource>,
    /// macOS screen device.
    pub avfoundation: Option<AvfoundationSource>,
    /// Linux X11 `DISPLAY`, e.g. `:0.0`.
    pub x11_display: Option<String>,
}

/// More inputs mixed into the recording: system audio, the microphone and a camera overlay (P6-06).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordingExtras {
    /// System audio first, then the microphone: the mix order.
    pub audio: Vec<ExtraAudioInput>,
    /// The camera drawn over the video.
    pub camera: Option<CameraOverlay>,
}

/// Everything `build_recording_args` needs.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordingArgsInput {
    /// Encoder options of the settings.
    pub options: FfmpegOptions,
    /// The OS whose capture inputs are used.
    pub platform: Os,
    /// True when capturing; false when transcoding an existing `input_path`.
    pub is_recording: bool,
    /// Lossless intermediate (editing before GIF/encode): x264 ultrafast, qp 0.
    pub is_lossless: bool,
    /// The file to transcode when not recording.
    pub input_path: Option<String>,
    /// Output path (its extension is replaced by the codec's).
    pub output_path: String,
    /// Frames per second.
    pub fps: f64,
    /// Physical pixels in virtual-screen coordinates.
    pub capture_area: CaptureRect,
    /// Draw the mouse cursor.
    pub draw_cursor: bool,
    /// Seconds; `None` or 0 = until stopped.
    pub duration: Option<f64>,
    /// Per-OS capture details.
    pub sources: Option<PlatformSources>,
    /// Extra audio and camera inputs.
    pub extras: Option<RecordingExtras>,
}

/// Adds `-f <device>` and the buffer options shared by device inputs.
fn input_device(b: &mut ArgumentBuilder, device: &str, audio: bool) {
    b.add(["-f", device]);
    // Max queued packets when reading from the device
    b.add(["-thread_queue_size", "1024"]);
    // Default real-time buffer is 3 MB; screen capture needs more
    b.add(["-rtbufsize", "256M"]);
    // Audio device buffer in ms (latency)
    b.add_if(audio, ["-audio_buffer_size", "80"]);
}

/// Adds the encoder options of the video codec (the original's switch table).
pub(crate) fn video_encoder_args(
    b: &mut ArgumentBuilder,
    o: &FfmpegOptions,
    is_recording: bool,
    lossless: bool,
) {
    // Lossless intermediate: x264 ultrafast with QP 0 so no quality is lost before the final encode
    if lossless {
        b.add(["-preset", "ultrafast", "-tune", "zerolatency", "-qp", "0"]);
        return;
    }
    let codec = o.video_codec.as_str();
    // Encoder options per codec, as in the original table
    match codec {
        // https://trac.ffmpeg.org/wiki/Encode/H.264 and /H.265
        "libx264" | "libx265" => {
            b.add(["-preset", &o.x264_preset]);
            b.add_if(is_recording, ["-tune", "zerolatency"]);
            // Bitrate mode or constant rate factor
            if o.x264_use_bitrate {
                b.add_pair("-b:v", format!("{}k", o.x264_bitrate));
            } else {
                b.add_pair("-crf", o.x264_crf);
            }
            // yuv420p is required or the video cannot stream in Chrome
            b.add(["-pix_fmt", "yuv420p"]);
            // Moves the index to the front so playback starts before the download finishes
            b.add(["-movflags", "+faststart"]);
        }
        // https://trac.ffmpeg.org/wiki/Encode/VP8 and /VP9
        "libvpx" | "libvpx_vp9" => {
            b.add_if(is_recording, ["-deadline", "realtime"]);
            b.add_pair("-b:v", format!("{}k", o.vpx_bitrate));
            b.add(["-pix_fmt", "yuv420p"]);
        }
        // https://trac.ffmpeg.org/wiki/Encode/MPEG-4
        "libxvid" => {
            b.add_pair("-qscale:v", o.xvid_qscale);
        }
        // https://trac.ffmpeg.org/wiki/HWAccelIntro#NVENC
        "h264_nvenc" | "hevc_nvenc" => {
            b.add(["-preset", &o.nvenc_preset, "-tune", &o.nvenc_tune]);
            b.add_pair("-b:v", format!("{}k", o.nvenc_bitrate));
            b.add(["-movflags", "+faststart"]);
        }
        "h264_amf" | "hevc_amf" => {
            b.add(["-usage", &o.amf_usage, "-quality", &o.amf_quality]);
            b.add_pair("-b:v", format!("{}k", o.amf_bitrate));
            b.add(["-pix_fmt", "yuv420p"]);
        }
        // https://trac.ffmpeg.org/wiki/Hardware/QuickSync
        "h264_qsv" | "hevc_qsv" => {
            b.add(["-preset", &o.qsv_preset]);
            b.add_pair("-b:v", format!("{}k", o.qsv_bitrate));
        }
        // https://www.ffmpeg.org/ffmpeg-codecs.html#libwebp
        "libwebp" => {
            b.add(["-lossless", "0", "-preset", "default", "-loop", "0"]);
        }
        "apng" => {
            b.add(["-f", "apng", "-plays", "0"]);
        }
        // gif and unknown codecs add no encoder options
        _ => {}
    }
    // Apple compatibility for HEVC in MP4 (https://trac.ffmpeg.org/wiki/Encode/H.265)
    b.add_if(HEVC_CODECS.contains(&codec), ["-tag:v", "hvc1"]);
}

/// Adds the encoder options of the audio codec.
pub(crate) fn audio_encoder_args(b: &mut ArgumentBuilder, o: &FfmpegOptions) {
    // One argument set per audio codec
    match o.audio_codec.as_str() {
        // http://trac.ffmpeg.org/wiki/Encode/AAC; -ac 2 is required: surround sources (7.1) make the AAC encoder fail -ac 2 is required: surround sources (7.1) make the AAC encoder fail
        "libvoaacenc" => {
            b.add(["-c:a", "aac", "-ac", "2"]);
            b.add_pair("-b:a", format!("{}k", o.aac_bitrate));
        }
        "libopus" => {
            b.add(["-c:a", "libopus"]);
            b.add_pair("-b:a", format!("{}k", o.opus_bitrate));
        }
        "libvorbis" => {
            b.add(["-c:a", "libvorbis"]);
            b.add_pair("-qscale:a", o.vorbis_qscale);
        }
        "libmp3lame" => {
            b.add(["-c:a", "libmp3lame"]);
            b.add_pair("-qscale:a", o.mp3_qscale);
        }
        // Unknown audio codecs add nothing, like the original's switch
        _ => {}
    }
}

/// Adds the capture inputs.
///
/// Returns the filter the captured video needs before encoding (avfoundation's crop). It is not written here: an
/// option placed between inputs belongs to the *next* input, so the caller adds it after every input.
pub(crate) fn capture_inputs(
    b: &mut ArgumentBuilder,
    i: &RecordingArgsInput,
    o: &FfmpegOptions,
    area: CaptureRect,
) -> Option<String> {
    let video_source = o.video_source.as_str();
    let audio_source = o.audio_source.as_str();
    let audio = is_audio_source_selected(audio_source, video_source, &o.video_codec);
    let fps = i.fps.to_string();
    // 1 enables the cursor in the grab filter
    let cursor = if i.draw_cursor { "1" } else { "0" };
    let lower = video_source.to_lowercase();
    // One branch per capture backend: gdigrab, ddagrab, avfoundation, x11grab, a DirectShow device, or audio only
    if i.platform == Os::Windows && lower == "gdigrab" {
        // Audio input comes first so FFmpeg numbers it as input 0 (matches the original)
        if audio {
            input_device(b, "dshow", true);
            b.add(["-i", &format!("audio={audio_source}")]);
        }
        // https://ffmpeg.org/ffmpeg-devices.html#gdigrab
        input_device(b, "gdigrab", false);
        b.add(["-framerate", &fps]);
        b.add_pair("-offset_x", area.x).add_pair("-offset_y", area.y);
        b.add_pair("-video_size", format!("{}x{}", area.width, area.height));
        b.add(["-draw_mouse", cursor, "-i", "desktop"]);
    } else if i.platform == Os::Windows && lower == "ddagrab" {
        // Audio first (dshow input 0), then the desktop capture
        if audio {
            input_device(b, "dshow", true);
            b.add(["-i", &format!("audio={audio_source}")]);
        }
        // DXGI output to capture; defaults to the first output with the requested area
        let dda = i
            .sources
            .as_ref()
            .and_then(|s| s.ddagrab)
            .unwrap_or(DdagrabSource {
                output_index: 0,
                area,
            });
        // NVENC and even-size codecs need an even-sized crop
        let a = if is_even_size_required_for(&o.video_codec) {
            let (width, height) = to_even_size(dda.area.width, dda.area.height);
            CaptureRect {
                width,
                height,
                ..dda.area
            }
        } else {
            dda.area
        };
        // https://ffmpeg.org/ffmpeg-filters.html#ddagrab
        let mut filter = format!(
            "ddagrab=output_idx={}:draw_mouse={}:framerate={fps}:offset_x={}:offset_y={}:video_size={}x{}:output_fmt=bgra",
            dda.output_index, i.draw_cursor, a.x, a.y, a.width, a.height
        );
        // NVENC encodes the GPU frame directly; every other encoder needs it downloaded
        if o.video_codec != "h264_nvenc" && o.video_codec != "hevc_nvenc" {
            filter.push_str(",hwdownload,format=bgra");
        }
        input_device(b, "lavfi", false);
        b.add(["-i", &filter]);
    } else if i.platform == Os::Macos && !video_source.is_empty() {
        let mac = i
            .sources
            .as_ref()
            .and_then(|s| s.avfoundation)
            .unwrap_or(AvfoundationSource {
                screen_index: 1,
                screen_origin: (0, 0),
            });
        // "screen:audio" device pair; "none" when no audio is recorded
        let audio_part = if audio && !audio_source.is_empty() {
            audio_source
        } else {
            "none"
        };
        b.add([
            "-f",
            "avfoundation",
            "-framerate",
            &fps,
            "-capture_cursor",
            cursor,
        ]);
        b.add(["-i", &format!("{}:{audio_part}", mac.screen_index)]);
        // avfoundation captures the whole screen: crop to the region (relative to that screen); the caller places it
        // after all inputs
        return Some(format!(
            "crop={}:{}:{}:{}",
            area.width,
            area.height,
            area.x.saturating_sub(mac.screen_origin.0),
            area.y.saturating_sub(mac.screen_origin.1)
        ));
    } else if i.platform == Os::Linux && !video_source.is_empty() {
        // PulseAudio first, with a deeper queue so audio is not dropped while x11grab starts
        if audio {
            b.add(["-f", "pulse", "-thread_queue_size", "1024", "-i", audio_source]);
        }
        let display = i
            .sources
            .as_ref()
            .and_then(|s| s.x11_display.as_deref())
            .unwrap_or(":0.0");
        b.add(["-f", "x11grab", "-framerate", &fps]);
        b.add_pair("-video_size", format!("{}x{}", area.width, area.height));
        b.add([
            "-draw_mouse",
            cursor,
            "-i",
            &format!("{display}+{},{}", area.x, area.y),
        ]);
    } else if !video_source.is_empty() {
        // Any other device name is a DirectShow device (Windows)
        input_device(b, "dshow", audio);
        // Audio-only input names the audio device alone
        let device = if audio {
            format!("video={video_source}:audio={audio_source}")
        } else {
            format!("video={video_source}")
        };
        b.add(["-framerate", &fps, "-i", &device]);
    } else if audio {
        // Audio-only recording, one input per OS
        match i.platform {
            Os::Windows => {
                input_device(b, "dshow", true);
                b.add(["-i", &format!("audio={audio_source}")]);
            }
            Os::Macos => {
                b.add(["-f", "avfoundation", "-i", &format!("none:{audio_source}")]);
            }
            Os::Linux => {
                b.add(["-f", "pulse", "-i", audio_source]);
            }
        }
    }
    // Every other backend captures exactly the region
    None
}

/// The area with even dimensions, for every codec except animated images.
pub(crate) fn even_area(i: &RecordingArgsInput) -> CaptureRect {
    // Animated images take any size
    if !is_even_size_required_for(&i.options.video_codec) {
        return i.capture_area;
    }
    let (width, height) = to_even_size(i.capture_area.width, i.capture_area.height);
    CaptureRect {
        width,
        height,
        ..i.capture_area
    }
}

/// The `-map` of the video stream: the camera overlay's output, the cropped capture, or the capture itself.
fn get_video_map(has_camera: bool, cropped: bool) -> &'static str {
    // The overlay is the last video step when a camera is recorded
    if has_camera {
        return "[vout]";
    }
    // A cropped capture comes out of the graph under its label
    if cropped { "[vcap]" } else { "0:v" }
}

/// Original: `GetFFmpegArgs`. Returns `None` when recording with no usable source.
pub fn build_recording_args(i: &RecordingArgsInput) -> Option<Vec<String>> {
    // 1. Map stored source names to this platform's devices
    let o = FfmpegOptions {
        video_source: resolve_video_source(&i.options.video_source, i.platform),
        audio_source: resolve_audio_source(&i.options.audio_source, i.platform),
        ..i.options.clone()
    };
    let video_selected = is_video_source_selected(&o.video_source);
    let audio_selected = is_audio_source_selected(&o.audio_source, &o.video_source, &o.video_codec);
    // Extra audio sources are recorded on their own when the capture has no source (animated images carry none)
    let no_extra: &[ExtraAudioInput] = &[];
    // Which extras apply decides the mix below
    let extra_audio = match &i.extras {
        Some(extras) if i.is_recording && !is_animated_image(&o.video_codec) => extras.audio.as_slice(),
        _ => no_extra,
    };
    // Recording with neither video nor audio has nothing to capture
    if i.is_recording && !video_selected && !audio_selected && extra_audio.is_empty() {
        return None;
    }
    // The capture input exists unless only the extras are recorded
    let has_main_input = !i.is_recording || video_selected || audio_selected;
    let input_path = i.input_path.clone().unwrap_or_default();

    // 1b. Encoding the lossless intermediate as a GIF uses the palette filter of the GIF options
    // (Original: ScreenRecorder.FFmpegEncodeAsGIF)
    if !i.is_recording && o.video_codec == "gif" {
        // The "single" stats mode builds a palette per frame, so paletteuse must read it as new each time
        let new_palette = if o.gif_stats_mode == "single" {
            ":new=1"
        } else {
            ""
        };
        let palette = format!(
            "{}{new_palette}",
            build_gif_palette_filter(&o.gif_stats_mode, &o.gif_dither, o.gif_bayer_scale)
        );
        let mut b = ArgumentBuilder::new();
        b.add([
            "-i",
            &input_path,
            "-lavfi",
            &palette,
            "-y",
            &change_extension(&i.output_path, "gif"),
        ]);
        // The GIF conversion is the whole command
        return Some(b.build());
    }

    // 2. Inputs: live devices when recording, the existing file when converting
    let mut b = ArgumentBuilder::new();
    let area = even_area(i);

    // The capture's own video filter (macOS crop), filled in by the capture inputs
    let mut video_filter: Option<String> = None;
    // Recording reads devices; converting reads the existing file
    if i.is_recording {
        // Only the extras are recorded: no capture input at all
        if has_main_input {
            video_filter = capture_inputs(&mut b, i, &o, area);
        }
    } else {
        b.add(["-i", &input_path]);
    }

    // 2b. Extra inputs follow the capture input, so their stream indexes are 1, 2, …; the camera needs a video
    let camera = match &i.extras {
        Some(extras) if i.is_recording && video_selected => extras.camera.as_ref(),
        _ => None,
    };
    let mut mix_inputs: Vec<(String, f64)> = Vec::new();
    // The capture's own audio joins the mix first
    if audio_selected {
        mix_inputs.push(("0:a".to_owned(), 1.0));
    }
    let mut next_input: usize = usize::from(has_main_input);
    // Each extra audio source becomes one input and one mix entry
    for extra in extra_audio {
        b.add(extra.input_args.iter());
        mix_inputs.push((format!("{next_input}:a"), extra.gain));
        next_input += 1;
    }
    let camera_label = format!("{next_input}:v");
    // The camera is the next input, after the audio sources
    if let Some(camera) = camera {
        b.add(camera.input_args.iter());
    }
    // The filter graph: the camera overlay and/or the audio mix; plain recordings have none
    let mut filters: Vec<String> = Vec::new();
    let mixed = !extra_audio.is_empty();
    // The crop joins the graph when there is one, so the camera sits on the cropped picture; -vf cannot be combined
    // with a stream that comes out of -filter_complex
    let in_graph = video_filter.is_some() && video_selected && (camera.is_some() || mixed);
    // The cropped capture is labelled for the overlay and the map
    if let (true, Some(filter)) = (in_graph, &video_filter) {
        filters.push(format!("[0:v]{filter}[vcap]"));
    }
    // The capture is a graph label when filters were applied, else the raw input
    let capture_label = if in_graph { "vcap" } else { "0:v" };
    // Overlay the camera on the capture
    if let Some(camera) = camera {
        filters.push(build_camera_overlay_filter(
            capture_label,
            &camera_label,
            area.width,
            camera,
        ));
    }
    // Mix the extra audio into one track
    if mixed {
        filters.push(build_audio_mix_filter(&mix_inputs));
    }
    let has_audio = audio_selected || mixed;

    // User args sit between inputs and encoder options, like the original
    b.add(split_user_args(&o.user_args));
    // Without a graph the crop is a plain output filter, written after every input so FFmpeg applies it to the output
    if let (false, Some(filter)) = (in_graph, &video_filter) {
        b.add(["-vf", filter]);
    }
    // With a graph every output stream is chosen explicitly: the overlaid video (or the plain one) and the mixed audio
    if !filters.is_empty() {
        b.add(["-filter_complex", &filters.join(";")]);
        // The video stream: the overlaid one with a camera, the cropped or plain capture without
        if video_selected {
            b.add(["-map", get_video_map(camera.is_some(), in_graph)]);
        }
        // The audio stream: the mix when extras exist, the capture's own otherwise
        if has_audio {
            b.add(["-map", if mixed { "[aout]" } else { "0:a" }]);
        }
    }

    // 3. Encoders: video (skipped for audio-only), then audio
    if video_selected {
        // apng is written by the muxer: no -c:v/-r for it, except in the lossless intermediate
        if i.is_lossless || o.video_codec != "apng" {
            b.add_pair(
                "-c:v",
                // The lossless intermediate uses plain x264
                if i.is_lossless {
                    "libx264"
                } else {
                    ffmpeg_codec_name(&o.video_codec)
                },
            );
            // Output frame rate
            b.add_pair("-r", i.fps);
        }
        video_encoder_args(&mut b, &o, i.is_recording, i.is_lossless);
    }
    // Audio encoder only when audio is recorded
    if has_audio {
        audio_encoder_args(&mut b, &o);
    }
    // 4. Optional duration limit, overwrite flag, output path with the extension of the chosen codec
    if let Some(seconds) = i.duration.filter(|d| *d > 0.0) {
        b.add_pair("-t", fixed1(seconds));
    }
    // Overwrite without asking
    b.add(["-y"]);
    // The lossless intermediate is an mp4; the final file takes the codec's extension
    let extension = if i.is_lossless {
        "mp4"
    } else {
        output_extension(&o.video_source, &o.audio_source, &o.video_codec, &o.audio_codec)
    };
    b.add([change_extension(&i.output_path, extension)]);
    Some(b.build())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{CameraOverlayPosition, CameraOverlayShape};

    const WIN_OUT: &str = "C:\\Users\\me\\My Videos\\clip.mp4";

    fn input(o: FfmpegOptions, platform: Os) -> RecordingArgsInput {
        RecordingArgsInput {
            options: o,
            platform,
            is_recording: true,
            is_lossless: false,
            input_path: None,
            output_path: WIN_OUT.into(),
            fps: 30.0,
            capture_area: CaptureRect {
                x: 10,
                y: 20,
                width: 801,
                height: 601,
            },
            draw_cursor: true,
            duration: None,
            sources: None,
            extras: None,
        }
    }

    fn opts(f: impl FnOnce(&mut FfmpegOptions)) -> FfmpegOptions {
        let mut o = FfmpegOptions::default();
        f(&mut o);
        o
    }

    fn rec(f: impl FnOnce(&mut FfmpegOptions)) -> Vec<String> {
        build_recording_args(&input(opts(f), Os::Windows)).unwrap_or_default()
    }

    fn has(args: &[String], seq: &[&str]) -> bool {
        args.windows(seq.len())
            .any(|w| w.iter().zip(seq).all(|(a, b)| a == b))
    }

    fn pos(args: &[String], s: &str) -> usize {
        args.iter().position(|a| a == s).unwrap()
    }

    /// Covers: [FS-11]
    #[test]
    fn builds_the_original_x264_command_line_as_argv() {
        // Ported: args.test.ts "builds the original x264 command line as argv"
        let args = rec(|_| {});
        assert_eq!(
            args,
            [
                "-f",
                "gdigrab",
                "-thread_queue_size",
                "1024",
                "-rtbufsize",
                "256M",
                "-framerate",
                "30",
                "-offset_x",
                "10",
                "-offset_y",
                "20",
                "-video_size",
                "800x600",
                "-draw_mouse",
                "1",
                "-i",
                "desktop",
                "-c:v",
                "libx264",
                "-r",
                "30",
                "-preset",
                "ultrafast",
                "-tune",
                "zerolatency",
                "-crf",
                "28",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                "-y",
                WIN_OUT
            ]
        );
    }

    /// Covers: [FS-11]
    #[test]
    fn never_splits_a_path_containing_spaces() {
        // Ported: args.test.ts "never splits a path containing spaces"
        let args = rec(|o| o.user_args = "-metadata title=\"My Clip\"".into());
        assert!(args.contains(&WIN_OUT.to_owned()));
        assert!(args.contains(&"title=My Clip".to_owned()));
        // No element may start with a quote: quotes are consumed by the tokenizer
        assert!(args.iter().all(|a| !a.starts_with('"')));
    }

    /// Covers: [FS-11]
    #[test]
    fn adds_dshow_audio_before_the_video_input() {
        // Ported: args.test.ts "adds dshow audio before the video input"
        let args = rec(|o| {
            o.audio_source = "Microphone (Realtek)".into();
            o.audio_codec = "libvoaacenc".into();
        });
        let audio_at = pos(&args, "audio=Microphone (Realtek)");
        assert!(audio_at > 0);
        let head = &args[..audio_at];
        let seq = [
            "-f",
            "dshow",
            "-thread_queue_size",
            "1024",
            "-rtbufsize",
            "256M",
            "-audio_buffer_size",
            "80",
        ];
        assert!(has(head, &seq));
        assert!(audio_at < pos(&args, "gdigrab"));
        assert!(has(&args, &["-c:a", "aac", "-ac", "2", "-b:a", "128k"]));
    }

    /// Covers: [FS-11]
    #[test]
    fn uses_a_plain_dshow_video_device_with_optional_combined_audio() {
        // Ported: args.test.ts "uses a plain dshow video device with optional combined audio"
        assert!(has(
            &rec(|o| o.video_source = "Integrated Camera".into()),
            &["-f", "dshow"]
        ));
        assert!(rec(|o| o.video_source = "Cam".into()).contains(&"video=Cam".to_owned()));
        let both = rec(|o| {
            o.video_source = "Cam".into();
            o.audio_source = "Mic".into();
        });
        assert!(both.contains(&"video=Cam:audio=Mic".to_owned()));
    }

    /// Covers: [FS-11]
    #[test]
    fn ddagrab_uses_lavfi_hwdownload_except_for_nvenc_and_even_size() {
        // Ported: args.test.ts "ddagrab: lavfi input, hwdownload except for NVENC, even size"
        // A 801x601 area on output 1 shows the even-size rounding
        let sources = PlatformSources {
            ddagrab: Some(DdagrabSource {
                output_index: 1,
                area: CaptureRect {
                    x: 5,
                    y: 7,
                    width: 801,
                    height: 601,
                },
            }),
            ..PlatformSources::default()
        };
        // Run once per codec; returns all args plus the ddagrab filter (the value after "-i")
        let run = |codec: &str| {
            let mut i = input(
                opts(|o| {
                    o.video_source = "ddagrab".into();
                    o.video_codec = codec.into();
                }),
                Os::Windows,
            );
            i.sources = Some(sources.clone());
            let args = build_recording_args(&i).unwrap();
            let at = pos(&args, "-i");
            (args.clone(), args[at + 1].clone())
        };
        let (args, filter) = run("libx264");
        assert_eq!(
            filter,
            "ddagrab=output_idx=1:draw_mouse=true:framerate=30:offset_x=5:offset_y=7:video_size=800x600:output_fmt=bgra,hwdownload,format=bgra"
        );
        assert!(has(&args, &["-f", "lavfi"]));
        let (_, nv) = run("h264_nvenc");
        assert_eq!(
            nv,
            "ddagrab=output_idx=1:draw_mouse=true:framerate=30:offset_x=5:offset_y=7:video_size=800x600:output_fmt=bgra"
        );
    }

    /// Covers: [FS-11]
    #[test]
    fn sizes_are_even_except_for_animated_images() {
        // Ported: args.test.ts "makes sizes even except for animated images"
        assert!(rec(|_| {}).contains(&"800x600".to_owned()));
        assert!(rec(|o| o.video_codec = "gif".into()).contains(&"801x601".to_owned()));
    }

    /// Covers: [FS-11]
    #[test]
    fn cursor_flag_duration_and_lossless_intermediates() {
        // Ported: args.test.ts "cursor flag, duration and lossless intermediates"
        let mut i = input(FfmpegOptions::default(), Os::Windows);
        i.draw_cursor = false;
        assert!(has(&build_recording_args(&i).unwrap(), &["-draw_mouse", "0"]));
        i.duration = Some(12.34);
        assert!(has(&build_recording_args(&i).unwrap(), &["-t", "12.3"]));
        // Boundary: zero duration means until stopped
        i.duration = Some(0.0);
        assert!(!build_recording_args(&i).unwrap().contains(&"-t".to_owned()));
        let mut lossless = input(opts(|o| o.video_codec = "libvpx".into()), Os::Windows);
        lossless.is_lossless = true;
        lossless.output_path = "/tmp/a.webm".into();
        let args = build_recording_args(&lossless).unwrap();
        let seq = [
            "-c:v",
            "libx264",
            "-r",
            "30",
            "-preset",
            "ultrafast",
            "-tune",
            "zerolatency",
            "-qp",
            "0",
        ];
        assert!(has(&args, &seq));
        assert_eq!(args.last().unwrap(), "/tmp/a.mp4");
    }

    /// Covers: [FS-11]
    #[test]
    fn returns_none_when_recording_without_any_source() {
        // Ported: args.test.ts "returns undefined when recording without any source"
        let none = opts(|o| {
            o.video_source.clear();
            o.audio_source.clear();
        });
        assert_eq!(build_recording_args(&input(none, Os::Windows)), None);
    }

    /// Covers: [FS-11]
    #[test]
    fn transcodes_an_existing_file_without_tune_or_realtime_deadline() {
        // Ported: args.test.ts "transcodes an existing file (not recording) …"
        let mut i = input(opts(|o| o.video_codec = "libvpx_vp9".into()), Os::Windows);
        i.is_recording = false;
        i.input_path = Some("C:\\in put.mp4".into());
        i.fps = 25.0;
        let args = build_recording_args(&i).unwrap();
        assert_eq!(args[..2], ["-i", "C:\\in put.mp4"]);
        assert!(!args.contains(&"-deadline".to_owned()));
        assert!(has(&args, &["-c:v", "libvpx-vp9"]));
    }

    /// Covers: [FS-11]
    #[test]
    fn video_codec_tables() {
        // Ported: args.test.ts "video codecs (Original: switch in GetFFmpegArgs) [FS-11]" (13 rows)
        let rows: [(&str, &[&str]); 13] = [
            (
                "libx264",
                &[
                    "-preset",
                    "ultrafast",
                    "-tune",
                    "zerolatency",
                    "-crf",
                    "28",
                    "-pix_fmt",
                    "yuv420p",
                    "-movflags",
                    "+faststart",
                ],
            ),
            (
                "libx265",
                &[
                    "-preset",
                    "ultrafast",
                    "-tune",
                    "zerolatency",
                    "-crf",
                    "28",
                    "-pix_fmt",
                    "yuv420p",
                    "-movflags",
                    "+faststart",
                    "-tag:v",
                    "hvc1",
                ],
            ),
            (
                "libvpx",
                &["-deadline", "realtime", "-b:v", "3000k", "-pix_fmt", "yuv420p"],
            ),
            (
                "libvpx_vp9",
                &["-deadline", "realtime", "-b:v", "3000k", "-pix_fmt", "yuv420p"],
            ),
            ("libxvid", &["-qscale:v", "10"]),
            (
                "h264_nvenc",
                &[
                    "-preset",
                    "p4",
                    "-tune",
                    "ll",
                    "-b:v",
                    "3000k",
                    "-movflags",
                    "+faststart",
                ],
            ),
            (
                "hevc_nvenc",
                &[
                    "-preset",
                    "p4",
                    "-tune",
                    "ll",
                    "-b:v",
                    "3000k",
                    "-movflags",
                    "+faststart",
                    "-tag:v",
                    "hvc1",
                ],
            ),
            (
                "h264_amf",
                &[
                    "-usage",
                    "lowlatency",
                    "-quality",
                    "speed",
                    "-b:v",
                    "3000k",
                    "-pix_fmt",
                    "yuv420p",
                ],
            ),
            (
                "hevc_amf",
                &[
                    "-usage",
                    "lowlatency",
                    "-quality",
                    "speed",
                    "-b:v",
                    "3000k",
                    "-pix_fmt",
                    "yuv420p",
                    "-tag:v",
                    "hvc1",
                ],
            ),
            ("h264_qsv", &["-preset", "fast", "-b:v", "3000k"]),
            (
                "hevc_qsv",
                &["-preset", "fast", "-b:v", "3000k", "-tag:v", "hvc1"],
            ),
            ("libwebp", &["-lossless", "0", "-preset", "default", "-loop", "0"]),
            ("gif", &[]),
        ];
        // Per codec: expected encoder options
        for (codec, expected) in rows {
            let args = rec(|o| o.video_codec = codec.into());
            // The encoder options sit between "-r <fps>" and "-y"
            let encoder = &args[pos(&args, "-r") + 2..pos(&args, "-y")];
            assert_eq!(encoder, expected, "{codec}");
        }
    }

    /// Covers: [FS-11]
    #[test]
    fn apng_has_no_codec_flag_and_x264_bitrate_replaces_crf() {
        // Ported: args.test.ts "apng has no -c:v/-r …", "x264 bitrate mode replaces CRF", "maps libvpx_vp9 to libvpx-vp9"
        let apng = rec(|o| o.video_codec = "apng".into());
        assert!(!apng.contains(&"-c:v".to_owned()));
        assert!(has(&apng, &["-f", "apng", "-plays", "0"]));
        let br = rec(|o| {
            o.x264_use_bitrate = true;
            o.x264_bitrate = 5000.0;
        });
        assert!(br.contains(&"5000k".to_owned()));
        assert!(!br.contains(&"-crf".to_owned()));
    }

    /// Covers: [F-REC-25] [FS-11-07]
    #[test]
    fn audio_only_argv_per_codec() {
        // Ported: args.test.ts "audio-only argv for %s"
        let rows: [(&str, &[&str], &str); 4] = [
            ("libvoaacenc", &["-c:a", "aac", "-ac", "2", "-b:a", "128k"], "m4a"),
            ("libopus", &["-c:a", "libopus", "-b:a", "128k"], "opus"),
            ("libvorbis", &["-c:a", "libvorbis", "-qscale:a", "3"], "ogg"),
            ("libmp3lame", &["-c:a", "libmp3lame", "-qscale:a", "4"], "mp3"),
        ];
        // Per codec: encoder args and container extension
        for (codec, enc, ext) in rows {
            let mut i = input(
                opts(|o| {
                    o.video_source.clear();
                    o.audio_source = "Mic".into();
                    o.audio_codec = codec.into();
                }),
                Os::Windows,
            );
            i.output_path = "/tmp/voice.mp4".into();
            let mut expected: Vec<String> = [
                "-f",
                "dshow",
                "-thread_queue_size",
                "1024",
                "-rtbufsize",
                "256M",
                "-audio_buffer_size",
                "80",
                "-i",
                "audio=Mic",
            ]
            .map(String::from)
            .to_vec();
            expected.extend(enc.iter().map(|s| (*s).to_owned()));
            expected.extend(["-y".to_owned(), format!("/tmp/voice.{ext}")]);
            assert_eq!(build_recording_args(&i).unwrap(), expected, "{codec}");
        }
    }

    /// Covers: [FS-11]
    #[test]
    fn animated_images_ignore_the_audio_source() {
        // Ported: args.test.ts "animated images ignore the audio source"
        let gif = rec(|o| {
            o.video_codec = "gif".into();
            o.audio_source = "Mic".into();
        });
        assert!(!gif.contains(&"audio=Mic".to_owned()));
    }

    fn mac(f: impl FnOnce(&mut FfmpegOptions), sources: AvfoundationSource) -> RecordingArgsInput {
        let mut i = input(opts(f), Os::Macos);
        i.sources = Some(PlatformSources {
            avfoundation: Some(sources),
            ..PlatformSources::default()
        });
        i
    }

    /// Covers: [FS-11]
    #[test]
    fn macos_avfoundation_crops_to_the_region_on_that_screen() {
        // Ported: args.test.ts "macOS avfoundation crops to the region on that screen"
        let screen = AvfoundationSource {
            screen_index: 2,
            screen_origin: (0, 0),
        };
        let i = mac(
            |o| {
                o.video_source = "avfoundation".into();
                o.audio_source = "MacBook Microphone".into();
            },
            screen,
        );
        let args = build_recording_args(&i).unwrap();
        let seq = [
            "-f",
            "avfoundation",
            "-framerate",
            "30",
            "-capture_cursor",
            "1",
            "-i",
            "2:MacBook Microphone",
        ];
        assert!(has(&args, &seq));
        assert!(has(&args, &["-vf", "crop=800:600:10:20"]));
    }

    /// Covers: [FS-11-01]
    #[test]
    fn macos_writes_the_crop_after_every_input_or_inside_the_graph() {
        // Ported: args.test.ts "[FS-11-01] macOS writes the crop after every input, or inside the graph …"
        let screen = AvfoundationSource {
            screen_index: 1,
            screen_origin: (0, 0),
        };
        // Scenario: system audio arrives as a second input (the PCM pipe); a -vf before it would be an input option
        let mut piped = mac(|o| o.video_source = "avfoundation".into(), screen);
        let pipe = ExtraAudioInput {
            input_args: ["-f", "s16le", "-i", "pipe:0"].map(String::from).to_vec(),
            gain: 1.0,
        };
        piped.extras = Some(RecordingExtras {
            audio: vec![pipe],
            camera: None,
        });
        let args = build_recording_args(&piped).unwrap();
        assert!(!args.contains(&"-vf".to_owned()));
        let seq = [
            "-filter_complex",
            "[0:v]crop=800:600:10:20[vcap];[1:a]volume=1[aout]",
            "-map",
            "[vcap]",
            "-map",
            "[aout]",
        ];
        assert!(has(&args, &seq));
        // Scenario: a camera overlay sits on the cropped capture, not on the whole screen
        let mut cam = mac(|o| o.video_source = "avfoundation".into(), screen);
        let camera = CameraOverlay {
            input_args: ["-f", "avfoundation", "-i", "0:none"].map(String::from).to_vec(),
            position: CameraOverlayPosition::BottomRight,
            shape: CameraOverlayShape::Rectangle,
            width_percent: 20.0,
            margin: 20.0,
        };
        cam.extras = Some(RecordingExtras {
            audio: vec![],
            camera: Some(camera),
        });
        let args = build_recording_args(&cam).unwrap();
        let graph = &args[pos(&args, "-filter_complex") + 1];
        assert!(graph.starts_with("[0:v]crop=800:600:10:20[vcap];[1:v]scale="));
        assert!(graph.contains("[vcap][cam]overlay="));
        assert!(has(&args, &["-map", "[vout]"]));
        // Scenario: no other input, so the crop is a plain output filter after the screen input
        let plain = build_recording_args(&mac(|o| o.video_source = "avfoundation".into(), screen)).unwrap();
        assert!(pos(&plain, "-vf") > pos(&plain, "-i"));
    }

    /// Covers: [FS-11]
    #[test]
    fn macos_maps_legacy_windows_ids_to_avfoundation_and_drops_virtual_audio_capturer() {
        // Ported: args.test.ts "macOS maps legacy Windows source ids to avfoundation …"
        let i = input(
            opts(|o| {
                o.video_source = "gdigrab".into();
                o.audio_source = "virtual-audio-capturer".into();
            }),
            Os::Macos,
        );
        let args = build_recording_args(&i).unwrap();
        assert!(has(&args, &["-f", "avfoundation"]));
        assert!(args.contains(&"1:none".to_owned()));
    }

    /// Covers: [FS-11]
    #[test]
    fn linux_x11grab_with_pulse_audio() {
        // Ported: args.test.ts "Linux x11grab with pulse audio"
        let mut i = input(
            opts(|o| {
                o.video_source = "x11grab".into();
                o.audio_source = "alsa_output.monitor".into();
            }),
            Os::Linux,
        );
        i.sources = Some(PlatformSources {
            x11_display: Some(":1".into()),
            ..PlatformSources::default()
        });
        let args = build_recording_args(&i).unwrap();
        assert!(has(
            &args,
            &[
                "-f",
                "pulse",
                "-thread_queue_size",
                "1024",
                "-i",
                "alsa_output.monitor"
            ]
        ));
        let seq = [
            "-f",
            "x11grab",
            "-framerate",
            "30",
            "-video_size",
            "800x600",
            "-draw_mouse",
            "1",
            "-i",
            ":1+10,20",
        ];
        assert!(has(&args, &seq));
    }

    /// Covers: [F-REC-25] [FS-11-07]
    #[test]
    fn linux_and_macos_audio_only() {
        // Ported: args.test.ts "[F-REC-25][FS-11-07] Linux and macOS audio-only"
        let audio = |os: Os, src: &str| {
            let i = input(
                opts(|o| {
                    o.video_source.clear();
                    o.audio_source = src.into();
                }),
                os,
            );
            build_recording_args(&i).unwrap()
        };
        assert_eq!(audio(Os::Linux, "src")[..4], ["-f", "pulse", "-i", "src"]);
        assert_eq!(
            audio(Os::Macos, "Mic")[..4],
            ["-f", "avfoundation", "-i", "none:Mic"]
        );
    }

    fn linux(f: impl FnOnce(&mut FfmpegOptions), extras: Option<RecordingExtras>) -> Vec<String> {
        // A fixed 1280x720 x11 grab, tweaked by `f`
        let mut i = input(opts(f), Os::Linux);
        i.output_path = "/v/clip.mp4".into();
        i.capture_area = CaptureRect {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
        };
        i.sources = Some(PlatformSources {
            x11_display: Some(":0.0".into()),
            ..PlatformSources::default()
        });
        i.extras = extras;
        build_recording_args(&i).unwrap_or_default()
    }

    fn pulse(name: &str) -> Vec<String> {
        ["-f", "pulse", "-i", name].map(String::from).to_vec()
    }

    fn x11(o: &mut FfmpegOptions) {
        o.video_source = "x11grab".into();
    }

    /// Covers: [FS-11-08]
    #[test]
    fn without_extras_nothing_changes() {
        // Ported: audio-camera.test.ts "without extras nothing changes"
        let empty = Some(RecordingExtras::default());
        assert_eq!(linux(x11, empty), linux(x11, None));
        assert!(!linux(x11, None).contains(&"-filter_complex".to_owned()));
    }

    /// Covers: [F-REC-18] [FS-11-08]
    #[test]
    fn system_audio_and_microphone_become_inputs_1_and_2_mixed_into_aout() {
        // Ported: audio-camera.test.ts "[F-REC-18] system audio and the microphone become inputs 1 and 2 …"
        let extras = RecordingExtras {
            audio: vec![
                ExtraAudioInput {
                    input_args: pulse("sys.monitor"),
                    gain: 1.0,
                },
                ExtraAudioInput {
                    input_args: pulse("mic"),
                    gain: 0.5,
                },
            ],
            camera: None,
        };
        let args = linux(x11, Some(extras));
        let joined = args.join(" ");
        assert!(joined.contains("-f pulse -i sys.monitor -f pulse -i mic"));
        assert_eq!(
            args[pos(&args, "-filter_complex") + 1],
            "[1:a]volume=1[g0];[2:a]volume=0.5[g1];[g0][g1]amix=inputs=2:normalize=0:duration=longest[aout]"
        );
        assert!(joined.contains("-map 0:v -map [aout]"));
        assert!(args.contains(&"aac".to_owned()));
        assert_eq!(args.iter().filter(|a| *a == "-c:a").count(), 1);
    }

    /// Covers: [F-REC-18] [FS-11-08]
    #[test]
    fn the_captures_own_audio_joins_the_mix_first() {
        // Ported: audio-camera.test.ts "[F-REC-18] the capture's own audio joins the mix first"
        let extras = RecordingExtras {
            audio: vec![ExtraAudioInput {
                input_args: pulse("mic"),
                gain: 1.0,
            }],
            camera: None,
        };
        let args = linux(
            |o| {
                x11(o);
                o.audio_source = "main.monitor".into();
            },
            Some(extras),
        );
        assert!(args[pos(&args, "-filter_complex") + 1].contains("[0:a]volume=1[g0];[1:a]volume=1[g1]"));
    }

    fn camera(
        input: &[&str],
        position: CameraOverlayPosition,
        shape: CameraOverlayShape,
        margin: f64,
    ) -> CameraOverlay {
        CameraOverlay {
            input_args: input.iter().map(|s| (*s).to_owned()).collect(),
            position,
            shape,
            width_percent: 20.0,
            margin,
        }
    }

    /// Covers: [F-REC-19] [FS-11-08]
    #[test]
    fn a_camera_overlays_the_video_and_extra_audio_follows_in_the_same_graph() {
        // Ported: audio-camera.test.ts "[F-REC-19] a camera overlays the video; audio from extras follows …"
        let cam = camera(
            &["-f", "v4l2", "-i", "/dev/video0"],
            CameraOverlayPosition::BottomRight,
            CameraOverlayShape::Circle,
            20.0,
        );
        let extras = RecordingExtras {
            audio: vec![ExtraAudioInput {
                input_args: pulse("mic"),
                gain: 1.0,
            }],
            camera: Some(cam),
        };
        let args = linux(x11, Some(extras));
        let graph = &args[pos(&args, "-filter_complex") + 1];
        // Microphone is input 1, camera input 2; both filters are in one graph; video comes from [vout]
        assert!(graph.contains("[2:v]crop="));
        assert!(graph.contains("[1:a]volume=1[aout]"));
        assert!(args.join(" ").contains("-map [vout] -map [aout]"));
    }

    /// Covers: [F-REC-19] [F-REC-25]
    #[test]
    fn camera_needs_a_video_animated_images_take_no_audio_and_audio_only_mixes_without_video_map() {
        // Ported: audio-camera.test.ts "[F-REC-19][F-REC-25] the camera needs a video and animated images take no audio …"
        // A GIF takes neither the extra audio nor an audio codec
        let cam = camera(
            &["-i", "cam"],
            CameraOverlayPosition::TopLeft,
            CameraOverlayShape::Rectangle,
            0.0,
        );
        let extras = || RecordingExtras {
            audio: vec![ExtraAudioInput {
                input_args: pulse("mic"),
                gain: 1.0,
            }],
            camera: Some(cam.clone()),
        };
        let gif = linux(
            |o| {
                x11(o);
                o.video_codec = "gif".into();
            },
            Some(extras()),
        );
        assert!(!gif.join(" ").contains("-filter_complex [1:a]"));
        // And no audio encoder either
        assert!(!gif.contains(&"-c:a".to_owned()));
        let audio_only = linux(
            |o| {
                o.video_source.clear();
                o.audio_source.clear();
            },
            Some(extras()),
        );
        let joined = audio_only.join(" ");
        assert!(!joined.contains("-map 0:v"));
        assert!(joined.contains("-filter_complex [0:a]volume=1[aout]"));
        assert!(!joined.contains("[vout]"));
    }

    /// Covers: [FS-11-08]
    #[test]
    fn converting_an_existing_file_ignores_extras() {
        // Ported: audio-camera.test.ts "converting an existing file ignores extras"
        let mut i = input(opts(x11), Os::Linux);
        i.is_recording = false;
        i.input_path = Some("/v/in.mp4".into());
        i.output_path = "/v/out.mp4".into();
        i.extras = Some(RecordingExtras {
            audio: vec![ExtraAudioInput {
                input_args: pulse("mic"),
                gain: 1.0,
            }],
            camera: None,
        });
        assert!(
            !build_recording_args(&i)
                .unwrap()
                .contains(&"-filter_complex".to_owned())
        );
    }

    /// Covers: [FS-11-03]
    #[test]
    fn lossless_gif_conversion_uses_the_palette_filter_and_single_mode_marks_it_new() {
        // Original: ScreenRecorder.FFmpegEncodeAsGIF; "single" builds a palette per frame
        let mut i = input(
            opts(|o| {
                o.video_codec = "gif".into();
                o.gif_stats_mode = "single".into();
            }),
            Os::Windows,
        );
        i.is_recording = false;
        i.input_path = Some("in.mp4".into());
        i.output_path = "out.mp4".into();
        assert_eq!(
            build_recording_args(&i).unwrap(),
            [
                "-i",
                "in.mp4",
                "-lavfi",
                "palettegen=stats_mode=single[palette],[0:v][palette]paletteuse=dither=sierra2_4a:new=1",
                "-y",
                "out.gif"
            ]
        );
    }
}
