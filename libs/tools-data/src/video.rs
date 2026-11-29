//! Video tools: the thumbnailer's plan and window model, the trimmer's FFmpeg argv, guards and progress parser,
//! and the converter's window model.
//!
//! Original: `VideoThumbnailer`, `VideoThumbnailOptions`, `VideoTrimmerService`, `VideoTrimmerViewModel`,
//! `VideoConverterViewModel`.
//! Ported from: `$TS packages/core/src/features/tools/video-thumbnailer/{plan,model}.ts`,
//! `video-trimmer/{plan,model}.ts` and `video-converter/model.ts`. Drawing the sheet (`sheet.ts`) and running
//! FFmpeg belong to the imaging and process layers, not to this crate.

use sx_ffmpeg::{ConverterOptions, ConverterVideoCodec, converter_extension, time_slice};

pub use sx_ffmpeg::build_thumbnail_args;

/// Original: the per-frame FFmpeg timeout.
pub const THUMBNAIL_FRAME_TIMEOUT_MS: u64 = 30_000;

/// Original: the stderr log kept for the error message.
pub const MAX_FFMPEG_LOG_LENGTH: usize = 32_768;

/// Pixel size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// Where the thumbnails are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThumbnailLocation {
    /// The configured screenshots folder.
    DefaultFolder,
    /// Next to the video.
    ParentFolder,
    /// The user's own folder.
    CustomFolder,
}

/// Original: `VideoThumbnailOptions` (with the default folder resolved by the caller).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoThumbnailOptions {
    /// Where to write.
    pub output_location: ThumbnailLocation,
    /// Folder for [`ThumbnailLocation::CustomFolder`] (may hold `%variables%`).
    pub custom_output_directory: String,
    /// Folder for [`ThumbnailLocation::DefaultFolder`], when one is configured.
    pub default_output_directory: Option<String>,
    /// Image format name (`PNG`, `JPEG`, ...).
    pub image_format: String,
    /// Number of frames.
    pub thumbnail_count: u32,
    /// Suffix of the sheet's file name.
    pub filename_suffix: String,
    /// Pick a random frame inside each slice.
    pub random_frame: bool,
    /// Upload the result.
    pub upload_thumbnails: bool,
    /// Keep the single frames after combining.
    pub keep_screenshots: bool,
    /// Open the folder afterwards.
    pub open_directory: bool,
    /// Widest thumbnail; 0 means no resize.
    pub max_thumbnail_width: u32,
    /// Combine the frames into one sheet.
    pub combine_screenshots: bool,
    /// Sheet padding.
    pub padding: u32,
    /// Space between cells.
    pub spacing: u32,
    /// Cells per row.
    pub column_count: u32,
    /// Draw the video info header.
    pub add_video_info: bool,
    /// Draw a timestamp on each cell.
    pub add_timestamp: bool,
    /// Draw a shadow behind each cell.
    pub draw_shadow: bool,
    /// Draw a border around each cell.
    pub draw_border: bool,
}

impl Default for VideoThumbnailOptions {
    /// The `$TS` `createVideoThumbnailOptions` defaults.
    fn default() -> Self {
        Self {
            output_location: ThumbnailLocation::DefaultFolder,
            custom_output_directory: String::new(),
            default_output_directory: None,
            image_format: "PNG".to_owned(),
            thumbnail_count: 9,
            filename_suffix: "_Thumbnail".to_owned(),
            random_frame: false,
            upload_thumbnails: true,
            keep_screenshots: false,
            open_directory: false,
            max_thumbnail_width: 512,
            combine_screenshots: true,
            padding: 10,
            spacing: 10,
            column_count: 3,
            add_video_info: true,
            add_timestamp: true,
            draw_shadow: true,
            draw_border: true,
        }
    }
}

/// Whether a character separates path parts.
fn is_separator(c: char) -> bool {
    c == '/' || c == '\\'
}

/// The file name without its folder and its last extension (a leading dot is not an extension).
fn file_name_without_extension(path: &str) -> &str {
    // 1. The name starts after the last separator of either style
    let name = match path.rfind(is_separator) {
        Some(index) => &path[index + 1..],
        None => path,
    };
    // 2. Strip the last dot unless it is the first character
    match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    }
}

/// The folder of a path: the text before the last separator, the root itself for a rooted name, else empty.
fn directory_of(path: &str) -> &str {
    match path.rfind(is_separator) {
        // 1. A separator at the very start is the root
        Some(0) => &path[..1],
        // 2. Otherwise the folder is everything before the separator
        Some(index) => &path[..index],
        // 3. A bare name has no folder
        None => "",
    }
}

