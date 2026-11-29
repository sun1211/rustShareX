//! The remote storage commands on the test kernel over an in-memory backend.
//! Ported from: `$TS packages/ui-dom/test/remote-storage-browser.test.tsx` (load, navigate, create, rename, delete, address).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Backend, Files};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_remote_storage::{RemoteState, RemoteStorage};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::fs::FileSystem;

struct Rig {
    k: TestKernel,
    files: Files,
    fs: Arc<dyn FileSystem>,
}

impl Rig {
    fn new() -> Self {
        // One account with a folder tree, so every command has something to list
        let files: Files = Arc::default();
        {
            let mut f = files.lock().unwrap();
            f.insert("/pics".into(), None);
            f.insert("/pics/a.png".into(), Some(b"AAA".to_vec()));
            f.insert("/pics/old".into(), None);
            f.insert("/pics/old/b.png".into(), Some(b"B".to_vec()));
        }
        let platform = fake_platform();
        let fs = Arc::clone(&platform.fs);
        let feature = RemoteStorage::new(
            Arc::new(Backend(files.clone())),
            Arc::clone(&fs),
            Arc::clone(&platform.launcher),
        );
        let k = TestKernel::with(KernelBuilder::new().add(feature))
            .platform(platform)
            .start()
            .unwrap();
        Self { k, files, fs }
    }

    fn call(&mut self, id: &str, params: Value) -> Value {
        let out = self.k.dispatch_as(Origin::Ui, id, params).unwrap().output;
        self.k.settle().unwrap();
        out
    }

    fn state(&self) -> RemoteState {
        self.k.view().get::<RemoteState>().unwrap().clone()
    }
}

/// Covers: [F-T-31]
#[test]
fn loading_picks_the_first_provider_and_lists_its_root_with_a_server_error_kept_as_text() {
    let mut r = Rig::new();
    r.call("remote_storage.load", json!({}));
    let s = r.state();
    // The first provider is chosen and its sub folder listed
    assert_eq!((s.provider.as_str(), s.path.as_str()), ("ftp:0", "/pics"));
    assert_eq!(s.items.len(), 2);
    assert!(!s.busy && s.error.is_none());
    // A folder the server does not know shows the server's text and keeps the provider
    r.call(
        "remote_storage.load",
        json!({ "provider": "ftp:0", "path": "/nowhere" }),
    );
    let s = r.state();
    assert_eq!(s.error.as_deref(), Some("550 No such directory"));
    assert!(s.items.is_empty() && !s.busy);
    // A blank server message becomes the generic text
    r.call("remote_storage.load", json!({ "provider": "ftp:9" }));
    assert_eq!(
        r.state().error.as_deref(),
        Some(sx_feature_remote_storage::FAILED)
    );
}

/// Covers: [F-T-31]
#[test]
fn creating_renaming_and_deleting_change_the_server_and_reload_the_folder() {
    let mut r = Rig::new();
    r.call("remote_storage.load", json!({}));
    r.call(
        "remote_storage.act",
        json!({ "op": "mkdir", "provider": "ftp:0", "path": "/pics/new" }),
    );
    assert!(r.files.lock().unwrap().contains_key("/pics/new"));
    // The listing shows the new folder without another request
    assert_eq!(r.state().items.len(), 3);
    r.call(
        "remote_storage.act",
        json!({ "op": "rename", "provider": "ftp:0", "path": "/pics/a.png", "to": "/pics/c.png" }),
    );
    assert!(r.files.lock().unwrap().contains_key("/pics/c.png"));
    r.call(
        "remote_storage.act",
        json!({ "op": "delete", "provider": "ftp:0", "path": "/pics/old", "isDirectory": true }),
    );
    assert!(!r.files.lock().unwrap().contains_key("/pics/old/b.png"));
    assert_eq!(r.state().items.len(), 2);
}

/// Covers: [F-T-31]
#[test]
fn the_address_and_the_not_empty_probe_are_answered_in_the_state() {
    let mut r = Rig::new();
    r.call("remote_storage.load", json!({}));
    r.call(
        "remote_storage.act",
        json!({ "op": "url", "provider": "ftp:0", "path": "/pics/a.png" }),
    );
    assert_eq!(
        r.state().url.as_ref().map(|u| u.1.as_str()),
        Some("https://cdn.example.com/pics/a.png")
    );
    // A folder with content says so, an empty one does not
    r.call(
        "remote_storage.act",
        json!({ "op": "probe", "provider": "ftp:0", "path": "/pics/old" }),
    );
    assert_eq!(r.state().probe, Some(("/pics/old".to_owned(), true)));
    r.call(
        "remote_storage.act",
        json!({ "op": "mkdir", "provider": "ftp:0", "path": "/pics/empty" }),
    );
    r.call(
        "remote_storage.act",
        json!({ "op": "probe", "provider": "ftp:0", "path": "/pics/empty" }),
    );
    assert_eq!(r.state().probe, Some(("/pics/empty".to_owned(), false)));
}

/// Covers: [F-T-31]
#[test]
fn uploading_and_downloading_move_the_bytes_through_local_files_and_a_window_wish_is_counted() {
    let mut r = Rig::new();
    r.call("remote_storage.load", json!({}));
    r.call("remote_storage.open_window", json!({ "open": true }));
    assert!(r.state().open && r.state().seq == 1);
    r.fs.create_dir_all(Path::new("/local")).unwrap();
    r.fs.write_atomic(Path::new("/local/x.png"), b"XYZ", false)
        .unwrap();
    // The local file goes to the folder being viewed
    r.call(
        "remote_storage.act",
        json!({ "op": "upload", "provider": "ftp:0", "path": "/pics/x.png", "local": "/local/x.png" }),
    );
    assert_eq!(
        r.files.lock().unwrap().get("/pics/x.png").cloned().flatten(),
        Some(b"XYZ".to_vec())
    );
    // A server file lands in the chosen local path
    r.call(
        "remote_storage.act",
        json!({ "op": "download", "provider": "ftp:0", "path": "/pics/a.png", "local": "/local/a.png" }),
    );
    assert_eq!(r.fs.read(Path::new("/local/a.png")).unwrap(), b"AAA");
    // A local file that does not exist reports the failure and leaves the server alone
    let before = r.files.lock().unwrap().len();
    r.call(
        "remote_storage.act",
        json!({ "op": "upload", "provider": "ftp:0", "path": "/pics/y.png", "local": "/local/none.png" }),
    );
    assert!(r.state().error.is_some());
    assert_eq!(r.files.lock().unwrap().len(), before);
}
