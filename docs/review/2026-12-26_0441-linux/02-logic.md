# T2 · Current logic (Linux)

Commit reviewed: `e05ab748`. Date: 2026-12-26 (UTC). No code was changed by the review itself.

**Update: L1, L2 and L3 were fixed afterwards**, see [05-capture-loss-fix.md](05-capture-loss-fix.md) and
[06-exit-warning-fix.md](06-exit-warning-fix.md). The text below describes the state before the fixes.

## Verdict

**The normal path (capture → save → upload) is safe. The app's first rule, "never lose a capture", breaks when saving
fails or is skipped.** Spec: `docs/architect.md` §1: "A capture or recording survives any later failure: upload, action,
editor, crash, quit".

How this was proven: a temporary test drove the real task pipeline on the in-memory test platform, was run, and was then
deleted. Real output:

```text
PROBE broken_folder_save_only: state=Failed(Step) persisted=false file_path=None recovery_name=None errors=["The folder could not be created"] uploads=0
PROBE broken_folder_upload:    state=Failed(Step) persisted=false file_path=None recovery_name=None errors=["The folder could not be created"] uploads=0
PROBE skip_existing_then_upload: state=Failed(Policy) persisted=false file_path=None recovery_name=None errors=["tasks.persist_first"] uploads=0
```

`file_path=None` and `recovery_name=None` mean the capture is in **no file**: it exists only in memory.

## Problems, most serious first

### L1 · High · Proven · A failed save leaves the capture only in memory
- **When:** the screenshots folder cannot be written. The recovery folder is fine, but is not used.
- **Evidence:** first two output lines. Cause: `features/domain/tasks/src/policy.rs:35` counts a planned save as "saved"
  (`const SAVING: [&str; 3] = ["save-file", "save-with-dialog", PERSIST_STEP];`), and `queue.rs` (`Outcome::Fail`) goes
  straight to `finalize`.
- **Result:** a retry works while the app runs. Quit or a crash loses the capture.
- **Do:** when a save step fails, write the recovery copy.

### L2 · High · Proven · "Skip" on an existing file blocks the upload and saves nothing
- **When:** "file exists" is set to Cancel, and upload is on. (The "file exists" window has no Skip button; the skip answer
  `reject` reaches the task only from the test/command channel.)
- **Evidence:** third output line: the upload is refused (`tasks.persist_first`) and nothing was written.
- **Result:** the user only declined to overwrite, but gets a failed upload and no file.
- **Do:** write the recovery copy when the save is skipped, so the upload can run.
- **Not affected:** cancelling "Save as". The same kind of test showed `persisted=true recovery_name=Some(…)`.

### L3 · Medium · Read in code · Exit does not warn about running or waiting tasks
- **Evidence:** `apps/desktop/src/app.rs` `request_exit` checks only Studio changes and an active recording.
  `crates/kernel/src/dispatcher/policy.rs`: `fn running_tasks(&self, _view: &ReadView) -> usize { 0 }`, and the only
  policy installed is `AllowAll`. `on_exit` saves settings, not captures.
- **Spec:** `architect.md` §9.12: "running tasks or unsaved editor sessions → `NeedsForce` → shell prompt".
- **Result:** exit cuts running uploads and drops a capture that is waiting in the after-capture window.
- **Do:** ask before exit while the task queue is not idle.

### L4 · High on Wayland · Guard missing (read in code), effect not verified · Screen recording stays enabled
- **Evidence:** `features/catalog/src/capabilities.rs` has `(F::RecordVideo, Full),` with no Wayland condition. The
  Wayland check `ffmpeg_can_capture_screen` (`libs/recording-model/src/backend.rs:33`) is used only by
  `select_recorder_backend`, which only its own tests call.
- **Likely result:** FFmpeg records a black picture or only XWayland windows.
- **Verify on a Wayland desktop:** `cargo run -p sharex-desktop -- -ScreenRecorder`, stop, play the file.
- **Do:** turn recording off with a message on Wayland.

### L5 · Medium · Reported 2026-12-25, not re-run · No recorder bar from a tray-only start
- **Source:** `docs/review/app-resource-linux.md`, "Two faults found on the way". The cause was not found in code.
- **Verify:** start with `-silent`, then run `sharex-desktop -ScreenRecorderCustomRegion`; a recorder bar should appear.

### L6 · Medium · Reported 2026-12-25, code unchanged in this respect · Black recording without a compositor
- **Evidence:** `features/domain/recording/src/ui/window.rs:265` `.with_transparent(true)`; `has_compositor`
  (`crates/platform/src/native/linux/windows.rs:306`) is not consulted for the recording frame.
- **Do:** hide the frame, or warn, when there is no compositor.

## Checked and sound (read in code)

- A persist step is added before upload, actions and OCR when no save is planned, with a second guard at run time.
- "Delete after upload" deletes only when the completion decision allows it.
- No shell (`sh -c`) calls found; external programs get argument lists.
- Secrets go to the system keyring; no secret was found in log calls.

## Not checked

Upload destinations, OAuth and retry; history database writes; clipboard after exit; a system without a Secret Service;
tray, scrolling capture and OCR internals; the Wayland portal; unsaved editor work at exit.
