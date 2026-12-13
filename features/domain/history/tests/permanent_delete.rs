//! "Delete file and history item" of the history window stays a permanent delete (it does not use the Trash).
//!
//! Spec (original ShareX): `ShareX.HistoryLib/Views/HistoryWindow.axaml.cs` (the history window's "Delete file and
//! history item") and `ImageHistoryWindow.axaml.cs` call `File.Delete(item.FilePath)`, a permanent delete, while the
//! toast and the task list use `FileHelpers.DeleteFile(path, true)` (Recycle Bin). Only those two move to the Trash.
//! Interface: the fake `MemoryFileSystem::trashed()` lists the paths that went to its fake Trash; a permanent delete
//! leaves it empty.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_history::History;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::fake::MemoryFileSystem;
use sx_platform::history_db::{HistoryFilter, HistoryItem};

/// Covers: [F-HIST-07] [FS-17-03]
#[test]
fn deleting_the_file_with_the_history_item_is_permanent_and_never_uses_the_trash() {
    // 1. A history with two rows whose files are on the in-memory disk
    let mut p = fake_platform();
    let fs = MemoryFileSystem::new();
    p.fs = Arc::new(fs.clone());
    fs.seed(Path::new("/s/a.png"), b"A");
    fs.seed(Path::new("/s/keep.png"), b"K");
    let row = |name: &str, path: &str| {
        p.history
            .add(&HistoryItem {
                file_name: name.into(),
                file_path: path.into(),
                date_time: "2024-01-01T00:00:00".into(),
                item_type: "Image".into(),
                ..HistoryItem::default()
            })
            .unwrap()
    };
    let a = row("a.png", "/s/a.png");
    let keep = row("keep.png", "/s/keep.png");
    let history = History::new(&p);
    let mut k = TestKernel::with(KernelBuilder::new().add(history))
        .platform(p.clone())
        .start()
        .unwrap();
    // 2. The window's "Delete file and history item" for the first row
    k.dispatch_as(Origin::Ui, "history.delete_with_files", json!({ "ids": [a] }))
        .unwrap();
    k.settle().unwrap();
    // 3. The file is gone, the row is gone, and nothing was sent to the Trash
    assert!(!fs.exists(Path::new("/s/a.png")));
    assert_eq!(fs.trashed(), Vec::<PathBuf>::new());
    let rows = p.history.query(&HistoryFilter::default()).unwrap();
    assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![keep]);
    // 4. The other row and its file are untouched
    assert!(fs.exists(Path::new("/s/keep.png")));
}
