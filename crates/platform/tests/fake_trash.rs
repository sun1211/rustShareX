//! The fake `MemoryFileSystem::trash` and `trashed()`: what the feature tests rely on to prove "moved to the Trash, not
//! deleted for good".
//!
//! Spec: the interface text of `FileSystem::trash` ("moves a file to the OS trash; a missing path is not an error;
//! never deletes for good") and of the fake: `trashed(&self) -> Vec<PathBuf>` is the paths moved to its fake trash, which
//! also removes them from the fake tree. Run: `cargo test -p sx-platform --features fake --test fake_trash`.
#![cfg(feature = "fake")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use sx_platform::error::PlatformError;
use sx_platform::fake::MemoryFileSystem;
use sx_platform::fs::FileSystem;

/// Covers: [F-FILE-CONTRACT] a trashed file leaves the tree, is listed in the order it was trashed, and nothing else moves
#[test]
fn a_trashed_file_leaves_the_tree_and_is_listed_in_order() {
    let fs = MemoryFileSystem::new();
    fs.seed(Path::new("/s/a.png"), b"A");
    fs.seed(Path::new("/s/b.png"), b"B");
    fs.seed(Path::new("/s/keep.png"), b"K");
    // 1. Nothing is trashed at the start
    assert_eq!(fs.trashed(), Vec::<PathBuf>::new());
    // 2. Two files go, b first
    fs.trash(Path::new("/s/b.png")).unwrap();
    fs.trash(Path::new("/s/a.png")).unwrap();
    // 3. They are listed in that order and are gone from the tree (a read finds nothing)
    assert_eq!(
        fs.trashed(),
        vec![PathBuf::from("/s/b.png"), PathBuf::from("/s/a.png")]
    );
    assert!(matches!(
        fs.read(Path::new("/s/a.png")),
        Err(PlatformError::NotFound(_))
    ));
    assert!(!fs.exists(Path::new("/s/b.png")));
    // 4. The other file is untouched
    assert_eq!(fs.read(Path::new("/s/keep.png")).unwrap(), b"K");
}

/// Covers: [F-FILE-CONTRACT] a missing path is not an error and is not listed as trashed
#[test]
fn a_missing_path_is_not_an_error_and_is_not_listed() {
    let fs = MemoryFileSystem::new();
    fs.seed(Path::new("/s/a.png"), b"A");
    // 1. The call succeeds for a path that never existed, and again for one already trashed
    fs.trash(Path::new("/s/never.png")).unwrap();
    fs.trash(Path::new("/s/a.png")).unwrap();
    fs.trash(Path::new("/s/a.png")).unwrap();
    // 2. Only the one real move is listed, once
    assert_eq!(fs.trashed(), vec![PathBuf::from("/s/a.png")]);
}
