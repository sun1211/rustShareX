//! Ported from: `$TS packages/core/test/pipeline/planners.test.ts` (16 cases), `drop-window.test.ts` (2) and the
//! "flag sets" block of `domain/jobs-flags.test.ts`, plus Rust-only edge cases.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_contracts::flags::{AfterCaptureTasks as F, AfterUploadTasks as U};
use sx_contracts::image::ImageFormat;
use sx_pipeline_plan::{
    AfterCaptureOptions, AfterCaptureWindowAction, CaptureContext, DataType, DropRect, EncodeSettings,
    FileExistsDecision, FileExistsOutcome, MenuFlagSkips, PathParts, QualitySearch, QuickTaskInfo,
    RunSettings, Size, ThumbnailSettings, apply_after_capture_window, apply_quick_task, custom_file_name,
    data_type_by_extension, decide_auto_jpeg, decode_after_capture, decode_after_capture_mask,
    decode_after_upload, decode_after_upload_mask, drop_opacity_of, drop_window_bounds, encode_after_capture,
    encode_after_upload, plan_after_capture, plan_encoding, prepare_after_capture_flags,
    resolve_existing_file, search_jpeg_quality, should_create_thumbnail, should_delete_file_for,
    thumbnail_file_name, thumbnail_size, unique_file_name, without_menu_flags,
};
use sx_pipeline_plan::{CompletionInput, FileExistAction, TaskJob};

fn plan_kinds(flags: F) -> Vec<&'static str> {
    plan_after_capture(flags, AfterCaptureOptions::default())
        .iter()
        .map(|step| step.kind())
        .collect()
}

/// Covers: [F-CAP-20]
#[test]
fn overlay_annotated_capture_skips_the_editor_and_effects_follow_region_captures() {
    // Ported: $TS planners.test.ts "[F-CAP-20] an overlay-annotated capture skips the editor step; ..."
    let options = AfterCaptureOptions {
        already_annotated: true,
        has_active_actions: false,
    };
    assert!(plan_after_capture(F::ANNOTATE_IMAGE, options).is_empty());
    // Neither flag survives a non-region capture without annotation support
    let ctx = CaptureContext {
        allow_annotation: false,
        is_region_capture: false,
        image_effect_only_region_capture: true,
    };
    assert!(prepare_after_capture_flags(F::ADD_IMAGE_EFFECTS | F::ANNOTATE_IMAGE, ctx).is_empty());
}

/// Covers: [F-PIPE-32]
#[test]
fn persist_before_risk_an_upload_without_a_save_keeps_a_recovery_file() {
    // Ported: $TS planners.test.ts "[F-PIPE-32] persist-before-risk: upload without a save keeps a recovery file"
    assert!(plan_kinds(F::UPLOAD_IMAGE_TO_HOST).contains(&"persist-recovery"));
    assert!(!plan_kinds(F::UPLOAD_IMAGE_TO_HOST | F::SAVE_IMAGE_TO_FILE).contains(&"persist-recovery"));
}

/// Covers: [F-PIPE-32]
#[test]
fn delete_file_applies_only_after_a_successful_upload() {
    // Ported: $TS planners.test.ts "[F-PIPE-32] DeleteFile applies only after a successful upload"
    // X1 through the narrow entry point the executor uses
    assert!(!should_delete_file_for(
        TaskJob::Job,
        F::DELETE_FILE,
        false,
        true,
        true,
        false
    ));
    assert!(should_delete_file_for(
        TaskJob::Job,
        F::DELETE_FILE,
        false,
        true,
        true,
        true
    ));
    // The wide input type reaches the same answer
    let input = CompletionInput {
        job: TaskJob::Job,
        stop_requested: false,
        has_errors: false,
        result_text: String::new(),
        has_url: false,
        after_capture: F::DELETE_FILE,
        use_after_capture_tasks_during_file_upload: false,
        file_path_exists: true,
        upload_requested: true,
        upload_succeeded: false,
        url_copied_early: false,
        clipboard_holds_text: false,
        history_save_tasks: false,
        history_check_url: false,
        show_toast: false,
        suppressed_by_fullscreen: false,
        show_after_upload_window: false,
        is_upload_job: true,
    };
    assert!(!sx_pipeline_plan::should_delete_file(&input));
}

