# v5 · 02 · E2E test cases: old (Electron) against new (Rust)

Reviewed on `rust_migrate` @ `72a10861`, macOS arm64, 2026-12-14. Documents only: no code, test or other document was changed, and no test was run.

**What this file does.** It takes every E2E case of the old app and says whether the Rust app has a test for it, whether that test passes, and what is missing. **Old** = `apps/desktop/e2e/E2E-REPORT.md` of the Electron app (`$TS`, pin `6f1119d1`): 182 test files, **1,199 cases** (1,019 `test(` calls, `.each` rows expanded). **New** = `apps/desktop/tests/e2e/E2E-REPORT.md` of this repository: 205 sections (182 for the old files, 23 more: a second section of a file, or Rust-only), 1169 rows with a test name, plus 68 `(not ported)` placeholder rows. The function comparison is in [01](01-function-comparison.md).

## 0. Answer

| Result for the 1,199 old cases | Cases | Meaning |
|---|---|---|
| DONE | 618 | The Rust report has a matching row and it passes on macOS (last run 2026-12-14). |
| FAILING | 14 | A matching row exists and is **red**. |
| NOT RUN | 222 | A matching row exists but has **no running test**: its expectation starts with `Ignored:` or it was never run. The reason is in the case table. |
| NOT PORTED | 302 | The Rust report has only a `(not ported)` placeholder for this whole `$TS` file. |
| NO ROW | 43 | The `$TS` file is ported, but no Rust row names this case. |
| **Total** | **1199** | |

**581 of 1,199 old cases (48 %) have no passing Rust test.** Of the 618 "DONE" cases, 589 are confident pairs (title and ids agree: `high` or `medium` in the Match column) and 29 are order-only pairs marked `check`. The matching is approximate (see §1), so use this number as a guide. The number that does **not** depend on matching is a lower bound per file: *old cases minus Rust rows that run*. Summed over the 182 files it is 512; if every passing row of the Rust sections that name no old file (104 rows) is given to some old case, it is still **at least 408 (34 %) missing** and at most 791 covered.

The Rust report counts 1237 rows: 924 pass, 19 red, 226 not run (`Ignored:`), and 68 placeholders. So the Rust report looks nearly as big as the old one (1237 rows against 1,199), but only **924 rows run and pass**.

### What is missing, in order of weight

| # | Gap | Size | Where to read |
|---|---|---|---|
| 1 | **Red tests.** The app does something other than the old app, or the test is wrong | 19 Rust rows red (§2) | §2 |
| 2 | **Files never ported** (placeholder only) | 302 cases in 63 files | §4, status NOT PORTED |
| 3 | **Cases listed but with no running test**; many reasons are stale (the window exists now) | 222 cases | §3, §4 status NOT RUN |
| 4 | **Cases with no row at all** inside ported files | 43 cases | §4 status NO ROW |
| 5 | **The old report's own list of 37 missing cases** (the Electron app has not written them either) | 37 cases | §5 |
| 6 | **Ids with no E2E tag** (so `cargo xtask trace --side e2e` reports a gap) | 104 F + 70 FS + 93 S = 267 | §6 |
| 7 | **Layout** matches the Electron screens in 4 of 143 states, and Windows/Linux have no baselines | 139 states | §7 |

## 1. How the cases were matched, and how far to trust it

- The Rust test titles were rewritten when ported, so titles do not match one to one. For each `$TS` file I took the old cases and the Rust rows of the same file (a `$TS` file can have two Rust sections; they were merged) and paired them by shared words in the title and by shared ids (`F-…`, `FS-…`, `S-…`), one Rust row per old case.
- **Match column.** `high` = title and ids clearly agree (737 cases). `medium` = most words agree (85). `check` = the pair is only by order inside the file and I corrected the ones I could see were wrong; read both titles before you rely on it (32). `—` = no pair.
- The pairs are **not proof** that the Rust test checks the same thing. The Rust "Expectation" text is written by the porting agent. I did not open each Rust test.
- **What a status means for the user:** DONE = the Rust report says the row passes. I did not re-run any test (the data volume has 892 MiB free, so nothing can be built).
- Rust rows not paired with any old case are listed under each file ("unpaired Rust rows"). Many of them are the Rust form of an old case marked NO ROW: the old case is one test that the Rust port split or merged. Read both lists together before you call a case missing.

## 2. Red Rust tests (19)

All 19 failed on the last run (2026-12-14). Whether the product or the test is wrong was not investigated.

| Rust section | Test | Ids | What it is |
|---|---|---|---|
| app-lifecycle | personal folder chosen in the folder dialog is stored and the dialog says to restart | F-APP-06 F-SET-14 | Old function F-APP-06. Cause not investigated; the dialog answer hook exists (`platform.fake.dialogs.answer`, `apps/desktop/src/e2e.rs:585`). |
| app-lifecycle | a file named with auto close on the command line is uploaded then the app ends with code zero | F-APP-17 FS-07-04 | Old function F-APP-17. The row's own text says red: the `upload-file` launch intent is deferred (`features/domain/jobs/src/commands.rs:508`). Real product gap; see [01](01-function-comparison.md). |
| app-lifecycle | a file named on the command line is uploaded when the app starts | F-APP-17 | Old function F-APP-17. The row's own text says red: the `upload-file` launch intent is deferred (`features/domain/jobs/src/commands.rs:508`). Real product gap; see [01](01-function-comparison.md). |
| history-image | thumbnail size and header position change the tiles and are stored | F-HIST-11 | Old function F-HIST-11 (image history). Cause not investigated. |
| history-image | tiles have a header on top a play badge a star and a placeholder for a missing file | F-HIST-11 FS-17-06 | Old function F-HIST-11 (image history). Cause not investigated. |
| visual-capture | s cap 01 region capture overlay | D20, S-CAP-01 | Screenshot test against a Rust baseline. Cause not investigated; a narrow (1,080 px portrait) display is known to fail wide-window tests, so re-run on a wide display before treating it as a product bug. |
| visual-editor | s ed 01 editor with a rectangle s ed 04 exit confirmation |  | Screenshot test against a Rust baseline. Cause not investigated; a narrow (1,080 px portrait) display is known to fail wide-window tests, so re-run on a wide display before treating it as a product bug. |
| visual-editor | s ed 02 start screen and s ed 03 new image |  | Screenshot test against a Rust baseline. Cause not investigated; a narrow (1,080 px portrait) display is known to fail wide-window tests, so re-run on a wide display before treating it as a product bug. |
| visual-editor | s ed 07 effect parameter dialog |  | Screenshot test against a Rust baseline. Cause not investigated; a narrow (1,080 px portrait) display is known to fail wide-window tests, so re-run on a wide display before treating it as a product bug. |
| visual-editor | s ed 08 toolbar customization |  | Screenshot test against a Rust baseline. Cause not investigated; a narrow (1,080 px portrait) display is known to fail wide-window tests, so re-run on a wide display before treating it as a product bug. |
| visual-editor | s ed 05 insert image s ed 06 emoji picker |  | Screenshot test against a Rust baseline. Cause not investigated; a narrow (1,080 px portrait) display is known to fail wide-window tests, so re-run on a wide display before treating it as a product bug. |
| visual-editor | s fx 01 the window s fx 02 the packager s fx 03 the clear confirmation |  | Screenshot test against a Rust baseline. Cause not investigated; a narrow (1,080 px portrait) display is known to fail wide-window tests, so re-run on a wide display before treating it as a product bug. |
| visual-editor | s pin 01 startup s pin 02 pinned picture s pin 03 options |  | Screenshot test against a Rust baseline. Cause not investigated; a narrow (1,080 px portrait) display is known to fail wide-window tests, so re-run on a wide display before treating it as a product bug. |
| visual-editor | s view 01 the image viewer on a grey picture |  | Screenshot test against a Rust baseline. Cause not investigated; a narrow (1,080 px portrait) display is known to fail wide-window tests, so re-run on a wide display before treating it as a product bug. |
| visual-shell | s shell 01 main window with its hotkey empty state | D20, S-SHELL-01 | Screenshot test against a Rust baseline. Cause not investigated; a narrow (1,080 px portrait) display is known to fail wide-window tests, so re-run on a wide display before treating it as a product bug. |
| visual-shell | s shell 02 navigation rail | D20, S-SHELL-02 | Screenshot test against a Rust baseline. Cause not investigated; a narrow (1,080 px portrait) display is known to fail wide-window tests, so re-run on a wide display before treating it as a product bug. |
| visual-shell | s shell 03 tools flyout | D20, S-SHELL-03 | Screenshot test against a Rust baseline. Cause not investigated; a narrow (1,080 px portrait) display is known to fail wide-window tests, so re-run on a wide display before treating it as a product bug. |
| recording-bar | abort asks inline cancel keeps recording abort ends it |  | Recorder bar abort handling. Cause not investigated. |
| recording-bar | abort removes the recording and closes the bar |  | Recorder bar abort handling. Cause not investigated. |

## 3. Rows that are listed but do not run (226)

The Rust report says of such a row: it "has **no Rust test yet**" and names what is missing. The same reason repeats; the table groups them. **The `Stale?` column** says whether the thing the reason waits for exists in the code now (checked in `crates/shell/src/kinds.rs`).

