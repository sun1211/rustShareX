//! GIF tools: the GIF maker's plan and window model, and the lossless GIF trimmer (block parser, byte copy,
//! frame timeline, export guards and window model).
//!
//! Original: `AnimatedGifMakerService`, `AnimatedGifMakerViewModel`, `GifLosslessTrimmer`,
//! `AnimatedGifTrimmerDocument`, `AnimatedGifTrimmerViewModel`.
//! Ported from: `$TS packages/core/src/features/tools/gif-maker/{maker,model}.ts` and
//! `gif-trimmer/{lossless,timeline,model}.ts`. Decoding, fitting frames and quantizing (the raster work of
//! `gif-maker/build.ts`) belong to the imaging layer, not to this crate.

/// Original: `MaxPreviewDimension`.
pub const GIF_MAKER_MAX_PREVIEW_DIMENSION: u32 = 1200;

/// The maker's options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GifMakerOptions {
    /// Delay between frames in milliseconds.
    pub delay: i64,
    /// Whether the animation loops.
    pub looped: bool,
    /// The repeat count.
    pub repeat_count: i64,
}

/// The first problem found in the maker's inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GifMakerError {
    /// Fewer than two images.
    TooFewImages,
    /// Delay below 10 ms.
    DelayTooSmall,
    /// Delay above 655350 ms.
    DelayTooLarge,
    /// Negative repeat count.
    RepeatNegative,
    /// Repeat count above 65535.
    RepeatTooLarge,
}

/// Original: `ValidateImageFiles` and the argument checks of `Create`: the first problem, or `None`.
pub fn validate_gif_maker(image_count: usize, options: &GifMakerOptions) -> Option<GifMakerError> {
    // At least two images make an animation
    if image_count < 2 {
        return Some(GifMakerError::TooFewImages);
    }
    // GIF delays are centiseconds in a ushort: 10 ms .. 655350 ms
    if options.delay < 10 {
        return Some(GifMakerError::DelayTooSmall);
    }
    // The delay is a ushort in centiseconds
    if options.delay > 655_350 {
        return Some(GifMakerError::DelayTooLarge);
    }
    // The repeat count is a ushort
    if options.repeat_count < 0 {
        return Some(GifMakerError::RepeatNegative);
    }
    // The repeat count must fit the field
    if options.repeat_count > 65_535 {
        return Some(GifMakerError::RepeatTooLarge);
    }
    None
}

/// Original: `GetPreviewSize`: the first image's size scaled down so its larger side is at most 1200.
pub fn gif_maker_preview_size(width: u32, height: u32) -> (u32, u32) {
    let largest = width.max(height);
    // Small enough: unchanged
    if largest <= GIF_MAKER_MAX_PREVIEW_DIMENSION {
        return (width, height);
    }
    let scale = f64::from(GIF_MAKER_MAX_PREVIEW_DIMENSION) / f64::from(largest);
    // Rounded to whole pixels, at least one
    let fit = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    (fit(width), fit(height))
}

/// Temporary file name next to the output (Original: `.<name>.<guid>.tmp`); the id is injected.
pub fn gif_maker_temporary_name(output_file_name: &str, id: &str) -> String {
    format!(".{output_file_name}.{id}.tmp")
}

/// The delay range of the window's number box (ms).
pub const GIF_DELAY_RANGE: (u32, u32) = (10, 60_000);
/// The repeat range of the window's number box.
pub const GIF_REPEAT_RANGE: (u32, u32) = (0, 65_535);

/// Keeps a whole-number value inside a range; a broken value counts as the minimum.
fn clamp_whole(value: f64, (min, max): (u32, u32)) -> u32 {
    // NaN and infinities are broken values
    if !value.is_finite() {
        return min;
    }
    // Truncate toward zero, then clamp (the cast saturates)
    (value.trunc().clamp(f64::from(min), f64::from(max))) as u32
}

