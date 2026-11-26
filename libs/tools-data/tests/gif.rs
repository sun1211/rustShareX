//! GIF maker plan and model, and the lossless GIF trimmer (parser, copy, timeline, export guards).
//!
//! Ported from: `$TS packages/core/test/tools/gif-maker.test.ts` and `gif-trimmer.test.ts`. The `$TS` trimmer tests
//! build their GIF with the animated builder (LZW); this crate has no encoder, so the helpers below write the same
//! block structure with a dummy LZW payload, which is all the byte-level parser reads. The "copy" case compares the
//! frame blocks byte for byte instead of decoding the pixels.

use sx_tools_data::gif::{
    ExportRefusal, FrameSelection, GIF_MAKER_MAX_PREVIEW_DIMENSION, GifMakerError, GifMakerOptions,
    GifMakerStatus, GifTrimError, GifTrimStatus, add_gif_images, can_copy_selection, can_create_gif,
    check_gif_export, clamp_gif_delay, clamp_gif_repeat, copy_gif_range, create_gif_timeline, frame_at,
    frame_delay, frame_end, frame_start, gif_maker_preview_size, gif_maker_status_after,
    gif_maker_temporary_name, gif_output_suggestion, gif_trim_status_after, move_gif_image, nearest_boundary,
    needs_visual_validation, parse_gif, remove_gif_image, select_from_times, selection_times,
    set_selection_end, set_selection_start, trim_progress, whole_selection,
};

/// A hand-made frame: delay in centiseconds, graphic-control packed byte and the image rectangle.
struct RawFrame {
    /// Delay in centiseconds.
    delay: u16,
    /// Disposal << 2 | transparency flag.
    packed: u8,
    /// Left, top, width, height.
    rect: [u8; 4],
}

/// A frame covering the 8x8 screen with the given delay.
fn frame(delay: u16) -> RawFrame {
    RawFrame {
        delay,
        packed: 0,
        rect: [0, 0, 8, 8],
    }
}

/// The bytes of one frame: graphic control, image descriptor, LZW size, one data sub-block, terminator.
fn frame_bytes(f: &RawFrame) -> Vec<u8> {
    let [left, top, width, height] = f.rect;
    vec![
        0x21,
        0xf9,
        4,
        f.packed,
        (f.delay & 0xff) as u8,
        (f.delay >> 8) as u8,
        0,
        0,
        0x2c,
        left,
        0,
        top,
        0,
        width,
        0,
        height,
        0,
        0,
        2,
        1,
        0x44,
        0,
    ]
}

/// An 8x8 GIF with no color tables and a dummy LZW payload.
fn raw_gif(frames: &[RawFrame], extra: &[u8]) -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    out.extend([8, 0, 8, 0, 0, 0, 0]);
    out.extend(extra);
    // Each frame follows the header and extras in order
    for f in frames {
        out.extend(frame_bytes(f));
    }
    out.push(0x3b);
    out
}

/// A 3-frame GIF with a loop block (3 repeats): delays 10, 20, 30 cs (the `$TS` red/green/blue builder output).
fn make_gif() -> Vec<u8> {
    let mut loop_block = vec![0x21, 0xff, 11];
    loop_block.extend(b"NETSCAPE2.0");
    loop_block.extend([3, 1, 3, 0, 0]);
    raw_gif(&[frame(10), frame(20), frame(30)], &loop_block)
}

