//! Argv of a Studio recording: the picture without the cursor and each sound as a stream of its own in one file, the camera
//! in a second file, all on the clock of the screen.
//!
//! Original: none (deviation X19, plan v8 K-04).

use crate::builder::ArgumentBuilder;
use crate::custom::fixed1;
use crate::mix::{PCM_PIPE_ARGS, gain_text};
use crate::options::FfmpegOptions;
use crate::recording::{
    RecordingArgsInput, audio_encoder_args, capture_inputs, even_area, video_encoder_args,
};
use crate::{ffmpeg_codec_name, resolve_video_source};
use sx_contracts::os::Os;

/// A clock reading further away from a time stamp than this does not belong to it.
const MAX_AGE_MS: f64 = 60_000.0;

/// One sound of the recording.
#[derive(Clone, Debug, PartialEq)]
pub struct StudioTrack {
    /// Name of the stream: `system` or `mic`.
    pub title: String,
    /// The complete input arguments.
    pub input_args: Vec<String>,
    /// Linear gain; 1 leaves the sound alone.
    pub gain: f64,
}

/// The screen as this app delivers it: Matroska with raw NV12 pictures ([`crate::raw_stream`]) at the times of the capture clock.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenInput {
    /// Where FFmpeg reads it.
    pub address: String,
    /// Width and height of the pictures.
    pub size: (u32, u32),
}

/// Everything [`studio_args`] needs.
#[derive(Clone, Debug, PartialEq)]
pub struct StudioArgsInput {
    /// The screen part: area, rate, encoder and output. Its cursor, sound and extras do not count.
    pub recording: RecordingArgsInput,
    /// The sounds in stream order.
    pub tracks: Vec<StudioTrack>,
    /// Input arguments of the camera and the file it is written to.
    pub camera: Option<(Vec<String>, String)>,
    /// The screen from this app instead of the device of `recording`.
    pub screen: Option<ScreenInput>,
}

/// Adds one input. avfoundation stamps all devices with the same clock; the capture inputs of the other systems do not, so
/// FFmpeg stamps them as they arrive.
fn add_input(b: &mut ArgumentBuilder, platform: Os, screen: usize, args: &[String]) {
    b.add_if(platform != Os::Macos, ["-use_wallclock_as_timestamps", "1"]);
    b.add_pair("-isync", screen);
    b.add(args.iter());
}

/// The argv of one segment, or `None` without a video source.
pub fn studio_args(i: &StudioArgsInput) -> Option<Vec<String>> {
    let recording = &i.recording;
    let options = FfmpegOptions {
        video_source: resolve_video_source(&recording.options.video_source, recording.platform),
        audio_source: String::new(),
        ..recording.options.clone()
    };
    // A Studio recording is about the picture
    if options.video_source.is_empty() && i.screen.is_none() {
        return None;
    }
    let raw = RecordingArgsInput {
        draw_cursor: false,
        ..recording.clone()
    };
    // The screen comes last, so that no slow device keeps FFmpeg from reading its frames
    let screen = i.tracks.len() + usize::from(i.camera.is_some());
    let mut b = ArgumentBuilder::new();
    // 1. The sounds, then the camera, then the screen
    for track in &i.tracks {
        add_input(&mut b, raw.platform, screen, &track.input_args);
    }
    // The camera follows the sounds
    if let Some((args, _)) = &i.camera {
        add_input(&mut b, raw.platform, screen, args);
    }
    // The pictures of this app have their times already
    let crop = match &i.screen {
        Some(own) => {
            b.add(["-f", "matroska", "-i", &own.address]);
            None
        }
        None => {
            b.add_if(raw.platform != Os::Macos, ["-use_wallclock_as_timestamps", "1"]);
            capture_inputs(&mut b, &raw, &options, even_area(&raw))
        }
    };
    // 2. The screen file. `-ss 0` cuts what the other devices delivered before the first frame of the screen; without it
    //    the muxer would move the picture instead
    b.add(["-map", &format!("{screen}:v")]);
    // Only macOS needs a crop
    if let Some(crop) = &crop {
        b.add(["-vf", crop]);
    }
    // One encoder per way
    match &i.screen {
        Some(own) => own_video(&mut b, own.size, raw.fps),
        None => video(&mut b, &options, raw.fps),
    }
    // One stream per sound
    for (index, track) in i.tracks.iter().enumerate() {
        b.add(["-map", &format!("{index}:a")]);
        // The usual gain of 1 needs no filter
        if track.gain != 1.0 {
            b.add_pair(
                &format!("-filter:a:{index}"),
                format!("volume={}", gain_text(track.gain)),
            );
        }
        b.add_pair(
            &format!("-metadata:s:a:{index}"),
            format!("title={}", track.title),
        );
    }
    // An encoder without a stream would only cause a warning
    if !i.tracks.is_empty() {
        audio_encoder_args(&mut b, &options);
    }
    output(&mut b, raw.duration, &raw.output_path);
    // 3. The camera file
    if let Some((_, path)) = &i.camera {
        b.add(["-map", &format!("{}:v", i.tracks.len())]);
        video(&mut b, &options, raw.fps);
        output(&mut b, raw.duration, path);
    }
    Some(b.build())
}