/// Whether a path starts with a root (`/`, `\` or `C:\`).
fn is_rooted(path: &str) -> bool {
    let bytes = path.as_bytes();
    // 1. An optional drive letter and colon
    let start = if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        2
    } else {
        0
    };
    // 2. Then a separator
    matches!(bytes.get(start), Some(b'/' | b'\\'))
}

/// Joins a folder and a name, using the folder's own separator style; a rooted name stands alone.
fn combine_path(folder: &str, name: &str) -> String {
    // 1. Nothing to join with
    if folder.is_empty() || is_rooted(name) {
        return name.to_owned();
    }
    // 2. Already ends with a separator: no extra one
    if folder.ends_with(is_separator) {
        return format!("{folder}{name}");
    }
    // 3. Backslash only when the folder uses backslashes exclusively
    let separator = if folder.contains('\\') && !folder.contains('/') {
        '\\'
    } else {
        '/'
    };
    format!("{folder}{separator}{name}")
}

/// Original: the image extension of a format name.
fn thumbnail_image_extension(format: &str) -> String {
    let lower = format.to_lowercase();
    match lower.as_str() {
        // JPEG is written as `.jpg`
        "jpeg" | "jpg" => "jpg".to_owned(),
        // GIF and BMP keep their name
        "gif" | "bmp" => lower,
        // Everything else is PNG
        _ => "png".to_owned(),
    }
}

/// Seconds into the video of the frame `index` (zero based) of `count`.
/// `random` yields a number in `[0, 1)` and is only called for random frames.
pub fn thumbnail_seek_seconds(
    index: u32,
    count: u32,
    duration_seconds: f64,
    random_frame: bool,
    random: &mut dyn FnMut() -> f64,
) -> u64 {
    // 1. Fixed frames: the end of the (index + 1)-th slice
    if !random_frame {
        return time_slice(duration_seconds, count).unwrap_or(0) * (u64::from(index) + 1);
    }
    // 2. Random frames: a (count + 2)-way split keeps the first and last slice free
    let slice = time_slice(duration_seconds, count.saturating_add(2)).unwrap_or(0);
    let lower = slice * (u64::from(index) + 1);
    let upper = slice * (u64::from(index) + 2);
    // 3. A random second inside the slice, truncated to a whole second
    let span = (upper - lower) as f64;
    (random() * span + lower as f64).trunc() as u64
}

/// Original: the frame's file name `<media>-<seconds>.<ext>`.
pub fn thumbnail_frame_name(media_path: &str, seconds: u64, format: &str) -> String {
    format!(
        "{}-{seconds}.{}",
        file_name_without_extension(media_path),
        thumbnail_image_extension(format)
    )
}

/// Original: the sheet's file name `<media><suffix>.<ext>`.
pub fn thumbnail_sheet_name(media_path: &str, suffix: &str, format: &str) -> String {
    format!(
        "{}{suffix}.{}",
        file_name_without_extension(media_path),
        thumbnail_image_extension(format)
    )
}

/// The output folder for the chosen location type; `expand` resolves `%variables%`.
pub fn thumbnail_output_directory(
    options: &VideoThumbnailOptions,
    media_path: &str,
    expand: &dyn Fn(&str) -> String,
) -> String {
    match options.output_location {
        // Next to the video
        ThumbnailLocation::ParentFolder => directory_of(media_path).to_owned(),
        // The user's folder, variables expanded
        ThumbnailLocation::CustomFolder => expand(&options.custom_output_directory),
        // The configured default, or nothing
        ThumbnailLocation::DefaultFolder => options.default_output_directory.clone().unwrap_or_default(),
    }
}

/// Zero-pads to two digits.
fn pad2(value: u64) -> String {
    format!("{value:02}")
}

/// .NET `TimeSpan.ToString()`: `[d.]hh:mm:ss`.
pub fn format_time_span(total_seconds: f64) -> String {
    // 1. Whole seconds only; negative or broken values count as zero
    let whole = if total_seconds.is_finite() && total_seconds > 0.0 {
        total_seconds.trunc() as u64
    } else {
        0
    };
    let days = whole / 86_400;
    let hours = (whole % 86_400) / 3_600;
    let minutes = (whole % 3_600) / 60;
    let seconds = whole % 60;
    // 2. Days are printed only when present
    let prefix = if days > 0 {
        format!("{days}.")
    } else {
        String::new()
    };
    format!("{prefix}{}:{}:{}", pad2(hours), pad2(minutes), pad2(seconds))
}

/// What the video probe found.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoSummary {
    /// File name.
    pub file_name: String,
    /// Duration in seconds.
    pub duration_seconds: f64,
    /// Bitrate in kbit/s.
    pub bitrate_kbps: u64,
    /// Video codec, when there is a video stream.
    pub video_codec: Option<String>,
    /// Frame width.
    pub width: Option<u32>,
    /// Frame height.
    pub height: Option<u32>,
    /// Frames per second.
    pub fps: Option<f64>,
    /// Audio codec, when there is an audio stream.
    pub audio_codec: Option<String>,
}

