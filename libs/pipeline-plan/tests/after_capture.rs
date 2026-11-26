//! Ported from: `$TS packages/core/test/pipeline/dispositions.test.ts` (23 cases) and the `planAfterCapture`,
//! `prepareAfterCaptureFlags`, `planFileJobs` and `planTaskThread` blocks of `pipeline.test.ts`, plus Rust-only
//! edge cases and an exhaustive check of every flag combination.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_contracts::flags::AfterCaptureTasks as F;
use sx_pipeline_plan::{
    AFTER_CAPTURE_DISPOSITION, AfterCaptureOptions, AfterCaptureStep, CaptureContext, DataType, FlagStage,
    TaskJob, TaskThreadInput, TaskThreadStep, needs_encoded_image, plan_after_capture, plan_file_jobs,
    plan_task_thread, prepare_after_capture_flags,
};

/// The `kind` names of a plan, as the `$TS` tests compare them.
fn kinds(steps: &[AfterCaptureStep]) -> Vec<&'static str> {
    steps.iter().map(AfterCaptureStep::kind).collect()
}

fn plan(flags: F) -> Vec<&'static str> {
    kinds(&plan_after_capture(flags, AfterCaptureOptions::default()))
}

fn file_kinds(flags: F, data_type: DataType, has_active_actions: bool) -> Vec<&'static str> {
    plan_file_jobs(flags, data_type, has_active_actions)
        .iter()
        .map(|step| step.kind())
        .collect()
}

/// Covers: [F-PIPE-04]
#[test]
fn every_flag_has_a_disposition_and_none_is_unknown() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-04] every flag has a disposition and none is unknown"
    let mut seen = F::empty();
    // Each table row names one single flag, once
    for (flag, _) in AFTER_CAPTURE_DISPOSITION {
        assert_eq!(flag.bits().count_ones(), 1, "{flag:?}");
        assert!(!seen.intersects(flag), "{flag:?} twice");
        seen |= flag;
    }
    // The table covers all 22 flags
    assert_eq!(seen, F::all());
    assert_eq!(AFTER_CAPTURE_DISPOSITION.len(), 22);
}

/// Covers: [F-PIPE-04]
#[test]
fn show_quick_task_menu_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-04] ShowQuickTaskMenu is planned"
    assert!(plan(F::SHOW_QUICK_TASK_MENU).is_empty());
}

/// Covers: [F-PIPE-05]
#[test]
fn show_after_capture_window_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-05] ShowAfterCaptureWindow is planned"
    assert!(plan(F::SHOW_AFTER_CAPTURE_WINDOW).is_empty());
}

/// Covers: [F-PIPE-06]
#[test]
fn beautify_image_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-06] BeautifyImage is planned"
    assert_eq!(plan(F::BEAUTIFY_IMAGE), ["beautify"]);
}

/// Covers: [F-PIPE-07]
#[test]
fn add_image_effects_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-07] AddImageEffects is planned"
    assert_eq!(plan(F::ADD_IMAGE_EFFECTS), ["image-effects"]);
    // Limited to region captures and this is a window capture: the flag is dropped before planning
    let ctx = CaptureContext {
        allow_annotation: true,
        is_region_capture: false,
        image_effect_only_region_capture: true,
    };
    assert!(plan(prepare_after_capture_flags(F::ADD_IMAGE_EFFECTS, ctx)).is_empty());
}

/// Covers: [F-PIPE-08]
#[test]
fn annotate_image_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-08] AnnotateImage is planned"
    assert_eq!(plan(F::ANNOTATE_IMAGE), ["annotate"]);
    // The overlay already annotated this capture: no editor step
    let options = AfterCaptureOptions {
        already_annotated: true,
        has_active_actions: false,
    };
    assert!(plan_after_capture(F::ANNOTATE_IMAGE, options).is_empty());
}

/// Covers: [F-PIPE-09]
#[test]
fn copy_image_to_clipboard_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-09] CopyImageToClipboard is planned"
    assert_eq!(plan(F::COPY_IMAGE_TO_CLIPBOARD), ["copy-image"]);
}

/// Covers: [F-PIPE-10]
#[test]
fn pin_to_screen_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-10] PinToScreen is planned"
    assert_eq!(plan(F::PIN_TO_SCREEN), ["pin"]);
}