| Rows | Reason written in the report | Stale? |
|---|---|---|
| 23 | (no reason in the report) |  |
| 9 | the settings baselines are produced by the visual comparison sheet: B-52 |  |
| 6 | needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up | Still true: no `ui.askPrompt` hook found by grep. |
| 5 | needs the screen recording options window (S-REC-03): B-36 | Window kind `ffmpeg-options` (s-rec-03) exists (`kinds.rs:146`). |
| 5 | the ui-kit navigation selects the first leaf of a parent row, so the parent page cannot be opened: B-17 follow-up (R5-14 task sett |  |
| 5 | needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52 | Still true: no `ui.askPrompt` hook found by grep. |
| 4 | toolbar not built (R9-07) | Window kinds `actions-toolbar` (s-shell-09), `actions-toolbar-editor` (s-shell-10), `quick-task-editor` (s-shell-13) exist (`kinds.rs:119-121`). |
| 4 | NOT VERIFIED on this machine. The upload windows are built now; the portrait 1080 × 1920 display has no baseline and a child viewp |  |
| 3 | needs the print options window (S-COM-07): B-48 | Window kinds `print-options` (s-com-07) and `print-preview` (s-com-07a) exist (`kinds.rs:135-136`). |
| 3 | needs the onboarding opened at start-up while a permission is missing (R5-15 gap): B-19 follow-up |  |
| 3 | editor not built (R9-07) | Window kinds `actions-toolbar` (s-shell-09), `actions-toolbar-editor` (s-shell-10), `quick-task-editor` (s-shell-13) exist (`kinds.rs:119-121`). |
| 3 | toast window not built (R5-12) |  |
| 3 | needs the region overlay: B-12 (blocked on OI-B1) | The overlay exists: `apps/desktop/tests/e2e/capture_overlay.rs` has its own tests. |
| 3 | BLOCKED: waits for R7-13 (drop window) | Window kind `drop` (s-shell-11) exists (`kinds.rs:99`). |
| 2 | the image effects choice window is not asked by the pipeline yet: B-14 follow-up (effects: B-24) |  |
| 2 | needs the clipboard upload window (S-UPL-01): B-30 | Window kind `clipboard-upload` (s-upl-01) exists (`kinds.rs:100`). |
| 2 | the Rust app has no imaging process to recycle; the soak check of the capture path is B-52 |  |
| 2 | needs a native folder dialog answer hook (R5-13 gap): B-19 follow-up | **Not true:** `platform.fake.dialogs.answer` exists (`apps/desktop/src/e2e.rs:585`, kinds open/save/folder/color). |
| 2 | the start-up does not consume `SHAREX_E2E_LOGIN_LAUNCH` (login item start): B-51 |  |
| 2 | needs the Checklist page reached by id from the Application settings window: B-19 follow-up |  |
| 2 | toolbar editor not built (R9-07) | Window kinds `actions-toolbar` (s-shell-09), `actions-toolbar-editor` (s-shell-10), `quick-task-editor` (s-shell-13) exist (`kinds.rs:119-121`). |
| 2 | needs the display fake (SHAREX_E2E_FAKE_CAPTURE, R5-13) and the capture pipeline |  |
| 2 | needs the region overlay (B-24) and the display fake | The overlay exists: `apps/desktop/tests/e2e/capture_overlay.rs` has its own tests. |
| 1 | needs the tray and window state fakes, the default hotkeys (B-18) and the region overlay | The overlay exists: `apps/desktop/tests/e2e/capture_overlay.rs` has its own tests. |
| 1 | needs the region overlay and the job arguments of a forwarded launch | The overlay exists: `apps/desktop/tests/e2e/capture_overlay.rs` has its own tests. |
| 1 | needs a control hook that writes a line to the app log (`app.log.write`): B-19 follow-up | Still true: hook not found by grep. |
| 1 | needs a permission fake that changes while the app runs (`platform.fake.permissions.set`): B-19 follow-up | Still true: hook not found by grep. |
| 1 | needs the print preview window (S-COM-07a): B-48 | Window kinds `print-options` (s-com-07) and `print-preview` (s-com-07a) exist (`kinds.rs:135-136`). |
| 1 | needs a native file dialog answer hook and a password-encrypted export (R5-13 gap): B-19 follow-up | **Not true:** `platform.fake.dialogs.answer` exists (`apps/desktop/src/e2e.rs:585`, kinds open/save/folder/color). |
| 1 | needs a native file dialog answer hook and a relaunch recorder (R5-13 gap): B-19 follow-up | **Not true:** `platform.fake.dialogs.answer` exists (`apps/desktop/src/e2e.rs:585`, kinds open/save/folder/color). |
| 1 | toolbar not built (R9-07), no OS drag from the channel | Window kinds `actions-toolbar` (s-shell-09), `actions-toolbar-editor` (s-shell-10), `quick-task-editor` (s-shell-13) exist (`kinds.rs:119-121`). |
| 1 | response window not built (R7-13) | Window kind `drop` (s-shell-11) exists (`kinds.rs:99`). |
| 1 | region overlay not built (R5-11) | The overlay exists: `apps/desktop/tests/e2e/capture_overlay.rs` has its own tests. |
| 1 | needs capture fake (R5-10) and upload (R7-13) | Window kind `drop` (s-shell-11) exists (`kinds.rs:99`). |
| 1 | needs a native folder dialog answer hook and a shell-open log (R5-13 gap): B-19 follow-up | **Not true:** `platform.fake.dialogs.answer` exists (`apps/desktop/src/e2e.rs:585`, kinds open/save/folder/color). |
| 1 | needs a secret-store read hook: B-19 follow-up (control hook `platform.fake.secrets`) | Still true: hook not found by grep. |
| 1 | needs a native file dialog answer hook (R5-13 gap): B-19 follow-up | **Not true:** `platform.fake.dialogs.answer` exists (`apps/desktop/src/e2e.rs:585`, kinds open/save/folder/color). |
| 1 | needs the secure store counters as a control hook (`platform.fake.secrets.counts`): B-19 follow-up | Still true: hook not found by grep. |
| 1 | needs a native file dialog answer hook for Browse… (R5-14 gap): B-19 follow-up | **Not true:** `platform.fake.dialogs.answer` exists (`apps/desktop/src/e2e.rs:585`, kinds open/save/folder/color). |
| 1 | windows not registered (R5-13, R5-14, R7-14, R9-07) | Window kinds `actions-toolbar` (s-shell-09), `actions-toolbar-editor` (s-shell-10), `quick-task-editor` (s-shell-13) exist (`kinds.rs:119-121`). |
| 1 | needs the print options window (B-48), the editor (B-22) and the baseline images (B-52) | Window kinds `print-options` (s-com-07) and `print-preview` (s-com-07a) exist (`kinds.rs:135-136`). |
| 1 | needs a native file dialog answer hook for the import wizard (R5-13 gap): B-19 follow-up | **Not true:** `platform.fake.dialogs.answer` exists (`apps/desktop/src/e2e.rs:585`, kinds open/save/folder/color). |
| 110 | 110 different reasons that occur once and are not about a window above; read them in the Rust report (`Ignored:` text of each row) | — |

**36 of the 226 not-run rows wait for a window or the overlay that exists now**, and a further 9 name a native dialog hook that exists. I checked the window kinds and the dialog hook by reading the code; I did not check that each row's other needs (e.g. a fake) are met. Two `#[ignore]` reasons at `apps/desktop/tests/e2e/pipeline_flows.rs:374` and `editor_start_and_dialogs.rs:649` are stale in the same way (`run_actions` exists at `apps/desktop/src/image_host.rs:179`).

## 4. Old case against Rust test, file by file

### 4.0 By area

| Area | Old files | Old cases | DONE | FAILING | NOT RUN | NOT PORTED | NO ROW |
|---|---|---|---|---|---|---|---|
| Capture (overlay, kinds, flags, scrolling, auto capture) | 15 | 85 | 31 | 0 | 2 | 38 | 14 |
| Recording and video | 16 | 91 | 6 | 1 | 0 | 82 | 2 |
| Upload and destinations | 20 | 157 | 151 | 1 | 0 | 3 | 2 |
| Tasks, pipeline, main window, toast, tray | 22 | 170 | 119 | 0 | 51 | 0 | 0 |
| History and watch folders | 9 | 53 | 33 | 2 | 0 | 15 | 3 |
| Editor, effects, pin, viewer | 22 | 114 | 90 | 0 | 8 | 1 | 15 |
| Settings and hotkeys | 17 | 98 | 59 | 0 | 39 | 0 | 0 |
| Tools (data, image, system, OCR, print) | 21 | 114 | 21 | 0 | 0 | 92 | 1 |
| Visual baselines | 10 | 98 | 0 | 9 | 42 | 41 | 6 |
| Dialogs and shell windows | 7 | 52 | 26 | 0 | 26 | 0 | 0 |
| Start-up, integration, update, permissions | 22 | 85 | 8 | 1 | 46 | 30 | 0 |
| macOS job table | 1 | 82 | 74 | 0 | 8 | 0 | 0 |
| **Total** | 182 | 1199 | 618 | 14 | 222 | 302 | 43 |

### 4.1 By file (182)

`Run` = Rust rows of that file that run and pass; `Floor` = old cases minus `Run` (never below 0), the part of the gap that does not depend on matching.

| Old file | Area | Old | DONE | FAILING | NOT RUN | NOT PORTED | NO ROW | Rust rows (run) | Floor |
|---|---|---|---|---|---|---|---|---|---|
| [app-lifecycle](#app-lifecycle-old) | Start-up, integration, update, permissions | 12 | 5 | 1 | 6 | 0 | 0 | 49 (43) | 0 |
| [app-windows](#app-windows-old) | Dialogs and shell windows | 3 | 2 | 0 | 1 | 0 | 0 | 3 (2) | 1 |
| [auto-capture-timing](#auto-capture-timing-old) | Capture | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [capture-effect-presets](#capture-effect-presets-old) | Capture | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [capture-flags](#capture-flags-old) | Capture | 5 | 0 | 0 | 0 | 5 | 0 | 0 (0) | 5 |
| [capture-kinds](#capture-kinds-old) | Capture | 16 | 2 | 0 | 0 | 0 | 14 | 4 (3) | 13 |
| [capture-overlay](#capture-overlay-old) | Capture | 30 | 29 | 0 | 1 | 0 | 0 | 32 (31) | 0 |
| [capture-scrolling](#capture-scrolling-old) | Capture | 6 | 0 | 0 | 0 | 6 | 0 | 0 (0) | 6 |
| [capture-warmup](#capture-warmup-old) | Capture | 2 | 0 | 0 | 0 | 2 | 0 | 0 (0) | 2 |
| [capture-windows](#capture-windows-old) | Capture | 7 | 0 | 0 | 0 | 7 | 0 | 0 (0) | 7 |
| [checklist-page](#checklist-page-old) | Start-up, integration, update, permissions | 2 | 0 | 0 | 2 | 0 | 0 | 2 (0) | 2 |
| [common-dialogs](#common-dialogs-old) | Dialogs and shell windows | 2 | 0 | 0 | 2 | 0 | 0 | 2 (0) | 2 |
| [common-windows](#common-windows-old) | Dialogs and shell windows | 11 | 2 | 0 | 9 | 0 | 0 | 14 (5) | 6 |
| [cov-a-analyze](#cov-a-analyze-old) | Tools | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [cov-a-color-picker](#cov-a-color-picker-old) | Tools | 6 | 0 | 0 | 0 | 6 | 0 | 0 (0) | 6 |
| [cov-a-data-tools](#cov-a-data-tools-old) | Tools | 9 | 0 | 0 | 0 | 9 | 0 | 0 (0) | 9 |
| [cov-a-image-tools](#cov-a-image-tools-old) | Tools | 5 | 0 | 0 | 0 | 5 | 0 | 0 (0) | 5 |
| [cov-a-system-tools](#cov-a-system-tools-old) | Tools | 10 | 0 | 0 | 0 | 10 | 0 | 0 (0) | 10 |
| [cov-b-auto-capture](#cov-b-auto-capture-old) | Capture | 1 | 0 | 0 | 0 | 1 | 0 | 0 (0) | 1 |
| [cov-b-gif-maker](#cov-b-gif-maker-old) | Recording and video | 2 | 0 | 0 | 0 | 2 | 0 | 0 (0) | 2 |
| [cov-b-gif-trimmer](#cov-b-gif-trimmer-old) | Recording and video | 5 | 0 | 0 | 0 | 5 | 0 | 0 (0) | 5 |
| [cov-b-recorder](#cov-b-recorder-old) | Recording and video | 1 | 0 | 0 | 0 | 1 | 0 | 0 (0) | 1 |
| [cov-b-remote-storage](#cov-b-remote-storage-old) | Upload and destinations | 1 | 0 | 0 | 0 | 1 | 0 | 0 (0) | 1 |
| [cov-b-scrolling](#cov-b-scrolling-old) | Capture | 1 | 0 | 0 | 0 | 1 | 0 | 0 (0) | 1 |
| [cov-b-video-converter](#cov-b-video-converter-old) | Recording and video | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [cov-b-video-player](#cov-b-video-player-old) | Recording and video | 2 | 0 | 0 | 0 | 2 | 0 | 0 (0) | 2 |
| [cov-b-video-thumbnailer](#cov-b-video-thumbnailer-old) | Recording and video | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [cov-b-video-trimmer](#cov-b-video-trimmer-old) | Recording and video | 4 | 0 | 0 | 0 | 4 | 0 | 0 (0) | 4 |
| [cov-c-application-settings](#cov-c-application-settings-old) | Settings and hotkeys | 2 | 1 | 0 | 1 | 0 | 0 | 2 (1) | 1 |
| [cov-c-backup](#cov-c-backup-old) | Settings and hotkeys | 3 | 0 | 0 | 3 | 0 | 0 | 6 (3) | 0 |
| [cov-c-custom-uploader](#cov-c-custom-uploader-old) | Upload and destinations | 4 | 4 | 0 | 0 | 0 | 0 | 4 (4) | 0 |
| [cov-c-destination-editors](#cov-c-destination-editors-old) | Upload and destinations | 4 | 4 | 0 | 0 | 0 | 0 | 6 (6) | 0 |
| [cov-c-ffmpeg-options](#cov-c-ffmpeg-options-old) | Recording and video | 11 | 0 | 0 | 0 | 11 | 0 | 0 (0) | 11 |
| [cov-c-hotkeys](#cov-c-hotkeys-old) | Settings and hotkeys | 2 | 2 | 0 | 0 | 0 | 0 | 2 (2) | 0 |
| [cov-c-import-integrations](#cov-c-import-integrations-old) | Start-up, integration, update, permissions | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [cov-c-onboarding](#cov-c-onboarding-old) | Start-up, integration, update, permissions | 5 | 0 | 0 | 5 | 0 | 0 | 5 (0) | 5 |
| [cov-c-pipeline](#cov-c-pipeline-old) | Tasks, pipeline, main window, toast, tray | 4 | 2 | 0 | 2 | 0 | 0 | 4 (2) | 2 |
| [cov-c-service-cards](#cov-c-service-cards-old) | Upload and destinations | 9 | 9 | 0 | 0 | 0 | 0 | 9 (9) | 0 |
| [cov-c-task-editors](#cov-c-task-editors-old) | Tasks, pipeline, main window, toast, tray | 6 | 3 | 0 | 3 | 0 | 0 | 6 (3) | 3 |
| [cov-c-toolbar](#cov-c-toolbar-old) | Tasks, pipeline, main window, toast, tray | 3 | 0 | 0 | 3 | 0 | 0 | 3 (0) | 3 |
| [cov-d-dialogs](#cov-d-dialogs-old) | Dialogs and shell windows | 10 | 0 | 0 | 10 | 0 | 0 | 10 (0) | 10 |
| [cov-d-empty-states](#cov-d-empty-states-old) | Tasks, pipeline, main window, toast, tray | 9 | 0 | 0 | 9 | 0 | 0 | 9 (0) | 9 |
| [cov-d-history](#cov-d-history-old) | History and watch folders | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [cov-d-image-effects](#cov-d-image-effects-old) | Editor, effects, pin, viewer | 10 | 9 | 0 | 1 | 0 | 0 | 10 (9) | 1 |
| [cov-d-main-window](#cov-d-main-window-old) | Tasks, pipeline, main window, toast, tray | 3 | 2 | 0 | 1 | 0 | 0 | 3 (2) | 1 |
| [cov-d-pin-options](#cov-d-pin-options-old) | Editor, effects, pin, viewer | 1 | 1 | 0 | 0 | 0 | 0 | 1 (1) | 0 |
| [cov-d-print](#cov-d-print-old) | Tools | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [cov-d-response](#cov-d-response-old) | Upload and destinations | 1 | 0 | 0 | 0 | 1 | 0 | 0 (0) | 1 |
| [cov-d-start-screen](#cov-d-start-screen-old) | Tasks, pipeline, main window, toast, tray | 3 | 2 | 0 | 1 | 0 | 0 | 3 (2) | 1 |
| [cov-d-toast-viewer](#cov-d-toast-viewer-old) | Tasks, pipeline, main window, toast, tray | 2 | 1 | 0 | 1 | 0 | 0 | 2 (1) | 1 |
| [cov-d-update](#cov-d-update-old) | Start-up, integration, update, permissions | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [cov-e-editor-canvas](#cov-e-editor-canvas-old) | Editor, effects, pin, viewer | 10 | 10 | 0 | 0 | 0 | 0 | 10 (10) | 0 |
| [cov-e-editor-panels](#cov-e-editor-panels-old) | Editor, effects, pin, viewer | 11 | 10 | 0 | 1 | 0 | 0 | 13 (11) | 0 |
| [cov-e-navigation](#cov-e-navigation-old) | Editor, effects, pin, viewer | 4 | 4 | 0 | 0 | 0 | 0 | 4 (4) | 0 |
| [custom-uploader](#custom-uploader-old) | Upload and destinations | 16 | 16 | 0 | 0 | 0 | 0 | 17 (17) | 0 |
| [destination-account-files](#destination-account-files-old) | Upload and destinations | 3 | 3 | 0 | 0 | 0 | 0 | 3 (3) | 0 |
| [destination-cloud-files](#destination-cloud-files-old) | Upload and destinations | 5 | 5 | 0 | 0 | 0 | 0 | 5 (5) | 0 |
| [destination-file-hosts](#destination-file-hosts-old) | Upload and destinations | 9 | 9 | 0 | 0 | 0 | 0 | 9 (9) | 0 |
| [destination-hosted-files](#destination-hosted-files-old) | Upload and destinations | 5 | 5 | 0 | 0 | 0 | 0 | 5 (5) | 0 |
| [destination-image-hosts](#destination-image-hosts-old) | Upload and destinations | 4 | 4 | 0 | 0 | 0 | 0 | 4 (4) | 0 |
| [destination-sharing](#destination-sharing-old) | Upload and destinations | 17 | 17 | 0 | 0 | 0 | 0 | 17 (17) | 0 |
| [destination-shorteners](#destination-shorteners-old) | Upload and destinations | 13 | 13 | 0 | 0 | 0 | 0 | 13 (13) | 0 |
| [destination-text-hosts](#destination-text-hosts-old) | Upload and destinations | 9 | 9 | 0 | 0 | 0 | 0 | 9 (9) | 0 |
| [destinations](#destinations-old) | Upload and destinations | 18 | 18 | 0 | 0 | 0 | 0 | 23 (23) | 0 |
| [editor-annotations](#editor-annotations-old) | Editor, effects, pin, viewer | 1 | 1 | 0 | 0 | 0 | 0 | 1 (1) | 0 |
| [editor-background](#editor-background-old) | Editor, effects, pin, viewer | 2 | 2 | 0 | 0 | 0 | 0 | 2 (2) | 0 |
| [editor-canvas](#editor-canvas-old) | Editor, effects, pin, viewer | 1 | 1 | 0 | 0 | 0 | 0 | 2 (2) | 0 |
| [editor-effects](#editor-effects-old) | Editor, effects, pin, viewer | 2 | 2 | 0 | 0 | 0 | 0 | 2 (2) | 0 |
| [editor-operations](#editor-operations-old) | Editor, effects, pin, viewer | 1 | 0 | 0 | 0 | 0 | 1 | 2 (2) | 0 |
| [editor-pickers](#editor-pickers-old) | Editor, effects, pin, viewer | 1 | 1 | 0 | 0 | 0 | 0 | 1 (1) | 0 |
| [editor-save-as](#editor-save-as-old) | Editor, effects, pin, viewer | 1 | 1 | 0 | 0 | 0 | 0 | 1 (1) | 0 |
| [editor-start-and-dialogs](#editor-start-and-dialogs-old) | Editor, effects, pin, viewer | 18 | 16 | 0 | 2 | 0 | 0 | 21 (19) | 0 |
| [editor-tool-matrix](#editor-tool-matrix-old) | Editor, effects, pin, viewer | 24 | 9 | 0 | 1 | 0 | 14 | 12 (11) | 13 |
| [editor-tools](#editor-tools-old) | Editor, effects, pin, viewer | 2 | 1 | 0 | 1 | 0 | 0 | 2 (1) | 1 |
| [editor-window-fit](#editor-window-fit-old) | Editor, effects, pin, viewer | 1 | 0 | 0 | 0 | 1 | 0 | 0 (0) | 1 |
| [editor-window](#editor-window-old) | Editor, effects, pin, viewer | 3 | 3 | 0 | 0 | 0 | 0 | 3 (3) | 0 |
| [ffmpeg-missing](#ffmpeg-missing-old) | Recording and video | 6 | 0 | 0 | 0 | 6 | 0 | 0 (0) | 6 |
| [harness](#harness-old) | Start-up, integration, update, permissions | 4 | 1 | 0 | 3 | 0 | 0 | 5 (2) | 2 |
| [history-actions](#history-actions-old) | History and watch folders | 18 | 15 | 0 | 0 | 0 | 3 | 27 (27) | 0 |
| [history-append](#history-append-old) | History and watch folders | 3 | 3 | 0 | 0 | 0 | 0 | 3 (3) | 0 |
| [history-image](#history-image-old) | History and watch folders | 9 | 7 | 2 | 0 | 0 | 0 | 10 (10) | 0 |
| [history-no-os-thumbnails](#history-no-os-thumbnails-old) | History and watch folders | 1 | 0 | 0 | 0 | 1 | 0 | 0 (0) | 1 |
| [history-window](#history-window-old) | History and watch folders | 8 | 8 | 0 | 0 | 0 | 0 | 9 (9) | 0 |
| [host-impls](#host-impls-old) | Upload and destinations | 1 | 0 | 0 | 0 | 1 | 0 | 0 (0) | 1 |
| [hotkeys-startup](#hotkeys-startup-old) | Settings and hotkeys | 5 | 1 | 0 | 4 | 0 | 0 | 5 (1) | 4 |
| [idle-release](#idle-release-old) | Start-up, integration, update, permissions | 5 | 0 | 0 | 5 | 0 | 0 | 5 (0) | 5 |
| [image-effects-operations](#image-effects-operations-old) | Editor, effects, pin, viewer | 5 | 5 | 0 | 0 | 0 | 0 | 5 (5) | 0 |
| [image-effects-window](#image-effects-window-old) | Editor, effects, pin, viewer | 1 | 1 | 0 | 0 | 0 | 0 | 8 (8) | 0 |
| [image-tools](#image-tools-old) | Tools | 9 | 0 | 0 | 0 | 9 | 0 | 0 (0) | 9 |
| [image-viewer](#image-viewer-old) | Editor, effects, pin, viewer | 6 | 5 | 0 | 1 | 0 | 0 | 7 (6) | 0 |
| [import-wizard](#import-wizard-old) | Start-up, integration, update, permissions | 3 | 0 | 0 | 3 | 0 | 0 | 3 (0) | 3 |
| [integration-cli](#integration-cli-old) | Start-up, integration, update, permissions | 6 | 0 | 0 | 0 | 6 | 0 | 0 (0) | 6 |
| [interaction-dialogs](#interaction-dialogs-old) | Dialogs and shell windows | 4 | 3 | 0 | 1 | 0 | 0 | 4 (3) | 1 |
| [jobs](#jobs-old) | Tasks, pipeline, main window, toast, tray | 1 | 1 | 0 | 0 | 0 | 0 | 2 (2) | 0 |
| [log-file](#log-file-old) | Start-up, integration, update, permissions | 2 | 1 | 0 | 1 | 0 | 0 | 2 (1) | 1 |
| [login-launch](#login-launch-old) | Start-up, integration, update, permissions | 3 | 0 | 0 | 3 | 0 | 0 | 3 (0) | 3 |
| [main-window](#main-window-old) | Tasks, pipeline, main window, toast, tray | 3 | 3 | 0 | 0 | 0 | 0 | 4 (4) | 0 |
| [ocr-packs](#ocr-packs-old) | Tools | 5 | 5 | 0 | 0 | 0 | 0 | 6 (6) | 0 |
| [ocr](#ocr-old) | Tools | 1 | 0 | 0 | 0 | 1 | 0 | 0 (0) | 1 |
| [onboarding](#onboarding-old) | Start-up, integration, update, permissions | 3 | 0 | 0 | 3 | 0 | 0 | 3 (0) | 3 |
| [overlay-crash-recovery](#overlay-crash-recovery-old) | Capture | 1 | 0 | 0 | 1 | 0 | 0 | 1 (0) | 1 |
| [overlay-lazy-annotation](#overlay-lazy-annotation-old) | Capture | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [permission-toast](#permission-toast-old) | Start-up, integration, update, permissions | 3 | 0 | 0 | 3 | 0 | 0 | 3 (0) | 3 |
| [picture-size](#picture-size-old) | Editor, effects, pin, viewer | 1 | 0 | 0 | 1 | 0 | 0 | 1 (0) | 1 |
| [pin-to-screen](#pin-to-screen-old) | Editor, effects, pin, viewer | 8 | 8 | 0 | 0 | 0 | 0 | 10 (10) | 0 |
| [pipeline-capture-flags](#pipeline-capture-flags-old) | Tasks, pipeline, main window, toast, tray | 22 | 15 | 0 | 7 | 0 | 0 | 25 (18) | 4 |
| [pipeline-dialogs](#pipeline-dialogs-old) | Tasks, pipeline, main window, toast, tray | 25 | 24 | 0 | 1 | 0 | 0 | 27 (26) | 0 |
| [pipeline-flows](#pipeline-flows-old) | Tasks, pipeline, main window, toast, tray | 8 | 7 | 0 | 1 | 0 | 0 | 9 (8) | 0 |
| [recorder-setup](#recorder-setup-old) | Recording and video | 2 | 2 | 0 | 0 | 0 | 0 | 9 (9) | 0 |
| [recording-options](#recording-options-old) | Recording and video | 17 | 0 | 0 | 0 | 17 | 0 | 0 (0) | 17 |
| [recording](#recording-old) | Recording and video | 7 | 4 | 1 | 0 | 0 | 2 | 12 (12) | 0 |
| [region-capture-annotate](#region-capture-annotate-old) | Capture | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [runtime-settings](#runtime-settings-old) | Settings and hotkeys | 4 | 1 | 0 | 3 | 0 | 0 | 5 (2) | 2 |
| [settings-appearance](#settings-appearance-old) | Settings and hotkeys | 2 | 0 | 0 | 2 | 0 | 0 | 2 (0) | 2 |
| [settings-application-sweep](#settings-application-sweep-old) | Settings and hotkeys | 17 | 16 | 0 | 1 | 0 | 0 | 17 (16) | 1 |
| [settings-application](#settings-application-old) | Settings and hotkeys | 5 | 4 | 0 | 1 | 0 | 0 | 5 (4) | 1 |
| [settings-fanout](#settings-fanout-old) | Settings and hotkeys | 1 | 0 | 0 | 1 | 0 | 0 | 1 (0) | 1 |
| [settings-hotkeys](#settings-hotkeys-old) | Settings and hotkeys | 12 | 8 | 0 | 4 | 0 | 0 | 12 (8) | 4 |
| [settings-lifecycle](#settings-lifecycle-old) | Settings and hotkeys | 12 | 6 | 0 | 6 | 0 | 0 | 12 (6) | 6 |
| [settings-secrets](#settings-secrets-old) | Settings and hotkeys | 1 | 0 | 0 | 1 | 0 | 0 | 1 (0) | 1 |
| [settings-task-sweep](#settings-task-sweep-old) | Settings and hotkeys | 24 | 16 | 0 | 8 | 0 | 0 | 25 (17) | 7 |
| [settings-task](#settings-task-old) | Settings and hotkeys | 2 | 1 | 0 | 1 | 0 | 0 | 2 (1) | 1 |
| [settings-workflows](#settings-workflows-old) | Settings and hotkeys | 3 | 3 | 0 | 0 | 0 | 0 | 3 (3) | 0 |
| [shell-app-windows](#shell-app-windows-old) | Dialogs and shell windows | 10 | 10 | 0 | 0 | 0 | 0 | 10 (10) | 0 |
| [shell-main-window](#shell-main-window-old) | Tasks, pipeline, main window, toast, tray | 16 | 10 | 0 | 6 | 0 | 0 | 18 (12) | 4 |
| [shell-quick-windows](#shell-quick-windows-old) | Dialogs and shell windows | 12 | 9 | 0 | 3 | 0 | 0 | 12 (9) | 3 |
| [shell-toast](#shell-toast-old) | Tasks, pipeline, main window, toast, tray | 4 | 1 | 0 | 3 | 0 | 0 | 6 (3) | 1 |
| [shell-toolbar-drop](#shell-toolbar-drop-old) | Tasks, pipeline, main window, toast, tray | 4 | 0 | 0 | 4 | 0 | 0 | 4 (0) | 4 |
| [shell-tray-menu](#shell-tray-menu-old) | Tasks, pipeline, main window, toast, tray | 13 | 9 | 0 | 4 | 0 | 0 | 21 (17) | 0 |
| [smoke](#smoke-old) | Start-up, integration, update, permissions | 6 | 1 | 0 | 5 | 0 | 0 | 6 (1) | 5 |
| [startup-features](#startup-features-old) | Start-up, integration, update, permissions | 2 | 0 | 0 | 2 | 0 | 0 | 2 (0) | 2 |
| [system-tools](#system-tools-old) | Tools | 9 | 0 | 0 | 0 | 9 | 0 | 0 (0) | 9 |
| [task-actions](#task-actions-old) | Tasks, pipeline, main window, toast, tray | 9 | 9 | 0 | 0 | 0 | 0 | 10 (10) | 0 |
| [task-completion](#task-completion-old) | Tasks, pipeline, main window, toast, tray | 11 | 11 | 0 | 0 | 0 | 0 | 11 (11) | 0 |
| [task-drop-remove](#task-drop-remove-old) | Tasks, pipeline, main window, toast, tray | 3 | 2 | 0 | 1 | 0 | 0 | 3 (2) | 1 |
| [task-grid-pictures](#task-grid-pictures-old) | Tasks, pipeline, main window, toast, tray | 1 | 0 | 0 | 1 | 0 | 0 | 1 (0) | 1 |
| [task-tiles](#task-tiles-old) | Tasks, pipeline, main window, toast, tray | 3 | 0 | 0 | 3 | 0 | 0 | 3 (0) | 3 |
| [task-toast-actions](#task-toast-actions-old) | Tasks, pipeline, main window, toast, tray | 17 | 17 | 0 | 0 | 0 | 0 | 20 (20) | 0 |
| [tool-windows](#tool-windows-old) | Tools | 7 | 0 | 0 | 0 | 7 | 0 | 0 (0) | 7 |
| [tools-background-remover](#tools-background-remover-old) | Tools | 3 | 3 | 0 | 0 | 0 | 0 | 7 (7) | 0 |
| [tools-data](#tools-data-old) | Tools | 9 | 9 | 0 | 0 | 0 | 0 | 17 (17) | 0 |
| [tools-scenarios](#tools-scenarios-old) | Tools | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [tools-video](#tools-video-old) | Recording and video | 8 | 0 | 0 | 0 | 8 | 0 | 0 (0) | 8 |
| [update-flow](#update-flow-old) | Start-up, integration, update, permissions | 8 | 0 | 0 | 0 | 8 | 0 | 0 (0) | 8 |
| [update-real-updater](#update-real-updater-old) | Start-up, integration, update, permissions | 1 | 0 | 0 | 0 | 1 | 0 | 0 (0) | 1 |
| [upload-after-flags](#upload-after-flags-old) | Upload and destinations | 8 | 8 | 0 | 0 | 0 | 0 | 9 (9) | 0 |
| [upload-entries](#upload-entries-old) | Upload and destinations | 13 | 13 | 0 | 0 | 0 | 0 | 13 (13) | 0 |
| [upload-entry-windows](#upload-entry-windows-old) | Upload and destinations | 11 | 11 | 0 | 0 | 0 | 0 | 12 (12) | 0 |
| [uploads](#uploads-old) | Upload and destinations | 6 | 3 | 1 | 0 | 0 | 2 | 11 (11) | 0 |
| [visual-capture](#visual-capture-old) | Visual baselines | 7 | 0 | 1 | 0 | 0 | 6 | 1 (1) | 6 |
| [visual-common](#visual-common-old) | Visual baselines | 10 | 0 | 0 | 10 | 0 | 0 | 10 (0) | 10 |
| [visual-destinations](#visual-destinations-old) | Visual baselines | 9 | 0 | 0 | 0 | 9 | 0 | 0 (0) | 9 |
| [visual-editor](#visual-editor-old) | Visual baselines | 8 | 0 | 5 | 3 | 0 | 0 | 12 (8) | 0 |
| [visual-history](#visual-history-old) | Visual baselines | 2 | 0 | 0 | 0 | 2 | 0 | 0 (0) | 2 |
| [visual-pipeline](#visual-pipeline-old) | Visual baselines | 10 | 0 | 0 | 10 | 0 | 0 | 10 (0) | 10 |
| [visual-settings](#visual-settings-old) | Visual baselines | 9 | 0 | 0 | 9 | 0 | 0 | 9 (0) | 9 |
| [visual-shell](#visual-shell-old) | Visual baselines | 13 | 0 | 3 | 10 | 0 | 0 | 13 (3) | 10 |
| [visual-tools](#visual-tools-old) | Visual baselines | 27 | 0 | 0 | 0 | 27 | 0 | 0 (0) | 27 |
| [visual-w3-tools-b](#visual-w3-tools-b-old) | Visual baselines | 3 | 0 | 0 | 0 | 3 | 0 | 0 (0) | 3 |
| [w3-int-capture](#w3-int-capture-old) | Capture | 2 | 0 | 0 | 0 | 2 | 0 | 0 (0) | 2 |
| [w3-int-hotkeys](#w3-int-hotkeys-old) | Settings and hotkeys | 2 | 0 | 0 | 2 | 0 | 0 | 2 (0) | 2 |
| [w3-int-integration](#w3-int-integration-old) | Start-up, integration, update, permissions | 7 | 0 | 0 | 0 | 7 | 0 | 0 (0) | 7 |
| [w3-int-launch](#w3-int-launch-old) | Start-up, integration, update, permissions | 1 | 0 | 0 | 1 | 0 | 0 | 1 (0) | 1 |
| [w3-int-settings](#w3-int-settings-old) | Settings and hotkeys | 1 | 0 | 0 | 1 | 0 | 0 | 1 (0) | 1 |
| [w3-mac-frozen-tools](#w3-mac-frozen-tools-old) | Tools | 2 | 0 | 0 | 0 | 2 | 0 | 0 (0) | 2 |
| [w3-mac-integration](#w3-mac-integration-old) | Start-up, integration, update, permissions | 2 | 0 | 0 | 0 | 2 | 0 | 0 (0) | 2 |
| [w3-mac-jobs](#w3-mac-jobs-old) | macOS job table | 82 | 74 | 0 | 8 | 0 | 0 | 89 (81) | 1 |
| [w3-mac-permissions](#w3-mac-permissions-old) | Start-up, integration, update, permissions | 3 | 0 | 0 | 3 | 0 | 0 | 3 (0) | 3 |
| [w3-tools-a-analyze-indexer](#w3-tools-a-analyze-indexer-old) | Tools | 5 | 0 | 0 | 0 | 5 | 0 | 0 (0) | 5 |
| [w3-tools-a-image-tools](#w3-tools-a-image-tools-old) | Tools | 9 | 0 | 0 | 0 | 9 | 0 | 0 (0) | 9 |
| [w3-tools-a-ocr-color-metadata](#w3-tools-a-ocr-color-metadata-old) | Tools | 5 | 0 | 0 | 0 | 5 | 0 | 0 (0) | 5 |
| [w3-tools-a-video](#w3-tools-a-video-old) | Recording and video | 8 | 0 | 0 | 0 | 8 | 0 | 0 (0) | 8 |
| [w3-tools-b-actions](#w3-tools-b-actions-old) | Tools | 4 | 0 | 0 | 0 | 4 | 0 | 0 (0) | 4 |
| [w3-tools-b-capture](#w3-tools-b-capture-old) | Capture | 2 | 0 | 0 | 0 | 2 | 0 | 0 (0) | 2 |
| [w3-tools-b-ffmpeg-download](#w3-tools-b-ffmpeg-download-old) | Recording and video | 2 | 0 | 0 | 0 | 2 | 0 | 0 (0) | 2 |
| [w3-tools-b-ruler](#w3-tools-b-ruler-old) | Tools | 2 | 0 | 0 | 0 | 2 | 0 | 0 (0) | 2 |
| [w3-tools-b-video](#w3-tools-b-video-old) | Recording and video | 10 | 0 | 0 | 0 | 10 | 0 | 0 (0) | 10 |
| [w3-tools-b-window-tools](#w3-tools-b-window-tools-old) | Tools | 5 | 4 | 0 | 0 | 0 | 1 | 6 (6) | 0 |
| [watch-folders-settings](#watch-folders-settings-old) | History and watch folders | 2 | 0 | 0 | 0 | 2 | 0 | 0 (0) | 2 |
| [watch-folders-timing](#watch-folders-timing-old) | History and watch folders | 4 | 0 | 0 | 0 | 4 | 0 | 0 (0) | 4 |
| [watch-folders](#watch-folders-old) | History and watch folders | 5 | 0 | 0 | 0 | 5 | 0 | 0 (0) | 5 |
| [window-host-release](#window-host-release-old) | Start-up, integration, update, permissions | 1 | 0 | 0 | 1 | 0 | 0 | 1 (0) | 1 |

### 4.2 Every old case

Columns: **#** = number of the case in the old file; **Old case** = its title in the old report (cut at 105 characters; ids in the next column); **New (Rust test)** = the paired row; **Status**, **Match** as in §0 and §1; **What is missing** = empty when DONE; for FAILING and NOT RUN it is the reason in the Rust report.


<a id="app-lifecycle-old"></a>

#### app-lifecycle.test.ts — 12 old cases · 6 NOT RUN, 5 DONE, 1 FAILING

Rust section: `app-lifecycle` (card R5-16). Rust rows 49, of which 43 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | default, PersonalPath.cfg, policy, Portable file and -portable pick the folder in that order of preceden… | F-APP-05 | personal folder portable file uses the exe folder over policy and cfg | DONE | high |  |
| 2 | -sandbox creates no files: captures still work in memory and nothing is written to the settings folder | FS-01-02 F-APP-07 | sandbox creates no files and nothing is written to the settings folder | DONE | high |  |
| 3 | -silent starts hidden with tray and hotkeys; a second launch forwards and quits; no arguments show the w… | FS-01-04 F-APP-02 F-APP-04 F-APP-10 | silent starts hidden with tray and hotkeys a second launch forwards and qu… | NOT RUN | high | needs the tray and window state fakes, the default hotkeys (B-18) and the region overlay |
| 4 | arguments that arrive while the first instance is still starting run once it is ready, exactly once | FS-01-04 F-APP-03 | arguments that arrive while the first instance is still starting run once … | NOT RUN | high | needs the region overlay and the job arguments of a forwarded launch |
| 5 | -multi starts an independent instance next to a running one | F-APP-02 | multi starts an independent instance next to a running one | DONE | high |  |
| 6 | -silent with the tray icon off still shows the main window | FS-01-06 F-APP-11 | silent with the tray icon off still shows the main window | DONE | high |  |
| 7 | Exit saves the settings synchronously even though the async save has not run yet | FS-01-07 F-APP-15 | exit saves the settings synchronously even though the async save has not r… | NOT RUN | high | needs the settings service wired into the app (B-18) |
| 8 | the end of the OS session runs the close sequence: the pending settings are saved and the app leaves | FS-01-08 F-APP-18 | the end of the os session runs the close sequence | NOT RUN | high | needs the session-end fake (platform.fake.*) and the settings service |
| 9 | Restart now relaunches with -silent and leaves the running app | FS-01-09 F-APP-19 | restart now relaunches with silent and leaves the running app | DONE | high |  |
| 10 | the app leaves by itself once the queue of the file given on the command line is idle | F-APP-17 FS-07-04 | a file named with auto close on the command line is uploaded then the app … | FAILING | high | `$TS` "the app leaves by itself once the queue of the file given on the command line is idle": `<file> -AutoClose` as launch arguments. RED (product bug): launch argumen… |
| 11 | DisableUpload disables the upload entries and strips UploadImageToHost from the saved tasks; DisableUpda… | FS-01-03 F-APP-08 F-SET-09 | disable upload disable update check and disable logging policies | NOT RUN | medium | needs the policy source (SHAREX_E2E_POLICIES) and the settings screens |
| 12 | the log goes to Logs/ShareX-Log-yyyy-MM.txt, one file per month | F-APP-21 | the log goes to logs sharex log yyyy mm txt one file per month | NOT RUN | high | covered by the log_file suite for the file name; the month rollover needs the clock fake |

Unpaired Rust rows (37): a second launch forwards to the first instance and exits with zero; personal folder sandbox wins over every other rule and creates nothing; personal folder portable flag uses the exe folder over policy and cfg; personal folder policy beats both cfg files; personal folder cfg beside the exe beats the cfg in the default folder; personal folder cfg in the default folder names the folder; personal folder default is documents sharex; personal folder cfg expands the mydocuments variable; personal folder relative cfg path resolves against the exe folder; personal folder empty cfg is ignored; personal folder that cannot be created falls back to the default with…; personal folder changed in settings is used after a restart and chang…; personal folder chosen in the folder dialog is stored and the dialog …; personal folder change is refused with the portable flag; personal folder change is refused with a portable file; personal folder change is refused with the personal path policy; personal folder change is refused in the sandbox; personal folder named by the environment alone is still used over eve…; auto close ends the app with code zero once the upload is done; auto close with two uploads ends only after the second has reached th…; without auto close the app keeps running after the upload; auto close without any task keeps the app running; auto close still ends the app when the upload fails; a file named on the command line is uploaded when the app starts; a second launch with an uploader file over a hidden main window asks …; a second launch with arguments leaves a hidden main window hidden; a second launch without arguments shows a hidden main window; the first instance runs the arguments of a second launch; main window opens at the saved size and position; main window ignores saved bounds when both remember settings are off …; main window with only the position remembered keeps the default size; main window with only the size remembered does not use the saved posi…; main window saved width below the minimum is raised to 760; main window broken settings give the default bounds and the app runs; main window saved position on no display is dropped for the default p…; main window resize is written once at the end and the next start open…; the silent run setting keeps the main window closed at start.


<a id="app-windows-old"></a>

#### app-windows.test.ts — 3 old cases · 2 DONE, 1 NOT RUN

Rust section: `app-windows` (card R5-16). Rust rows 3, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | About opens from the navigation with the versions and links |  | about opens from the navigation with the versions and links | DONE | high |  |
| 2 | Debug ▸ Show debug log opens the log; a secret written to the log is redacted |  | debug show debug log opens the log a secret written to the log is redacted | NOT RUN | high | needs a control hook that writes a line to the app log (`app.log.write`): B-19 follow-up |
| 3 | the start screen opens while ShowStartScreen is on; Get started closes it for good | F-APP-09 FS-01-11 | f app 09 fs 01 11 the start screen opens while showstartscreen is on get s… | DONE | high |  |

<a id="auto-capture-timing-old"></a>

#### auto-capture-timing.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `auto-capture-timing` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the first shot comes after one second, the next ones after the repeat time | F-AUTO-02 FS-12-03 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | the annotation step is dropped from the after-capture tasks and an empty region captures the full screen | F-AUTO-03 FS-12-02 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | with Wait for uploads on, a shot is postponed by one second while an upload is pending | F-AUTO-03 FS-12-02 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="capture-effect-presets-old"></a>

#### capture-effect-presets.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `capture-effect-presets` (card R5-18). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the selected preset is the one applied |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | UseRandomImageEffect picks among all presets, whatever is selected |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | the choice window applies the chosen preset and saves the selection |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="capture-flags-old"></a>

#### capture-flags.test.ts — 5 old cases · 5 NOT PORTED

Rust section: `capture-flags` (card R5-18). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the window title and process name of an active-window capture feed the window name pattern; other captur… | F-CAP-19 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | %t carries the window title | F-CAP-19 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | with the option on, full-screen and window captures stay as captured and a region gets the effect | F-CAP-20 FS-05-05 | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | with the option off every kind gets the effect | F-CAP-20 FS-05-05 | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | tools that need a rectangle open the same overlay and do not save a screenshot | F-RGN-22 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="capture-kinds-old"></a>

#### capture-kinds.test.ts — 16 old cases · 14 NO ROW, 2 DONE

Rust section: `capture-kinds` (card R5-18). Rust rows 4, of which 3 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | fullscreen capture: PrintScreen stitches both displays of the negative-origin layout into one 700 x 300 … | F-CAP-06 FS-05-01 | a fullscreen capture saves the exact pixels of the fixture and adds a task | DONE | check | Pair by order; confirm it checks the same thing. |
| 2 | active monitor follows the cursor: captures the display under the cursor | F-CAP-08 | — | NO ROW | — | No Rust row names this case. |
| 3 | active monitor follows the cursor: captures the other display when the cursor moves there | F-CAP-08 | — | NO ROW | — | No Rust row names this case. |
| 4 | window captures: ActiveWindow saves the window's rectangle and asks the capturer for that window | F-CAP-10 F-CAP-11 F-CAP-14 FS-05-07 | — | NO ROW | — | No Rust row names this case. |
| 5 | window captures: CustomWindow captures the window with the configured title | F-CAP-10 F-CAP-11 F-CAP-14 FS-05-07 | — | NO ROW | — | No Rust row names this case. |
| 6 | window captures: CustomWindow with an unknown title shows the original message and creates no task | F-CAP-10 F-CAP-11 F-CAP-14 FS-05-07 | — | NO ROW | — | No Rust row names this case. |
| 7 | custom region: CustomRegion saves the configured rectangle, clipped to the virtual screen | F-CAP-12 | — | NO ROW | — | No Rust row names this case. |
| 8 | custom region: CustomRegion outside every display creates no task | F-CAP-12 | — | NO ROW | — | No Rust row names this case. |
| 9 | capture delay and the main window: ScreenshotDelay postpones the grab by the configured seconds | F-CAP-01 FS-05-02 | — | NO ROW | — | No Rust row names this case. |
| 10 | capture delay and the main window: jobs leave the main window alone | F-CAP-01 FS-05-02 | — | NO ROW | — | No Rust row names this case. |
| 11 | sound after capture: PlaySoundAfterCapture off keeps the capture silent | F-CAP-05 | — | NO ROW | — | No Rust row names this case. |
| 12 | client area and transparent window requests: CaptureTransparent asks for a transparent shot and the clie… | F-CAP-15 F-CAP-16 | — | NO ROW | — | No Rust row names this case. |
| 13 | captures started from the tray menu: Monitor ▸ 1. lists the displays in order and captures that display … | F-CAP-07 F-CAP-09 F-CAP-04 FS-05-09 | the tray capture menu lists the monitors and has every capture row | DONE | check | Pair by order; confirm it checks the same thing. |
| 14 | captures started from the tray menu: Window ▸ lists the open windows by title and captures the chosen one | F-CAP-07 F-CAP-09 F-CAP-04 FS-05-09 | — | NO ROW | — | No Rust row names this case. |
| 15 | toast auto-close: ToastWindowAutoHide closes the toast before the next capture | F-CAP-02 FS-05-02 | — | NO ROW | — | No Rust row names this case. |
| 16 | toast auto-close: without ToastWindowAutoHide the toast stays | F-CAP-02 FS-05-02 | — | NO ROW | — | No Rust row names this case. |

Unpaired Rust rows (2): a monitor capture and a second fullscreen each save a file; a real fullscreen capture saves a file or reports the missing permiss….


<a id="capture-overlay-old"></a>

#### capture-overlay.test.ts — 30 old cases · 29 DONE, 1 NOT RUN

Rust section: `capture-overlay` (card R5-18). Rust rows 32, of which 31 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | LastRegion without a remembered rectangle: opens the region overlay like Region does | F-CAP-13 FS-05-06 | last region without a memory opens the overlay | DONE | medium |  |
| 2 | frozen screen and drag creation: every display gets an overlay and a quick drag saves exactly the dragge… | F-RGN-01 F-RGN-04 FS-05-03 | a quick drag saves exactly the dragged rectangle | DONE | high |  |
| 3 | frozen screen and drag creation: Shift makes the selection square | F-RGN-01 F-RGN-04 FS-05-03 | shift makes the selection square | DONE | high |  |
| 4 | frozen screen and drag creation: Ctrl moves the selection while it is being created | F-RGN-01 F-RGN-04 FS-05-03 | ctrl moves the selection while it is created | DONE | high |  |
| 5 | adjust mode, Enter and double-click: without quick capture the selection stays; moving it and pressing E… | F-RGN-05 F-RGN-06 FS-05-03 | adjust mode moves the selection and enter saves it | DONE | medium |  |
| 6 | adjust mode, Enter and double-click: dragging a resize node changes the size | F-RGN-05 F-RGN-06 FS-05-03 | dragging a resize node changes the size | DONE | high |  |
| 7 | adjust mode, Enter and double-click: a double-click inside the selection confirms it | F-RGN-05 F-RGN-06 FS-05-03 | a double click inside the selection confirms it | DONE | high |  |
| 8 | Space and ~: Space captures the whole virtual screen | F-RGN-07 FS-05-03 | space captures the whole virtual screen | DONE | high |  |
| 9 | Space and ~: ~ captures the display under the pointer | F-RGN-07 FS-05-03 | tilde captures the display under the pointer | DONE | high |  |
| 10 | arrow keys: move the OS cursor by 1 pixel and by 10 with Shift | F-RGN-08 FS-05-12 | arrow keys warp the cursor | DONE | medium |  |
| 11 | Delete and Esc order: Delete clears the selection; Esc clears it first and cancels on the second press | F-RGN-09 FS-05-03 | delete and escape clear then cancel | DONE | medium |  |
| 12 | Tab and Ctrl+H: Tab selects the region tool and Ctrl+H toggles the toolbar flag | F-RGN-10 FS-05-03 | tab selects the region tool and ctrl h toggles the toolbar | DONE | high |  |
| 13 | mouse button actions: right-click with nothing selected cancels the capture | F-RGN-11 F-RGN-12 F-RGN-13 F-RGN-14 FS-05-03 | a right click with nothing selected cancels | DONE | high |  |
| 14 | mouse button actions: the middle button swaps the tool type | F-RGN-11 F-RGN-12 F-RGN-13 F-RGN-14 FS-05-03 | the middle button swaps the tool type | DONE | high |  |
| 15 | mouse button actions: X1 (CaptureFullscreen) saves the whole virtual screen | F-RGN-11 F-RGN-12 F-RGN-13 F-RGN-14 FS-05-03 | x1 saves the whole virtual screen | DONE | high |  |
| 16 | mouse button actions: X2 (CaptureActiveMonitor) saves the display of the overlay that was clicked | F-RGN-11 F-RGN-12 F-RGN-13 F-RGN-14 FS-05-03 | x2 saves the clicked display | DONE | high |  |
| 17 | mouse button actions: CaptureLastRegion on a button, and the LastRegion job, repeat the last rectangle (… | F-RGN-11 F-RGN-12 F-RGN-13 F-RGN-14 FS-05-03 | last region repeats the last rectangle | DONE | medium |  |
| 18 | what the overlay shows: the mouse wheel changes the magnifier pixel count by 2 | F-RGN-15 F-RGN-16 F-RGN-17 F-RGN-18 F-RGN-20 FS-05-13 | the wheel changes the magnifier pixel count | DONE | high |  |
| 19 | what the overlay shows: the magnifier can be switched off by option | F-RGN-15 F-RGN-16 F-RGN-17 F-RGN-18 F-RGN-20 FS-05-13 | the magnifier can be switched off | DONE | high |  |
| 20 | what the overlay shows: the info text expands a custom format with the colour tokens of the pixel under … | F-RGN-15 F-RGN-16 F-RGN-17 F-RGN-18 F-RGN-20 FS-05-13 | the info text expands a custom format | DONE | high |  |
| 21 | what the overlay shows: the dim strength darkens the frozen frame by that percentage | F-RGN-15 F-RGN-16 F-RGN-17 F-RGN-18 F-RGN-20 FS-05-13 | the dim strength darkens the frame | DONE | high |  |
| 22 | what the overlay shows: the centre crosshair and the screen crosshair draw white lines through the point… | F-RGN-15 F-RGN-16 F-RGN-17 F-RGN-18 F-RGN-20 FS-05-13 | the crosshair draws lines through the pointer | DONE | high |  |
| 23 | what the overlay shows: the selection label shows the size | F-RGN-15 F-RGN-16 F-RGN-17 F-RGN-18 F-RGN-20 FS-05-13 | the selection label shows the size | DONE | high |  |
| 24 | window detection: the smallest window under the pointer is highlighted and a click captures it with its … | F-RGN-03 F-RGN-21 FS-05-10 | the smallest window wins and a click captures it | DONE | medium |  |
| 25 | window detection: with window detection off nothing is highlighted | F-RGN-03 F-RGN-21 FS-05-10 | with window detection off nothing is highlighted | DONE | high |  |
| 26 | window detection: with control detection off only the window is found | F-RGN-03 F-RGN-21 FS-05-10 | with control detection off only the window is found | DONE | high |  |
| 27 | window detection: a drag of less than 5 px on a hovered window still captures the window | F-RGN-03 F-RGN-21 FS-05-10 | a tiny drag on a window captures the window | DONE | medium |  |
| 28 | fine rules of the overlay: keys in the first 500 ms are ignored | FS-05-10 | keys in the first 500 ms are ignored | DONE | high |  |
| 29 | fine rules of the overlay: right-press while creating cancels the creation only | FS-05-10 | a right press while creating cancels only the creation | DONE | high |  |
| 30 | active monitor mode: shows one overlay, on the display under the cursor | FS-05-11 | active monitor mode shows one overlay | NOT RUN | high | (no reason in the report) |

Unpaired Rust rows (2): an annotation drawn in the overlay is flattened into the saved file; the overlay appears within 150 ms of the request.


<a id="capture-scrolling-old"></a>

#### capture-scrolling.test.ts — 6 old cases · 6 NOT PORTED

Rust section: `capture-scrolling` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the scrolling loop: scrolls with the chosen method and amount, stitches the whole page and ends on an un… | F-SCR-02 F-SCR-03 F-SCR-04 FS-12-01 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | the scrolling loop: AutoScrollTop scrolls to the top before the first frame; the method and amount come … | F-SCR-02 F-SCR-03 F-SCR-04 FS-12-01 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | the scrolling loop: with AutoIgnoreBottomEdge off the stitched picture is never shorter than with it on | F-SCR-02 F-SCR-03 F-SCR-04 FS-12-01 | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | the result of a scrolling capture: Copy puts the stitched picture on the clipboard | F-SCR-06 FS-12-04 FS-12-05 | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | the result of a scrolling capture: AutoUpload runs the after-capture tasks at once: the picture is saved… | F-SCR-06 FS-12-04 FS-12-05 | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | the result of a scrolling capture: Upload runs the after-capture tasks on request | F-SCR-06 FS-12-04 FS-12-05 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="capture-warmup-old"></a>

#### capture-warmup.test.ts — 2 old cases · 2 NOT PORTED

Rust section: `capture-warmup` (card R5-18). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the capture path is warmed again: fixture captures have nothing to warm: a resume or an unlock sends the… | F-APP-01 PS-06 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | the capture path is warmed again: with the real helper: warmed at start, after a resume (once for resume… | F-APP-01 PS-06 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="capture-windows-old"></a>

#### capture-windows.test.ts — 7 old cases · 7 NOT PORTED

Rust section: `capture-windows` (card R5-18). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | scrolling capture window: o1/c01: opens empty and ready; Upload and Copy wait for a result; Options edit… | S-CAP-03 S-CAP-04 S-CAP-01 F-SCR-01 F-SCR-05 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | scrolling capture window: c02: cancelling the region overlay says the window selection was cancelled | S-CAP-03 S-CAP-04 S-CAP-01 F-SCR-01 F-SCR-05 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | scrolling capture window: c03/S-CAP-04: a captured region opens a topmost border around it for the captu… | S-CAP-03 S-CAP-04 S-CAP-01 F-SCR-01 F-SCR-05 | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | scrolling capture window: c04: a region with no window under it fails and keeps the result buttons off | S-CAP-03 S-CAP-04 S-CAP-01 F-SCR-01 F-SCR-05 | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | auto capture window: o1/c01: fullscreen is the default without a region; Start runs, counts and Stop ends | S-CAP-05 S-CAP-01 F-AUTO-01 F-AUTO-02 F-AUTO-03 | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | auto capture window: c02: Select region draws the region in the rectangle overlay and the custom region … | S-CAP-05 S-CAP-01 F-AUTO-01 F-AUTO-02 F-AUTO-03 | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | auto capture window: c03: the repeat time and the two checkboxes are saved | S-CAP-05 S-CAP-01 F-AUTO-01 F-AUTO-02 F-AUTO-03 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="checklist-page-old"></a>

#### checklist-page.test.ts — 2 old cases · 2 NOT RUN

Rust section: `checklist-page` (card R5-16). Rust rows 2, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the Refresh button in the card heading reads the permissions again and spins while it does |  | the refresh button in the card heading reads the permissions again and spi… | NOT RUN | high | needs a permission fake that changes while the app runs (`platform.fake.permissions.set`): B-19 follow-up |
| 2 | clicking the Microphone or Camera row, which have no button, opens its System Settings pane |  | clicking the microphone or camera row which have no button opens its syste… | NOT RUN | high | needs the Microphone and Camera rows reached by id on the Checklist page: B-19 follow-up |

<a id="common-dialogs-old"></a>

#### common-dialogs.test.ts — 2 old cases · 2 NOT RUN

Rust section: `common-dialogs` (card R5-16). Rust rows 2, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | error window for an unhandled exception: shows the message and details with Open log file, Continue and … | F-UI-20 | shows the message and details with open log file continue and quit continu… | NOT RUN | high | needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up |
| 2 | error window for an unhandled exception: Quit closes ShareX | F-UI-20 | quit closes sharex | NOT RUN | high | needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up |

<a id="common-windows-old"></a>

#### common-windows.test.ts — 11 old cases · 9 NOT RUN, 2 DONE

Rust section: `common-windows` (card R5-16). Rust rows 14, of which 5 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | print options and preview: o1/c01: opens with every option; Allow enlarge and Center depend on Auto scale | S-COM-07 F-UI-13 F-UI-20 | o1 c01 opens with every option allow enlarge and center depend on auto sca… | NOT RUN | high | needs the print options window (S-COM-07): B-48 |
| 2 | print options and preview: c02: the margin takes a number and the checkboxes keep their state | S-COM-07 F-UI-13 F-UI-20 | c02 the margin takes a number and the checkboxes keep their state | NOT RUN | high | needs the print options window (S-COM-07): B-48 |
| 3 | print options and preview: c03: Preview opens the preview window with the page canvas and Close closes it | S-COM-07 F-UI-13 F-UI-20 | c03 preview opens the preview window with the page canvas and close closes… | NOT RUN | high | needs the print preview window (S-COM-07a): B-48 |
| 4 | print options and preview: c04: Cancel closes the options window | S-COM-07 F-UI-13 F-UI-20 | c04 cancel closes the options window | NOT RUN | high | needs the print options window (S-COM-07): B-48 |
| 5 | screen recording options: o1/c01: has the four tabs; each opens its own panel | S-REC-03 F-REC-03 | o1 c01 has the four tabs each opens its own panel | NOT RUN | high | needs the screen recording options window (S-REC-03): B-36 |
| 6 | screen recording options: c02: a custom FFmpeg path is only editable when its checkbox is on | S-REC-03 F-REC-03 | c02 a custom ffmpeg path is only editable when its checkbox is on | NOT RUN | high | needs the screen recording options window (S-REC-03): B-36 |
| 7 | screen recording options: c03: the encoder choice shows its settings and a slow x264 preset warns | S-REC-03 F-REC-03 | c03 the encoder choice shows its settings and a slow x264 preset warns | NOT RUN | high | needs the screen recording options window (S-REC-03): B-36 |
| 8 | screen recording options: c04: the advanced tab previews the generated command and custom commands make … | S-REC-03 F-REC-03 | c04 the advanced tab previews the generated command and custom commands ma… | NOT RUN | high | needs the screen recording options window (S-REC-03): B-36 |
| 9 | screen recording options: c05: Reset options asks first; Cancel keeps the choice and Reset restores the … | S-REC-03 F-REC-03 | c05 reset options asks first cancel keeps the choice and reset restores th… | NOT RUN | high | needs the screen recording options window (S-REC-03): B-36 |
| 10 | input box and output box of a custom uploader: S-COM-02 o1/c01/c02: asks with the default value selected… | S-COM-02 S-COM-03 F-CU-06 F-UI-20 | s com 02 o1 c01 c02 asks with the default value selected ok sends the type… | DONE | high |  |
| 11 | input box and output box of a custom uploader: S-COM-03 c01/c02: shows the text read-only; Copy all puts… | S-COM-02 S-COM-03 F-CU-06 F-UI-20 | s com 03 c01 c02 shows the text read only copy all puts it on the clipboard | DONE | high |  |

Unpaired Rust rows (3): stop keeps the recorded file and closes the bar (`recording_bar`, fak…; abort removes the recording and closes the bar (`recording_bar`, fake…; s com 02 the default value is selected so typing replaces it.


<a id="cov-a-analyze-old"></a>

#### cov-a-analyze.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `cov-a-analyze` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | analyze image window: opened without a picture it shows the hint; Select image and Select region load pi… | S-TOOL-13 F-T-13 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | analyze image window: without a key it explains; with a key Analyze shows Thinking, the answer, the time… | S-TOOL-13 F-T-13 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | analyze options window: shows the provider cards, loads models from the host, tests the connection, and … | F-T-13 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-a-color-picker-old"></a>

#### cov-a-color-picker.test.ts — 6 old cases · 6 NOT PORTED

Rust section: `cov-a-color-picker` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | colour picker boxes, field and swatches: starts on red; the name, field, slider and markers show it; edi… | S-COM-06 F-T-24 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | colour picker boxes, field and swatches: the field and slider pick colours by pointer; the mode changes … | S-COM-06 F-T-24 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | colour picker boxes, field and swatches: palette tabs list recent and standard colours; a swatch becomes… | S-COM-06 F-T-24 | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | colour picker boxes, field and swatches: Pick from clipboard takes a colour on the clipboard and ignores… | S-COM-06 F-T-24 | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | colour picker boxes, field and swatches: in dialog mode OK hands the colour back and closes; Cancel clos… | S-COM-06 F-T-24 | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | screen colour picker preview box: shows the magnifier, the swatch and the info text next to the pointer;… | S-CAP-02 F-T-25 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-a-data-tools-old"></a>

#### cov-a-data-tools.test.ts — 9 old cases · 9 NOT PORTED

Rust section: `cov-a-data-tools` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the folder button opens the Models folder and a failed removal shows its reason in the notice |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | shows the empty hint, an error for a missing folder, the Browse picker and the busy state |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | the HTML card has its checkboxes, the custom CSS path follows its box, and the note announces the unview… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | the Text, XML and JSON cards show their own options |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | lists the groups, filters them with the search, shows the no-match message and confirms or cancels the s… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | shows the picture, the options and the result box; options are kept |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | Select image and Select region replace the picture; OCR help opens the documentation |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | the services picker, Open service and the editor (New, name, URL, Remove, Reset, Close) |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 9 | shows the intro, a loading row until the list arrives and then the table |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-a-image-tools-old"></a>

#### cov-a-image-tools.test.ts — 5 old cases · 5 NOT PORTED

Rust section: `cov-a-image-tools` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | combiner: options card, wrap box, Move up/down reorder the list, and there is no output card | F-T-09 S-TOOL-01 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | resizer: the size badge shows original → result, the output card holds the format, and JPEG offers a bac… | F-T-11 S-TOOL-03 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | converter: the PNG options include the bit depth with the original's three choices | F-T-12 S-TOOL-04 | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | a long run shows the progress bar and Stop; Stop ends the run before every file is written | F-T-11 S-TOOL-03 | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | comparer: the Image 1 box takes a typed path | F-T-14 S-TOOL-07 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-a-system-tools-old"></a>

#### cov-a-system-tools.test.ts — 10 old cases · 10 NOT PORTED

Rust section: `cov-a-system-tools` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | shows the title and detail of the chosen format, the text/image preview and the empty message |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | reports a missing file, runs with a progress bar and Stop cancels a long hash |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | a small file completes: the status says so and the progress bar is full |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | shows the header card and the empty state until a window is chosen |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | lists the highlighter settings and the toggle starts and stops it; this platform's button note matches t… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | each mode's controls change the state and the panel keeps the choices |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | the panel hides after idling and returns with the mouse |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | draws failed checks as markers, good ones as a line with the max label, and the range select is kept |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 9 | covers the frozen screen and paints a hover line that follows the pointer |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 10 | Scan screen reports no code on the plain fake display and Scan region scans the dragged area |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-b-auto-capture-old"></a>

#### cov-b-auto-capture.test.ts — 1 old cases · 1 NOT PORTED

Rust section: `cov-b-auto-capture` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | show the saved values, persist changes and are disabled while the run is active |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-b-gif-maker-old"></a>

#### cov-b-gif-maker.test.ts — 2 old cases · 2 NOT PORTED

Rust section: `cov-b-gif-maker` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | counts and lists images, orders them with Move down, previews two or more and shows delay-based summary |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | the delay changes the summary, loop and repeat are editable and the status reports the created GIF |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-b-gif-trimmer-old"></a>

#### cov-b-gif-trimmer.test.ts — 5 old cases · 5 NOT PORTED

Rust section: `cov-b-gif-trimmer` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a file that is not a GIF shows the error banner and keeps the controls locked |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | opening shows the picture, file, frame counter, full selection and timeline; stepping, seeking and Play … |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | Set start / Set end here, the time boxes and Reset change the selection and the duration |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | Save trimmed GIF writes the selection, reports Saved and enables Show output folder |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | a long re-encode shows the progress bar and Cancel in place of Save; Cancel is pressed and the export en… |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-b-recorder-old"></a>

#### cov-b-recorder.test.ts — 1 old cases · 1 NOT PORTED

Rust section: `cov-b-recorder` (card R8-09). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | after Stop of a GIF recording the bar shows the encoding state with a progress bar and an Abort button, … |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-b-remote-storage-old"></a>

#### cov-b-remote-storage.test.ts — 1 old cases · 1 NOT PORTED

Rust section: `cov-b-remote-storage` (card R7-17). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | provider, location, refresh, upload button/input, drop overlay and drop, table and the context menu |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-b-scrolling-old"></a>

#### cov-b-scrolling.test.ts — 1 old cases · 1 NOT PORTED

Rust section: `cov-b-scrolling` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the empty preview area, the stored values, Cancel and OK with every field changed |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-b-video-converter-old"></a>

#### cov-b-video-converter.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `cov-b-video-converter` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the status asks for a video first; the encoder list swaps the quality control; Browse fills the output f… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | a finished conversion reports the output in the status line |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | a running conversion shows the progress bar and Stop instead of Start; Stop ends it with 'Conversion sto… |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-b-video-player-old"></a>

#### cov-b-video-player.test.ts — 2 old cases · 2 NOT PORTED

Rust section: `cov-b-video-player` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the bar is always there; Loading shows while a video has not loaded and the frame controls wait for a fi… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | play, frame steps, time, seek, mute, volume and fullscreen work on a real video |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-b-video-thumbnailer-old"></a>

#### cov-b-video-thumbnailer.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `cov-b-video-thumbnailer` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the Thumbnails and Output cards edit their fields; the custom folder row follows the location |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | the contact sheet options appear with the switch and each field takes its value |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | while creating, the progress bar and status show and the fields lock; afterwards the status counts the f… |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-b-video-trimmer-old"></a>

#### cov-b-video-trimmer.test.ts — 4 old cases · 4 NOT PORTED

Rust section: `cov-b-video-trimmer` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a file the player cannot decode shows the play error banner and still names the file |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | shows file, position, timeline and duration; play, frame stepping, Set start / end here and Reset drive … |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | Save trimmed video writes the file, shows Saved and Show output folder reveals it |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | a running export shows the progress bar and Cancel instead of Save; Cancel stops it with 'Cancelled.' |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-c-application-settings-old"></a>

#### cov-c-application-settings.test.ts — 2 old cases · 1 DONE, 1 NOT RUN

Rust section: `cov-c-application-settings` (card R5-21). Rust rows 2, of which 1 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | rows select, Edit… and the close button of the overlay, the variable list and Remove work |  | rows select edit and the close button of the overlay the variable list and… | DONE | high |  |
| 2 | a search without a match shows the empty message and clearing it brings the page back |  | a search without a match shows the empty message and clearing it brings th… | NOT RUN | high | the navigation search filters page titles only and has no empty message: B-16 follow-up (R5-13 application settings window) |

<a id="cov-c-backup-old"></a>

#### cov-c-backup.test.ts — 3 old cases · 3 NOT RUN

Rust section: `cov-c-backup` (card R5-16). Rust rows 6, of which 3 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | an encrypted export with history imports back: the form asks for the password, offers the history and th… |  | an encrypted export with history imports back the form asks for the passwo… | NOT RUN | high | needs a native file dialog answer hook and a password-encrypted export (R5-13 gap): B-19 follow-up |
| 2 | Restart now relaunches the app and quits it |  | restart now relaunches the app and quits it | NOT RUN | high | needs a native file dialog answer hook and a relaunch recorder (R5-13 gap): B-19 follow-up |
| 3 | choosing a folder says to restart; choosing the same folder again says it could not be saved |  | choosing a folder says to restart choosing the same folder again says it c… | NOT RUN | high | First half ported as `personal_folder_chosen_in_the_folder_dialog_is_stored_and_the_dialog_says_to_restart` (app-lifecycle, red). Second half (same folder again says it … |

Unpaired Rust rows (3): an export with a password keeps the secrets out of the sxb in plain t…; an export with a password imports into an empty folder and the token …; an import with a wrong password is refused with import wrong password….


<a id="cov-c-custom-uploader-old"></a>

#### cov-c-custom-uploader.test.ts — 4 old cases · 4 DONE

Rust section: `cov-c-custom-uploader` (card R7-16). Rust rows 4, of which 4 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | each tab shows its own section panel and the Overview summarizes the endpoint |  | each tab shows its own section panel and the overview summarizes the endpo… | DONE | high |  |
| 2 | the Test tab lists a select per destination type holding the library's uploaders |  | the test tab lists a select per destination type holding the librarys uplo… | DONE | high |  |
| 3 | the guide button opens the custom uploader documentation in the browser |  | the guide button opens the custom uploader documentation in the browser | DONE | high |  |
| 4 | exporting a uploader that holds a credential opens the confirmation dialog; Cancel closes it |  | exporting a uploader that holds a credential opens the confirmation dialog… | DONE | high |  |

<a id="cov-c-destination-editors-old"></a>

#### cov-c-destination-editors.test.ts — 4 old cases · 4 DONE

Rust section: `cov-c-destination-editors` (card R7-16). Rust rows 6, of which 6 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | Refresh lists the folders; a click picks one, Open folder goes in, Back and Root go up; Use root folder … |  | box browser refresh lists the folders a click picks one open folder goes i… | DONE | high |  |
| 2 | a failed listing shows the message in the status line |  | box browser with no account a failed listing shows the message in the stat… | DONE | high |  |
| 3 | is disabled while disconnected and asks the provider for a new token when connected |  | is disabled while disconnected and asks the provider for a new token when … | DONE | high |  |
| 4 | selecting an FTP account shows its details; removing the last account hides them |  | selecting an ftp account shows its details removing the last account hides… | DONE | high |  |

Unpaired Rust rows (2): box browser refresh then a double click on a folder opens it; box browser with a listing choosing another page and coming back show….


<a id="cov-c-ffmpeg-options-old"></a>

#### cov-c-ffmpeg-options.test.ts — 11 old cases · 11 NOT PORTED

Rust section: `cov-c-ffmpeg-options` (card R8-09). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | lists the devices with a status line; Refresh reloads them; both sources are choice lists |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | x264: shows the title and hint, the preset and CRF; the bitrate checkbox swaps CRF for the bitrate box |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | Xvid: shows its quality box and clamps to the range |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | NVIDIA: shows preset and tune selects that change |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | AMD: shows usage and quality selects that change |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | Intel Quick Sync: shows its preset select |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | GIF: shows palette and dither; the Bayer scale only appears with the bayer dither |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | Animated WebP: says it needs no further settings |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 9 | each audio encoder shows its own setting and the encoder select switches between them |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 10 | an animated image format warns that it has no audio and locks the audio settings |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 11 | the additional arguments box keeps the typed text |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-c-hotkeys-old"></a>

#### cov-c-hotkeys.test.ts — 2 old cases · 2 DONE

Rust section: `cov-c-hotkeys` (card R5-17). Rust rows 2, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the job menu opens from a row's task button and closes after a choice; an edited workflow carries the pe… |  | the job menu opens from a row and an edited workflow has the marker | DONE | medium |  |
| 2 | Reset… asks first (Cancel keeps the list); removing every row shows the empty-list message |  | reset asks first and an empty list shows its message | DONE | high |  |

<a id="cov-c-import-integrations-old"></a>

#### cov-c-import-integrations.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `cov-c-import-integrations` (card R9-14). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | an import that throws shows the progress list and the failure message |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | Open Integration page closes the report and shows the Integration page |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | lists the integrations and shows the reason when a browser host manifest cannot be written |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-c-onboarding-old"></a>

#### cov-c-onboarding.test.ts — 5 old cases · 5 NOT RUN

Rust section: `cov-c-onboarding` (card R5-16). Rust rows 5, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | Skip closes the window and writes the marker like Continue |  | skip closes the window and writes the marker like continue | NOT RUN | high | needs the onboarding opened at start-up while a permission is missing (R5-15 gap): B-19 follow-up |
| 2 | granting Screen Recording while it is open offers a restart; Restart relaunches and quits the app |  | granting screen recording while it is open offers a restart restart relaun… | NOT RUN | high | needs a permission fake that changes while the app runs and the start-up onboarding: B-19 follow-up |
| 3 | opening the running app again (Dock icon) brings the onboarding back while Screen Recording is denied, a… |  | opening the running app again dock icon brings the onboarding back while s… | NOT RUN | high | needs the reopen event of the Dock icon and the start-up onboarding: B-19 follow-up |
| 4 | a second launch without arguments opens the onboarding again while a permission is missing; one that run… |  | a second launch without arguments opens the onboarding again while a permi… | NOT RUN | high | needs the second-launch path to open the onboarding: B-19 follow-up |
| 5 | the FFmpeg row names the program that was found |  | the ffmpeg row names the program that was found | NOT RUN | high | needs an FFmpeg fixture the Checklist page can find (`SHAREX_E2E_FFMPEG`): B-36 |

<a id="cov-c-pipeline-old"></a>

#### cov-c-pipeline.test.ts — 4 old cases · 2 DONE, 2 NOT RUN

Rust section: `cov-c-pipeline` (card R5-19). Rust rows 4, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the capture tab lists the capture flags and the upload tab lists the upload flags, each with its own list |  | the capture tab lists the capture flags and the upload tab lists the uploa… | DONE | high |  |
| 2 | a picture capture shows the image preview surface with its size badge |  | a picture capture shows the image preview surface with its size badge | DONE | high |  |
| 3 | lists the presets and Cancel answers the window and the task ends |  | lists the presets and cancel answers the window and the task ends | NOT RUN | high | the image effects choice window is not asked by the pipeline yet: B-14 follow-up (effects: B-24) |
| 4 | without presets the window says so |  | without presets the window says so | NOT RUN | high | the image effects choice window is not asked by the pipeline yet: B-14 follow-up (effects: B-24) |

<a id="cov-c-service-cards-old"></a>

#### cov-c-service-cards.test.ts — 9 old cases · 9 DONE

Rust section: `cov-c-service-cards` (card R5-21). Rust rows 9, of which 9 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | ImageShack: Log in needs both credentials, a refused login shows the message, the profile link opens |  | image shack log in needs both credentials a refused login shows the messag… | DONE | high |  |
| 2 | Pastebin card is the page card and Paste.ee shows Get user key that opens the authorization page |  | pastebin card is the page card and paste ee shows get user key that opens … | DONE | high |  |
| 3 | puush: email and password fields enable Log in; a login without a key shows the failure text |  | email and password fields enable log in a login without a key shows the fa… | DONE | high |  |
| 4 | a successful login stores the key, reports it and clears the password field |  | a successful login stores the key reports it and clears the password field | DONE | high |  |
| 5 | Pushbullet: the device picker lists the saved devices, picking saves the position, Refresh loads the list |  | pushbullet the device picker lists the saved devices picking saves the pos… | DONE | high |  |
| 6 | Imgur: without a connected account Refresh albums is disabled and the picker is empty |  | imgur without a connected account refresh albums is disabled and the picke… | DONE | high |  |
| 7 | MEGA: Log in is disabled without credentials; Disconnect clears a saved session |  | log in is disabled without credentials disconnect clears a saved session | DONE | high |  |
| 8 | a refused login shows MEGA's message under the card |  | a refused login shows mega s message under the card | DONE | high |  |
| 9 | Amazon S3: shows the endpoint presets, the console links and the preview; a preset fills the endpoint |  | shows the endpoint presets the console links and the preview a preset fill… | DONE | high |  |

<a id="cov-c-task-editors-old"></a>

#### cov-c-task-editors.test.ts — 6 old cases · 3 NOT RUN, 3 DONE

Rust section: `cov-c-task-editors` (card R5-21). Rust rows 6, of which 3 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the preview follows the pattern and the right-click menu appends a variable |  | the preview follows the pattern and the right click menu appends a variable | NOT RUN | high | the name pattern editor (preview and variable menu) is still the 'not available yet' placeholder: B-17 follow-up (R5-14 task settings custom editors) |
| 2 | shows the summary; the overlay lists the buttons, adds from the menu, moves up and down and shows the em… |  | shows the summary the overlay lists the buttons adds from the menu moves u… | DONE | high |  |
| 3 | Add, select, Update and Remove rows with the uploader and extension boxes |  | add select update and remove rows with the uploader and extension boxes | DONE | high |  |
| 4 | the editor validates name and path, saves a program, toggles it, duplicates, edits and removes it |  | the editor validates name and path saves a program toggles it duplicates e… | NOT RUN | high | the Rust editor saves through the approval overlay and has no per-row Active box, error labels or Duplicate round trip port yet: B-17 follow-up (R5-14 task settings acti… |
| 5 | the page shows the editor with its list and toolbar |  | the page shows the editor with its list and toolbar | DONE | high |  |
| 6 | a workflow's Task page lists every after-upload flag; the override switch enables them and a flag is sto… |  | a workflow s task page lists every after upload flag the override switch e… | NOT RUN | high | the workflow Task page opens from a hotkey row's Edit task, which needs the workflow editing flow: B-15 (pipeline and tasks E2E) |

<a id="cov-c-toolbar-old"></a>

#### cov-c-toolbar.test.ts — 3 old cases · 3 NOT RUN

Rust section: `cov-c-toolbar` (card R5-20). Rust rows 3, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | shows 'Drop to upload' while something is dragged over the strip and hides it when the drag leaves |  | shows drop to upload while something is dragged over the strip and hides i… | NOT RUN | high | toolbar not built (R9-07), no OS drag from the channel |
| 2 | lists one row per job of the toolbar in a list |  | lists one row per job of the toolbar in a list | NOT RUN | high | editor not built (R9-07) |
| 3 | the list shows the quick tasks, the dialog offers the upload tasks and Close closes the window |  | the list shows the quick tasks the dialog offers the upload tasks and clos… | NOT RUN | high | editor not built (R9-07) |

<a id="cov-d-dialogs-old"></a>

#### cov-d-dialogs.test.ts — 10 old cases · 10 NOT RUN

Rust section: `cov-d-dialogs` (card R5-16). Rust rows 10, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | shows the tile of the requested icon kind and none for a plain message |  | shows the tile of the requested icon kind and none for a plain message | NOT RUN | high | needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up |
| 2 | shows the message above the field; Cancel answers nothing and closes the dialog |  | shows the message above the field cancel answers nothing and closes the di… | NOT RUN | high | needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up |
| 3 | without a message no message line is rendered |  | without a message no message line is rendered | NOT RUN | high | needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up |
| 4 | lists one button per option (selectbox-<id>) and an option answers and closes |  | lists one button per option selectbox id and an option answers and closes | NOT RUN | high | needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up |
| 5 | a first connection asks to compare the fingerprint; a changed identity warns about interception |  | a first connection asks to compare the fingerprint a changed identity warn… | NOT RUN | high | needs the server trust window (S-NEW-10): B-30 |
| 6 | the email message field starts with the default body, is editable, and Send needs a recipient |  | the email message field starts with the default body is editable and send … | NOT RUN | high | needs the email upload window (S-DEST-03): B-30 |
| 7 | the YouTube description field starts with the default text and keeps what is typed |  | the youtube description field starts with the default text and keeps what … | NOT RUN | high | needs the YouTube upload window (S-DEST-04): B-30 |
| 8 | a file list shows every path in the files preview |  | a file list shows every path in the files preview | NOT RUN | high | needs the clipboard upload window (S-UPL-01): B-30 |
| 9 | a clipboard picture is previewed in the image surface |  | a clipboard picture is previewed in the image surface | NOT RUN | high | needs the clipboard upload window (S-UPL-01): B-30 |
| 10 | shows the uploaded picture in the preview pane |  | shows the uploaded picture in the preview pane | NOT RUN | high | needs the after-upload window (S-PIPE-03): B-30 |

<a id="cov-d-empty-states-old"></a>

#### cov-d-empty-states.test.ts — 9 old cases · 9 NOT RUN

Rust section: `cov-d-empty-states` (card R5-20). Rust rows 9, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a known kind without a registered screen renders the window-missing notice carrying the kind |  | a known kind without a registered screen renders the window missing notice… | NOT RUN | high | no open-window control method (R5-07 follow-up) |
| 2 | the theme root wraps every window |  | the theme root wraps every window | NOT RUN | high | no open-window method, one inspectable viewport (R5-07 follow-up) |
| 3 | a dialog window without a request is an empty placeholder |  | a dialog window without a request is an empty placeholder | NOT RUN | high | dialog window not built (R5-12) |
| 4 | a toast window without a toast is an empty placeholder |  | a toast window without a toast is an empty placeholder | NOT RUN | high | toast window not built (R5-12) |
| 5 | a response window without a stored response is empty |  | a response window without a stored response is empty | NOT RUN | high | response window not built (R7-13) |
| 6 | an after-upload window without a session is empty |  | an after upload window without a session is empty | NOT RUN | high | after-upload window not built (R5-12) |
| 7 | a pin window without an image shows the loading frame |  | a pin window without an image shows the loading frame | NOT RUN | high | pin window not built (R5-12) |
| 8 | the toast page hosts the sound player as a silent element (there is no sound window any more) |  | the toast page hosts the sound player as a silent element there is no soun… | NOT RUN | high | toast window not built (R5-12) |
| 9 | an idle region overlay page is the empty placeholder |  | an idle region overlay page is the empty placeholder | NOT RUN | high | region overlay not built (R5-11) |

<a id="cov-d-history-old"></a>

#### cov-d-history.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `cov-d-history` (card R7-17). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | shows the loading status until the rows arrive | F-HIST-03 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | a right click opens the context menu at the pointer and a click elsewhere closes it | F-HIST-06 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | the edit dialog lists every stored field and saves them back to the row | F-HIST-06 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-d-image-effects-old"></a>

#### cov-d-image-effects.test.ts — 10 old cases · 9 DONE, 1 NOT RUN

Rust section: `cov-d-image-effects` (card R6-07). Rust rows 10, of which 9 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the presets, effects and preview panels are there; the preview area is idle once rendered | F-FX-03 | the presets effects and preview panels are there the preview area is idle … | DONE | high |  |
| 2 | Open image… replaces the sample with the chosen picture | F-FX-03 | open image replaces the sample with the chosen picture | DONE | high |  |
| 3 | Load from clipboard takes the picture on the clipboard | F-FX-03 | load from clipboard takes the picture on the clipboard | DONE | high |  |
| 4 | Save image… writes the effected picture where the dialog says | F-FX-03 | save image writes the effected picture where the dialog says | DONE | high |  |
| 5 | Upload image sends the effected picture through a normal image task | F-FX-03 | upload image sends the effected picture through a normal image task | NOT RUN | high | (no reason in the report) |
| 6 | the page button opens the Image effects documentation in the browser | F-FX-03 | the page button opens the image effects documentation in the browser | DONE | high |  |
| 7 | Close closes the window | F-FX-03 | close closes the window | DONE | high |  |
| 8 | an effect without properties says so | F-FX-04 S-FX-01 | an effect without properties says so | DONE | high |  |
| 9 | the gradient editor of Draw border edits direction and colour stops | F-FX-04 S-FX-01 | the gradient editor of draw border edits direction and colour stops | DONE | high |  |
| 10 | package dialog Browse buttons | F-FX-05 S-FX-02 | browse fills the assets folder and the package file from the native dialogs | DONE | medium |  |

<a id="cov-d-main-window-old"></a>

#### cov-d-main-window.test.ts — 3 old cases · 2 DONE, 1 NOT RUN

Rust section: `cov-d-main-window` (card R5-20). Rust rows 3, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | shows the title bar with the app name and, with no tasks, the configured hotkeys as tips |  | shows the title bar with the app name and with no tasks the configured hot… | DONE | high |  |
| 2 | a running upload's tile has a progress bar that goes away when the task completes |  | a running upload s tile has a progress bar that goes away when the task co… | NOT RUN | high | needs capture fake (R5-10) and upload (R7-13) |
| 3 | a video file's tile has the play badge, and its right click opens the task menu |  | a video file s tile has the play badge and its right click opens the task … | DONE | high |  |

<a id="cov-d-pin-options-old"></a>

#### cov-d-pin-options.test.ts — 1 old cases · 1 DONE

Rust section: `cov-d-pin-options` (card R6-07). Rust rows 1, of which 1 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | shows the defaults, saves edited values and loads them again; Cancel keeps the saved ones |  | shows the defaults saves edited values and loads them again cancel keeps t… | DONE | high |  |

<a id="cov-d-print-old"></a>

#### cov-d-print.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `cov-d-print` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | settings-only mode: OK replaces Print and closes the window |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | printing mode: a failed print shows the message and keeps the window; a printed one closes it |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | preview: the page buttons are disabled for the single page and Print runs the job |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-d-response-old"></a>

#### cov-d-response.test.ts — 1 old cases · 1 NOT PORTED

Rust section: `cov-d-response` (card R7-16). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | Result is the default panel; Response info lists status and body and copies them; Response text formats … |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-d-start-screen-old"></a>

#### cov-d-start-screen.test.ts — 3 old cases · 2 DONE, 1 NOT RUN

Rust section: `cov-d-start-screen` (card R5-16). Rust rows 3, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the hero note names the platform |  | the hero note names the platform | DONE | high |  |
| 2 | theme and accent pickers save the choice; the follow-system switches lock them |  | theme and accent pickers save the choice the follow system switches lock t… | DONE | high |  |
| 3 | the run-at-startup switch reads and changes the startup integration |  | the run at startup switch reads and changes the startup integration | NOT RUN | high | the switch is disabled: the e2e build does not swap in the fake OS integration (`SHAREX_E2E_FAKE_INTEGRATION` is not consumed): B-51 |

<a id="cov-d-toast-viewer-old"></a>

#### cov-d-toast-viewer.test.ts — 2 old cases · 1 DONE, 1 NOT RUN

Rust section: `cov-d-toast-viewer` (card R5-19). Rust rows 2, of which 1 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the completion toast of an uploaded picture shows the picture as its thumbnail |  | the completion toast of an uploaded picture shows the picture as its thumb… | DONE | high |  |
| 2 | holds the picture; the wheel over the stage steps to the next picture of the folder |  | holds the picture the wheel over the stage steps to the next picture of th… | NOT RUN | high | the image viewer window is not built yet: B-28 |

<a id="cov-d-update-old"></a>

#### cov-d-update.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `cov-d-update` (card R9-14). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | lists the versions and shows the indeterminate checking bar while the feed is asked |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | asks the install question and the changelog link opens the release page |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | Yes swaps the question for the download status and shows the progress bar |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="cov-e-editor-canvas-old"></a>

#### cov-e-editor-canvas.test.ts — 10 old cases · 10 DONE

Rust section: `cov-e-editor-canvas` (card R6-07). Rust rows 10, of which 10 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | click A, type first, click B, type second, Ctrl+Enter → two Text annotations at the two points |  | click a type first click b type second ctrl enter two text annotations at … | DONE | high |  |
| 2 | a click just below a text being typed starts a third text instead of appending to the open box |  | a click just below a text being typed starts a third text instead of appen… | DONE | high |  |
| 3 | Enter adds a line; a click outside finishes the text, which stays drawn at its place and can be moved an… |  | enter adds a line a click outside finishes the text which stays drawn at i… | DONE | high |  |
| 4 | speech balloon: a drag or a plain click each start a new balloon with its own text | F-ED-09 | speech balloon a drag or a plain click each start a new balloon with its o… | DONE | high |  |
| 5 | right click lists every command with its shortcut hint; the scrim and a command close it |  | right click lists every command with its shortcut hint the scrim and a com… | DONE | high |  |
| 6 | crop bar: Apply crop crops to the region; Cancel drops it and keeps the picture | F-ED-26 S-ED-01 | apply crop crops to the region cancel drops it and keeps the picture | DONE | high |  |
| 7 | Delete removes the selection, Delete all clears every annotation; both are disabled when they cannot act | F-ED-05 S-ED-01 | delete removes the selection delete all clears every annotation both are d… | DONE | high |  |
| 8 | the File menu lists New, Open, Save, Save as and Exit; Exit closes the editor | F-ED-05 S-ED-01 | the file menu lists new open save save as and exit exit closes the editor | DONE | high |  |
| 9 | right click on Image effects lists the favourite effects; choosing one applies it | F-ED-05 S-ED-01 | right click on image effects lists the favourite effects choosing one appl… | DONE | high |  |
| 10 | bottom bar: shows the zoom list and the standalone actions; the zoom choice changes the canvas zoom | F-ED-03 S-ED-01 | shows the zoom list and the standalone actions the zoom choice changes the… | DONE | high |  |

<a id="cov-e-editor-panels-old"></a>

#### cov-e-editor-panels.test.ts — 11 old cases · 10 DONE, 1 NOT RUN

Rust section: `cov-e-editor-panels` (card R6-07). Rust rows 13, of which 11 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | lists the groups; right click adds / removes a favourite and removes a Recent entry |  | lists the groups right click adds removes a favourite and removes a recent… | DONE | high |  |
| 2 | an effect with parameters opens the dialog with its controls over a modal scrim; a click on the scrim ca… |  | an effect with parameters opens the dialog with its controls over a modal … | DONE | high |  |
| 3 | the Manipulations panel of the old design is not mounted: operations run from the effects browser |  | the manipulations panel of the old design is not mounted operations run fr… | DONE | high |  |
| 4 | Resize image: keep-ratio ties height to width, off decouples them; Cancel changes nothing |  | resize image keep ratio ties height to width off decouples them cancel cha… | DONE | high |  |
| 5 | Resize canvas: the side fields and the colour grow the canvas |  | resize canvas the side fields and the colour grow the canvas | DONE | high |  |
| 6 | Rotate custom angle: the angle and the resize-to-fit switch decide the new size |  | rotate custom angle the angle and the resize to fit switch decide the new … | DONE | high |  |
| 7 | Auto crop: the tolerance slider is in the dialog; Apply crops the uniform border |  | auto crop the tolerance slider is in the dialog apply crops the uniform bo… | DONE | high |  |
| 8 | the emoji summary follows the search and the group; the insert dialog closes with its X |  | the emoji summary follows the search and the group the insert dialog close… | DONE | high |  |
| 9 | with no recent files the hint shows; the X closes the editor |  | with no recent files the hint shows the x closes the editor | DONE | high |  |
| 10 | Browse… shows the chosen picture's path; the colour picker offers Pick color from screen |  | browse shows the chosen picture s path the colour picker offers pick color… | NOT RUN | high | (no reason in the report) |
| 11 | Move down puts a tool below its successor; the last row's button is disabled |  | move down puts a tool below its successor the last row s button is disabled | DONE | high |  |

Unpaired Rust rows (2): browse shows the chosen picture s path; the colour picker offers pick color from screen.


<a id="cov-e-navigation-old"></a>

#### cov-e-navigation.test.ts — 4 old cases · 4 DONE

Rust section: `cov-e-navigation` (card R5-20). Rust rows 4, of which 4 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a submenu's flyout lists its items; opening another row replaces it; Escape closes |  | a submenu s flyout lists its items opening another row replaces it escape … | DONE | high |  |
| 2 | the Tools grid has a cell per tool with its button; clicking outside closes the grid | S-SHELL-03 | s shell 03 the tools grid has a cell per tool with its button clicking out… | DONE | high |  |
| 3 | with Capture open, hovering Tools closes it and opens the Tools grid; hovering a plain row closes the po… |  | with capture open hovering tools closes it and opens the tools grid hoveri… | DONE | high |  |
| 4 | without an open popup hovering opens nothing; the window blur closes an open popup |  | without an open popup hovering opens nothing the window blur closes an ope… | DONE | high |  |

<a id="custom-uploader-old"></a>

#### custom-uploader.test.ts — 16 old cases · 16 DONE

Rust section: `custom-uploader` (card R7-16). Rust rows 17, of which 17 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | opens from the main navigation at 1120 × 760 (min 900 × 620) with the empty library and the 'applied imm… |  | opens from the main navigation at 1120 by 760 with the empty library and t… | DONE | high |  |
| 2 | New / Duplicate / Remove / search / Clear all edit the library saved on disk |  | new duplicate remove search and clear all edit the library saved on disk | DONE | high |  |
| 3 | every editor tab edits its fields: capabilities, method, parameters, headers, body types, response templ… |  | every editor tab edits its fields capabilities method parameters headers b… | DONE | high |  |
| 4 | Test runs each destination type against the mock host and shows the response; the text test asks for its… |  | test runs each destination type against the mock host and shows the respon… | DONE | high |  |
| 5 | opens with the sample response and the Result URL template, evaluates live as either changes, and Close … |  | the url syntax overlay opens with the sample response and the result url t… | DONE | high |  |
| 6 | imports .sxcu files by the picker; Export all writes them back and a re-import is equal |  | imports sxcu files by the picker export all writes them back and a re impo… | DONE | high |  |
| 7 | an imported Authorization header goes to the secure store, not the JSON; exporting it warns before writi… |  | an imported authorization header goes to the secure store not the json exp… | DONE | high |  |
| 8 | one button per option in a 'ShareX - Select' window; the clicked option goes into the request |  | select asks through the parser select window one button per option in a sh… | DONE | high |  |
| 9 | Yes adds it and makes it the active uploader for its types, switching the default destinations |  | opening a sxcu from the os yes adds it and makes it the active uploader fo… | DONE | high |  |
| 10 | No only adds it; Cancel imports nothing |  | opening a sxcu from the os no only adds it cancel imports nothing | DONE | high |  |
| 11 | multipart image: the file goes as the form name, {filename} is URL-encoded in the URL only, parameters a… |  | multipart image the file goes as the form name filename is url encoded in … | DONE | high |  |
| 12 | form text, JSON URL shortener and binary file bodies have their content types and payloads |  | form text json url shortener and binary file bodies have their content typ… | DONE | high |  |
| 13 | Data bodies: {input} is JSON-escaped in a JSON body and XML-escaped in an XML body; other {…} stays text |  | data bodies input is json escaped in a json body and xml escaped in an xml… | DONE | high |  |
| 14 | an image multipart without a form name fails before sending; a text multipart without one sends only its… |  | an image multipart without a form name fails before sending a text multipa… | DONE | high |  |
| 15 | an empty URL template uses the body; an error message template maps the error; a body that is not JSON s… |  | an empty url template uses the body an error message template maps the err… | DONE | high |  |
| 16 | a query string moves into Parameters; a 13.x file's $…$ syntax is migrated and uploads; a 12.3.1 file is… |  | importing old files a query string moves into parameters a 13x files dolla… | DONE | high |  |

Unpaired Rust rows (1): opening a sxcu from the os that cannot be read or is not supported as….


<a id="destination-account-files-old"></a>

#### destination-account-files.test.ts — 3 old cases · 3 DONE

Rust section: `destination-account-files` (card R7-16). Rust rows 3, of which 3 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | MediaFire file destination › the service gets its request sequence and the link it answered is copied | F-DST-034 | mediafire gets a session token posts the file polls the upload and copies … | DONE | medium |  |
| 2 | Pushbullet file destination › the service gets its request sequence and the link it answered is copied | F-DST-035 | pushbullet requests the upload posts the file to the slot then pushes it a… | DONE | medium |  |
| 3 | SendSpace file destination › the service gets its request sequence and the link it answered is copied | F-DST-036 | sendspace asks the anonymous upload info then posts the file and copies th… | DONE | medium |  |

<a id="destination-cloud-files-old"></a>

#### destination-cloud-files.test.ts — 5 old cases · 5 DONE

Rust section: `destination-cloud-files` (card R7-16). Rust rows 5, of which 5 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | OneDrive file destination › the service gets its request sequence with its credentials and the link is c… | F-DST-023 | onedrive creates the upload session puts the file then creates the share l… | DONE | medium |  |
| 2 | Box file destination › the service gets its request sequence with its credentials and the link is copied | F-DST-026 | box posts the file with the bearer token then shares the answered file and… | DONE | medium |  |
| 3 | Google Cloud Storage file destination › the service gets its request sequence with its credentials and t… | F-DST-029 | google cloud storage posts the object with the bearer token and copies the… | DONE | medium |  |
| 4 | Azure Storage file destination › the service gets its request sequence with its credentials and the link… | F-DST-030 | azure storage puts the blob signed with the shared key and copies the blob… | DONE | medium |  |
| 5 | Backblaze B2 file destination › the service gets its request sequence with its credentials and the link … | F-DST-031 | backblaze b2 authorizes looks up the bucket asks the upload url posts the … | DONE | medium |  |

<a id="destination-file-hosts-old"></a>

#### destination-file-hosts.test.ts — 9 old cases · 9 DONE

Rust section: `destination-file-hosts` (card R7-16). Rust rows 9, of which 9 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | Puush file destination › the file reaches the service host as the service expects it and the answered li… | F-DST-025 | puush posts the file with the api key and copies the answered link | DONE | medium |  |
| 2 | Hostr (Localhostr) file destination › the file reaches the service host as the service expects it and th… | F-DST-037 | hostr posts the file with basic authentication and copies the answered href | DONE | medium |  |
| 3 | Lambda file destination › the file reaches the service host as the service expects it and the answered l… | F-DST-038 | lambda puts the file with the api key and copies the upload url with the a… | DONE | medium |  |
| 4 | img.fish file destination › the file reaches the service host as the service expects it and the answered… | F-DST-039 | imgfish posts the file with the id length and the api key header and copie… | DONE | medium |  |
| 5 | Pomf file destination › the file reaches the service host as the service expects it and the answered lin… | F-DST-040 | pomf posts the file as files and copies the result url with the answered f… | DONE | medium |  |
| 6 | Uguu file destination › the file reaches the service host as the service expects it and the answered lin… | F-DST-041 | uguu posts the file as files with the text output and copies the answered … | DONE | medium |  |
| 7 | s-ul.eu file destination › the file reaches the service host as the service expects it and the answered … | F-DST-044 | sul posts the file with the api key and wizard and copies the link built f… | DONE | medium |  |
| 8 | LobFile (Lithiio) file destination › the file reaches the service host as the service expects it and the… | F-DST-045 | lobfile posts the file with the api key and copies the answered url | DONE | medium |  |
| 9 | transfer.sh file destination › the file reaches the service host as the service expects it and the answe… | F-DST-046 | transfersh posts the file as file and copies the answered link | DONE | medium |  |

<a id="destination-hosted-files-old"></a>

#### destination-hosted-files.test.ts — 5 old cases · 5 DONE

Rust section: `destination-hosted-files` (card R7-16). Rust rows 5, of which 5 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | ownCloud file destination › the service gets its request sequence with its credentials and the answered … | F-DST-032 | owncloud puts the file with basic authentication then creates the share an… | DONE | medium |  |
| 2 | Immich file destination › the service gets its request sequence with its credentials and the link is cop… | F-DST-033 | immich posts the asset with the api key and copies the photo page of the a… | DONE | medium |  |
| 3 | Seafile file destination › the service gets its request sequence with its credentials and the link is co… | F-DST-042 | seafile asks the upload link posts the file then creates the shared link a… | DONE | medium |  |
| 4 | Streamable file destination › the service gets its request sequence with its credentials and the link is… | F-DST-043 | streamable posts the video with basic authentication then polls the shortc… | DONE | medium |  |
| 5 | Plik file destination › the service gets its request sequence with its credentials and the link is copied | F-DST-047 | plik creates the upload with the api token then posts the file with the up… | DONE | medium |  |

<a id="destination-image-hosts-old"></a>

#### destination-image-hosts.test.ts — 4 old cases · 4 DONE

Rust section: `destination-image-hosts` (card R7-16). Rust rows 4, of which 4 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | Flickr image destination › the capture reaches the service host as the service expects it and the answer… | F-DST-003 | flickr uploads the photo with oauth and title and copies the largest size … | DONE | medium |  |
| 2 | Photobucket image destination › the capture reaches the service host as the service expects it and the a… | F-DST-004 | photobucket uploads to the account subdomain with album and type and copie… | DONE | medium |  |
| 3 | Chevereto image destination › the capture reaches the service host as the service expects it and the ans… | F-DST-005 | chevereto uploads the source with key and format and copies the direct ima… | DONE | medium |  |
| 4 | vgy.me image destination › the capture reaches the service host as the service expects it and the answer… | F-DST-006 | vgyme uploads the file with the user key and copies the image link | DONE | medium |  |

<a id="destination-sharing-old"></a>

#### destination-sharing.test.ts — 17 old cases · 17 DONE

Rust section: `destination-sharing` (card R7-16). Rust rows 17, of which 17 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | Facebook sharing service › opens the service's share page with the uploaded link encoded in it | F-DST-067 | facebook opens the share page with the uploaded link encoded in it | DONE | high |  |
| 2 | Reddit sharing service › opens the service's share page with the uploaded link encoded in it | F-DST-068 | reddit opens the share page with the uploaded link encoded in it | DONE | high |  |
| 3 | Pinterest sharing service › opens the service's share page with the uploaded link encoded in it | F-DST-069 | pinterest opens the share page with the uploaded link encoded in it | DONE | high |  |
| 4 | Tumblr sharing service › opens the service's share page with the uploaded link encoded in it | F-DST-070 | tumblr opens the share page with the uploaded link encoded in it | DONE | high |  |
| 5 | LinkedIn sharing service › opens the service's share page with the uploaded link encoded in it | F-DST-071 | linkedin opens the share page with the uploaded link encoded in it | DONE | high |  |
| 6 | StumbleUpon sharing service › opens the service's share page with the uploaded link encoded in it | F-DST-072 | stumbleupon opens the share page with the uploaded link encoded in it | DONE | high |  |
| 7 | Delicious sharing service › opens the service's share page with the uploaded link encoded in it | F-DST-073 | delicious opens the share page with the uploaded link encoded in it | DONE | high |  |
| 8 | VK sharing service › opens the service's share page with the uploaded link encoded in it | F-DST-074 | vk opens the share page with the uploaded link encoded in it | DONE | high |  |
| 9 | GoogleImageSearch sharing service › opens the service's share page with the uploaded link encoded in it | F-DST-076 | google image search opens the share page with the uploaded link encoded in… | DONE | high |  |
| 10 | BingVisualSearch sharing service › opens the service's share page with the uploaded link encoded in it | F-DST-077 | bing visual search opens the share page with the uploaded link encoded in … | DONE | high |  |
| 11 | Pushbullet sharing service › pushes the uploaded link to the selected device | F-DST-075 | pushbullet pushes the uploaded link to the selected device | DONE | high |  |
| 12 | Email sharing service › asks for the recipient before anything is sent | F-DST-066 | email asks for the recipient before anything is sent | DONE | high |  |
| 13 | share URL task › a URL on the clipboard is shared without uploading anything and without a completion to… | F-UP-18 | a clipboard url is shared without uploading anything and without a complet… | DONE | high |  |
| 14 | custom URL sharing service › sends the uploaded link to the user's sharing URL | F-DST-078 | a custom sharing service sends the uploaded link to the users sharing url | DONE | high |  |
| 15 | custom uploaders › the custom uploader takes an image, a text, a file and a URL to shorten, each as its … | F-DST-007 F-DST-019 F-DST-051 F-DST-065 | the custom uploader takes an image a text a file and a url to shorten each… | DONE | high |  |
| 16 | FileUploader redirect destinations › an image or text sent to the FileUploader destination goes to the f… | F-DST-008 F-DST-020 | an image or text sent to the file uploader destination goes to the file de… | DONE | high |  |
| 17 | SharedFolder file destination › copies the file into the account's folder and copies the address built f… | F-DST-049 | a shared folder copies the file into the folder and copies the address bui… | DONE | high |  |

<a id="destination-shorteners-old"></a>

#### destination-shorteners.test.ts — 13 old cases · 13 DONE

Rust section: `destination-shorteners` (card R7-16). Rust rows 13, of which 13 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | is.gd URL shortener › the URL reaches the service host and the answered short link is copied | F-DST-053 | isgd gets the simple format with the url and copies the answered short link | DONE | medium |  |
| 2 | v.gd URL shortener › the URL reaches the service host and the answered short link is copied | F-DST-054 | vgd gets the simple format and copies the answered short link | DONE | medium |  |
| 3 | TinyURL URL shortener › the URL reaches the service host and the answered short link is copied | F-DST-055 | tinyurl gets the url and copies the answered short link | DONE | high |  |
| 4 | TURL URL shortener › the URL reaches the service host and the answered short link is copied | F-DST-056 | turl gets the url and copies the link built from the success code | DONE | medium |  |
| 5 | YOURLS URL shortener › the URL reaches the service host and the answered short link is copied | F-DST-057 | yourls posts the signature and the shorturl action and copies the answered… | DONE | high |  |
| 6 | qr.net URL shortener › the URL reaches the service host and the answered short link is copied | F-DST-058 | qr net gets the longurl and copies the url of the answered json | DONE | medium |  |
| 7 | vurl URL shortener › the URL reaches the service host and the answered short link is copied | F-DST-059 | vurl gets the url and copies the answered short link | DONE | high |  |
| 8 | 2.gp URL shortener › the URL reaches the service host and the answered short link is copied | F-DST-060 | two gp gets the longurl and copies the url of the answered json | DONE | medium |  |
| 9 | Polr URL shortener › the URL reaches the service host and the answered short link is copied | F-DST-061 | polr gets the key and the url from the configured api and copies the answe… | DONE | high |  |
| 10 | Firebase Dynamic Links URL shortener › the URL reaches the service host and the answered short link is c… | F-DST-062 | firebase posts the key and the link domain and copies the answered short l… | DONE | high |  |
| 11 | Kutt URL shortener › the URL reaches the service host and the answered short link is copied | F-DST-063 | kutt posts the target to the hosts links api and copies the answered link | DONE | medium |  |
| 12 | Zero Width Shortener URL shortener › the URL reaches the service host and the answered short link is cop… | F-DST-064 | zero width posts the url to the default api and copies the link built from… | DONE | medium |  |
| 13 | Bitly URL shortener › the URL reaches the service host and the answered short link is copied | F-DST-052 | bitly posts the long url and the domain with the account and copies the an… | DONE | medium |  |

<a id="destination-text-hosts-old"></a>

#### destination-text-hosts.test.ts — 9 old cases · 9 DONE

Rust section: `destination-text-hosts` (card R7-16). Rust rows 9, of which 9 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | Paste2 text destination › the clipboard text reaches the service host as the service expects it | F-DST-010 | paste2 posts the text with the lang field | DONE | medium |  |
| 2 | Slexy text destination › the clipboard text reaches the service host as the service expects it | F-DST-011 | slexy posts the text with the raw paste and permissions fields | DONE | medium |  |
| 3 | Paste.ee text destination › the clipboard text reaches the service host as the service expects it | F-DST-012 | paste ee posts the sections with the auth token and copies the answered li… | DONE | medium |  |
| 4 | GitHub Gist text destination › the clipboard text reaches the service host as the service expects it | F-DST-013 | gist posts a public gist with the token and copies the answered link | DONE | medium |  |
| 5 | Upaste text destination › the clipboard text reaches the service host as the service expects it | F-DST-014 | upaste posts the text with the privacy field and the user key and copies t… | DONE | medium |  |
| 6 | Hastebin text destination › the clipboard text reaches the service host as the service expects it | F-DST-015 | hastebin posts the text to the custom domain and copies the domain with th… | DONE | medium |  |
| 7 | OneTimeSecret text destination › the clipboard text reaches the service host as the service expects it | F-DST-016 | onetimesecret posts the secret with basic authentication and copies the se… | DONE | medium |  |
| 8 | Pastie text destination › the clipboard text reaches the service host as the service expects it | F-DST-017 | pastie posts the body and restricted form fields for a private paste | DONE | medium |  |
| 9 | PrivateBin text destination › the clipboard text reaches the service host as the service expects it | F-DST-018 | privatebin posts an encrypted v2 paste with the one week expiry and the js… | DONE | medium |  |

<a id="destinations-old"></a>

#### destinations.test.ts — 18 old cases · 18 DONE

Rust section: `destinations` (card R7-16). Rust rows 23, of which 23 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | opens from the main navigation with its title and size, and every page opens with its status card |  | opens from the main navigation with its title and size and every page open… | DONE | high |  |
| 2 | the FTP account list adds, duplicates and removes accounts in the saved file; the empty list says so |  | the ftp account list adds duplicates and removes accounts in the saved fil… | DONE | high |  |
| 3 | the waiting window shows while the browser runs; a wrong state fails without a token, the right one stor… |  | oauth loopback the waiting window shows while the browser runs a wrong sta… | DONE | high |  |
| 4 | Cancel stops the waiting window and leaves the account as it was |  | oauth loopback cancel stops the waiting window and leaves the account as i… | DONE | high |  |
| 5 | Open authorization page opens the provider; a refused code is an error, an accepted one connects the acc… |  | paste code open authorization page opens the provider a refused code is an… | DONE | high |  |
| 6 | an expired token is refreshed before the upload goes out; a refused refresh fails the task with the error |  | token refresh an expired token is refreshed before the upload goes out a r… | DONE | high |  |
| 7 | error −26 opens the code prompt; the code goes with the next login; Cancel closes it |  | mega login with the two factor prompt error 26 opens the code prompt the c… | DONE | high |  |
| 8 | Pastebin logs in to a user key; Paste.ee, ImageShack and Amazon S3 links open; S3 shows the live preview… |  | service cards pastebin logs in to a user key paste ee image shack and amaz… | DONE | high |  |
| 9 | shows host, port and the new fingerprint; Cancel upload keeps the file, Trust and continue uploads and p… |  | the server trust prompt shows host port and the new fingerprint cancel upl… | DONE | high |  |
| 10 | opens from the FTP page; lists, creates a folder, filters, sorts and goes up on the SFTP account |  | the remote storage browser opens from the ftp page lists creates a folder … | DONE | high |  |
| 11 | an Email upload asks for the address; Cancel sends nothing, Send hands the message to the SMTP server |  | an email upload asks for the address cancel sends nothing send hands the m… | DONE | high |  |
| 12 | with Show dialog on, an upload asks for title, description and visibility; OK sends them, Cancel sends n… |  | with show dialog on an upload asks for title description and visibility ok… | DONE | high |  |
| 13 | opens from the task menu; the result buttons follow the values; the response text formats as JSON |  | the response window opens from the task menu the result buttons follow the… | DONE | high |  |
| 14 | the PIN connects the account; an upload refused for an invalid token refreshes once and is sent again |  | imgur pin the pin connects the account an upload refused for an invalid to… | DONE | high |  |
| 15 | Open asks for a request token and opens the authorize page; the verification code is exchanged for the a… |  | oauth 1 verifier open asks for a request token and opens the authorize pag… | DONE | high |  |
| 16 | an unconfigured FTP or custom uploader is neither ready on its page nor offered before upload; configure… |  | configuration checks page status and the before upload list | DONE | check | Pair by order; confirm it checks the same thing. |
| 17 | the override index picks the second custom uploader and the second FTP account instead of the selected o… |  | the override index picks the second custom uploader and the second ftp acc… | DONE | high |  |
| 18 | each Debug ▸ Test entry sends its request to the chosen destination; all are disabled while uploads are … |  | each debug test entry sends its request to the chosen destination all are … | DONE | high |  |

Unpaired Rust rows (5): token refresh a refreshed token outlives the upload and the settings …; a reset cancels a waiting sign in closes its window and leaves no job…; an ftp account without a name is listed by its host else by its posit…; the ftp account list rows read the name and duplicate saves name copy…; response window panels result is the default response info lists stat….


<a id="editor-annotations-old"></a>

#### editor-annotations.test.ts — 1 old cases · 1 DONE

Rust section: `editor-annotations` (card R6-07). Rust rows 1, of which 1 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | draws, moves, edits text and undoes; the saved picture shows the result |  | draws moves edits text and undoes the saved picture shows the result | DONE | high |  |

<a id="editor-background-old"></a>

#### editor-background.test.ts — 2 old cases · 2 DONE

Rust section: `editor-background` (card R6-07). Rust rows 2, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | opens from the toolbar; Continue returns the picture framed by a red margin |  | opens from the toolbar continue returns the picture framed by a red margin | DONE | high |  |
| 2 | opens the panel by itself; every type, slider, smart padding and ratio drives core; Continue saves the f… |  | opens the panel by itself every type slider smart padding and ratio drives… | DONE | high |  |

<a id="editor-canvas-old"></a>

#### editor-canvas.test.ts — 1 old cases · 1 DONE

Rust section: `editor-canvas` (card R6-07). Rust rows 2, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | draws a rectangle with the mouse through CanvasKit and shows it on the canvas; the wheel zooms |  | draws a rectangle with the mouse through canvaskit and shows it on the can… | DONE | high |  |

Unpaired Rust rows (1): opens un maximized wide enough for the whole toolbar and shows every ….


<a id="editor-effects-old"></a>

#### editor-effects.test.ts — 2 old cases · 2 DONE

Rust section: `editor-effects` (card R6-07). Rust rows 2, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | applies an immediate effect, a previewable effect with parameters and a raster effect; undo restores the… |  | applies an immediate effect a previewable effect with parameters and a ras… | DONE | high |  |
| 2 | the browser lists the live effects of the original: 32 adjustments, 32 manipulations, 13 drawings and 15… |  | the browser lists the live effects of the original 32 adjustments 32 manip… | DONE | high |  |

<a id="editor-operations-old"></a>

#### editor-operations.test.ts — 1 old cases · 1 NO ROW

Rust section: `editor-operations` (card R6-07). Rust rows 2, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | rotate 90°, resize image, undo and Continue change the saved picture's size |  | — | NO ROW | — | No Rust row names this case. |

Unpaired Rust rows (2): the beautifier job opens the background panel; the effects button opens the effects browser.


<a id="editor-pickers-old"></a>

#### editor-pickers.test.ts — 1 old cases · 1 DONE

Rust section: `editor-pickers` (card R6-07). Rust rows 1, of which 1 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the Emoji tool picks a glyph from the catalog and the Cursor tool places a cursor picture |  | the emoji tool picks a glyph from the catalog and the cursor tool places a… | DONE | high |  |

<a id="editor-save-as-old"></a>

#### editor-save-as.test.ts — 1 old cases · 1 DONE

Rust section: `editor-save-as` (card R6-07). Rust rows 1, of which 1 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | JPEG, GIF, BMP and PNG files carry their format's signature and decode to the 400 × 300 picture, with no… |  | jpeg gif bmp and png files carry their format s signature and decode to th… | DONE | high |  |

<a id="editor-start-and-dialogs-old"></a>

#### editor-start-and-dialogs.test.ts — 18 old cases · 16 DONE, 2 NOT RUN

Rust section: `editor-start-and-dialogs` (card R6-07). Rust rows 21, of which 19 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | New opens the New Image dialog; Cancel returns to the start screen; OK creates a solid picture of the ch… |  | new opens the new image dialog cancel returns to the start screen ok creat… | DONE | high |  |
| 2 | a transparent New image is fully transparent |  | a transparent new image is fully transparent | DONE | high |  |
| 3 | Open loads the chosen file (a cancelled dialog keeps the start screen); the file is listed under Recent … |  | open loads the chosen file a cancelled dialog keeps the start screen the f… | DONE | high |  |
| 4 | a Recent file that no longer exists shows the original's status and leaves the list |  | a recent file that no longer exists shows the original s status and leaves… | DONE | high |  |
| 5 | Paste without a picture shows the status; with a picture it loads it |  | paste without a picture shows the status with a picture it loads it | DONE | high |  |
| 6 | Exit on the start screen closes the editor |  | exit on the start screen closes the editor | DONE | high |  |
| 7 | the URL box is prefilled from a clipboard URL; Load downloads and opens the picture; Cancel hides the box |  | the url box is prefilled from a clipboard url load downloads and opens the… | DONE | high |  |
| 8 | an empty box disables Load; a non-web URL, a 404 and a non-picture answer show the original's messages |  | an empty box disables load a non web url a 404 and a non picture answer sh… | DONE | high |  |
| 9 | a dirty editor asks before closing: Cancel stays, No closes without saving |  | a dirty editor asks before closing cancel stays no closes without saving | DONE | high |  |
| 10 | Yes saves the picture, then closes |  | yes saves the picture then closes | DONE | high |  |
| 11 | with ShowExitConfirmation off a dirty editor closes at once |  | with showexitconfirmation off a dirty editor closes at once | DONE | high |  |
| 12 | the Image tool asks where to put the picture: centre keeps the canvas, below and right grow it |  | the image tool asks where to put the picture centre keeps the canvas below… | DONE | high |  |
| 13 | with ShowInsertImageDialog off the picture goes to the centre without asking |  | with showinsertimagedialog off the picture goes to the centre without aski… | DONE | high |  |
| 14 | lists every emoji, narrows by group, shows the empty state for no match, and Cancel places nothing |  | lists every emoji narrows by group shows the empty state for no match and … | DONE | high |  |
| 15 | Save without a path writes the name pattern into the screenshots folder; Save as writes the chosen JPEG;… |  | save without a path writes the name pattern into the screenshots folder sa… | DONE | high |  |
| 16 | Upload runs an image task that sends the picture to the image destination |  | upload runs an image task that sends the picture to the image destination | NOT RUN | high | (no reason in the report) |
| 17 | Pin opens a pinned window with the picture; Print opens the print options |  | pin opens a pinned window with the picture print opens the print options | NOT RUN | high | (no reason in the report) |
| 18 | with AutoCloseEditorOnTask a task action closes the editor; with AutoCopyImageToClipboard the loaded pic… |  | with autocloseeditorontask a task action closes the editor with autocopyim… | DONE | high |  |

Unpaired Rust rows (3): a picture dropped on an open editor asks where to put it; a picture dropped on the start screen opens without binding its file; with showinsertimagedialog off dropped pictures go to the centre with….


<a id="editor-tool-matrix-old"></a>

#### editor-tool-matrix.test.ts — 24 old cases · 14 NO ROW, 9 DONE, 1 NOT RUN

Rust section: `editor-tool-matrix` (card R6-07). Rust rows 12, of which 11 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | Rectangle: the options bar shows its options; each control changes the style; the new Rectangle carries … |  | — | NO ROW | — | No Rust row names this case. |
| 2 | Ellipse: the options bar shows its options; each control changes the style; the new Ellipse carries them |  | — | NO ROW | — | No Rust row names this case. |
| 3 | Line: the options bar shows its options; each control changes the style; the new Line carries them |  | — | NO ROW | — | No Rust row names this case. |
| 4 | Arrow: the options bar shows its options; each control changes the style; the new Arrow carries them |  | — | NO ROW | — | No Rust row names this case. |
| 5 | Freehand: the options bar shows its options; each control changes the style; the new Freehand carries th… |  | — | NO ROW | — | No Rust row names this case. |
| 6 | Text: the options bar shows its options; each control changes the style; the new Text carries them |  | — | NO ROW | — | No Rust row names this case. |
| 7 | SpeechBalloon: the options bar shows its options; each control changes the style; the new SpeechBalloon … |  | — | NO ROW | — | No Rust row names this case. |
| 8 | Step: the options bar shows its options; each control changes the style; the new Number carries them |  | — | NO ROW | — | No Rust row names this case. |
| 9 | Cursor: the options bar shows its options; each control changes the style; the new Cursor carries them |  | — | NO ROW | — | No Rust row names this case. |
| 10 | Highlight: the options bar shows its options; each control changes the style; the new Highlight carries … |  | — | NO ROW | — | No Rust row names this case. |
| 11 | Blur: the options bar shows its options; each control changes the style; the new Blur carries them |  | — | NO ROW | — | No Rust row names this case. |
| 12 | Pixelate: the options bar shows its options; each control changes the style; the new Pixelate carries th… |  | — | NO ROW | — | No Rust row names this case. |
| 13 | Magnify: the options bar shows its options; each control changes the style; the new Magnify carries them |  | — | NO ROW | — | No Rust row names this case. |
| 14 | Spotlight: the options bar shows its options; each control changes the style; the new Spotlight carries … |  | — | NO ROW | — | No Rust row names this case. |
| 15 | tools without options show an empty bar; the shadow toggle opens the shadow popup on right click |  | tools without options show an empty bar the shadow toggle opens the shadow… | DONE | high |  |
| 16 | the Smart eraser samples the picture and the Cut out tool removes a strip |  | the smart eraser samples the picture and the cut out tool removes a strip | DONE | high |  |
| 17 | every command of the menu: undo, redo, delete, delete all, flatten, cut, copy, paste, duplicate, z-order… |  | every command of the menu undo redo delete delete all flatten cut copy pas… | DONE | high |  |
| 18 | every tool hotkey of the default toolbar selects its tool |  | every tool hotkey of the default toolbar selects its tool | DONE | high |  |
| 19 | editing keys: undo/redo, duplicate, delete, delete all, nudging, z-order, annotation cut/copy/paste, fla… |  | editing keys undo redo duplicate delete delete all nudging z order annotat… | DONE | high |  |
| 20 | crop with Quick crop off: Esc drops the region, Enter applies it after the corners were dragged in |  | crop with quick crop off esc drops the region enter applies it after the c… | DONE | high |  |
| 21 | window keys: Ctrl+C copies, Ctrl+S saves, Ctrl+Shift+S saves as, Ctrl+N new, Ctrl+O open, Ctrl+V pastes,… |  | window keys ctrl c copies ctrl s saves ctrl shift s saves as ctrl n new ct… | DONE | high |  |
| 22 | undo limits: 51 edits keep 50 undo steps; 6 canvas operations keep 5 |  | n51 edits keep 50 undo steps 6 canvas operations keep 5 | DONE | high |  |
| 23 | effect parameter dialog: each parameter kind renders its control; Cancel leaves the picture, Apply chang… |  | each parameter kind renders its control cancel leaves the picture apply ch… | DONE | high |  |
| 24 | toolbar customization: reorder, begin group, hide, a key-press hotkey and a rejected duplicate; the edit… |  | reorder begin group hide a key press hotkey and a rejected duplicate the e… | NOT RUN | high | (no reason in the report) |

Unpaired Rust rows (2): the show notifications setting decides whether the editor says it sav…; the zoom to fit on open setting decides how a picture opens.


<a id="editor-tools-old"></a>

#### editor-tools.test.ts — 2 old cases · 1 DONE, 1 NOT RUN

Rust section: `editor-tools` (card R6-07). Rust rows 2, of which 1 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | tool buttons and hotkeys select tools; the options bar styles the next shape; options are saved |  | tool buttons and hotkeys select tools the options bar styles the next shap… | DONE | high |  |
| 2 | the toolbar customization in the task settings hides a tool in the editor |  | the toolbar customization in the task settings hides a tool in the editor | NOT RUN | high | (no reason in the report) |

<a id="editor-window-fit-old"></a>

#### editor-window-fit.test.ts — 1 old cases · 1 NOT PORTED

Rust section: `editor-window-fit` (card R6-07). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | opens un-maximized, wide enough for the whole toolbar, and shows every toolbar icon |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="editor-window-old"></a>

#### editor-window.test.ts — 3 old cases · 3 DONE

Rust section: `editor-window` (card R6-07). Rust rows 3, of which 3 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | draw a rectangle, Continue: the saved file contains the annotation |  | draw a rectangle continue the saved file contains the annotation | DONE | high |  |
| 2 | the same round trip with a JPEG plan: Continue hands the pixels over, the host encodes them once as JPEG… | PS-20 | the same round trip with a jpeg plan continue hands the pixels over the ho… | DONE | high |  |
| 3 | Cancel stops the task: nothing is saved |  | cancel stops the task nothing is saved | DONE | high |  |

<a id="ffmpeg-missing-old"></a>

#### ffmpeg-missing.test.ts — 6 old cases · 6 NOT PORTED

Rust section: `ffmpeg-missing` (card R8-09). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | o1/c01: asks with the size and licence of the download; Cancel gives up without recording |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | c02: a chosen file that is not FFmpeg brings the prompt back with the reason and a Retry button |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | c03: choosing a working FFmpeg starts the recording with it |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | o1/c01: Download opens the downloader with the file name and Waiting; Cancel stops it and the prompt off… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | c02: a server error fails the download and the prompt names it |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | c03: a finished download is unpacked, found, and the recording starts with it |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="harness-old"></a>

#### harness.test.ts — 4 old cases · 3 NOT RUN, 1 DONE

Rust section: `harness` (card R5-16). Rust rows 5, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | reset() empties the clipboard and the logs |  | reset empties the clipboard and the logs | NOT RUN | high | needs the clipboard and the shell, toast and sound logs (fakes of B-7 and later) |
| 2 | starts each test from a reset app |  | starts each test from a reset app | NOT RUN | high | needs the clipboard fake (B-7 and later) |
| 3 | reset() closes extra windows but keeps the main one |  | reset closes extra windows but keeps the main one | NOT RUN | high | needs open_window and the editor window (R6-07) |
| 4 | records requests, answers from the script and resets |  | records requests answers from the script and resets | DONE | high |  |

Unpaired Rust rows (1): starts the app connects and resets between tests.


<a id="history-actions-old"></a>

#### history-actions.test.ts — 18 old cases · 15 DONE, 3 NO ROW

Rust section: `history-actions` (card R7-17). Rust rows 27, of which 27 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | lists the rows newest first with the count in the title and the original window size | F-HIST-03 | the list shows the rows newest first with the count and the columns | DONE | high |  |
| 2 | search filters by name, wildcard and tag value, with suggestions | F-HIST-04 FS-17-02 FS-17-08 | search filters by name wildcard and tag value | DONE | high |  |
| 3 | favourites shows only the starred rows | F-HIST-04 FS-17-08 | favorites shows only the starred rows | DONE | high |  |
| 4 | Ctrl/Shift multi-select and the menu for several rows | F-HIST-03 F-HIST-05 | click shift and ctrl select rows | DONE | high |  |
| 5 | the name, URL, type, host and date filters and Reset | F-HIST-04 FS-17-02 | the name url type host and date filters and reset | DONE | high |  |
| 6 | preview states and the preview click opens the viewer | F-HIST-03 F-HIST-05 | an existing picture shows in the preview and a click opens the viewer | DONE | high |  |
| 7 | every Open entry opens its URL, file or folder | F-HIST-05 FS-17-10 | every open entry opens its url file or folder | DONE | high |  |
| 8 | every Copy entry puts the original's text on the clipboard | F-HIST-05 FS-17-10 | every copy entry puts the urls and link formats on the clipboard | DONE | high |  |
| 9 | stats shows the statistics of every item and closes | F-HIST-08 FS-17-04 | stats shows the statistics of every item and closes | DONE | high |  |
| 10 | keyboard shortcuts and double-click | F-HIST-05 F-HIST-07 FS-17-07 | enter double click and the open shortcuts open url file and folder | DONE | high |  |
| 11 | favourite, tag, edit, rename and the two deletes | F-HIST-02 F-HIST-06 F-HIST-07 FS-17-03 FS-17-10 | favorite stars the row and unfavorite takes the star away; edit tag stores… | DONE | check | Pair by order; confirm it checks the same thing. |
| 12 | tool entries open the viewer, editor, pin, trimmers and analyze image | F-HIST-05 FS-17-10 | the tool entries open the viewer editor pin and analyze windows | DONE | high |  |
| 13 | upload sends the row's file to the destination | F-HIST-05 FS-17-10 | upload sends the rows file to the destination and adds a row | DONE | high |  |
| 14 | dragging a row starts a file drag | F-HIST-05 FS-17-09 | — | NO ROW | — | No Rust row names this case. |
| 15 | import adds the folder's images, skips duplicates and reports a missing folder | F-HIST-09 FS-17-05 | import adds the folders images skips duplicates and reports a missing fold… | DONE | high |  |
| 16 | settings remember the search text and the window size | F-HIST-10 | remember search text keeps the search for the next window | DONE | high |  |
| 17 | History.json rows show in the history window and the old file moves to Backup |  | — | NO ROW | — | No Rust row names this case. |
| 18 | History.xml rows show in the history window and the old file moves to Backup |  | — | NO ROW | — | No Rust row names this case. |

Unpaired Rust rows (8): copy file puts the file on the clipboard; copy image and copy text put the picture and the text on the clipboard; delete asks first and cancel keeps the row; pin opens a pin window on the row picture; the copy shortcuts copy url path file and picture; the menu of several rows hides the single row entries; the preview says what it has for no selection and a text row; the search box suggests names and a pick fills the box.


<a id="history-append-old"></a>

#### history-append.test.ts — 3 old cases · 3 DONE

Rust section: `history-append` (card R7-17). Rust rows 3, of which 3 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a window capture is appended with the window title and the process as tags |  | a window capture is appended with the window title and the process as tags | DONE | high |  |
| 2 | HistoryCheckURL keeps a link-less capture out, and turning it off lets it in |  | history check url keeps a link less capture out and turning it off lets it… | DONE | high |  |
| 3 | -sandbox completes the task and never creates the database |  | sandbox completes the task and never creates the database | DONE | high |  |

<a id="history-image-old"></a>

#### history-image.test.ts — 9 old cases · 7 DONE, 2 FAILING

Rust section: `history-image` (card R7-17). Rust rows 10, of which 10 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the grid shows pictures and videos newest first, counts them in the title and has the original window si… | F-HIST-11 FS-17-06 | the grid shows pictures and videos newest first counts them and has the to… | DONE | high |  |
| 2 | tiles: header on top by default, play badge on videos, star on favourites, placeholder for a missing fil… | F-HIST-11 FS-17-06 | tiles have a header on top a play badge a star and a placeholder for a mis… | FAILING | high | tiles: header on top, play badge on videos, star on favourites, placeholder for a missing file |
| 3 | search with wildcards and tag values, suggestions, favourites and the no-match state | F-HIST-04 FS-17-02 FS-17-08 | search with wildcards tag values suggestions favourites and the no match s… | DONE | high |  |
| 4 | the item menu: Open image first, Toggle favorite, no Show image preview; Copy group order of the image h… | F-HIST-05 FS-17-10 | the item menu has open image first toggle favorite and no show image previ… | DONE | high |  |
| 5 | Enter opens a picture in the viewer and a video at once; arrows move the selection; a tile drags its file | F-HIST-05 F-HIST-11 FS-17-07 | enter opens a video arrows move the selection and double click opens the v… | DONE | high |  |
| 6 | settings: images only off shows other files, which ask before opening; hide missing drops the missing pi… | F-HIST-11 FS-17-06 | images only off shows other files that ask first and hide missing drops th… | DONE | high |  |
| 7 | settings: thumbnail size and header position change the tiles at once and are saved | F-HIST-11 | thumbnail size and header position change the tiles and are stored | FAILING | high | settings: thumbnail size and header position change the tiles at once and are stored |
| 8 | batches: one batch at first, the next near the end of the grid, all of them when the grid does not fill … | F-HIST-11 FS-17-06 | batches load near the end of the grid and all at once when it does not fil… | DONE | high |  |
| 9 | remember search text keeps the search for the next window | F-HIST-10 | remember search text keeps the search for the next window | DONE | high |  |

Unpaired Rust rows (1): a reopened grid starts at the top.


<a id="history-no-os-thumbnails-old"></a>

#### history-no-os-thumbnails.test.ts — 1 old cases · 1 NOT PORTED

Rust section: `history-no-os-thumbnails` (card R7-17). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the tiles show their pictures scaled to fit the box, made by the imaging process; only a file its codec … |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="history-window-old"></a>

#### history-window.test.ts — 8 old cases · 8 DONE

Rust section: `history-window` (card R7-17). Rust rows 9, of which 9 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | shows the empty state and all toolbar controls |  | a fresh profile shows the empty state and all toolbar controls | DONE | high |  |
| 2 | the advanced toggle opens and closes the filter panel |  | the advanced toggle opens and closes the filter panel | DONE | high |  |
| 3 | a file-name filter is kept and reset clears it |  | a file name filter is kept and reset clears it | DONE | high |  |
| 4 | filter value controls are disabled until their checkbox is ticked |  | filter value controls are disabled until their checkbox is ticked | DONE | high |  |
| 5 | the favourites button toggles |  | the favorites button toggles the favourites only list | DONE | high |  |
| 6 | stats opens and closes |  | stats opens and closes | DONE | high |  |
| 7 | import opens and cancels |  | import opens and cancels | DONE | high |  |
| 8 | settings opens and is done |  | settings opens and is done | DONE | high |  |

Unpaired Rust rows (1): a reopened window starts clean.


<a id="host-impls-old"></a>

#### host-impls.test.ts — 1 old cases · 1 NOT PORTED

Rust section: `host-impls` (card R9-14). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | opening more windows serves each of them with the one set that was built at start-up |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="hotkeys-startup-old"></a>

#### hotkeys-startup.test.ts — 5 old cases · 4 NOT RUN, 1 DONE

Rust section: `hotkeys-startup` (card R5-17). Rust rows 5, of which 1 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | only the hotkeys that failed are listed in the one warning; -NoHotkeys suppresses it | FS-03-04 F-HK-04 | only failed hotkeys are listed in the one warning | NOT RUN | high | (no reason in the report) |
| 2 | a second press inside HotkeyRepeatLimit is ignored; after the limit it runs again | FS-03-03 F-HK-07 | a second press inside the repeat limit is ignored | DONE | medium |  |
| 3 | -workflow runs the saved workflow whose description matches exactly, with that workflow's own settings | F-HK-12 | workflow runs the saved workflow with its own settings | NOT RUN | high | (no reason in the report) |
| 4 | -task uploads a bare file with the settings of the named workflow | F-HK-13 | task uploads a bare file with the settings of the named workflow | NOT RUN | high | (no reason in the report) |
| 5 | -task before the bare file applies to it (F-HK-13 has it after); a different case of the description doe… |  | task before the bare file applies to it | NOT RUN | high | (no reason in the report) |

<a id="idle-release-old"></a>

#### idle-release.test.ts — 5 old cases · 5 NOT RUN

Rust section: `idle-release` (card R5-16). Rust rows 5, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | idle release of the imaging process: after work and the idle delay the imaging process is a new one, and… | F-PIPE-06 PERF-SOAK | after work and the idle delay the imaging process is a new one and the nex… | NOT RUN | high | the Rust app has no imaging process to recycle; the soak check of the capture path is B-52 |
| 2 | idle release of the imaging process: an idle process that never worked is kept | F-PIPE-06 PERF-SOAK | an idle process that never worked is kept | NOT RUN | high | the Rust app has no imaging process to recycle; the soak check of the capture path is B-52 |
| 3 | idle refresh of the overlay windows: an overlay that showed a frame is made again after the idle delay, … | F-RGN-01 PERF-SOAK | an overlay that showed a frame is made again after the idle delay and the … | NOT RUN | high | needs the region overlay: B-12 (blocked on OI-B1) |
| 4 | idle refresh of the overlay windows: without the hook an E2E run never refreshes the overlay | F-RGN-01 PERF-SOAK | without the hook an e2e run never refreshes the overlay | NOT RUN | high | needs the region overlay: B-12 (blocked on OI-B1) |
| 5 | idle refresh of the toast window: after a toast and the idle delay the toast page is a new process, and … | F-TASK-10 PERF-SOAK | after a toast and the idle delay the toast page is a new process and the n… | NOT RUN | high | the Rust toast is one egui window, not a web page to recreate; the soak check is B-52 |

<a id="image-effects-operations-old"></a>

#### image-effects-operations.test.ts — 5 old cases · 5 DONE

Rust section: `image-effects-operations` (card R6-07). Rust rows 5, of which 5 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the Add menu lists the 51 legacy effects by category; every effect command, Delete, refresh/F5 and Clear… |  | the add menu lists the 51 legacy effects by category every effect command … | DONE | high |  |
| 2 | New, rename, Duplicate, Move up / down and Remove preset; the list is saved to the settings |  | new rename duplicate move up down and remove preset the list is saved to t… | DONE | high |  |
| 3 | asks for a name first; refuses an empty path and assets outside the effects folder; never overwrites sil… |  | asks for a name first refuses an empty path and assets outside the effects… | DONE | high |  |
| 4 | rejects each with the reason; no preset is added and nothing is written |  | rejects each with the reason no preset is added and nothing is written | DONE | high |  |
| 5 | a package with every legacy effect imports, previews and packages back with the same effects |  | a package with every legacy effect imports previews and packages back with… | DONE | high |  |

<a id="image-effects-window-old"></a>

#### image-effects-window.test.ts — 1 old cases · 1 DONE

Rust section: `image-effects-window` (card R6-07), `image-effects-window-cases` (card R6-07). Rust rows 8, of which 8 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | builds a preset, previews it, packages it to .sxie, imports it by drop, and applies it to a capture |  | builds a preset, previews it, packages it to sxie, imports it by drop and … | DONE | high |  |

Unpaired Rust rows (7): adding a preset lists it; the package button opens the packager; the window opens with the preset and effect tools; a preset stored while the app runs is the one the next capture applies; the effects chooser opens after capture and applies the picked preset; cancel in the effects chooser keeps the selected preset and the captu…; use random image effect applies one of the presets and without it an ….


<a id="image-tools-old"></a>

#### image-tools.test.ts — 9 old cases · 9 NOT PORTED

Rust section: `image-tools` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | every image tool window has the original's title and size | F-T-09 F-T-10 F-T-11 F-T-12 F-T-13 F-T-14 F-T-15 F-T-16 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | resizer: list, options, preview, JPEG card, output files and the failure of a broken file | F-T-11 FS-15-01 S-TOOL-03 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | converter: each format shows its own options and the batch is written in the chosen format | F-T-12 FS-15-01 S-TOOL-04 | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | watermark: text and image cards, the options of the original, and the stamped output | F-T-13 FS-15-01 S-TOOL-05 | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | thumbnailer: size and quality, $filename_th, no preview, thumbnails written | F-T-14 FS-15-01 S-TOOL-06 | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | combiner: two images needed, Move, layout options kept in the task settings, drop, and the combined imag… | F-T-09 FS-15-01 S-TOOL-01 | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | splitter: the folder follows the image, the grid text follows the counts, and the tiles are written | F-T-10 FS-15-01 S-TOOL-02 | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | comparer: placeholder, similarity, identical pictures, slider and diff view | F-T-15 FS-15-01 S-TOOL-07 | — | NOT PORTED | — | Whole case: no Rust test. |
| 9 | icon converter: sizes, bit depth, drop area, preview and the saved .ico | F-T-16 FS-15-01 S-TOOL-08 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="image-viewer-old"></a>

#### image-viewer.test.ts — 6 old cases · 5 DONE, 1 NOT RUN

Rust section: `image-viewer` (card R6-07), `image-viewer-cases` (card R6-07). Rust rows 7, of which 6 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | opens over the screen with the folder's pictures at the given file; arrows, wheel and the chevrons navig… |  | opens over the screen with the folder s pictures at the given file arrows … | DONE | high |  |
| 2 | Ctrl+wheel zooms by 1.2 per notch within 0.1–10 and a middle click resets; a new picture starts unzoomed |  | ctrl wheel zooms by 1 2 per notch within 0 1 10 and a middle click resets … | DONE | high |  |
| 3 | Esc, Enter, Space and a left or right click close the viewer; a non-picture file opens nothing |  | esc enter space and a left or right click close the viewer a non picture f… | DONE | high |  |
| 4 | losing focus closes the viewer |  | losing focus closes the viewer | DONE | high |  |
| 5 | the Default thumbnail click on a picture tile opens the viewer on the shown pictures; Ctrl+click only se… |  | the default thumbnail click on a picture tile opens the viewer on the show… | NOT RUN | high | (no reason in the report) |
| 6 | the ImageViewer job without a file asks for one; no dialog answer closes it |  | the imageviewer job without a file asks for one no dialog answer closes it | DONE | high |  |

Unpaired Rust rows (1): a file opens with its folder and closes.


<a id="import-wizard-old"></a>

#### import-wizard.test.ts — 3 old cases · 3 NOT RUN

Rust section: `import-wizard` (card R5-16). Rust rows 3, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | lists the steps, explains a folder without settings and an unreadable one, and enables Next only for a S… |  | lists the steps explains a folder without settings and an unreadable one a… | NOT RUN | high | needs a native folder dialog answer hook (R5-13 gap): B-19 follow-up |
| 2 | 'Import a .sxb backup…' hands over to the backup import dialog |  | import a sxb backup hands over to the backup import dialog | NOT RUN | high | needs the wizard opened by id from the Settings page and a native dialog hook (R5-13 gap): B-19 follow-up |
| 3 | imports the ticked items with progress; the report lists them and the accounts to reconnect; Reconnect o… |  | imports the ticked items with progress the report lists them and the accou… | NOT RUN | high | needs a native folder dialog answer hook (R5-13 gap): B-19 follow-up |

<a id="integration-cli-old"></a>

#### integration-cli.test.ts — 6 old cases · 6 NOT PORTED

Rust section: `integration-cli` (card R9-14). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a bare value after -silent is that flag's parameter, so nothing is uploaded; before the flag it is uploa… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | a bare file and a bare URL are uploaded by the first instance |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | a missing file is ignored and an existing one opens the editor |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | UploadText, ShortenURL, UploadImage (data URL) and an unknown action each do their own thing, and the fi… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | the Integration page writes the Chrome and Firefox host manifests and removes them again |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | a .sxie asks first and adds the preset on Yes; a file with another extension is ignored |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="interaction-dialogs-old"></a>

#### interaction-dialogs.test.ts — 4 old cases · 3 DONE, 1 NOT RUN

Rust section: `interaction-dialogs` (card R5-16). Rust rows 4, of which 3 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a preset replaces the flags for this run: 'Save' writes the file; Cancel writes nothing |  | a preset replaces the flags for this run save writes the file cancel write… | DONE | high |  |
| 2 | Continue with a new file name saves under that name; Cancel saves nothing |  | continue with a new file name saves under that name cancel saves nothing | DONE | high |  |
| 3 | Copy puts the image on the clipboard only: no file |  | copy puts the image on the clipboard only no file | DONE | high |  |
| 4 | overwrite keeps one file, unique name makes a second, a new name uses it, cancel skips the save |  | overwrite keeps one file unique name makes a second a new name uses it can… | NOT RUN | high | ported and run in pipeline_dialogs.rs (the file-exists dialog); not repeated here |

<a id="jobs-old"></a>

#### jobs.test.ts — 1 old cases · 1 DONE

Rust section: `jobs` (card R5-17). Rust rows 2, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | every capture, upload, recording and tool job passes the capability check of this OS |  | every capture upload recording and tool job passes the capability check of… | DONE | high |  |

Unpaired Rust rows (1): jobs status reports every job handled and none pending.


<a id="log-file-old"></a>

#### log-file.test.ts — 2 old cases · 1 DONE, 1 NOT RUN

Rust section: `log-file` (card R5-16). Rust rows 2, of which 1 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the lines the app logs at start-up reach the monthly file by themselves |  | the lines the app logs at start up reach the monthly file by themselves | DONE | high |  |
| 2 | the line of an uncaught exception is in the file while its window is still open |  | the line of an uncaught exception is in the file while its window is still… | NOT RUN | high | needs the error window and the panic hook of the app (not built yet) |

<a id="login-launch-old"></a>

#### login-launch.test.ts — 3 old cases · 3 NOT RUN

Rust section: `login-launch` (card R5-16). Rust rows 3, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a login launch comes up in the tray with the hotkeys and no main window, like -silent |  | a login launch comes up in the tray with the hotkeys and no main window li… | NOT RUN | high | the start-up does not consume `SHAREX_E2E_LOGIN_LAUNCH` (login item start): B-51 |
| 2 | a normal start (no login item) still shows the main window |  | a normal start no login item still shows the main window | NOT RUN | high | needs a control hook that reports whether the main window is shown: B-51 (with the login launch) |
| 3 | a login launch with the tray icon off still shows the main window: the app is never invisible |  | a login launch with the tray icon off still shows the main window the app … | NOT RUN | high | the start-up does not consume `SHAREX_E2E_LOGIN_LAUNCH` (login item start): B-51 |

<a id="main-window-old"></a>

#### main-window.test.ts — 3 old cases · 3 DONE

Rust section: `main-window` (card R5-20). Rust rows 4, of which 4 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | opens with the navigation, the hotkey tips and no tiles |  | opens with the navigation the hotkey tips and no tiles | DONE | high |  |
| 2 | the Capture submenu offers the cursor toggle and the delay radios; choosing a delay is saved and marked |  | the capture submenu offers the cursor toggle and the delay radios choosing… | DONE | high |  |
| 3 | a capture appears as a tile; double click, the context menu and shortcuts act on its file |  | a capture appears as a tile double click the context menu and shortcuts ac… | DONE | high |  |

Unpaired Rust rows (1): a double click on a tile opens its file under select and the click ac….


<a id="ocr-packs-old"></a>

#### ocr-packs.test.ts — 5 old cases · 5 DONE

Rust section: `ocr-packs` (card R9-13). Rust rows 6, of which 6 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the first OCR without the English pack downloads it; a pack that fails the checksum is refused and nothi… |  | the first ocr in a language the engine does not read downloads its pack an… | DONE | check | Pair by order; confirm it checks the same thing. |
| 2 | Manage languages… lists every pack with its code, size and state, Download or Remove, and the licence |  | Manage languages lists every pack with its code, size and state, and the l… | DONE | high |  |
| 3 | Download shows its progress with the button disabled, then the refusal reason on the row |  | Download shows progress with the button disabled, then the refusal reason | DONE | high |  |
| 4 | an HTTP error from the server is shown with its status |  | an HTTP error from the server is shown with its status | DONE | high |  |
| 5 | Remove deletes the pack from the Tessdata folder and brings Download back |  | Remove deletes the pack from the Tessdata folder and brings Download back | DONE | high |  |

Unpaired Rust rows (6): an http error from the server is shown with its status; download shows progress with the button disabled then the refusal rea…; manage languages lists every pack with its code size and state and th…; remove deletes the pack from the tessdata folder and brings download …; the ocr windows switch survives a restart; the first OCR in a language the engine does not read downloads its pa….


<a id="ocr-old"></a>

#### ocr.test.ts — 1 old cases · 1 NOT PORTED

Rust section: `ocr` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | recognizes the text of a file, copies it and writes the .txt next to the picture |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="onboarding-old"></a>

#### onboarding.test.ts — 3 old cases · 3 NOT RUN

Rust section: `onboarding` (card R5-16). Rust rows 3, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | first run shows the onboarding with the denied permission; Continue closes it and writes the marker |  | first run shows the onboarding with the denied permission continue closes … | NOT RUN | high | needs the onboarding opened at start-up while a permission is missing (R5-15 gap): B-19 follow-up |
| 2 | a permission that was ignored brings the onboarding back at the next start, until it is granted |  | a permission that was ignored brings the onboarding back at the next start… | NOT RUN | high | needs the onboarding opened at start-up while a permission is missing (R5-15 gap): B-19 follow-up |
| 3 | the Checklist page of the application settings lists permissions and hotkeys |  | the checklist page of the application settings lists permissions and hotke… | NOT RUN | high | needs the Checklist page reached by id from the Application settings window: B-19 follow-up |

<a id="overlay-crash-recovery-old"></a>

#### overlay-crash-recovery.test.ts — 1 old cases · 1 NOT RUN

Rust section: `overlay-crash-recovery` (card R5-16). Rust rows 1, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a crashed overlay ends its capture as cancelled, gets a new window, and the next capture works | F-RGN-01 | a crashed overlay ends its capture as cancelled gets a new window and the … | NOT RUN | high | needs the region overlay: B-12 (blocked on OI-B1) |

<a id="overlay-lazy-annotation-old"></a>

#### overlay-lazy-annotation.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `overlay-lazy-annotation` (card R5-18). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the overlay page loads under 600 KB of JavaScript and style up front, without the annotation code |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | the icon data is under 100 KB where it was 815 KB of Lucide, and no chunk carries the Lucide library |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | a page prepared at start-up has not read the code; a request that forbids annotating does not either; on… |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="permission-toast-old"></a>

#### permission-toast.test.ts — 3 old cases · 3 NOT RUN

Rust section: `permission-toast` (card R5-16). Rust rows 3, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a screenshot without Screen Recording says what is missing; clicking the message opens the Checklist and… |  | a screenshot without screen recording says what is missing clicking the me… | NOT RUN | high | needs the toast tree and click action of a failed capture: B-30 |
| 2 | Application settings that are open on another page come back on the Checklist |  | application settings that are open on another page come back on the checkl… | NOT RUN | high | needs the toast click action of a failed capture: B-30 |
| 3 | a screenshot with Screen Recording granted shows no such message |  | a screenshot with screen recording granted shows no such message | NOT RUN | high | needs the toast tree of the capture result: B-30 |

<a id="picture-size-old"></a>

#### picture-size.test.ts — 1 old cases · 1 NOT RUN

Rust section: `picture-size` (card R5-19). Rust rows 1, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | opens sized to a 1280 × 720 capture without decoding it on the main thread, and the editor shows that pi… |  | opens sized to a 1280 x 720 capture without decoding it on the main thread | NOT RUN | high | the editor window is not built yet: B-22 |

<a id="pin-to-screen-old"></a>

#### pin-to-screen.test.ts — 8 old cases · 8 DONE

Rust section: `pin-to-screen` (card R6-07), `pin-to-screen-cases` (card R6-07). Rust rows 10, of which 10 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | PinToScreenFromClipboard pins a 200 × 100 picture in a 224 × 124 window (picture + 2 px border + 10 px s… |  | pintoscreenfromclipboard pins a 200 100 picture in a 224 124 window pictur… | DONE | high |  |
| 2 | FromClipboard without a picture pins nothing; FromFile pins the given file; CloseAll closes every pin |  | fromclipboard without a picture pins nothing fromfile pins the given file … | DONE | high |  |
| 3 | PinToScreenFromScreen pins the dragged region over its place on the screen |  | pintoscreenfromscreen pins the dragged region over its place on the screen | DONE | high |  |
| 4 | wheel scales, Ctrl+wheel changes opacity, middle click resets, double click minimizes and restores |  | wheel scales ctrl wheel changes opacity middle click resets double click m… | DONE | high |  |
| 5 | arrows move 1 px, Shift+arrows 10 px; +/- zoom; Ctrl+C copies the picture; a drag moves the window; righ… |  | arrows move 1 px shift arrows 10 px zoom ctrl c copies the picture a drag … | DONE | high |  |
| 6 | the hover toolbar copies, resets the scale, opens the options and closes |  | the hover toolbar copies resets the scale opens the options and closes | DONE | high |  |
| 7 | PinToScreen opens the startup window; the clipboard source shows the original's message, then pins and c… |  | pintoscreen opens the startup window the clipboard source shows the origin… | DONE | high |  |
| 8 | opens from the toolbar; a saved border size resizes the pin; the initial scale applies to the next pin; … |  | opens from the toolbar a saved border size resizes the pin the initial sca… | DONE | high |  |

Unpaired Rust rows (2): a file pins into a window and close all removes it; the startup window offers region clipboard and file.


<a id="pipeline-capture-flags-old"></a>

#### pipeline-capture-flags.test.ts — 22 old cases · 15 DONE, 7 NOT RUN

Rust section: `pipeline-capture-flags` (card R5-19). Rust rows 25, of which 18 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | writes the capture to the screenshots folder under the name pattern |  | writes the capture to the screenshots folder under the name pattern | DONE | high |  |
| 2 | puts the captured picture on the clipboard |  | puts the captured picture on the clipboard | DONE | high |  |
| 3 | copies the saved file's full path as text |  | copies the saved files full path as text | DONE | high |  |
| 4 | copies the folder of the saved file as text |  | copies the folder of the saved file as text | DONE | high |  |
| 5 | reveals the saved file in the file manager |  | reveals the saved file in the file manager | DONE | high |  |
| 6 | %h reads the chosen zone when UseCustomTimeZone is on and the local clock when it is off |  | h reads the chosen zone when use custom time zone is on and the local cloc… | NOT RUN | high | the pipeline name pattern has no UseCustomTimeZone setting yet (the settings page only stores it) |
| 7 | writes a thumbnail next to the picture as a JPEG with the suffix on the name |  | writes a thumbnail next to the picture as a jpeg with the suffix on the na… | DONE | high |  |
| 8 | with ThumbnailCheckSize a picture smaller than the thumbnail is not thumbnailed |  | with thumbnail check size a picture smaller than the thumbnail is not thum… | DONE | high |  |
| 9 | runs an active external program on the saved file |  | runs an active external program on the saved file | NOT RUN | high | the tasks file job does not call `actions::run::run_all` yet, so PerformActions runs nothing (not B-17: the list editor is in settings-task-hotkey) |
| 10 | opens a pin window with the captured picture |  | opens a pin window with the captured picture | NOT RUN | high | the pin window is built by B-27 (pin to screen) |
| 11 | puts the saved file (not its pixels) on the clipboard as a file reference |  | puts the saved file not its pixels on the clipboard as a file reference | DONE | high |  |
| 12 | saves the capture and opens the Analyze image window |  | saves the capture and opens the analyze image window | NOT RUN | high | the Analyze image window is built by B-30 (tool windows) |
| 13 | opens the QR code window scanning the saved picture |  | opens the qr code window scanning the saved picture | NOT RUN | high | the QR code window is built by B-30 (tool windows) |
| 14 | opens the OCR window for the capture |  | opens the ocr window for the capture | NOT RUN | high | the OCR window is built by B-30 (tool windows) |
| 15 | writes the picture to the path chosen in the save dialog; cancelling writes nothing |  | writes the picture to the path chosen in the save dialog cancelling writes… | NOT RUN | high | the dialogs fake cannot be answered over the control channel yet: B-14 follow-up (platform.fake.dialogs) |
| 16 | a PNG above the limit is saved as JPEG, one below it stays PNG |  | a png above the limit is saved as jpeg one below it stays png | DONE | high |  |
| 17 | with auto quality the JPEG quality is searched to fit the limit |  | with auto quality the jpeg quality is searched to fit the limit | DONE | high |  |
| 18 | JPEG, GIF, BMP and PNG are written with their own signature and extension |  | jpeg gif bmp and png are written with their own signature and extension | DONE | high |  |
| 19 | the sub-folder pattern names the folder under the screenshots root |  | the sub folder pattern names the folder under the screenshots root | DONE | high |  |
| 20 | a custom path is used; when it is missing the secondary path takes over |  | a custom path is used when it is missing the secondary path takes over | DONE | high |  |
| 21 | the thumbnail is a JPEG file |  | the thumbnail is a jpeg file | DONE | high |  |
| 22 | Overwrite reuses the name, UniqueName appends a number, Cancel skips the save but the task finishes |  | overwrite reuses the name unique name appends a number cancel skips the sa… | DONE | high |  |

Unpaired Rust rows (3): a workflow with its own image format saves in that format and the def…; a workflow with its own screenshots folder saves there and the defaul…; the image format set in the settings document decides the saved file.


<a id="pipeline-dialogs-old"></a>

#### pipeline-dialogs.test.ts — 25 old cases · 24 DONE, 1 NOT RUN

Rust section: `pipeline-dialogs` (card R5-19). Rust rows 27, of which 26 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | o1/w1: opens from the pipeline, titled, topmost and resizable with the minimum size |  | opens from the pipeline titled topmost and resizable with the minimum size | NOT RUN | high | the window opens from the pipeline now (plan B1); this case reads the native window title, minimum size, always-on-top and resizable state, which no control hook reads a… |
| 2 | c01/c02/c04: three tabs; the lists hold the flags of this run without the two that open windows |  | three tabs the lists hold the flags of this run without the two that open … | DONE | high |  |
| 3 | c02/c07/r1: changed ticks apply to this run only; the next capture shows the settings again |  | changed ticks apply to this run only the next capture shows the settings a… | DONE | high |  |
| 4 | c03: the destinations tab offers the configured hosts as radios, the custom uploader by name; the pick i… |  | the destinations tab offers the configured hosts as radios the custom uplo… | DONE | high |  |
| 5 | c05/k01: the name field is pre-filled without extension; Enter continues with the new name, Esc cancels |  | the name field is pre filled without extension enter continues with the ne… | DONE | high |  |
| 6 | c06: Copy is enabled for a picture and copies it instead of saving |  | copy is enabled for a picture and copies it instead of saving | DONE | high |  |
| 7 | c08: the preview shows the capture with its size badge; its context menu copies the picture |  | the preview shows the capture with its size badge its context menu copies … | DONE | high |  |
| 8 | a1: every control has a role and a name; Tab moves through them |  | every control has a role and a name tab moves through them | DONE | high |  |
| 9 | o1/w1/c01/c02/c03/c04: a capture asks before uploading; prompt, checked current host, picture with size |  | a capture asks before uploading prompt checked current host picture with s… | DONE | high |  |
| 10 | c06: Cancel skips the upload and keeps the file; the task ends without a URL |  | cancel skips the upload and keeps the file the task ends without a url | DONE | high |  |
| 11 | o1/c03: a file upload asks too; a non-picture shows its name instead of a preview, Enter uploads |  | a file upload asks too a non picture shows its name instead of a preview e… | DONE | high |  |
| 12 | a1: Esc cancels; the radios form one named group |  | esc cancels the radios form one named group | DONE | high |  |
| 13 | o1/w1/c01: opens after a successful upload; title names the file, not topmost, minimum 760 × 460; header… |  | opens after a successful upload title names the file not topmost minimum 7… | DONE | high |  |
| 14 | c02/k01: the format rows follow the original order; double-click, Enter and Cmd+C copy the selected row |  | the format rows follow the original order double click enter and cmd c cop… | DONE | high |  |
| 15 | an image URL lists the image formats and the user's custom formats; a non-image URL lists only the link … | FS-16-06 | an image url lists the image formats and the user s custom formats a non i… | DONE | high |  |
| 16 | c03/c04: the actions open the link, the file and its folder; Copy image copies the picture; the preview … |  | the actions open the link the file and its folder copy image copies the pi… | DONE | high |  |
| 17 | c05/a1: Close and Esc close the window; with the completion toast off the window does not open (FS-07-07) |  | close and esc close the window with the completion toast off the window do… | DONE | high |  |
| 18 | o1/w1/c01/c02/c03/c04: fixed topmost window; header, existing path, name field and the four cards with t… |  | fixed topmost window header existing path name field and the four cards wi… | DONE | high |  |
| 19 | k01: Enter uses the new name; Esc cancels the save |  | enter uses the new name esc cancels the save | DONE | high |  |
| 20 | o1/w1/c01: a file above the threshold asks first; Cancel uploads nothing |  | a file above the threshold asks first cancel uploads nothing | DONE | high |  |
| 21 | c01: "Don't show this message again" + Continue uploads and turns the warning off (threshold 0, saved) |  | don t show this message again continue uploads and turns the warning off t… | DONE | high |  |
| 22 | a1: Enter continues, Esc cancels |  | enter continues esc cancels | DONE | high |  |
| 23 | o1/w1/c01: more than 10 files ask first; Cancel uploads none |  | more than 10 files ask first cancel uploads none | DONE | high |  |
| 24 | c01: "Don't show this message again" + Upload sends every file and turns the warning off (saved) |  | don t show this message again upload sends every file and turns the warnin… | DONE | high |  |
| 25 | a1: Esc cancels, Enter uploads |  | esc cancels enter uploads | DONE | high |  |

Unpaired Rust rows (2): the after upload window closes by itself after a minute when the task…; the after upload window stays open past a minute when the task does n….


<a id="pipeline-flows-old"></a>

#### pipeline-flows.test.ts — 8 old cases · 7 DONE, 1 NOT RUN

Rust section: `pipeline-flows` (card R5-19). Rust rows 9, of which 8 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the file is deleted after a successful upload and kept when the upload fails |  | the file is deleted after a successful upload and kept when the upload fai… | DONE | high |  |
| 2 | never more uploads at once than UploadLimit; the next starts as one ends |  | never more uploads at once than upload limit the next starts as one ends | DONE | high |  |
| 3 | Stop uploads ends a running upload as Stopped and keeps the file |  | stop uploads ends a running upload as stopped and keeps the file | DONE | high |  |
| 4 | every file below the folder is uploaded on its own, without a zip |  | every file below the folder is uploaded on its own without a zip | DONE | high |  |
| 5 | FileUploadUseNamePattern renames the upload; ProcessImagesDuringFileUpload runs the image pipeline |  | file upload use name pattern renames the upload process images during file… | DONE | high |  |
| 6 | off: the clipboard picture is only uploaded; on: it runs the after-capture tasks first |  | off the clipboard picture is only uploaded on it runs the after capture ta… | DONE | high |  |
| 7 | every upload entry refuses with the message and nothing reaches the host |  | every upload entry refuses with the message and nothing reaches the host | DONE | high |  |
| 8 | the output file replaces the captured file as the one that is uploaded |  | the output file replaces the captured file as the one that is uploaded | NOT RUN | high | `$TS` :215. `PerformActions` is not wired into the running pipeline (`PipelineHooks::run_actions` is the unavailable default of features/domain/tasks/src/pipeline/store.… |

Unpaired Rust rows (1): the capture is named by the name format pattern of the document.


<a id="recorder-setup-old"></a>

#### recorder-setup.test.ts — 2 old cases · 2 DONE

Rust section: `recorder-setup` (card R8-09), `recording-setup` (card R8-09). Rust rows 9, of which 9 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | shows every control of the design section; Record starts the recording with the edited draft |  | record on the setup bar starts the recording | DONE | check | Pair by order; confirm it checks the same thing. |
| 2 | Cancel closes the bar and records nothing; the draft is still committed |  | the setup bar opens first and cancel records nothing | DONE | check | Pair by order; confirm it checks the same thing. |

Unpaired Rust rows (7): a recording without ffmpeg opens the prompt and cancel closes it; the ffmpeg options window lists the devices ffmpeg reports; the ffmpeg options window opens; the setup bar offers the microphone ffmpeg reports; browse in the ffmpeg options window stores the picked program; the ffmpeg options window shows the saved options and reset keeps the…; the video tab shows the panel of the saved codec.


<a id="recording-options-old"></a>

#### recording-options.test.ts — 17 old cases · 17 NOT PORTED

Rust section: `recording-options` (card R8-09). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | is cut down to even sizes and to the part that lies on the screen |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | passes the duration to FFmpeg, which then ends the recording by itself |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | encodes with the palette options of the settings |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | each video codec gets its own encoder arguments |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | each audio codec gets its own arguments |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | the audio source joins the screen input and the user arguments sit before the encoder options |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | replaces the generated arguments with the template, tokens expanded |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | ShowCursor decides whether the grabber draws it |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 9 | system audio and the microphone are mixed with their gains |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 10 | the camera is a second video input laid over the capture at the chosen corner |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 11 | RequireHardwareEncoder swaps x264 for the platform's hardware encoder |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 12 | with no video source the recording is an audio file whose extension follows the audio codec |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 13 | the timer and the button labels follow their settings |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 14 | with the video and the audio source both None no FFmpeg starts and the user is told why |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 15 | the highlighter overlays open while ScreenRecordMouseHighlighter is on and close with the recording |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 16 | Continue with a new name renames the file, then the file task uploads it under that name |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 17 | Cancel keeps the recording where it is and uploads nothing |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="recording-old"></a>

#### recording.test.ts — 7 old cases · 4 DONE, 2 NO ROW, 1 FAILING

Rust section: `recording` (card R8-09), `recording-bar` (card R8-09). Rust rows 12, of which 12 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | opens the bar and border, records with the region in the argv, pauses, resumes and stops into one file |  | controls argv pause resume and a joined file | DONE | medium |  |
| 2 | Abort deletes everything and leaves no file | F-REC-10 | abort removes the recording and closes the bar | FAILING | check | no reason in the report |
| 3 | with the confirmation setting Abort asks inline: Cancel keeps recording, Abort ends it | F-REC-10 | abort asks inline cancel keeps recording abort ends it | DONE | high |  |
| 4 | Restart throws the recording away and records again; the tray icon click stops | F-REC-09 FS-11-09 | restart records again from scratch | DONE | medium |  |
| 5 | counts down on the border, Start skips the rest, and the handle drag moves the region while waiting |  | — | NO ROW | — | No Rust row names this case. |
| 6 | records a lossless intermediate, encodes it to GIF and keeps only the GIF |  | — | NO ROW | — | No Rust row names this case. |
| 7 | Exit asks to abort: No keeps recording and the app; Yes aborts the recording and the app stays open | F-APP-16 FS-01-05 FS-11-06 F-UI-20 | exit while recording and yes aborts the recording but the app stays | DONE | high |  |

Unpaired Rust rows (5): stop keeps the recorded file and closes the bar; a finished recording follows the after capture flags of its run; exit while recording asks and no keeps both running; a finished recording shows the after capture window and its answer de…; a recording with the highlighter flag turns it on and off.


<a id="region-capture-annotate-old"></a>

#### region-capture-annotate.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `region-capture-annotate` (card R5-18). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | shows every tool, undo, confirm and cancel, and Ctrl+H hides it |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | each tool draws one annotation and undo removes it |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | a rectangle drawn first is part of the saved region | FS-05-04 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="runtime-settings-old"></a>

#### runtime-settings.test.ts — 4 old cases · 3 NOT RUN, 1 DONE

Rust section: `runtime-settings` (card R5-21). Rust rows 5, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | Show tray icon off hides the tray icon at once; on brings it back | FS-01-10 S-SET-01 | show tray icon off hides the tray icon at once on brings it back | NOT RUN | high | the control channel cannot tell whether the tray icon is shown: B-10 (tray and menus E2E) |
| 2 | a new tray left-click action runs on the next click | FS-01-10 | a new tray left click action runs on the next click | NOT RUN | high | the control channel has no tray icon click: B-10 (tray and menus E2E) |
| 3 | Disable hotkeys unregisters the workflow hotkeys and re-enabling registers them again | FS-01-10 F-APP-14 | disable hotkeys unregisters the workflow hotkeys and re enabling registers… | NOT RUN | high | the app does not re-register hotkeys after a DisableHotkeys edit (the saved flag changes, the registered set does not): B-9 (the `DisableHotkeys` job itself is handled s… |
| 4 | a manual proxy entered in the settings is used by the next upload; None goes direct again | FS-01-10 F-APP-14 | a manual proxy entered in the settings is used by the next upload none goe… | DONE | high |  |

Unpaired Rust rows (1): a manual proxy with credentials sends basic proxy authorization and k….


<a id="settings-appearance-old"></a>

#### settings-appearance.test.ts — 2 old cases · 2 NOT RUN

Rust section: `settings-appearance` (card R5-21). Rust rows 2, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | choosing a language switches every open window at once (no restart), right-to-left languages mirror; Aut… |  | choosing a language switches every open window at once right to left langu… | NOT RUN | high | the language switch of open windows and the right-to-left mirroring need the translations and themes E2E: B-51 |
| 2 | system / light / dark and the accent colour restyle every window |  | system light dark and the accent colour restyle every window | NOT RUN | high | restyling every window needs the themes E2E and screenshots: B-51 |

<a id="settings-application-sweep-old"></a>

#### settings-application-sweep.test.ts — 17 old cases · 16 DONE, 1 NOT RUN

Rust section: `settings-application-sweep` (card R5-21). Rust rows 17, of which 16 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | page general: every control's state, and every change saves to ApplicationConfig.json and reverts | S-SET-01 | page general | DONE | high |  |
| 2 | page theme: every control's state, and every change saves to ApplicationConfig.json and reverts | S-SET-01 | page theme | DONE | high |  |
| 3 | page integration: every control's state, and every change saves to ApplicationConfig.json and reverts | S-SET-01 | page integration | DONE | high |  |
| 4 | page paths: every control's state, and every change saves to ApplicationConfig.json and reverts | S-SET-01 | page paths | DONE | high |  |
| 5 | page settings: every control's state, and every change saves to ApplicationConfig.json and reverts | S-SET-01 | page settings | DONE | high |  |
| 6 | page main-window: every control's state, and every change saves to ApplicationConfig.json and reverts | S-SET-01 | page main window | DONE | high |  |
| 7 | page clipboard-formats: every control's state, and every change saves to ApplicationConfig.json and reve… | S-SET-01 | page clipboard formats | DONE | high |  |
| 8 | page upload: every control's state, and every change saves to ApplicationConfig.json and reverts | S-SET-01 | page upload | DONE | high |  |
| 9 | page history: every control's state, and every change saves to ApplicationConfig.json and reverts | S-SET-01 | page history | DONE | high |  |
| 10 | page print: every control's state, and every change saves to ApplicationConfig.json and reverts | S-SET-01 | page print | DONE | high |  |
| 11 | page proxy: every control's state, and every change saves to ApplicationConfig.json and reverts | S-SET-01 | page proxy | DONE | high |  |
| 12 | page advanced: every control's state, and every change saves to ApplicationConfig.json and reverts | S-SET-01 | page advanced | DONE | high |  |
| 13 | page checklist: every control's state, and every change saves to ApplicationConfig.json and reverts | S-SET-01 | page checklist | DONE | high |  |
| 14 | the proxy password is a secret: typing it never writes it to ApplicationConfig.json | S-SET-01 F-SET-13 | the proxy password is a secret typing it never writes it to application co… | DONE | high |  |
| 15 | Paths: the personal folder previews the folder in use; Browse… cancelled keeps it; Open… opens both fold… | S-SET-01 F-APP-06 | paths the personal folder previews the folder in use browse cancelled keep… | NOT RUN | high | needs a native folder dialog answer hook and a shell-open log (R5-13 gap): B-19 follow-up |
| 16 | Settings ▸ Export…: Settings and History choices; Export is disabled with neither | S-SET-01 F-SET-14 | settings export settings and history choices export is disabled with neith… | DONE | high |  |
| 17 | General ▸ Install dev build… is shown and enabled (it checks the Dev channel; not clicked: network) | S-SET-01 F-UPD-04 | general install dev build is shown and enabled | DONE | high |  |

<a id="settings-application-old"></a>

#### settings-application.test.ts — 5 old cases · 4 DONE, 1 NOT RUN

Rust section: `settings-application` (card R5-21). Rust rows 5, of which 4 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | opens from the navigation with the design's pages and General selected |  | opens from the navigation with the design s pages and general selected | DONE | high |  |
| 2 | a checkbox, a number and a combo are saved to ApplicationConfig.json |  | a checkbox a number and a combo are saved to application config json | DONE | high |  |
| 3 | language needs a restart: the banner appears |  | language needs a restart the banner appears | DONE | high |  |
| 4 | search finds the proxy page's controls |  | search finds the proxy page s controls | NOT RUN | high | the navigation search filters page titles only, there is no control search result view: B-16 follow-up (R5-13 application settings window) |
| 5 | a clipboard format is added through the overlay and saved |  | a clipboard format is added through the overlay and saved | DONE | high |  |

<a id="settings-fanout-old"></a>

#### settings-fanout.test.ts — 1 old cases · 1 NOT RUN

Rust section: `settings-fanout` (card R5-21). Rust rows 1, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | settings changes rebuild the menus from the last read, and coming back to the app reads the windows again |  | settings changes rebuild the menus from the last read and coming back to t… | NOT RUN | high | needs a counter of the window listings the platform helper was asked for: B-53 (performance and soak) |

<a id="settings-hotkeys-old"></a>

#### settings-hotkeys.test.ts — 12 old cases · 8 DONE, 4 NOT RUN

Rust section: `settings-hotkeys` (card R5-17). Rust rows 12, of which 8 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the macOS defaults: Ctrl+Option+1..5 registered, never Cmd+Shift+3/4/5; every row registered | S-SET-03 FS-03-09 F-HK-10 | the macos defaults are registered | DONE | high |  |
| 2 | the toolbar: Remove, Edit task, Duplicate and the moves need a selection; Add and Reset do not | S-SET-03 | the toolbar needs a selection | DONE | high |  |
| 3 | Add + job + record: a new row is not configured until it has a hotkey, then registered and saved | FS-03-08 F-HK-01 | add job and record saves and registers | DONE | check | Pair by order; confirm it checks the same thing. |
| 4 | the Command key is recorded as the Win flag; Esc clears the hotkey and unregisters it | FS-03-08 | command is the win flag and escape clears | DONE | medium |  |
| 5 | two rows with the same hotkey: both marked as a conflict, the second fails to register (no message box) | S-SET-03 FS-03-08 | a duplicate hotkey marks both rows and the second fails | DONE | check | Pair by order; confirm it checks the same thing. |
| 6 | Duplicate, Move up/down and Remove change the list, save it and re-register | FS-03-08 | duplicate move and remove change the saved list | DONE | medium |  |
| 7 | Edit task… and the row's pencil open the workflow's task settings (Task page present) | S-SET-03 FS-03-08 | edit task opens the task settings | DONE | high |  |
| 8 | the job picker lists every category; a job this Mac cannot run is disabled with its reason | S-SET-03 | the job picker disables what this mac cannot run | NOT RUN | medium | (no reason in the report) |
| 9 | while a hotkey is being recorded, pressing an existing workflow's hotkey does not run it | FS-03-05 F-HK-08 | recording ignores presses of other hotkeys | DONE | check | Pair by order; confirm it checks the same thing. |
| 10 | the DisableHotkeys workflow stays registered, toggles off and on with the sound and the toast | FS-03-02 FS-03-07 F-HK-05 | the disable hotkeys workflow toggles off and on | NOT RUN | medium | (no reason in the report) |
| 11 | the tray's Disable hotkeys shows the banner; the banner's Enable button switches them back on | S-SET-03 FS-03-07 | the tray disables and the banner enables | NOT RUN | high | (no reason in the report) |
| 12 | WorkflowsOnlyShowEdited hides the workflows still at their defaults from the tray's Workflows menu | FS-03-06 F-HK-11 | only edited workflows show in the tray menu | NOT RUN | check | (no reason in the report) |

<a id="settings-lifecycle-old"></a>

#### settings-lifecycle.test.ts — 12 old cases · 6 DONE, 6 NOT RUN

Rust section: `settings-lifecycle` (card R5-16). Rust rows 12, of which 6 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | CheckPreReleaseUpdates becomes UpdateChannel PreRelease; [FS-02-11] HotkeyRepeatLimit 50 loads as 200; t… | FS-02-08 F-SET-01 F-SET-08 F-HK-07 FS-02-11 | fs 02 08 f set 01 f set 08 f hk 07 checkprereleaseupdates becomes updatech… | DONE | high |  |
| 2 | no migration: UpdateChannel stays Release; [FS-02-11] the repeat limit floor still applies | FS-02-09 FS-02-11 | fs 02 09 no migration updatechannel stays release fs 02 11 the repeat limi… | DONE | high |  |
| 3 | the wrong-typed PlaySoundAfterCapture falls back to its default alone; [FS-02-14] unknown values are wri… | FS-02-02 FS-02-14 | fs 02 02 the wrong typed playsoundaftercapture falls back to its default a… | DONE | high |  |
| 4 | the plaintext proxy password leaves the JSON for the secret store and is still in use | FS-02-12 | fs 02 12 the plaintext proxy password leaves the json for the secret store… | NOT RUN | high | needs a secret-store read hook: B-19 follow-up (control hook `platform.fake.secrets`) |
| 5 | UseMachineSpecificUploadersConfig: UploadersConfig-<machine>.json is created from the shared file | FS-02-05 F-SET-03 | fs 02 05 f set 03 usemachinespecificuploadersconfig uploadersconfig machin… | NOT RUN | high | needs the machine name of the e2e platform: B-29 |
| 6 | the custom hotkeys folder is loaded and saved; [FS-02-04] a default-using section is written as null | FS-02-10 F-SET-04 F-SET-02 FS-02-04 | fs 02 10 f set 04 f set 02 the custom hotkeys folder is loaded and saved f… | NOT RUN | high | needs the hotkey settings document written by the app: B-17 |
| 7 | saves go through a temp file and keep a per-save backup and one weekly backup | FS-02-03 F-SET-10 F-SET-11 | fs 02 03 f set 10 f set 11 saves go through a temp file and keep a per sav… | NOT RUN | high | needs the backup naming of the settings store checked end to end: B-16 follow-up |
| 8 | Export writes the archive; after a change, Import restores the exported file, keeps the old one and asks… | FS-02-06 F-SET-15 | fs 02 06 f set 15 export writes the archive after a change import restores… | NOT RUN | high | needs a native file dialog answer hook (R5-13 gap): B-19 follow-up |
| 9 | a corrupt file falls back to .temp, then the per-save backup, then the newest weekly backup, then defaul… | FS-02-01 F-SET-06 | fs 02 01 f set 06 a corrupt file falls back to temp then the per save back… | DONE | high |  |
| 10 | the temp folder is deleted and only the newest N backups and logs are kept | FS-02-07 F-SET-17 | fs 02 07 f set 17 the temp folder is deleted and only the newest n backups… | NOT RUN | high | needs the start-up cleanup run on the seeded folder: B-16 follow-up |
| 11 | path and device values written by Windows survive the load → save cycle untouched | FS-02-13 | fs 02 13 path and device values written by windows survive the load save c… | DONE | high |  |
| 12 | Reset settings deletes the files and loads the defaults | F-SET-16 | f set 16 reset settings deletes the files and loads the defaults | DONE | high |  |

<a id="settings-secrets-old"></a>

#### settings-secrets.test.ts — 1 old cases · 1 NOT RUN

Rust section: `settings-secrets` (card R5-16). Rust rows 1, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | an unrelated change costs no encryption and no write of the secrets file; a changed secret costs one enc… |  | an unrelated change costs no encryption and no write of the secrets file a… | NOT RUN | high | needs the secure store counters as a control hook (`platform.fake.secrets.counts`): B-19 follow-up |

<a id="settings-task-sweep-old"></a>

#### settings-task-sweep.test.ts — 24 old cases · 16 DONE, 8 NOT RUN

Rust section: `settings-task-sweep` (card R5-21). Rust rows 25, of which 17 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | page general: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t general | NOT RUN | medium | the ui-kit navigation selects the first leaf of a parent row, so the parent page cannot be opened: B-17 follow-up (R5-14 task settings window) |
| 2 | page general-notifications: every control's state, and every change saves to DefaultTaskSettings and rev… | S-SET-02 | page t general notifications | DONE | high |  |
| 3 | page image: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t image | NOT RUN | medium | the ui-kit navigation selects the first leaf of a parent row, so the parent page cannot be opened: B-17 follow-up (R5-14 task settings window) |
| 4 | page image-effects: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t image effects | DONE | high |  |
| 5 | page image-thumbnail: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t image thumbnail | DONE | high |  |
| 6 | page capture: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t capture | NOT RUN | medium | the ui-kit navigation selects the first leaf of a parent row, so the parent page cannot be opened: B-17 follow-up (R5-14 task settings window) |
| 7 | page capture-region: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t capture region | DONE | high |  |
| 8 | page capture-screen-recorder: every control's state, and every change saves to DefaultTaskSettings and r… | S-SET-02 | page t capture screen recorder | DONE | high |  |
| 9 | page capture-ocr: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t capture ocr | DONE | high |  |
| 10 | page upload: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t upload | NOT RUN | medium | the ui-kit navigation selects the first leaf of a parent row, so the parent page cannot be opened: B-17 follow-up (R5-14 task settings window) |
| 11 | page upload-file-naming: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t upload file naming | DONE | high |  |
| 12 | page upload-clipboard: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t upload clipboard | DONE | high |  |
| 13 | page upload-filters: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t upload filters | DONE | high |  |
| 14 | page tools: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t tools | NOT RUN | medium | the ui-kit navigation selects the first leaf of a parent row, so the parent page cannot be opened: B-17 follow-up (R5-14 task settings window) |
| 15 | page tools-image-editor: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t tools image editor | DONE | high |  |
| 16 | page tools-mouse-highlighter: every control's state, and every change saves to DefaultTaskSettings and r… | S-SET-02 | page t tools mouse highlighter | DONE | high |  |
| 17 | page actions: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t actions | DONE | medium |  |
| 18 | page watch-folders: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t watch folders | DONE | high |  |
| 19 | page advanced: every control's state, and every change saves to DefaultTaskSettings and reverts | S-SET-02 | page t advanced | DONE | medium |  |
| 20 | Notifications ▸ Configure… edits the toast buttons in the overlay; Save writes them, Cancel does not |  | notifications configure edits the toast buttons in the overlay save writes… | DONE | high |  |
| 21 | Notifications: toast options follow the toast switch; Browse… fills a custom sound path | S-SET-02 F-UI-19 | notifications toast options follow the toast switch browse fills a custom … | NOT RUN | high | needs a native file dialog answer hook for Browse… (R5-14 gap): B-19 follow-up |
| 22 | Capture: preconfigured region boxes save as a rectangle; the shadow options are Windows-only | S-SET-02 F-UI-19 | capture preconfigured region boxes save as a rectangle the shadow options … | NOT RUN | high | the region editor is still the 'not available yet' placeholder: B-17 follow-up (R5-14 task settings custom editors) |
| 23 | Screen recorder: device combos list Default first; Mouse highlighter options… opens its page | S-SET-02 F-UI-19 | screen recorder device combos list default first mouse highlighter options… | DONE | high |  |
| 24 | OCR language and time zone are combos | S-SET-02 F-UI-19 | ocr language and time zone are combos | NOT RUN | high | the OCR language and time zone editors are still placeholders: B-42 (OCR languages) and B-17 follow-up |

Unpaired Rust rows (1): the ocr language combo lists the ocr hosts languages.


<a id="settings-task-old"></a>

#### settings-task.test.ts — 2 old cases · 1 DONE, 1 NOT RUN

Rust section: `settings-task` (card R5-21). Rust rows 2, of which 1 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the default task settings open from the navigation and a change is saved |  | the default task settings open from the navigation and a change is saved | DONE | high |  |
| 2 | a workflow with overridden after-capture tasks uses them when its hotkey is pressed | F-HK-02 FS-03-01 | a workflow with overridden after capture tasks uses them when its hotkey i… | NOT RUN | high | needs the workflow editing flow and a capture through the hotkey: B-15 (pipeline and tasks E2E) |

<a id="settings-workflows-old"></a>

#### settings-workflows.test.ts — 3 old cases · 3 DONE

Rust section: `settings-workflows` (card R5-17). Rust rows 3, of which 3 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | lists the default workflows with their statuses and the toolbar state |  | lists the default workflows with statuses and the toolbar state | DONE | high |  |
| 2 | add a workflow, pick its job and record a hotkey: saved and registered |  | add a workflow pick its job and record a hotkey | DONE | high |  |
| 3 | Reset asks for confirmation and restores the default list |  | reset asks for confirmation and restores the default list | DONE | high |  |

<a id="shell-app-windows-old"></a>

#### shell-app-windows.test.ts — 10 old cases · 10 DONE

Rust section: `shell-app-windows` (card R5-20). Rust rows 10, of which 10 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | S-SHELL-06.o1 S-SHELL-06.w1 S-SHELL-06.c01: opens from the navigation, 920 × 540 (min 650 × 500), brand … |  | s shell 06 o1 s shell 06 w1 s shell 06 c01 opens from the navigation brand… | DONE | high |  |
| 2 | S-SHELL-06.c03: the update panel ends in one of the designed states with its text |  | s shell 06 c03 the update panel ends in one of the designed states with it… | DONE | high |  |
| 3 | S-SHELL-06.c02 S-SHELL-06.c04: Team and Links sections; each link goes to its page |  | s shell 06 c02 s shell 06 c04 team and links sections each link goes to it… | DONE | high |  |
| 4 | S-SHELL-06.a1: every link is a named button reachable with Tab |  | s shell 06 a1 every link is a named button reachable with tab | DONE | high |  |
| 5 | S-SHELL-07.o1 S-SHELL-07.w1 S-SHELL-07.c05: opens from Debug ▸ Show debug log, 850 × 600 (min 600 × 420)… |  | s shell 07 o1 s shell 07 w1 s shell 07 c05 opens from debug show debug log… | DONE | high |  |
| 6 | S-SHELL-07.c01 S-SHELL-07.c02: Loaded components appends the runtime versions; Copy all puts the whole l… |  | s shell 07 c01 s shell 07 c02 loaded components appends the runtime versio… | DONE | high |  |
| 7 | S-SHELL-07.c03 S-SHELL-07.c06: Open log file opens the log; the Startup path link reveals the app |  | s shell 07 c03 s shell 07 c06 open log file opens the log the startup path… | DONE | high |  |
| 8 | S-SHELL-07.c04 S-SHELL-07.c07: Upload log asks first; Upload sends the log as a text task |  | s shell 07 c04 s shell 07 c07 upload log asks first upload sends the log a… | DONE | high |  |
| 9 | S-SHELL-07.a1: Esc on the confirmation cancels without uploading |  | s shell 07 a1 esc on the confirmation cancels without uploading | DONE | high |  |
| 10 | S-NEW-02.o1 S-NEW-02.c01 S-NEW-02.p1: permission, FFmpeg and hotkey rows; Open System Settings opens the… |  | s new 02 o1 s new 02 c01 s new 02 p1 permission ffmpeg and hotkey rows ope… | DONE | high |  |

<a id="shell-main-window-old"></a>

#### shell-main-window.test.ts — 16 old cases · 10 DONE, 6 NOT RUN

Rust section: `shell-main-window` (card R5-20). Rust rows 18, of which 12 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | S-SHELL-01.o1 S-SHELL-01.w1: opens 900 × 720 at least 760 wide, resizable, titled ShareX |  | s shell 01 o1 s shell 01 w1 opens 900 720 at least 760 wide resizable titl… | DONE | high |  |
| 2 | S-SHELL-01.c01: the theme toggle switches the theme; the pin toggles always-on-top on the native window |  | s shell 01 c01 the theme toggle switches the theme the pin toggles always … | DONE | high |  |
| 3 | S-SHELL-01.w1: closing hides to the tray, the first time with the toast | F-APP-20 FS-19-11 | f app 20 fs 19 11 s shell 01 w1 closing hides to the tray the first time w… | DONE | high |  |
| 4 | S-SHELL-01.c13 S-SHELL-01.s01: the empty state lists the configured hotkeys with their status |  | s shell 01 c13 s shell 01 s01 the empty state lists the configured hotkeys… | DONE | high |  |
| 5 | S-SHELL-01.c14 S-SHELL-01.s04: dragging files over the window shows the drop overlay |  | s shell 01 c14 s shell 01 s04 dragging files over the window shows the dro… | NOT RUN | high | channel cannot start an OS drag-enter (R5-07 follow-up) |
| 6 | S-SHELL-02.o1 S-SHELL-02.c01–c18: the navigation lists every entry; submenus open with their items |  | s shell 02 o1 s shell 02 c01 c18 the navigation lists every entry submenus… | DONE | high |  |
| 7 | S-SHELL-02.c07: an after-capture checkbox is saved to the default task settings |  | s shell 02 c07 an after capture checkbox is saved to the default task sett… | DONE | high |  |
| 8 | S-SHELL-02.c02 S-SHELL-01.c04: with uploads disabled the Upload entry is disabled, not removed | FS-19-02 | fs 19 02 s shell 02 c02 s shell 01 c04 with uploads disabled the upload en… | NOT RUN | high | No test of its own: the fs 19 09 row checks that the Upload entry stays listed and is disabled with DisableUpload |
| 9 | Upload disabled gates Upload, After upload tasks, Destinations, Destination settings and Custom uploader… | FS-19-09 | fs 19 09 upload disabled gates upload after upload tasks destinations dest… | DONE | high |  |
| 10 | S-SHELL-02.c16 S-SHELL-02.c18: History opens S-HIST-01; About opens S-SHELL-06 |  | s shell 02 c16 s shell 02 c18 history opens s hist 01 about opens s shell … | NOT RUN | high | History not registered (R7-14); About is covered in shell-app-windows |
| 11 | S-SHELL-03.o1 S-SHELL-03.c01: Tools opens the grid by category; edit mode hides a tool and Finish editin… | FS-19-02 FS-19-10 | fs 19 02 fs 19 10 s shell 03 o1 s shell 03 c01 tools opens the grid by cat… | DONE | high |  |
| 12 | S-SHELL-01.c05–c11 S-SHELL-01.k01: tiles have title, picture and selection; ⌘/Ctrl and Shift click select |  | s shell 01 c05 c11 s shell 01 k01 tiles have title picture and selection c… | DONE | high |  |
| 13 | S-SHELL-01.m01–m28: the context menu of an image file lists the applicable entries in order; the backgro… |  | s shell 01 m01 m28 the context menu of an image file lists the applicable … | DONE | high |  |
| 14 | S-SHELL-01.k02–k15: Enter, copy and command shortcuts act on the selection |  | s shell 01 k02 k15 enter copy and command shortcuts act on the selection | NOT RUN | high | needs capture fake (R5-10), clipboard and opener fakes |
| 15 | S-SHELL-01.m29: dragging a tile starts an OS file drag of its file |  | s shell 01 m29 dragging a tile starts an os file drag of its file | NOT RUN | high | needs capture fake (R5-10) and an OS drag observation |
| 16 | S-SHELL-01.c12 S-SHELL-01.s05 S-SHELL-01.m25: dropping one image tile on another's Vertical zone combine… |  | s shell 01 c12 s shell 01 s05 s shell 01 m25 dropping one image tile on an… | NOT RUN | high | Tile drop combines. NOT RE-RUN: the combine-horizontal and combine-vertical task actions now have a handler and are no longer in UNAVAILABLE_ACTIONS (BUG-11, `tasks.acti… |

Unpaired Rust rows (2): a toast raised while the main window is hidden to the tray shows and …; a capture while the main window is hidden to the tray saves the file ….


<a id="shell-quick-windows-old"></a>

#### shell-quick-windows.test.ts — 12 old cases · 9 DONE, 3 NOT RUN

Rust section: `shell-quick-windows` (card R5-20). Rust rows 12, of which 9 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | c01/c02: a click on a button runs its job; the separator entry draws a divider |  | c01 c02 a click on a button runs its job the separator entry draws a divid… | DONE | high |  |
| 2 | c03: the context menu has the lock, stay-on-top, run-at-start-up, edit and close entries |  | c03 the context menu has the lock stay on top run at start up edit and clo… | DONE | high |  |
| 3 | o1/c01: lists one row per entry; Move up and Move down are enabled only where they can act |  | o1 c01 lists one row per entry move up and move down are enabled only wher… | DONE | high |  |
| 4 | c02: Move down reorders and saves the list at once; the strip follows |  | c02 move down reorders and saves the list at once the strip follows | DONE | high |  |
| 5 | c03/c04: Add offers every job in a menu and inserts the chosen one after the selection; Remove and Delet… |  | c03 c04 add offers every job in a menu and inserts the chosen one after th… | DONE | high |  |
| 6 | c05: Close closes the editor window |  | c05 close closes the editor window | NOT RUN | high | toolbar editor not built (R9-07) |
| 7 | c01: text dropped on the window is uploaded as text |  | c01 text dropped on the window is uploaded as text | NOT RUN | high | BLOCKED: waits for R7-13 (drop window) |
| 8 | c02: an empty drop uploads nothing |  | c02 an empty drop uploads nothing | NOT RUN | high | BLOCKED: waits for R7-13 (drop window) |
| 9 | o1/c01/c02: lists the presets as buttons plus Continue and Cancel; Continue keeps the configured flags |  | o1 c01 c02 lists the presets as buttons plus continue and cancel continue … | DONE | high |  |
| 10 | o1/c01/c06: lists the quick tasks; Reset asks first and Cancel keeps the list |  | o1 c01 c06 lists the quick tasks reset asks first and cancel keeps the list | DONE | high |  |
| 11 | c02/c03/c04/c05/c06: Add creates a named item, Move reorders, Remove deletes, Reset restores the defaults |  | c02 c03 c04 c05 c06 add creates a named item move reorders remove deletes … | DONE | high |  |
| 12 | c07: the item dialog's Cancel adds nothing |  | c07 the item dialog s cancel adds nothing | DONE | high |  |

<a id="shell-toast-old"></a>

#### shell-toast.test.ts — 4 old cases · 3 NOT RUN, 1 DONE

Rust section: `shell-toast` (card R5-19). Rust rows 6, of which 3 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | o1/c01: shows the title and text of the tip under both the toast and its alias root |  | shows the title and text of the tip under both the toast and its alias root | NOT RUN | high | the toast viewport exposes no widget tree to the control channel: B-30 (windows follow-up) must make it inspectable |
| 2 | c02: ends by itself after the duration and the fade |  | ends by itself after the duration and the fade | DONE | high |  |
| 3 | c03: while the pointer is over the toast the timer is paused; leaving restarts it |  | while the pointer is over the toast the timer is paused leaving restarts it | NOT RUN | high | the toast's own hover cannot be addressed over the control channel yet: B-30 (windows follow-up) must add a toast pointer hook |
| 4 | c04: a left click runs the configured action; CloseNotification closes the toast |  | a left click runs the configured action close notification closes the toast | NOT RUN | high | the toast click actions are not wired to the shell yet and the toast log fake does not exist: B-30 (windows follow-up) |

Unpaired Rust rows (2): each toast opens where its placement names; the drop window opens where its settings name and esc closes it.


<a id="shell-toolbar-drop-old"></a>

#### shell-toolbar-drop.test.ts — 4 old cases · 4 NOT RUN

Rust section: `shell-toolbar-drop` (card R5-20). Rust rows 4, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | shows one button per job and a separator; the right-click menu locks, keeps on top and sets the startup … |  | shows one button per job and a separator the right click menu locks keeps … | NOT RUN | high | toolbar not built (R9-07) |
| 2 | remembers the position after a move unless the position is locked; the editor shows the job list |  | remembers the position after a move unless the position is locked the edit… | NOT RUN | high | toolbar not built (R9-07) |
| 3 | is placed by DropSize, DropOffset and DropAlignment, uses DropOpacity and closes with Escape |  | is placed by dropsize dropoffset and dropalignment uses dropopacity and cl… | NOT RUN | high | Placement and Esc: covered by shell-toast `the drop window opens where its settings name and esc closes it`. Opacity on screen: no pixel probe in the channel, covered on… |
| 4 | opens the strip when ActionsToolbarRunAtStartup is on and stays closed when it is off |  | opens the strip when actionstoolbarrunatstartup is on and stays closed whe… | NOT RUN | high | toolbar not built (R9-07) |

<a id="shell-tray-menu-old"></a>

#### shell-tray-menu.test.ts — 13 old cases · 9 DONE, 4 NOT RUN

Rust section: `shell-tray-menu` (card R5-20). Rust rows 21, of which 17 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | S-SHELL-04.o1 S-SHELL-04.n1 S-SHELL-04.m01–m21: the tray menu lists every entry of the design in order | F-UI-14 F-UI-02 F-UI-03 F-UI-06 F-HK-11 | f ui 14 f ui 02 f ui 03 f ui 06 f hk 11 s shell 04 o1 s shell 04 n1 s shel… | DONE | high |  |
| 2 | S-SHELL-04.m08–m16 S-SHELL-04.m19 S-SHELL-04.m20: commands open their windows, the folder and the toolbar |  | s shell 04 m08 m16 s shell 04 m19 s shell 04 m20 commands open their windo… | NOT RUN | high | windows not registered (R5-13, R5-14, R7-14, R9-07) |
| 3 | S-SHELL-04.m05 S-SHELL-04.m07: a checkbox and a destination radio change the default task settings | F-UI-06 | f ui 06 s shell 04 m05 m07 a checkbox and a destination radio change the d… | DONE | high |  |
| 4 | S-SHELL-04.m11 S-SHELL-04.s03: Disable hotkeys turns into Enable hotkeys and back |  | s shell 04 m11 s shell 04 s03 disable hotkeys turns into enable hotkeys an… | NOT RUN | high | no intent, tray not rebuilt on hotkey state change (B-18) |
| 5 | S-SHELL-04.s01: with uploads disabled the upload entries are disabled, not removed | FS-19-02 | fs 19 02 s shell 04 s01 with uploads disabled the upload entries are disab… | DONE | high |  |
| 6 | S-SHELL-04.m18: Recent items lists the last task with Copy and Open |  | s shell 04 m18 recent items lists the last task with copy and open | DONE | high |  |
| 7 | S-SHELL-04.c01 S-SHELL-04.s02: the icon shows with tooltip ShareX, the white variant follows the setting… | F-UI-12 FS-19-08 F-TASK-09 FS-07-06 | f ui 12 fs 19 08 f task 09 fs 07 06 s shell 04 c01 s shell 04 s02 the icon… | DONE | high |  |
| 8 | S-SHELL-04.c02: left click runs TrayLeftClickAction, middle click TrayMiddleClickAction | F-UI-13 | f ui 13 s shell 04 c02 left click runs trayleftclickaction middle click tr… | DONE | high |  |
| 9 | S-SHELL-04.p1: ShowTray off removes the icon; the main window stays reachable |  | s shell 04 p1 showtray off removes the icon the main window stays reachable | DONE | high |  |
| 10 | S-NEW-05.o1 S-NEW-05.m01–m07 S-NEW-05.n1: the menu bar has ShareX, File, Edit, Capture, Tools, Window an… |  | s new 05 o1 s new 05 m01 m07 s new 05 n1 the menu bar has sharex file edit… | NOT RUN | high | the installed NSMenu cannot be read through the control channel (no `platform.fake.appmenus` method). The model (menus, order, labels, shortcuts, no Edit menu per ADR 00… |
| 11 | S-NEW-05.m01 S-NEW-05.m07: About ShareX opens the About window; Help items open the web pages |  | s new 05 m01 s new 05 m07 about sharex opens the about window help items o… | DONE | high |  |
| 12 | S-NEW-05.m08: the Dock menu offers the quick commands; Open history opens the history window |  | s new 05 m08 the dock menu offers the quick commands open history opens th… | DONE | high |  |
| 13 | S-NEW-05.c01: a Dock icon click (activate) shows the hidden main window |  | s new 05 c01 a dock icon click activate shows the hidden main window | NOT RUN | high | channel cannot send an activate event (R5-09 follow-up) |

Unpaired Rust rows (8): the file menu upload file row runs the file upload job and the chosen…; quit in the sharex menu ends the app with code zero while no window i…; fs 16 07 a start with recent tasks save on shows the stored tasks in …; fs 16 07 a start with recent tasks save off does not load the stored …; s shell 04 m21 show sharex keeps the main window reachable; closing hides the main window to the tray and a double click on the i…; the actions toolbar tray entry opens and closes the strip; the gif maker and video player tool entries open their windows.


<a id="smoke-old"></a>

#### smoke.test.ts — 6 old cases · 5 NOT RUN, 1 DONE

Rust section: `smoke` (card R5-16). Rust rows 6, of which 1 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | starts with an empty personal folder, serves the tray menu and registers the default hotkeys |  | starts with an empty personal folder and shows the main window | DONE | medium |  |
| 2 | PrintScreen on one display saves the exact pixels of the fixture |  | printscreen on one display saves the exact pixels of the fixture | NOT RUN | high | needs the display fake (SHAREX_E2E_FAKE_CAPTURE, R5-13) and the capture pipeline |
| 3 | two displays with different scale factors are stitched into one virtual screen |  | two displays with different scale factors are stitched into one virtual sc… | NOT RUN | high | needs the display fake (SHAREX_E2E_FAKE_CAPTURE, R5-13) and the capture pipeline |
| 4 | a drag on the overlay saves exactly the selected rectangle and the rectangle is remembered |  | a drag on the overlay saves exactly the selected rectangle and the rectang… | NOT RUN | high | needs the region overlay (B-24) and the display fake |
| 5 | Escape cancels the capture: no task, no file |  | escape cancels the capture no task no file | NOT RUN | high | needs the region overlay (B-24) and the display fake |
| 6 | pressing a registered accelerator runs its workflow |  | pressing a registered accelerator runs its workflow | NOT RUN | high | needs the default hotkeys wired to workflows (B-18) and the press_accelerator helper |

<a id="startup-features-old"></a>

#### startup-features.test.ts — 2 old cases · 2 NOT RUN

Rust section: `startup-features` (card R5-16). Rust rows 2, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | AutoActivate starts the highlighting with ShareX (one overlay per display); without it nothing starts |  | autoactivate starts the highlighting with sharex one overlay per display w… | NOT RUN | high | needs the mouse highlighter overlay: B-44 |
| 2 | an unwritable settings folder shows the 'Failed to save settings' toast with the antivirus / folder acce… |  | an unwritable settings folder shows the failed to save settings toast with… | NOT RUN | high | needs the toast tree of a settings save failure (hint `antivirus-or-folder-access`): B-30 |

<a id="system-tools-old"></a>

#### system-tools.test.ts — 9 old cases · 9 NOT PORTED

Rust section: `system-tools` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | lists the visible windows, selecting one fills the title and Toggle makes it borderless |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | an unknown title shows the error line and changes nothing |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | shows a selected window's rows, type badge and window settings; Always on top reaches the controller |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | Pick window opens the picker overlay and a click on a window inspects it |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | Pick control picks the child under the pointer; Esc cancels a pick |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | shows the toggle, its tip and the settings link |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | lists the clipboard formats, shows text, refreshes and clears |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | switches between the five modes, each with its own controls |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 9 | shows the target, interval, start, tiles, chart and event log controls |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="task-actions-old"></a>

#### task-actions.test.ts — 9 old cases · 9 DONE

Rust section: `task-actions` (card R5-19). Rust rows 10, of which 10 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | Open ▸ each URL variant, the file, its folder and the thumbnail file | F-TASK-25 | f task 25 open each url variant the file its folder and the thumbnail file | DONE | high |  |
| 2 | Enter opens the shortened link first (default open) | F-TASK-25 | f task 25 enter opens the shortened link first | DONE | high |  |
| 3 | Copy ▸ the URLs, the file names and the dimensions | F-TASK-26 | f task 26 copy the urls the file names and the dimensions | DONE | high |  |
| 4 | Copy ▸ HTML, forum and Markdown forms of the link, the image and the linked image | F-TASK-26 | f task 26 copy html forum and markdown forms of the link the image and the… | DONE | high |  |
| 5 | the copy shortcut copies the shortened link (default copy) | F-TASK-26 | f task 26 the copy shortcut copies the shortened link | DONE | high |  |
| 6 | copying with several tasks selected joins one line per task | FS-16-05 | fs 16 05 copying with several tasks selected joins one line per task | DONE | high |  |
| 7 | each ThumbnailClickAction acts on a click of the tile | FS-16-04 | fs 16 04 each thumbnail click action acts on a click of the tile | DONE | high |  |
| 8 | Select only selects: no window and no shell call | FS-16-04 | fs 16 04 select only selects no window and no shell call | DONE | high |  |
| 9 | ShowMostRecentTaskFirst puts the newest tile first | FS-16-04 | fs 16 04 show most recent task first puts the newest tile first | DONE | high |  |

Unpaired Rust rows (1): f task 26 copy folder puts the folder of the file on the clipboard.


<a id="task-completion-old"></a>

#### task-completion.test.ts — 11 old cases · 11 DONE

Rust section: `task-completion` (card R5-19). Rust rows 11, of which 11 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a completed upload is appended to the history with its link | F-TASK-04 | f task 04 a completed upload is appended to the history with its link | DONE | high |  |
| 2 | HistorySaveTasks off keeps the task out of the history | F-TASK-04 | f task 04 history save tasks off keeps the task out of the history | DONE | high |  |
| 3 | HistoryCheckURL skips a task that has no link | F-TASK-04 | f task 04 history check url skips a task that has no link | DONE | high |  |
| 4 | a failed upload shows an error toast with the first error and plays the error sound | FS-07-03 | fs 07 03 a failed upload shows an error toast with the first error and pla… | DONE | high |  |
| 5 | RecentTasksMaxCount caps the list, newest first by default | F-TASK-05 | f task 05 recent tasks max count caps the list newest first by default | DONE | high |  |
| 6 | RecentTasksTrayMenuMostRecentFirst off lists the oldest first | FS-16-07 | fs 16 07 recent tasks tray menu most recent first off lists the oldest fir… | DONE | high |  |
| 7 | RecentTasksSave decides whether the list is kept in ApplicationConfig.json | FS-16-07 | fs 16 07 recent tasks save decides whether the list is kept in application… | DONE | high |  |
| 8 | the changed settings reach the file only when SaveSettingsAfterTaskCompleted is on | F-TASK-08 | f task 08 the settings are saved once after a task only when save settings… | DONE | high |  |
| 9 | the task-completed sound plays after an upload, and PlaySoundAfterUpload off silences it | F-TASK-10 | f task 10 the task completed sound plays after an upload and play sound af… | DONE | high |  |
| 10 | a custom file replaces the built-in sound | F-TASK-10 | f task 10 a custom file replaces the built in sound | DONE | high |  |
| 11 | the error sound is gated by PlaySoundAfterUpload | FS-07-08 | fs 07 08 the error sound is gated by play sound after upload | DONE | high |  |

<a id="task-drop-remove-old"></a>

#### task-drop-remove.test.ts — 3 old cases · 2 DONE, 1 NOT RUN

Rust section: `task-drop-remove` (card R5-19). Rust rows 3, of which 2 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | dropped text uploads as text and a dropped picture goes through the image pipeline |  | dropped text uploads as text and a dropped picture goes through the image … | NOT RUN | high | the main window reads dropped file paths only (features/domain/main-window/src/ui/grid.rs:602-611) and `ui.dropFiles` carries paths only, so a dropped text or picture ca… |
| 2 | Delete on a working tile stops its upload and takes it off the list |  | delete on a working tile stops its upload and takes it off the list | DONE | high |  |
| 3 | a task is Working with its status text in the tile tooltip while the host holds the upload, then Complet… |  | a task is working with its status text in the tile tooltip then completed | DONE | high |  |

<a id="task-grid-pictures-old"></a>

#### task-grid-pictures.test.ts — 1 old cases · 1 NOT RUN

Rust section: `task-grid-pictures` (card R5-19). Rust rows 1, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | 500 tasks: only the tiles near the screen ask for their picture; scrolling to the end loads the last one… |  | five hundred tasks only the tiles near the screen ask for their picture | NOT RUN | medium | the task grid has no thumbnail loading yet and no way to seed 500 tasks: B-34 (history/grid follow-up) |

<a id="task-tiles-old"></a>

#### task-tiles.test.ts — 3 old cases · 3 NOT RUN

Rust section: `task-tiles` (card R5-19). Rust rows 3, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a copy-only capture shows a 320 × 180 tile made in the imaging process: no main-thread decode, no file, … |  | a copy only capture shows a 320 x 180 tile made in the imaging process | NOT RUN | medium | the tile picture and the imaging-process counters are not exposed yet: B-34 (grid follow-up) |
| 2 | an editor-cancelled capture keeps its tile: the picture was made before the editor opened |  | an editor cancelled capture keeps its tile | NOT RUN | high | the editor window is not built yet: B-22; the tile picture: B-34 |
| 3 | a capture that saves a file draws its tile from the file, scaled by the scaler |  | a capture that saves a file draws its tile from the file scaled by the sca… | NOT RUN | high | the tile picture and the scaler counters are not exposed yet: B-34 (grid follow-up) |

<a id="task-toast-actions-old"></a>

#### task-toast-actions.test.ts — 17 old cases · 17 DONE

Rust section: `task-toast-actions` (card R5-19). Rust rows 20, of which 20 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the toast text is BalloonTipContentFormat applied to the result | F-TASK-07 | f task 07 the toast text is balloon tip content format applied to the resu… | DONE | high |  |
| 2 | an informational tip is a toast with the default title | F-TASK-11 | f task 11 an informational tip is a toast with the default title | DONE | high |  |
| 3 | CloseNotification closes the toast | F-TASK-13 | f task 13 close notification closes the toast | DONE | high |  |
| 4 | AnnotateImage opens the file in the editor | F-TASK-14 | f task 14 annotate image opens the file in the editor | DONE | high |  |
| 5 | CopyImageToClipboard puts the picture on the clipboard | F-TASK-15 | f task 15 copy image to clipboard puts the picture on the clipboard | DONE | high |  |
| 6 | CopyFile puts the file on the clipboard | F-TASK-16 | f task 16 copy file puts the file on the clipboard | DONE | high |  |
| 7 | CopyFilePath copies the path as text | F-TASK-17 | f task 17 copy file path copies the path as text | DONE | high |  |
| 8 | CopyUrl copies the link | F-TASK-18 | f task 18 copy url copies the link | DONE | high |  |
| 9 | OpenFile opens the file with the system | F-TASK-19 | f task 19 open file opens the file with the system | DONE | high |  |
| 10 | OpenFolder reveals the file in its folder | F-TASK-20 | f task 20 open folder reveals the file in its folder | DONE | high |  |
| 11 | OpenUrl opens the link in the browser | F-TASK-21 | f task 21 open url opens the link in the browser | DONE | high |  |
| 12 | Upload queues a new upload task for the file | F-TASK-22 | f task 22 upload queues a new upload task for the file | DONE | high |  |
| 13 | PinToScreen opens a pin window with the picture | F-TASK-23 | f task 23 pin to screen opens a pin window with the picture | DONE | high |  |
| 14 | DeleteFile asks first and deletes the file when confirmed | F-TASK-24 | f task 24 delete file asks first and sends the file to the trash when conf… | DONE | high |  |
| 15 | a second toast replaces the first and its buttons show on hover | FS-16-02 | fs 16 02 a second toast replaces the first and its buttons show on hover | DONE | high |  |
| 16 | a text-only tip offers no file buttons, and a non-image file offers no image actions | FS-16-03 | fs 16 03 a non image file offers no image actions | DONE | high |  |
| 17 | ToastWindowAutoHide closes the toast when a new capture starts | FS-16-01 | fs 16 01 toast window auto hide closes the toast when a new capture starts | DONE | high |  |

Unpaired Rust rows (3): fs 16 03 a text only tip offers only close; fs 16 04 the default buttons fit inside the toast window; f task 24 no keeps the file.


<a id="tool-windows-old"></a>

#### tool-windows.test.ts — 7 old cases · 7 NOT PORTED

Rust section: `tool-windows` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | every tool job opens a window whose screen renders |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | the colour picker starts on red with all models filled and edits one model into the others | S-COM-06 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | the colour picker takes a colour from the clipboard when it opens | S-COM-06 | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | the ruler freezes the screen and closes with Escape | S-TOOL-24 | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | the screen colour picker shows the colour under the pointer and a click copies it | S-CAP-02 | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | OCR and Analyze image open on a file; the analyze window says an API key is needed | S-TOOL-13 S-TOOL-10 | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | the mouse highlighter window toggles highlighting on and off |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="tools-background-remover-old"></a>

#### tools-background-remover.test.ts — 3 old cases · 3 DONE

Rust section: `tools-background-remover` (card R9-13), `tools-image-windows` (card R9-02). Rust rows 7, of which 7 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | o1/c01: opens empty with the placeholder, and no model means Remove, Save and Save as stay disabled |  | the remover opens empty with its actions disabled | DONE | check | Pair by order; confirm it checks the same thing. |
| 2 | c02: Browse loads the chosen picture into the preview and shows its path |  | browse loads the chosen picture | DONE | high |  |
| 3 | c03: a picture handed over by the job loads at once |  | a picture handed over by the job loads at once | DONE | high |  |

Unpaired Rust rows (4): analyze opens empty and with a file; the options window opens and cancel closes it; the removers device survives a restart; the analyze switches survive a restart.


<a id="tools-data-old"></a>

#### tools-data.test.ts — 9 old cases · 9 DONE

Rust section: `tools-data` (card R9-13), `tools-data-windows` (card R9-04). Rust rows 17, of which 17 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | o1/c01/c02: empty content shows the hint and disables the outputs; typing makes a code that Copy puts on… |  | QR starts empty, types a code, Copy, clear | DONE | check | Pair by order; confirm it checks the same thing. |
| 2 | c03: Save writes the code as a PNG and reports it |  | QR Save writes a PNG and Scan image reads it back | DONE | check | Pair by order; confirm it checks the same thing. |
| 3 | c04: scanning an image decodes its content into the box |  | QR Save writes a PNG and Scan image reads it back | DONE | check | Pair by order; confirm it checks the same thing. |
| 4 | o1/c01/c02: starts empty; a file opened from the dialog shows its name and path and its tag count |  | metadata starts empty and opens a file | DONE | check | Pair by order; confirm it checks the same thing. |
| 5 | c03: a file handed over by the job opens at start |  | metadata reads the job file | DONE | check | Pair by order; confirm it checks the same thing. |
| 6 | o1/c01: a file handed over by the job is hashed with SHA-256 and a matching target turns the box green |  | hash of the job file, match and differ | DONE | check | Pair by order; confirm it checks the same thing. |
| 7 | c02: Compare two files shows the second file row and locks the target box |  | hash compare adds the second file | DONE | check | Pair by order; confirm it checks the same thing. |
| 8 | o1/c01: Tools > Index folder opens it; Generate lists the folder as text and the options change the outp… |  | the indexer window lists the folder and honours the depth | DONE | check | Pair by order; confirm it checks the same thing. |
| 9 | c02: Save as writes the generated text to the chosen file |  | indexer Save as writes the listing | DONE | check | Pair by order; confirm it checks the same thing. |

Unpaired Rust rows (9): indexer lists the folder, honours depth; the hash window compare adds the second file; the hash window hashes the job file and compares the target; the indexer window saves the listing; the metadata window reads the job file; the metadata window starts empty and opens a file; the qr window saves a png and scans it back; the qr window starts empty and copies a typed code; the indexers format and depth survive a restart.


<a id="tools-scenarios-old"></a>

#### tools-scenarios.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `tools-scenarios` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | each algorithm shows the digest of the fixture file; a file compared with an identical copy matches |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | Txt, Html, Xml and Json each list the folder in their own syntax |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | the window starts with the clipboard text; 2952 bytes make a code and 2953 do not |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="tools-video-old"></a>

#### tools-video.test.ts — 8 old cases · 8 NOT PORTED

Rust section: `tools-video` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | o1/c01/c02: a file from the job suggests the output; Start encoding runs FFmpeg and writes the file |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | c03: the encoder choice changes the quality controls (constant quality slider vs. bitrate) |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | o1/c01/c02: opens empty with Save disabled; Lossless is the default and Re-encode changes the hint |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | c03: Open video takes the answered file into the player |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | o1/c01/c02: Create needs a video; Browse fills the field; Combine shows the sheet options |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | S-TOOL-17 o1/c01: the Tools > Video player entry opens an empty player; Open takes a file |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | S-TOOL-18 o1/c01/c02: images are added, ordered and removed; two or more create a GIF at the output path |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | S-TOOL-19 o1/c01/c02: opens empty with Save disabled; Lossless/Re-encode are exclusive; Open takes a file |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="update-flow-old"></a>

#### update-flow.test.ts — 8 old cases · 8 NOT PORTED

Rust section: `update-flow` (card R9-14). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | waits a minute after start, checks once, and then every hour while nothing is newer | PS-12 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | answering No stops further checks for the session |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | AutoCheckUpdate off means no check at all | F-UPD-02 | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | the DisableUpdateCheck policy means no check at all | F-UPD-02 | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | the check asks the feed of the configured channel |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | a tampered or unsigned artifact is rejected and never installed |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | a verified artifact installs silently |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | a portable build opens the release page and downloads nothing | F-UPD-06 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="update-real-updater-old"></a>

#### update-real-updater.test.ts — 1 old cases · 1 NOT PORTED

Rust section: `update-real-updater` (card R9-14). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | About asks the real electron-updater (from its chunk) and reports up to date for an app that is not pack… |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="upload-after-flags-old"></a>

#### upload-after-flags.test.ts — 8 old cases · 8 DONE

Rust section: `upload-after-flags` (card R7-16). Rust rows 9, of which 9 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | CopyURLToClipboard | F-UP-34 FS-08-07 | copy url to clipboard copies the uploaded link | DONE | medium |  |
| 2 | UseURLShortener | F-UP-32 FS-08-07 | use url shortener sends the link to the shortener and copies the short link | DONE | high |  |
| 3 | ShareURL | F-UP-33 FS-08-07 | share url opens the sharing page with the link and after shortening with t… | DONE | high |  |
| 4 | OpenURL | F-UP-35 FS-08-07 | open url opens the uploaded link in the browser | DONE | high |  |
| 5 | ShowQRCode | F-UP-36 FS-08-07 | show qr code opens the qr code window for the uploaded link | DONE | high |  |
| 6 | the URL regex rewrites the link before it is copied | F-UP-37 FS-08-07 | the url regex rewrites the link before it is copied | DONE | high |  |
| 7 | ResultForceHTTPS turns http into https | F-UP-37 FS-08-07 | result force https turns http into https | DONE | high |  |
| 8 | AutoShortenURLLength shortens a link longer than the limit and leaves a shorter one | F-UP-37 FS-08-07 | auto shorten url length shortens a longer link and keeps a shorter one | DONE | high |  |

Unpaired Rust rows (1): a workflow with its own after upload tasks runs them and the default ….


<a id="upload-entries-old"></a>

#### upload-entries.test.ts — 13 old cases · 13 DONE

Rust section: `upload-entries` (card R7-16). Rust rows 13, of which 13 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the picked file is uploaded and its folder becomes the dialog's start folder | F-UP-01 FS-08-01 | the picked file is uploaded and its folder becomes the dialogs start folder | DONE | high |  |
| 2 | image, text and other files go to their own uploader; the lists decide | F-UP-04 FS-08-01 | image text and other files go to their own uploader and the lists decide | DONE | high |  |
| 3 | the first filter listing the extension picks the service; unknown or non-generic names are ignored | F-UP-22 FS-08-06 FS-08-10 | the first filter listing the extension picks the service and unknown or no… | DONE | high |  |
| 4 | FileUploadUseNamePattern names the upload after the pattern and keeps the extension | F-UP-05 FS-08-01 | file upload use name pattern names the upload after the pattern and keeps … | DONE | high |  |
| 5 | bidi characters and problematic characters in the file name | F-UP-28 FS-08-06 | bidi controls are always removed and reserved characters become underscore… | DONE | check | Pair by order; confirm it checks the same thing. |
| 6 | retries | F-UP-29 FS-08-06 | a failing upload is retried max upload fail retry times then succeeds and … | DONE | high |  |
| 7 | auto-clear clipboard before upload jobs | F-UP-30 FS-08-06 | the clipboard is emptied when a task with an upload starts and left alone … | DONE | medium |  |
| 8 | buffer size | F-UP-26 | any buffer size power uploads the file with identical bytes | DONE | high |  |
| 9 | contents downloads and uploads the file; shorten sends the URL; share opens the share page — in that pre… | F-UP-09 FS-08-03 | clipboard url contents download and upload then shorten then share in that… | DONE | high |  |
| 10 | clipboard folder path | F-UP-10 FS-08-03 | a clipboard folder path is indexed and the index uploaded as text | DONE | high |  |
| 11 | custom text wrapper | F-UP-12 FS-08-03 | text custom wraps the clipboard text at input html encoded when asked | DONE | medium |  |
| 12 | save text task as file | F-UP-14 FS-08-03 | text task save as file uploads the text as a named txt file | DONE | high |  |
| 13 | early URL copy | F-UP-27 FS-08-06 | the early link is on the clipboard while the upload runs and is cleared wh… | DONE | check | Pair by order; confirm it checks the same thing. |

<a id="upload-entry-windows-old"></a>

#### upload-entry-windows.test.ts — 11 old cases · 11 DONE

Rust section: `upload-entry-windows` (card R7-16). Rust rows 12, of which 12 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | o1/w1/c01/c02/c04: text on the clipboard: summary with the length, read-only text preview; Upload sends … |  | text on the clipboard shows the summary and the preview and upload sends it | DONE | medium |  |
| 2 | c01/c02: a picture shows its size and the preview; Upload runs it through the image task to the host (FS… |  | a picture on the clipboard shows its size and the preview and upload sends… | DONE | medium |  |
| 3 | c01/c04: an empty clipboard says so and Upload is disabled; Cancel and Esc upload nothing |  | an empty clipboard says so and upload is disabled and cancel and esc uploa… | DONE | high |  |
| 4 | o1/c03: the tray's Upload ▸ Upload from clipboard asks with "Don't show this window again"; ticking it t… |  | the tray upload from clipboard offers dont show again and ticking it turns… | DONE | medium |  |
| 5 | o1: the ClipboardUpload hotkey job uploads directly without the window |  | the clipboard upload hotkey job uploads directly without the window | DONE | high |  |
| 6 | o1/w1/c01: prefilled from a clipboard URL; titled; Upload downloads the file and uploads it |  | the url window is prefilled from a clipboard url and upload downloads the … | DONE | high |  |
| 7 | c01/a1: validation — not a URL or another scheme disables Upload with the message; Enter submits only a … |  | a typed text that is no http or ftp url disables upload with the message a… | DONE | check | Pair by order; confirm it checks the same thing. |
| 8 | o1/w1/c01: titled "Shorten URL"; the shortener receives the URL and the short link is copied |  | the shorten window is titled and prefilled and enter shortens and copies t… | DONE | check | Pair by order; confirm it checks the same thing. |
| 9 | c01/a1: an empty box disables Shorten; Cancel sends nothing |  | an empty shorten box disables shorten and cancel sends nothing | DONE | high |  |
| 10 | o1/w1/c01: prefilled from the clipboard; counter in the app language; Upload sends the edited text |  | the text window is prefilled from the clipboard with a counter and upload … | DONE | medium |  |
| 11 | c01/a1: empty text disables Upload; Cancel and Esc send nothing |  | empty text disables upload and cancel and esc send nothing | DONE | high |  |

Unpaired Rust rows (1): a second clipboard picture in the same session shows its own size and….


<a id="uploads-old"></a>

#### uploads.test.ts — 6 old cases · 3 DONE, 2 NO ROW, 1 FAILING

Rust section: `uploads` (card R7-16). Rust rows 11, of which 11 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a capture is uploaded as multipart with the header, the response URL is copied and the task completes wi… |  | a capture uploads and the url reaches clipboard and history | DONE | check | Pair by order; confirm it checks the same thing. |
| 2 | the uploaded capture appears in the History window with its URL and in the Image history |  | a capture uploads and the url reaches clipboard and history | DONE | check | Pair by order; confirm it checks the same thing. |
| 3 | a file given on the command line is uploaded with the file destination (bare value, flow 18) |  | a file named on the command line is uploaded when the app starts | FAILING | check | Flow 01 §1 step 9.9: a file given as the only launch argument is uploaded. RED for the same reason. |
| 4 | a browser message handed over with -NativeMessagingInput uploads its text and the temp file is deleted (… |  | — | NO ROW | — | No Rust row names this case. |
| 5 | a path after a flag is swallowed as that flag's parameter and nothing is uploaded (FS-18-08) |  | — | NO ROW | — | No Rust row names this case. |
| 6 | a host error fails the task but never loses the capture |  | an upload to a destination that is not set up opens its settings page | DONE | check | Pair by order; confirm it checks the same thing. |

Unpaired Rust rows (9): a failing upload keeps the file and copies nothing; the clipboard upload window previews the clipboard text; the response window shows the host answer of a finished upload; the shorten url window opens when the clipboard holds no url; the text upload job without text opens the text window; the url upload job without a url opens the url window; upload in the clipboard window sends the text; the url upload window is prefilled with a clipboard url and empty for…; a url job that replaces the open url window prefills it with the curr….


<a id="visual-capture-old"></a>

#### visual-capture.test.ts — 7 old cases · 6 NO ROW, 1 FAILING

Rust section: `visual-capture` (card R5-18). Rust rows 1, of which 1 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | region capture overlay | S-CAP-01 | s cap 01 region capture overlay | FAILING | high | The overlay picture's dimmed-only pixels (five points outside the window frame, label, magnifier and toolbar) equal the fixture under the spec's 20 % dim (`BackgroundDim… |
| 2 | screen colour picker overlay | S-CAP-02 | — | NO ROW | — | No Rust row names this case. |
| 3 | scrolling capture window | S-CAP-03 | — | NO ROW | — | No Rust row names this case. |
| 4 | auto capture window | S-CAP-05 | — | NO ROW | — | No Rust row names this case. |
| 5 | screen recording bar | S-REC-01 | — | NO ROW | — | No Rust row names this case. |
| 6 | screen recording options | S-REC-03 | — | NO ROW | — | No Rust row names this case. |
| 7 | print options | S-COM-07 | — | NO ROW | — | No Rust row names this case. |

<a id="visual-common-old"></a>

#### visual-common.test.ts — 10 old cases · 10 NOT RUN

Rust section: `visual-common` (card R5-16). Rust rows 10, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | message box | S-COM-01 | s com 01 message box | NOT RUN | high | needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52 |
| 2 | input box | S-COM-02 | s com 02 input box | NOT RUN | high | needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52 |
| 3 | output box | S-COM-03 | s com 03 output box | NOT RUN | high | needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52 |
| 4 | error window | S-COM-04 | s com 04 error window | NOT RUN | high | needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52 |
| 5 | select box | S-COM-05 | s com 05 select box | NOT RUN | high | needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52 |
| 6 | FFmpeg missing prompt | S-NEW-06 | s new 06 ffmpeg missing prompt | NOT RUN | high | needs the FFmpeg missing prompt hook and the baseline images: B-52 |
| 7 | color picker | S-COM-06 | s com 06 color picker | NOT RUN | high | needs the colour picker window (B-44) and the baseline images (B-52) |
| 8 | print options | S-COM-07 | s com 07 print options | NOT RUN | high | needs the print options window (B-48), the editor (B-22) and the baseline images (B-52) |
| 9 | update available | S-COM-08 | s com 08 update available | NOT RUN | high | needs the update window (B-51) and the baseline images (B-52) |
| 10 | onboarding and checklist page | S-NEW-01 S-NEW-02 | s new 01 s new 02 onboarding and checklist page | NOT RUN | high | needs the start-up onboarding (R5-15 gap) and the baseline images: B-52 |

<a id="visual-destinations-old"></a>

#### visual-destinations.test.ts — 9 old cases · 9 NOT PORTED

Rust section: `visual-destinations` (card R7-16). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | S-DEST-01 on the Imgur page and S-DEST-02 while waiting for the browser |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | S-DEST-07 listing an SFTP folder |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | S-DEST-03 send email |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | S-DEST-04 YouTube video options |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | S-DEST-05 upload response |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | S-DEST-06 parser select |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | S-NEW-10 server trust prompt |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | S-CU-01 on the Request tab and the S-CU-01a syntax overlay |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 9 | S-NEW-03 on the items step and the S-NEW-04 report |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="visual-editor-old"></a>

#### visual-editor.test.ts — 8 old cases · 5 FAILING, 3 NOT RUN

Rust section: `visual-editor` (card R6-07). Rust rows 12, of which 8 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | S-ED-02 start screen and S-ED-03 New image |  | s ed 02 start screen and s ed 03 new image | FAILING | high | no reason in the report |
| 2 | S-ED-01 editor with a rectangle, S-ED-04 exit confirmation |  | s ed 01 editor with a rectangle s ed 04 exit confirmation | FAILING | high | no reason in the report |
| 3 | S-ED-05 insert image and S-ED-06 emoji picker |  | s ed 05 insert image s ed 06 emoji picker | FAILING | high | no reason in the report |
| 4 | S-ED-07 effect parameter dialog |  | s ed 07 effect parameter dialog | FAILING | high | no reason in the report |
| 5 | S-ED-08 toolbar customization |  | s ed 08 toolbar customization | FAILING | high | no reason in the report |
| 6 | the window with one effect, the packager and the Clear confirmation |  | the window with one effect the packager and the clear confirmation | NOT RUN | high | (no reason in the report) |
| 7 | the startup window, a pinned picture and its options |  | the startup window a pinned picture and its options | NOT RUN | high | (no reason in the report) |
| 8 | the image viewer on a grey picture |  | the image viewer on a grey picture | NOT RUN | high | (no reason in the report) |

Unpaired Rust rows (4): s ed 05 insert image and s ed 06 emoji picker; s fx 01 the window s fx 02 the packager s fx 03 the clear confirmation; s pin 01 startup s pin 02 pinned picture s pin 03 options; s view 01 the image viewer on a grey picture.


<a id="visual-history-old"></a>

#### visual-history.test.ts — 2 old cases · 2 NOT PORTED

Rust section: `visual-history` (card R7-17). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | history window | S-HIST-01 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | image history window | S-HIST-02 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="visual-pipeline-old"></a>

#### visual-pipeline.test.ts — 10 old cases · 10 NOT RUN

Rust section: `visual-pipeline` (card R5-19). Rust rows 10, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | after-capture window | S-PIPE-01 | s pipe 01 after capture window | NOT RUN | high | visual baseline of visual-pipeline; the window opens now (plan B1) but no baseline is made in B1 |
| 2 | before-upload window | S-PIPE-02 | s pipe 02 before upload window | NOT RUN | high | NOT VERIFIED on this machine. The one display is portrait 1080 × 1920 and has no baseline for the 900 × 560 window; `ui.screenshot` of a child viewport times out (see S-… |
| 3 | after-upload window | S-PIPE-03 | s pipe 03 after upload window | NOT RUN | high | NOT VERIFIED on this machine. The one display is portrait 1080 × 1920 and has no baseline; `ui.screenshot` of the `after-upload` child viewport fails with `screenshot ti… |
| 4 | file exists window | S-PIPE-04 | s pipe 04 file exists window | NOT RUN | high | `ui.screenshot` of a child viewport times out (the read-back never arrives for the dialog window): B-30 (windows follow-up) must make dialog windows capturable |
| 5 | large file warning | S-PIPE-05 | s pipe 05 large file warning | NOT RUN | high | the pipeline does not ask the large-file question yet: B-14 follow-up |
| 6 | multi-file upload confirmation | S-PIPE-06 | s pipe 06 multi file upload confirmation | NOT RUN | high | NOT VERIFIED on this machine (portrait 1080 × 1920 display, no baseline, child viewport screenshot times out); the multi-file question is also not asked yet (see pipelin… |
| 7 | shorten URL window | S-UPL-03 | s upl 03 shorten url window | NOT RUN | high | NOT VERIFIED on this machine. The upload windows are built now; the portrait 1080 × 1920 display has no baseline and a child viewport screenshot times out |
| 8 | clipboard upload window | S-UPL-01 | s upl 01 clipboard upload window | NOT RUN | high | NOT VERIFIED on this machine. The upload windows are built now; the portrait 1080 × 1920 display has no baseline and a child viewport screenshot times out |
| 9 | URL upload window | S-UPL-02 | s upl 02 url upload window | NOT RUN | high | NOT VERIFIED on this machine. The upload windows are built now; the portrait 1080 × 1920 display has no baseline and a child viewport screenshot times out |
| 10 | text upload window | S-UPL-04 | s upl 04 text upload window | NOT RUN | high | NOT VERIFIED on this machine. The upload windows are built now; the portrait 1080 × 1920 display has no baseline and a child viewport screenshot times out |

<a id="visual-settings-old"></a>

#### visual-settings.test.ts — 9 old cases · 9 NOT RUN

Rust section: `visual-settings` (card R5-21). Rust rows 9, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | application settings, every page | S-SET-01 | application settings every page | NOT RUN | high | the settings baselines are produced by the visual comparison sheet: B-52 |
| 2 | clipboard format editor overlay |  | clipboard format editor overlay | NOT RUN | high | the settings baselines are produced by the visual comparison sheet: B-52 |
| 3 | default task settings, General page | S-SET-02 | default task settings general page | NOT RUN | high | the settings baselines are produced by the visual comparison sheet: B-52 |
| 4 | action editor |  | action editor | NOT RUN | high | the settings baselines are produced by the visual comparison sheet: B-52 |
| 5 | watch folder editor |  | watch folder editor | NOT RUN | high | the settings baselines are produced by the visual comparison sheet: B-52 |
| 6 | notification buttons editor |  | notification buttons editor | NOT RUN | high | the settings baselines are produced by the visual comparison sheet: B-52 |
| 7 | image editor toolbar editor |  | image editor toolbar editor | NOT RUN | high | the settings baselines are produced by the visual comparison sheet: B-52 |
| 8 | hotkey settings with the macOS defaults | S-SET-03 | hotkey settings with the macos defaults | NOT RUN | high | the settings baselines are produced by the visual comparison sheet: B-52 |
| 9 | task settings of a workflow, every page | S-SET-02 | task settings of a workflow every page | NOT RUN | high | the settings baselines are produced by the visual comparison sheet: B-52 |

<a id="visual-shell-old"></a>

#### visual-shell.test.ts — 13 old cases · 10 NOT RUN, 3 FAILING

Rust section: `visual-shell` (card R5-20). Rust rows 13, of which 3 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | main window with its hotkey empty state | S-SHELL-01 | s shell 01 main window with its hotkey empty state | FAILING | high | Screenshot equals the dark baseline (light waits for theme follow-setting) |
| 2 | main window with thumbnails |  | s shell 01a main window with thumbnails | NOT RUN | high | needs capture fake (R5-10) |
| 3 | navigation rail | S-SHELL-02 | s shell 02 navigation rail | FAILING | high | Screenshot equals the dark baseline |
| 4 | tools flyout | S-SHELL-03 | s shell 03 tools flyout | FAILING | high | Screenshot with the Tools grid open equals the dark baseline |
| 5 | about | S-SHELL-06 | s shell 06 about | NOT RUN | high | About baseline not recorded (R5-15) |
| 6 | debug log | S-SHELL-07 | s shell 07 debug log | NOT RUN | high | debug log baseline not recorded (R5-15) |
| 7 | toast notification | S-SHELL-08 S-COM-10 | s shell 08 s com 10 toast notification | NOT RUN | high | toast window not built (R5-12) |
| 8 | actions toolbar | S-SHELL-09 | s shell 09 actions toolbar | NOT RUN | high | toolbar not built (R9-07) |
| 9 | actions toolbar editor | S-SHELL-10 | s shell 10 actions toolbar editor | NOT RUN | high | toolbar editor not built (R9-07) |
| 10 | drop window | S-SHELL-11 | s shell 11 drop window | NOT RUN | high | BLOCKED: waits for R7-13 (drop window) |
| 11 | quick task menu | S-SHELL-12 | s shell 12 quick task menu | NOT RUN | high | visual baseline of visual-shell; the menu opens now (plan B1) but no baseline is made in B1 |
| 12 | quick task menu editor | S-SHELL-13 | s shell 13 quick task menu editor | NOT RUN | high | editor not built (R9-07) |
| 13 | start screen | S-SHELL-05 | s shell 05 start screen | NOT RUN | high | baseline not recorded; the window is covered by unit tests (R5-15) |

<a id="visual-tools-old"></a>

#### visual-tools.test.ts — 27 old cases · 27 NOT PORTED

Rust section: `visual-tools` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | image combiner | S-TOOL-01 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | image splitter | S-TOOL-02 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | image resizer | S-TOOL-03 | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | image converter | S-TOOL-04 | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | image thumbnailer | S-TOOL-06 | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | icon converter | S-TOOL-08 | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | image watermark | S-TOOL-05 | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | image comparer | S-TOOL-07 | — | NOT PORTED | — | Whole case: no Rust test. |
| 9 | background remover | S-TOOL-09 | — | NOT PORTED | — | Whole case: no Rust test. |
| 10 | OCR window and its language pack manager | S-TOOL-10 S-NEW-09 | — | NOT PORTED | — | Whole case: no Rust test. |
| 11 | QR code | S-TOOL-11 | — | NOT PORTED | — | Whole case: no Rust test. |
| 12 | metadata | S-TOOL-12 | — | NOT PORTED | — | Whole case: no Rust test. |
| 13 | analyze image | S-TOOL-13 | — | NOT PORTED | — | Whole case: no Rust test. |
| 14 | video converter | S-TOOL-14 | — | NOT PORTED | — | Whole case: no Rust test. |
| 15 | video trimmer | S-TOOL-15 | — | NOT PORTED | — | Whole case: no Rust test. |
| 16 | video thumbnailer | S-TOOL-16 | — | NOT PORTED | — | Whole case: no Rust test. |
| 17 | video player and animated GIF maker from the Tools flyout | S-TOOL-17 S-TOOL-18 | — | NOT PORTED | — | Whole case: no Rust test. |
| 18 | animated GIF trimmer | S-TOOL-19 | — | NOT PORTED | — | Whole case: no Rust test. |
| 19 | hash checker | S-TOOL-20 | — | NOT PORTED | — | Whole case: no Rust test. |
| 20 | directory indexer from Tools ▸ Index folder | S-TOOL-21 | — | NOT PORTED | — | Whole case: no Rust test. |
| 21 | borderless window | S-TOOL-22 | — | NOT PORTED | — | Whole case: no Rust test. |
| 22 | inspect window | S-TOOL-23 | — | NOT PORTED | — | Whole case: no Rust test. |
| 23 | ruler | S-TOOL-24 | — | NOT PORTED | — | Whole case: no Rust test. |
| 24 | mouse highlighter | S-TOOL-25 | — | NOT PORTED | — | Whole case: no Rust test. |
| 25 | clipboard viewer | S-TOOL-26 | — | NOT PORTED | — | Whole case: no Rust test. |
| 26 | monitor test | S-TOOL-27 | — | NOT PORTED | — | Whole case: no Rust test. |
| 27 | network monitor | S-TOOL-28 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="visual-w3-tools-b-old"></a>

#### visual-w3-tools-b.test.ts — 3 old cases · 3 NOT PORTED

Rust section: `visual-w3-tools-b` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | file downloader waiting for the FFmpeg download | S-COM-09 F-REC-24 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | scrolling capture region border | S-CAP-04 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | recorder setup bar | S-REC-02 F-REC-21 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-int-capture-old"></a>

#### w3-int-capture.test.ts — 2 old cases · 2 NOT PORTED

Rust section: `w3-int-capture` (card R5-18). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | asks the capturer for a transparent shot and saves the window with its alpha |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | SendImageToPrinter opens the print window with the capture; Print sends it and the task completes |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-int-hotkeys-old"></a>

#### w3-int-hotkeys.test.ts — 2 old cases · 2 NOT RUN

Rust section: `w3-int-hotkeys` (card R5-17). Rust rows 2, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a PrtSc that cannot be registered on Windows gets the failed status and a message naming the Snipping To… | FS-03-10 | a failed prtsc on windows names the snipping tool | NOT RUN | medium | (no reason in the report) |
| 2 | DisableHotkeysOnFullscreen ignores hotkeys while a fullscreen app is in front; off, the same press captu… | F-HK-06 | disable on fullscreen ignores hotkeys in front of a fullscreen app | NOT RUN | medium | (no reason in the report) |

<a id="w3-int-integration-old"></a>

#### w3-int-integration.test.ts — 7 old cases · 7 NOT PORTED

Rust section: `w3-int-integration` (card R9-14). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | Windows: Upload with, Edit with, Send To and run at login are written and removed | F-INT-05 F-INT-06 F-INT-07 F-INT-08 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | Linux: run at login and the file types are desktop and MIME files under the home folder, removed again |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | a portable app leaves the registry alone; an installed one registers the missing .sxcu and .sxie types |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | Disabled by user is explained and can be turned on; Enabled and Disabled toggle; a policy locks the swit… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | Windows: every key, value and shortcut the app writes is deleted by the NSIS uninstall section |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | Linux: the deb's postrm removes every file the app wrote in each user's home folder |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | the installer adds the desktop shortcut and the Print Screen switch per user; the other tasks are the In… |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-int-launch-old"></a>

#### w3-int-launch.test.ts — 1 old cases · 1 NOT RUN

Rust section: `w3-int-launch` (card R5-16). Rust rows 1, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | run once the reload ends (exactly once), and are dropped when it takes longer than 5 s |  | run once the reload ends exactly once and are dropped when it takes longer… | NOT RUN | high | needs a launch router pause / resume control hook and the forwarded `-PrintScreen` job: B-51 |

<a id="w3-int-settings-old"></a>

#### w3-int-settings.test.ts — 1 old cases · 1 NOT RUN

Rust section: `w3-int-settings` (card R5-21). Rust rows 1, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | an encrypted secret that cannot be decrypted here is blanked, listed to re-enter, and not saved |  | an encrypted secret that cannot be decrypted here is blanked listed to re … | NOT RUN | high | needs a native file dialog answer hook for the import wizard (R5-13 gap): B-19 follow-up |

<a id="w3-mac-frozen-tools-old"></a>

#### w3-mac-frozen-tools.test.ts — 2 old cases · 2 NOT PORTED

Rust section: `w3-mac-frozen-tools` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the ruler opens one window per display at that display's scale; Escape on one closes both | F-T-26 S-TOOL-24 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | a click on the scale-2 display's picker copies that display's pixel and closes every picker window | F-T-04 S-CAP-02 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-mac-integration-old"></a>

#### w3-mac-integration.test.ts — 2 old cases · 2 NOT PORTED

Rust section: `w3-mac-integration` (card R9-14). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | Copy file to clipboard is read by AppleScript as the saved file's URL |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | an opened .sxcu asks to import it like -CustomUploader; an opened picture is taken in as a file task |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-mac-jobs-old"></a>

#### w3-mac-jobs.test.ts — 82 old cases · 74 DONE, 8 NOT RUN

Rust section: `w3-mac-jobs` (card R5-17). Rust rows 89, of which 81 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the table covers every HotkeyType value but None |  | the table covers every job but none | DONE | medium |  |
| 2 | FileUpload |  | file upload | DONE | high |  |
| 3 | FolderUpload |  | folder upload | DONE | high |  |
| 4 | ClipboardUpload |  | clipboard upload | DONE | high |  |
| 5 | ClipboardUploadWithContentViewer |  | clipboard upload with content viewer | DONE | high |  |
| 6 | UploadText |  | upload text | DONE | high |  |
| 7 | UploadURL |  | upload url | DONE | high |  |
| 8 | DragDropUpload |  | drag drop upload | DONE | high |  |
| 9 | ShortenURL |  | shorten url | DONE | high |  |
| 10 | StopUploads |  | stop uploads | DONE | high |  |
| 11 | PrintScreen |  | print screen | DONE | high |  |
| 12 | ActiveWindow |  | active window | NOT RUN | high | ActiveWindow: the fake capture cannot capture a window: the capture ends with error.capture |
| 13 | CustomWindow |  | custom window | NOT RUN | high | CustomWindow: the fake capture cannot capture a window: the capture ends with error.capture |
| 14 | ActiveMonitor |  | active monitor | DONE | high |  |
| 15 | RectangleRegion |  | rectangle region | DONE | high |  |
| 16 | CustomRegion |  | custom region | DONE | high |  |
| 17 | LastRegion |  | last region | DONE | high |  |
| 18 | ScrollingCapture |  | scrolling capture | DONE | high |  |
| 19 | AutoCapture |  | auto capture | DONE | high |  |
| 20 | StartAutoCapture |  | start auto capture | DONE | high |  |
| 21 | StopAutoCapture |  | stop auto capture | DONE | high |  |
| 22 | ScreenRecorder |  | screen recorder | DONE | high |  |
| 23 | ScreenRecorderActiveWindow |  | screen recorder active window | DONE | high |  |
| 24 | ScreenRecorderCustomRegion |  | screen recorder custom region | DONE | high |  |
| 25 | StartScreenRecorder |  | start screen recorder | NOT RUN | high | StartScreenRecorder: without a last region the recorder answers not started; $TS falls back to the custom region |
| 26 | ScreenRecorderGIF |  | screen recorder gif | DONE | high |  |
| 27 | ScreenRecorderGIFActiveWindow |  | screen recorder gif active window | DONE | high |  |
| 28 | ScreenRecorderGIFCustomRegion |  | screen recorder gif custom region | DONE | high |  |
| 29 | StartScreenRecorderGIF |  | start screen recorder gif | NOT RUN | high | StartScreenRecorderGIF: without a last region the recorder answers not started; $TS falls back to the custom region |
| 30 | StopScreenRecording |  | stop screen recording | DONE | high |  |
| 31 | PauseScreenRecording |  | pause screen recording | DONE | high |  |
| 32 | AbortScreenRecording |  | abort screen recording | DONE | high |  |
| 33 | ColorPicker |  | color picker | DONE | high |  |
| 34 | ScreenColorPicker |  | screen color picker | DONE | high |  |
| 35 | Ruler |  | ruler | DONE | high |  |
| 36 | MouseHighlighter |  | mouse highlighter | DONE | high |  |
| 37 | PinToScreen |  | pin to screen | DONE | high |  |
| 38 | PinToScreenFromScreen |  | pin to screen from screen | DONE | medium |  |
| 39 | PinToScreenFromClipboard |  | pin to screen from clipboard | DONE | high |  |
| 40 | PinToScreenFromFile |  | pin to screen from file | DONE | medium |  |
| 41 | PinToScreenCloseAll |  | pin to screen close all | DONE | high |  |
| 42 | ImageEditor |  | image editor | DONE | high |  |
| 43 | ImageBeautifier |  | image beautifier | DONE | high |  |
| 44 | ImageEffects |  | image effects | DONE | high |  |
| 45 | ImageViewer |  | image viewer | DONE | high |  |
| 46 | BackgroundRemover |  | background remover | DONE | high |  |
| 47 | ImageComparer |  | image comparer | DONE | high |  |
| 48 | IconConverter |  | icon converter | DONE | high |  |
| 49 | ImageCombiner |  | image combiner | DONE | high |  |
| 50 | ImageSplitter |  | image splitter | DONE | high |  |
| 51 | ImageResizer |  | image resizer | DONE | high |  |
| 52 | ImageConverter |  | image converter | DONE | high |  |
| 53 | ImageWatermark |  | image watermark | DONE | high |  |
| 54 | ImageThumbnailer |  | image thumbnailer | DONE | high |  |
| 55 | VideoConverter |  | video converter | DONE | high |  |
| 56 | VideoTrimmer |  | video trimmer | DONE | high |  |
| 57 | VideoThumbnailer |  | video thumbnailer | DONE | high |  |
| 58 | AnalyzeImage |  | analyze image | DONE | high |  |
| 59 | OCR |  | ocr | DONE | high |  |
| 60 | QRCode |  | qr code | DONE | high |  |
| 61 | QRCodeDecodeFromScreen |  | qr code decode from screen | DONE | high |  |
| 62 | QRCodeScanRegion |  | qr code scan region | DONE | high |  |
| 63 | HashCheck |  | hash check | DONE | high |  |
| 64 | Metadata |  | metadata | DONE | high |  |
| 65 | StripMetadata |  | strip metadata | NOT RUN | high | StripMetadata: the result message has no toast yet (the data tools' silent-mode sink is empty) |
| 66 | IndexFolder |  | index folder | DONE | high |  |
| 67 | ClipboardViewer |  | clipboard viewer | DONE | high |  |
| 68 | BorderlessWindow |  | borderless window | DONE | high |  |
| 69 | ActiveWindowBorderless |  | active window borderless | NOT RUN | high | ActiveWindowBorderless: the fake window controller keeps no call log to read |
| 70 | ActiveWindowTopMost |  | active window top most | NOT RUN | high | ActiveWindowTopMost: the fake window controller keeps no call log to read |
| 71 | InspectWindow |  | inspect window | DONE | high |  |
| 72 | NetworkMonitor |  | network monitor | DONE | high |  |
| 73 | MonitorTest |  | monitor test | DONE | high |  |
| 74 | DisableHotkeys |  | disable hotkeys | DONE | high |  |
| 75 | OpenMainWindow |  | open main window | DONE | high |  |
| 76 | OpenScreenshotsFolder |  | open screenshots folder | DONE | high |  |
| 77 | OpenHistory |  | open history | DONE | high |  |
| 78 | OpenImageHistory |  | open image history | DONE | high |  |
| 79 | ToggleActionsToolbar |  | toggle actions toolbar | DONE | high |  |
| 80 | ToggleTrayMenu |  | toggle tray menu | NOT RUN | high | ToggleTrayMenu: the job pops the real macOS menu up and blocks in the menu's own event loop until a person closes it, so no E2E can run it. The job reaching the app is `… |
| 81 | AnimatedGifTrimmer |  | animated gif trimmer | DONE | high |  |
| 82 | ExitShareX quits the app |  | exit sharex | DONE | medium |  |

Unpaired Rust rows (7): a recording of the active window without one answers not started; analyze image captures a region through the overlay; qr code scan region decodes a drawn code in the picked region; the gif trimmer job opens the window on its file and length; the ocr region job keeps the app answering until the user decides; the video converter job opens the window on its file; the video trimmer job opens the window on its file and length.


<a id="w3-mac-permissions-old"></a>

#### w3-mac-permissions.test.ts — 3 old cases · 3 NOT RUN

Rust section: `w3-mac-permissions` (card R5-16). Rust rows 3, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a never-asked permission shows as not granted, the start opens the Screen Recording pane, and each Open … |  | a never asked permission shows as not granted the start opens the screen r… | NOT RUN | high | needs the start-up onboarding and the pane opened at start (R5-15 gap): B-19 follow-up |
| 2 | the Checklist settings page opens the same panes |  | the checklist settings page opens the same panes | NOT RUN | high | needs the Checklist page reached by id from the Application settings window: B-19 follow-up |
| 3 | a granted Screen Recording permission opens no pane at the start, even while Accessibility is missing |  | a granted screen recording permission opens no pane at the start even whil… | NOT RUN | high | needs the start-up onboarding (R5-15 gap): B-19 follow-up |

<a id="w3-tools-a-analyze-indexer-old"></a>

#### w3-tools-a-analyze-indexer.test.ts — 5 old cases · 5 NOT PORTED

Rust section: `w3-tools-a-analyze-indexer` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | OpenAI, OpenAI legacy, Gemini and OpenRouter each send their own request shape with the prompt, the pict… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | Test connection and Load models reach each provider's models endpoint; auto analyze and auto copy run wi… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | the options shape the text listing: hidden files, folders only, sizes, footer and indentation |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | HTML with a custom CSS file is saved with that CSS; Upload sends the output as a file with the format's … |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | the IndexFolder job on a folder indexes with the saved settings and uploads without opening the window |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-tools-a-image-tools-old"></a>

#### w3-tools-a-image-tools.test.ts — 9 old cases · 9 NOT PORTED

Rust section: `w3-tools-a-image-tools` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | splitter: a 2 × 2 grid of the quadrant picture writes quad1..quad4, each one quadrant's colour | F-T-10 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | resizer: Stretch squeezes all four bands, Fill crops the middle two, Fit letterboxes with transparent ba… | F-T-11 | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | converter: 24-bit BMP and JPEG flatten the transparent half on white; 32-bit BMP keeps the transparency | F-T-12 | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | watermark: a 50 % image mark at 50 % opacity, bottom right with a 5 px margin, blends white over red at … | F-T-13 | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | thumbnailer: a 20 × 20 thumbnail covers the centre of the half-red half-blue picture | F-T-14 | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | combiner: vertical, centred, 5 px apart with auto fill gives an 80 × 105 image task file | F-T-09 | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | comparer: half the pixels differ → Similarity: 50%; Diff View is black where equal and white where diffe… | F-T-15 | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | icon converter: 16, 32 and 256 at 32 bits hold the letterboxed picture; 8 bits writes 8-bit entries | F-T-16 | — | NOT PORTED | — | Whole case: no Rust test. |
| 9 | each device is saved; CPU and Auto produce the golden mask; Save overwrites the PNG and Save as writes w… |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-tools-a-ocr-color-metadata-old"></a>

#### w3-tools-a-ocr-color-metadata.test.ts — 5 old cases · 5 NOT PORTED

Rust section: `w3-tools-a-ocr-color-metadata` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | language, scale and single line each start a new run; a new service link opens with the text and closing… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | hex, HSB and CMYK each round-trip to the same colour; an 8-digit hex carries alpha |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | copied and eyedropped colours join the recent colours newest first; the saved list keeps alpha as #AARRG… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | reads PNG text, JPEG EXIF, MP4, Matroska, AVI and WMV tags; Copy all writes Group/Tag/Value lines |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | Strip asks first; Cancel keeps the tags, Strip removes them in place and a second strip finds nothing |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-tools-a-video-old"></a>

#### w3-tools-a-video.test.ts — 8 old cases · 8 NOT PORTED

Rust section: `w3-tools-a-video` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | HEVC NVENC, H.264 AMF and HEVC QSV pass their encoder, profile and bitrate; HEVC gets hvc1; the target b… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | the slider's constant quality becomes -crf; switching codec resets it to that codec's default; an animat… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | a running job shows FFmpeg's progress and Stop ends it without a file or an opened folder; a failure sho… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | a finished conversion opens its folder (the file selected) only when Open the output folder is ticked |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | typed times, frame steps and Set start here move the selection; Reset restores it; the cut has the selec… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | four evenly spaced JPEG frames land in the custom folder at 3, 6, 9 and 12 s; random frames fall inside … |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | a 2-column sheet of 32 px wide cells is padding·2 + 2·32 + spacing wide; video info adds a header; kept … |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | opens by Ctrl+O and by a drop; steps frames; seeks stop at both ends; F11 / Alt+Enter toggle fullscreen … |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-tools-b-actions-old"></a>

#### w3-tools-b-actions.test.ts — 4 old cases · 4 NOT PORTED

Rust section: `w3-tools-b-actions` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | empty Args passes the quoted input path alone; without an output extension the capture itself is uploaded |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | the extension filter skips programs whose list does not hold the capture's extension (any separator, any… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | %input/%output with an output extension: the app waits for the program, uploads its output and deletes t… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | a chain hands each action the previous output; inactive and missing programs are skipped and the pipelin… |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-tools-b-capture-old"></a>

#### w3-tools-b-capture.test.ts — 2 old cases · 2 NOT PORTED

Rust section: `w3-tools-b-capture` (card R5-18). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | the Capture page of the task settings has no Auto-hide taskbar row |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | ActiveWindow with the stored flag on captures exactly the window and asks only for that window |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-tools-b-ffmpeg-download-old"></a>

#### w3-tools-b-ffmpeg-download.test.ts — 2 old cases · 2 NOT PORTED

Rust section: `w3-tools-b-ffmpeg-download` (card R8-09). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | an archive without FFmpeg installs nothing; the prompt names the reason and offers Retry |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | Retry with a good archive installs an executable FFmpeg, records with it, and the next recording does no… |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-tools-b-ruler-old"></a>

#### w3-tools-b-ruler.test.ts — 2 old cases · 2 NOT PORTED

Rust section: `w3-tools-b-ruler` (card R9-13). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | hover run length, tolerance wheel, H/V/Space axis, nudge and Ctrl+C | FS-15-13 | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | a drag snaps to the box; right-click removes the measurement under it, Delete clears, right-click on not… | FS-15-13 | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-tools-b-video-old"></a>

#### w3-tools-b-video.test.ts — 10 old cases · 10 NOT PORTED

Rust section: `w3-tools-b-video` (card R8-10). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | every codec family writes its container and passes its encoder, quality and audio arguments to FFmpeg |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | the target bitrate replaces CRF for a software codec |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | Lossless copies the streams (-c copy) into the input's container; the output is a playable cut |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | Re-encode encodes H.264/AAC with even dimensions into an MP4 |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | Parent folder writes the frames next to the video and Upload created thumbnails sends each one to the de… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 6 | a contact sheet in the parent folder keeps only the sheet with the suffix unless Keep screenshots is on;… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 7 | Space plays/pauses, ←/→ seek 5 s, ↑/↓ change the volume by 5 % and M mutes |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 8 | the delay is written to every frame and the repeat count into the loop block; Loop off writes no loop bl… |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 9 | Lossless copies the selected frames' compressed data byte for byte |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 10 | Re-encode redraws the selected frames with their delays (new compressed data) |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="w3-tools-b-window-tools-old"></a>

#### w3-tools-b-window-tools.test.ts — 5 old cases · 4 DONE, 1 NO ROW

Rust section: `w3-tools-b-window-tools` (card R9-13), `tools-system-windows` (card R9-13). Rust rows 6, of which 6 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | picks a window and a control, copies the details, sets Always on top and the opacity on the picked window | FS-15-12 | the inspect window picks a window and a control and copies them | DONE | medium |  |
| 2 | the mode select shows each mode's options and saves; Circle paints the always-on circle of the radius, R… | FS-15-14 | — | NO ROW | — | No Rust row names this case. |
| 3 | text, image and files are each listed with their detail and preview | FS-15-14 | the clipboard viewer lists text and an image and clears | DONE | check | Pair by order; confirm it checks the same thing. |
| 4 | paints the grayscale level, the RGB colour, the gradient ends, the line/checker pattern cells and moving… | FS-15-14 | the monitor test switches modes and closes | DONE | check | Pair by order; confirm it checks the same thing. |
| 5 | a good line shows the latency tiles and a Connected event; a drop counts a disconnect; events reach the … | FS-15-14 | the network monitor shows events and writes the log | DONE | medium |  |

Unpaired Rust rows (2): the window settings are disabled where the platform refuses them; the borderless window lists windows and saves its options.


<a id="watch-folders-settings-old"></a>

#### watch-folders-settings.test.ts — 2 old cases · 2 NOT PORTED

Rust section: `watch-folders-settings` (card R7-17). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a file created in a workflow's watch folder is uploaded with that workflow's settings |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | adds, edits and removes watch folders; Cancel discards; the list is saved |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="watch-folders-timing-old"></a>

#### watch-folders-timing.test.ts — 4 old cases · 4 NOT PORTED

Rust section: `watch-folders-timing` (card R7-17). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | a new file starts one readiness wait and a duplicate within 1 s is ignored |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | the first check is at 1 s, then every 250 ms; four stable reads make the upload |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | is uploaded only once its size stops changing, with its final content |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | is given up after 5 s of checking and never uploaded |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="watch-folders-old"></a>

#### watch-folders.test.ts — 5 old cases · 5 NOT PORTED

Rust section: `watch-folders` (card R7-17). Rust rows 0, of which 0 run. Placeholder only: no case of this file has a Rust test.

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | only files matching the filter are uploaded; sub-folders count only with the switch on |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 2 | the same file created twice within 1 s is uploaded once |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 3 | the file is moved before upload; a colliding name becomes "name (2)" |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 4 | disabled watching uploads nothing; enabling with a new filter applies at once |  | — | NOT PORTED | — | Whole case: no Rust test. |
| 5 | keep the watchers (no re-subscription, no missed file); editing the watch folder itself subscribes again |  | — | NOT PORTED | — | Whole case: no Rust test. |

<a id="window-host-release-old"></a>

#### window-host-release.test.ts — 1 old cases · 1 NOT RUN

Rust section: `window-host-release` (card R5-16). Rust rows 1, of which 0 run. 

| # | Old case | Ids | New (Rust test) | Status | Match | What is missing |
|---|---|---|---|---|---|---|
| 1 | creating and destroying windows leaves the main-process heap flat | F-APP-01 | f app 01 creating and destroying windows leaves the main process heap flat | NOT RUN | high | no Rust analogue: egui windows hold no protocol host; the open/close soak of windows is B-52 |

## 5. The 37 cases the old report itself lists as not written

The working copy of the Electron report has a section `## Missing E2E cases` (lines 7982-8277), added 2026-12-14 and **not committed** at the pin. It lists cases the Electron suite should have and does not. A port that only copies the old suite inherits these gaps. **Rust function** = whether the Rust code has the thing (grep for its test id in the named file; I did not run it). **Rust E2E** = the closest Rust row.

| Old file | # | Case | Rust function | Rust E2E | Result |
|---|---|---|---|---|---|
| recorder-setup | 1 | the Start delay panel enables the delay, picks a preset, and Record counts down before re… | found: `features/domain/recording/src/ui/setup.rs:271` (`render_delay_tools`, id `rec-setup-delay`) | none | NO ROW |
| recorder-setup | 2 | the Mouse highlighter panel changes the three click switches and the radius, and the tool… | found: `setup.rs:22` (`Highlighter` options of the bar) | none | NO ROW |
| recorder-setup | 3 | the Camera panel: device, refresh, and the Overlay and Capture tabs | found: `setup.rs:82-86` (camera tab, refresh request) | none | NO ROW |
| recorder-setup | 4 | the Microphone and System audio panels: device, refresh and recording volume reach the re… | found: `setup.rs:117-143` (microphone and system-audio sources) | partly: `the setup bar offers the microphone ffmpeg reports` (pass) checks the device list only; no gain, refresh or argv | PARTLY |
| recorder-setup | 5 | a source that is on without a usable device shows the error line and disables Record | found: `setup.rs` id `rec-setup-error`, `setup_error` | none | NO ROW |
| recorder-setup | 6 | Options → Recording: FPS, bitrate, fixed duration and duration | found: `setup.rs` ids `rec-setup-fps/bitrate/fixed/duration` | none | NO ROW |
| recorder-setup | 7 | Options → Bar: the three switches change the saved settings and the recorder bar | found: `setup.rs` ids `rec-setup-show-bar/timer/labels` | none | NO ROW |
| recorder-setup | 8 | Record hands the edited draft to the recording | found: `setup.rs` | close: `record on the setup bar starts the recording` (pass); it does not say the edited draft reaches the argv | PARTLY |
| recorder-setup | 9 | Escape cancels the setup bar like Cancel | found: `setup.rs:181` (Escape cancels like Cancel) | Cancel only: `the setup bar opens first and cancel records nothing` (pass); Escape not named | PARTLY |
| cov-b-recorder | 1 | the voice button turns the microphone on and off and its icon follows | found: `features/domain/recording/src/ui/render.rs` (id `rec-voice`) | none | NO ROW |
| app-windows | 1 | About shows the commit of the build | found: `crates/shell/src/app_windows/about.rs` (commit) | none: `about opens from the navigation with the versions and links` (pass) does not name the commit | NO ROW |
| checklist-page | 1 | the Checklist page shows its legend with every status badge | found: `features/core/permissions/src/ui/checklist.rs` | none; the checklist rows of `onboarding` and `w3-mac-permissions` are not run | NO ROW |
| history-window | 1 | the history settings window shows a loading note until the stored values arrive | not found: grep for `history-settings-loading` finds nothing; whether Rust loads the values asynchronously was not checked | none (may not apply) | NO ROW |
| hover-hint | 1 | hover hints show the name and the shortcut after a short delay and leave with the pointer | **missing:** only an egui tooltip (`crates/ui-kit/src/widgets/surfaces.rs:71`), not the old 450 ms hover-hint layer | none | NO ROW |
| cov-a-system-tools | 1 | Inspect window: the "not possible on macOS" note shows and the topmost switch is disabled | `WindowTopmost` is `Partial` on macOS (`features/catalog/src/capabilities.rs:127`) | close: `the window settings are disabled where the platform refuses them` (tools-system-windows, pass); confirm it is the Inspect window | PARTLY |
| cov-a-system-tools | 2 | Inspect window: Refresh reads the windows again | not checked | none: `inspect window` (w3-mac-jobs) only checks that the window draws | NO ROW |
| cov-a-system-tools | 3 | Monitor test: the close button closes the window | not checked | covered: `the monitor test switches modes and closes` (pass) | COVERED |
| cov-a-system-tools | 4 | Network monitor: Open log opens the log file | found: `features/domain/tools-screen/src/system/commands.rs` | none: `the network monitor shows events and writes the log` (pass) does not press Open log | NO ROW |
| editor-tool-matrix | 1 | the shadow popup: colour, blur, opacity and offsets change the annotation | found: `features/domain/editor/src/option_bar.rs` (shadow) | partly: `tools without options show an empty bar the shadow toggle opens the shadow popup on right click` (pass) opens the popup; no values changed | PARTLY |
| editor-background | 1 | the background gradient colours change the canvas | not checked | none | NO ROW |
| cov-e-editor-panels | 1 | Resize canvas: the background colour fills the added area | not checked | covered?: `resize canvas the side fields and the colour grow the canvas` (pass) | COVERED |
| cov-e-editor-panels | 2 | Auto crop: the tolerance decides how much of a nearly flat border is trimmed | not checked | partly: `auto crop the tolerance slider is in the dialog apply crops the uniform border` (pass); no flat-border tolerance case | PARTLY |
| editor-start-and-dialogs | 1 | New image: Solid and Transparent create different pictures | not checked | partly: `a transparent new image is fully transparent` (pass); the Solid half is not named | PARTLY |
| editor-start-and-dialogs | 2 | the start screen loads a picture from a typed address | not checked | none | NO ROW |
| region-capture-annotate | 1 | the Confirm button commits the annotated region | found: `features/domain/capture/src/ui/toolbar.rs` | none | NO ROW |
| shell-quick-windows | 1 | the quick task menu runs the preset that is clicked | found: the quick task menu exists (`pipeline-windows` row opens it) | close: `a waiting quick task question opens the menu and continue answers it` (pass); a click on one preset is not named | PARTLY |
| destinations | 1 | the response window's Open URL button opens the result address | found: `features/domain/tasks/src/ui/after_upload.rs` | none | NO ROW |
| tools-background-remover | 1 | Background remover: model, device and guide | found: `features/domain/tools-image/src/ui/remover_model.rs` | none: only `the remover opens empty with its actions disabled` and a restart row | NO ROW |
| cov-c-ffmpeg-options | 1 | FFmpeg options: changing the video source is saved and reaches the command line | not checked | none: `the video tab shows the panel of the saved codec` (pass) is the codec | NO ROW |
| settings-application-sweep | 1 | a size control's Reset button restores its default | found: Reset button of the size editor (`settings-window` row says "boxes and Reset shown") | partly: that row shows Reset but does not click it | PARTLY |
| shell-app-windows | 1 | About: the Team and Links column | found | covered: `s shell 06 c02 s shell 06 c04 team and links sections each link goes to its page` (pass) | COVERED |
| visual-common | 1 | Print preview has light and dark baselines | window kind `print-preview` exists (`kinds.rs:136`) | none | NO ROW |
| visual-tools | 1 | Analyze image options has light and dark baselines | not checked | none | NO ROW |
| visual-states | 1 | screens that the design shows in several states have a baseline for each state | not checked | none | NO ROW |
| layout-language | 1 | the longest translation fits every screen | not checked | none | NO ROW |
| layout-min-size | 1 | every window works at its minimum size | not checked | none | NO ROW |
| visual-* | 1 | the visual suites have baselines on Windows and Linux | n/a | none: Windows and Linux columns of the Rust report are empty; needs those machines | NO ROW |

Result: 25 NO ROW, 9 PARTLY, 3 COVERED. The old report also has a table `Fixes that are not test cases` (lines 8264-8277); it is not repeated here.

## 6. Spec ids with no E2E tag

`cargo xtask trace --side e2e` (binary built 18:58, run read-only; output equals v4/05) printed `788 ids checked, 267 with gaps`. A **gap** = no E2E test carries the id in a `/// Covers: [ID]` line. `F-` = function (468 in the inventory), `FS-` = flow scenario (205), `S-` = screen (115). The text of each id is in `docs/review/sharex-functionality-inventory.md`, `docs/flow/*.md` and `docs/design/README.md`. A tag only means a test names the id, not that the test is strong. `F-APP-13` is named only in a comment of `shell_toolbar_drop.rs`, a file with 0 tests.

**Functions (104):** F-APP-03, F-APP-04, F-APP-08, F-APP-10, F-APP-13, F-APP-16, F-APP-18, F-APP-22, F-SET-02, F-SET-03, F-SET-04, F-SET-09, F-SET-10, F-SET-11, F-SET-17, F-SET-18, F-SET-19, F-HK-02, F-HK-03, F-HK-04, F-HK-05, F-HK-06, F-HK-12, F-HK-13, F-HK-14, F-CAP-04, F-CAP-05, F-CAP-07, F-CAP-08, F-CAP-09, F-CAP-10, F-CAP-11, F-CAP-12, F-CAP-14, F-CAP-15, F-CAP-16, F-CAP-17, F-CAP-19, F-CAP-20, F-RGN-02, F-RGN-22, F-PIPE-11, F-PIPE-13, F-PIPE-15, F-PIPE-20, F-PIPE-21, F-PIPE-22, F-PIPE-31, F-UP-19, F-UP-23, F-UP-38, F-TASK-29, F-REC-02, F-REC-03, F-REC-05, F-REC-06, F-REC-07, F-REC-11, F-REC-12, F-REC-13, F-REC-14, F-REC-15, F-REC-16, F-REC-17, F-REC-18, F-REC-19, F-REC-20, F-REC-21, F-REC-23, F-REC-24, F-REC-25, F-SCR-02, F-SCR-03, F-SCR-04, F-SCR-05, F-SCR-06, F-AUTO-01, F-AUTO-03, F-WF-01, F-WF-02, F-WF-03, F-WF-05, F-T-03, F-T-07, F-T-22, F-T-23, F-T-32, F-INT-02, F-INT-03, F-INT-04, F-INT-06, F-INT-07, F-INT-08, F-INT-10, F-INT-13, F-UI-11, F-L10N-01, F-THEME-01, F-UPD-01, F-UPD-02, F-UPD-03, F-UPD-06, F-UPD-07, F-UPD-08.

**Flow scenarios (70):** FS-01-03, FS-01-08, FS-01-12, FS-01-13, FS-02-03, FS-02-04, FS-02-05, FS-02-07, FS-02-10, FS-02-12, FS-03-01, FS-03-02, FS-03-04, FS-03-06, FS-03-07, FS-03-10, FS-05-05, FS-05-07, FS-05-08, FS-05-09, FS-05-11, FS-06-05, FS-06-08, FS-07-06, FS-09-09, FS-10-10, FS-11-02, FS-11-03, FS-11-04, FS-11-05, FS-11-06, FS-11-07, FS-11-08, FS-11-10, FS-11-11, FS-11-12, FS-12-01, FS-12-02, FS-12-03, FS-12-04, FS-12-05, FS-13-01, FS-13-02, FS-13-03, FS-13-04, FS-13-05, FS-13-06, FS-13-07, FS-14-04, FS-15-05, FS-15-06, FS-15-07, FS-15-08, FS-15-09, FS-15-10, FS-17-09, FS-18-01, FS-18-02, FS-18-03, FS-18-04, FS-18-06, FS-18-07, FS-18-08, FS-18-09, FS-18-10, FS-18-11, FS-18-12, FS-19-04, FS-19-05, FS-19-08.

**Screens (93):** S-SHELL-05, S-SHELL-06, S-SHELL-07, S-SHELL-08, S-SHELL-09, S-SHELL-10, S-SHELL-11, S-SHELL-12, S-SHELL-13, S-CAP-01, S-CAP-02, S-CAP-03, S-CAP-04, S-CAP-05, S-REC-01, S-REC-02, S-REC-03, S-SET-01, S-SET-01a, S-SET-02, S-SET-02a, S-SET-02b, S-SET-02c, S-SET-02d, S-SET-03, S-PIPE-01, S-PIPE-02, S-PIPE-03, S-PIPE-04, S-PIPE-05, S-PIPE-06, S-UPL-01, S-UPL-02, S-UPL-03, S-UPL-04, S-DEST-01, S-DEST-02, S-DEST-03, S-DEST-04, S-DEST-05, S-DEST-06, S-DEST-07, S-CU-01, S-CU-01a, S-HIST-01, S-HIST-02, S-TOOL-01, S-TOOL-02, S-TOOL-03, S-TOOL-04, S-TOOL-05, S-TOOL-06, S-TOOL-07, S-TOOL-08, S-TOOL-09, S-TOOL-10, S-TOOL-11, S-TOOL-12, S-TOOL-13, S-TOOL-13a, S-TOOL-14, S-TOOL-15, S-TOOL-16, S-TOOL-17, S-TOOL-18, S-TOOL-19, S-TOOL-20, S-TOOL-21, S-TOOL-22, S-TOOL-23, S-TOOL-24, S-TOOL-25, S-TOOL-26, S-TOOL-27, S-TOOL-28, S-COM-01, S-COM-02, S-COM-03, S-COM-04, S-COM-05, S-COM-06, S-COM-07, S-COM-07a, S-COM-08, S-COM-09, S-COM-10, S-NEW-01, S-NEW-02, S-NEW-03, S-NEW-04, S-NEW-06, S-NEW-09, S-NEW-10.

## 7. Layout and visual

- Of 143 Electron screen states only 4 match the Rust screen in both themes (`cargo xtask parity`, 2026-12-14 09:56, from v4/05 §3; not re-run now).
- The Rust `visual-*` sections hold baselines for macOS only; the Windows and Linux columns of the report are empty (the old report's last missing case, §5).
- 12 visual rows are red (visual-capture 1, visual-editor 8, visual-shell 3; §2); the `s-cap-01` baseline has been open since v4/05.
- The old report asks for three suites that do not exist yet in either app: `visual-states`, `layout-language`, `layout-min-size` (§5).

## 8. Not checked, and how to check

| Item | Why | Command |
|---|---|---|
| That the "DONE" rows pass today | No build (892 MiB free), so nothing was re-run | `cargo xtask e2e` on a display wide enough for the windows (1,300 px or more) |
| That each pair checks the same thing | The matching is by title and ids | open the Rust test named in the New column |
| The 63 placeholder-only files | Nothing to compare | port with `cargo xtask trace --card <id>` |
| Windows and Linux | Not built here | CI runners |
| Red rows: product or test? | Not investigated | `cargo xtask e2e --suite app-lifecycle` (and the other four suites) |
