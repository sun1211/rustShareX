//! Delete from a toast and "Delete file" of the task list put the file in the user's Trash on the real macOS disk.
//!
//! Spec (original ShareX, `git show 6f1119d1:docs/reseach/shareX_old/<path>`): `ShareX/Presentation/Notification/
//! NotificationWindow.cs` (`ToastClickAction.DeleteFile`: the question, then `FileHelpers.DeleteFile(path, true)`),
//! `ShareX/UploadInfoManager.cs` (`DeleteFiles`: `FileHelpers.DeleteFile(filePath, true)`) and
//! `ShareX.HelpersLib/Helpers/FileHelpers.cs` (`true` is `RecycleOption.SendToRecycleBin`; a missing file is not an
//! error). `$TS` deletes for good (`services.fs.rm`): a deliberate deviation that is not followed.
//!
//! Real here: the real tasks feature commands (`toast.delete_file`, `tasks.action` `delete-file`) over the real
//! `NativeFileSystem` and the user's real `~/.Trash`. Nothing is faked. Every file has a name no other run uses, and the
//! only things removed afterwards are that file and that one Trash entry (by its exact name).
//!
//! Covers: [F-TASK-24] [F-TASK-25] [FS-16-01] [FS-16-05]
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use sx_contracts::origin::Origin;
use sx_feature_tasks::{StepCx, StepExecutor, StepReport, StepSpec, Tasks, TasksState};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::fake::FakeClock;
use sx_platform::native::shell::files::NativeFileSystem;

/// 2023-11-14T22:13:20Z.
const T0: u64 = 1_700_000_000_000;

/// A file the test owns: its place in a private folder of the OS temp dir, its exact name, and the cleanup of both the
/// file and the one Trash entry it may have become.
struct Owned {
    folder: PathBuf,
    path: PathBuf,
    name: String,
    content: String,
}

impl Owned {
    /// Creates `<temp>/<unique folder>/<unique name>.txt` with a content of its own.
    fn new(tag: &str) -> Self {
        // A name no other run, test or user file has: process id and clock to the nanosecond
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let name = format!("sx-trash-test-{}-{nanos}-{tag}.txt", std::process::id());
        let folder = std::env::temp_dir().join(format!("sx-trash-test-{}-{nanos}-{tag}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(&name);
        let content = format!("content of {name}");
        std::fs::write(&path, &content).unwrap();
        Self {
            folder,
            path,
            name,
            content,
        }
    }

    /// Where macOS puts this file when it goes to the Trash (the name is unique, so it is never renamed).
    fn trash_entry(&self) -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap())
            .join(".Trash")
            .join(&self.name)
    }

    /// The path as the commands take it.
    fn path_text(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        // The folder may have been made read-only by the test: give the owner its rights back before removing it
        let _ = std::fs::set_permissions(&self.folder, std::fs::Permissions::from_mode(0o755));
        let _ = std::fs::remove_dir_all(&self.folder);
        // Only the Trash entry this test's file became, found by its exact unique name
        let _ = std::fs::remove_file(self.trash_entry());
    }
}

/// A step whose task ends with `file` as its saved file (what a finished task looks like in the list).
struct SavedFile(String);

impl StepExecutor for SavedFile {
    fn run(&self, _step: &StepSpec, _cx: &StepCx) -> StepReport {
        let mut report = StepReport::done();
        report.patch.file_path = Some(self.0.clone());
        report
    }
}

/// The real tasks feature over the real file system; `file` is the saved file of the task `finished_task` adds.
fn kernel(file: &str) -> TestKernel {
    let mut p = fake_platform();
    // The one real thing: the disk the commands delete from
    p.fs = Arc::new(NativeFileSystem);
    let tasks = Tasks::new(&p, Arc::new(FakeClock::new(T0, 0)));
    tasks
        .registry()
        .register("saved", Arc::new(SavedFile(file.to_owned())))
        .unwrap();
    TestKernel::with(KernelBuilder::new().add(tasks))
        .platform(p)
        .start()
        .unwrap()
}

/// The toast's delete button after the user said yes; returns the ids of the commands the effects posted back.
fn toast_delete(k: &mut TestKernel, file: &str) -> Vec<String> {
    k.dispatch_as(
        Origin::Ui,
        "toast.delete_file",
        json!({ "filePath": file, "url": null }),
    )
    .unwrap();
    k.settle().unwrap().into_iter().map(|p| p.id).collect()
}

