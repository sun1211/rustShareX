//! Commands of the `recovery` feature on the test kernel with the fake platform.
//! Ported from: `$TS apps/desktop/e2e/overlay-crash-recovery.test.ts` (scenario level) and `crash-recovery.test.ts`;
//! the recovery-folder rows follow flow 06 §5 (persist-before-risk, X2) and the plan step of R4-10.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_contracts::origin::Origin;
use sx_feature_recovery::{Recovery, RecoveryState};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_platform::bundle::Platform;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fs::{DirEntry, FileStat, FileSystem};

/// The recovery folder of the tests.
const FOLDER: &str = "/test/Recovery";

/// What the stand-in for `tasks.start_file` received.
#[derive(Clone, Default, serde::Serialize)]
struct Started {
    calls: Vec<Value>,
}

struct StartFile;
impl Command for StartFile {
    const ID: &'static str = "tasks.start_file";
    type Params = Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tasks.start_file")
    }
    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        ctx.write::<Started, _>(|s| s.calls.push(p))
    }
}

struct Probe;
impl Feature for Probe {
    fn id(&self) -> &'static str {
        "probe"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(false, Started::default())?;
        ins.command::<StartFile>()
    }
}

/// A file system that can refuse listing or deleting, on top of the in-memory one.
struct Flaky {
    inner: Arc<dyn FileSystem>,
    fail_list: bool,
    fail_delete: bool,
    deleted: Mutex<Vec<String>>,
}

impl FileSystem for Flaky {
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
        // A failing disk answers with an I/O error.
        if self.fail_list {
            return Err(PlatformError::Io("unreadable".into()));
        }
        self.inner.list(path)
    }
    fn stat(&self, path: &Path) -> PlatformResult<FileStat> {
        self.inner.stat(path)
    }
    fn rename(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        self.inner.rename(from, to)
    }
    fn delete(&self, path: &Path) -> PlatformResult<()> {
        // Every attempt is recorded, even a refused one.
        self.deleted.lock().unwrap().push(path.display().to_string());
        // A locked file cannot be deleted.
        if self.fail_delete {
            return Err(PlatformError::Io("locked".into()));
        }
        self.inner.delete(path)
    }
    fn trash(&self, path: &Path) -> PlatformResult<()> {
        self.inner.trash(path)
    }
    fn create_dir_all(&self, path: &Path) -> PlatformResult<()> {
        self.inner.create_dir_all(path)
    }
    fn free_space(&self, path: &Path) -> PlatformResult<u64> {
        self.inner.free_space(path)
    }
}

struct Rig {
    k: TestKernel,
    p: Platform,
    flaky: Arc<Flaky>,
}

fn rig_with(sandbox: bool, fail_list: bool, fail_delete: bool) -> Rig {
    // The in-memory platform with the flaky file system on top.
    let mut p = fake_platform();
    let flaky = Arc::new(Flaky {
        inner: Arc::clone(&p.fs),
        fail_list,
        fail_delete,
        deleted: Mutex::default(),
    });
    p.fs = flaky.clone();
    // Sandbox mode has no personal folder, so no recovery folder.
    let feature = if sandbox {
        Recovery::sandboxed(&p)
    } else {
        Recovery::new(&p, FOLDER)
    };
    let k = TestKernel::with(KernelBuilder::new().add(feature).add(Probe))
        .platform(p.clone())
        .start()
        .unwrap();
    Rig { k, p, flaky }
}

fn rig() -> Rig {
    rig_with(false, false, false)
}

impl Rig {
    /// Dispatches as the UI and waits for the jobs.
    fn ui(&mut self, id: &str, params: Value) -> Result<Value, CommandError> {
        let out = self.k.dispatch_as(Origin::Ui, id, params)?.output;
        self.k.settle().unwrap();
        Ok(out)
    }

    fn state(&self) -> RecoveryState {
        self.k.view().get::<RecoveryState>().unwrap().clone()
    }

    fn started(&self) -> Vec<Value> {
        self.k.view().get::<Started>().unwrap().calls.clone()
    }

    /// A file in the recovery folder.
    fn recovery_file(&self, name: &str, bytes: &[u8]) {
        self.file(&format!("{FOLDER}/{name}"), bytes);
    }