/// Covers: [F-TOOL-GIF-03]
#[test]
fn maker_validation_order_and_limits() {
    // Ported: "validates image count, delay range and repeat range in the original order"
    let ok = GifMakerOptions {
        delay: 100,
        looped: true,
        repeat_count: 0,
    };
    let with = |delay: i64, repeat_count: i64| GifMakerOptions {
        delay,
        repeat_count,
        ..ok
    };
    let got = [
        sx_tools_data::gif::validate_gif_maker(1, &ok),
        sx_tools_data::gif::validate_gif_maker(2, &with(9, 0)),
        sx_tools_data::gif::validate_gif_maker(2, &with(655_351, 0)),
        sx_tools_data::gif::validate_gif_maker(2, &with(100, -1)),
        sx_tools_data::gif::validate_gif_maker(2, &with(100, 65_536)),
        sx_tools_data::gif::validate_gif_maker(2, &ok),
    ];
    assert_eq!(
        got,
        [
            Some(GifMakerError::TooFewImages),
            Some(GifMakerError::DelayTooSmall),
            Some(GifMakerError::DelayTooLarge),
            Some(GifMakerError::RepeatNegative),
            Some(GifMakerError::RepeatTooLarge),
            None
        ]
    );
    // The limits themselves are valid
    assert_eq!(sx_tools_data::gif::validate_gif_maker(2, &with(10, 0)), None);
    assert_eq!(
        sx_tools_data::gif::validate_gif_maker(2, &with(655_350, 65_535)),
        None
    );
}

/// Covers: [F-TOOL-GIF-03]
#[test]
fn maker_preview_is_capped_and_keeps_ratio() {
    // Ported: "caps the preview at 1200 px on the larger side and keeps the ratio"
    assert_eq!(GIF_MAKER_MAX_PREVIEW_DIMENSION, 1200);
    // Small enough, wide, tall, and extreme (width would round to 0, so at least 1)
    assert_eq!(gif_maker_preview_size(800, 600), (800, 600));
    assert_eq!(gif_maker_preview_size(2400, 1200), (1200, 600));
    assert_eq!(gif_maker_preview_size(600, 3000), (240, 1200));
    assert_eq!(gif_maker_preview_size(1, 6000), (1, 1200));
}

/// Covers: [F-TOOL-GIF-03]
#[test]
fn maker_temporary_name() {
    // Ported: "names the temporary file next to the output"
    assert_eq!(gif_maker_temporary_name("out.gif", "abc"), ".out.gif.abc.tmp");
}

/// Covers: [F-TOOL-GIF-01]
#[test]
fn parse_reads_frames_delays_and_loop() {
    // Ported: "reads frames, delays and the loop count of a GIF from the builder"
    let gif = parse_gif(&make_gif()).unwrap_or_else(|_| unreachable_gif());
    let delays: Vec<u16> = gif.frames.iter().map(|f| f.delay).collect();
    assert_eq!(
        (delays, gif.looped, gif.repeat_count),
        (vec![10, 20, 30], true, 3)
    );
}

/// A parse failure where success was required (keeps the tests free of unwrap).
fn unreachable_gif() -> sx_tools_data::gif::ParsedGif {
    sx_tools_data::gif::ParsedGif {
        header_length: 0,
        blocks: Vec::new(),
        frames: Vec::new(),
        looped: false,
        repeat_count: 0,
    }
}

/// Covers: [F-TOOL-GIF-01]
#[test]
fn parse_raises_minimum_delay() {
    // Ported: "raises the minimum delay to 1 and defaults a frame without control block to 10"
    let gif = parse_gif(&raw_gif(&[frame(0), frame(5)], &[])).unwrap_or_else(|_| unreachable_gif());
    // A stored 0 delay plays as 1 centisecond
    assert_eq!([frame_delay(&gif, 0), frame_delay(&gif, 1)], [1, 5]);
}

/// Covers: [F-TOOL-GIF-01]
#[test]
fn parse_rejects_bad_files() {
    // Ported: "rejects bad signatures, one-frame files, truncated files and plain text blocks"
    // Not a GIF
    assert_eq!(parse_gif(&[1, 2, 3]).err(), Some(GifTrimError::InvalidGif));
    // Only one frame is not an animation
    assert_eq!(
        parse_gif(&raw_gif(&[frame(5)], &[])).err(),
        Some(GifTrimError::InvalidGif)
    );
    // Cut off in the middle of a frame
    let whole = make_gif();
    assert_eq!(
        parse_gif(&whole[..whole.len() - 10]).err(),
        Some(GifTrimError::InvalidGif)
    );
    // A frame outside the 8x8 screen
    let outside = RawFrame {
        rect: [4, 0, 8, 8],
        ..frame(5)
    };
    assert_eq!(
        parse_gif(&raw_gif(&[frame(5), outside], &[])).err(),
        Some(GifTrimError::InvalidGif)
    );
    // Plain text extension (label 0x01) cannot be cut safely
    assert_eq!(
        parse_gif(&raw_gif(&[frame(5), frame(5)], &[0x21, 0x01, 0, 0])).err(),
        Some(GifTrimError::UnsupportedGif)
    );
}

