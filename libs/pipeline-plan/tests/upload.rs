//! Ported from: `$TS packages/core/test/pipeline/pipeline.test.ts` blocks "upload decisions [FS-08]",
//! "planAfterUpload [FS-08]" and "completion [FS-06-07]", plus Rust-only edge cases.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_contracts::flags::{AfterCaptureTasks as F, AfterUploadTasks as U};
use sx_pipeline_plan::{
    AfterUploadOptions, AfterUploadStep, CompletionInput, DestinationChoices, FILE_UPLOADER, Sound, TaskJob,
    TaskStatus, Toast, UploadBlockReason, UploadDecision, UploadServiceChoice, UploaderFilterRule,
    apply_url_regex, decide_completion, force_https_url, is_upload_allowed, is_upload_job,
    is_url_expected_after_upload, needs_large_file_warning, plan_after_upload, plan_retries,
    prepare_upload_file_name, select_upload_service, should_delete_file, task_status_for,
};

/// Covers: [FS-08-01]
#[test]
fn is_upload_job_by_job_kind() {
    // Ported: $TS pipeline.test.ts "IsUploadJob by job kind"
    assert!(is_upload_job(TaskJob::Job, F::UPLOAD_IMAGE_TO_HOST));
    assert!(!is_upload_job(TaskJob::Job, F::SAVE_IMAGE_TO_FILE));
    // Every upload job kind uploads without the flag
    for job in [
        TaskJob::DataUpload,
        TaskJob::FileUpload,
        TaskJob::TextUpload,
        TaskJob::ShortenUrl,
        TaskJob::ShareUrl,
        TaskJob::DownloadUpload,
    ] {
        assert!(is_upload_job(job, F::empty()), "{job:?}");
    }
    assert!(!is_upload_job(TaskJob::Download, F::empty()));
}

/// Covers: [FS-08-01]
#[test]
fn upload_is_blocked_by_policy_before_the_setting() {
    // Ported: $TS pipeline.test.ts "blocks by policy before setting"
    assert_eq!(
        is_upload_allowed(true, true),
        UploadDecision::Blocked(UploadBlockReason::Policy)
    );
    assert_eq!(
        is_upload_allowed(false, true),
        UploadDecision::Blocked(UploadBlockReason::Setting)
    );
    assert_eq!(is_upload_allowed(false, false), UploadDecision::Allowed);
}

/// Covers: [FS-08-01]
#[test]
fn warns_about_large_files_with_binary_or_decimal_units() {
    // Ported: $TS pipeline.test.ts "warns about large files with binary or decimal units"
    assert!(needs_large_file_warning(10_000_001, 10.0, false));
    assert!(!needs_large_file_warning(10_000_001, 10.0, true));
    assert!(needs_large_file_warning(10 * 1024 * 1024 + 1, 10.0, true));
    // A zero limit disables the warning
    assert!(!needs_large_file_warning(1_000_000_000_000, 0.0, false));
    // Edge: exactly the limit is not larger; a negative limit is off
    assert!(!needs_large_file_warning(10_000_000, 10.0, false));
    assert!(!needs_large_file_warning(5, -1.0, false));
}

fn destinations() -> DestinationChoices {
    DestinationChoices {
        image_destination: "Imgur".into(),
        text_destination: "Pastebin".into(),
        image_file_destination: "Dropbox".into(),
        text_file_destination: "Gist".into(),
        file_destination: "GoogleDrive".into(),
    }
}