/// The delay box's value.
pub fn clamp_gif_delay(value: f64) -> u32 {
    clamp_whole(value, GIF_DELAY_RANGE)
}

/// The repeat box's value.
pub fn clamp_gif_repeat(value: f64) -> u32 {
    clamp_whole(value, GIF_REPEAT_RANGE)
}

/// Appends picked images (the same file may appear twice, like the original's list).
pub fn add_gif_images(list: &[String], added: &[String]) -> Vec<String> {
    list.iter().chain(added).cloned().collect()
}

/// Removes the image at an index; an index outside the list changes nothing.
pub fn remove_gif_image(list: &[String], index: usize) -> Vec<String> {
    list.iter()
        .enumerate()
        .filter(|(i, _)| *i != index)
        .map(|(_, s)| s.clone())
        .collect()
}

/// Moves the image at an index one place up (-1) or down (+1); at the ends nothing changes.
pub fn move_gif_image(list: &[String], index: usize, direction: i8) -> Vec<String> {
    let mut next = list.to_vec();
    // The swap partner; off either end there is none
    let target = if direction < 0 {
        index.checked_sub(1)
    } else {
        index.checked_add(1)
    };
    // Swap only when both positions exist
    match target {
        Some(t) if index < list.len() && t < list.len() => next.swap(index, t),
        Some(_) | None => {}
    }
    next
}

/// The preview's summary line numbers: frames and total milliseconds.
pub fn gif_preview_summary(frame_count: u64, delay_ms: u64) -> (u64, u64) {
    (frame_count, frame_count * delay_ms)
}

/// Create needs two images and no running job.
pub fn can_create_gif(image_count: usize, running: bool) -> bool {
    image_count >= 2 && !running
}

/// "first.png" becomes "first.gif" next to the first image, the picker's suggestion.
pub fn gif_output_suggestion(first_image: &str) -> String {
    let slash = first_image.rfind(['/', '\\']);
    let dot = first_image.rfind('.');
    // A dot inside a folder name is not an extension
    match (dot, slash) {
        (Some(d), Some(s)) if d > s => format!("{}.gif", &first_image[..d]),
        (Some(d), None) => format!("{}.gif", &first_image[..d]),
        (Some(_) | None, Some(_) | None) => format!("{first_image}.gif"),
    }
}

/// The maker window's status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GifMakerStatus {
    /// Nothing happened yet.
    Idle,
    /// A run is in progress.
    Creating,
    /// The GIF was written.
    Created {
        /// The output path.
        output: String,
    },
    /// The run failed.
    Failed {
        /// The message.
        message: String,
    },
}

/// Status after a finished run.
pub fn gif_maker_status_after(ok: bool, output: Option<&str>, message: Option<&str>) -> GifMakerStatus {
    // Created names its file, anything else carries the message
    if ok {
        GifMakerStatus::Created {
            output: output.unwrap_or("").to_owned(),
        }
    } else {
        GifMakerStatus::Failed {
            message: message.unwrap_or("").to_owned(),
        }
    }
}

/// A file this tool cannot cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GifTrimError {
    /// Not a GIF, truncated, or malformed.
    InvalidGif,
    /// A feature that cannot be cut safely (plain text extension).
    UnsupportedGif,
    /// The cut starts on a restore-to-previous frame.
    DependentFrame,
}

/// What a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    /// An extension other than graphic control (copied for every cut).
    Extension,
    /// A graphic control extension (belongs to the next image).
    GraphicControl,
    /// An image descriptor with its data.
    Image,
}

/// One block of the stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    /// Byte offset in the file.
    pub offset: usize,
    /// Byte length.
    pub length: usize,
    /// The kind.
    pub kind: BlockKind,
    /// The frame the block belongs to; `None` for extensions.
    pub frame_index: Option<usize>,
}

