//! "Delete" from a toast and "Delete file" of the task list send the file to the Trash, not to nothing.
//!
//! Spec (original ShareX, read with `git show 6f1119d1:docs/reseach/shareX_old/<path>`):
//! - `ShareX/Presentation/Notification/NotificationWindow.cs`, `ToastClickAction.DeleteFile`: "Do you really want to
//!   delete this file?", then `FileHelpers.DeleteFile(config.FilePath, true)`;
//! - `ShareX/UploadInfoManager.cs` `DeleteFiles`: `FileHelpers.DeleteFile(filePath, true)` for each selected task;
//! - `ShareX.HelpersLib/Helpers/FileHelpers.cs` `DeleteFile(path, sendToRecycleBin)`: `true` is
//!   `FileSystem.DeleteFile(.., RecycleOption.SendToRecycleBin)`; a path that does not exist is `false`, not a failure.
//! - The `$TS` app deletes for good (`services.fs.rm`): a deliberate deviation that is not followed.
//!
//! Interface under test: `FileSystem::trash(&self, path) -> PlatformResult<()>` ("moves a file to the OS trash; a
//! missing path is not an error; never deletes for good") and the fake's `MemoryFileSystem::trashed()` (the paths moved
//! to its fake trash, which also leaves them out of the fake tree). The real Trash on macOS is proven by
//! `apps/desktop/tests/trash_delete.rs`; here the file system is the in-memory one, wrapped only to refuse the Trash
//! and to see a permanent delete (the unit under test is the tasks feature, never the file system).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use sx_contracts::origin::Origin;
use sx_feature_tasks::{StepCx, StepExecutor, StepReport, StepSpec, Tasks, TasksState};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{Dispatch, KernelBuilder};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{FakeClock, MemoryFileSystem};
use sx_platform::fs::{DirEntry, FileStat, FileSystem};

/// 2023-11-14T22:13:20Z.
const T0: u64 = 1_700_000_000_000;

/// The in-memory file system seen from the feature: it can refuse the Trash and it remembers permanent deletes.
struct SpyFs {
    inner: MemoryFileSystem,
    /// True: `trash` fails like a volume without a Trash or a file without the permission.
    refuse_trash: bool,
    /// Every path `delete` (the permanent one) was asked to remove.
    deletes: Arc<Mutex<Vec<PathBuf>>>,
}

impl FileSystem for SpyFs {
    fn read(&self, path: &Path) -> PlatformResult<Vec<u8>> {
        self.inner.read(path)
    }
    fn write_atomic(&self, path: &Path, bytes: &[u8], keep_backup: bool) -> PlatformResult<()> {
        self.inner.write_atomic(path, bytes, keep_backup)
    }
    fn write_if_absent(&self, path: &Path, bytes: &[u8]) -> PlatformResult<bool> {
        self.inner.write_if_absent(path, bytes)
    }
    fn append(&self, path: &Path, bytes: &[u8]) -> PlatformResult<()> {
        self.inner.append(path, bytes)
    }
    fn copy(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        self.inner.copy(from, to)
    }
    fn list(&self, path: &Path) -> PlatformResult<Vec<DirEntry>> {
        self.inner.list(path)
    }
    fn stat(&self, path: &Path) -> PlatformResult<FileStat> {
        self.inner.stat(path)
    }
    fn rename(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        self.inner.rename(from, to)
    }
    fn delete(&self, path: &Path) -> PlatformResult<()> {
        // A permanent delete is recorded, then done: the test decides afterwards whether it was allowed
        self.deletes.lock().unwrap().push(path.to_path_buf());
        self.inner.delete(path)
    }
    fn trash(&self, path: &Path) -> PlatformResult<()> {
        // A refused Trash leaves the file exactly where it is
        if self.refuse_trash {
            return Err(PlatformError::Io("the Trash is not available".into()));
        }
        self.inner.trash(path)
    }
    fn create_dir_all(&self, path: &Path) -> PlatformResult<()> {
        self.inner.create_dir_all(path)
    }
    fn free_space(&self, path: &Path) -> PlatformResult<u64> {
        self.inner.free_space(path)
    }
}