/// Covers: [FS-08-01]
#[test]
fn selects_the_service_filter_then_destination_then_file_destination() {
    // Ported: $TS pipeline.test.ts "selects the service: filter, then destination, then file destination"
    let filters = [UploaderFilterRule {
        extensions: vec!["mp4".into(), ".MKV".into()],
        service: "YouTube".into(),
    }];
    let d = destinations();
    let choose =
        |data_type, name: &str, d: &DestinationChoices| select_upload_service(data_type, name, &filters, d);
    use sx_pipeline_plan::DataType::{File, Image, Text};
    // The first filter listing the extension wins, with or without the dot and in any case
    assert_eq!(
        choose(File, "clip.MKV", &d),
        UploadServiceChoice::Filter("YouTube".into())
    );
    assert_eq!(
        choose(Image, "a.png", &d),
        UploadServiceChoice::Image("Imgur".into())
    );
    assert_eq!(
        choose(Text, "a.txt", &d),
        UploadServiceChoice::Text("Pastebin".into())
    );
    // "File uploader" as the image or text destination falls back to the per-type file destination
    let image_as_file = DestinationChoices {
        image_destination: FILE_UPLOADER.into(),
        ..destinations()
    };
    assert_eq!(
        choose(Image, "a.png", &image_as_file),
        UploadServiceChoice::File("Dropbox".into())
    );
    let text_as_file = DestinationChoices {
        text_destination: FILE_UPLOADER.into(),
        ..destinations()
    };
    assert_eq!(
        choose(Text, "a.txt", &text_as_file),
        UploadServiceChoice::File("Gist".into())
    );
    assert_eq!(
        choose(File, "a.zip", &d),
        UploadServiceChoice::File("GoogleDrive".into())
    );
    // No extension never matches a filter
    assert_eq!(
        choose(File, "noext", &d),
        UploadServiceChoice::File("GoogleDrive".into())
    );
}

/// Covers: [FS-08-01]
#[test]
fn an_empty_extension_in_a_filter_never_matches_a_file_without_extension() {
    // Edge case: a filter holding "" must not capture "name." or "noext"
    let filters = [UploaderFilterRule {
        extensions: vec![String::new()],
        service: "X".into(),
    }];
    let d = destinations();
    // Both names have an empty extension
    for name in ["noext", "trailing."] {
        assert_eq!(
            select_upload_service(sx_pipeline_plan::DataType::File, name, &filters, &d),
            UploadServiceChoice::File("GoogleDrive".into()),
            "{name}"
        );
    }
}

/// Covers: [FS-08-01]
#[test]
fn plans_retries_and_cleans_file_names() {
    // Ported: $TS pipeline.test.ts "plans retries and cleans file names"
    let retries = plan_retries(3);
    assert_eq!((retries.attempts, retries.pause_ms), (4, 1000));
    // A negative setting still tries once
    assert_eq!(plan_retries(-1).attempts, 1);
    // Bidi controls are removed; reserved characters stay unless the option is on
    assert_eq!(prepare_upload_file_name("a\u{202e}b c#.png", false), "ab c#.png");
    assert_eq!(prepare_upload_file_name("a b#é.png", true), "a_b__.png");
}

/// Covers: [FS-08-01]
#[test]
fn removes_every_bidi_control_character() {
    // Edge case: each controlled range of the original (200E-200F, 202A-202E, 2066-2069)
    for code in (0x200E..=0x200F).chain(0x202A..=0x202E).chain(0x2066..=0x2069) {
        let control = char::from_u32(code).unwrap();
        assert_eq!(prepare_upload_file_name(&format!("a{control}b"), false), "ab");
    }
    // The neighbours stay
    assert_eq!(prepare_upload_file_name("a\u{200d}b", false), "a\u{200d}b");
    assert_eq!(prepare_upload_file_name("a\u{2065}b", false), "a\u{2065}b");
}

fn upload_options(job: TaskJob) -> AfterUploadOptions {
    AfterUploadOptions {
        job,
        url_regex_replace: false,
        url_regex_replace_pattern: String::new(),
        url_regex_replace_replacement: String::new(),
        result_force_https: false,
        url_length: 20,
        auto_shorten_url_length: 0,
    }
}

fn after_upload_kinds(flags: U, options: &AfterUploadOptions) -> Vec<&'static str> {
    plan_after_upload(flags, options)
        .iter()
        .map(AfterUploadStep::kind)
        .collect()
}