/// Covers: [F-UP-04]
#[test]
fn data_type_by_extension_image_text_and_file_lists() {
    // Ported: $TS planners.test.ts "[F-UP-04] image, text and file lists, case-insensitive with optional dot"
    let img = ["png".to_string(), ".JPG".to_string()];
    let txt = ["txt".to_string(), "log".to_string()];
    assert_eq!(data_type_by_extension("a.PNG", &img, &txt), DataType::Image);
    assert_eq!(data_type_by_extension("a.jpg", &img, &txt), DataType::Image);
    assert_eq!(data_type_by_extension("notes.Log", &img, &txt), DataType::Text);
    assert_eq!(data_type_by_extension("a.zip", &img, &txt), DataType::File);
    assert_eq!(data_type_by_extension("noext", &img, &txt), DataType::File);
}

/// Covers: [F-UP-04]
#[test]
fn data_type_by_extension_edge_cases() {
    // Edge cases: empty lists, a trailing dot, a double extension (the last one counts) and an empty list entry
    let none: [String; 0] = [];
    assert_eq!(data_type_by_extension("a.png", &none, &none), DataType::File);
    let img = ["png".to_string(), String::new()];
    assert_eq!(data_type_by_extension("a.", &img, &none), DataType::File);
    assert_eq!(data_type_by_extension("a.tar.png", &img, &none), DataType::Image);
    assert_eq!(data_type_by_extension("", &img, &none), DataType::File);
}

fn run_settings(capture: F, upload: U) -> RunSettings {
    RunSettings {
        after_capture: capture,
        after_upload: upload,
        file_name: None,
    }
}

/// Covers: [FS-06-02]
#[test]
fn a_quick_task_preset_replaces_the_tasks_for_one_run_only() {
    // Ported: $TS planners.test.ts "[FS-06-02] a preset replaces the tasks for one run only"
    let current = run_settings(F::SAVE_IMAGE_TO_FILE | F::SHOW_QUICK_TASK_MENU, U::empty());
    let preset = QuickTaskInfo {
        name: None,
        after_capture_tasks: "CopyImageToClipboard, UploadImageToHost".into(),
        after_upload_tasks: "CopyURLToClipboard".into(),
    };
    let next = apply_quick_task(&current, &preset);
    assert_eq!(
        next.after_capture,
        F::COPY_IMAGE_TO_CLIPBOARD | F::UPLOAD_IMAGE_TO_HOST
    );
    assert_eq!(next.after_upload, U::COPY_URL_TO_CLIPBOARD);
    // The input is untouched
    assert!(current.after_capture.contains(F::SAVE_IMAGE_TO_FILE));
}

/// Covers: [FS-06-02]
#[test]
fn re_entry_drops_the_menu_and_window_flags_so_they_do_not_show_twice() {
    // Ported: $TS planners.test.ts "[FS-06-02] re-entry drops the menu and window flags ..."
    let flags = F::SHOW_QUICK_TASK_MENU | F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE;
    let skips = MenuFlagSkips {
        skip_quick_task_menu: true,
        skip_after_capture_window: false,
    };
    assert_eq!(
        without_menu_flags(flags, skips),
        F::SAVE_IMAGE_TO_FILE | F::SHOW_AFTER_CAPTURE_WINDOW
    );
}

/// Covers: [FS-06-02]
#[test]
fn the_after_capture_window_cancels_copies_or_continues() {
    // Ported: $TS planners.test.ts "[FS-06-02] window: cancel aborts, Copy keeps only the clipboard, rename ..."
    let current = run_settings(F::SAVE_IMAGE_TO_FILE, U::empty());
    // Cancel aborts the whole task
    assert_eq!(
        apply_after_capture_window(&current, AfterCaptureWindowAction::Cancel),
        None
    );
    // Copy narrows the task to a clipboard copy
    let copy = apply_after_capture_window(
        &current,
        AfterCaptureWindowAction::Copy {
            file_name: "x".into(),
        },
    );
    assert_eq!(copy.map(|r| r.after_capture), Some(F::COPY_IMAGE_TO_CLIPBOARD));
    // Continue takes the window's choices
    let go = apply_after_capture_window(
        &current,
        AfterCaptureWindowAction::Continue {
            file_name: "y.png".into(),
            after_capture: F::PIN_TO_SCREEN,
            after_upload: U::OPEN_URL,
        },
    )
    .unwrap();
    assert_eq!(
        (go.after_capture, go.after_upload, go.file_name.as_deref()),
        (F::PIN_TO_SCREEN, U::OPEN_URL, Some("y.png"))
    );
    // The edited name applies only when it differs from the generated one
    assert_eq!(custom_file_name("a.png", "a.png"), None);
    assert_eq!(custom_file_name("a.png", ""), None);
    assert_eq!(custom_file_name("a.png", "b.png"), Some("b.png".to_string()));
}