/// Covers: [F-TOOL-GIF-01]
#[test]
fn parse_rejects_edge_cases() {
    // Rust edge cases of the same guards: zero-sized screen, signature only, a dangling control block
    let mut zero = raw_gif(&[frame(5), frame(5)], &[]);
    zero[6] = 0;
    zero[7] = 0;
    assert_eq!(parse_gif(&zero).err(), Some(GifTrimError::InvalidGif));
    assert_eq!(parse_gif(b"GIF89a").err(), Some(GifTrimError::InvalidGif));
    assert_eq!(parse_gif(&[]).err(), Some(GifTrimError::InvalidGif));
    let mut dangling = raw_gif(&[frame(5), frame(5)], &[]);
    // A graphic control block right before the trailer
    dangling.pop();
    dangling.extend([0x21, 0xf9, 4, 0, 5, 0, 0, 0, 0x3b]);
    assert_eq!(parse_gif(&dangling).err(), Some(GifTrimError::InvalidGif));
}

/// Covers: [F-TOOL-GIF-01]
#[test]
fn copy_keeps_frame_blocks_delays_and_loop() {
    // Ported: "copies the selected frames byte-for-byte and keeps their delays and the loop block"
    let bytes = make_gif();
    let gif = parse_gif(&bytes).unwrap_or_else(|_| unreachable_gif());
    let cut = copy_gif_range(&bytes, &gif, 1, 3).unwrap_or_default();
    // 1. Two frames, original delays, loop kept, valid trailer
    let reparsed = parse_gif(&cut).unwrap_or_else(|_| unreachable_gif());
    let delays: Vec<u16> = reparsed.frames.iter().map(|f| f.delay).collect();
    assert_eq!(
        (
            delays,
            reparsed.looped,
            reparsed.repeat_count,
            cut.last().copied()
        ),
        (vec![20, 30], true, 3, Some(0x3b))
    );
    // 2. The cut is the header + loop block + the original blocks of frames 1 and 2 + trailer
    let mut expected = bytes[..gif.header_length].to_vec();
    expected.extend([0x21, 0xff, 11]);
    expected.extend(b"NETSCAPE2.0");
    expected.extend([3, 1, 3, 0, 0]);
    expected.extend(frame_bytes(&frame(20)));
    expected.extend(frame_bytes(&frame(30)));
    expected.push(0x3b);
    assert_eq!(cut, expected);
}

/// Covers: [F-TOOL-GIF-01]
#[test]
fn copy_refuses_restore_to_previous_start() {
    // Ported: "refuses a cut that starts on a restore-to-previous frame, except a single frame"
    let restore = RawFrame {
        packed: 3 << 2,
        ..frame(5)
    };
    let bytes = raw_gif(&[frame(5), restore, frame(5)], &[]);
    let gif = parse_gif(&bytes).unwrap_or_else(|_| unreachable_gif());
    // Frame 1 has disposal 3 and depends on frame 0
    assert_eq!(
        [
            can_copy_selection(&gif, 1, 3),
            can_copy_selection(&gif, 1, 2),
            can_copy_selection(&gif, 0, 3)
        ],
        [false, true, true]
    );
    assert_eq!(
        copy_gif_range(&bytes, &gif, 1, 3),
        Err(GifTrimError::DependentFrame)
    );
}

/// Covers: [F-TOOL-GIF-01]
#[test]
fn partial_or_transparent_start_needs_visual_validation() {
    // Ported: "asks for visual validation when the cut starts on a partial or transparent frame"
    let partial = RawFrame {
        rect: [1, 1, 4, 4],
        ..frame(5)
    };
    let transparent = RawFrame {
        packed: 1,
        ..frame(5)
    };
    let gif = parse_gif(&raw_gif(&[frame(5), partial, transparent, frame(5)], &[]))
        .unwrap_or_else(|_| unreachable_gif());
    // Partial frame, transparent frame, full opaque frame; the first frame never needs it
    assert_eq!(
        [
            needs_visual_validation(&gif, 1),
            needs_visual_validation(&gif, 2),
            needs_visual_validation(&gif, 3),
            needs_visual_validation(&gif, 0)
        ],
        [true, true, false, false]
    );
}