/// Covers: [F-PIPE-11]
#[test]
fn send_image_to_printer_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-11] SendImageToPrinter is planned"
    assert_eq!(plan(F::SEND_IMAGE_TO_PRINTER), ["print"]);
}

/// Covers: [F-PIPE-12]
#[test]
fn save_image_to_file_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-12] SaveImageToFile is planned"
    assert_eq!(plan(F::SAVE_IMAGE_TO_FILE), ["encode", "save-file"]);
}

/// Covers: [F-PIPE-13]
#[test]
fn save_image_to_file_with_dialog_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-13] SaveImageToFileWithDialog is planned"
    assert_eq!(
        plan(F::SAVE_IMAGE_TO_FILE_WITH_DIALOG),
        ["encode", "save-with-dialog"]
    );
}

/// Covers: [F-PIPE-14]
#[test]
fn save_thumbnail_image_to_file_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-14] SaveThumbnailImageToFile is planned"
    // Alone it needs no encoded image, so nothing is planned
    assert!(plan(F::SAVE_THUMBNAIL_IMAGE_TO_FILE).is_empty());
    // Together with a save it comes last
    assert_eq!(
        plan(F::SAVE_THUMBNAIL_IMAGE_TO_FILE | F::SAVE_IMAGE_TO_FILE),
        ["encode", "save-file", "save-thumbnail"]
    );
}

/// Covers: [F-PIPE-15]
#[test]
fn perform_actions_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-15] PerformActions is planned"
    assert_eq!(
        file_kinds(F::PERFORM_ACTIONS, DataType::File, true),
        ["run-actions"]
    );
    // Without an active program nothing runs
    assert!(file_kinds(F::PERFORM_ACTIONS, DataType::File, false).is_empty());
}

/// Covers: [F-PIPE-16]
#[test]
fn copy_file_to_clipboard_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-16] CopyFileToClipboard is planned"
    assert_eq!(
        file_kinds(F::COPY_FILE_TO_CLIPBOARD, DataType::File, false),
        ["copy-file"]
    );
}

/// Covers: [F-PIPE-17]
#[test]
fn copy_file_path_to_clipboard_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-17] CopyFilePathToClipboard is planned"
    assert_eq!(
        file_kinds(F::COPY_FILE_PATH_TO_CLIPBOARD, DataType::File, false),
        ["copy-file-path"]
    );
}

/// Covers: [F-PIPE-18]
#[test]
fn copy_folder_path_to_clipboard_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-18] CopyFolderPathToClipboard is planned"
    assert_eq!(
        file_kinds(F::COPY_FOLDER_PATH_TO_CLIPBOARD, DataType::File, false),
        ["copy-folder-path"]
    );
}

/// Covers: [F-PIPE-19]
#[test]
fn show_in_explorer_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-19] ShowInExplorer is planned"
    assert_eq!(
        file_kinds(F::SHOW_IN_EXPLORER, DataType::File, false),
        ["show-in-explorer"]
    );
}

/// Covers: [F-PIPE-20]
#[test]
fn analyze_image_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-20] AnalyzeImage is planned"
    // Analysis needs a file on disk, so the capture is saved
    assert_eq!(plan(F::ANALYZE_IMAGE), ["encode", "save-file"]);
    assert_eq!(
        file_kinds(F::ANALYZE_IMAGE, DataType::Image, false),
        ["analyze-image"]
    );
    // Text data is never analysed
    assert!(file_kinds(F::ANALYZE_IMAGE, DataType::Text, false).is_empty());
}

/// Covers: [F-PIPE-21]
#[test]
fn scan_qr_code_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-21] ScanQRCode is planned"
    assert_eq!(
        file_kinds(F::SCAN_QR_CODE, DataType::Image, false),
        ["scan-qr-code"]
    );
    // Only images carry a QR code
    assert!(file_kinds(F::SCAN_QR_CODE, DataType::File, false).is_empty());
}

/// Covers: [F-PIPE-22]
#[test]
fn do_ocr_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-22] DoOCR is planned"
    assert_eq!(plan(F::DO_OCR), ["encode", "persist-recovery"]);
}

/// Covers: [F-PIPE-23]
#[test]
fn show_before_upload_window_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-23] ShowBeforeUploadWindow is planned"
    assert!(plan(F::SHOW_BEFORE_UPLOAD_WINDOW).is_empty());
    // It is acted on at upload time
    let stage = AFTER_CAPTURE_DISPOSITION
        .iter()
        .find(|(flag, _)| *flag == F::SHOW_BEFORE_UPLOAD_WINDOW)
        .map(|(_, stage)| *stage);
    assert_eq!(stage, Some(FlagStage::Upload));
}

