//! Oracle test: converter, GIF palette and thumbnail argv against the recorded `$TS` cases.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use serde_json::Value;
use sx_ffmpeg::converter::{
    CONVERTER_VIDEO_CODECS, ConverterOptions, ConverterVideoCodec, build_converter_args, converter_extension,
    is_input_animation_only,
};
use sx_ffmpeg::{build_gif_palette_filter, build_thumbnail_args, gif_palette_args, time_slice};

const ORACLE: &str = include_str!("../../../fixtures/oracle/ffmpeg/converter.json");

/// The document of the corpus.
fn doc() -> Value {
    serde_json::from_str(ORACLE).unwrap()
}

/// A text field.
fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap()
}

/// A text array as owned strings.
fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

/// The codec of its `$TS` name.
fn codec_of(name: &str) -> ConverterVideoCodec {
    // One arm per `$TS` codec id
    match name {
        "x264" => ConverterVideoCodec::X264,
        "x265" => ConverterVideoCodec::X265,
        "h264_nvenc" => ConverterVideoCodec::H264Nvenc,
        "hevc_nvenc" => ConverterVideoCodec::HevcNvenc,
        "h264_amf" => ConverterVideoCodec::H264Amf,
        "hevc_amf" => ConverterVideoCodec::HevcAmf,
        "h264_qsv" => ConverterVideoCodec::H264Qsv,
        "hevc_qsv" => ConverterVideoCodec::HevcQsv,
        "vp8" => ConverterVideoCodec::Vp8,
        "vp9" => ConverterVideoCodec::Vp9,
        "av1" => ConverterVideoCodec::Av1,
        "xvid" => ConverterVideoCodec::Xvid,
        "gif" => ConverterVideoCodec::Gif,
        "webp" => ConverterVideoCodec::Webp,
        "apng" => ConverterVideoCodec::Apng,
        other => panic!("unknown codec {other}"),
    }
}

/// Covers: [F-REC-12], [FS-11-03]
#[test]
fn converter_argv_matches_the_recorded_cases() {
    let doc = doc();
    let cases = doc["converter"].as_array().unwrap();
    let mut failures = Vec::new();
    // Every recorded case must match; collect them all
    for (n, case) in cases.iter().enumerate() {
        let o = &case["options"];
        let options = ConverterOptions {
            input_file_path: text(o, "inputFilePath").to_owned(),
            output_file_path: text(o, "outputFilePath").to_owned(),
            video_codec: codec_of(text(o, "videoCodec")),
            video_quality: o["videoQuality"].as_f64().unwrap(),
            video_quality_use_bitrate: o["videoQualityUseBitrate"].as_bool().unwrap(),
            video_quality_bitrate: o["videoQualityBitrate"].as_f64().unwrap(),
            use_custom_arguments: o["useCustomArguments"].as_bool().unwrap_or(false),
            custom_arguments: o["customArguments"].as_str().unwrap_or("").to_owned(),
        };
        let actual = build_converter_args(&options);
        // A mismatch of the argv or of the animation rule is a divergence
        if actual != strings(&case["args"])
            || is_input_animation_only(&options.input_file_path) != case["animationOnly"].as_bool().unwrap()
        {
            failures.push(format!("#{n} {o}\n   ts   {}\n   rust {actual:?}", case["args"]));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} diverge:\n{}",
        failures.len(),
        cases.len(),
        failures.iter().take(5).cloned().collect::<Vec<_>>().join("\n")
    );
    // 15 codecs x 9 qualities x (1 + 3 bitrates) x 6 inputs, plus the 5 custom-argument cases
    assert_eq!(cases.len(), 15 * 9 * 4 * 6 + 5, "count stays what was exported");
}

/// Covers: [F-REC-12]
#[test]
fn converter_extensions_gif_and_thumbnail_argv() {
    let doc = doc();
    // The extension of every codec
    for row in doc["extensions"].as_array().unwrap() {
        assert_eq!(
            converter_extension(codec_of(text(row, "codec"))),
            text(row, "extension")
        );
    }
    assert_eq!(
        doc["extensions"].as_array().unwrap().len(),
        CONVERTER_VIDEO_CODECS.len()
    );
    // The palette filter and its argv
    for row in doc["gif"].as_array().unwrap() {
        let bayer = row["bayer"].as_f64().unwrap();
        assert_eq!(
            build_gif_palette_filter(text(row, "statsMode"), text(row, "dither"), bayer),
            text(row, "filter")
        );
        assert_eq!(
            gif_palette_args(text(row, "statsMode"), text(row, "dither"), bayer),
            strings(&row["args"])
        );
    }
    // One frame per seek time
    for row in doc["thumbnailArgs"].as_array().unwrap() {
        let seconds = row["seconds"].as_f64().unwrap();
        assert_eq!(
            build_thumbnail_args(text(row, "media"), seconds, text(row, "output")),
            strings(&row["args"])
        );
    }
    // The slice truncates like the C# int cast
    for row in doc["slices"].as_array().unwrap() {
        let count = u32::try_from(row["count"].as_u64().unwrap()).unwrap();
        assert_eq!(
            time_slice(row["duration"].as_f64().unwrap(), count),
            Some(row["slice"].as_u64().unwrap()),
            "{row}"
        );
    }
}