/// Original: `VideoInfo.ToString`. The duration uses `hh:mm:s`, so the seconds are not zero padded.
pub fn video_info_text(info: &VideoSummary) -> String {
    // 1. Duration: hh:mm:s with unpadded seconds
    let whole = if info.duration_seconds.is_finite() && info.duration_seconds > 0.0 {
        info.duration_seconds.trunc() as u64
    } else {
        0
    };
    let duration = format!(
        "{}:{}:{}",
        pad2((whole % 86_400) / 3_600),
        pad2((whole % 3_600) / 60),
        whole % 60
    );
    let mut text = format!(
        "Filename: {}, Duration: {duration}, Bitrate: {} kb/s",
        info.file_name, info.bitrate_kbps
    );
    // 2. Video details only when a video codec was found; FPS keeps at most two decimals
    if let Some(codec) = info.video_codec.as_deref().filter(|c| !c.is_empty()) {
        let fps: f64 = format!("{:.2}", info.fps.unwrap_or(0.0)).parse().unwrap_or(0.0);
        text.push_str(&format!(
            ", Video codec: {codec}, Resolution: {}x{}, FPS: {fps}",
            info.width.unwrap_or(0),
            info.height.unwrap_or(0)
        ));
    }
    // 3. Audio details only when an audio codec was found
    if let Some(codec) = info.audio_codec.as_deref().filter(|c| !c.is_empty()) {
        text.push_str(&format!(", Audio codec: {codec}"));
    }
    text
}

/// The size of a thumbnail after the resize to the maximum width (single-precision ratio, integer cast).
pub fn thumbnail_display_size(size: Size, max_width: u32) -> Size {
    // 0 means "don't resize"; narrower images stay as they are
    if max_width == 0 || size.width <= max_width {
        return size;
    }
    // Single precision like the original: fround(fround(max / width) * height)
    let ratio = f64::from((f64::from(max_width) / f64::from(size.width)) as f32);
    let height = (ratio * f64::from(size.height)) as f32;
    Size {
        width: max_width,
        height: height.trunc() as u32,
    }
}

/// One thumbnail's place on the sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetCell {
    /// Left edge.
    pub x: u32,
    /// Top edge.
    pub y: u32,
    /// Cell width.
    pub width: u32,
    /// Cell height.
    pub height: u32,
    /// Timestamp text.
    pub timestamp: String,
}

/// The sheet's layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetPlan {
    /// Sheet width.
    pub width: u32,
    /// Sheet height.
    pub height: u32,
    /// The info header text, when drawn.
    pub info_text: Option<String>,
    /// The cells, row by row.
    pub cells: Vec<SheetCell>,
    /// The first thumbnail sets the width of every cell.
    pub cell_width: u32,
    /// The first thumbnail sets the height of every cell.
    pub cell_height: u32,
    /// Shadow offset in pixels, 0 without shadows.
    pub shadow_offset: u32,
    /// Whether borders are drawn.
    pub draw_border: bool,
}

/// Lays out the combined sheet; `info_height` is the measured height of the info text.
pub fn plan_thumbnail_sheet(
    sizes: &[Size],
    timestamps_seconds: &[f64],
    options: &VideoThumbnailOptions,
    info_text: Option<&str>,
    info_height: u32,
) -> SheetPlan {
    // 1. A zero column count would make an empty sheet; treat it as one column
    let columns = options.column_count.max(1);
    let first = thumbnail_display_size(
        sizes.first().copied().unwrap_or(Size { width: 0, height: 0 }),
        options.max_thumbnail_width,
    );
    let count = u32::try_from(sizes.len()).unwrap_or(u32::MAX);
    let rows = count.div_ceil(columns);
    // 2. The header only exists with video info switched on and a text
    let shown_info = info_text.filter(|t| options.add_video_info && !t.is_empty());
    // The header takes space only when drawn
    let text_height = if shown_info.is_some() { info_height } else { 0 };
    let width = options.padding * 2 + first.width * columns + (columns - 1) * options.spacing;
    let base = options.padding * 3 + text_height + first.height * rows;
    // Without rows the `(rows - 1) * spacing` term is negative (`$TS` and the original subtract one spacing), never below zero
    let height = if rows == 0 {
        base.saturating_sub(options.spacing)
    } else {
        base + (rows - 1) * options.spacing
    };
    let mut cells = Vec::new();
    let mut y = options.padding * 2 + text_height;
    // 3. Fill row by row, left to right
    for row in 0..rows {
        let mut x = options.padding;
        // 4. One cell per column; the last row may be partial
        for column in 0..columns {
            let index = row * columns + column;
            // All thumbnails placed
            if index >= count {
                break;
            }
            let seconds = timestamps_seconds.get(index as usize).copied().unwrap_or(0.0);
            cells.push(SheetCell {
                x,
                y,
                width: first.width,
                height: first.height,
                timestamp: format_time_span(seconds),
            });
            x += first.width + options.spacing;
        }
        y += first.height + options.spacing;
    }
    SheetPlan {
        width,
        height,
        info_text: shown_info.map(str::to_owned),
        cells,
        cell_width: first.width,
        cell_height: first.height,
        // The shadow is a fixed 3 px offset
        shadow_offset: if options.draw_shadow { 3 } else { 0 },
        draw_border: options.draw_border,
    }
}