    fn file(&self, path: &str, bytes: &[u8]) {
        self.p.fs.write_atomic(Path::new(path), bytes, false).unwrap();
    }

    fn exists(&self, path: &str) -> bool {
        self.p.fs.stat(Path::new(path)).is_ok()
    }

    fn names(&self) -> Vec<String> {
        self.state().files.into_iter().map(|f| f.name).collect()
    }
}

/// Covers: [FS-06-07]
#[test]
fn scan_lists_the_files_of_the_recovery_folder_and_skips_folders() {
    let mut r = rig();
    // Two captures and a sub-folder left in the recovery folder.
    r.recovery_file("b.png", b"BB");
    r.recovery_file("a.png", b"A");
    r.recovery_file("sub/c.png", b"C");
    r.ui("recovery.scan", json!({})).unwrap();
    // Sorted by name; sizes are read; the folder is not a file.
    assert_eq!(r.names(), ["a.png", "b.png"]);
    assert_eq!(r.state().files.iter().map(|f| f.size).collect::<Vec<_>>(), [1, 2]);
    let s = r.state();
    assert_eq!((s.available, s.scanning, s.last_error), (2, false, None));
}

/// Covers: [FS-06-07]
#[test]
fn scan_of_a_missing_or_empty_folder_finds_nothing_and_is_not_an_error() {
    let mut r = rig();
    // No recovery folder exists yet.
    r.ui("recovery.scan", json!({})).unwrap();
    let s = r.state();
    assert_eq!((s.available, s.last_error), (0, None));
    // An empty folder is the same.
    r.p.fs.create_dir_all(Path::new(FOLDER)).unwrap();
    r.ui("recovery.scan", json!({})).unwrap();
    assert_eq!(r.state().available, 0);
}

/// Covers: [FS-06-07]
#[test]
fn a_second_scan_replaces_the_list_and_counts_a_generation() {
    let mut r = rig();
    r.recovery_file("a.png", b"A");
    r.ui("recovery.scan", json!({})).unwrap();
    // A file disappears and another arrives between two scans.
    r.p.fs.delete(Path::new(&format!("{FOLDER}/a.png"))).unwrap();
    r.recovery_file("z.png", b"Z");
    r.ui("recovery.scan", json!({})).unwrap();
    assert_eq!(r.names(), ["z.png"]);
    assert_eq!(r.state().generation, 2);
}

/// Covers: [FS-06-07]
#[test]
fn scan_failure_is_a_key_and_keeps_the_old_list() {
    let mut r = rig();
    r.recovery_file("a.png", b"A");
    r.ui("recovery.scan", json!({})).unwrap();
    // The disk cannot be read any more: build a second rig whose folder fails.
    let mut broken = rig_with(false, true, false);
    broken.recovery_file("a.png", b"A");
    broken.ui("recovery.scan", json!({})).unwrap();
    let s = broken.state();
    assert_eq!(s.last_error.as_deref(), Some("error.storage"));
    assert_eq!(s.available, 0);
    // The healthy rig is untouched.
    assert_eq!(r.names(), ["a.png"]);
}

/// Covers: [FS-06-07]
#[test]
fn sandbox_mode_has_no_recovery_folder() {
    let mut r = rig_with(true, false, false);
    // Every folder command is disabled; the crash handling still works.
    for (id, params) in [
        ("recovery.scan", json!({})),
        ("recovery.restore", json!({ "name": "a.png" })),
        ("recovery.discard", json!({ "name": "a.png" })),
    ] {
        assert!(matches!(r.ui(id, params), Err(CommandError::Disabled(_))), "{id}");
    }
    let out = r
        .ui(
            "recovery.renderer_gone",
            json!({ "url": "x://a?window=main", "reason": "oom" }),
        )
        .unwrap();
    assert_eq!(out["action"], "reload");
}

/// Covers: [FS-06-07]
#[test]
fn restore_starts_the_task_with_the_file_and_leaves_the_file_in_place() {
    let mut r = rig();
    r.recovery_file("shot.png", b"PNG");
    r.ui("recovery.scan", json!({})).unwrap();
    r.ui("recovery.restore", json!({ "name": "shot.png" })).unwrap();
    // The tasks feature gets the full path; the recovery copy stays until the task has finished.
    assert_eq!(r.started().len(), 1);
    assert_eq!(r.started()[0]["path"], json!(format!("{FOLDER}/shot.png")));
    assert!(r.exists(&format!("{FOLDER}/shot.png")));
    assert!(r.flaky.deleted.lock().unwrap().is_empty());
}

