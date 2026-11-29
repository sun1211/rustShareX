//! Oracle test: the trimmer's argv and guards and the thumbnailer's planning against the recorded `$TS` cases.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use serde_json::Value;
use sx_tools_data::video::{
    Size, ThumbnailLocation, ThumbnailResultOptions, TrimRefusal, VideoSummary, VideoThumbnailOptions,
    build_trim_arguments, build_trim_command, check_trim, format_time_span, parse_trim_progress,
    plan_thumbnail_sheet, required_trim_extension, thumbnail_display_size, thumbnail_frame_name,
    thumbnail_output_directory, thumbnail_result_paths, thumbnail_seek_seconds, thumbnail_sheet_name,
    trim_log_tail, trim_temporary_name, trim_timestamp, video_info_text,
};

const TRIMMER: &str = include_str!("../../../fixtures/oracle/tools/trimmer.json");
const THUMBNAILER: &str = include_str!("../../../fixtures/oracle/tools/thumbnailer.json");

/// A text field.
fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap()
}

/// A number field.
fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap()
}

/// An unsigned field.
fn uint(v: &Value, key: &str) -> u32 {
    u32::try_from(v[key].as_u64().unwrap()).unwrap()
}

/// A text array as owned strings.
fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

/// A number that the exporter wrote as text for a non-finite value.
fn number_or_text(v: &Value) -> f64 {
    // `nan` and `inf` stand for what JSON cannot hold
    match v.as_str() {
        Some("nan") => f64::NAN,
        Some("inf") => f64::INFINITY,
        _ => v.as_f64().unwrap(),
    }
}

/// Covers: [F-TOOL-VID-02]
#[test]
fn trimmer_argv_timestamps_and_guards() {
    let doc: Value = serde_json::from_str(TRIMMER).unwrap();
    // The argv and the full command of every cut
    for row in doc["trimArgs"].as_array().unwrap() {
        let (input, output) = (text(row, "input"), text(row, "output"));
        let (start, end, precise) = (
            num(row, "start"),
            num(row, "end"),
            row["precise"].as_bool().unwrap(),
        );
        assert_eq!(
            build_trim_arguments(input, output, start, end, precise),
            strings(&row["args"]),
            "{row}"
        );
        assert_eq!(
            build_trim_command(input, output, start, end, precise),
            strings(&row["command"]),
            "{row}"
        );
    }
    // The timestamp format
    for row in doc["stamps"].as_array().unwrap() {
        // Documented difference: JS prints 1e21 and above with an exponent, `0.######` (and Rust) print every digit
        if num(row, "seconds") >= 1e21 {
            continue;
        }
        assert_eq!(trim_timestamp(num(row, "seconds")), text(row, "text"), "{row}");
    }
    // The guards, in order
    for row in doc["checks"].as_array().unwrap() {
        let refusal = check_trim(
            text(row, "input"),
            text(row, "output"),
            number_or_text(&row["start"]),
            number_or_text(&row["end"]),
            num(row, "duration"),
            row["precise"].as_bool().unwrap(),
        );
        // The `$TS` names of the refusals
        let name = refusal.map(|r| match r {
            TrimRefusal::Range => "range",
            TrimRefusal::SourceOverwrite => "source-overwrite",
            TrimRefusal::OutputExtension => "output-extension",
        });
        assert_eq!(name, row["refusal"].as_str(), "{row}");
    }
    // The extension the output must keep
    for row in doc["required"].as_array().unwrap() {
        assert_eq!(
            required_trim_extension(text(row, "input"), row["precise"].as_bool().unwrap()),
            text(row, "ext"),
            "{row}"
        );
    }
    assert_eq!(trim_temporary_name("ID", ".mp4"), text(&doc, "temp"));
    // The progress percent
    for row in doc["progress"].as_array().unwrap() {
        let actual = parse_trim_progress(text(row, "line"), num(row, "duration"));
        // Documented difference: JS `Number` reads hex ("0x10"); the original's double parse and Rust do not (FFmpeg never prints hex)
        if text(row, "line").contains("0x") {
            assert_eq!(actual, None);
            continue;
        }
        assert_eq!(actual, row["percent"].as_f64(), "{row}");
    }
    // The kept log tail
    for row in doc["tails"].as_array().unwrap() {
        let length = usize::try_from(row["length"].as_u64().unwrap()).unwrap();
        assert_eq!(
            trim_log_tail(&"x".repeat(length)).chars().count(),
            usize::try_from(row["tail"].as_u64().unwrap()).unwrap()
        );
    }
}