/// The options that decide the result files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThumbnailResultOptions {
    /// Suffix of the sheet name.
    pub filename_suffix: String,
    /// Image format name.
    pub image_format: String,
    /// Keep the single frames after combining.
    pub keep_screenshots: bool,
    /// Combine into one sheet.
    pub combine_screenshots: bool,
}

/// The files of one run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThumbnailResult {
    /// The files handed on.
    pub results: Vec<String>,
    /// The files to delete afterwards.
    pub delete_after: Vec<String>,
}

/// Original: `Finish` — the combined sheet, or the single frames when combining is off.
pub fn thumbnail_result_paths(
    folder: &str,
    media_path: &str,
    frames: &[String],
    options: &ThumbnailResultOptions,
) -> ThumbnailResult {
    // 1. No frame was produced: nothing to return
    if frames.is_empty() {
        return ThumbnailResult {
            results: Vec::new(),
            delete_after: Vec::new(),
        };
    }
    // 2. Combined: one sheet; the frames go unless kept
    if options.combine_screenshots {
        let sheet = thumbnail_sheet_name(media_path, &options.filename_suffix, &options.image_format);
        return ThumbnailResult {
            results: vec![combine_path(folder, &sheet)],
            // The frames are removed unless kept
            delete_after: if options.keep_screenshots {
                Vec::new()
            } else {
                frames.to_vec()
            },
        };
    }
    // 3. Separate: the frames are the results
    ThumbnailResult {
        results: frames.to_vec(),
        delete_after: Vec::new(),
    }
}

/// A numeric thumbnailer option with a limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitKey {
    /// Number of frames, 1–100.
    ThumbnailCount,
    /// Widest thumbnail, 0–10000.
    MaxThumbnailWidth,
    /// Cells per row, 1–20.
    ColumnCount,
    /// Sheet padding, 0–500.
    Padding,
    /// Cell spacing, 0–500.
    Spacing,
}

/// The inclusive limits of an option.
fn thumbnail_limits(key: LimitKey) -> (f64, f64) {
    match key {
        LimitKey::ThumbnailCount => (1.0, 100.0),
        LimitKey::MaxThumbnailWidth => (0.0, 10_000.0),
        LimitKey::ColumnCount => (1.0, 20.0),
        LimitKey::Padding => (0.0, 500.0),
        LimitKey::Spacing => (0.0, 500.0),
    }
}

/// Truncates to a whole number inside the limits; broken values become the minimum.
pub fn clamp_thumbnail_value(key: LimitKey, value: f64) -> u32 {
    let (min, max) = thumbnail_limits(key);
    // Not a number (NaN or infinite): fall back to the minimum
    if !value.is_finite() {
        return min as u32;
    }
    value.trunc().clamp(min, max) as u32
}

/// Applies every limit to the options.
pub fn normalize_thumbnail_options(options: &VideoThumbnailOptions) -> VideoThumbnailOptions {
    VideoThumbnailOptions {
        thumbnail_count: clamp_thumbnail_value(LimitKey::ThumbnailCount, f64::from(options.thumbnail_count)),
        max_thumbnail_width: clamp_thumbnail_value(
            LimitKey::MaxThumbnailWidth,
            f64::from(options.max_thumbnail_width),
        ),
        column_count: clamp_thumbnail_value(LimitKey::ColumnCount, f64::from(options.column_count)),
        padding: clamp_thumbnail_value(LimitKey::Padding, f64::from(options.padding)),
        spacing: clamp_thumbnail_value(LimitKey::Spacing, f64::from(options.spacing)),
        ..options.clone()
    }
}

/// Whether "Create" is possible: a video, no running job and a folder when a custom one is chosen.
pub fn can_create_thumbnails(video: &str, options: &VideoThumbnailOptions, running: bool) -> bool {
    // A job is already running, or there is no video
    if running || video.is_empty() {
        return false;
    }
    // A custom location needs a folder
    !(options.output_location == ThumbnailLocation::CustomFolder
        && options.custom_output_directory.trim().is_empty())
}

