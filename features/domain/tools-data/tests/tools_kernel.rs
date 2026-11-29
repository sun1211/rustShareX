//! The data tools inside a real kernel: the window jobs, the strip and index jobs, and the window commands.
//! Ported from: `$TS apps/desktop/test/tool-jobs.test.ts` (window jobs, StripMetadata, IndexFolder).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "../../../../libs/metadata/tests/common/mod.rs"]
mod common;

use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_feature_tools_data::DataToolsFeature;
use sx_feature_tools_data::data_tools::{DataTools, DataToolsHub, Tool, ToolsIo};
use sx_feature_tools_data::hash::host::HashHost;
use sx_feature_tools_data::indexer::service::{IndexEnv, IndexerService};
use sx_feature_tools_data::metadata::service::{MetadataFiles, MetadataService, OpenedFile};
use sx_feature_tools_data::qr::service::{QrEnv, QrService};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_metadata::{MetadataFileInfo, MetadataSource, Patch, apply_patches, bytes_source};
use sx_platform::fake::{MemoryFileSystem, RecordingClipboard};
use sx_raster::RgbaImage;
use sx_tools_data::hash::HashCheckSession;
use sx_tools_data::indexer::{IndexerEntry, IndexerSource, ListError};

/// What the tools ask the user and tell the user; everything is recorded.
#[derive(Default)]
struct Io {
    file: Option<String>,
    folder: Option<String>,
    said: Mutex<Vec<String>>,
}

impl ToolsIo for Io {
    fn pick_file(&self) -> Option<String> {
        self.file.clone()
    }
    fn pick_folder(&self) -> Option<String> {
        self.folder.clone()
    }
    fn pick_save(&self, _suggested: &str) -> Option<String> {
        None
    }
    fn say(&self, text: &str) {
        self.said.lock().unwrap().push(text.to_owned());
    }
    fn copy_text(&self, _text: &str) {}
}

struct NoQr;

impl QrEnv for NoQr {
    fn capture_screen(&self) -> Option<RgbaImage> {
        None
    }
    fn capture_region(&self) -> Option<RgbaImage> {
        None
    }
    fn run_image_task(&self, _png: &[u8]) {}
}

/// One folder with one file; uploads are recorded.
struct Tree;

impl IndexerSource for Tree {
    fn list(&self, folder: &str) -> Result<Vec<IndexerEntry>, ListError> {
        // Only the data folder has entries
        (folder == "/data")
            .then(|| {
                vec![IndexerEntry {
                    name: "a.txt".to_owned(),
                    is_directory: false,
                    size: 3,
                    is_hidden: false,
                }]
            })
            .ok_or(ListError)
    }
    fn join(&self, folder: &str, name: &str) -> String {
        format!("{folder}/{name}")
    }
}

#[derive(Default)]
struct Uploads(Mutex<Vec<String>>);

impl IndexEnv for Uploads {
    fn now_ms(&self) -> i64 {
        0
    }
    fn upload_text(&self, _text: &str, extension: &str) {
        self.0.lock().unwrap().push(extension.to_owned());
    }
}

struct Memory(Arc<Vec<u8>>);

impl MetadataSource for Memory {
    fn size(&self) -> u64 {
        self.0.len() as u64
    }
    fn read(&self, offset: u64, length: u64) -> Vec<u8> {
        bytes_source(&self.0).read(offset, length)
    }
}

/// Metadata files in memory.
struct Files(Mutex<HashMap<String, Arc<Vec<u8>>>>);

impl MetadataFiles for Files {
    fn open(&self, path: &str) -> Option<OpenedFile> {
        // The steps below run in order in `open`
        let data = self.0.lock().unwrap().get(path)?.clone();
        let name = path.rsplit('/').next().unwrap().to_owned();
        let extension = name.rfind('.').map(|d| name[d..].to_owned()).unwrap_or_default();
        let info = MetadataFileInfo {
            name,
            extension,
            created_ms: None,
            modified_ms: None,
            offset_minutes: 0,
        };
        Some(OpenedFile {
            source: Box::new(Memory(data)),
            info,
        })
    }
    fn rewrite(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.0
            .lock()
            .unwrap()
            .insert(path.to_owned(), Arc::new(bytes.to_vec()));
        Ok(())
    }
    fn patch(&self, path: &str, patches: &[Patch]) -> Result<(), String> {
        let mut files = self.0.lock().unwrap();
        let old = files.get(path).unwrap().clone();
        files.insert(path.to_owned(), Arc::new(apply_patches(&old, patches)));
        Ok(())
    }
}

struct Rig {
    kernel: TestKernel,
    hub: DataToolsHub,
    io: Arc<Io>,
    uploads: Arc<Uploads>,
}

fn rig(io: Io) -> Rig {
    // The steps below run in order in `rig`
    // Each step feeds the next one in `rig`
    let io = Arc::new(io);
    let uploads = Arc::new(Uploads::default());
    let fs = Arc::new(MemoryFileSystem::new());
    // The data folder exists as a folder
    fs.seed(std::path::Path::new("/data/a.txt"), b"abc");
    let mut files = HashMap::new();
    files.insert("/p/a.png".to_owned(), Arc::new(common::png_with_metadata()));
    files.insert("/p/b.png".to_owned(), Arc::new(common::png_with_metadata()));
    files.insert("/p/a.txt".to_owned(), Arc::new(b"hello".to_vec()));
    let hub = DataToolsHub::new();
    let tools = DataTools::new(
        hub.clone(),
        QrService::new(
            fs.clone(),
            Arc::new(RecordingClipboard::default()),
            Arc::new(NoQr),
        ),
        HashHost::new(
            Arc::new(|path: &str| HashCheckSession::new(Box::new(NoFiles), Box::new(|| 0), path)),
            "",
        ),
        MetadataService::new(Arc::new(Files(Mutex::new(files)))),
        IndexerService::new(fs, Arc::new(Tree), uploads.clone()),
        io.clone(),
    );
    let kernel = TestKernel::with(KernelBuilder::new().add(DataToolsFeature::new(tools)))
        .platform(fake_platform())
        .start()
        .unwrap();
    Rig {
        kernel,
        hub,
        io,
        uploads,
    }
}