/// What the parser keeps of a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GifFrameInfo {
    /// Delay in centiseconds as stored (0 is kept; `frame_delay` applies the minimum of 1).
    pub delay: u16,
    /// The frame covers the whole screen.
    pub covers_screen: bool,
    /// The graphic control flags a transparent color.
    pub may_contain_transparency: bool,
    /// The disposal method.
    pub disposal: u8,
}

/// A parsed animation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedGif {
    /// Bytes of the header, screen descriptor and global color table.
    pub header_length: usize,
    /// All blocks in file order.
    pub blocks: Vec<Block>,
    /// The frames.
    pub frames: Vec<GifFrameInfo>,
    /// A loop extension was found.
    pub looped: bool,
    /// The loop extension's repeat count.
    pub repeat_count: u16,
}

/// A little-endian word; bytes past the end read as 0.
fn word(bytes: &[u8], at: usize) -> u16 {
    let low = bytes.get(at).copied().unwrap_or(0);
    let high = bytes.get(at + 1).copied().unwrap_or(0);
    u16::from(low) | (u16::from(high) << 8)
}

/// Reads one byte; running past the end is an invalid file.
fn byte_at(bytes: &[u8], at: usize) -> Result<u8, GifTrimError> {
    bytes.get(at).copied().ok_or(GifTrimError::InvalidGif)
}

/// Skips the data sub-blocks after a block header; returns the position after the zero terminator.
fn skip_sub_blocks(bytes: &[u8], from: usize) -> Result<usize, GifTrimError> {
    let mut at = from;
    let mut length = byte_at(bytes, at)?;
    at += 1;
    // Each sub-block is a length byte and that many bytes; length 0 ends the run
    while length != 0 {
        at += usize::from(length);
        length = byte_at(bytes, at)?;
        at += 1;
    }
    // The skipped bytes must lie inside the file
    if at > bytes.len() {
        return Err(GifTrimError::InvalidGif);
    }
    Ok(at)
}

/// The repeat count of a NETSCAPE2.0 / ANIMEXTS1.0 block, `None` for other application blocks.
fn read_loop_extension(bytes: &[u8], at: usize) -> Option<u16> {
    // The block size must be 11 (application identifier + authentication code)
    if bytes.get(at) != Some(&11) {
        return None;
    }
    let id = bytes.get(at + 1..at + 12)?;
    // Only the two loop identifiers count
    if id != b"NETSCAPE2.0" && id != b"ANIMEXTS1.0" {
        return None;
    }
    // Sub-block 1 with id byte 1 carries the repeat count
    if bytes.get(at + 12) != Some(&3) {
        return None;
    }
    // The repeat count only counts with sub-block id 1
    if bytes.get(at + 13) == Some(&1) {
        Some(word(bytes, at + 14))
    } else {
        None
    }
}

