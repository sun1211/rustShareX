//! Video thumbnailer plan, video trimmer plan and the three window models.
//!
//! Ported from: `$TS packages/core/test/tools/video-tools.test.ts` (ids F-TOOL-VID-01 and F-TOOL-VID-02). Drawing
//! the sheet and running FFmpeg are not part of this crate, so those cases cover the plan only, as in `$TS`.

use sx_ffmpeg::ConverterVideoCodec;
use sx_tools_data::video::{
    ConverterForm, ConverterStatus, LimitKey, Size, ThumbnailLocation, ThumbnailResultOptions,
    ThumbnailStatus, TrimRefusal, TrimSelection, TrimStatus, VideoSummary, VideoThumbnailOptions,
    build_thumbnail_args, build_trim_arguments, build_trim_command, can_create_thumbnails,
    can_start_conversion, check_trim, clamp_bitrate, clamp_selection, clamp_thumbnail_value,
    converter_codec_label, converter_options_of, converter_status_after, default_quality, format_time_span,
    format_trim_time, offers_bitrate_choice, parse_trim_progress, parse_trim_time, plan_thumbnail_sheet,
    quality_range, required_trim_extension, thumbnail_display_size, thumbnail_frame_name,
    thumbnail_output_directory, thumbnail_result_paths, thumbnail_seek_seconds, thumbnail_sheet_name,
    thumbnail_status_after, trim_log_tail, trim_output_suggestion, trim_status_after, trim_temporary_name,
    trim_timestamp, uses_bitrate, video_converter_output_path, video_info_text,
};