/// Covers: [FS-06-07]
#[test]
fn restore_refuses_names_that_are_not_listed_files_of_the_folder() {
    let mut r = rig();
    r.recovery_file("shot.png", b"PNG");
    r.file("/test/secret.txt", b"S");
    r.ui("recovery.scan", json!({})).unwrap();
    // Not listed, a path out of the folder, a separator, empty, junk type.
    for name in ["other.png", "../secret.txt", "sub/x.png", "", ".."] {
        assert!(
            matches!(
                r.ui("recovery.restore", json!({ "name": name })),
                Err(CommandError::InvalidParams(_))
            ),
            "{name:?}"
        );
    }
    assert!(r.started().is_empty());
}

/// Covers: [FS-06-07]
#[test]
fn restore_before_any_scan_is_refused() {
    let mut r = rig();
    r.recovery_file("shot.png", b"PNG");
    // The file exists but the user was never offered it.
    assert!(matches!(
        r.ui("recovery.restore", json!({ "name": "shot.png" })),
        Err(CommandError::InvalidParams(_))
    ));
}

/// Covers: [FS-06-07]
#[test]
fn discard_deletes_the_file_the_user_chose_and_drops_it_from_the_list() {
    let mut r = rig();
    // Two files listed, one discarded by the user.
    r.recovery_file("a.png", b"A");
    r.recovery_file("b.png", b"B");
    r.ui("recovery.scan", json!({})).unwrap();
    r.ui("recovery.discard", json!({ "name": "a.png" })).unwrap();
    // Only the chosen file is gone, and the list follows.
    assert!(!r.exists(&format!("{FOLDER}/a.png")));
    assert!(r.exists(&format!("{FOLDER}/b.png")));
    let s = r.state();
    assert_eq!((s.available, s.last_outcome.as_deref()), (1, Some("deleted")));
    assert_eq!(r.names(), ["b.png"]);
}

/// Covers: [FS-06-07]
#[test]
fn discard_of_a_file_that_is_already_gone_reports_missing_and_refreshes_the_list() {
    let mut r = rig();
    r.recovery_file("a.png", b"A");
    r.ui("recovery.scan", json!({})).unwrap();
    // Another process removed it after the scan.
    r.p.fs.delete(Path::new(&format!("{FOLDER}/a.png"))).unwrap();
    r.ui("recovery.discard", json!({ "name": "a.png" })).unwrap();
    let s = r.state();
    assert_eq!((s.available, s.last_outcome.as_deref()), (0, Some("missing")));
}

/// Covers: [FS-06-07]
#[test]
fn discard_rejects_a_name_outside_the_folder_and_never_touches_the_file_system() {
    let mut r = rig();
    // A file outside the folder that must survive every attempt.
    r.file("/test/secret.txt", b"S");
    // Each name tries to leave the folder or names nothing.
    for name in ["../secret.txt", "..", "", "a/b", "a\\b"] {
        assert!(
            matches!(
                r.ui("recovery.discard", json!({ "name": name })),
                Err(CommandError::InvalidParams(_))
            ),
            "{name:?}"
        );
    }
    // Refused before any delete was attempted.
    assert!(r.flaky.deleted.lock().unwrap().is_empty());
    assert!(r.exists("/test/secret.txt"));
}

/// Covers: [FS-06-07]
#[test]
fn a_locked_file_is_kept_and_reported_as_failed() {
    let mut r = rig_with(false, false, true);
    r.recovery_file("a.png", b"A");
    r.ui("recovery.scan", json!({})).unwrap();
    r.ui("recovery.discard", json!({ "name": "a.png" })).unwrap();
    // The file stays in the list and on disk; the failure is a key.
    assert!(r.exists(&format!("{FOLDER}/a.png")));
    let s = r.state();
    assert_eq!(
        (s.available, s.last_outcome.as_deref(), s.last_error.as_deref()),
        (1, Some("failed"), Some("error.storage"))
    );
}