/// The thumbnailer window's status line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThumbnailStatus {
    /// Nothing started.
    Idle,
    /// Working.
    Running,
    /// Finished with these files.
    Done {
        /// The produced files.
        files: Vec<String>,
    },
    /// Failed.
    Failed {
        /// What went wrong.
        message: String,
    },
    /// Cancelled by the user.
    Cancelled,
    /// FFmpeg is missing and its download was declined.
    NoFfmpeg,
}

/// Status after a finished run.
pub fn thumbnail_status_after(
    ok: bool,
    files: &[String],
    message: Option<&str>,
    refusal: Option<&str>,
) -> ThumbnailStatus {
    // A finished run lists its files
    if ok {
        return ThumbnailStatus::Done {
            files: files.to_vec(),
        };
    }
    // The refusal tells a cancel and a declined FFmpeg download apart from a failure
    match refusal {
        // Cancel and a declined FFmpeg download are not failures
        Some("cancelled") => ThumbnailStatus::Cancelled,
        Some("ffmpeg") => ThumbnailStatus::NoFfmpeg,
        _ => ThumbnailStatus::Failed {
            message: message.unwrap_or_default().to_owned(),
        },
    }
}

/// Original: `Timestamp` — seconds with up to six decimals and no trailing zeros.
pub fn trim_timestamp(seconds: f64) -> String {
    // Round to six decimals through text, then print the shortest form
    let rounded: f64 = format!("{seconds:.6}").parse().unwrap_or(0.0);
    // Negative zero prints as 0
    if rounded == 0.0 {
        return "0".to_owned();
    }
    rounded.to_string()
}

/// Original: `BuildTrimArguments`. Precise re-encodes to H.264/AAC MP4 with even dimensions; otherwise the streams
/// are copied. Chapters are dropped either way and an existing output is never overwritten (`-n`).
pub fn build_trim_arguments(input: &str, output: &str, start: f64, end: f64, precise: bool) -> Vec<String> {
    let mut args: Vec<String> = [
        "-v",
        "error",
        "-ss",
        &trim_timestamp(start),
        "-i",
        input,
        "-t",
        &trim_timestamp(end - start),
        "-map",
        "0:V:0",
        "-map",
        "0:a?",
        "-map_chapters",
        "-1",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    // 1. Precise cut: re-encode, padding odd dimensions because yuv420p needs even ones
    let tail: &[&str] = if precise {
        &[
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-crf",
            "18",
            "-vf",
            "pad=ceil(iw/2)*2:ceil(ih/2)*2",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-movflags",
            "+faststart",
        ]
    } else {
        // 2. Fast cut: copy every stream and shift timestamps to start at zero
        &["-map", "0:s?", "-c", "copy", "-avoid_negative_ts", "make_zero"]
    };
    args.extend(tail.iter().map(|s| (*s).to_owned()));
    // 3. Machine readable progress and never overwrite
    args.extend(
        ["-progress", "pipe:1", "-nostats", "-n", output]
            .iter()
            .map(|s| (*s).to_owned()),
    );
    args
}

/// Original: `RunAsync` — the options in front of every trim command.
pub fn build_trim_command(input: &str, output: &str, start: f64, end: f64, precise: bool) -> Vec<String> {
    let mut command = vec!["-hide_banner".to_owned(), "-nostdin".to_owned()];
    command.extend(build_trim_arguments(input, output, start, end, precise));
    command
}

/// Why a trim was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimRefusal {
    /// The range is not inside the video.
    Range,
    /// The output is the source.
    SourceOverwrite,
    /// The output has the wrong container extension.
    OutputExtension,
}

/// The extension of a path including its dot; a dot inside a folder name is not an extension.
fn extension_of(path: &str) -> &str {
    match path.rfind('.') {
        // The dot must come after the last separator
        Some(dot) if path.rfind(is_separator).is_none_or(|sep| dot > sep) => &path[dot..],
        _ => "",
    }
}

/// The extension the output must have: `.mp4` for a precise cut, the input's own for a copy.
pub fn required_trim_extension(input: &str, precise: bool) -> String {
    // A precise cut is always MP4; a copy keeps the source's container
    if precise {
        ".mp4".to_owned()
    } else {
        extension_of(input).to_owned()
    }
}

/// Original: `TrimAsync`'s guards in order; `None` means the trim may run.
pub fn check_trim(
    input: &str,
    output: &str,
    start: f64,
    end: f64,
    duration: f64,
    precise: bool,
) -> Option<TrimRefusal> {
    // 1. Finite, non-negative start, a positive length and an end inside the video
    if !start.is_finite() || !end.is_finite() || start < 0.0 || end <= start || end > duration {
        return Some(TrimRefusal::Range);
    }
    // 2. Never overwrite the source (case-insensitive like Windows paths)
    if input.to_lowercase() == output.to_lowercase() {
        return Some(TrimRefusal::SourceOverwrite);
    }
    // 3. The output must keep the container the cut writes
    if extension_of(output).to_lowercase() != required_trim_extension(input, precise).to_lowercase() {
        return Some(TrimRefusal::OutputExtension);
    }
    None
}