/// Covers: [F-PIPE-24]
#[test]
fn upload_image_to_host_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-24] UploadImageToHost is planned"
    assert_eq!(plan(F::UPLOAD_IMAGE_TO_HOST), ["encode", "persist-recovery"]);
}

/// Covers: [F-PIPE-25]
#[test]
fn delete_file_is_planned() {
    // Ported: $TS dispositions.test.ts "[F-PIPE-25] DeleteFile is planned"
    assert!(plan(F::DELETE_FILE).is_empty());
    let stage = AFTER_CAPTURE_DISPOSITION
        .iter()
        .find(|(flag, _)| *flag == F::DELETE_FILE)
        .map(|(_, stage)| *stage);
    assert_eq!(stage, Some(FlagStage::Cleanup));
}

/// Covers: [FS-06-01]
#[test]
fn keeps_the_original_order_for_every_pre_save_step() {
    // Ported: $TS pipeline.test.ts "keeps the original order for every pre-save step"
    // Original: WorkerTask.DoAfterCaptureJobs order (flow 06 §4)
    let all = F::PIN_TO_SCREEN
        | F::SEND_IMAGE_TO_PRINTER
        | F::COPY_IMAGE_TO_CLIPBOARD
        | F::ANNOTATE_IMAGE
        | F::ADD_IMAGE_EFFECTS
        | F::BEAUTIFY_IMAGE;
    assert_eq!(
        plan(all),
        [
            "beautify",
            "image-effects",
            "annotate",
            "copy-image",
            "pin",
            "print"
        ]
    );
}

/// Covers: [FS-06-01]
#[test]
fn encodes_then_saves_in_order_thumbnail_last() {
    // Ported: $TS pipeline.test.ts "encodes then saves in order, thumbnail last"
    let flags = F::SAVE_THUMBNAIL_IMAGE_TO_FILE | F::SAVE_IMAGE_TO_FILE_WITH_DIALOG | F::SAVE_IMAGE_TO_FILE;
    assert_eq!(
        plan(flags),
        ["encode", "save-file", "save-with-dialog", "save-thumbnail"]
    );
}

/// Covers: [FS-06-01]
#[test]
fn does_not_encode_when_nothing_needs_the_encoded_image() {
    // Ported: $TS pipeline.test.ts "does not encode when nothing needs the encoded image"
    assert_eq!(
        plan(F::COPY_IMAGE_TO_CLIPBOARD | F::SAVE_THUMBNAIL_IMAGE_TO_FILE),
        ["copy-image"]
    );
    assert!(!needs_encoded_image(F::PIN_TO_SCREEN));
}

/// Covers: [FS-06-01]
#[test]
fn each_encoding_flag_triggers_encoding() {
    // Ported: $TS pipeline.test.ts it.each "%s triggers encoding" (one Rust test for the table)
    for flag in [
        F::SAVE_IMAGE_TO_FILE,
        F::SAVE_IMAGE_TO_FILE_WITH_DIALOG,
        F::DO_OCR,
        F::UPLOAD_IMAGE_TO_HOST,
        F::ANALYZE_IMAGE,
    ] {
        // The flag needs bytes and the first step encodes them
        assert!(needs_encoded_image(flag), "{flag:?}");
        assert_eq!(plan(flag).first(), Some(&"encode"), "{flag:?}");
    }
}

/// Covers: [FS-06-01]
#[test]
fn analyze_image_saves_a_file_like_save_image_to_file() {
    // Ported: $TS pipeline.test.ts "AnalyzeImage saves a file like SaveImageToFile"
    assert_eq!(plan(F::ANALYZE_IMAGE), ["encode", "save-file"]);
}

/// Covers: [FS-06-01]
#[test]
fn skips_annotation_already_done_in_the_overlay() {
    // Ported: $TS pipeline.test.ts "skips annotation already done in the overlay"
    let options = AfterCaptureOptions {
        already_annotated: true,
        has_active_actions: false,
    };
    assert!(plan_after_capture(F::ANNOTATE_IMAGE, options).is_empty());
}