fn image_settings() -> EncodeSettings {
    EncodeSettings {
        auto_use_jpeg: true,
        auto_use_jpeg_size: 2000,
        auto_jpeg_quality: false,
        jpeg_quality: 80,
        ..EncodeSettings::default()
    }
}

/// Covers: [FS-06-03]
#[test]
fn auto_jpeg_limit_is_size_times_1000_bytes() {
    // Ported: $TS planners.test.ts "[FS-06-03] auto JPEG: limit is size×1000 bytes; ..."
    let plan = plan_encoding(&image_settings(), false);
    assert_eq!(plan.auto_jpeg.map(|a| a.size_limit_bytes), Some(2_000_000));
    // At or below the limit stays PNG, above switches
    assert!(!decide_auto_jpeg(&plan, 80, 2_000_000, false).use_jpeg);
    assert!(!decide_auto_jpeg(&plan, 80, 1_999_999, false).use_jpeg);
    let over = decide_auto_jpeg(&plan, 80, 2_000_001, false);
    assert_eq!((over.use_jpeg, over.quality, over.search), (true, Some(80), None));
    // The encoder hit the limit early: switch whatever the final size
    assert!(decide_auto_jpeg(&plan, 80, 10, true).use_jpeg);
}

/// Covers: [FS-06-03]
#[test]
fn auto_quality_searches_100_to_70_in_steps_of_2_and_stops_at_the_first_fit() {
    // Ported: $TS planners.test.ts "[FS-06-03] auto quality searches 100→70 in steps of 2 ..."
    let settings = EncodeSettings {
        auto_jpeg_quality: true,
        ..image_settings()
    };
    let plan = plan_encoding(&settings, false);
    assert_eq!(
        decide_auto_jpeg(&plan, 80, 3_000_000, false).search,
        Some(QualitySearch {
            max: 100,
            min: 70,
            step: 2
        })
    );
    // The first quality fits: one try
    let mut tried = Vec::new();
    let found = search_jpeg_quality(
        1000,
        |q| {
            tried.push(q);
            (q * 10) as u64
        },
        QualitySearch::DEFAULT,
    );
    assert_eq!((found.quality, found.bytes), (100, 1000));
    assert_eq!(tried, [100]);
    // Nothing fits: every quality is tried and the smallest one is returned
    let mut tried2 = Vec::new();
    let worst = search_jpeg_quality(
        5,
        |q| {
            tried2.push(q);
            (q * 10) as u64
        },
        QualitySearch::DEFAULT,
    );
    assert_eq!(worst.quality, 70);
    assert_eq!((tried2.first(), tried2.last()), (Some(&100), Some(&70)));
    assert_eq!(tried2.len(), 16);
}

/// Covers: [FS-06-03]
#[test]
fn quality_search_sanitizes_hand_edited_ranges() {
    // Edge cases: empty range tries min once; a zero step becomes 1; values clamp to 0..=100
    let mut tried = Vec::new();
    let empty = search_jpeg_quality(
        0,
        |q| {
            tried.push(q);
            1
        },
        QualitySearch {
            max: 50,
            min: 80,
            step: 2,
        },
    );
    assert_eq!((empty.quality, tried.as_slice()), (80, [80].as_slice()));
    let mut steps = Vec::new();
    search_jpeg_quality(
        0,
        |q| {
            steps.push(q);
            1
        },
        QualitySearch {
            max: 73,
            min: 70,
            step: 0,
        },
    );
    assert_eq!(steps, [73, 72, 71, 70]);
    let mut wild = Vec::new();
    search_jpeg_quality(
        0,
        |q| {
            wild.push(q);
            1
        },
        QualitySearch {
            max: 500,
            min: -5,
            step: 1000,
        },
    );
    // Clamped to 100..=0 with a step of 100: two tries
    assert_eq!(wild, [100, 0]);
}