/// Original: `.sharex-trim-<guid><ext>` next to the output; the id is injected.
pub fn trim_temporary_name(id: &str, extension: &str) -> String {
    format!(".sharex-trim-{id}{extension}")
}

/// Original: `ReadOutputAsync` — percent from an `out_time_us=` line, clamped to 0..100; `None` for other lines.
pub fn parse_trim_progress(line: &str, duration_seconds: f64) -> Option<f64> {
    // 1. Only the progress key FFmpeg prints with `-progress pipe:1`
    let value = line.strip_prefix("out_time_us=")?;
    // 2. Values such as "N/A" or an empty text are not numbers
    let microseconds: f64 = value.trim().parse().ok().filter(|v: &f64| v.is_finite())?;
    // 3. Percent of the duration, kept inside 0..100
    Some((microseconds / 1_000_000.0 / duration_seconds * 100.0).clamp(0.0, 100.0))
}

/// Original: the stderr log kept for the error message — the last 32768 characters.
pub fn trim_log_tail(log: &str) -> String {
    let length = log.chars().count();
    // Short logs are kept whole
    if length <= MAX_FFMPEG_LOG_LENGTH {
        return log.to_owned();
    }
    log.chars().skip(length - MAX_FFMPEG_LOG_LENGTH).collect()
}

/// `mm:ss.mmm`, with hours (`h:mm:ss.mmm`) only when the time needs them.
pub fn format_trim_time(seconds: f64) -> String {
    // 1. Negative or broken values display as zero
    let safe = if seconds.is_finite() && seconds > 0.0 {
        seconds
    } else {
        0.0
    };
    let total_ms = (safe * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let total_seconds = total_ms / 1000;
    let (s, m, h) = (
        total_seconds % 60,
        (total_seconds / 60) % 60,
        total_seconds / 3600,
    );
    let body = format!("{m:02}:{s:02}.{ms:03}");
    // 2. Hours only when present
    if h > 0 { format!("{h}:{body}") } else { body }
}

/// Reads `ss`, `ss.mmm`, `mm:ss(.mmm)` or `h:mm:ss(.mmm)`; `None` when the text is not a time.
pub fn parse_trim_time(text: &str) -> Option<f64> {
    let text = text.trim();
    // 1. An optional fraction is only allowed at the very end
    let (head, fraction) = match text.split_once('.') {
        Some((head, fraction)) => (head, Some(fraction)),
        None => (text, None),
    };
    // The fraction, when present, needs digits and nothing else
    if let Some(fraction) = fraction {
        // The fraction needs digits and nothing else
        if fraction.is_empty() || !fraction.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    // 2. One to three colon-separated numbers; the first any length, the others one or two digits
    let parts: Vec<&str> = head.split(':').collect();
    // More than hours:minutes:seconds is not a time
    if parts.len() > 3 {
        return None;
    }
    let mut total = 0.0_f64;
    // Check and fold every part
    for (index, part) in parts.iter().enumerate() {
        // Digits only, and at most two of them after the first part
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) || (index > 0 && part.len() > 2) {
            return None;
        }
        // 3. Fold hours/minutes/seconds from the left
        total = total * 60.0 + part.parse::<f64>().ok()?;
    }
    // 4. Add the fraction of the last part
    if let Some(fraction) = fraction {
        total += format!("0.{fraction}").parse::<f64>().ok()?;
    }
    Some(total)
}

/// A start/end selection in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrimSelection {
    /// Start in seconds.
    pub start: f64,
    /// End in seconds.
    pub end: f64,
}

/// Keeps a selection inside `[0, duration]` with at least `min_length` seconds between start and end.
pub fn clamp_selection(selection: TrimSelection, duration: f64, min_length: f64) -> TrimSelection {
    let start = selection.start.max(0.0).min((duration - min_length).max(0.0));
    let end = selection.end.max(start + min_length).min(duration);
    TrimSelection { start, end }
}

/// "video.mp4" → "video-trimmed.mp4" next to the source; a precise cut is always `.mp4`.
pub fn trim_output_suggestion(input: &str, precise: bool) -> String {
    let extension = extension_of(input);
    // 1. A dot inside a folder name is not an extension
    let stem = &input[..input.len() - extension.len()];
    // 2. Precise cuts and sources without extension get .mp4
    let chosen = if precise || extension.is_empty() {
        ".mp4"
    } else {
        extension
    };
    format!("{stem}-trimmed{chosen}")
}

