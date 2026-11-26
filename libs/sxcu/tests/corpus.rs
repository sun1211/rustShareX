//! The public `.sxcu` corpus (RF-28) must import and build a request without a panic, plus hostile-input properties.
//! Ported from: `$TS tests custom-uploader/public-corpus.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use proptest::prelude::*;
use sx_sxcu::{
    DestinationFlag, Env, InputValues, NoPrompts, ParserOptions, ResponseInfo, check_backward_compatibility,
    decode_sxcu, encode_sxcu, parse_template, request_url, try_parse_response,
};

fn corpus_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sxcu-public")
}

fn corpus_files() -> Vec<PathBuf> {
    // The corpus is git-ignored, so a missing directory is an empty corpus
    let Ok(entries) = std::fs::read_dir(corpus_dir()) else {
        // Nothing to check
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "sxcu"))
        .collect();
    files.sort();
    files
}

/// Covers: [F-CU-01] [FS-09-01]
#[test]
fn the_public_corpus_is_present_on_ci() {
    // Locally the corpus is optional (fetched by `cargo xtask fixtures fetch-sxcu-corpus`)
    if std::env::var_os("CI").is_none() {
        return;
    }
    assert!(
        corpus_files().len() >= 100,
        "run `cargo xtask fixtures fetch-sxcu-corpus`"
    );
}

/// Covers: [F-CU-01] [FS-09-01]
#[test]
fn every_public_file_imports_round_trips_and_builds_a_request() {
    let mut checked = 0usize;
    // Every corpus file goes through the whole pipeline
    for path in corpus_files() {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        // A file that is not even JSON ends its scenario
        let Ok(decoded) = decode_sxcu(&text) else { continue };
        // A file this version cannot run ends the scenario
        let Ok(item) = check_backward_compatibility(&decoded, "21.0.0") else {
            continue;
        };
        // A written file reads back to the same text
        let written = encode_sxcu(&item).unwrap();
        assert_eq!(
            encode_sxcu(&decode_sxcu(&written).unwrap()).unwrap(),
            written,
            "{name}"
        );
        // Every runnable file builds a URL whatever the server would answer
        let is_file = !item.file_form_name.is_empty();
        // File uploaders get no sample input
        let sample = if is_file || item.has_destination(DestinationFlag::FileUploader) {
            ""
        } else {
            "https://example.com/page"
        };
        let mut random = || 0u32;
        let mut prompts = NoPrompts;
        let mut env = Env {
            name_pattern: None,
            random: &mut random,
            prompts: &mut prompts,
        };
        let input = InputValues {
            file_name: "shot.png",
            input: sample,
        };
        // A template that needs a prompt may fail; the failure must be an error, never a panic
        if let Ok(url) = request_url(&item, &input, &mut env) {
            assert!(
                url.starts_with("http://")
                    || url.starts_with("https://")
                    || url.starts_with("ftp")
                    || url.starts_with("//")
                    || url.to_lowercase().starts_with("file"),
                "{name}: {url}"
            );
        }
        // The response side must not panic on a plain answer either
        let answer = ResponseInfo {
            is_success: true,
            response_text: "{}".to_owned(),
            response_url: String::new(),
            headers: Vec::new(),
        };
        let _ = try_parse_response(&item, &answer, &input, &mut env, false);
        checked += 1;
    }
    // Nothing to check without a corpus is fine locally
    assert!(checked == 0 || checked > 10, "only {checked} files were runnable");
}

/// Runs a template over hostile text with no prompts.
fn run(text: &str, response_text: &str) {
    // A fixed random source and no prompts keep the run deterministic
    let mut random = || 1u32;
    let mut prompts = NoPrompts;
    let response = ResponseInfo {
        is_success: true,
        response_text: response_text.to_owned(),
        response_url: String::new(),
        headers: Vec::new(),
    };
    let mut options = ParserOptions {
        file_name: "f",
        input: "i",
        response: Some(&response),
        url_encode: true,
        name_pattern: None,
        random: &mut random,
        prompts: &mut prompts,
    };
    let _ = parse_template(text, &mut options);
}

proptest! {
    /// Covers: [F-CU-01]
    #[test]
    fn hostile_files_and_templates_never_panic(text in "\\PC{0,200}", body in "\\PC{0,200}") {
        let _ = decode_sxcu(&text);
        run(&text, &body);
    }

    /// Covers: [F-CU-04]
    #[test]
    fn template_shaped_junk_never_panics(text in "[{}|:\\\\a-z$.\\[\\]*0-9'?@()=\"]{0,120}") {
        run(&text, "{\"a\":[1,{\"b\":2}]}");
        run(&format!("{{json:{text}}}"), "{\"a\":[1,{\"b\":2}]}");
        run(&format!("{{xml:{text}}}"), "<a><b/></a>");
        run(&format!("{{regex:{text}}}"), "abc");
    }
}