/// Covers: [FS-06-03]
#[test]
fn a_jpeg_target_never_auto_switches() {
    // Ported: $TS planners.test.ts "[FS-06-03] a JPEG target never auto-switches"
    let settings = EncodeSettings {
        image_format: "JPEG".into(),
        ..image_settings()
    };
    assert!(plan_encoding(&settings, false).auto_jpeg.is_none());
}

/// Covers: [FS-06-11]
#[test]
fn per_format_options_png_jpeg_gif_bmp_and_unknown_means_png() {
    // Ported: $TS planners.test.ts "[FS-06-11] per-format options: PNG depth/filter/strip, JPEG white fill, ..."
    let base = EncodeSettings::default();
    let with = |name: &str| EncodeSettings {
        image_format: name.into(),
        ..base.clone()
    };
    assert_eq!(
        plan_encoding(&with("PNG"), true).png.map(|p| p.strip_color_space),
        Some(true)
    );
    let jpeg = plan_encoding(&with("JPEG"), false);
    assert_eq!(jpeg.jpeg.map(|j| j.fill_white), Some(true));
    assert_eq!(jpeg.extension, "jpg");
    assert!(plan_encoding(&with("GIF"), false).gif.is_some());
    assert!(plan_encoding(&with("BMP"), false).bmp.is_some());
    assert_eq!(plan_encoding(&with("weird"), false).format, ImageFormat::Png);
}

/// Covers: [FS-06-11]
#[test]
fn encoding_edge_cases_png_compression_clamps_and_only_the_chosen_format_carries_options() {
    // Edge cases: compression clamps to zlib's 0..=9; names are case-insensitive; other formats carry nothing
    let high = EncodeSettings {
        png_compression_level: 99,
        ..EncodeSettings::default()
    };
    assert_eq!(
        plan_encoding(&high, false).png.map(|p| p.compression_level),
        Some(9)
    );
    let low = EncodeSettings {
        png_compression_level: -4,
        ..EncodeSettings::default()
    };
    assert_eq!(
        plan_encoding(&low, false).png.map(|p| p.compression_level),
        Some(0)
    );
    let lower = EncodeSettings {
        image_format: "jpg".into(),
        ..EncodeSettings::default()
    };
    let plan = plan_encoding(&lower, false);
    assert_eq!(plan.format, ImageFormat::Jpeg);
    assert!(plan.png.is_none() && plan.gif.is_none() && plan.bmp.is_none());
}

struct Posix;

impl PathParts for Posix {
    fn join(&self, dir: &str, name: &str) -> String {
        format!("{dir}/{name}")
    }
    fn dirname(&self, _path: &str) -> String {
        "/o".into()
    }
    fn basename(&self, _path: &str) -> String {
        "a.png".into()
    }
}

fn exists(candidate: &str) -> bool {
    candidate == "/o/a.png"
}

fn resolve(action: FileExistAction, decision: FileExistsDecision) -> FileExistsOutcome {
    resolve_existing_file(action, "/o/a.png", &exists, &mut |_| decision.clone(), &Posix)
}

fn write(path: &str) -> FileExistsOutcome {
    FileExistsOutcome::Write(path.into())
}

/// Covers: [FS-06-04]
#[test]
fn file_exists_each_configured_action() {
    // Ported: $TS planners.test.ts "[FS-06-04] each configured action"
    assert_eq!(
        resolve(FileExistAction::Overwrite, FileExistsDecision::Cancel),
        write("/o/a.png")
    );
    assert_eq!(
        resolve(FileExistAction::UniqueName, FileExistsDecision::Cancel),
        write("/o/a (2).png")
    );
    assert_eq!(
        resolve(FileExistAction::Cancel, FileExistsDecision::Overwrite),
        FileExistsOutcome::Skip
    );
}

/// Covers: [FS-06-04]
#[test]
fn file_exists_ask_maps_each_window_choice() {
    // Ported: $TS planners.test.ts "[FS-06-04] Ask → each window choice; cancel skips the save but not the task"
    assert_eq!(
        resolve(FileExistAction::Ask, FileExistsDecision::Overwrite),
        write("/o/a.png")
    );
    assert_eq!(
        resolve(FileExistAction::Ask, FileExistsDecision::Unique),
        write("/o/a (2).png")
    );
    assert_eq!(
        resolve(
            FileExistAction::Ask,
            FileExistsDecision::Rename("/o/z.png".into())
        ),
        write("/o/z.png")
    );
    assert_eq!(
        resolve(FileExistAction::Ask, FileExistsDecision::Cancel),
        FileExistsOutcome::Skip
    );
}

