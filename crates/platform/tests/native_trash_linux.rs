//! `FileSystem::trash` on the real Linux disk: the file goes to the user's trash (`gio trash`), never away for good.
//!
//! Spec: `FileSystem::trash` in `crates/platform/src/fs.rs`. The file lies in the home folder, because the trash of the user takes
//! files of the same file system. Run: `cargo test -p sx-platform --features native-shell --test native_trash_linux`.
#![cfg(all(target_os = "linux", feature = "native-shell"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stderr)]

use std::path::PathBuf;
use sx_platform::error::PlatformError;
use sx_platform::fs::FileSystem;
use sx_platform::native::shell::files::NativeFileSystem;

/// Covers: [F-FILE-CONTRACT] a trashed file leaves its place and is in the user's trash with its content; a path that does not
/// exist is not an error.
#[test]
fn trash_moves_a_real_file_into_the_users_trash() {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    // A leading dash must not become an option of the program
    let name = format!("-sx-trash-{}.txt", std::process::id());
    let path = home.join(&name);
    std::fs::write(&path, "content").unwrap();
    let result = NativeFileSystem.trash(&path);
    // Without GLib's program the file stays
    if result == Err(PlatformError::Unsupported("fs.trash")) {
        eprintln!("NOT VERIFIED: gio is not installed");
        assert!(path.exists());
        std::fs::remove_file(&path).unwrap();
        // Nothing more to check without the program
        return;
    }
    result.unwrap();
    assert!(!path.exists());
    let trash = std::env::var_os("XDG_DATA_HOME")
        .map_or_else(|| home.join(".local/share"), PathBuf::from)
        .join("Trash");
    let entry = trash.join("files").join(&name);
    assert_eq!(std::fs::read_to_string(&entry).unwrap(), "content");
    // Only this test's own entry goes
    std::fs::remove_file(&entry).unwrap();
    let _ = std::fs::remove_file(trash.join("info").join(format!("{name}.trashinfo")));
    NativeFileSystem.trash(&path).unwrap();
}