/// Strings from literals.
fn strs(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// Covers: [F-TOOL-VID-01]
#[test]
fn seek_seconds_are_whole_second_slices() {
    // Ported: "spaces thumbnails by whole-second slices: duration / count"
    // 100 s, 4 thumbnails: slice 25: 25, 50, 75, 100
    let got: Vec<u64> = (0..4)
        .map(|i| thumbnail_seek_seconds(i, 4, 100.0, false, &mut || 0.0))
        .collect();
    assert_eq!(got, [25, 50, 75, 100]);
    // Fractions of a slice are dropped
    assert_eq!(thumbnail_seek_seconds(0, 3, 10.0, false, &mut || 0.0), 3);
    // No thumbnails requested: the slice is zero instead of a division by zero
    assert_eq!(thumbnail_seek_seconds(0, 0, 10.0, false, &mut || 0.0), 0);
}

/// Covers: [F-TOOL-VID-01]
#[test]
fn random_frames_fall_in_the_slice() {
    // Ported: "random frames fall inside the i-th slice of a (count + 2)-way split"
    // 60 s, 4 thumbnails: slice 10; thumbnail 0 is in [10, 20), random 0.5 -> 15
    assert_eq!(thumbnail_seek_seconds(0, 4, 60.0, true, &mut || 0.5), 15);
    assert_eq!(thumbnail_seek_seconds(3, 4, 60.0, true, &mut || 0.0), 40);
}

/// Covers: [F-TOOL-VID-01]
#[test]
fn frame_argv_and_names() {
    // Ported: "builds the frame argv without a shell and the file names of frames and sheet"
    assert_eq!(
        build_thumbnail_args("C:\\my video.mp4", 25.0, "C:\\t\\a-25.png"),
        strs(&[
            "-ss",
            "25",
            "-i",
            "C:\\my video.mp4",
            "-f",
            "image2",
            "-vframes",
            "1",
            "-y",
            "C:\\t\\a-25.png"
        ])
    );
    // Frame: <media>-<seconds>.<ext>; sheet: <media><suffix>.<ext>; JPEG uses the jpg extension
    assert_eq!(
        thumbnail_frame_name("C:\\v\\movie.mkv", 25, "JPEG"),
        "movie-25.jpg"
    );
    assert_eq!(
        thumbnail_sheet_name("C:\\v\\movie.mkv", "_Thumbnail", "PNG"),
        "movie_Thumbnail.png"
    );
    // GIF and BMP keep their name; anything else is PNG; a name without extension stays whole
    assert_eq!(thumbnail_sheet_name("/v/clip", "_t", "bmp"), "clip_t.bmp");
    assert_eq!(thumbnail_sheet_name("/v/clip", "_t", "TIFF"), "clip_t.png");
}

/// Covers: [F-TOOL-VID-01]
#[test]
fn output_folder_from_location() {
    // Ported: "picks the output folder from the location type"
    let options = |location| VideoThumbnailOptions {
        output_location: location,
        custom_output_directory: "%mypictures%\\x".into(),
        default_output_directory: Some("D:\\Shots".into()),
        ..VideoThumbnailOptions::default()
    };
    let expand = |p: &str| p.replace("%mypictures%", "C:\\Pics");
    let dir = |l| thumbnail_output_directory(&options(l), "C:\\v\\a.mp4", &expand);
    assert_eq!(dir(ThumbnailLocation::DefaultFolder), "D:\\Shots");
    assert_eq!(dir(ThumbnailLocation::ParentFolder), "C:\\v");
    assert_eq!(dir(ThumbnailLocation::CustomFolder), "C:\\Pics\\x");
    // A rooted file name has the root as its folder; no folder at all gives ""
    let parent = options(ThumbnailLocation::ParentFolder);
    assert_eq!(thumbnail_output_directory(&parent, "/a.mp4", &expand), "/");
    assert_eq!(thumbnail_output_directory(&parent, "a.mp4", &expand), "");
}

/// Covers: [F-TOOL-VID-01]
#[test]
fn time_spans_and_info_header() {
    // Ported: "formats time spans like TimeSpan.ToString and the info header with the unpadded seconds quirk"
    assert_eq!(
        [
            format_time_span(80.0),
            format_time_span(3725.0),
            format_time_span(90000.0)
        ],
        ["00:01:20", "01:02:05", "1.01:00:00"]
    );
    // Duration uses hh:mm:s -> 1 h 2 min 5 s prints "01:02:5"
    let full = VideoSummary {
        file_name: "a.mp4".into(),
        duration_seconds: 3725.0,
        bitrate_kbps: 1200,
        video_codec: Some("h264".into()),
        width: Some(1920),
        height: Some(1080),
        fps: Some(29.97),
        audio_codec: Some("aac".into()),
    };
    assert_eq!(
        video_info_text(&full),
        "Filename: a.mp4, Duration: 01:02:5, Bitrate: 1200 kb/s, Video codec: h264, Resolution: 1920x1080, FPS: 29.97, Audio codec: aac"
    );
    // No codecs: summary only
    let bare = VideoSummary {
        file_name: "a.mp4".into(),
        duration_seconds: 5.0,
        bitrate_kbps: 1,
        video_codec: None,
        width: None,
        height: None,
        fps: None,
        audio_codec: None,
    };
    assert_eq!(
        video_info_text(&bare),
        "Filename: a.mp4, Duration: 00:00:5, Bitrate: 1 kb/s"
    );
    // FPS 25.00 prints as 25
    let video = VideoSummary {
        video_codec: Some("vp9".into()),
        width: Some(2),
        height: Some(2),
        fps: Some(25.0),
        ..bare
    };
    assert!(video_info_text(&video).contains("FPS: 25"));
    assert!(!video_info_text(&video).contains("FPS: 25."));
}

/// Covers: [F-TOOL-VID-01]
#[test]
fn display_size_keeps_the_ratio() {
    // Ported: "shrinks wide thumbnails to the max width keeping the ratio"
    let size = |w, h| Size { width: w, height: h };
    // 1920x1080 at max 512 -> 512 x 288; narrower or 0 stays
    assert_eq!(thumbnail_display_size(size(1920, 1080), 512), size(512, 288));
    assert_eq!(thumbnail_display_size(size(400, 300), 512), size(400, 300));
    assert_eq!(thumbnail_display_size(size(1920, 1080), 0), size(1920, 1080));
}

/// Covers: [F-TOOL-VID-01]
#[test]
fn sheet_layout() {
    // Ported: "lays out the sheet: padding, spacing, info header, partial last row, timestamps"
    let options = VideoThumbnailOptions {
        column_count: 3,
        padding: 10,
        spacing: 10,
        max_thumbnail_width: 0,
        draw_shadow: true,
        draw_border: false,
        ..VideoThumbnailOptions::default()
    };
    let sizes = vec![
        Size {
            width: 100,
            height: 50
        };
        5
    ];
    let plan = plan_thumbnail_sheet(
        &sizes,
        &[10.0, 20.0, 30.0, 40.0, 3700.0],
        &options,
        Some("info"),
        14,
    );
    // 1. Width = 10*2 + 100*3 + 2*10 = 340; height = 10*3 + 14 + 50*2 + 1*10 = 154
    assert_eq!((plan.width, plan.height), (340, 154));
    // 2. Cells start under the info header at padding*2 + 14 = 34, then one row (50 + 10) lower
    assert_eq!(
        (plan.cells[0].x, plan.cells[0].y, plan.cells[0].timestamp.as_str()),
        (10, 34, "00:00:10")
    );
    assert_eq!(
        (plan.cells[3].x, plan.cells[3].y, plan.cells[3].timestamp.as_str()),
        (10, 94, "00:00:40")
    );
    // 3. Five thumbnails, last row partial; fifth timestamp over an hour; shadow offset 3, no border
    assert_eq!(plan.cells.len(), 5);
    assert_eq!(plan.cells[4].timestamp, "01:01:40");
    assert_eq!(
        (plan.shadow_offset, plan.draw_border, plan.info_text.as_deref()),
        (3, false, Some("info"))
    );
    // Without video info the header height is dropped
    let no_info = VideoThumbnailOptions {
        add_video_info: false,
        ..options.clone()
    };
    let bare = plan_thumbnail_sheet(&sizes, &[], &no_info, Some("info"), 14);
    assert_eq!((bare.height, bare.info_text, bare.cells[0].y), (140, None, 20));
    // A zero column count is treated as one column; no thumbnails make no cells
    let one = VideoThumbnailOptions {
        column_count: 0,
        ..options
    };
    assert_eq!(plan_thumbnail_sheet(&sizes, &[], &one, None, 0).cells[1].x, 10);
    assert!(plan_thumbnail_sheet(&[], &[], &one, None, 0).cells.is_empty());
}

/// Covers: [F-TOOL-VID-01]
#[test]
fn result_paths_and_deletion() {
    // Ported: "returns the sheet and deletes the frames unless kept; separate frames are the results"
    let base = ThumbnailResultOptions {
        filename_suffix: "_Thumbnail".into(),
        image_format: "PNG".into(),
        keep_screenshots: false,
        combine_screenshots: true,
    };
    let frames = strs(&["D:\\o\\a-1.png", "D:\\o\\a-2.png"]);
    let result = thumbnail_result_paths("D:\\o", "C:\\v\\a.mp4", &frames, &base);
    assert_eq!(
        (result.results, result.delete_after),
        (strs(&["D:\\o\\a_Thumbnail.png"]), frames.clone())
    );
    let kept = ThumbnailResultOptions {
        keep_screenshots: true,
        ..base.clone()
    };
    assert!(
        thumbnail_result_paths("D:\\o", "C:\\v\\a.mp4", &frames, &kept)
            .delete_after
            .is_empty()
    );
    let separate = ThumbnailResultOptions {
        combine_screenshots: false,
        ..base.clone()
    };
    let result = thumbnail_result_paths("D:\\o", "C:\\v\\a.mp4", &frames, &separate);
    assert_eq!(
        (result.results, result.delete_after),
        (frames.clone(), Vec::new())
    );
    let none = thumbnail_result_paths("D:\\o", "C:\\v\\a.mp4", &[], &base);
    assert!(none.results.is_empty() && none.delete_after.is_empty());
}

/// Covers: [F-TOOL-VID-02]
#[test]
fn trim_timestamps() {
    // Ported: "prints timestamps with up to six decimals and no trailing zeros"
    assert_eq!(
        [
            trim_timestamp(1.5),
            trim_timestamp(10.0),
            trim_timestamp(0.1234567),
            trim_timestamp(2.000001)
        ],
        ["1.5", "10", "0.123457", "2.000001"]
    );
    // Negative zero prints as 0
    assert_eq!(trim_timestamp(-0.0), "0");
}

/// Covers: [F-TOOL-VID-02]
#[test]
fn fast_trim_argv() {
    // Ported: "builds the fast (stream copy) argv"
    assert_eq!(
        build_trim_arguments("in.mkv", "out.mkv", 1.5, 4.0, false),
        strs(&[
            "-v",
            "error",
            "-ss",
            "1.5",
            "-i",
            "in.mkv",
            "-t",
            "2.5",
            "-map",
            "0:V:0",
            "-map",
            "0:a?",
            "-map_chapters",
            "-1",
            "-map",
            "0:s?",
            "-c",
            "copy",
            "-avoid_negative_ts",
            "make_zero",
            "-progress",
            "pipe:1",
            "-nostats",
            "-n",
            "out.mkv"
        ])
    );
}

/// Covers: [F-TOOL-VID-02]
#[test]
fn precise_trim_argv_and_prefix() {
    // Ported: "builds the precise (re-encode) argv and the command prefix"
    let args = build_trim_arguments("in.mov", "out.mp4", 0.0, 10.0, true);
    let has = |s: &str| args.iter().any(|a| a == s);
    // H.264 + AAC, even-size pad, faststart, and no subtitle map
    assert_eq!(
        [
            has("libx264"),
            has("pad=ceil(iw/2)*2:ceil(ih/2)*2"),
            has("+faststart"),
            has("0:s?")
        ],
        [true, true, true, false]
    );
    assert_eq!(
        build_trim_command("in.mov", "out.mp4", 0.0, 10.0, true)[..2],
        strs(&["-hide_banner", "-nostdin"])[..]
    );
}

/// Covers: [F-TOOL-VID-02]
#[test]
fn trim_guards() {
    // Ported: "guards range, source overwrite and output extension"
    // Bad ranges: negative start, empty, past the end, NaN
    for (start, end) in [(-1.0, 5.0), (5.0, 5.0), (0.0, 11.0), (f64::NAN, 5.0)] {
        assert_eq!(
            check_trim("a.mp4", "b.mp4", start, end, 10.0, false),
            Some(TrimRefusal::Range)
        );
    }
    // Same file ignoring case; wrong container for a copy and for a precise cut; fine otherwise
    assert_eq!(
        check_trim("a.mp4", "A.MP4", 0.0, 5.0, 10.0, false),
        Some(TrimRefusal::SourceOverwrite)
    );
    assert_eq!(
        check_trim("a.mkv", "b.mp4", 0.0, 5.0, 10.0, false),
        Some(TrimRefusal::OutputExtension)
    );
    assert_eq!(
        check_trim("a.mkv", "b.mkv", 0.0, 5.0, 10.0, true),
        Some(TrimRefusal::OutputExtension)
    );
    assert_eq!(check_trim("a.mkv", "b.MKV", 0.0, 5.0, 10.0, false), None);
    assert_eq!(check_trim("a.mkv", "b.mp4", 0.0, 5.0, 10.0, true), None);
    assert_eq!(required_trim_extension("C:\\x.y\\clip", false), "");
    assert_eq!(required_trim_extension("a.webm", true), ".mp4");
}

/// Covers: [F-TOOL-VID-02]
#[test]
fn progress_lines_and_log_tail() {
    // Ported: "parses progress lines and keeps the last 32 KB of the log"
    // 5 s of 10 s -> 50 %; other keys, N/A and empty values are ignored; too long is clamped
    assert_eq!(parse_trim_progress("out_time_us=5000000", 10.0), Some(50.0));
    assert_eq!(parse_trim_progress("frame=3", 10.0), None);
    assert_eq!(parse_trim_progress("out_time_us=N/A", 10.0), None);
    assert_eq!(parse_trim_progress("out_time_us=99000000", 10.0), Some(100.0));
    assert_eq!(parse_trim_progress("out_time_us=", 10.0), None);
    assert_eq!(parse_trim_progress("out_time_us=-5000000", 10.0), Some(0.0));
    assert_eq!(trim_log_tail(&"x".repeat(40_000)).len(), 32_768);
    assert_eq!(trim_log_tail("short"), "short");
    assert_eq!(trim_temporary_name("id", ".mp4"), ".sharex-trim-id.mp4");
    // The tail keeps the end of the log
    assert!(trim_log_tail(&format!("{}END", "x".repeat(40_000))).ends_with("xEND"));
}

/// Covers: [F-TOOL-VID-02]
#[test]
fn trimmer_window_model() {
    // Rust-added coverage of trimmer/model.ts (no `$TS` case): time text, parsing, selection and names
    assert_eq!(
        [
            format_trim_time(1.5),
            format_trim_time(3725.25),
            format_trim_time(-3.0),
            format_trim_time(f64::NAN)
        ],
        ["00:01.500", "1:02:05.250", "00:00.000", "00:00.000"]
    );
    assert_eq!(parse_trim_time("1:02:05.25"), Some(3725.25));
    assert_eq!(parse_trim_time(" 90 "), Some(90.0));
    assert_eq!(parse_trim_time("2:5"), Some(125.0));
    // Not times: letters, four parts, three-digit minutes after a colon, empty
    for bad in ["abc", "1:2:3:4", "1:234", ""] {
        assert_eq!(parse_trim_time(bad), None);
    }
    let kept = clamp_selection(
        TrimSelection {
            start: -5.0,
            end: 99.0,
        },
        10.0,
        0.001,
    );
    assert_eq!(
        kept,
        TrimSelection {
            start: 0.0,
            end: 10.0
        }
    );
    let tight = clamp_selection(
        TrimSelection {
            start: 10.0,
            end: 10.0,
        },
        10.0,
        0.001,
    );
    assert!((tight.start - 9.999).abs() < 1e-9 && (tight.end - 10.0).abs() < 1e-9);
    assert_eq!(
        trim_output_suggestion("/v.x/video.mkv", false),
        "/v.x/video-trimmed.mkv"
    );
    assert_eq!(
        trim_output_suggestion("/v.x/video.mkv", true),
        "/v.x/video-trimmed.mp4"
    );
    assert_eq!(
        trim_output_suggestion("/v.x/video", false),
        "/v.x/video-trimmed.mp4"
    );
    assert_eq!(
        trim_status_after(true, Some("o.mp4"), None, None),
        TrimStatus::Saved {
            output: "o.mp4".into()
        }
    );
    assert_eq!(
        trim_status_after(false, None, None, Some("cancelled")),
        TrimStatus::Cancelled
    );
    assert_eq!(
        trim_status_after(false, None, None, Some("ffmpeg")),
        TrimStatus::NoFfmpeg
    );
    assert_eq!(
        trim_status_after(false, None, Some("boom"), None),
        TrimStatus::Failed {
            message: "boom".into()
        }
    );
}

/// Covers: [F-TOOL-VID-01]
#[test]
fn thumbnailer_window_model() {
    // Rust-added coverage of thumbnailer/model.ts (no `$TS` case): limits, create guard, status
    assert_eq!(clamp_thumbnail_value(LimitKey::ThumbnailCount, 0.0), 1);
    assert_eq!(clamp_thumbnail_value(LimitKey::ThumbnailCount, 250.9), 100);
    assert_eq!(clamp_thumbnail_value(LimitKey::MaxThumbnailWidth, f64::NAN), 0);
    assert_eq!(clamp_thumbnail_value(LimitKey::ColumnCount, 3.9), 3);
    let custom = VideoThumbnailOptions {
        output_location: ThumbnailLocation::CustomFolder,
        custom_output_directory: "  ".into(),
        ..VideoThumbnailOptions::default()
    };
    assert!(!can_create_thumbnails("a.mp4", &custom, false));
    assert!(can_create_thumbnails(
        "a.mp4",
        &VideoThumbnailOptions::default(),
        false
    ));
    assert!(!can_create_thumbnails(
        "",
        &VideoThumbnailOptions::default(),
        false
    ));
    assert!(!can_create_thumbnails(
        "a.mp4",
        &VideoThumbnailOptions::default(),
        true
    ));
    assert_eq!(
        thumbnail_status_after(false, &[], None, Some("ffmpeg")),
        ThumbnailStatus::NoFfmpeg
    );
    assert_eq!(
        thumbnail_status_after(true, &strs(&["a"]), None, None),
        ThumbnailStatus::Done { files: strs(&["a"]) }
    );
}

/// Covers: [F-TOOL-VID-01]
#[test]
fn converter_window_model() {
    // Rust-added coverage of converter/model.ts (no `$TS` case)
    assert_eq!(
        converter_codec_label(ConverterVideoCodec::H264Qsv),
        "H.264 (Quick Sync)"
    );
    assert_eq!(quality_range(ConverterVideoCodec::Vp8), (4, 63));
    assert_eq!(quality_range(ConverterVideoCodec::Gif), (0, 51));
    assert_eq!(default_quality(ConverterVideoCodec::X264), 23);
    assert_eq!(default_quality(ConverterVideoCodec::Xvid), 30);
    // Hardware encoders are bitrate-only; x264 offers both; GIF has neither
    assert!(uses_bitrate(ConverterVideoCodec::H264Nvenc, false));
    assert!(!uses_bitrate(ConverterVideoCodec::X264, false));
    assert!(uses_bitrate(ConverterVideoCodec::X264, true));
    assert!(
        offers_bitrate_choice(ConverterVideoCodec::X264)
            && !offers_bitrate_choice(ConverterVideoCodec::H264Amf)
    );
    assert!(!uses_bitrate(ConverterVideoCodec::Gif, false));
    assert_eq!(
        (
            clamp_bitrate(5.0),
            clamp_bitrate(1_000_000.0),
            clamp_bitrate(1234.5)
        ),
        (100, 100_000, 1235)
    );
    let join = |a: &str, b: &str| format!("{a}/{b}");
    assert_eq!(
        video_converter_output_path(&join, " /out ", " clip ", ConverterVideoCodec::Vp9),
        "/out/clip.webm"
    );
    assert_eq!(
        video_converter_output_path(&join, "", "clip", ConverterVideoCodec::Vp9),
        ""
    );
    assert_eq!(
        video_converter_output_path(&join, "/o", "  ", ConverterVideoCodec::Vp9),
        ""
    );
    assert!(
        can_start_conversion("a", "b", false)
            && !can_start_conversion("", "b", false)
            && !can_start_conversion("a", "b", true)
    );
    let form = ConverterForm {
        input: "a.mp4".into(),
        output: "b.mkv".into(),
        codec: ConverterVideoCodec::H264Nvenc,
        quality: 23.0,
        use_bitrate: false,
        bitrate: 50.0,
    };
    let options = converter_options_of(&form);
    assert!(options.video_quality_use_bitrate);
    assert_eq!(options.video_quality_bitrate, 100.0);
    assert_eq!(
        converter_status_after(true, Some("b.mkv"), None, None),
        ConverterStatus::Done {
            output: "b.mkv".into()
        }
    );
    assert_eq!(
        converter_status_after(false, None, None, Some("cancelled")),
        ConverterStatus::Stopped
    );
}