/// Original: `GifLosslessTrimmer.Parse`. Needs at least two frames.
pub fn parse_gif(bytes: &[u8]) -> Result<ParsedGif, GifTrimError> {
    // 1. Signature and logical screen descriptor
    let signature = bytes.get(..6).unwrap_or(&[]);
    // Too short for a header, or neither GIF87a nor GIF89a
    if bytes.len() < 13 || (signature != b"GIF87a" && signature != b"GIF89a") {
        return Err(GifTrimError::InvalidGif);
    }
    let screen_width = usize::from(word(bytes, 6));
    let screen_height = usize::from(word(bytes, 8));
    // A zero-sized screen cannot be a real animation
    if screen_width == 0 || screen_height == 0 {
        return Err(GifTrimError::InvalidGif);
    }
    let mut at = 13;
    // 2. Global color table: 3 bytes per entry, 2^(size+1) entries
    let screen_flags = byte_at(bytes, 10)?;
    // The high bit says a global table follows
    if screen_flags & 0x80 != 0 {
        at += 3 * (1usize << ((screen_flags & 7) + 1));
    }
    let header_length = at;
    let mut blocks: Vec<Block> = Vec::new();
    let mut frames: Vec<GifFrameInfo> = Vec::new();
    let mut pending_control: Option<usize> = None;
    let mut pending_delay: u16 = 10;
    let mut pending_packed: u8 = 0;
    let mut looped = false;
    let mut repeat_count = 0;
    // 3. Walk the block stream until the trailer
    loop {
        let offset = at;
        let introducer = byte_at(bytes, at)?;
        at += 1;
        // 0x21 introduces an extension
        if introducer == 0x21 {
            // Extension block: graphic control (0xF9) or anything else
            let label = byte_at(bytes, at)?;
            at += 1;
            // 0xF9 is the graphic control extension
            if label == 0xf9 {
                // Only one control block may precede an image, and its size is exactly 4
                let size = byte_at(bytes, at)?;
                at += 1;
                // A second control block or another size is invalid
                if pending_control.is_some() || size != 4 {
                    return Err(GifTrimError::InvalidGif);
                }
                pending_packed = byte_at(bytes, at)?;
                pending_delay = word(bytes, at + 1);
                at += 4;
                // The block terminator must follow
                let terminator = byte_at(bytes, at)?;
                at += 1;
                // Anything but a zero terminator is invalid
                if terminator != 0 {
                    return Err(GifTrimError::InvalidGif);
                }
                pending_control = Some(blocks.len());
                blocks.push(Block {
                    offset,
                    length: at - offset,
                    kind: BlockKind::GraphicControl,
                    frame_index: None,
                });
            } else {
                // Plain Text draws on the canvas and may consume a control block, so it cannot be cut safely
                if label == 0x01 {
                    return Err(GifTrimError::UnsupportedGif);
                }
                // An application extension may carry the loop count
                if label == 0xff {
                    // Remember the loop settings for the re-encode path
                    if let Some(repeat) = read_loop_extension(bytes, at) {
                        looped = true;
                        repeat_count = repeat;
                    }
                }
                at = skip_sub_blocks(bytes, at)?;
                blocks.push(Block {
                    offset,
                    length: at - offset,
                    kind: BlockKind::Extension,
                    frame_index: None,
                });
            }
        } else if introducer == 0x2c {
            // Image descriptor: left, top, width, height, packed
            let left = usize::from(word(bytes, at));
            let top = usize::from(word(bytes, at + 2));
            let width = usize::from(word(bytes, at + 4));
            let height = usize::from(word(bytes, at + 6));
            let packed = byte_at(bytes, at + 8)?;
            at += 9;
            // The frame must be non-empty and inside the screen
            if width == 0 || height == 0 || left + width > screen_width || top + height > screen_height {
                return Err(GifTrimError::InvalidGif);
            }
            // Local color table
            if packed & 0x80 != 0 {
                at += 3 * (1usize << ((packed & 7) + 1));
            }
            // LZW minimum code size, then the compressed sub-blocks
            byte_at(bytes, at)?;
            at += 1;
            at = skip_sub_blocks(bytes, at)?;
            let frame_index = frames.len();
            frames.push(GifFrameInfo {
                delay: pending_delay,
                covers_screen: left == 0 && top == 0 && width == screen_width && height == screen_height,
                may_contain_transparency: pending_packed & 1 != 0,
                disposal: (pending_packed >> 2) & 7,
            });
            // The control block that preceded this image belongs to it
            if let Some(block) = pending_control.and_then(|control| blocks.get_mut(control)) {
                block.frame_index = Some(frame_index);
            }
            blocks.push(Block {
                offset,
                length: at - offset,
                kind: BlockKind::Image,
                frame_index: Some(frame_index),
            });
            pending_control = None;
            pending_delay = 10;
            pending_packed = 0;
        } else if introducer == 0x3b {
            // Trailer: a dangling control block or a single frame is not an animation
            if pending_control.is_some() || frames.len() < 2 {
                return Err(GifTrimError::InvalidGif);
            }
            return Ok(ParsedGif {
                header_length,
                blocks,
                frames,
                looped,
                repeat_count,
            });
        } else {
            // Any other byte is not a valid block introducer
            return Err(GifTrimError::InvalidGif);
        }
    }
}

