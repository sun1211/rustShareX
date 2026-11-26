//! Video converter argv.
//!
//! Original: `VideoConverterOptions.GetFFmpegArgs`, `GetFileExtension`.
//! Ported from: `$TS packages/core/src/formats/ffmpeg/converter-args.ts`.

use crate::builder::{ArgumentBuilder, split_user_args};
use crate::gif::gif_palette_args;

/// The codecs the converter offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConverterVideoCodec {
    /// libx264.
    X264,
    /// libx265.
    X265,
    /// h264_nvenc.
    H264Nvenc,
    /// hevc_nvenc.
    HevcNvenc,
    /// h264_amf.
    H264Amf,
    /// hevc_amf.
    HevcAmf,
    /// h264_qsv.
    H264Qsv,
    /// hevc_qsv.
    HevcQsv,
    /// libvpx (VP8).
    Vp8,
    /// libvpx-vp9.
    Vp9,
    /// libsvtav1.
    Av1,
    /// libxvid.
    Xvid,
    /// GIF with a palette.
    Gif,
    /// libwebp.
    Webp,
    /// APNG.
    Apng,
}

/// Every converter codec in the original's order.
pub const CONVERTER_VIDEO_CODECS: [ConverterVideoCodec; 15] = [
    ConverterVideoCodec::X264,
    ConverterVideoCodec::X265,
    ConverterVideoCodec::H264Nvenc,
    ConverterVideoCodec::HevcNvenc,
    ConverterVideoCodec::H264Amf,
    ConverterVideoCodec::HevcAmf,
    ConverterVideoCodec::H264Qsv,
    ConverterVideoCodec::HevcQsv,
    ConverterVideoCodec::Vp8,
    ConverterVideoCodec::Vp9,
    ConverterVideoCodec::Av1,
    ConverterVideoCodec::Xvid,
    ConverterVideoCodec::Gif,
    ConverterVideoCodec::Webp,
    ConverterVideoCodec::Apng,
];

/// What to convert and how.
#[derive(Clone, Debug, PartialEq)]
pub struct ConverterOptions {
    /// Input file.
    pub input_file_path: String,
    /// Output file.
    pub output_file_path: String,
    /// Target codec.
    pub video_codec: ConverterVideoCodec,
    /// CRF / quality scale (clamped to the codec's range).
    pub video_quality: f64,
    /// Use the bitrate instead of the quality.
    pub video_quality_use_bitrate: bool,
    /// Bitrate in kbit/s.
    pub video_quality_bitrate: f64,
    /// Use `custom_arguments` instead of generated ones.
    pub use_custom_arguments: bool,
    /// The user's own arguments.
    pub custom_arguments: String,
}