/// The trimmer window's status line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrimStatus {
    /// Nothing started.
    Idle,
    /// Working.
    Saving,
    /// Finished.
    Saved {
        /// The written file.
        output: String,
    },
    /// Cancelled by the user.
    Cancelled,
    /// Failed.
    Failed {
        /// What went wrong.
        message: String,
    },
    /// FFmpeg is missing and its download was declined.
    NoFfmpeg,
}

/// Status after a finished export.
pub fn trim_status_after(
    ok: bool,
    output: Option<&str>,
    message: Option<&str>,
    refusal: Option<&str>,
) -> TrimStatus {
    // A saved file names itself
    if ok {
        return TrimStatus::Saved {
            output: output.unwrap_or_default().to_owned(),
        };
    }
    // The refusal tells a cancel and a declined FFmpeg download apart from a failure
    match refusal {
        // Cancel and a declined FFmpeg download are not failures
        Some("cancelled") => TrimStatus::Cancelled,
        Some("ffmpeg") => TrimStatus::NoFfmpeg,
        _ => TrimStatus::Failed {
            message: message.unwrap_or_default().to_owned(),
        },
    }
}

/// The label of a codec in the "Video encoder" combo.
pub fn converter_codec_label(codec: ConverterVideoCodec) -> &'static str {
    match codec {
        ConverterVideoCodec::X264 => "H.264 (x264)",
        ConverterVideoCodec::X265 => "HEVC (x265)",
        ConverterVideoCodec::H264Nvenc => "H.264 (NVENC)",
        ConverterVideoCodec::HevcNvenc => "HEVC (NVENC)",
        ConverterVideoCodec::H264Amf => "H.264 (AMF)",
        ConverterVideoCodec::HevcAmf => "HEVC (AMF)",
        ConverterVideoCodec::H264Qsv => "H.264 (Quick Sync)",
        ConverterVideoCodec::HevcQsv => "HEVC (Quick Sync)",
        ConverterVideoCodec::Vp8 => "VP8",
        ConverterVideoCodec::Vp9 => "VP9",
        ConverterVideoCodec::Av1 => "AV1",
        ConverterVideoCodec::Xvid => "Xvid",
        ConverterVideoCodec::Gif => "GIF",
        ConverterVideoCodec::Webp => "WebP",
        ConverterVideoCodec::Apng => "APNG",
    }
}

/// The CRF-style slider range; codecs without a constant-quality mode have none.
fn slider_range(codec: ConverterVideoCodec) -> Option<(u32, u32)> {
    match codec {
        ConverterVideoCodec::X264 | ConverterVideoCodec::X265 => Some((0, 51)),
        ConverterVideoCodec::Vp8 => Some((4, 63)),
        ConverterVideoCodec::Vp9 | ConverterVideoCodec::Av1 => Some((0, 63)),
        ConverterVideoCodec::Xvid => Some((1, 31)),
        ConverterVideoCodec::H264Nvenc
        | ConverterVideoCodec::HevcNvenc
        | ConverterVideoCodec::H264Amf
        | ConverterVideoCodec::HevcAmf
        | ConverterVideoCodec::H264Qsv
        | ConverterVideoCodec::HevcQsv
        | ConverterVideoCodec::Gif
        | ConverterVideoCodec::Webp
        | ConverterVideoCodec::Apng => None,
    }
}

/// Hardware encoders can only be driven by a bitrate.
fn is_bitrate_only(codec: ConverterVideoCodec) -> bool {
    matches!(
        codec,
        ConverterVideoCodec::H264Nvenc
            | ConverterVideoCodec::HevcNvenc
            | ConverterVideoCodec::H264Amf
            | ConverterVideoCodec::HevcAmf
            | ConverterVideoCodec::H264Qsv
            | ConverterVideoCodec::HevcQsv
    )
}

/// Whether the codec has a quality slider.
pub fn supports_quality_slider(codec: ConverterVideoCodec) -> bool {
    slider_range(codec).is_some()
}

/// Whether the codec can use a bitrate.
pub fn supports_bitrate(codec: ConverterVideoCodec) -> bool {
    is_bitrate_only(codec) || supports_quality_slider(codec)
}

/// The "Use a target bitrate" checkbox is only offered when both modes exist.
pub fn offers_bitrate_choice(codec: ConverterVideoCodec) -> bool {
    supports_quality_slider(codec) && supports_bitrate(codec)
}

/// Bitrate is used when the codec has no slider or the user chose it.
pub fn uses_bitrate(codec: ConverterVideoCodec, chosen: bool) -> bool {
    // Bitrate-only codecs always use it; the rest follow the choice
    if !supports_quality_slider(codec) && supports_bitrate(codec) {
        return true;
    }
    chosen
}

/// Whether the codec has either quality control (GIF, WebP and APNG have none).
pub fn has_quality_control(codec: ConverterVideoCodec) -> bool {
    supports_bitrate(codec)
}