/// Covers: [FS-06-10]
#[test]
fn file_exists_window_is_offered_the_unique_name_as_its_suggestion() {
    // Ported: $TS planners.test.ts "[FS-06-10] the window is offered the unique name as its suggestion"
    let mut seen = String::new();
    resolve_existing_file(
        FileExistAction::Ask,
        "/o/a.png",
        &exists,
        &mut |suggested| {
            seen = suggested.to_string();
            FileExistsDecision::Cancel
        },
        &Posix,
    );
    assert_eq!(seen, "/o/a (2).png");
}

/// Covers: [FS-06-04]
#[test]
fn unique_file_names_count_up_and_continue_an_existing_counter() {
    // Original: FileHelpers.GetUniqueFilePath: a free name is unchanged, "a (3)" continues at 4
    assert_eq!(unique_file_name("a.png", &|_| false), "a.png");
    let taken = ["a.png", "a (2).png", "a (3).png"];
    assert_eq!(unique_file_name("a.png", &|n| taken.contains(&n)), "a (4).png");
    assert_eq!(
        unique_file_name("a (3).png", &|n| taken.contains(&n)),
        "a (4).png"
    );
    // A leading dot belongs to the stem
    assert_eq!(unique_file_name(".env", &|n| n == ".env"), ".env (2)");
}

fn thumbnails() -> ThumbnailSettings {
    ThumbnailSettings {
        width: 100,
        height: 50,
        name: "_th".into(),
        check_size: true,
    }
}

/// Covers: [FS-06-05]
#[test]
fn thumbnail_check_size_needs_the_image_larger_than_both_dimensions() {
    // Ported: $TS planners.test.ts "[FS-06-05] ThumbnailCheckSize needs the image larger than both dimensions"
    let s = thumbnails();
    assert!(should_create_thumbnail(
        &s,
        Size {
            width: 200,
            height: 100
        }
    ));
    assert!(!should_create_thumbnail(
        &s,
        Size {
            width: 100,
            height: 100
        }
    ));
    let unchecked = ThumbnailSettings {
        check_size: false,
        ..thumbnails()
    };
    assert!(should_create_thumbnail(
        &unchecked,
        Size {
            width: 10,
            height: 10
        }
    ));
    // No size set: no thumbnail
    let no_size = ThumbnailSettings {
        width: 0,
        height: 0,
        ..thumbnails()
    };
    assert!(!should_create_thumbnail(
        &no_size,
        Size {
            width: 500,
            height: 500
        }
    ));
}

/// Covers: [FS-06-05]
#[test]
fn thumbnail_name_suffix_and_a_zero_dimension_keeps_the_aspect_ratio() {
    // Ported: $TS planners.test.ts "[FS-06-05] name suffix + jpg; a 0 dimension keeps the aspect ratio"
    assert_eq!(thumbnail_file_name("shot.png", "_th"), "shot_th.jpg");
    let image = Size {
        width: 400,
        height: 200,
    };
    assert_eq!(
        thumbnail_size(100, 0, image),
        Size {
            width: 100,
            height: 50
        }
    );
    assert_eq!(
        thumbnail_size(0, 50, image),
        Size {
            width: 100,
            height: 50
        }
    );
    assert_eq!(
        thumbnail_size(100, 50, image),
        Size {
            width: 100,
            height: 50
        }
    );
}

/// Covers: [FS-06-05]
#[test]
fn thumbnail_edge_cases() {
    // Edge cases: a name without an extension, a leading-dot name, a degenerate image and a tiny result
    assert_eq!(thumbnail_file_name("noext", "_t"), "noext_t.jpg");
    assert_eq!(thumbnail_file_name(".hidden", "_t"), ".hidden_t.jpg");
    assert_eq!(thumbnail_file_name("a.b.png", "_t"), "a.b_t.jpg");
    // The result never drops below one pixel and a zero-sized image cannot divide by zero
    assert_eq!(
        thumbnail_size(
            1,
            0,
            Size {
                width: 1000,
                height: 1
            }
        )
        .height,
        1
    );
    assert_eq!(thumbnail_size(0, 10, Size { width: 5, height: 0 }).width, 1);
}

const AREA: DropRect = DropRect {
    x: 0,
    y: 25,
    width: 1000,
    height: 775,
};