/// Covers: [F-TOOL-GIF-02]
#[test]
fn timeline_starts_and_frame_lookup() {
    // Ported: "builds cumulative starts and maps times to frames"
    let gif = parse_gif(&make_gif()).unwrap_or_else(|_| unreachable_gif());
    let timeline = create_gif_timeline(&gif);
    // Starts 0, 10, 30, 60 centiseconds
    assert_eq!(timeline.starts, [0, 10, 30, 60]);
    assert!((timeline.duration - 0.6).abs() < 1e-12);
    assert!((frame_start(&timeline, 1) - 0.1).abs() < 1e-12);
    assert!((frame_end(&timeline, 1) - 0.3).abs() < 1e-12);
    // Times inside frames, on boundaries, and past the end
    let at: Vec<usize> = [0.0, 0.09, 0.1, 0.29, 0.3, 99.0]
        .iter()
        .map(|t| frame_at(&timeline, *t))
        .collect();
    assert_eq!(at, [0, 0, 1, 1, 2, 2]);
}

/// Covers: [F-TOOL-GIF-02]
#[test]
fn nearest_boundary_snaps_and_ties_go_later() {
    // Ported: "snaps to the nearest frame boundary; ties go to the later one; includeEnd allows the last boundary"
    let gif = parse_gif(&make_gif()).unwrap_or_else(|_| unreachable_gif());
    let timeline = create_gif_timeline(&gif);
    // Boundaries are at 0, 10, 30, 60 cs: 4 -> 0, 6 -> 10, 19 -> 10 (9 vs 11 away), 21 -> 30, 55 -> 60
    let got: Vec<usize> = [0.04, 0.06, 0.19, 0.21, 0.55]
        .iter()
        .map(|t| nearest_boundary(&timeline, *t, true))
        .collect();
    assert_eq!(got, [0, 1, 1, 2, 3]);
    // Without includeEnd the boundary after the last frame is clamped to the last frame index
    assert_eq!(nearest_boundary(&timeline, 0.6, false), 2);
    // A tie (20 cs sits between 10 and 30) goes to the later boundary
    assert_eq!(nearest_boundary(&timeline, 0.2, true), 2);
}

/// Covers: [F-TOOL-GIF-02]
#[test]
fn export_guards_in_order_and_progress() {
    // Ported: "checks the export guards in order and reports progress"
    let gif = parse_gif(&make_gif()).unwrap_or_else(|_| unreachable_gif());
    // Range, same file (case-insensitive), wrong extension, then fine
    assert_eq!(
        check_gif_export(&gif, "a.gif", "b.gif", 2, 2, false),
        Some(ExportRefusal::Range)
    );
    assert_eq!(
        check_gif_export(&gif, "a.gif", "A.GIF", 0, 2, false),
        Some(ExportRefusal::SourceOverwrite)
    );
    assert_eq!(
        check_gif_export(&gif, "a.gif", "b.png", 0, 2, false),
        Some(ExportRefusal::OutputExtension)
    );
    assert_eq!(check_gif_export(&gif, "a.gif", "b.gif", 0, 2, false), None);
    // Out-of-range and negative starts are range errors too
    assert_eq!(
        check_gif_export(&gif, "a.gif", "b.gif", -1, 2, false),
        Some(ExportRefusal::Range)
    );
    assert_eq!(
        check_gif_export(&gif, "a.gif", "b.gif", 0, 4, false),
        Some(ExportRefusal::Range)
    );
    assert!((trim_progress(2, 1, 3) - 100.0).abs() < 1e-12);
}

