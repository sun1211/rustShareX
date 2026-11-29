//! The FFmpeg recorder options of the settings file.
//!
//! Original: `FFmpegOptions`. Ported from: `$TS packages/core/src/domain/models/generated/settings.ts`
//! (`FFmpegOptions`, `createFFmpegOptions`).

use serde::{Deserialize, Serialize};

/// Recorder encoder settings; field names on the wire are the original's (`x264_CRF`, `vPx_Bitrate`, …).
///
/// Numbers are `f64` because the settings file stores JSON numbers and FFmpeg receives their shortest text.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct FfmpegOptions {
    /// Use `cli_path` instead of the managed FFmpeg.
    #[serde(rename = "overrideCLIPath", alias = "OverrideCLIPath")]
    pub override_cli_path: bool,
    /// Path of the FFmpeg executable when overridden.
    #[serde(rename = "cliPath", alias = "CLIPath")]
    pub cli_path: String,
    /// Video source: `gdigrab`, `ddagrab`, `avfoundation`, `x11grab` or a DirectShow device; empty = none.
    #[serde(rename = "videoSource", alias = "VideoSource")]
    pub video_source: String,
    /// Audio source device; empty = none.
    #[serde(rename = "audioSource", alias = "AudioSource")]
    pub audio_source: String,
    /// Video codec id (`libx264`, `libvpx_vp9`, `gif`, …).
    #[serde(rename = "videoCodec", alias = "VideoCodec")]
    pub video_codec: String,
    /// Audio codec id (`libvoaacenc`, `libopus`, …).
    #[serde(rename = "audioCodec", alias = "AudioCodec")]
    pub audio_codec: String,
    /// Extra arguments written between the inputs and the encoder options.
    #[serde(rename = "userArgs", alias = "UserArgs")]
    pub user_args: String,
    /// Use the custom command template instead of generated argv.
    #[serde(rename = "useCustomCommands", alias = "UseCustomCommands")]
    pub use_custom_commands: bool,
    /// The custom command template (`$fps$ $output$ …`).
    #[serde(rename = "customCommands", alias = "CustomCommands")]
    pub custom_commands: String,
    /// x264/x265 preset.
    #[serde(rename = "x264_Preset", alias = "x264_Preset")]
    pub x264_preset: String,
    /// x264/x265 constant rate factor.
    #[serde(rename = "x264_CRF", alias = "x264_CRF")]
    pub x264_crf: f64,
    /// Use the bitrate instead of the CRF.
    #[serde(rename = "x264_Use_Bitrate", alias = "x264_Use_Bitrate")]
    pub x264_use_bitrate: bool,
    /// x264/x265 bitrate in kbit/s.
    #[serde(rename = "x264_Bitrate", alias = "x264_Bitrate")]
    pub x264_bitrate: f64,
    /// VP8/VP9 bitrate in kbit/s.
    #[serde(rename = "vPx_Bitrate", alias = "VPx_Bitrate")]
    pub vpx_bitrate: f64,
    /// Xvid quality scale.
    #[serde(rename = "xviD_QScale", alias = "XviD_QScale")]
    pub xvid_qscale: f64,
    /// NVENC preset.
    #[serde(rename = "nvenc_Preset", alias = "NVENC_Preset")]
    pub nvenc_preset: String,
    /// NVENC tune.
    #[serde(rename = "nvenc_Tune", alias = "NVENC_Tune")]
    pub nvenc_tune: String,
    /// NVENC bitrate in kbit/s.
    #[serde(rename = "nvenc_Bitrate", alias = "NVENC_Bitrate")]
    pub nvenc_bitrate: f64,
    /// GIF `palettegen` stats mode.
    #[serde(rename = "gifStatsMode", alias = "GIFStatsMode")]
    pub gif_stats_mode: String,
    /// GIF `paletteuse` dither.
    #[serde(rename = "gifDither", alias = "GIFDither")]
    pub gif_dither: String,
    /// GIF bayer scale (used with the `bayer` dither).
    #[serde(rename = "gifBayerScale", alias = "GIFBayerScale")]
    pub gif_bayer_scale: f64,
    /// AMF usage.
    #[serde(rename = "amf_Usage", alias = "AMF_Usage")]
    pub amf_usage: String,
    /// AMF quality.
    #[serde(rename = "amf_Quality", alias = "AMF_Quality")]
    pub amf_quality: String,
    /// AMF bitrate in kbit/s.
    #[serde(rename = "amf_Bitrate", alias = "AMF_Bitrate")]
    pub amf_bitrate: f64,
    /// QSV preset.
    #[serde(rename = "qsv_Preset", alias = "QSV_Preset")]
    pub qsv_preset: String,
    /// QSV bitrate in kbit/s.
    #[serde(rename = "qsv_Bitrate", alias = "QSV_Bitrate")]
    pub qsv_bitrate: f64,
    /// AAC bitrate in kbit/s.
    #[serde(rename = "aac_Bitrate", alias = "AAC_Bitrate")]
    pub aac_bitrate: f64,
    /// Opus bitrate in kbit/s.
    #[serde(rename = "opus_Bitrate", alias = "Opus_Bitrate")]
    pub opus_bitrate: f64,
    /// Vorbis quality scale.
    #[serde(rename = "vorbis_QScale", alias = "Vorbis_QScale")]
    pub vorbis_qscale: f64,
    /// MP3 quality scale.
    #[serde(rename = "mp3_QScale", alias = "MP3_QScale")]
    pub mp3_qscale: f64,
}

impl Default for FfmpegOptions {
    /// The defaults of `createFFmpegOptions`.
    fn default() -> Self {
        Self {
            override_cli_path: false,
            cli_path: String::new(),
            video_source: "gdigrab".into(),
            audio_source: String::new(),
            video_codec: "libx264".into(),
            audio_codec: "libvoaacenc".into(),
            user_args: String::new(),
            use_custom_commands: false,
            custom_commands: String::new(),
            x264_preset: "ultrafast".into(),
            x264_crf: 28.0,
            x264_use_bitrate: false,
            x264_bitrate: 3000.0,
            vpx_bitrate: 3000.0,
            xvid_qscale: 10.0,
            nvenc_preset: "p4".into(),
            nvenc_tune: "ll".into(),
            nvenc_bitrate: 3000.0,
            gif_stats_mode: "full".into(),
            gif_dither: "sierra2_4a".into(),
            gif_bayer_scale: 2.0,
            amf_usage: "lowlatency".into(),
            amf_quality: "speed".into(),
            amf_bitrate: 3000.0,
            qsv_preset: "fast".into(),
            qsv_bitrate: 3000.0,
            aac_bitrate: 128.0,
            opus_bitrate: 128.0,
            vorbis_qscale: 3.0,
            mp3_qscale: 4.0,
        }
    }
}
