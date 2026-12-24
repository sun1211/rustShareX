//! FFmpeg argv builders and output parsers (never a shell, never a joined string).
//!
//! Original: `ScreenRecordingOptions.GetFFmpegArgs`, `FFmpegOptions`, `FFmpegCLIManager`, `VideoConverterOptions`.
//! Ported from: `$TS packages/core/src/formats/ffmpeg/` and `features/recording/` (argv parts).
//!
//! Part A (R2-10) builds argv arrays; part B (R2-11, `parse`) reads FFmpeg's progress, device, version and media
//! output. Nothing here runs a process: the recorder hands the argv to `ProcessRunner`.
#![forbid(unsafe_code)]

pub mod builder;
pub mod camera;
pub mod camera_preview;
pub mod codecs;
pub mod combine;
pub mod converter;
pub mod custom;
pub mod decode;
pub mod export;
pub mod gif;
pub mod mix;
pub mod options;
pub mod parse;
pub mod raw_stream;
pub mod recording;
pub mod speech;
pub mod studio;
pub mod thumbnail;
mod waveform;

pub use builder::{ArgumentBuilder, for_cmd, split_user_args};
pub use camera::{
    CameraOverlay, CameraOverlayPosition, CameraOverlayShape, build_camera_overlay_filter,
    camera_overlay_position, camera_overlay_width,
};
pub use camera_preview::build_camera_preview_args;
pub use codecs::{
    ANIMATED_IMAGE_CODECS, HEVC_CODECS, change_extension, ffmpeg_codec_name, is_animated_image,
    is_audio_source_selected, is_even_size_required_for, is_source_selected, is_video_source_selected,
    output_extension, resolve_audio_source, resolve_video_source, to_even_size,
};
pub use combine::{CombineInput, CombinePart, build_combine_args, fit_inside};
pub use converter::{
    CONVERTER_VIDEO_CODECS, ConverterOptions, ConverterVideoCodec, build_converter_args, converter_extension,
    is_input_animation_only,
};
pub use custom::{CustomCommandError, CustomCommandValues, build_custom_command_args};
pub use decode::{DecodeRange, build_decode_args};
pub use export::{
    ExportArgsInput, ExportSound, Music, Packing, SoundPiece, TrackLevel, build_export_args,
    build_export_sound, build_playback_args, build_sound_args, tempo_chain,
};
pub use gif::{GifInput, build_gif_args, build_gif_palette_filter, gif_palette_args};
pub use mix::{
    ExtraAudioInput, PCM_PIPE_ARGS, build_audio_mix_filter, effective_gain, gain_text, reads_pcm_pipe,
};
pub use options::FfmpegOptions;
pub use recording::{
    CaptureRect, PlatformSources, RecordingArgsInput, RecordingExtras, build_recording_args,
};
pub use speech::{SPEECH_RATE, build_speech_args, parse_silences};
pub use thumbnail::{build_thumbnail_args, time_slice};
pub use waveform::{WAVEFORM_RATE, build_waveform_args};
