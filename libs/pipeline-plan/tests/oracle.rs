//! Oracle replay: the Rust planners against the plans the `$TS` code produced (`fixtures/oracle/pipeline`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::Value;
use sx_contracts::flags::{AfterCaptureTasks as F, AfterUploadTasks as U};
use sx_pipeline_plan::{
    AfterCaptureOptions, AfterUploadOptions, CaptureContext, TaskJob, apply_url_regex, force_https_url,
    is_url_expected_after_upload, plan_after_capture, plan_after_upload, prepare_after_capture_flags,
};

const CAPTURE_PLANS: &str = include_str!("../../../fixtures/oracle/pipeline/after-capture-plans.json");
const PREPARE: &str = include_str!("../../../fixtures/oracle/pipeline/prepare-flags.json");
const UPLOAD_PLANS: &str = include_str!("../../../fixtures/oracle/pipeline/after-upload-plans.json");
const URL_HELPERS: &str = include_str!("../../../fixtures/oracle/pipeline/url-helpers.json");

/// The `$TS` job name as the Rust job.
fn job(name: &str) -> TaskJob {
    // One arm per `$TS` name (ShortenURL / ShareURL are spelled with capital URL there)
    match name {
        "Job" => TaskJob::Job,
        "DataUpload" => TaskJob::DataUpload,
        "FileUpload" => TaskJob::FileUpload,
        "TextUpload" => TaskJob::TextUpload,
        "ShortenURL" => TaskJob::ShortenUrl,
        "ShareURL" => TaskJob::ShareUrl,
        "Download" => TaskJob::Download,
        "DownloadUpload" => TaskJob::DownloadUpload,
        other => panic!("unknown job {other}"),
    }
}

/// An integer cell.
fn int(v: &Value) -> u32 {
    u32::try_from(v.as_u64().unwrap()).unwrap()
}

/// Covers: [F-PIPE-01]
#[test]
fn after_capture_plans_match_the_ts_plans_for_every_recorded_flag_set() {
    let doc: Value = serde_json::from_str(CAPTURE_PLANS).unwrap();
    let mut checked = 0;
    // The full subset table first, then the single-flag rows.
    for row in doc["rows"]
        .as_array()
        .unwrap()
        .iter()
        .chain(doc["singles"].as_array().unwrap())
    {
        let flags = F::from_bits_truncate(int(&row[0]));
        let options = AfterCaptureOptions {
            already_annotated: int(&row[1]) == 1,
            has_active_actions: int(&row[2]) == 1,
        };
        let steps: Vec<&str> = plan_after_capture(flags, options)
            .iter()
            .map(|s| s.kind())
            .collect();
        assert_eq!(
            steps.join(","),
            row[3].as_str().unwrap(),
            "flags {}",
            int(&row[0])
        );
        checked += 1;
    }
    // 2^13 x 4 subsets plus 23 single rows (22 flags, then all on).
    assert_eq!(checked, 8192 * 4 + 23);
}

/// Covers: [F-PIPE-01]
#[test]
fn prepared_flags_match_the_ts_results() {
    let doc: Value = serde_json::from_str(PREPARE).unwrap();
    let rows = doc["rows"].as_array().unwrap();
    // Each row is a flag set and a context bit set.
    for row in rows {
        let c = int(&row[1]);
        let ctx = CaptureContext {
            allow_annotation: c & 1 != 0,
            is_region_capture: c & 2 != 0,
            image_effect_only_region_capture: c & 4 != 0,
        };
        let out = prepare_after_capture_flags(F::from_bits_truncate(int(&row[0])), ctx);
        assert_eq!(out.bits(), int(&row[2]), "row {row}");
    }
    assert_eq!(rows.len(), 40);
}

/// Covers: [F-PIPE-02]
#[test]
fn after_upload_plans_match_the_ts_plans_for_every_recorded_case() {
    let doc: Value = serde_json::from_str(UPLOAD_PLANS).unwrap();
    let rows = doc["rows"].as_array().unwrap();
    // Flags x job x regex x https x length rule.
    for row in rows {
        let options = AfterUploadOptions {
            job: job(row[1].as_str().unwrap()),
            url_regex_replace: int(&row[2]) == 1,
            url_regex_replace_pattern: "a(b)".to_owned(),
            url_regex_replace_replacement: "$1".to_owned(),
            result_force_https: int(&row[3]) == 1,
            url_length: int(&row[4]) as usize,
            auto_shorten_url_length: int(&row[5]) as usize,
        };
        let steps: Vec<&str> = plan_after_upload(U::from_bits_truncate(int(&row[0])), &options)
            .iter()
            .map(|s| s.kind())
            .collect();
        assert_eq!(steps.join(","), row[6].as_str().unwrap(), "row {row}");
    }
    assert_eq!(rows.len(), 64 * 8 * 2 * 2 * 4);
}

/// Covers: [F-PIPE-02]
#[test]
fn url_helpers_match_the_ts_results() {
    let doc: Value = serde_json::from_str(URL_HELPERS).unwrap();
    // Scheme rewrite.
    for row in doc["forceHttps"].as_array().unwrap() {
        assert_eq!(
            force_https_url(row[0].as_str().unwrap()),
            row[1].as_str().unwrap()
        );
    }
    // User regex: the rewritten URL and whether the pattern failed.
    for row in doc["applyRegex"].as_array().unwrap() {
        let res = apply_url_regex(
            row[0].as_str().unwrap(),
            row[1].as_str().unwrap(),
            row[2].as_str().unwrap(),
        );
        assert_eq!(res.url, row[3].as_str().unwrap(), "row {row}");
        assert_eq!(u32::from(res.error.is_some()), int(&row[4]), "row {row}");
    }
    // Which jobs expect a URL.
    for row in doc["urlExpected"].as_array().unwrap() {
        assert_eq!(
            u32::from(is_url_expected_after_upload(job(row[0].as_str().unwrap()))),
            int(&row[1])
        );
    }
}