/// Bits per pixel of the hardware encoder, and the least it gets per second (`$RL` `ScreenCaptureKitRecorder.swift:1442`).
const BITS_PER_PIXEL: f64 = 0.15;
const LEAST_BITS: f64 = 8_000_000.0;

/// The hardware encoder of the Mac for the pictures of this app, a key picture every second and the colours by their name.
fn own_video(b: &mut ArgumentBuilder, (width, height): (u32, u32), fps: f64) {
    let bits = (f64::from(width) * f64::from(height) * fps * BITS_PER_PIXEL).max(LEAST_BITS);
    b.add([
        "-vf",
        "setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709",
    ]);
    // The software encoder of macOS is the way out when the hardware is busy
    b.add(["-c:v", "h264_videotoolbox"]);
    b.add_pair("-b:v", bits.round());
    b.add(["-realtime", "1", "-allow_sw", "1"]);
    b.add_pair("-g", fps).add_pair("-r", fps);
}

/// The encoder of one output.
fn video(b: &mut ArgumentBuilder, options: &FfmpegOptions, fps: f64) {
    b.add_pair("-c:v", ffmpeg_codec_name(&options.video_codec));
    b.add_pair("-r", fps);
    video_encoder_args(b, options, true, false);
}

/// Start, length and name of one output.
fn output(b: &mut ArgumentBuilder, duration: Option<f64>, path: &str) {
    b.add(["-ss", "0"]);
    // Zero and none mean until stopped
    if let Some(seconds) = duration.filter(|seconds| *seconds > 0.0) {
        b.add_pair("-t", fixed1(seconds));
    }
    b.add(["-y", path]);
}

/// Joins the segments of a list file without encoding; every stream is kept.
pub fn studio_concat_args(list_file: &str, output: &str) -> Vec<String> {
    [
        "-hide_banner",
        "-f",
        "concat",
        "-safe",
        "0",
        "-i",
        list_file,
        "-map",
        "0",
        "-c",
        "copy",
        "-y",
        output,
    ]
    .map(str::to_owned)
    .to_vec()
}

/// Puts the system audio of a raw PCM file into a segment, as the first sound; it began `offset_s` after the picture.
pub fn studio_system_args(segment: &str, pcm: &str, offset_s: f64, kbps: f64, output: &str) -> Vec<String> {
    let mut b = ArgumentBuilder::new();
    b.add(["-hide_banner", "-nostdin", "-i", segment]);
    b.add_pair("-itsoffset", offset_s);
    // The format of the pipe without its input
    b.add(PCM_PIPE_ARGS.iter().take(6)).add(["-i", pcm]);
    b.add([
        "-map", "0:v", "-map", "1:a", "-map", "0:a?", "-c", "copy", "-c:a:0", "aac",
    ]);
    b.add_pair("-b:a:0", format!("{kbps}k"));
    b.add(["-metadata:s:a:0", "title=system", "-y", output]);
    b.build()
}

/// Puts sounds that are files of their own behind the picture of `video`, without encoding; each is its name, its file and how many
/// milliseconds after the picture it began. `own_sound`: the sound of the video stays, before the others.
pub fn studio_sounds_args(
    video: &str,
    own_sound: bool,
    sounds: &[(&str, String, u32)],
    output: &str,
) -> Vec<String> {
    let mut b = ArgumentBuilder::new();
    b.add(["-hide_banner", "-nostdin", "-i", video]);
    // Each input has its own start
    for (_, path, delay_ms) in sounds {
        b.add_if(*delay_ms > 0, ["-itsoffset", &format!("{delay_ms}ms")]);
        b.add(["-i", path]);
    }
    b.add(["-map", "0:v:0"]);
    b.add_if(own_sound, ["-map", "0:a:0"]);
    let first = usize::from(own_sound);
    // The name tells the editor which sound it is
    for (at, (name, _, _)) in sounds.iter().enumerate() {
        b.add_pair("-map", format!("{}:a:0", at + 1));
        b.add_pair(&format!("-metadata:s:a:{}", at + first), format!("title={name}"));
    }
    b.add(["-c", "copy", "-f", "matroska", "-y", output]);
    b.build()
}

/// What FFmpeg said until its first progress line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FirstFrame {
    /// The `start:` time of the last input in seconds, on the clock of its device.
    pub input_start_s: Option<f64>,
    /// How much was encoded already.
    pub encoded_ms: u64,
}

impl FirstFrame {
    /// How long ago the first frame was taken. `uptime_ms` and `epoch_ms` are the clocks a device can use, read now.
    ///
    /// The first progress line comes half a second after the frame, so "now" is no answer.
    pub fn age_ms(&self, uptime_ms: Option<f64>, epoch_ms: f64) -> f64 {
        let start = self.input_start_s.map(|seconds| seconds * 1000.0);
        [uptime_ms, Some(epoch_ms)]
            .into_iter()
            .flatten()
            .filter_map(|clock| start.map(|start| clock - start))
            .find(|age| (0.0..=MAX_AGE_MS).contains(age))
            .unwrap_or(self.encoded_ms as f64)
    }
}