/// Covers: [FS-08-01]
#[test]
fn after_upload_orders_regex_https_shorten_share_copy_open_qr() {
    // Ported: $TS pipeline.test.ts "orders regex, https, shorten, share, copy, open, qr"
    // Original: WorkerTask.DoAfterUploadJobs
    let options = AfterUploadOptions {
        url_regex_replace: true,
        result_force_https: true,
        ..upload_options(TaskJob::Job)
    };
    let flags =
        U::SHOW_QR_CODE | U::OPEN_URL | U::COPY_URL_TO_CLIPBOARD | U::SHARE_URL | U::USE_URL_SHORTENER;
    assert_eq!(
        after_upload_kinds(flags, &options),
        [
            "url-regex-replace",
            "force-https",
            "shorten-url",
            "share-url",
            "copy-url",
            "open-url",
            "show-qr-code"
        ]
    );
}

/// Covers: [FS-08-01]
#[test]
fn after_upload_shortens_by_flag_job_kind_or_length_never_for_share_jobs() {
    // Ported: $TS pipeline.test.ts "shortens by flag, job kind or length, never for share jobs"
    assert!(after_upload_kinds(U::empty(), &upload_options(TaskJob::Job)).is_empty());
    assert_eq!(
        after_upload_kinds(U::empty(), &upload_options(TaskJob::ShortenUrl)),
        ["shorten-url"]
    );
    let long = AfterUploadOptions {
        auto_shorten_url_length: 10,
        url_length: 11,
        ..upload_options(TaskJob::Job)
    };
    assert_eq!(after_upload_kinds(U::empty(), &long), ["shorten-url"]);
    // Exactly the limit does not shorten
    let at_limit = AfterUploadOptions {
        url_length: 10,
        ..long
    };
    assert!(after_upload_kinds(U::empty(), &at_limit).is_empty());
    // A share job ignores the shortener flag but still shares
    assert_eq!(
        after_upload_kinds(U::USE_URL_SHORTENER, &upload_options(TaskJob::ShareUrl)),
        ["share-url"]
    );
}

/// Covers: [FS-08-01]
#[test]
fn after_upload_shares_by_flag_or_job_kind_never_for_shorten_jobs() {
    // Ported: $TS pipeline.test.ts "shares by flag or job kind, never for shorten jobs"
    assert_eq!(
        after_upload_kinds(U::SHARE_URL, &upload_options(TaskJob::Job)),
        ["share-url"]
    );
    assert_eq!(
        after_upload_kinds(U::SHARE_URL, &upload_options(TaskJob::ShortenUrl)),
        ["shorten-url"]
    );
    assert!(!is_url_expected_after_upload(TaskJob::ShareUrl));
    assert!(is_url_expected_after_upload(TaskJob::Job));
}

/// Covers: [FS-08-01]
#[test]
fn applies_the_default_regex_and_force_https() {
    // Ported: $TS pipeline.test.ts "applies the default regex and force-https"
    let ok = apply_url_regex("http://a.b/c", "^https?://(.+)$", "https://$1");
    assert_eq!((ok.url.as_str(), ok.error), ("https://a.b/c", None));
    // An invalid pattern leaves the URL untouched and reports the error
    let bad = apply_url_regex("x", "(", "");
    assert_eq!(bad.url, "x");
    assert!(bad.error.is_some());
    assert_eq!(force_https_url("HTTP://a.b"), "https://a.b");
}

/// Covers: [FS-08-01]
#[test]
fn url_rewrite_edge_cases() {
    // Edge cases: only the first match is replaced (JS replace without a flag), https stays, and a mid-string
    // "http://" is not a scheme
    assert_eq!(apply_url_regex("aaa", "a", "b").url, "baa");
    assert_eq!(force_https_url("https://a.b"), "https://a.b");
    assert_eq!(force_https_url("x http://a.b"), "x http://a.b");
    // Look-around works like in .NET
    assert_eq!(apply_url_regex("ab", "a(?=b)", "X").url, "Xb");
}