/// The options of a recorded case.
fn options_of(o: &Value) -> VideoThumbnailOptions {
    VideoThumbnailOptions {
        output_location: ThumbnailLocation::DefaultFolder,
        custom_output_directory: o["customOutputDirectory"].as_str().unwrap_or("").to_owned(),
        default_output_directory: None,
        image_format: o["imageFormat"].as_str().unwrap_or("PNG").to_owned(),
        thumbnail_count: o["thumbnailCount"]
            .as_u64()
            .map_or(0, |n| u32::try_from(n).unwrap()),
        filename_suffix: o["filenameSuffix"].as_str().unwrap_or("").to_owned(),
        random_frame: false,
        upload_thumbnails: false,
        keep_screenshots: false,
        open_directory: false,
        max_thumbnail_width: o["maxThumbnailWidth"]
            .as_u64()
            .map_or(0, |n| u32::try_from(n).unwrap()),
        combine_screenshots: true,
        padding: o["padding"].as_u64().map_or(0, |n| u32::try_from(n).unwrap()),
        spacing: o["spacing"].as_u64().map_or(0, |n| u32::try_from(n).unwrap()),
        column_count: o["columnCount"].as_u64().map_or(0, |n| u32::try_from(n).unwrap()),
        add_video_info: o["addVideoInfo"].as_bool().unwrap_or(false),
        add_timestamp: o["addTimestamp"].as_bool().unwrap_or(false),
        draw_shadow: o["drawShadow"].as_bool().unwrap_or(false),
        draw_border: o["drawBorder"].as_bool().unwrap_or(false),
    }
}

/// Covers: [F-TOOL-VID-01]
#[test]
fn thumbnailer_seek_names_sizes_and_text() {
    let doc: Value = serde_json::from_str(THUMBNAILER).unwrap();
    // The seek second of every frame, fixed and random
    for row in doc["seeks"].as_array().unwrap() {
        let r = num(row, "r");
        let seconds = thumbnail_seek_seconds(
            uint(row, "index"),
            uint(row, "count"),
            num(row, "duration"),
            row["random"].as_bool().unwrap(),
            &mut || r,
        );
        assert_eq!(seconds, row["seconds"].as_u64().unwrap(), "{row}");
    }
    // Frame and sheet names for every extension rule
    for row in doc["names"].as_array().unwrap() {
        assert_eq!(
            thumbnail_frame_name(text(row, "media"), 42, text(row, "format")),
            text(row, "frame"),
            "{row}"
        );
        assert_eq!(
            thumbnail_sheet_name(text(row, "media"), "_Thumbnail", text(row, "format")),
            text(row, "sheet"),
            "{row}"
        );
    }
    // The single-precision resize
    for row in doc["display"].as_array().unwrap() {
        let size = thumbnail_display_size(
            Size {
                width: uint(row, "w"),
                height: uint(row, "h"),
            },
            uint(row, "maxWidth"),
        );
        assert_eq!(
            (size.width, size.height),
            (uint(&row["size"], "width"), uint(&row["size"], "height")),
            "{row}"
        );
    }
    // The .NET TimeSpan text
    for row in doc["spans"].as_array().unwrap() {
        assert_eq!(format_time_span(num(row, "seconds")), text(row, "text"), "{row}");
    }
    // The info header
    for row in doc["infos"].as_array().unwrap() {
        let i = &row["info"];
        let info = VideoSummary {
            file_name: text(i, "fileName").to_owned(),
            duration_seconds: num(i, "durationSeconds"),
            bitrate_kbps: i["bitrateKbps"].as_u64().unwrap(),
            video_codec: i["videoCodec"].as_str().map(str::to_owned),
            width: i["width"].as_u64().map(|n| u32::try_from(n).unwrap()),
            height: i["height"].as_u64().map(|n| u32::try_from(n).unwrap()),
            fps: i["fps"].as_f64(),
            audio_codec: i["audioCodec"].as_str().map(str::to_owned),
        };
        assert_eq!(video_info_text(&info), text(row, "text"), "{row}");
    }
}

