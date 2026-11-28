//! The viewer sessions, ported from `$TS packages/core/test/services/image-viewer-service.test.ts` over a real file
//! system implementation (the in-memory one of the platform crate) and the real dialog trait.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use sx_feature_viewer::{ViewerHub, ViewerRequest, ViewerSession};
use sx_platform::fake::{MemoryFileSystem, ScriptedDialogs};
use sx_platform::fs::FileSystem;

/// Three pictures and a text file in /p, one picture in /q; every file holds its own path.
fn fs() -> MemoryFileSystem {
    let fs = MemoryFileSystem::new();
    // Seed each file of the fake file system
    for path in ["/p/b.png", "/p/a.png", "/p/c.JPG", "/p/notes.txt", "/q/z.png"] {
        fs.write_atomic(Path::new(path), path.as_bytes(), false).unwrap();
    }
    fs
}

fn files(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

/// Covers: [F-VIEW-01][S-VIEW-01] a file lists its folder's pictures by name and starts at the file
#[test]
fn a_file_lists_its_folder_and_other_files_do_not_open() {
    let fs = fs();
    let hub = ViewerHub::new();
    let id = hub.open(&fs, ViewerRequest::File("/p/b.png".into())).unwrap();
    assert_eq!(
        hub.session(id),
        Some(ViewerSession {
            files: files(&["/p/a.png", "/p/b.png", "/p/c.JPG"]),
            index: 1
        })
    );
    // A text file and a missing file open nothing
    assert!(
        hub.open(&fs, ViewerRequest::File("/p/notes.txt".into()))
            .is_none()
    );
    assert!(
        hub.open(&fs, ViewerRequest::File("/p/missing.png".into()))
            .is_none()
    );
    assert_eq!(hub.count(), 1);
}

/// Covers: [F-VIEW-01][S-VIEW-01] names sort case-insensitively with numbers by value
#[test]
fn the_folder_list_is_in_natural_order() {
    let fs = MemoryFileSystem::new();
    // Seed each name into the folder
    for name in ["img10.png", "Img2.png", "img1.png"] {
        fs.write_atomic(Path::new(&format!("/n/{name}")), b"x", false)
            .unwrap();
    }
    let hub = ViewerHub::new();
    let id = hub.open(&fs, ViewerRequest::File("/n/Img2.png".into())).unwrap();
    let session = hub.session(id).unwrap();
    assert_eq!(
        session.files,
        files(&["/n/img1.png", "/n/Img2.png", "/n/img10.png"])
    );
    // The selected file keeps its place in the sorted list
    assert_eq!(session.index, 1);
}

/// Covers: [F-VIEW-01][S-VIEW-01] a list keeps the existing pictures and the selected one; a dropped selection clamps
#[test]
fn a_list_keeps_existing_pictures_and_clamps_a_dropped_selection() {
    let fs = fs();
    let hub = ViewerHub::new();
    let all = files(&["/p/missing.png", "/p/c.JPG", "/p/notes.txt", "/p/a.png"]);
    let first = hub
        .open(
            &fs,
            ViewerRequest::Files {
                files: all.clone(),
                index: 3,
            },
        )
        .unwrap();
    assert_eq!(
        hub.session(first),
        Some(ViewerSession {
            files: files(&["/p/c.JPG", "/p/a.png"]),
            index: 1
        })
    );
    let second = hub
        .open(&fs, ViewerRequest::Files { files: all, index: 2 })
        .unwrap();
    assert_eq!(hub.session(second).unwrap().index, 1);
    // Nothing viewable opens nothing
    let none = ViewerRequest::Files {
        files: files(&["/p/notes.txt"]),
        index: 0,
    };
    assert!(hub.open(&fs, none).is_none());
}

/// Covers: [F-VIEW-01][S-VIEW-01] the empty viewer asks for a file; a cancelled dialog or a non-picture gives nothing; read returns the bytes
#[test]
fn the_empty_viewer_picks_a_file_and_read_returns_its_bytes() {
    let fs = fs();
    let dialogs = ScriptedDialogs::new();
    let hub = ViewerHub::new();
    let id = hub.open(&fs, ViewerRequest::Empty).unwrap();
    assert_eq!(
        hub.session(id),
        Some(ViewerSession {
            files: Vec::new(),
            index: 0
        })
    );
    dialogs.answer_open(vec![PathBuf::from("/q/z.png")]);
    assert_eq!(
        hub.pick(&fs, &dialogs, id),
        Some(ViewerSession {
            files: files(&["/q/z.png"]),
            index: 0
        })
    );
    assert_eq!(hub.read(&fs, id, 0).unwrap(), b"/q/z.png");
    // An index past the list and an unknown session read nothing
    assert!(hub.read(&fs, id, 5).is_none());
    assert!(hub.read(&fs, 99, 0).is_none());
    // A cancelled dialog and a text file give no session
    let cancelled = hub.open(&fs, ViewerRequest::Empty).unwrap();
    assert!(hub.pick(&fs, &dialogs, cancelled).is_none());
    dialogs.answer_open(vec![PathBuf::from("/p/notes.txt")]);
    assert!(hub.pick(&fs, &dialogs, cancelled).is_none());
}

/// Covers: [F-VIEW-01][S-VIEW-01] in-memory pictures have only index 0; close forgets the session
#[test]
fn in_memory_data_reads_at_zero_and_close_forgets() {
    // In-memory data reads at index zero and closing forgets it
    let fs = fs();
    let hub = ViewerHub::new();
    let id = hub
        .open(
            &fs,
            ViewerRequest::Data {
                name: "shot.png".into(),
                bytes: vec![1, 2, 3].into(),
            },
        )
        .unwrap();
    assert_eq!(hub.read(&fs, id, 0).unwrap(), vec![1, 2, 3]);
    assert!(hub.read(&fs, id, 1).is_none());
    hub.close(id);
    assert_eq!((hub.session(id), hub.count()), (None, 0));
}