/// A step whose task ends with a saved file at `/s/a.png` (what a finished capture task looks like in the list).
struct SavedFile;

impl StepExecutor for SavedFile {
    fn run(&self, _step: &StepSpec, _cx: &StepCx) -> StepReport {
        let mut report = StepReport::done();
        report.patch.file_path = Some("/s/a.png".to_owned());
        report
    }
}

/// The kernel with the real tasks feature over the spy file system.
struct Rig {
    k: TestKernel,
    fs: MemoryFileSystem,
    deletes: Arc<Mutex<Vec<PathBuf>>>,
}

/// Builds the rig; `refuse_trash` makes the Trash fail. `/s/a.png` ("A") and `/s/keep.png` ("K") exist.
fn rig(refuse_trash: bool) -> Rig {
    // 1. The platform of the fakes, with two files on the in-memory disk
    let mut p = fake_platform();
    let fs = MemoryFileSystem::new();
    fs.seed(Path::new("/s/a.png"), b"A");
    fs.seed(Path::new("/s/keep.png"), b"K");
    // 2. The feature sees that disk through the spy, which shares the disk and the delete log with the test
    let deletes = Arc::new(Mutex::new(Vec::new()));
    p.fs = Arc::new(SpyFs {
        inner: fs.clone(),
        refuse_trash,
        deletes: Arc::clone(&deletes),
    });
    // 3. The real tasks feature, with the step that gives a task its saved file
    let tasks = Tasks::new(&p, Arc::new(FakeClock::new(T0, 0)));
    tasks.registry().register("saved", Arc::new(SavedFile)).unwrap();
    let k = TestKernel::with(KernelBuilder::new().add(tasks))
        .platform(p)
        .start()
        .unwrap();
    Rig { k, fs, deletes }
}

impl Rig {
    /// Adds a finished task of the saved file `/s/a.png`; returns its id.
    fn finished_task(&mut self) -> u64 {
        self.k
            .dispatch_as(
                Origin::Control,
                "tasks.add",
                json!({ "plan": { "fixed": [{ "kind": "saved" }] }, "fileName": "a.png" }),
            )
            .unwrap();
        self.k.settle().unwrap();
        self.k
            .view()
            .get::<TasksState>()
            .unwrap()
            .queue
            .records
            .last()
            .unwrap()
            .id
            .0
    }

    /// The toast's delete button, after the user said yes: the command the notifications feature enqueues.
    fn toast_delete(&mut self, file: &str) -> (Dispatch, Vec<String>) {
        let done = self
            .k
            .dispatch_as(
                Origin::Ui,
                "toast.delete_file",
                json!({ "filePath": file, "url": null }),
            )
            .unwrap();
        (done, self.settled_commands())
    }

    /// The task list's "Delete file"; `confirmed` is the user's answer to the question.
    fn list_delete(&mut self, task: u64, confirmed: bool) -> (Value, Vec<String>) {
        let out = self
            .k
            .dispatch_as(
                Origin::Ui,
                "tasks.action",
                json!({ "action": "delete-file", "ids": [task], "confirmed": confirmed }),
            )
            .unwrap()
            .output;
        (out, self.settled_commands())
    }

    /// Runs the effects and the commands they post back; returns the ids of those commands, in order.
    fn settled_commands(&mut self) -> Vec<String> {
        self.k.settle().unwrap().into_iter().map(|p| p.id).collect()
    }

    /// The permanent deletes the feature asked of the file system.
    fn permanent_deletes(&self) -> Vec<PathBuf> {
        self.deletes.lock().unwrap().clone()
    }

    /// Whether `commands` hold the notice that tells the user something went wrong.
    fn told_the_user(commands: &[String]) -> bool {
        commands.iter().any(|id| id == "notifications.show_tip")
    }
}