/// The slider range of a codec (0–51 when it has none).
pub fn quality_range(codec: ConverterVideoCodec) -> (u32, u32) {
    slider_range(codec).unwrap_or((0, 51))
}

/// A visually good default inside the range: 23 for H.264/H.265, 30 for the others.
pub fn default_quality(codec: ConverterVideoCodec) -> u32 {
    let (min, max) = quality_range(codec);
    // H.264/H.265 default to 23, every other codec to 30
    let wanted = match codec {
        ConverterVideoCodec::X264 | ConverterVideoCodec::X265 => 23,
        ConverterVideoCodec::H264Nvenc
        | ConverterVideoCodec::HevcNvenc
        | ConverterVideoCodec::H264Amf
        | ConverterVideoCodec::HevcAmf
        | ConverterVideoCodec::H264Qsv
        | ConverterVideoCodec::HevcQsv
        | ConverterVideoCodec::Vp8
        | ConverterVideoCodec::Vp9
        | ConverterVideoCodec::Av1
        | ConverterVideoCodec::Xvid
        | ConverterVideoCodec::Gif
        | ConverterVideoCodec::Webp
        | ConverterVideoCodec::Apng => 30,
    };
    // Keep the default inside the codec's range
    wanted.clamp(min, max)
}

/// Lowest bitrate in kbit/s.
pub const BITRATE_MIN: u32 = 100;
/// Highest bitrate in kbit/s.
pub const BITRATE_MAX: u32 = 100_000;

/// Rounds a bitrate into the allowed range.
pub fn clamp_bitrate(kbps: f64) -> u32 {
    // Broken values fall back to the minimum
    if !kbps.is_finite() {
        return BITRATE_MIN;
    }
    kbps.round().clamp(f64::from(BITRATE_MIN), f64::from(BITRATE_MAX)) as u32
}

/// The full output path: folder + file name + the extension of the codec; empty until both parts are filled in.
pub fn video_converter_output_path(
    join: &dyn Fn(&str, &str) -> String,
    folder: &str,
    name: &str,
    codec: ConverterVideoCodec,
) -> String {
    let (folder, name) = (folder.trim(), name.trim());
    // Nothing to write to until both the folder and the name are filled in
    if folder.is_empty() || name.is_empty() {
        return String::new();
    }
    join(folder, &format!("{name}.{}", converter_extension(codec)))
}

/// Start is possible with an input, a resolved output path and no running job.
pub fn can_start_conversion(input: &str, output: &str, running: bool) -> bool {
    !input.is_empty() && !output.is_empty() && !running
}

/// The converter window's form.
#[derive(Clone, Debug, PartialEq)]
pub struct ConverterForm {
    /// Input file.
    pub input: String,
    /// Output file.
    pub output: String,
    /// Chosen codec.
    pub codec: ConverterVideoCodec,
    /// Quality slider value.
    pub quality: f64,
    /// The "Use a target bitrate" choice.
    pub use_bitrate: bool,
    /// Bitrate in kbit/s.
    pub bitrate: f64,
}

/// The options the service converts with.
pub fn converter_options_of(form: &ConverterForm) -> ConverterOptions {
    ConverterOptions {
        input_file_path: form.input.clone(),
        output_file_path: form.output.clone(),
        video_codec: form.codec,
        video_quality: form.quality,
        video_quality_use_bitrate: uses_bitrate(form.codec, form.use_bitrate),
        video_quality_bitrate: f64::from(clamp_bitrate(form.bitrate)),
        use_custom_arguments: false,
        custom_arguments: String::new(),
    }
}

/// The converter window's status line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConverterStatus {
    /// Nothing chosen.
    Idle,
    /// Ready to start.
    Ready,
    /// Converting.
    Running,
    /// Stop requested.
    Stopping,
    /// Finished.
    Done {
        /// The written file.
        output: String,
    },
    /// Stopped by the user.
    Stopped,
    /// Failed.
    Failed {
        /// What went wrong.
        message: String,
    },
    /// FFmpeg is missing and its download was declined.
    NoFfmpeg,
}

/// Status after a finished job.
pub fn converter_status_after(
    ok: bool,
    output: Option<&str>,
    message: Option<&str>,
    refusal: Option<&str>,
) -> ConverterStatus {
    // A finished conversion names its file
    if ok {
        return ConverterStatus::Done {
            output: output.unwrap_or_default().to_owned(),
        };
    }
    // The refusal tells a stop and a declined FFmpeg download apart from a failure
    match refusal {
        // Stop and a declined FFmpeg download are told apart from real failures
        Some("cancelled") => ConverterStatus::Stopped,
        Some("ffmpeg") => ConverterStatus::NoFfmpeg,
        _ => ConverterStatus::Failed {
            message: message.unwrap_or_default().to_owned(),
        },
    }
}