fn completion_base() -> CompletionInput {
    CompletionInput {
        job: TaskJob::Job,
        stop_requested: false,
        has_errors: false,
        result_text: "https://x/y".into(),
        has_url: true,
        after_capture: F::UPLOAD_IMAGE_TO_HOST,
        use_after_capture_tasks_during_file_upload: false,
        file_path_exists: true,
        upload_requested: true,
        upload_succeeded: true,
        url_copied_early: false,
        clipboard_holds_text: true,
        history_save_tasks: true,
        history_check_url: false,
        show_toast: true,
        suppressed_by_fullscreen: false,
        show_after_upload_window: true,
        is_upload_job: true,
    }
}

/// Covers: [FS-06-07]
#[test]
fn completion_derives_the_status() {
    // Ported: $TS pipeline.test.ts "derives the status"
    assert_eq!(task_status_for(true, true), TaskStatus::Stopped);
    assert_eq!(task_status_for(false, true), TaskStatus::Failed);
    assert_eq!(task_status_for(false, false), TaskStatus::Completed);
}

/// Covers: [F-UP-31] [FS-06-07]
#[test]
fn completed_gives_history_recent_sound_toast_and_after_upload_window() {
    // Ported: $TS pipeline.test.ts "[F-UP-31] completed: history, recent, sound, toast and after-upload window"
    let d = decide_completion(&completion_base());
    assert_eq!(d.status, TaskStatus::Completed);
    assert!(d.save_history && d.add_recent && d.show_after_upload_window && d.keep_image);
    assert_eq!(d.sound, Some(Sound::TaskCompleted));
    assert_eq!(d.toast, Some(Toast::Completed));
}

/// Covers: [FS-06-07]
#[test]
fn failed_gives_error_sound_and_toast_without_the_completed_window() {
    // Ported: $TS pipeline.test.ts "failed: error sound and toast, no completed window"
    let d = decide_completion(&CompletionInput {
        has_errors: true,
        ..completion_base()
    });
    assert_eq!(d.status, TaskStatus::Failed);
    assert_eq!(d.sound, Some(Sound::Error));
    assert_eq!(d.toast, Some(Toast::Failed));
    assert!(!d.show_after_upload_window);
}

/// Covers: [FS-06-07]
#[test]
fn stopped_announces_nothing() {
    // Ported: $TS pipeline.test.ts "stopped: nothing is announced"
    let d = decide_completion(&CompletionInput {
        stop_requested: true,
        ..completion_base()
    });
    assert_eq!((d.status, d.sound, d.toast), (TaskStatus::Stopped, None, None));
}

/// Covers: [FS-07-07]
#[test]
fn toasts_off_or_fullscreen_suppress_the_toast_and_the_after_upload_window() {
    // Ported: $TS pipeline.test.ts "[FS-07-07] suppresses toast and, by parity, the after-upload window ..."
    let off = decide_completion(&CompletionInput {
        show_toast: false,
        ..completion_base()
    });
    assert_eq!(off.toast, None);
    assert!(!off.show_after_upload_window);
    // The sound still plays
    assert_eq!(off.sound, Some(Sound::TaskCompleted));
    let fullscreen = decide_completion(&CompletionInput {
        suppressed_by_fullscreen: true,
        ..completion_base()
    });
    assert_eq!(fullscreen.toast, None);
    assert!(!fullscreen.show_after_upload_window);
}

/// Covers: [FS-06-07]
#[test]
fn history_check_url_and_empty_results() {
    // Ported: $TS pipeline.test.ts "applies HistoryCheckURL and empty results"
    let no_url = decide_completion(&CompletionInput {
        has_url: false,
        result_text: "/a.png".into(),
        history_check_url: true,
        ..completion_base()
    });
    assert!(!no_url.save_history);
    let history_off = decide_completion(&CompletionInput {
        history_save_tasks: false,
        ..completion_base()
    });
    assert!(!history_off.save_history);
    // An empty result saves nothing and says nothing
    let empty = decide_completion(&CompletionInput {
        result_text: String::new(),
        ..completion_base()
    });
    assert!(!empty.save_history && !empty.add_recent);
    assert_eq!(empty.sound, None);
}