/// Covers: [F-TASK-24] [FS-16-01]
/// Original: `NotificationWindow` DeleteFile, after Yes: `FileHelpers.DeleteFile(path, true)` (Recycle Bin).
#[test]
fn toast_delete_file_sends_the_file_to_the_trash_and_never_deletes_it_for_good() {
    let mut r = rig(false);
    let (_, commands) = r.toast_delete("/s/a.png");
    // 1. The file left its place and is in the Trash, and only that file
    assert!(!r.fs.exists(Path::new("/s/a.png")));
    assert_eq!(r.fs.trashed(), vec![PathBuf::from("/s/a.png")]);
    assert!(r.fs.exists(Path::new("/s/keep.png")));
    // 2. Nothing was deleted for good, and nobody was told of a failure
    assert_eq!(r.permanent_deletes(), Vec::<PathBuf>::new());
    assert!(!Rig::told_the_user(&commands), "{commands:?}");
}

/// Covers: [F-TASK-25] [FS-16-05]
/// Original: `UploadInfoManager.DeleteFiles`: `FileHelpers.DeleteFile(filePath, true)`; `$TS` asks first, no answers keep the file.
#[test]
fn the_task_list_delete_file_sends_the_file_to_the_trash_only_after_the_user_confirmed() {
    let mut r = rig(false);
    let task = r.finished_task();
    // 1. Without the user's yes nothing moves
    let (out, _) = r.list_delete(task, false);
    assert_eq!(out["reason"], "cancelled");
    assert!(r.fs.exists(Path::new("/s/a.png")));
    assert_eq!(r.fs.trashed(), Vec::<PathBuf>::new());
    // 2. After the yes the file is in the Trash, not deleted for good
    let (out, commands) = r.list_delete(task, true);
    assert_eq!(out["done"], true);
    assert!(!r.fs.exists(Path::new("/s/a.png")));
    assert_eq!(r.fs.trashed(), vec![PathBuf::from("/s/a.png")]);
    assert_eq!(r.permanent_deletes(), Vec::<PathBuf>::new());
    assert!(!Rig::told_the_user(&commands), "{commands:?}");
    // 3. The other file is untouched
    assert!(r.fs.exists(Path::new("/s/keep.png")));
}

/// Covers: [F-TASK-24] [FS-16-01]
/// Original: `FileHelpers.DeleteFile` answers false for a path that does not exist and shows nothing.
#[test]
fn a_file_that_is_already_gone_is_not_an_error_and_nothing_is_trashed() {
    let mut r = rig(false);
    // 1. The toast's file was removed by hand before the click; the command still succeeds (`toast_delete` unwraps it)
    let (_, commands) = r.toast_delete("/s/gone.png");
    // 2. Nothing is trashed or deleted, and nobody is told of a failure
    assert_eq!(r.fs.trashed(), Vec::<PathBuf>::new());
    assert_eq!(r.permanent_deletes(), Vec::<PathBuf>::new());
    assert!(!Rig::told_the_user(&commands), "{commands:?}");
    // 3. The other files are untouched
    assert!(r.fs.exists(Path::new("/s/a.png")) && r.fs.exists(Path::new("/s/keep.png")));
}

/// Covers: [F-TASK-24] [F-TASK-25] [FS-16-01] [FS-16-05]
/// Convention §11.4 (never lose a file): a Trash that refuses must not turn into a permanent delete, and the failure is
/// not swallowed: the user is told with an informational tip (as `update` does with `notifications.show_tip`).
#[test]
fn when_the_trash_refuses_the_file_stays_and_the_user_is_told() {
    // Both entry points, each on a fresh rig
    for from_toast in [true, false] {
        let mut r = rig(true);
        // The same refusal from the toast's button and from the task list's menu
        let commands = if from_toast {
            r.toast_delete("/s/a.png").1
        } else {
            let task = r.finished_task();
            r.list_delete(task, true).1
        };
        // 1. The file is exactly where it was, with its bytes
        assert_eq!(
            r.fs.read(Path::new("/s/a.png")).unwrap(),
            b"A".to_vec(),
            "from_toast={from_toast}"
        );
        // 2. Nothing is in the Trash and nothing was deleted for good: no fallback
        assert_eq!(r.fs.trashed(), Vec::<PathBuf>::new(), "from_toast={from_toast}");
        assert_eq!(
            r.permanent_deletes(),
            Vec::<PathBuf>::new(),
            "from_toast={from_toast}"
        );
        // 3. The failure reached the user
        assert!(
            Rig::told_the_user(&commands),
            "from_toast={from_toast}: {commands:?}"
        );
    }
}