/// Covers: [FS-06-01] [F-PIPE-32]
#[test]
fn persist_recovery_follows_the_persist_before_risk_rule() {
    // Ported: $TS pipeline.test.ts it.each "persist-recovery for %j → %s" (one Rust test for the table)
    // Deviation X2: an upload or OCR must never be the only holder of the capture
    let cases = [
        (F::UPLOAD_IMAGE_TO_HOST, true),
        (F::DO_OCR, true),
        (F::UPLOAD_IMAGE_TO_HOST | F::SAVE_IMAGE_TO_FILE, false),
        (F::UPLOAD_IMAGE_TO_HOST | F::SAVE_IMAGE_TO_FILE_WITH_DIALOG, true),
        (F::COPY_IMAGE_TO_CLIPBOARD, false),
    ];
    // Each flag set either gets the recovery step or not
    for (flags, expected) in cases {
        assert_eq!(plan(flags).contains(&"persist-recovery"), expected, "{flags:?}");
    }
}

/// Covers: [FS-06-01]
#[test]
fn persists_only_when_an_action_will_really_run() {
    // Ported: $TS pipeline.test.ts "persists only when an action will really run"
    let flags = F::PERFORM_ACTIONS | F::SAVE_IMAGE_TO_FILE_WITH_DIALOG;
    let with_actions = AfterCaptureOptions {
        already_annotated: false,
        has_active_actions: true,
    };
    let without_actions = AfterCaptureOptions::default();
    assert!(kinds(&plan_after_capture(flags, with_actions)).contains(&"persist-recovery"));
    assert!(!kinds(&plan_after_capture(flags, without_actions)).contains(&"persist-recovery"));
}

/// Covers: [FS-06-01]
#[test]
fn every_flag_of_after_capture_tasks_is_accounted_for() {
    // Ported: $TS pipeline.test.ts "every flag of AfterCaptureTasks is accounted for"
    // Flags that never create an after-capture step: they act before the task, as file jobs or at upload time
    let handled_elsewhere = F::SHOW_QUICK_TASK_MENU
        | F::SHOW_AFTER_CAPTURE_WINDOW
        | F::PERFORM_ACTIONS
        | F::COPY_FILE_TO_CLIPBOARD
        | F::COPY_FILE_PATH_TO_CLIPBOARD
        | F::COPY_FOLDER_PATH_TO_CLIPBOARD
        | F::SHOW_IN_EXPLORER
        | F::SCAN_QR_CODE
        | F::DO_OCR
        | F::SHOW_BEFORE_UPLOAD_WINDOW
        | F::UPLOAD_IMAGE_TO_HOST
        | F::DELETE_FILE
        | F::SAVE_THUMBNAIL_IMAGE_TO_FILE;
    let options = AfterCaptureOptions {
        already_annotated: false,
        has_active_actions: true,
    };
    // Every other flag must create at least one step
    for flag in F::all().iter().filter(|flag| !handled_elsewhere.contains(*flag)) {
        assert!(!plan_after_capture(flag, options).is_empty(), "{flag:?}");
    }
}

/// Covers: [FS-06-01]
#[test]
fn prepare_drops_annotation_when_the_capture_kind_forbids_it() {
    // Ported: $TS pipeline.test.ts "drops annotation when the capture kind forbids it"
    // Original: CaptureBase.AfterCapture
    let ctx = CaptureContext {
        allow_annotation: false,
        is_region_capture: true,
        image_effect_only_region_capture: false,
    };
    assert_eq!(
        prepare_after_capture_flags(F::ANNOTATE_IMAGE | F::COPY_IMAGE_TO_CLIPBOARD, ctx),
        F::COPY_IMAGE_TO_CLIPBOARD
    );
}

/// Covers: [FS-06-01]
#[test]
fn prepare_drops_effects_for_non_region_captures_when_limited_to_regions() {
    // Ported: $TS pipeline.test.ts "drops effects for non-region captures when limited to regions"
    let base = CaptureContext {
        allow_annotation: true,
        is_region_capture: true,
        image_effect_only_region_capture: false,
    };
    let flags = F::ADD_IMAGE_EFFECTS;
    // Limited to regions and not a region capture: dropped
    let limited = CaptureContext {
        image_effect_only_region_capture: true,
        is_region_capture: false,
        ..base
    };
    assert!(prepare_after_capture_flags(flags, limited).is_empty());
    // Limited to regions and a region capture: kept
    let region = CaptureContext {
        image_effect_only_region_capture: true,
        ..base
    };
    assert_eq!(prepare_after_capture_flags(flags, region), flags);
    // Not limited: kept for any capture kind
    let unlimited = CaptureContext {
        is_region_capture: false,
        ..base
    };
    assert_eq!(prepare_after_capture_flags(flags, unlimited), flags);
}

