//! The directory indexer service: scan, render, settings, save and upload.
//! Ported from: `$TS packages/core/test/services/indexer-service.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_feature_tools_data::indexer::service::{IndexEnv, IndexResult, IndexerService};
use sx_platform::fake::MemoryFileSystem;
use sx_platform::fs::FileSystem;
use sx_tools_data::indexer::{IndexerEntry, IndexerOutput, IndexerSettings, IndexerSource, ListError};

/// A folder tree held in a map: path to entries.
struct Tree(HashMap<String, Vec<IndexerEntry>>);

impl IndexerSource for Tree {
    fn list(&self, folder: &str) -> Result<Vec<IndexerEntry>, ListError> {
        // An unknown folder is access denied
        self.0.get(folder).cloned().ok_or(ListError)
    }
    fn join(&self, folder: &str, name: &str) -> String {
        format!("{folder}/{name}")
    }
}

/// The environment: a fixed clock and the recorded uploads.
#[derive(Default)]
struct Env {
    uploads: Mutex<Vec<(String, String)>>,
}

impl IndexEnv for Env {
    fn now_ms(&self) -> i64 {
        // 2026-01-02 UTC
        1_767_312_000_000
    }
    fn upload_text(&self, text: &str, extension: &str) {
        self.uploads
            .lock()
            .unwrap()
            .push((text.to_owned(), extension.to_owned()));
    }
}

fn entry(name: &str, dir: bool, size: u64, hidden: bool) -> IndexerEntry {
    IndexerEntry {
        name: name.to_owned(),
        is_directory: dir,
        size,
        is_hidden: hidden,
    }
}

struct Rig {
    service: IndexerService,
    fs: Arc<MemoryFileSystem>,
    env: Arc<Env>,
}

fn setup() -> Rig {
    // The steps below run in order in `setup`
    let fs = Arc::new(MemoryFileSystem::new());
    fs.seed(Path::new("/data/style.css"), b"body{color:red}");
    let mut map = HashMap::new();
    map.insert(
        "/data".to_owned(),
        vec![
            entry("a.txt", false, 1500, false),
            entry(".hidden", false, 1, true),
            entry("sub", true, 0, false),
        ],
    );
    map.insert("/data/sub".to_owned(), vec![entry("b.bin", false, 10, false)]);
    let env = Arc::new(Env::default());
    let service = IndexerService::new(fs.clone(), Arc::new(Tree(map)), env.clone());
    Rig { service, fs, env }
}

fn ok(result: IndexResult) -> (String, String, String) {
    // Stop early when the value is missing
    let IndexResult::Done {
        text,
        extension,
        default_name,
    } = result
    else {
        panic!("the index should be made");
    };
    (text, extension, default_name)
}

/// Covers: [F-T-08]
#[test]
fn indexes_a_folder_to_html_by_default_skipping_hidden_files_and_names_the_default_save() {
    // Scenario: default settings
    let (text, extension, name) = ok(setup().service.generate("/data", None));
    assert_eq!((extension.as_str(), name.as_str()), ("html", "Index for data"));
    assert!(text.contains("a.txt") && text.contains("b.bin"));
    assert!(!text.contains(".hidden"));
}

/// Covers: [F-T-08]
#[test]
fn each_output_format_uses_its_own_extension_and_content() {
    // Scenario: Txt, Xml, Json
    let r = setup();
    let with = |output| IndexerSettings {
        output,
        ..IndexerSettings::default()
    };
    let txt = ok(r.service.generate("/data", Some(&with(IndexerOutput::Txt))));
    let xml = ok(r.service.generate("/data", Some(&with(IndexerOutput::Xml))));
    let json = ok(r.service.generate("/data", Some(&with(IndexerOutput::Json))));
    assert_eq!([txt.1, xml.1.clone(), json.1.clone()], ["txt", "xml", "json"]);
    assert!(xml.0.contains("<?xml"));
    assert!(serde_json::from_str::<serde_json::Value>(&json.0).is_ok());
}

/// Covers: [F-T-08]
#[test]
fn the_custom_css_file_is_used_when_asked_and_present_a_missing_folder_is_reported() {
    // Scenario: css on; folder missing
    let r = setup();
    let styled = IndexerSettings {
        use_custom_css_file: true,
        custom_css_file_path: "/data/style.css".to_owned(),
        ..IndexerSettings::default()
    };
    assert!(
        ok(r.service.generate("/data", Some(&styled)))
            .0
            .contains("body{color:red}")
    );
    let missing = IndexResult::Failed("The folder could not be found.".to_owned());
    assert_eq!(r.service.generate("/nope", None), missing);
    assert_eq!(r.service.generate("  ", None), missing);
}

/// Covers: [F-T-08, F-UP-10]
#[test]
fn settings_persist_save_writes_the_text_upload_and_the_index_folder_hook_hand_over_text() {
    // Scenario: change settings, save, upload, hook
    let r = setup();
    let changed = IndexerSettings {
        output: IndexerOutput::Txt,
        max_depth_level: 2,
        ..r.service.settings()
    };
    r.service.save_settings(changed);
    let now = r.service.settings();
    assert_eq!((now.output, now.max_depth_level), (IndexerOutput::Txt, 2));
    assert!(r.service.save("hello", "/data/out.txt"));
    assert_eq!(r.fs.read(Path::new("/data/out.txt")).unwrap(), b"hello");
    r.service.upload("<html/>", "html");
    assert_eq!(
        *r.env.uploads.lock().unwrap(),
        [("<html/>".to_owned(), "html".to_owned())]
    );
    assert_eq!(r.service.index_folder("/data").unwrap().1, "txt");
    assert!(r.service.index_folder("/nope").is_none());
}
