//! The viewer feature inside a real kernel: the `ImageViewer` job over a file system with real files.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_viewer::{Viewer, ViewerHub};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{CommandError, KernelBuilder};
use sx_platform::fake::MemoryFileSystem;
use sx_platform::fs::FileSystem;

fn rig() -> (TestKernel, ViewerHub) {
    // A kernel with a fake folder holding two pictures and a text file
    let fs = MemoryFileSystem::new();
    // Seed each file of the folder
    for path in ["/p/a.png", "/p/b.png", "/p/notes.txt"] {
        fs.write_atomic(Path::new(path), b"x", false).unwrap();
    }
    let mut p = fake_platform();
    p.fs = Arc::new(fs);
    let hub = ViewerHub::new();
    let k = TestKernel::with(KernelBuilder::new().add(Viewer::new(&p, hub.clone())))
        .platform(p)
        .start()
        .unwrap();
    (k, hub)
}

/// Covers: [F-VIEW-01] the ImageViewer job opens a file with its folder, or the empty viewer without one
#[test]
fn image_viewer_job_opens_a_file_or_the_empty_viewer() {
    let (mut k, hub) = rig();
    k.dispatch_as(
        Origin::Ui,
        "viewer.open",
        json!({ "taskSettings": {}, "file": "/p/b.png" }),
    )
    .unwrap();
    k.settle().unwrap();
    let id = hub.current().unwrap();
    assert_eq!(hub.session(id).unwrap().index, 1);
    k.dispatch_as(Origin::Ui, "viewer.open", json!({ "taskSettings": {} }))
        .unwrap();
    k.settle().unwrap();
    assert!(hub.session(hub.current().unwrap()).unwrap().files.is_empty());
    // A text file opens nothing and is reported
    let err = k
        .dispatch_as(Origin::Ui, "viewer.open", json!({ "file": "/p/notes.txt" }))
        .unwrap_err();
    assert!(matches!(err, CommandError::Failed { ref key, .. } if key == "viewer-error-open"));
    // Close forgets the newest viewer
    k.dispatch_as(
        Origin::Ui,
        "viewer.close",
        json!({ "id": hub.current().unwrap() }),
    )
    .unwrap();
    assert_eq!(hub.count(), 1);
}
