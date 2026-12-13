//! `FileSystem::trash` on the real macOS disk: the file goes to the user's `~/.Trash`, never away for good.
//!
//! Spec: the trait text `FileSystem::trash(&self, path: &Path) -> PlatformResult<()>` in `crates/platform/src/fs.rs`:
//! "moves a file to the OS trash; a missing path is not an error; never deletes for good". Original:
//! `FileHelpers.DeleteFile(path, sendToRecycleBin: true)` (`FileSystem.DeleteFile(.., RecycleOption.SendToRecycleBin)`).
//! Every file has a name no other run uses; afterwards the test removes only its own file and its one Trash entry,
//! found by that exact name. Run: `cargo test -p sx-platform --features native-shell --test native_trash_macos`.
#![cfg(all(target_os = "macos", feature = "native-shell"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use sx_platform::fs::FileSystem;
use sx_platform::native::shell::files::NativeFileSystem;

/// A file the test owns in a private folder of the OS temp dir, and the cleanup of it and of its Trash entry.
struct Owned {
    folder: PathBuf,
    path: PathBuf,
    name: String,
}

impl Owned {
    /// Creates `<temp>/<unique folder>/<unique name>` holding the text "<name> content".
    fn new(tag: &str) -> Self {
        // A name no other run has: process id and clock to the nanosecond
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let name = format!("sx-trash-contract-{}-{nanos}-{tag}.txt", std::process::id());
        let folder =
            std::env::temp_dir().join(format!("sx-trash-contract-{}-{nanos}-{tag}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(&name);
        std::fs::write(&path, format!("{name} content")).unwrap();
        Self { folder, path, name }
    }

    /// Where macOS puts the file in the Trash (the name is unique, so it is not renamed).
    fn trash_entry(&self) -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap())
            .join(".Trash")
            .join(&self.name)
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        // Rights back first (a test may have locked the folder), then only this test's folder and Trash entry
        let _ = std::fs::set_permissions(&self.folder, std::fs::Permissions::from_mode(0o755));
        let _ = std::fs::remove_dir_all(&self.folder);
        let _ = std::fs::remove_file(self.trash_entry());
    }
}

/// Covers: [F-FILE-CONTRACT] a trashed file leaves its place and is recoverable in the user's Trash with its content
#[test]
fn trash_moves_a_real_file_into_the_users_trash() {
    let file = Owned::new("move");
    NativeFileSystem.trash(&file.path).unwrap();
    // 1. Gone from its place
    assert!(!file.path.exists(), "still at {}", file.path.display());
    // 2. In the Trash under its own name, whole
    assert_eq!(
        std::fs::read_to_string(file.trash_entry()).ok(),
        Some(format!("{} content", file.name)),
        "no Trash entry {}",
        file.trash_entry().display()
    );
}

/// Covers: [F-FILE-CONTRACT] a path that does not exist is not an error and puts nothing in the Trash
#[test]
fn trashing_a_missing_path_is_not_an_error() {
    let file = Owned::new("missing");
    std::fs::remove_file(&file.path).unwrap();
    // 1. The call succeeds, twice (a second call finds the same nothing)
    NativeFileSystem.trash(&file.path).unwrap();
    NativeFileSystem.trash(&file.path).unwrap();
    // 2. Nothing of that name is in the Trash
    assert!(!file.trash_entry().exists());
}

/// Covers: [F-FILE-CONTRACT] a file the OS cannot move stays where it is and the call fails (it never deletes for good)
#[test]
fn a_file_the_os_cannot_move_stays_and_the_call_fails() {
    let file = Owned::new("locked");
    // A folder that does not allow removing its entries: neither a Trash move nor a delete can succeed
    std::fs::set_permissions(&file.folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    let result = NativeFileSystem.trash(&file.path);
    // 1. The failure is reported, not swallowed
    assert!(result.is_err(), "trash of a locked file answered {result:?}");
    // 2. The file is still there, with its content, and is not in the Trash
    assert_eq!(
        std::fs::read_to_string(&file.path).ok(),
        Some(format!("{} content", file.name))
    );
    assert!(!file.trash_entry().exists());
}