/// Original: `GetDelay`: centiseconds, at least 1.
pub fn frame_delay(gif: &ParsedGif, index: usize) -> u32 {
    gif.frames.get(index).map_or(1, |f| u32::from(f.delay)).max(1)
}

/// Original: `CanCopySelection`: a cut that starts after frame 0 cannot begin on a "restore to previous" frame
/// (disposal 3) unless it is a single frame, because that frame depends on the one before it.
pub fn can_copy_selection(gif: &ParsedGif, first_frame: usize, end_frame_exclusive: usize) -> bool {
    // Starting at the first frame never depends on an earlier one
    if first_frame == 0 {
        return true;
    }
    end_frame_exclusive == first_frame + 1 || gif.frames.get(first_frame).map(|f| f.disposal) != Some(3)
}

/// Original: `NeedsVisualValidation`: a cut starting on a partial or transparent frame must be compared with the
/// original's pixels.
pub fn needs_visual_validation(gif: &ParsedGif, first_frame: usize) -> bool {
    match gif.frames.get(first_frame) {
        Some(first) => first_frame > 0 && (!first.covers_screen || first.may_contain_transparency),
        None => false,
    }
}

/// Original: `Copy`: header, every extension, and the control + image blocks of the selected frames, then the trailer.
pub fn copy_gif_range(
    source: &[u8],
    gif: &ParsedGif,
    first_frame: usize,
    end_frame_exclusive: usize,
) -> Result<Vec<u8>, GifTrimError> {
    // 1. A cut that needs earlier frames is refused
    if !can_copy_selection(gif, first_frame, end_frame_exclusive) {
        return Err(GifTrimError::DependentFrame);
    }
    let mut out = source
        .get(..gif.header_length)
        .ok_or(GifTrimError::InvalidGif)?
        .to_vec();
    // 2. Extensions are always kept; frame blocks only inside the range
    for block in &gif.blocks {
        // Frame blocks outside the range are dropped
        if block
            .frame_index
            .is_some_and(|frame| frame < first_frame || frame >= end_frame_exclusive)
        {
            continue;
        }
        let bytes = source
            .get(block.offset..block.offset + block.length)
            .ok_or(GifTrimError::InvalidGif)?;
        out.extend_from_slice(bytes);
    }
    // 3. Trailer
    out.push(0x3b);
    Ok(out)
}

/// The frame timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct GifTimeline {
    /// Start of every frame in centiseconds plus the total as the last entry.
    pub starts: Vec<u32>,
    /// Number of frames.
    pub frame_count: usize,
    /// Total length in seconds.
    pub duration: f64,
}

/// Original: `Open`: builds the cumulative frame starts from the delays.
pub fn create_gif_timeline(gif: &ParsedGif) -> GifTimeline {
    let mut starts = vec![0u32];
    let mut total = 0;
    // Each frame starts where the previous one ends
    for index in 0..gif.frames.len() {
        total += frame_delay(gif, index);
        starts.push(total);
    }
    GifTimeline {
        starts,
        frame_count: gif.frames.len(),
        duration: f64::from(total) / 100.0,
    }
}

/// The timeline rebuilt from frame starts the host sent (centiseconds, total last).
pub fn create_gif_timeline_from_starts(starts: &[u32]) -> GifTimeline {
    GifTimeline {
        starts: starts.to_vec(),
        frame_count: starts.len().saturating_sub(1),
        duration: f64::from(starts.last().copied().unwrap_or(0)) / 100.0,
    }
}

/// Start of a frame in seconds (0 for an index outside the timeline).
pub fn frame_start(timeline: &GifTimeline, index: usize) -> f64 {
    f64::from(timeline.starts.get(index).copied().unwrap_or(0)) / 100.0
}