/// Covers: [F-TOOL-GIF-02]
#[test]
fn export_refuses_dependent_start_only_when_lossless() {
    // Rust-added edge of the guard order (the `$TS` guard has this branch but no case)
    let restore = RawFrame {
        packed: 3 << 2,
        ..frame(5)
    };
    let gif = parse_gif(&raw_gif(&[frame(5), restore, frame(5)], &[])).unwrap_or_else(|_| unreachable_gif());
    assert_eq!(
        check_gif_export(&gif, "a.gif", "b.gif", 1, 3, false),
        Some(ExportRefusal::DependentFrame)
    );
    // A re-encode does not need the earlier frame blocks
    assert_eq!(check_gif_export(&gif, "a.gif", "b.gif", 1, 3, true), None);
}

/// Covers: [F-TOOL-GIF-02] [F-TOOL-GIF-03]
#[test]
fn window_models_follow_the_original_rules() {
    // Rust-added coverage of the window models ported from model.ts (no `$TS` case)
    let gif = parse_gif(&make_gif()).unwrap_or_else(|_| unreachable_gif());
    let timeline = create_gif_timeline(&gif);
    assert_eq!(
        whole_selection(&timeline),
        FrameSelection {
            first: 0,
            end_exclusive: 3
        }
    );
    // The start moves; an end at or before it moves to the end of that frame
    let sel = FrameSelection {
        first: 0,
        end_exclusive: 1,
    };
    assert_eq!(
        set_selection_start(sel, 2, 3),
        FrameSelection {
            first: 2,
            end_exclusive: 3
        }
    );
    // The end moves past the current frame; a start after it moves to that frame
    let sel = FrameSelection {
        first: 2,
        end_exclusive: 3,
    };
    assert_eq!(
        set_selection_end(sel, 0, 3),
        FrameSelection {
            first: 0,
            end_exclusive: 1
        }
    );
    // Typed times snap, and an end before the start keeps one frame
    assert_eq!(
        select_from_times(&timeline, 0.1, 0.0),
        FrameSelection {
            first: 1,
            end_exclusive: 2
        }
    );
    let times = selection_times(
        &timeline,
        FrameSelection {
            first: 1,
            end_exclusive: 3,
        },
    );
    assert!(
        (times.start - 0.1).abs() < 1e-12
            && (times.end - 0.6).abs() < 1e-12
            && (times.length - 0.5).abs() < 1e-12
    );
    assert_eq!(
        gif_trim_status_after(true, Some("o.gif"), None, None),
        GifTrimStatus::Saved {
            output: "o.gif".into()
        }
    );
    assert_eq!(
        gif_trim_status_after(false, None, None, Some("cancelled")),
        GifTrimStatus::Cancelled
    );
    assert_eq!(
        gif_trim_status_after(false, None, Some("boom"), None),
        GifTrimStatus::Failed {
            message: "boom".into()
        }
    );
    // Maker model: clamps, list edits, create guard, suggestion, status
    assert_eq!(
        (
            clamp_gif_delay(5.0),
            clamp_gif_delay(f64::NAN),
            clamp_gif_delay(99_999.9)
        ),
        (10, 10, 60_000)
    );
    assert_eq!((clamp_gif_repeat(-3.0), clamp_gif_repeat(70_000.0)), (0, 65_535));
    let list = add_gif_images(&["a".to_owned()], &["a".to_owned(), "b".to_owned()]);
    assert_eq!(list, ["a", "a", "b"]);
    assert_eq!(remove_gif_image(&list, 9), list);
    assert_eq!(remove_gif_image(&list, 0), ["a", "b"]);
    assert_eq!(move_gif_image(&list, 0, -1), list);
    assert_eq!(move_gif_image(&list, 1, 1), ["a", "b", "a"]);
    assert!(can_create_gif(2, false) && !can_create_gif(1, false) && !can_create_gif(2, true));
    assert_eq!(gif_output_suggestion("/a.b/first.png"), "/a.b/first.gif");
    assert_eq!(gif_output_suggestion("/a.b/first"), "/a.b/first.gif");
    assert_eq!(
        gif_maker_status_after(false, None, Some("bad")),
        GifMakerStatus::Failed {
            message: "bad".into()
        }
    );
}