/// Covers: [FS-06-08]
#[test]
fn file_jobs_run_actions_first_and_exactly_one_clipboard_action() {
    // Ported: $TS pipeline.test.ts "runs actions first and exactly one clipboard action"
    assert_eq!(
        file_kinds(
            F::PERFORM_ACTIONS | F::COPY_FILE_PATH_TO_CLIPBOARD | F::COPY_FILE_TO_CLIPBOARD,
            DataType::Image,
            true
        ),
        ["run-actions", "copy-file"]
    );
    assert_eq!(
        file_kinds(
            F::COPY_FOLDER_PATH_TO_CLIPBOARD | F::COPY_FILE_PATH_TO_CLIPBOARD,
            DataType::Image,
            true
        ),
        ["copy-file-path"]
    );
    assert_eq!(
        file_kinds(F::COPY_FOLDER_PATH_TO_CLIPBOARD, DataType::Image, true),
        ["copy-folder-path"]
    );
}

/// Covers: [FS-06-08]
#[test]
fn file_jobs_skip_actions_without_an_active_program() {
    // Ported: $TS pipeline.test.ts "skips actions without an active program"
    assert!(file_kinds(F::PERFORM_ACTIONS, DataType::Image, false).is_empty());
}

/// Covers: [FS-06-08]
#[test]
fn file_jobs_analyze_and_qr_are_image_only() {
    // Ported: $TS pipeline.test.ts "analyze and QR are image-only"
    let flags = F::ANALYZE_IMAGE | F::SCAN_QR_CODE | F::SHOW_IN_EXPLORER;
    assert_eq!(
        file_kinds(flags, DataType::Image, true),
        ["show-in-explorer", "analyze-image", "scan-qr-code"]
    );
    assert_eq!(file_kinds(flags, DataType::Text, true), ["show-in-explorer"]);
}

fn thread_input(job: TaskJob) -> TaskThreadInput {
    TaskThreadInput {
        job,
        data_type: DataType::Image,
        after_capture: F::empty(),
        auto_clear_clipboard: false,
        use_after_capture_tasks_during_file_upload: false,
        text_task_save_as_file: false,
        after_capture_options: AfterCaptureOptions::default(),
        has_active_actions: false,
    }
}

fn thread_kinds(input: &TaskThreadInput) -> Vec<&'static str> {
    plan_task_thread(input).iter().map(TaskThreadStep::kind).collect()
}

/// Covers: [FS-06-01]
#[test]
fn image_jobs_run_after_capture_file_jobs_ocr_and_rewind() {
    // Ported: $TS pipeline.test.ts "planTaskThread image jobs: after-capture, file jobs, ocr, rewind"
    let input = TaskThreadInput {
        after_capture: F::SAVE_IMAGE_TO_FILE | F::DO_OCR | F::SHOW_IN_EXPLORER,
        ..thread_input(TaskJob::Job)
    };
    assert_eq!(
        thread_kinds(&input),
        ["after-capture", "file-jobs", "ocr", "rewind-stream"]
    );
}

/// Covers: [F-UP-30]
#[test]
fn upload_jobs_clear_the_clipboard_first_when_asked() {
    // Ported: $TS pipeline.test.ts "[F-UP-30] upload jobs clear the clipboard first when asked"
    let uploading = TaskThreadInput {
        after_capture: F::UPLOAD_IMAGE_TO_HOST,
        auto_clear_clipboard: true,
        ..thread_input(TaskJob::Job)
    };
    assert_eq!(thread_kinds(&uploading).first(), Some(&"clear-clipboard"));
    // Without an upload the clipboard stays untouched
    let not_uploading = TaskThreadInput {
        auto_clear_clipboard: true,
        ..thread_input(TaskJob::Job)
    };
    assert_eq!(thread_kinds(&not_uploading).first(), Some(&"after-capture"));
}