/// Inputs that are animations have no audio track to encode.
pub fn is_input_animation_only(input_file_path: &str) -> bool {
    let lower = input_file_path.to_lowercase();
    // Matched by extension, case-insensitively
    [".gif", ".webp", ".png", ".apng"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// Container extension of a converter codec.
pub fn converter_extension(codec: ConverterVideoCodec) -> &'static str {
    match codec {
        ConverterVideoCodec::Vp8 | ConverterVideoCodec::Vp9 => "webm",
        ConverterVideoCodec::Av1 => "mkv",
        ConverterVideoCodec::Xvid => "avi",
        ConverterVideoCodec::Gif => "gif",
        ConverterVideoCodec::Webp => "webp",
        ConverterVideoCodec::Apng => "apng",
        ConverterVideoCodec::X264
        | ConverterVideoCodec::X265
        | ConverterVideoCodec::H264Nvenc
        | ConverterVideoCodec::HevcNvenc
        | ConverterVideoCodec::H264Amf
        | ConverterVideoCodec::HevcAmf
        | ConverterVideoCodec::H264Qsv
        | ConverterVideoCodec::HevcQsv => "mp4",
    }
}

/// Clamps a quality to the codec's valid range (a NaN becomes the minimum).
fn clamp(value: f64, (min, max): (f64, f64)) -> f64 {
    // NaN would pass through `clamp` unchanged and print as "NaN"
    if value.is_nan() {
        min
    } else {
        value.clamp(min, max)
    }
}

/// Adds the quality mode: constant bitrate when chosen, else CRF clamped to the codec's range.
fn crf_or_bitrate(b: &mut ArgumentBuilder, o: &ConverterOptions, range: (f64, f64), extra_when_crf: &[&str]) {
    // Bitrate mode replaces the CRF
    if o.video_quality_use_bitrate {
        b.add_pair("-b:v", format!("{}k", o.video_quality_bitrate));
    } else {
        b.add_pair("-crf", clamp(o.video_quality, range));
        b.add(extra_when_crf.iter().copied());
    }
}

/// Original: `VideoConverterOptions.GetFFmpegArgs`.
pub fn build_converter_args(o: &ConverterOptions) -> Vec<String> {
    // Custom arguments replace everything except the user's own words
    if o.use_custom_arguments {
        return split_user_args(&o.custom_arguments);
    }
    // 1. Input first; every path is its own argv element (no shell, no quoting issues)
    let mut b = ArgumentBuilder::new();
    b.add(["-i", &o.input_file_path]);
    let bitrate = format!("{}k", o.video_quality_bitrate);
    // 2. Video encoder arguments per codec (values follow the original's table)
    match o.video_codec {
        ConverterVideoCodec::X264 => {
            // yuv420p + faststart: plays in every browser/player and starts streaming before the download ends
            b.add(["-c:v", "libx264", "-preset", "medium"]);
            crf_or_bitrate(&mut b, o, (0.0, 51.0), &[]);
            b.add(["-pix_fmt", "yuv420p", "-movflags", "+faststart"]);
        }
        ConverterVideoCodec::X265 => {
            b.add(["-c:v", "libx265", "-preset", "medium"]);
            crf_or_bitrate(&mut b, o, (0.0, 51.0), &[]);
        }
        // Hardware encoders (NVENC, AMF, QSV) have no CRF mode here: they use the bitrate
        ConverterVideoCodec::H264Nvenc => {
            b.add([
                "-c:v",
                "h264_nvenc",
                "-preset",
                "p4",
                "-tune",
                "hq",
                "-profile:v",
                "high",
                "-b:v",
                &bitrate,
            ]);
        }
        ConverterVideoCodec::HevcNvenc => {
            b.add([
                "-c:v",
                "hevc_nvenc",
                "-preset",
                "p4",
                "-tune",
                "hq",
                "-profile:v",
                "main",
                "-b:v",
                &bitrate,
            ]);
        }
        ConverterVideoCodec::H264Amf => {
            b.add([
                "-c:v",
                "h264_amf",
                "-usage",
                "transcoding",
                "-profile",
                "main",
                "-quality",
                "balanced",
            ]);
            b.add(["-b:v", &bitrate]);
        }
        ConverterVideoCodec::HevcAmf => {
            b.add([
                "-c:v",
                "hevc_amf",
                "-usage",
                "transcoding",
                "-profile",
                "main",
                "-quality",
                "balanced",
            ]);
            b.add(["-b:v", &bitrate]);
        }
        ConverterVideoCodec::H264Qsv => {
            b.add(["-c:v", "h264_qsv", "-preset", "medium", "-b:v", &bitrate]);
        }
        ConverterVideoCodec::HevcQsv => {
            b.add(["-c:v", "hevc_qsv", "-preset", "medium", "-b:v", &bitrate]);
        }
        ConverterVideoCodec::Vp8 => {
            // libvpx needs an explicit bitrate cap next to CRF, otherwise it limits quality to 256 kbit/s
            b.add(["-c:v", "libvpx"]);
            crf_or_bitrate(&mut b, o, (4.0, 63.0), &["-b:v", "100M"]);
        }
        ConverterVideoCodec::Vp9 => {
            // "-b:v 0" switches VP9 to pure constant-quality mode
            b.add(["-c:v", "libvpx-vp9"]);
            crf_or_bitrate(&mut b, o, (0.0, 63.0), &["-b:v", "0"]);
        }
        ConverterVideoCodec::Av1 => {
            b.add(["-c:v", "libsvtav1"]);
            crf_or_bitrate(&mut b, o, (0.0, 63.0), &[]);
        }
        ConverterVideoCodec::Xvid => {
            b.add(["-c:v", "libxvid"]);
            // Xvid: bitrate mode, or a fixed quality scale
            if o.video_quality_use_bitrate {
                b.add_pair("-b:v", &bitrate);
            } else {
                b.add_pair("-q:v", clamp(o.video_quality, (1.0, 31.0)));
            }
        }
        ConverterVideoCodec::Gif => {
            // Two-pass palette inside one filter graph for better colors than the default GIF palette
            b.add(gif_palette_args("full", "sierra2_4a", 2.0));
        }
        ConverterVideoCodec::Webp => {
            b.add([
                "-c:v",
                "libwebp",
                "-lossless",
                "0",
                "-preset",
                "default",
                "-loop",
                "0",
            ]);
        }
        ConverterVideoCodec::Apng => {
            b.add(["-f", "apng", "-plays", "0"]);
        }
    }
    // 3. hvc1 tag: HEVC in MP4 plays in QuickTime/Safari only with this sample entry name
    let hevc = matches!(
        o.video_codec,
        ConverterVideoCodec::X265
            | ConverterVideoCodec::HevcNvenc
            | ConverterVideoCodec::HevcAmf
            | ConverterVideoCodec::HevcQsv
    );
    b.add_if(hevc, ["-tag:v", "hvc1"]);

    // 4. Audio encoder matched to the container; animated inputs have no audio track
    if !is_input_animation_only(&o.input_file_path) {
        add_audio_encoder(&mut b, o.video_codec);
    }
    // 5. Overwrite without asking (the caller already chose the output name), then the output path
    b.add(["-y", &o.output_file_path]);
    b.build()
}

/// The audio encoder that fits the container of `codec`.
fn add_audio_encoder(b: &mut ArgumentBuilder, codec: ConverterVideoCodec) {
    // Each codec has its own audio encoder settings
    match codec {
        ConverterVideoCodec::X264
        | ConverterVideoCodec::X265
        | ConverterVideoCodec::H264Nvenc
        | ConverterVideoCodec::HevcNvenc
        | ConverterVideoCodec::H264Amf
        | ConverterVideoCodec::HevcAmf
        | ConverterVideoCodec::H264Qsv
        | ConverterVideoCodec::HevcQsv => {
            b.add(["-c:a", "aac", "-b:a", "128k"]);
        }
        ConverterVideoCodec::Vp8 | ConverterVideoCodec::Vp9 => {
            b.add(["-c:a", "libvorbis", "-q:a", "3"]);
        }
        ConverterVideoCodec::Av1 => {
            b.add(["-c:a", "libopus", "-b:a", "128k"]);
        }
        ConverterVideoCodec::Xvid => {
            b.add(["-c:a", "libmp3lame", "-q:a", "4"]);
        }
        // GIF, WebP and APNG carry no audio
        ConverterVideoCodec::Gif | ConverterVideoCodec::Webp | ConverterVideoCodec::Apng => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(codec: ConverterVideoCodec) -> ConverterOptions {
        ConverterOptions {
            input_file_path: "C:\\in put.mov".into(),
            output_file_path: "C:\\out put.mp4".into(),
            video_codec: codec,
            video_quality: 23.0,
            video_quality_use_bitrate: false,
            video_quality_bitrate: 3000.0,
            use_custom_arguments: false,
            custom_arguments: String::new(),
        }
    }

    /// Covers: [FS-15]
    #[test]
    fn x264_with_crf_and_aac_audio() {
        // Ported: args.test.ts "x264 with CRF and AAC audio"
        assert_eq!(
            build_converter_args(&base(ConverterVideoCodec::X264)),
            [
                "-i",
                "C:\\in put.mov",
                "-c:v",
                "libx264",
                "-preset",
                "medium",
                "-crf",
                "23",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                "-c:a",
                "aac",
                "-b:a",
                "128k",
                "-y",
                "C:\\out put.mp4"
            ]
        );
    }

    /// Covers: [FS-15]
    #[test]
    fn clamps_quality_to_each_codec_range_and_honours_bitrate_mode() {
        // Ported: args.test.ts "clamps CRF/QScale to each codec's range and honours bitrate mode"
        let with = |codec, q: f64| ConverterOptions {
            video_quality: q,
            ..base(codec)
        };
        assert!(build_converter_args(&with(ConverterVideoCodec::Vp8, 1.0)).contains(&"4".to_owned()));
        assert!(build_converter_args(&with(ConverterVideoCodec::Vp9, 99.0)).contains(&"63".to_owned()));
        assert!(build_converter_args(&with(ConverterVideoCodec::Xvid, 0.0)).contains(&"1".to_owned()));
        let bitrate = ConverterOptions {
            video_quality_use_bitrate: true,
            ..base(ConverterVideoCodec::X265)
        };
        assert!(build_converter_args(&bitrate).contains(&"3000k".to_owned()));
        assert!(build_converter_args(&base(ConverterVideoCodec::X265)).contains(&"hvc1".to_owned()));
    }

    /// Covers: [FS-15]
    #[test]
    fn every_codec_produces_a_command_ending_with_the_output() {
        // Ported: args.test.ts "%s produces a command ending with -y <output>"
        for codec in CONVERTER_VIDEO_CODECS {
            let args = build_converter_args(&base(codec));
            assert_eq!(args[args.len() - 2..], ["-y", "C:\\out put.mp4"], "{codec:?}");
            assert_eq!(args[1], "C:\\in put.mov");
            assert!(
                ["mp4", "webm", "mkv", "avi", "gif", "webp", "apng"].contains(&converter_extension(codec))
            );
        }
    }

    /// Covers: [F-REC-12] [FS-11-03]
    #[test]
    fn gif_uses_palettegen_and_animation_only_inputs_get_no_audio() {
        // Ported: args.test.ts "[F-REC-12][FS-11-03] gif uses palettegen/paletteuse; animation-only inputs get no audio"
        let gif = ConverterOptions {
            input_file_path: "a.gif".into(),
            ..base(ConverterVideoCodec::Gif)
        };
        let expected = "palettegen=stats_mode=full[palette],[0:v][palette]paletteuse=dither=sierra2_4a";
        assert!(build_converter_args(&gif).contains(&expected.to_owned()));
        assert!(is_input_animation_only("a.APNG"));
        let x264 = ConverterOptions {
            input_file_path: "a.gif".into(),
            ..base(ConverterVideoCodec::X264)
        };
        assert!(!build_converter_args(&x264).contains(&"aac".to_owned()));
    }

    /// Covers: [FS-15]
    #[test]
    fn custom_arguments_replace_the_generated_ones() {
        // Ported: args.test.ts "custom arguments replace the generated ones"
        let o = ConverterOptions {
            use_custom_arguments: true,
            custom_arguments: "-i \"C:\\in put.mov\" -an \"C:\\o.mp4\"".into(),
            ..base(ConverterVideoCodec::X264)
        };
        assert_eq!(
            build_converter_args(&o),
            ["-i", "C:\\in put.mov", "-an", "C:\\o.mp4"]
        );
    }
}