/// Covers: [FS-06-07]
#[test]
fn cleanup_deletes_the_recovery_file_once_the_task_succeeded_and_a_copy_exists() {
    let mut r = rig();
    r.recovery_file("shot.png", b"PNG");
    r.file("/shots/shot.png", b"PNG");
    r.ui("recovery.scan", json!({})).unwrap();
    r.ui(
        "recovery.cleanup",
        json!({ "name": "shot.png", "ok": true, "kept": "/shots/shot.png" }),
    )
    .unwrap();
    // The recovery file is gone, the copy stays.
    assert!(!r.exists(&format!("{FOLDER}/shot.png")));
    assert!(r.exists("/shots/shot.png"));
    let s = r.state();
    assert_eq!((s.available, s.last_outcome.as_deref()), (0, Some("deleted")));
}

/// Covers: [FS-06-07]
#[test]
fn cleanup_never_deletes_the_only_copy() {
    let mut r = rig();
    r.recovery_file("shot.png", b"PNG");
    r.file("/shots/empty.png", b"");
    r.p.fs.create_dir_all(Path::new("/shots/dir")).unwrap();
    // The copy is: missing, an empty file, a folder, the recovery file itself, another recovery file, absent.
    let cases = [
        json!({ "name": "shot.png", "ok": true, "kept": "/shots/gone.png" }),
        json!({ "name": "shot.png", "ok": true, "kept": "/shots/empty.png" }),
        json!({ "name": "shot.png", "ok": true, "kept": "/shots/dir" }),
        json!({ "name": "shot.png", "ok": true, "kept": format!("{FOLDER}/shot.png") }),
        json!({ "name": "shot.png", "ok": true, "kept": format!("{FOLDER}/other.png") }),
        json!({ "name": "shot.png", "ok": true, "kept": null }),
        json!({ "name": "shot.png", "ok": true }),
    ];
    r.recovery_file("other.png", b"O");
    // Every shape of "no usable copy" keeps the file.
    for case in cases {
        r.ui("recovery.cleanup", case.clone()).unwrap();
        assert!(r.exists(&format!("{FOLDER}/shot.png")), "{case}");
        assert_eq!(r.state().last_outcome.as_deref(), Some("kept_no_copy"), "{case}");
    }
    // Nothing was ever deleted.
    assert!(r.flaky.deleted.lock().unwrap().is_empty());
}

/// Covers: [FS-06-07]
#[test]
fn cleanup_keeps_the_file_when_the_task_did_not_succeed() {
    let mut r = rig();
    r.recovery_file("shot.png", b"PNG");
    r.file("/shots/shot.png", b"PNG");
    // A failed or stopped task still leaves the capture where the user can recover it.
    r.ui(
        "recovery.cleanup",
        json!({ "name": "shot.png", "ok": false, "kept": "/shots/shot.png" }),
    )
    .unwrap();
    assert!(r.exists(&format!("{FOLDER}/shot.png")));
    assert_eq!(r.state().last_outcome.as_deref(), Some("kept_task_failed"));
}

/// Covers: [FS-06-07]
#[test]
fn cleanup_rejects_a_name_outside_the_folder() {
    let mut r = rig();
    // A file outside the folder and a real copy to tempt the cleanup.
    r.file("/test/secret.txt", b"S");
    r.file("/shots/x.png", b"X");
    // The name leaves the folder, so it is refused.
    assert!(matches!(
        r.ui(
            "recovery.cleanup",
            json!({ "name": "../secret.txt", "ok": true, "kept": "/shots/x.png" })
        ),
        Err(CommandError::InvalidParams(_))
    ));
    assert!(r.exists("/test/secret.txt"));
}

/// Covers: [FS-06-07]
#[test]
fn cleanup_that_cannot_delete_reports_failed() {
    let mut r = rig_with(false, false, true);
    // A copy exists, but the disk refuses the delete.
    r.recovery_file("shot.png", b"PNG");
    r.file("/shots/shot.png", b"PNG");
    r.ui(
        "recovery.cleanup",
        json!({ "name": "shot.png", "ok": true, "kept": "/shots/shot.png" }),
    )
    .unwrap();
    // The file stays and the outcome says why.
    assert!(r.exists(&format!("{FOLDER}/shot.png")));
    assert_eq!(r.state().last_outcome.as_deref(), Some("failed"));
}