/// Covers: [F-UI-16] [FS-19-06]
#[test]
fn drop_window_sits_where_the_alignment_names_inside_the_work_area() {
    // Ported: $TS drop-window.test.ts "[F-UI-16][FS-19-06] sits in the corner or on the edge ..."
    let at = |alignment: &str| drop_window_bounds(AREA, 150, 5, alignment);
    let rect = |x, y| DropRect {
        x,
        y,
        width: 150,
        height: 150,
    };
    assert_eq!(at("TopLeft"), rect(5, 30));
    assert_eq!(at("TopRight"), rect(845, 30));
    assert_eq!(at("BottomLeft"), rect(5, 645));
    assert_eq!(at("BottomRight"), rect(845, 645));
    assert_eq!(at("TopCenter"), rect(425, 30));
    assert_eq!(at("MiddleCenter"), rect(425, 338));
    assert_eq!(at("MiddleLeft").x, 5);
    assert_eq!(at("BottomCenter").y, 645);
}

/// Covers: [F-UI-16] [FS-19-06]
#[test]
fn drop_window_size_below_one_is_raised_and_opacity_maps_0_255_to_0_1() {
    // Ported: $TS drop-window.test.ts "[F-UI-16][FS-19-06] a size below 1 is raised to 1 and opacity maps ..."
    assert_eq!(drop_window_bounds(AREA, 0, 0, "TopLeft").width, 1);
    assert_eq!(
        [
            drop_opacity_of(0.0),
            drop_opacity_of(255.0),
            drop_opacity_of(300.0),
            drop_opacity_of(-5.0)
        ],
        [0.0, 1.0, 1.0, 0.0]
    );
    assert!((drop_opacity_of(100.0) - 0.392).abs() < 0.001);
    // Edge: an unknown alignment centres the window
    let centred = drop_window_bounds(AREA, 150, 5, "Nonsense");
    assert_eq!((centred.x, centred.y), (425, 338));
}

/// Covers: [F-HK-01]
#[test]
fn has_22_after_capture_and_6_after_upload_flags_in_text_form() {
    // Ported: $TS jobs-flags.test.ts "has 22 after-capture and 6 after-upload flags"
    assert_eq!(F::all().bits().count_ones(), 22);
    assert_eq!(U::all().bits().count_ones(), 6);
    assert_eq!(encode_after_capture(F::all()).split(", ").count(), 22);
    assert_eq!(encode_after_upload(U::all()).split(", ").count(), 6);
}

/// Covers: [F-HK-01]
#[test]
fn flag_text_round_trips_in_bit_order() {
    // Ported: $TS jobs-flags.test.ts "round-trips the default flag string" and "writes bit order ..."
    // Original: Newtonsoft writes "CopyImageToClipboard, SaveImageToFile" in bit order
    let text = "CopyImageToClipboard, SaveImageToFile, UploadImageToHost";
    assert_eq!(encode_after_capture(decode_after_capture(text)), text);
    assert_eq!(
        encode_after_capture(F::UPLOAD_IMAGE_TO_HOST | F::COPY_IMAGE_TO_CLIPBOARD),
        "CopyImageToClipboard, UploadImageToHost"
    );
}

/// Covers: [F-HK-01]
#[test]
fn flag_text_empty_set_is_none_masks_decode_and_unknown_names_are_ignored() {
    // Ported: $TS jobs-flags.test.ts "encodes the empty set as None", "decodes numeric masks and ignores unknown names"
    assert_eq!(encode_after_upload(U::empty()), "None");
    assert!(decode_after_upload("None").is_empty());
    assert_eq!(
        decode_after_upload_mask(1 + 8),
        U::SHOW_AFTER_UPLOAD_WINDOW | U::COPY_URL_TO_CLIPBOARD
    );
    assert_eq!(
        decode_after_upload("CopyURLToClipboard, FutureFlag"),
        U::COPY_URL_TO_CLIPBOARD
    );
    assert_eq!(U::OPEN_URL.bits(), 16);
    // Edge cases: unknown mask bits drop, names are matched case-insensitively and blanks are ignored
    assert_eq!(decode_after_capture_mask(1 << 40), F::empty());
    assert_eq!(
        decode_after_capture(" saveimagetofile ,, "),
        F::SAVE_IMAGE_TO_FILE
    );
    assert_eq!(decode_after_capture(""), F::empty());
}