/// Covers: [FS-06-01]
#[test]
fn pure_download_ends_at_the_download() {
    // Ported: $TS pipeline.test.ts "pure download ends at the download"
    assert_eq!(thread_kinds(&thread_input(TaskJob::Download)), ["download"]);
    assert_eq!(
        thread_kinds(&thread_input(TaskJob::DownloadUpload)),
        ["download", "rewind-stream"]
    );
}

/// Covers: [FS-06-01]
#[test]
fn text_and_file_uploads_plan_their_own_steps() {
    // Ported: $TS pipeline.test.ts "text and file uploads"
    let text = TaskThreadInput {
        text_task_save_as_file: true,
        ..thread_input(TaskJob::TextUpload)
    };
    assert_eq!(
        plan_task_thread(&text).first(),
        Some(&TaskThreadStep::TextJobs { save_as_file: true })
    );
    assert_eq!(
        thread_kinds(&thread_input(TaskJob::FileUpload)),
        ["rewind-stream"]
    );
    // A file upload runs the after-capture file jobs only when the setting says so
    let with_file_jobs = TaskThreadInput {
        use_after_capture_tasks_during_file_upload: true,
        ..thread_input(TaskJob::FileUpload)
    };
    assert_eq!(thread_kinds(&with_file_jobs), ["file-jobs", "rewind-stream"]);
}

/// Covers: [FS-06-01]
#[test]
fn data_upload_shorten_and_share_jobs_only_rewind() {
    // Edge case: the job kinds without their own steps still rewind the stream for the uploader
    for job in [TaskJob::DataUpload, TaskJob::ShortenUrl, TaskJob::ShareUrl] {
        assert_eq!(thread_kinds(&thread_input(job)), ["rewind-stream"], "{job:?}");
    }
}

/// Covers: [F-PIPE-32] [FS-06-01]
#[test]
fn exhaustive_every_flag_combination_keeps_the_pipeline_invariants() {
    // Edge case: all 2^22 sets would be slow in debug, so walk every set of the 12 flags the planner reads
    let relevant = [
        F::BEAUTIFY_IMAGE,
        F::ADD_IMAGE_EFFECTS,
        F::ANNOTATE_IMAGE,
        F::COPY_IMAGE_TO_CLIPBOARD,
        F::PIN_TO_SCREEN,
        F::SEND_IMAGE_TO_PRINTER,
        F::SAVE_IMAGE_TO_FILE,
        F::SAVE_IMAGE_TO_FILE_WITH_DIALOG,
        F::SAVE_THUMBNAIL_IMAGE_TO_FILE,
        F::ANALYZE_IMAGE,
        F::DO_OCR,
        F::UPLOAD_IMAGE_TO_HOST,
        F::PERFORM_ACTIONS,
    ];
    // Each bit of the counter selects one relevant flag
    for mask in 0u32..(1 << relevant.len()) {
        let mut flags = F::empty();
        // Collect the flags this mask selects
        for (index, flag) in relevant.iter().enumerate() {
            // The bit picks this flag
            if mask & (1 << index) != 0 {
                flags |= *flag;
            }
        }
        // Both answers to "is a program active"
        for has_active_actions in [false, true] {
            let options = AfterCaptureOptions {
                already_annotated: false,
                has_active_actions,
            };
            let steps = kinds(&plan_after_capture(flags, options));
            let encodes = steps.contains(&"encode");
            // Encode appears exactly when some later step needs bytes, and only once
            assert_eq!(encodes, needs_encoded_image(flags), "{flags:?}");
            assert!(steps.iter().filter(|k| **k == "encode").count() <= 1);
            let risky = flags.contains(F::UPLOAD_IMAGE_TO_HOST)
                || flags.contains(F::DO_OCR)
                || (flags.contains(F::PERFORM_ACTIONS) && has_active_actions);
            let saved = flags.intersects(F::SAVE_IMAGE_TO_FILE | F::ANALYZE_IMAGE);
            // X2: a risky follow-up without a guaranteed file path gets the recovery step; actions alone never
            // encode, and file jobs run only when a path exists
            assert_eq!(
                steps.contains(&"persist-recovery"),
                risky && !saved && needs_encoded_image(flags),
                "{flags:?} actions={has_active_actions}"
            );
            // The recovery step is the last one, after every save
            if steps.contains(&"persist-recovery") {
                assert_eq!(steps.last(), Some(&"persist-recovery"));
            }
        }
    }
}