/// End of a frame in seconds (0 for an index outside the timeline).
pub fn frame_end(timeline: &GifTimeline, index: usize) -> f64 {
    f64::from(timeline.starts.get(index + 1).copied().unwrap_or(0)) / 100.0
}

/// The total in centiseconds.
fn total_of(timeline: &GifTimeline) -> f64 {
    f64::from(timeline.starts.last().copied().unwrap_or(0))
}

/// Original: `FrameAt`: the frame showing at a time.
pub fn frame_at(timeline: &GifTimeline, seconds: f64) -> usize {
    let total = total_of(timeline);
    let centiseconds = (seconds * 100.0).floor().clamp(0.0, (total - 1.0).max(0.0)) as u32;
    // An exact hit is the frame; otherwise the frame before the insertion point
    let index = match timeline.starts.binary_search(&centiseconds) {
        Ok(hit) => hit,
        Err(insertion) => insertion.saturating_sub(1),
    };
    index.min(timeline.frame_count.saturating_sub(1))
}

/// Original: `NearestBoundary`: the closest frame boundary to a time; `include_end` allows the boundary after the
/// last frame.
pub fn nearest_boundary(timeline: &GifTimeline, seconds: f64, include_end: bool) -> usize {
    let total = total_of(timeline);
    // C# `Math.Round` is banker's rounding on .5, kept here
    let scaled = seconds * 100.0;
    let floor = scaled.floor();
    // Exact halves round to even, everything else rounds normally
    let rounded = if scaled - floor == 0.5 {
        // A half goes to the even neighbour
        if floor % 2.0 == 0.0 { floor } else { floor + 1.0 }
    } else {
        scaled.round()
    };
    let centiseconds = rounded.clamp(0.0, total) as u32;
    // A boundary hit is exact, a miss picks a neighbour
    let index = match timeline.starts.binary_search(&centiseconds) {
        Ok(hit) => hit,
        Err(insertion) => {
            // Not on a boundary: pick the nearer neighbour, ties go to the later boundary
            let before = insertion
                .checked_sub(1)
                .and_then(|i| timeline.starts.get(i))
                .copied();
            let after = timeline.starts.get(insertion).copied();
            // The earlier boundary wins only when strictly nearer; at the end there is no later one
            match (before, after) {
                (Some(b), Some(a)) if centiseconds - b < a - centiseconds => insertion - 1,
                (Some(_), None) => insertion - 1,
                (Some(_) | None, Some(_) | None) => insertion,
            }
        }
    };
    // The end boundary exists only when it may be selected
    let limit = if include_end {
        timeline.frame_count
    } else {
        timeline.frame_count.saturating_sub(1)
    };
    index.min(limit)
}

/// Why an export cannot run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportRefusal {
    /// The range is outside the animation or empty.
    Range,
    /// The output is the source file.
    SourceOverwrite,
    /// The output is not a `.gif`.
    OutputExtension,
    /// A lossless cut would start on a dependent frame.
    DependentFrame,
}

/// Original: `Export`'s guards, in order: the first reason the export cannot run, or `None`.
pub fn check_gif_export(
    gif: &ParsedGif,
    source_path: &str,
    output_path: &str,
    first_frame: i64,
    end_frame_exclusive: i64,
    reencode: bool,
) -> Option<ExportRefusal> {
    // 1. The range must be inside the animation and non-empty
    if first_frame < 0 || end_frame_exclusive > gif.frames.len() as i64 || first_frame >= end_frame_exclusive
    {
        return Some(ExportRefusal::Range);
    }
    // 2. Never overwrite the source (case-insensitive like Windows paths)
    if source_path.to_lowercase() == output_path.to_lowercase() {
        return Some(ExportRefusal::SourceOverwrite);
    }
    // 3. The output must be a .gif file
    if !output_path.to_lowercase().ends_with(".gif") {
        return Some(ExportRefusal::OutputExtension);
    }
    // 4. A lossless cut cannot start on a frame that depends on earlier ones
    if !reencode && !can_copy_selection(gif, first_frame as usize, end_frame_exclusive as usize) {
        return Some(ExportRefusal::DependentFrame);
    }
    None
}