/// Adds a finished task of the registered saved file; returns its id.
fn finished_task(k: &mut TestKernel) -> u64 {
    k.dispatch_as(
        Origin::Control,
        "tasks.add",
        json!({ "plan": { "fixed": [{ "kind": "saved" }] }, "fileName": "x.txt" }),
    )
    .unwrap();
    k.settle().unwrap();
    k.view()
        .get::<TasksState>()
        .unwrap()
        .queue
        .records
        .last()
        .unwrap()
        .id
        .0
}

/// Covers: [F-TASK-24] [FS-16-01]
/// Original: `NotificationWindow` DeleteFile after Yes: `FileHelpers.DeleteFile(path, true)` = the Recycle Bin.
#[test]
fn toast_delete_file_moves_the_file_into_the_users_trash() {
    let file = Owned::new("toast");
    let mut k = kernel(&file.path_text());
    let commands = toast_delete(&mut k, &file.path_text());
    // 1. The file is no longer at its place
    assert!(
        !file.path.exists(),
        "the file is still at {}",
        file.path.display()
    );
    // 2. It is in the Trash, whole (it was moved, not deleted and not emptied)
    assert_eq!(
        std::fs::read_to_string(file.trash_entry()).ok(),
        Some(file.content.clone()),
        "no Trash entry {}",
        file.trash_entry().display()
    );
    // 3. Nothing went wrong, so nobody is told of a failure
    assert!(
        !commands.iter().any(|c| c == "notifications.show_tip"),
        "{commands:?}"
    );
}

/// Covers: [F-TASK-25] [FS-16-05]
/// Original: `UploadInfoManager.DeleteFiles`: `FileHelpers.DeleteFile(filePath, true)`; the user's yes comes first.
#[test]
fn the_task_list_delete_file_moves_the_file_into_the_trash_only_after_the_yes() {
    let file = Owned::new("list");
    let mut k = kernel(&file.path_text());
    let task = finished_task(&mut k);
    let act = |k: &mut TestKernel, confirmed: bool| -> Value {
        let out = k
            .dispatch_as(
                Origin::Ui,
                "tasks.action",
                json!({ "action": "delete-file", "ids": [task], "confirmed": confirmed }),
            )
            .unwrap()
            .output;
        k.settle().unwrap();
        out
    };
    // 1. Without the yes the file stays and the Trash is untouched
    assert_eq!(act(&mut k, false)["reason"], "cancelled");
    assert!(file.path.exists());
    assert!(!file.trash_entry().exists());
    // 2. With the yes it leaves its place and is in the Trash
    assert_eq!(act(&mut k, true)["done"], true);
    assert!(
        !file.path.exists(),
        "the file is still at {}",
        file.path.display()
    );
    assert_eq!(
        std::fs::read_to_string(file.trash_entry()).ok(),
        Some(file.content.clone()),
        "no Trash entry {}",
        file.trash_entry().display()
    );
}

/// Covers: [F-TASK-24] [FS-16-01]
/// Original: `FileHelpers.DeleteFile` returns false for a path that does not exist; nothing is shown.
#[test]
fn a_file_that_is_already_gone_is_not_an_error() {
    let file = Owned::new("gone");
    // The user removed it by hand before clicking Delete
    std::fs::remove_file(&file.path).unwrap();
    let mut k = kernel(&file.path_text());
    let commands = toast_delete(&mut k, &file.path_text());
    // Nothing is in the Trash under this name and nobody is told of a failure
    assert!(!file.trash_entry().exists());
    assert!(
        !commands.iter().any(|c| c == "notifications.show_tip"),
        "{commands:?}"
    );
}

/// Covers: [F-TASK-24] [FS-16-01]
/// Convention §11.4 (never lose a file): when the OS cannot move the file (its folder is read-only) it stays where it
/// is, is not deleted by another route, and the user is told with an informational tip.
#[test]
fn a_file_the_os_cannot_move_stays_and_the_user_is_told() {
    let file = Owned::new("locked");
    // 1. A folder that does not allow removing its entries: neither the Trash move nor a permanent delete can succeed,
    //    so a permanent delete as a fallback could not be seen here; the file must simply still be there
    std::fs::set_permissions(&file.folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    let mut k = kernel(&file.path_text());
    let commands = toast_delete(&mut k, &file.path_text());
    // 2. The file is where it was, with its content, and is not in the Trash
    assert_eq!(
        std::fs::read_to_string(&file.path).ok(),
        Some(file.content.clone())
    );
    assert!(!file.trash_entry().exists());
    // 3. The failure reached the user
    assert!(
        commands.iter().any(|c| c == "notifications.show_tip"),
        "nobody was told: {commands:?}"
    );
}