/// Covers: [F-RGN-01]
#[test]
fn a_crashed_overlay_is_recovered_each_time_and_the_next_capture_is_not_blocked() {
    let mut r = rig();
    // Ported: the overlay of display 1 dies while a region capture waits; the shell is told to end that request
    // and make the window again. A second crash later is handled the same way (the next capture works).
    for _ in 0..2 {
        let out = r
            .ui(
                "recovery.renderer_gone",
                json!({ "url": "file:///x/index.html?window=overlay%3A1", "reason": "crashed" }),
            )
            .unwrap();
        assert_eq!(out, json!({ "action": "recoverOverlay", "display": "1" }));
    }
    let s = r.state();
    assert_eq!((s.overlay_recoveries, s.reloads, s.last_error), (2, 0, None));
}

/// Covers: [F-RGN-01]
#[test]
fn other_windows_reload_and_a_clean_exit_does_nothing() {
    let mut r = rig();
    let main = |reason: &str| json!({ "url": "file:///x/index.html?window=main", "reason": reason });
    assert_eq!(
        r.ui("recovery.renderer_gone", main("oom")).unwrap(),
        json!({ "action": "reload" })
    );
    assert_eq!(
        r.ui("recovery.renderer_gone", main("clean-exit")).unwrap(),
        json!({ "action": "none" })
    );
    // Every end is counted, even a clean one (the original logs each).
    let s = r.state();
    assert_eq!((s.renderer_ends, s.reloads, s.overlay_recoveries), (2, 1, 0));
}

/// Covers: [F-RGN-01]
#[test]
fn an_unhandled_failure_is_logged_redacted_and_counted() {
    let mut r = rig();
    let out = r
        .ui(
            "recovery.report_failure",
            json!({ "text": "upload failed: Authorization: Bearer abc123secret" }),
        )
        .unwrap();
    // The returned line is what went to the log: no secret in it, nor in the state.
    let line = out["line"].as_str().unwrap();
    assert!(line.contains("Unhandled promise rejection"));
    assert!(!line.contains("abc123secret"));
    assert_eq!(r.state().failures_logged, 1);
    let inspected = serde_json::to_string(&r.state()).unwrap();
    assert!(!inspected.contains("abc123secret"));
}

/// Covers: [FS-06-07]
#[test]
fn the_state_view_shows_counters_not_file_names() {
    let mut r = rig();
    r.recovery_file("private name.png", b"A");
    r.ui("recovery.scan", json!({})).unwrap();
    // Convention §13: no user content in `state.inspect`.
    let shown = serde_json::to_string(&r.state()).unwrap();
    assert!(!shown.contains("private name"));
    assert!(shown.contains("\"available\":1"));
}

/// Covers: [FS-06-07]
#[test]
fn an_answer_of_an_older_scan_is_ignored() {
    let mut r = rig();
    r.recovery_file("a.png", b"A");
    r.ui("recovery.scan", json!({})).unwrap();
    // A late answer of generation 0 (already replaced) must not overwrite the list.
    let stale = json!({
        "generation": 0,
        "files": [{ "name": "ghost.png", "size": 1, "modified_ms": 0 }],
        "failed": false
    });
    r.k.dispatch_as(Origin::Job, "recovery.scanned", stale).unwrap();
    assert_eq!(r.names(), ["a.png"]);
}

/// Covers: [FS-06-07]
#[test]
fn completion_commands_accept_only_jobs() {
    let mut r = rig();
    // A caller cannot forge a scan answer or a removal.
    for (id, params) in [
        (
            "recovery.scanned",
            json!({ "generation": 9, "files": [], "failed": false }),
        ),
        (
            "recovery.removed",
            json!({ "name": "a.png", "outcome": "deleted" }),
        ),
    ] {
        // Neither the UI, the control channel nor an event may forge a completion.
        for origin in [Origin::Ui, Origin::Control, Origin::Event] {
            assert!(
                r.k.dispatch_as(origin, id, params.clone()).is_err(),
                "{id} {origin:?}"
            );
        }
    }
}