/// Original: `Reencode`: progress after frame `frame` of the cut, in percent.
pub fn trim_progress(frame: i64, first_frame: i64, end_frame_exclusive: i64) -> f64 {
    ((frame - first_frame + 1) as f64 / (end_frame_exclusive - first_frame) as f64) * 100.0
}

/// The trimmer's selection in frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameSelection {
    /// First frame kept.
    pub first: usize,
    /// One past the last frame kept.
    pub end_exclusive: usize,
}

/// The whole animation.
pub fn whole_selection(timeline: &GifTimeline) -> FrameSelection {
    FrameSelection {
        first: 0,
        end_exclusive: timeline.frame_count,
    }
}

/// "Set start here": the start moves to the current frame; an end at or before it moves to the end of that frame.
pub fn set_selection_start(selection: FrameSelection, frame: usize, frame_count: usize) -> FrameSelection {
    let first = frame.min(frame_count.saturating_sub(1));
    FrameSelection {
        first,
        // An end at or before the start moves to one frame after it
        end_exclusive: if selection.end_exclusive <= first {
            (first + 1).min(frame_count)
        } else {
            selection.end_exclusive
        },
    }
}

/// "Set end here": the end moves past the current frame; a start after it moves to that frame.
pub fn set_selection_end(selection: FrameSelection, frame: usize, frame_count: usize) -> FrameSelection {
    let end_exclusive = (frame + 1).clamp(1, frame_count.max(1));
    FrameSelection {
        first: selection.first.min(end_exclusive - 1),
        end_exclusive,
    }
}

/// Typed times snap to the nearest frame boundary (start) or boundary including the end (end).
pub fn select_from_times(timeline: &GifTimeline, start_seconds: f64, end_seconds: f64) -> FrameSelection {
    let first = nearest_boundary(timeline, start_seconds, false);
    let end = nearest_boundary(timeline, end_seconds, true);
    // An end at or before the start keeps at least the start frame
    FrameSelection {
        first,
        end_exclusive: end.max(first + 1),
    }
}

/// Start, end and length of a selection in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionTimes {
    /// Start in seconds.
    pub start: f64,
    /// End in seconds.
    pub end: f64,
    /// Length in seconds.
    pub length: f64,
}

/// The start and end times of a selection in seconds, and its length.
pub fn selection_times(timeline: &GifTimeline, selection: FrameSelection) -> SelectionTimes {
    let start = frame_start(timeline, selection.first);
    let end = frame_end(timeline, selection.end_exclusive.saturating_sub(1));
    SelectionTimes {
        start,
        end,
        length: end - start,
    }
}

/// The trimmer window's status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GifTrimStatus {
    /// Nothing happened yet.
    Idle,
    /// An export is running.
    Saving,
    /// The file was saved.
    Saved {
        /// The output path.
        output: String,
    },
    /// The user stopped the export.
    Cancelled,
    /// The export failed.
    Failed {
        /// The message.
        message: String,
    },
}

/// Status after a finished export.
pub fn gif_trim_status_after(
    ok: bool,
    output: Option<&str>,
    message: Option<&str>,
    refusal: Option<&str>,
) -> GifTrimStatus {
    // A saved file names itself
    if ok {
        return GifTrimStatus::Saved {
            output: output.unwrap_or("").to_owned(),
        };
    }
    // A stop is not a failure
    if refusal == Some("cancelled") {
        return GifTrimStatus::Cancelled;
    }
    GifTrimStatus::Failed {
        message: message.unwrap_or("").to_owned(),
    }
}