/// Covers: [FS-06-07]
#[test]
fn share_jobs_show_no_completion_toast() {
    // Ported: $TS pipeline.test.ts "share jobs show no completion toast"
    let d = decide_completion(&CompletionInput {
        job: TaskJob::ShareUrl,
        ..completion_base()
    });
    assert_eq!((d.toast, d.sound), (None, None));
}

/// Covers: [F-UP-27]
#[test]
fn clears_an_early_copied_url_on_failure() {
    // Ported: $TS pipeline.test.ts "[F-UP-27] clears an early-copied URL on failure"
    let early_failed = CompletionInput {
        url_copied_early: true,
        has_errors: true,
        ..completion_base()
    };
    assert!(decide_completion(&early_failed).clear_early_url_from_clipboard);
    // A success keeps the URL on the clipboard
    let early_ok = CompletionInput {
        url_copied_early: true,
        ..completion_base()
    };
    assert!(!decide_completion(&early_ok).clear_early_url_from_clipboard);
    // Something else is on the clipboard now: leave it alone
    let other_text = CompletionInput {
        clipboard_holds_text: false,
        ..early_failed
    };
    assert!(!decide_completion(&other_text).clear_early_url_from_clipboard);
}

/// Covers: [F-PIPE-32] [FS-06-07]
#[test]
fn deletes_after_a_successful_upload_or_when_no_upload_was_requested() {
    // Ported: $TS pipeline.test.ts "deletes after a successful upload, or when no upload was requested"
    // Deviation X1: DeleteFile only after every requested upload succeeded
    let input = |requested, succeeded| CompletionInput {
        after_capture: F::DELETE_FILE,
        upload_requested: requested,
        upload_succeeded: succeeded,
        ..completion_base()
    };
    assert!(should_delete_file(&input(true, true)));
    assert!(should_delete_file(&input(false, false)));
    // X1: a failed upload keeps the file
    assert!(!should_delete_file(&input(true, false)));
}

/// Covers: [FS-06-07]
#[test]
fn delete_applies_to_file_upload_only_with_the_during_file_upload_setting() {
    // Ported: $TS pipeline.test.ts "applies to FileUpload only with UseAfterCaptureTasksDuringFileUpload"
    let input = |during| CompletionInput {
        job: TaskJob::FileUpload,
        after_capture: F::DELETE_FILE,
        use_after_capture_tasks_during_file_upload: during,
        ..completion_base()
    };
    assert!(should_delete_file(&input(true)));
    assert!(!should_delete_file(&input(false)));
}

/// Covers: [FS-06-07]
#[test]
fn never_deletes_without_the_flag_a_file_or_for_other_jobs() {
    // Ported: $TS pipeline.test.ts "never deletes without the flag, a file, or for other jobs"
    let base = CompletionInput {
        after_capture: F::empty(),
        upload_requested: false,
        upload_succeeded: false,
        ..completion_base()
    };
    assert!(!should_delete_file(&base));
    let no_file = CompletionInput {
        after_capture: F::DELETE_FILE,
        file_path_exists: false,
        ..completion_base()
    };
    assert!(!should_delete_file(&no_file));
    let text_job = CompletionInput {
        after_capture: F::DELETE_FILE,
        job: TaskJob::TextUpload,
        ..completion_base()
    };
    assert!(!should_delete_file(&text_job));
}

/// Covers: [F-PIPE-32]
#[test]
fn delete_file_applies_only_after_a_successful_upload() {
    // Ported: $TS planners.test.ts "[F-PIPE-32] DeleteFile applies only after a successful upload"
    let failed = CompletionInput {
        after_capture: F::DELETE_FILE,
        upload_succeeded: false,
        ..completion_base()
    };
    assert!(!should_delete_file(&failed));
    // The completion decision carries the same answer
    assert!(!decide_completion(&failed).delete_file);
    let succeeded = CompletionInput {
        upload_succeeded: true,
        ..failed
    };
    assert!(decide_completion(&succeeded).delete_file);
}
