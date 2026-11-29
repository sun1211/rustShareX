//! The metadata service: read the rows of a file and strip them.
//! Ported from: `$TS packages/core/test/services/metadata-service.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "../../../../libs/metadata/tests/common/mod.rs"]
mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use sx_feature_tools_data::metadata::service::{
    MetadataFiles, MetadataOutcome, MetadataService, OpenedFile, StripResult,
};
use sx_metadata::{MetadataFileInfo, Patch, apply_patches, bytes_source};

/// A source over shared bytes.
struct Memory(Arc<Vec<u8>>);

impl sx_metadata::MetadataSource for Memory {
    fn size(&self) -> u64 {
        self.0.len() as u64
    }
    fn read(&self, offset: u64, length: u64) -> Vec<u8> {
        bytes_source(&self.0).read(offset, length)
    }
}

/// Files held in memory; every call is recorded.
#[derive(Default)]
struct MemoryFiles {
    files: Mutex<HashMap<String, Arc<Vec<u8>>>>,
    calls: Mutex<Vec<String>>,
}

impl MetadataFiles for MemoryFiles {
    fn open(&self, path: &str) -> Option<OpenedFile> {
        let data = self.files.lock().unwrap().get(path)?.clone();
        let name = path.rsplit('/').next().unwrap().to_owned();
        let extension = name
            .rfind('.')
            .filter(|d| *d > 0)
            .map(|d| name[d..].to_owned())
            .unwrap_or_default();
        Some(OpenedFile {
            source: Box::new(Memory(data)),
            info: MetadataFileInfo {
                name,
                extension,
                created_ms: None,
                modified_ms: None,
                offset_minutes: 0,
            },
        })
    }
    fn rewrite(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.calls.lock().unwrap().push(format!("rewrite {path}"));
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), Arc::new(bytes.to_vec()));
        Ok(())
    }
    fn patch(&self, path: &str, patches: &[Patch]) -> Result<(), String> {
        // The steps below run in order in `patch`
        self.calls
            .lock()
            .unwrap()
            .push(format!("patch {path} x{}", patches.len()));
        let mut files = self.files.lock().unwrap();
        let old = files.get(path).unwrap().clone();
        files.insert(path.to_owned(), Arc::new(apply_patches(&old, patches)));
        Ok(())
    }
}

fn setup(initial: Vec<(&str, Vec<u8>)>) -> (MetadataService, Arc<MemoryFiles>) {
    let files = Arc::new(MemoryFiles::default());
    // Every initial file is put into the memory
    for (path, bytes) in initial {
        files
            .files
            .lock()
            .unwrap()
            .insert(path.to_owned(), Arc::new(bytes));
    }
    (MetadataService::new(files.clone()), files)
}

/// Covers: [F-T-06]
#[test]
fn reads_the_rows_of_a_jpeg_and_says_it_can_be_stripped() {
    // Scenario: JPEG with EXIF
    let (service, _files) = setup(vec![("/p/a.jpg", common::jpeg_with_metadata())]);
    // Stop early when the value is missing
    let MetadataOutcome::Read(read) = service.read("/p/a.jpg") else {
        panic!("the file should be read");
    };
    assert_eq!(
        (read.name.as_str(), read.path.as_str(), read.can_strip),
        ("a.jpg", "/p/a.jpg", true)
    );
    assert!(
        read.rows
            .iter()
            .any(|r| r.group == "File" && r.tag == "File Type")
    );
    assert!(read.rows.len() > 5);
}

/// Covers: [F-T-06]
#[test]
fn a_missing_file_and_an_unknown_format_are_reported_without_failing() {
    // Scenario: missing file; a text file has file rows but cannot be stripped
    let (service, _files) = setup(vec![("/p/a.txt", b"hello".to_vec())]);
    let missing = "The file could not be found.".to_owned();
    assert_eq!(
        service.read("/p/none.jpg"),
        MetadataOutcome::Failed(missing.clone())
    );
    // Stop early when the value is missing
    let MetadataOutcome::Read(text) = service.read("/p/a.txt") else {
        panic!("the text file should be read");
    };
    assert!(!text.can_strip);
    assert!(matches!(service.strip("/p/a.txt"), StripResult::Failed(_)));
    assert_eq!(service.strip("/p/none.jpg"), StripResult::Failed(missing));
}

/// Covers: [F-T-06]
#[test]
fn strips_images_by_rewriting_the_file_and_the_metadata_rows_are_gone() {
    // Scenario: PNG and GIF rewritten; stripping again finds nothing
    let (service, files) = setup(vec![
        ("/p/a.png", common::png_with_metadata()),
        ("/p/a.gif", common::gif_with_metadata()),
    ]);
    assert_eq!(service.strip("/p/a.png"), StripResult::Done { removed: true });
    assert_eq!(service.strip("/p/a.gif"), StripResult::Done { removed: true });
    assert_eq!(
        *files.calls.lock().unwrap(),
        ["rewrite /p/a.png", "rewrite /p/a.gif"]
    );
    assert_eq!(service.strip("/p/a.png"), StripResult::Done { removed: false });
    // Stop early when the value is missing
    let MetadataOutcome::Read(after) = service.read("/p/a.png") else {
        panic!("the stripped file should be read");
    };
    let kept = ["File", "File System", "PNG", "Image"];
    assert!(after.rows.iter().all(|r| kept.contains(&r.group.as_str())));
}

/// Covers: [F-T-06]
#[test]
fn strips_media_containers_in_place_with_patches() {
    // Scenario: MP4
    let (service, files) = setup(vec![("/p/a.mp4", common::mp4_with_metadata())]);
    assert!(matches!(service.strip("/p/a.mp4"), StripResult::Done { .. }));
    assert!(
        files
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.starts_with("patch /p/a.mp4"))
    );
    let length = files.files.lock().unwrap().get("/p/a.mp4").unwrap().len();
    assert_eq!(length, common::mp4_with_metadata().len());
}