/// Covers: [F-TOOL-VID-01]
#[test]
fn thumbnailer_sheet_results_and_folders() {
    let doc: Value = serde_json::from_str(THUMBNAILER).unwrap();
    // The sheet layout
    for row in doc["sheets"].as_array().unwrap() {
        let sizes: Vec<Size> = row["sizes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| Size {
                width: uint(s, "width"),
                height: uint(s, "height"),
            })
            .collect();
        let stamps: Vec<f64> = row["stamps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_f64().unwrap())
            .collect();
        let info = text(row, "info");
        let plan = plan_thumbnail_sheet(
            &sizes,
            &stamps,
            &options_of(&row["options"]),
            Some(info),
            uint(row, "infoHeight"),
        );
        let p = &row["plan"];
        assert_eq!(
            (plan.width, plan.height, plan.cell_width, plan.cell_height),
            (
                uint(p, "width"),
                uint(p, "height"),
                uint(p, "cellWidth"),
                uint(p, "cellHeight")
            ),
            "{row}"
        );
        assert_eq!(
            (plan.shadow_offset, plan.draw_border),
            (uint(p, "shadowOffset"), p["drawBorder"].as_bool().unwrap()),
            "{row}"
        );
        assert_eq!(plan.info_text.as_deref(), p["infoText"].as_str(), "{row}");
        let cells = p["cells"].as_array().unwrap();
        assert_eq!(plan.cells.len(), cells.len(), "{row}");
        // Every cell: position, size and timestamp
        for (cell, expected) in plan.cells.iter().zip(cells) {
            assert_eq!(
                (cell.x, cell.y, cell.width, cell.height),
                (
                    uint(expected, "x"),
                    uint(expected, "y"),
                    uint(expected, "width"),
                    uint(expected, "height")
                ),
                "{row}"
            );
            assert_eq!(cell.timestamp, text(expected, "timestamp"), "{row}");
        }
    }
    // The result files and the frames to delete
    for row in doc["results"].as_array().unwrap() {
        let o = &row["options"];
        let options = ThumbnailResultOptions {
            filename_suffix: text(o, "filenameSuffix").to_owned(),
            image_format: text(o, "imageFormat").to_owned(),
            keep_screenshots: o["keepScreenshots"].as_bool().unwrap(),
            combine_screenshots: o["combineScreenshots"].as_bool().unwrap(),
        };
        let result = thumbnail_result_paths(
            text(row, "folder"),
            text(row, "media"),
            &strings(&row["frames"]),
            &options,
        );
        assert_eq!(result.results, strings(&row["result"]["results"]), "{row}");
        assert_eq!(
            result.delete_after,
            strings(&row["result"]["deleteAfter"]),
            "{row}"
        );
    }
    // The output folder of each location type
    for row in doc["dirs"].as_array().unwrap() {
        let o = &row["options"];
        let mut options = options_of(&Value::Null);
        options.custom_output_directory = text(o, "customOutputDirectory").to_owned();
        options.default_output_directory = o["defaultOutputDirectory"].as_str().map(str::to_owned);
        // An unknown location falls back to the default folder like `$TS`
        options.output_location = match text(o, "outputLocation") {
            "ParentFolder" => ThumbnailLocation::ParentFolder,
            "CustomFolder" => ThumbnailLocation::CustomFolder,
            _ => ThumbnailLocation::DefaultFolder,
        };
        let dir = thumbnail_output_directory(&options, text(row, "media"), &|p| p.replace("%y", "2024"));
        assert_eq!(dir, text(row, "dir"), "{row}");
    }
}