struct NoFiles;

impl sx_tools_data::hash::HashFileSource for NoFiles {
    fn open(&self, _path: &str) -> Option<Box<dyn sx_tools_data::hash::HashFile>> {
        None
    }
}

fn run(r: &mut Rig, command: &str, params: serde_json::Value) {
    r.kernel.dispatch_as(Origin::Ui, command, params).unwrap();
    r.kernel.settle().unwrap();
}

fn said(r: &Rig) -> Vec<String> {
    r.io.said.lock().unwrap().clone()
}

/// Covers: [F-T-02][F-T-05][F-T-06][F-T-08] every data tool job kind has a handler command
#[test]
fn every_data_tool_job_is_handled() {
    // Scenario: the registry names a command for each kind
    let mut r = rig(Io::default());
    let registry = r.kernel.dispatcher().registry();
    // Every item is handled in turn
    for kind in [
        JobKind::QRCode,
        JobKind::QRCodeDecodeFromScreen,
        JobKind::QRCodeScanRegion,
        JobKind::HashCheck,
        JobKind::Metadata,
        JobKind::StripMetadata,
        JobKind::IndexFolder,
    ] {
        assert!(registry.handler_for(kind).is_some(), "{kind:?} has no handler");
    }
}

/// Covers: [F-T-02][F-T-05][F-T-06] each window job opens its window, handing over the job's file
#[test]
fn window_jobs_open_their_window_with_the_file() {
    // Scenario: every window job with and without a file; the scan jobs ignore the file
    let mut r = rig(Io::default());
    run(&mut r, "tools.hash.open", json!({}));
    assert_eq!(
        r.hub.slot(Tool::Hash).map(|s| (s.open, s.arg)),
        Some((true, None))
    );
    run(&mut r, "tools.metadata.open", json!({ "file": "/p/a.png" }));
    assert_eq!(
        r.hub.slot(Tool::Metadata).unwrap().arg.as_deref(),
        Some("/p/a.png")
    );
    run(&mut r, "tools.qr.scan_screen", json!({}));
    assert_eq!(r.hub.slot(Tool::Qr).unwrap().arg.as_deref(), Some("scan:screen"));
    run(&mut r, "tools.qr.scan_region", json!({ "file": "/ignored.png" }));
    assert_eq!(r.hub.slot(Tool::Qr).unwrap().arg.as_deref(), Some("scan:region"));
    run(&mut r, "tools.qr.open", json!({ "file": "hello" }));
    assert_eq!(r.hub.slot(Tool::Qr).unwrap().arg.as_deref(), Some("hello"));
    // A close forgets the window
    run(&mut r, "tools.qr.close", json!({}));
    assert!(!r.hub.slot(Tool::Qr).unwrap().open);
}

/// Covers: [F-T-06] StripMetadata strips the job's file or the picked one and tells the user the outcome
#[test]
fn strip_metadata_tells_the_outcome() {
    // Scenario: file in the job; dialog; nothing to remove; failure; cancelled dialog
    let mut r = rig(Io {
        file: Some("/p/b.png".to_owned()),
        ..Io::default()
    });
    run(&mut r, "tools.metadata.strip", json!({ "file": "/p/a.png" }));
    run(&mut r, "tools.metadata.strip", json!({}));
    assert_eq!(said(&r), ["Metadata removed.", "Metadata removed."]);
    run(&mut r, "tools.metadata.strip", json!({ "file": "/p/a.png" }));
    assert_eq!(said(&r).last().unwrap(), "There was no metadata to remove.");
    run(&mut r, "tools.metadata.strip", json!({ "file": "/p/a.txt" }));
    assert!(said(&r).last().unwrap().contains("not supported"));
    let mut cancelled = rig(Io::default());
    run(&mut cancelled, "tools.metadata.strip", json!({}));
    assert!(said(&cancelled).is_empty());
}

/// Covers: [F-T-08][F-UP-10] IndexFolder indexes the job's folder or the picked one and uploads the text
#[test]
fn index_folder_indexes_and_uploads_and_reports_a_failure() {
    // Scenario: folder in the job; dialog; failure; cancelled dialog
    let mut r = rig(Io {
        folder: Some("/data".to_owned()),
        ..Io::default()
    });
    run(&mut r, "tools.indexer.index", json!({ "file": "/data" }));
    run(&mut r, "tools.indexer.index", json!({}));
    assert_eq!(*r.uploads.0.lock().unwrap(), ["html", "html"]);
    run(&mut r, "tools.indexer.index", json!({ "file": "/nope" }));
    assert_eq!(said(&r), ["The folder could not be found."]);
    assert_eq!(r.uploads.0.lock().unwrap().len(), 2);
    let mut cancelled = rig(Io::default());
    run(&mut cancelled, "tools.indexer.index", json!({}));
    assert!(cancelled.uploads.0.lock().unwrap().is_empty() && said(&cancelled).is_empty());
}
