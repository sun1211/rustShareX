# ShareX Desktop E2E Test Report (Rust)

Folder: `apps/desktop/tests/e2e/`. Ported from `$TS` `apps/desktop/e2e/E2E-REPORT.md` (pin `6f1119d1`).

### What these tests are

- **E2E** tests start the real built desktop app (`sharex-desktop` built with `--features e2e`), drive it through the
  control channel (`docs/control-protocol.md`) and check the system: files on disk, requests received, engine state.
- **Visual** tests also compare screenshots with baselines in `apps/desktop/tests/e2e/visual/<os>/`.
- **Expectation** is what the test checks at the end; the agent writes it when porting.

### How they run

| Command | What it does |
|---|---|
| `cargo xtask e2e` | Builds the e2e app, then runs every suite file, one at a time |
| `cargo xtask e2e --suite <name>` | One suite file (`capture-kinds` or `capture_kinds`) |
| `cargo xtask e2e --visual` | Only the `visual_*` suites |
| `cargo xtask e2e --update-baselines` | Rewrites visual baselines (owner review required) |

`cargo xtask e2e` fills the OS columns and "Last run" of every suite it ran and writes `target/e2e/results.json`.
A row whose test is not in the report yet is added. Rows of a file nobody has ported say **not ported**. Shared helpers
live in `crates/e2e-client` (one module per `$TS` support file).

### Summary

- **Files:** 182, one section each (`## <name>`). Cards and files: App. D §7 of `docs/plan/completion/PLAN.md`.
- **Test cases in `$TS`:** 1,019 `test(`/`it(` calls (1,199 entries with the `.each` rows expanded).
- **Ported:** see the sections below; a file that has real rows is ported. A row whose expectation starts with
  "Ignored:" has **no Rust test yet**: it is listed with its reason and says "not run" until the missing fake or
  window exists, and then the case is ported and the row fills at the first run.
- **Placeholders removed (Stage A, `docs/plan/v3/06`):** 316 `#[ignore]` + `panic!("not ported yet…")` tests (311
  functions and the `parent_sweep!` macro of `settings_task_sweep`, which made 5) were deleted. A placeholder is not a
  test, and `cargo xtask trace` now gives no coverage to any `#[ignore]`d test, so the E2E coverage numbers count only
  tests that run. Their rows stay in this report. Eight `#[ignore]`d tests remain: four real cases that need a display
  or an OS permission (`capture_kinds`, `capture_overlay`, `editor_start_and_dialogs` ×2) and four empty-body
  placeholders (`cov_d_image_effects`, `editor_tool_matrix`, `image_viewer_cases`, `pin_to_screen_cases`).
- **Known failures (macOS, 2026-12-05, full run of 122 suites):** 549 results, 533 passed, 8 failed, 8 ignored. The 8
  failures are all in `visual_editor`: five tests that cover `s-ed-01` to `s-ed-08`, plus `s-fx-01`, `s-pin-01` and
  `s-view-01`. They are NOT VERIFIED: only one display was online (1080×1920 portrait) and the 1200 pt editor window
  is wider than it. The five editor tests fail with "wrong data size, expected 2763216 got 2764800", which is the
  display. The other three differ from their baselines (`s-fx-01` 19.26 %, `s-pin-01` 53.96 %, `s-view-01` 100 %); the
  cause is not confirmed, and `s-fx-01` now starts with an empty preset list, so its baseline may need a look. To
  verify, connect a display at least 1200 px wide, keep the screen unlocked, and run
  `caffeinate -d cargo xtask e2e --suite visual_editor --suite visual_capture --suite capture_overlay`. The 100 failures
  of the 2026-12-04 baseline run were fixed in Stage A4 except these 8 (92 fixed, 0 new); causes and fixes are in
  `docs/plan/v3/06-parity-map-and-next-steps.md`, "Stage A4 result".
- **Bug found in step B4 (macOS, 2026-12-03), fixed in Stage A4 (2026-12-05):** a toast opened while the main window is
  hidden to the tray ended the app (eframe 0.37 cannot create a window while the root window is invisible; egui
  panicked at `context.rs:4714`). The fix is in `crates/shell/src/lib.rs`: the toast windows are created once, parked
  invisible, and only shown or hidden later. The test `a toast raised while the main window is hidden to the tray
  shows and the app keeps running` (`shell-main-window`) now passes; `shell_main_window` is 11/11 in the 2026-12-05
  run. The first-close hint had worked around the bug by hiding the window only after the hint's own window exists.
- **Fixed in step B4 after review:** the `OpenScreenshotsFolder` job had no handler (the tray left click and the hotkey did
  nothing) and the history windows did not publish their root ids `s-hist-01` and `s-hist-02`. `w3-mac-jobs` now has 66
  tests (one more than before: `open screenshots folder` moved from the not-ported table to a real test).
- **Step B5 (history windows, macOS, 2026-12-03):** `history_window` 9, `history_actions` 27, `history_image` 10, `history_append` 3 and
  `history_windows` 4 tests run and pass, alone and in the shared run. Not ported, with the reason: dragging a row or tile
  (no drag-out API in `crates/platform`), the `History.json` and `History.xml` migration cases (legacy import, not a
  screen behaviour), the window title and size and the window-size half of "remember" (the shell's windows publish no
  size), decoded thumbnail pixels (a tile shows a picture frame until the image library lands) and the history-neighbour
  paging of the viewer (the viewer opens the file's folder pictures). Bugs found and fixed in the app: the history
  windows had no list, grid, preview or heading nodes to drive; a failed import reported success after the list
  refreshed; Browse never answered; remember-search switched off kept the stored text; the search suggestions did not
  reopen when the rows arrived after typing; a select inside a dialog ignored its pick after the dialog was closed and
  opened again (egui layer order; the image history header position could not be changed twice); a reopened window kept
  its scroll position; the toolbar and tiles did not publish `selected`; History.db was not covered for `-sandbox`
  (the old test looked in the wrong folder and could not fail). `shell-main-window` reads 10 of 11 in some runs and 8 or 9 of 11
  in others, with the same code (`closing hides to the tray the first time` and `the context menu of an image file`
  fail in the shared run and pass alone; the toast bug fails in every run); the cause is not known and the history
  code is not used by those tests.
- **Flaky and set-up notes:** `resize_image_keep_ratio…` (`cov_e_editor_panels`) fails in some full-suite runs on both
  the clean checkout and this branch and passes alone; a long `cargo xtask ci` run also made 7 window-focus tests fail
  once (`cov_e_navigation` ×4, `image_viewer_cases`, `settings_task_sweep`, `tools_image_batch_windows`), and all passed
  when their suites were re-run alone. Since Stage A4 (2026-12-05):
  - Run E2E under `caffeinate -d` with the screen unlocked. A sleeping or locked screen breaks every real-window test (the
    28 failures of the settings sweeps and the 100 %-diff screenshots of the 2026-12-04 run were the lock screen), and a
    person using the Mac during a run makes the focus and pointer tests fail.
  - The runner now builds the fake FFmpeg (`target/fake-ffmpeg`) itself before the suites that use it, and runs only
    `[[test]]` targets (it used to run 2 helper files as suites). `cargo xtask fixtures build-fake-ffmpeg` is no longer
    a manual step for the `recording_*` suites.
  - `image_viewer_cases` still waits a fixed 1.5 s for the OS to give the window focus
    (`apps/desktop/tests/e2e/image_viewer_cases.rs`). It needs a bring-to-front control command; `$TS` uses
    `page.bringToFront()`.
  - The note in the B5 bullet above, that `shell-main-window` and `uploads` fail in the shared run, did not reproduce
    after the control bridge fix (it waits for a stable pass before it answers): `shell_main_window` 11/11 and `uploads`
    8/8 after `task_toast_actions` and `history_actions`.
- **Weak tests to review:** a weak `$TS` test is ported strong (assert what its name says) and noted here.
  - Some names say more than the body checks, e.g. "Cancel ends the upload" never presses Cancel, and "repeat time" /
    "info text" are not asserted.
  - The time-zone test in `pipeline-capture-flags` does not check the local-clock case its title names.
  - Some names such as "Exit", "clamps" and "names" overstate what is asserted.
- **Platform checks:** `w3-mac-*` files are `#[cfg(target_os = "macos")]` in Rust; Windows and Linux equivalents are
  written from the flow docs when the behaviour differs.

### Test cases

## app-lifecycle  (Rust: apps/desktop/tests/e2e/app_lifecycle.rs · card R5-16 · $TS: apps/desktop/e2e/app-lifecycle.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| sandbox creates no files and nothing is written to the settings folder | FS-01-02 F-APP-07 | -sandbox creates no files: nothing is written to the settings folder | pass | not run | not run | 2026-12-04 |
| multi starts an independent instance next to a running one | F-APP-02 | -multi starts an independent instance next to a running one | pass | not run | not run | 2026-12-04 |
| a second launch forwards to the first instance and exits with zero | F-APP-02 | Rust-only: a second launch of a single-instance app forwards its arguments and exits with 0 | pass | not run | not run | 2026-12-04 |
| default personal path cfg policy portable file and portable pick the folder in that order of precedence | F-APP-05 | Ignored: PersonalPath.cfg, the PersonalPath policy and the Portable file are not read yet (config.rs) | not run | not run | not run | |
| silent starts hidden with tray and hotkeys a second launch forwards and quits | FS-01-04 F-APP-02 F-APP-04 F-APP-10 | Ignored: needs the tray and window state fakes, the default hotkeys (B-18) and the region overlay | not run | not run | not run | |
| arguments that arrive while the first instance is still starting run once it is ready exactly once | FS-01-04 F-APP-03 | Ignored: needs the region overlay and the job arguments of a forwarded launch | not run | not run | not run | |
| silent with the tray icon off still shows the main window | FS-01-06 F-APP-11 | Ignored: needs the showTray setting and the window state fake | not run | not run | not run | |
| exit saves the settings synchronously even though the async save has not run yet | FS-01-07 F-APP-15 | Ignored: needs the settings service wired into the app (B-18) | not run | not run | not run | |
| the end of the os session runs the close sequence | FS-01-08 F-APP-18 | Ignored: needs the session-end fake (platform.fake.*) and the settings service | not run | not run | not run | |
| restart now relaunches with silent and leaves the running app | FS-01-09 F-APP-19 | Restart now relaunches with -silent and leaves the running app | pass | not run | not run | 2026-12-04 |
| the app leaves by itself once the queue of the file given on the command line is idle | F-APP-17 FS-07-04 | Ignored: needs -AutoClose and the task queue wired into the app | not run | not run | not run | |
| disable upload disable update check and disable logging policies | FS-01-03 F-APP-08 F-SET-09 | Ignored: needs the policy source (SHAREX_E2E_POLICIES) and the settings screens | not run | not run | not run | |
| the log goes to logs sharex log yyyy mm txt one file per month | F-APP-21 | Ignored: covered by the log_file suite for the file name; the month rollover needs the clock fake | not run | not run | not run | |

## app-windows  (Rust: apps/desktop/tests/e2e/app_windows.rs · card R5-16 · $TS: apps/desktop/e2e/app-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| about opens from the navigation with the versions and links | S-SHELL-06 S-SHELL-07 S-SHELL-05 | About opens from the navigation with the versions and links | pass | not run | not run | 2026-12-04 |
| debug show debug log opens the log a secret written to the log is redacted | S-SHELL-06 S-SHELL-07 S-SHELL-05 | Ignored: needs a control hook that writes a line to the app log (`app.log.write`): B-19 follow-up | not run | not run | not run | |
| f app 09 fs 01 11 the start screen opens while showstartscreen is on get started closes it for good | F-APP-09 FS-01-11 | the start screen opens while ShowStartScreen is on; Get started closes it for good | pass | not run | not run | 2026-12-04 |

## auto-capture-timing  (Rust: apps/desktop/tests/e2e/auto_capture_timing.rs · card R8-10 · $TS: apps/desktop/e2e/auto-capture-timing.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## capture-effect-presets  (Rust: apps/desktop/tests/e2e/capture_effect_presets.rs · card R5-18 · $TS: apps/desktop/e2e/capture-effect-presets.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## capture-flags  (Rust: apps/desktop/tests/e2e/capture_flags.rs · card R5-18 · $TS: apps/desktop/e2e/capture-flags.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## capture-kinds  (Rust: apps/desktop/tests/e2e/capture_kinds.rs · card R5-18 · $TS: apps/desktop/e2e/capture-kinds.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a fullscreen capture saves the exact pixels of the fixture and adds a task | F-CAP-01 FS-05-01 | `capture.fullscreen` via control with the one-display fixture: one PNG in Screenshots with the fixture's exact pixels and the file named in the state (task) | pass | not run | not run | 2026-12-04 |
| a monitor capture and a second fullscreen each save a file | F-CAP-02 FS-05-02 | `capture.monitor` index 0 then `capture.fullscreen`: two distinct files | pass | not run | not run | 2026-12-04 |
| a real fullscreen capture saves a file or reports the missing permission | F-CAP-01 FS-05-01 | Real macOS capture, no fake: a file is saved (Screen Recording granted) or the permission toast shows. Ignored by default: `cargo test -p sharex-desktop --features e2e --test capture_kinds -- --ignored --nocapture`. Run here: GRANTED, a JPG was saved | not run | not run | not run | 2026-11-27 |
| the tray capture menu lists the monitors and has every capture row | F-CAP-03 FS-05-04 | `tray.menu` has `1. 320x200`, Window submenu, PrintScreen, Region and Last region rows (windows are the real desktop's) | pass | not run | not run | 2026-12-04 |

## capture-overlay  (Rust: apps/desktop/tests/e2e/capture_overlay.rs · card R5-18 · $TS: apps/desktop/e2e/capture-overlay.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a quick drag saves exactly the dragged rectangle | | | pass | not run | not run | 2026-12-04 |
| an annotation drawn in the overlay is flattened into the saved file | | | pass | not run | not run | 2026-12-04 |
| the overlay appears within 150 ms of the request | | | pass | not run | not run | 2026-12-04 |
| a double click inside the selection confirms it | | | pass | not run | not run | 2026-12-04 |
| a right click with nothing selected cancels | | | pass | not run | not run | 2026-12-04 |
| a right press while creating cancels only the creation | | | pass | not run | not run | 2026-12-04 |
| a tiny drag on a window captures the window | | | pass | not run | not run | 2026-12-04 |
| active monitor mode shows one overlay | | | not run | not run | not run | |
| adjust mode moves the selection and enter saves it | | | pass | not run | not run | 2026-12-04 |
| arrow keys warp the cursor | | | pass | not run | not run | 2026-12-04 |
| ctrl moves the selection while it is created | | | pass | not run | not run | 2026-12-04 |
| delete and escape clear then cancel | | | pass | not run | not run | 2026-12-04 |
| dragging a resize node changes the size | | | pass | not run | not run | 2026-12-04 |
| keys in the first 500 ms are ignored | | | pass | not run | not run | 2026-12-04 |
| last region repeats the last rectangle | | | pass | not run | not run | 2026-12-04 |
| last region without a memory opens the overlay | | | pass | not run | not run | 2026-12-04 |
| shift makes the selection square | | | pass | not run | not run | 2026-12-04 |
| space captures the whole virtual screen | | | pass | not run | not run | 2026-12-04 |
| tab selects the region tool and ctrl h toggles the toolbar | | | pass | not run | not run | 2026-12-04 |
| the crosshair draws lines through the pointer | | | pass | not run | not run | 2026-12-04 |
| the dim strength darkens the frame | | | pass | not run | not run | 2026-12-04 |
| the info text expands a custom format | | | pass | not run | not run | 2026-12-04 |
| the magnifier can be switched off | | | pass | not run | not run | 2026-12-04 |
| the middle button swaps the tool type | | | pass | not run | not run | 2026-12-04 |
| the selection label shows the size | | | pass | not run | not run | 2026-12-04 |
| the smallest window wins and a click captures it | | | pass | not run | not run | 2026-12-04 |
| the wheel changes the magnifier pixel count | | | pass | not run | not run | 2026-12-04 |
| tilde captures the display under the pointer | | | pass | not run | not run | 2026-12-04 |
| with control detection off only the window is found | | | pass | not run | not run | 2026-12-04 |
| with window detection off nothing is highlighted | | | pass | not run | not run | 2026-12-04 |
| x1 saves the whole virtual screen | | | pass | not run | not run | 2026-12-04 |
| x2 saves the clicked display | | | pass | not run | not run | 2026-12-04 |

## capture-scrolling  (Rust: apps/desktop/tests/e2e/capture_scrolling.rs · card R8-10 · $TS: apps/desktop/e2e/capture-scrolling.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## capture-warmup  (Rust: apps/desktop/tests/e2e/capture_warmup.rs · card R5-18 · $TS: apps/desktop/e2e/capture-warmup.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## capture-windows  (Rust: apps/desktop/tests/e2e/capture_windows.rs · card R5-18 · $TS: apps/desktop/e2e/capture-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## checklist-page  (Rust: apps/desktop/tests/e2e/checklist_page.rs · card R5-16 · $TS: apps/desktop/e2e/checklist-page.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the refresh button in the card heading reads the permissions again and spins while it does | S-NEW-02 S-SET-01 F-NEW-02 | Ignored: needs a permission fake that changes while the app runs (`platform.fake.permissions.set`): B-19 follow-up | not run | not run | not run | |
| clicking the microphone or camera row which have no button opens its system settings pane | S-NEW-02 S-SET-01 F-NEW-02 | Ignored: needs the Microphone and Camera rows reached by id on the Checklist page: B-19 follow-up | not run | not run | not run | |

## common-dialogs  (Rust: apps/desktop/tests/e2e/common_dialogs.rs · card R5-16 · $TS: apps/desktop/e2e/common-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| shows the message and details with open log file continue and quit continue and open log file keep the app | F-UI-20 | Ignored: needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up | not run | not run | not run | |
| quit closes sharex | F-UI-20 | Ignored: needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up | not run | not run | not run | |

## common-windows  (Rust: apps/desktop/tests/e2e/common_windows.rs · card R5-16 · $TS: apps/desktop/e2e/common-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| o1 c01 opens with every option allow enlarge and center depend on auto scale | S-COM-07 F-UI-13 F-UI-20 | Ignored: needs the print options window (S-COM-07): B-48 | not run | not run | not run | |
| c02 the margin takes a number and the checkboxes keep their state | S-COM-07 F-UI-13 F-UI-20 | Ignored: needs the print options window (S-COM-07): B-48 | not run | not run | not run | |
| c03 preview opens the preview window with the page canvas and close closes it | S-COM-07 F-UI-13 F-UI-20 | Ignored: needs the print preview window (S-COM-07a): B-48 | not run | not run | not run | |
| c04 cancel closes the options window | S-COM-07 F-UI-13 F-UI-20 | Ignored: needs the print options window (S-COM-07): B-48 | not run | not run | not run | |
| o1 c01 has the four tabs each opens its own panel | S-REC-03 F-REC-03 | Ignored: needs the screen recording options window (S-REC-03): B-36 | not run | not run | not run | |
| c02 a custom ffmpeg path is only editable when its checkbox is on | S-REC-03 F-REC-03 | Ignored: needs the screen recording options window (S-REC-03): B-36 | not run | not run | not run | |
| c03 the encoder choice shows its settings and a slow x264 preset warns | S-REC-03 F-REC-03 | Ignored: needs the screen recording options window (S-REC-03): B-36 | not run | not run | not run | |
| c04 the advanced tab previews the generated command and custom commands make it editable | S-REC-03 F-REC-03 | Ignored: needs the screen recording options window (S-REC-03): B-36 | not run | not run | not run | |
| c05 reset options asks first cancel keeps the choice and reset restores the encoding defaults but keeps the ffmpeg path | S-REC-03 F-REC-03 | Ignored: needs the screen recording options window (S-REC-03): B-36 | not run | not run | not run | |
| stop keeps the recorded file and closes the bar (`recording_bar`, fake FFmpeg) | S-REC-01 | A custom-region recording starts, the bar shows Recording, Stop keeps the file under `<Documents>/ShareX/Screenshots` and the bar closes | pass | not run | not run | 2026-11-29 |
| abort removes the recording and closes the bar (`recording_bar`, fake FFmpeg) | S-REC-01 | Abort leaves no file and the bar closes | pass | not run | not run | 2026-11-29 |
| s com 02 o1 c01 c02 asks with the default value selected ok sends the typed value cancel ends the upload | S-COM-02 S-COM-03 F-CU-06 F-UI-20 | Ignored: needs the custom uploader running against the mock host with the input box: B-29 | not run | not run | not run | |
| s com 03 c01 c02 shows the text read only copy all puts it on the clipboard | S-COM-02 S-COM-03 F-CU-06 F-UI-20 | Ignored: needs the custom uploader running against the mock host with the output box: B-29 | not run | not run | not run | |

## cov-a-analyze  (Rust: apps/desktop/tests/e2e/cov_a_analyze.rs · card R9-13 · $TS: apps/desktop/e2e/cov-a-analyze.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-a-color-picker  (Rust: apps/desktop/tests/e2e/cov_a_color_picker.rs · card R9-13 · $TS: apps/desktop/e2e/cov-a-color-picker.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-a-data-tools  (Rust: apps/desktop/tests/e2e/cov_a_data_tools.rs · card R9-13 · $TS: apps/desktop/e2e/cov-a-data-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-a-image-tools  (Rust: apps/desktop/tests/e2e/cov_a_image_tools.rs · card R9-13 · $TS: apps/desktop/e2e/cov-a-image-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-a-system-tools  (Rust: apps/desktop/tests/e2e/cov_a_system_tools.rs · card R9-13 · $TS: apps/desktop/e2e/cov-a-system-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-b-auto-capture  (Rust: apps/desktop/tests/e2e/cov_b_auto_capture.rs · card R8-10 · $TS: apps/desktop/e2e/cov-b-auto-capture.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-b-gif-maker  (Rust: apps/desktop/tests/e2e/cov_b_gif_maker.rs · card R8-10 · $TS: apps/desktop/e2e/cov-b-gif-maker.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-b-gif-trimmer  (Rust: apps/desktop/tests/e2e/cov_b_gif_trimmer.rs · card R8-10 · $TS: apps/desktop/e2e/cov-b-gif-trimmer.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-b-recorder  (Rust: apps/desktop/tests/e2e/cov_b_recorder.rs · card R8-09 · $TS: apps/desktop/e2e/cov-b-recorder.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-b-remote-storage  (Rust: apps/desktop/tests/e2e/cov_b_remote_storage.rs · card R7-17 · $TS: apps/desktop/e2e/cov-b-remote-storage.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-b-scrolling  (Rust: apps/desktop/tests/e2e/cov_b_scrolling.rs · card R8-10 · $TS: apps/desktop/e2e/cov-b-scrolling.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-b-video-converter  (Rust: apps/desktop/tests/e2e/cov_b_video_converter.rs · card R8-10 · $TS: apps/desktop/e2e/cov-b-video-converter.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-b-video-player  (Rust: apps/desktop/tests/e2e/cov_b_video_player.rs · card R8-10 · $TS: apps/desktop/e2e/cov-b-video-player.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-b-video-thumbnailer  (Rust: apps/desktop/tests/e2e/cov_b_video_thumbnailer.rs · card R8-10 · $TS: apps/desktop/e2e/cov-b-video-thumbnailer.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-b-video-trimmer  (Rust: apps/desktop/tests/e2e/cov_b_video_trimmer.rs · card R8-10 · $TS: apps/desktop/e2e/cov-b-video-trimmer.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-application-settings  (Rust: apps/desktop/tests/e2e/cov_c_application_settings.rs · card R5-21 · $TS: apps/desktop/e2e/cov-c-application-settings.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a search without a match shows the empty message and clearing it brings the page back | S-SET-01 F-UI-18 | Ignored: the navigation search filters page titles only and has no empty message: B-16 follow-up (R5-13 application settings window) | not run | not run | not run | |
| rows select edit and the close button of the overlay the variable list and remove work | S-SET-01a F-SET-14 | rows select, Edit… and Cancel of the overlay, the variable buttons and Remove work | pass | not run | not run | 2026-12-04 |

## cov-c-backup  (Rust: apps/desktop/tests/e2e/cov_c_backup.rs · card R5-16 · $TS: apps/desktop/e2e/cov-c-backup.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an encrypted export with history imports back the form asks for the password offers the history and then asks for a restart | S-SET-01 F-SET-14 F-SET-15 | Ignored: needs a native file dialog answer hook and a password-encrypted export (R5-13 gap): B-19 follow-up | not run | not run | not run | |
| restart now relaunches the app and quits it | S-SET-01 F-SET-14 F-SET-15 | Ignored: needs a native file dialog answer hook and a relaunch recorder (R5-13 gap): B-19 follow-up | not run | not run | not run | |
| choosing a folder says to restart choosing the same folder again says it could not be saved | S-SET-01 F-APP-06 | Ignored: needs a native folder dialog answer hook (R5-13 gap): B-19 follow-up | not run | not run | not run | |

## cov-c-custom-uploader  (Rust: apps/desktop/tests/e2e/cov_c_custom_uploader.rs · card R7-16 · $TS: apps/desktop/e2e/cov-c-custom-uploader.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-destination-editors  (Rust: apps/desktop/tests/e2e/cov_c_destination_editors.rs · card R7-16 · $TS: apps/desktop/e2e/cov-c-destination-editors.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-ffmpeg-options  (Rust: apps/desktop/tests/e2e/cov_c_ffmpeg_options.rs · card R8-09 · $TS: apps/desktop/e2e/cov-c-ffmpeg-options.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-hotkeys  (Rust: apps/desktop/tests/e2e/cov_c_hotkeys.rs · card R5-17 · $TS: apps/desktop/e2e/cov-c-hotkeys.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| reset asks first and an empty list shows its message | | | pass | not run | not run | 2026-12-04 |
| the job menu opens from a row and an edited workflow has the marker | | | pass | not run | not run | 2026-12-04 |

## cov-c-import-integrations  (Rust: apps/desktop/tests/e2e/cov_c_import_integrations.rs · card R9-14 · $TS: apps/desktop/e2e/cov-c-import-integrations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-onboarding  (Rust: apps/desktop/tests/e2e/cov_c_onboarding.rs · card R5-16 · $TS: apps/desktop/e2e/cov-c-onboarding.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| skip closes the window and writes the marker like continue | S-NEW-01 F-UI-18 | Ignored: needs the onboarding opened at start-up while a permission is missing (R5-15 gap): B-19 follow-up | not run | not run | not run | |
| granting screen recording while it is open offers a restart restart relaunches and quits the app | S-NEW-01 F-UI-18 | Ignored: needs a permission fake that changes while the app runs and the start-up onboarding: B-19 follow-up | not run | not run | not run | |
| opening the running app again dock icon brings the onboarding back while screen recording is denied and not once it is granted | S-NEW-01 F-UI-18 | Ignored: needs the reopen event of the Dock icon and the start-up onboarding: B-19 follow-up | not run | not run | not run | |
| a second launch without arguments opens the onboarding again while a permission is missing one that runs a job does not | S-NEW-01 F-UI-18 | Ignored: needs the second-launch path to open the onboarding: B-19 follow-up | not run | not run | not run | |
| the ffmpeg row names the program that was found | S-NEW-02 F-UI-18 | Ignored: needs an FFmpeg fixture the Checklist page can find (`SHAREX_E2E_FFMPEG`): B-36 | not run | not run | not run | |

## cov-c-pipeline  (Rust: apps/desktop/tests/e2e/cov_c_pipeline.rs · card R5-19 · $TS: apps/desktop/e2e/cov-c-pipeline.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a picture capture shows the image preview surface with its size badge | S-PIPE-02, F-PIPE-23 | Ignored: the pipeline does not ask the before-upload question yet and needs uploads: B-14 follow-up, B-33 | not run | not run | not run | |
| lists the presets and cancel answers the window and the task ends | S-PIPE-01, FS-14-04 | Ignored: the image effects choice window is not asked by the pipeline yet: B-14 follow-up (effects: B-24) | not run | not run | not run | |
| the capture tab lists the capture flags and the upload tab lists the upload flags | S-PIPE-01, F-PIPE-02 | The capture tab lists the capture flags (not the upload ones), the upload tab swaps to the upload flags (not the capture ones), each with its own list | pass | not run | not run | 2026-12-04 |
| without presets the window says so | S-PIPE-01, FS-14-04 | Ignored: the image effects choice window is not asked by the pipeline yet: B-14 follow-up (effects: B-24) | not run | not run | not run | |

## cov-c-service-cards  (Rust: apps/desktop/tests/e2e/cov_c_service_cards.rs · card R5-21 · $TS: apps/desktop/e2e/cov-c-service-cards.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a refused login shows mega s message under the card | S-DEST-01 F-DST-027 | Ignored: the destination settings window with its service cards is not built: B-29 (destination settings) | not run | not run | not run | |
| a successful login stores the key reports it and clears the password field | S-DEST-01 F-DST-009 | Ignored: the destination settings window with its service cards is not built: B-29 (destination settings) | not run | not run | not run | |
| email and password fields enable log in a login without a key shows the failure text | S-DEST-01 F-DST-009 | Ignored: the destination settings window with its service cards is not built: B-29 (destination settings) | not run | not run | not run | |
| image shack log in needs both credentials a refused login shows the message the profile link opens | S-DEST-01 F-DST-009 F-DST-002 | Ignored: the destination settings window with its service cards is not built: B-29 (destination settings) | not run | not run | not run | |
| imgur without a connected account refresh albums is disabled and the picker is empty | S-DEST-01 F-DST-028 | Ignored: the destination settings window with its service cards is not built: B-29 (destination settings) | not run | not run | not run | |
| log in is disabled without credentials disconnect clears a saved session | S-DEST-01 F-DST-027 | Ignored: the destination settings window with its service cards is not built: B-29 (destination settings) | not run | not run | not run | |
| pastebin card is the page card and paste ee shows get user key that opens the authorization page | S-DEST-01 F-DST-009 F-DST-002 | Ignored: the destination settings window with its service cards is not built: B-29 (destination settings) | not run | not run | not run | |
| pushbullet the device picker lists the saved devices picking saves the position refresh loads the list | S-DEST-01 F-DST-028 | Ignored: the destination settings window with its service cards is not built: B-29 (destination settings) | not run | not run | not run | |
| shows the endpoint presets the console links and the preview a preset fills the endpoint | S-DEST-01 F-DST-002 | Ignored: the destination settings window with its service cards is not built: B-29 (destination settings) | not run | not run | not run | |

## cov-c-task-editors  (Rust: apps/desktop/tests/e2e/cov_c_task_editors.rs · card R5-21 · $TS: apps/desktop/e2e/cov-c-task-editors.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a workflow s task page lists every after upload flag the override switch enables them and a flag is stored | S-SET-02 F-UI-19 | Ignored: the workflow Task page opens from a hotkey row's Edit task, which needs the workflow editing flow: B-15 (pipeline and tasks E2E) | not run | not run | not run | |
| add select update and remove rows with the uploader and extension boxes | S-SET-02 F-UI-19 | Add, select, Update and Remove rows with the uploader and extension boxes | pass | not run | not run | 2026-12-04 |
| shows the summary the overlay lists the buttons adds from the menu moves up and down and shows the empty note | S-SET-02c F-UI-19 | the overlay lists the buttons, moves them up and down and removes them again | pass | not run | not run | 2026-12-04 |
| the editor validates name and path saves a program toggles it duplicates edits and removes it | S-SET-02a F-UI-19 | Ignored: the Rust editor saves through the approval overlay and has no per-row Active box, error labels or Duplicate round trip port yet: B-17 follow-up (R5-14 task settings action editor) | not run | not run | not run | |
| the page shows the editor with its list and toolbar | S-SET-02b F-UI-19 | the page shows the editor with its list and toolbar | pass | not run | not run | 2026-12-04 |
| the preview follows the pattern and the right click menu appends a variable | S-SET-02 F-UI-19 | Ignored: the name pattern editor (preview and variable menu) is still the 'not available yet' placeholder: B-17 follow-up (R5-14 task settings custom editors) | not run | not run | not run | |

## cov-c-toolbar  (Rust: apps/desktop/tests/e2e/cov_c_toolbar.rs · card R5-20 · $TS: apps/desktop/e2e/cov-c-toolbar.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| lists one row per job of the toolbar in a list | S-SHELL-10, F-UI-15 | The toolbar editor lists one row per job. Ignored: editor not built (R9-07) | not run | not run | not run | |
| shows drop to upload while something is dragged over the strip and hides it when the drag leaves | S-SHELL-09, F-UI-15 | "Drop to upload" shows during a drag and hides on leave. Ignored: toolbar not built (R9-07), no OS drag from the channel | not run | not run | not run | |
| the list shows the quick tasks the dialog offers the upload tasks and close closes the window | S-SHELL-13, F-PIPE-01 | The quick task list, the add dialog and Close. Ignored: editor not built (R9-07) | not run | not run | not run | |

## cov-d-dialogs  (Rust: apps/desktop/tests/e2e/cov_d_dialogs.rs · card R5-16 · $TS: apps/desktop/e2e/cov-d-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| shows the tile of the requested icon kind and none for a plain message | S-COM-01 F-COM-01 | Ignored: needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up | not run | not run | not run | |
| shows the message above the field cancel answers nothing and closes the dialog | S-COM-02 F-COM-02 | Ignored: needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up | not run | not run | not run | |
| without a message no message line is rendered | S-COM-02 F-COM-02 | Ignored: needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up | not run | not run | not run | |
| lists one button per option selectbox id and an option answers and closes | S-COM-05 F-COM-05 | Ignored: needs a control hook that opens a prompt with a payload (`ui.askPrompt`): B-19 follow-up | not run | not run | not run | |
| a first connection asks to compare the fingerprint a changed identity warns about interception | S-NEW-10 F-DST-022 | Ignored: needs the server trust window (S-NEW-10): B-30 | not run | not run | not run | |
| the email message field starts with the default body is editable and send needs a recipient | S-DEST-03 S-DEST-04 F-DST-020 | Ignored: needs the email upload window (S-DEST-03): B-30 | not run | not run | not run | |
| the youtube description field starts with the default text and keeps what is typed | S-DEST-03 S-DEST-04 F-DST-020 | Ignored: needs the YouTube upload window (S-DEST-04): B-30 | not run | not run | not run | |
| a file list shows every path in the files preview | S-UPL-01 F-UP-07 | Ignored: needs the clipboard upload window (S-UPL-01): B-30 | not run | not run | not run | |
| a clipboard picture is previewed in the image surface | S-UPL-01 F-UP-07 | Ignored: needs the clipboard upload window (S-UPL-01): B-30 | not run | not run | not run | |
| shows the uploaded picture in the preview pane | S-PIPE-03 F-UP-31 | Ignored: needs the after-upload window (S-PIPE-03): B-30 | not run | not run | not run | |

## cov-d-empty-states  (Rust: apps/desktop/tests/e2e/cov_d_empty_states.rs · card R5-20 · $TS: apps/desktop/e2e/cov-d-empty-states.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a dialog window without a request is an empty placeholder | F-SHELL-01, S-NEW-06 | Empty placeholder. Ignored: dialog window not built (R5-12) | not run | not run | not run | |
| a known kind without a registered screen renders the window missing notice carrying the kind | F-SHELL-01, S-NEW-06 | Window-missing notice names the kind. Ignored: no open-window control method (R5-07 follow-up) | not run | not run | not run | |
| a pin window without an image shows the loading frame | F-SHELL-01, S-NEW-06 | Loading frame. Ignored: pin window not built (R5-12) | not run | not run | not run | |
| a response window without a stored response is empty | F-SHELL-01, S-NEW-06 | Empty. Ignored: response window not built (R7-13) | not run | not run | not run | |
| a toast window without a toast is an empty placeholder | F-SHELL-01, S-NEW-06 | Empty placeholder. Ignored: toast window not built (R5-12) | not run | not run | not run | |
| an after upload window without a session is empty | F-SHELL-01, S-NEW-06 | Empty. Ignored: after-upload window not built (R5-12) | not run | not run | not run | |
| an idle region overlay page is the empty placeholder | F-SHELL-01, S-NEW-06 | Empty placeholder. Ignored: region overlay not built (R5-11) | not run | not run | not run | |
| the theme root wraps every window | F-SHELL-01, S-NEW-06 | Theme root around each window. Ignored: no open-window method, one inspectable viewport (R5-07 follow-up) | not run | not run | not run | |
| the toast page hosts the sound player as a silent element there is no sound window any more | F-SHELL-01, S-NEW-06 | Silent sound element on the toast page. Ignored: toast window not built (R5-12) | not run | not run | not run | |

## cov-d-history  (Rust: apps/desktop/tests/e2e/cov_d_history.rs · card R7-17 · $TS: apps/desktop/e2e/cov-d-history.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-d-image-effects  (Rust: apps/desktop/tests/e2e/cov_d_image_effects.rs · card R6-07 · $TS: apps/desktop/e2e/cov-d-image-effects.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an effect without properties says so | | | pass | not run | not run | 2026-12-04 |
| browse fills the assets folder and the package file from the native dialogs | | | pass | not run | not run | 2026-12-04 |
| close closes the window | | | pass | not run | not run | 2026-12-04 |
| load from clipboard takes the picture on the clipboard | | | pass | not run | not run | 2026-12-04 |
| open image replaces the sample with the chosen picture | | | pass | not run | not run | 2026-12-04 |
| save image writes the effected picture where the dialog says | | | pass | not run | not run | 2026-12-04 |
| the gradient editor of draw border edits direction and colour stops | | | pass | not run | not run | 2026-12-04 |
| the page button opens the image effects documentation in the browser | | | pass | not run | not run | 2026-12-04 |
| the presets effects and preview panels are there the preview area is idle once rendered | | | pass | not run | not run | 2026-12-04 |
| upload image sends the effected picture through a normal image task | | | not run | not run | not run | |

## cov-d-main-window  (Rust: apps/desktop/tests/e2e/cov_d_main_window.rs · card R5-20 · $TS: apps/desktop/e2e/cov-d-main-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a running upload s tile has a progress bar that goes away when the task completes | S-SHELL-01, F-UI-01 | Progress bar while uploading, gone on completion. Ignored: needs capture fake (R5-10) and upload (R7-13) | not run | not run | not run | |
| a video file s tile has the play badge and its right click opens the task menu | S-SHELL-01, F-UI-01 | A video file's tile has the play badge (the image tiles do not) and its right click opens the task menu | pass | not run | not run | 2026-12-04 |
| shows the title bar with the app name and with no tasks the configured hotkeys as tips | S-SHELL-01, F-UI-01 | Title "ShareX", empty state with its hint, no grid. The per-hotkey rows are in shell-main-window c13 | pass | not run | not run | 2026-12-04 |

## cov-d-pin-options  (Rust: apps/desktop/tests/e2e/cov_d_pin_options.rs · card R6-07 · $TS: apps/desktop/e2e/cov-d-pin-options.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| shows the defaults saves edited values and loads them again cancel keeps the saved ones | | | pass | not run | not run | 2026-12-04 |

## cov-d-print  (Rust: apps/desktop/tests/e2e/cov_d_print.rs · card R9-13 · $TS: apps/desktop/e2e/cov-d-print.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-d-response  (Rust: apps/desktop/tests/e2e/cov_d_response.rs · card R7-16 · $TS: apps/desktop/e2e/cov-d-response.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-d-start-screen  (Rust: apps/desktop/tests/e2e/cov_d_start_screen.rs · card R5-16 · $TS: apps/desktop/e2e/cov-d-start-screen.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the hero note names the platform | S-SHELL-05 F-APP-09 | the hero note names the platform | pass | not run | not run | 2026-12-04 |
| theme and accent pickers save the choice the follow system switches lock them | S-SHELL-05 F-APP-09 | theme and accent pickers save the choice; the follow-system switches lock them | pass | not run | not run | 2026-12-04 |
| the run at startup switch reads and changes the startup integration | S-SHELL-05 F-APP-09 | Ignored: the switch is disabled: the e2e build does not swap in the fake OS integration (`SHAREX_E2E_FAKE_INTEGRATION` is not consumed): B-51 | not run | not run | not run | |

## cov-d-toast-viewer  (Rust: apps/desktop/tests/e2e/cov_d_toast_viewer.rs · card R5-19 · $TS: apps/desktop/e2e/cov-d-toast-viewer.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| holds the picture the wheel over the stage steps to the next picture of the folder | S-VIEW-01, F-VIEW-01 | Ignored: the image viewer window is not built yet: B-28 | pass | not run | not run | 2026-12-04 |
| the completion toast of an uploaded picture shows the picture as its thumbnail | S-SHELL-08, F-TASK-07 | Ignored: needs an uploaded picture: B-33 (mock host); the toast tree is also not inspectable: B-30 | not run | not run | not run | |

## cov-d-update  (Rust: apps/desktop/tests/e2e/cov_d_update.rs · card R9-14 · $TS: apps/desktop/e2e/cov-d-update.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-e-editor-canvas  (Rust: apps/desktop/tests/e2e/cov_e_editor_canvas.rs · card R6-07 · $TS: apps/desktop/e2e/cov-e-editor-canvas.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a click just below a text being typed starts a third text instead of appending to the open box | | | pass | not run | not run | 2026-12-04 |
| apply crop crops to the region cancel drops it and keeps the picture | | | pass | not run | not run | 2026-12-04 |
| click a type first click b type second ctrl enter two text annotations at the two points | | | pass | not run | not run | 2026-12-04 |
| delete removes the selection delete all clears every annotation both are disabled when they cannot act | | | pass | not run | not run | 2026-12-04 |
| enter adds a line a click outside finishes the text which stays drawn at its place and can be moved and edited | | | pass | not run | not run | 2026-12-04 |
| right click lists every command with its shortcut hint the scrim and a command close it | | | pass | not run | not run | 2026-12-04 |
| right click on image effects lists the favourite effects choosing one applies it | | | pass | not run | not run | 2026-12-04 |
| shows the zoom list and the standalone actions the zoom choice changes the canvas zoom | | | pass | not run | not run | 2026-12-04 |
| speech balloon a drag or a plain click each start a new balloon with its own text | | | pass | not run | not run | 2026-12-04 |
| the file menu lists new open save save as and exit exit closes the editor | | | pass | not run | not run | 2026-12-04 |

## cov-e-editor-panels  (Rust: apps/desktop/tests/e2e/cov_e_editor_panels.rs · card R6-07 · $TS: apps/desktop/e2e/cov-e-editor-panels.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an effect with parameters opens the dialog with its controls over a modal scrim a click on the scrim cancels | | | pass | not run | not run | 2026-12-04 |
| auto crop the tolerance slider is in the dialog apply crops the uniform border | | | pass | not run | not run | 2026-12-04 |
| browse shows the chosen picture s path the colour picker offers pick color from screen | | | not run | not run | not run | |
| lists the groups right click adds removes a favourite and removes a recent entry | | | pass | not run | not run | 2026-12-04 |
| move down puts a tool below its successor the last row s button is disabled | | | pass | not run | not run | 2026-12-04 |
| resize canvas the side fields and the colour grow the canvas | | | pass | not run | not run | 2026-12-04 |
| resize image keep ratio ties height to width off decouples them cancel changes nothing | | | pass | not run | not run | 2026-12-04 |
| rotate custom angle the angle and the resize to fit switch decide the new size | | | pass | not run | not run | 2026-12-04 |
| the emoji summary follows the search and the group the insert dialog closes with its x | | | pass | not run | not run | 2026-12-04 |
| the manipulations panel of the old design is not mounted operations run from the effects browser | | | pass | not run | not run | 2026-12-04 |
| with no recent files the hint shows the x closes the editor | | | pass | not run | not run | 2026-12-04 |
| browse shows the chosen picture s path | | | pass | not run | not run | 2026-12-04 |
| the colour picker offers pick color from screen | | | not run | not run | not run | |

## cov-e-navigation  (Rust: apps/desktop/tests/e2e/cov_e_navigation.rs · card R5-20 · $TS: apps/desktop/e2e/cov-e-navigation.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a submenu s flyout lists its items opening another row replaces it escape closes | S-SHELL-02, F-UI-08 | Capture flyout lists its items; another row replaces it; Escape closes | pass | not run | not run | 2026-12-04 |
| s shell 03 the tools grid has a cell per tool with its button clicking outside closes the grid | S-SHELL-03 | Tools grid cells with their buttons; an outside press closes it. PARTIAL: edit mode pending (R5-09 follow-up) | pass | not run | not run | 2026-12-04 |
| with capture open hovering tools closes it and opens the tools grid hovering a plain row closes the popup | S-SHELL-02, F-UI-08 | Hover switches popups (`ui.hoverId`); a plain row closes the popup | pass | not run | not run | 2026-12-04 |
| without an open popup hovering opens nothing the window blur closes an open popup | S-SHELL-02, F-UI-08 | Hover alone opens nothing; `ui.blur` closes an open popup | pass | not run | not run | 2026-12-04 |

Flake fixed (macOS, 2026-11-27): with more than one test thread the first tests of a file launched two apps at once; their window focus fights closed the popups under test. `run_test` now serialises the launch (`sx-e2e-client` `parallel_first_uses_launch_one_session`); 8 parallel runs of this file and `shell_main_window` passed, 4/4 each.

## custom-uploader  (Rust: apps/desktop/tests/e2e/custom_uploader.rs · card R7-16 · $TS: apps/desktop/e2e/custom-uploader.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## destination-account-files  (Rust: apps/desktop/tests/e2e/destination_account_files.rs · card R7-16 · $TS: apps/desktop/e2e/destination-account-files.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## destination-cloud-files  (Rust: apps/desktop/tests/e2e/destination_cloud_files.rs · card R7-16 · $TS: apps/desktop/e2e/destination-cloud-files.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## destination-file-hosts  (Rust: apps/desktop/tests/e2e/destination_file_hosts.rs · card R7-16 · $TS: apps/desktop/e2e/destination-file-hosts.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## destination-hosted-files  (Rust: apps/desktop/tests/e2e/destination_hosted_files.rs · card R7-16 · $TS: apps/desktop/e2e/destination-hosted-files.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## destination-image-hosts  (Rust: apps/desktop/tests/e2e/destination_image_hosts.rs · card R7-16 · $TS: apps/desktop/e2e/destination-image-hosts.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## destination-sharing  (Rust: apps/desktop/tests/e2e/destination_sharing.rs · card R7-16 · $TS: apps/desktop/e2e/destination-sharing.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## destination-shorteners  (Rust: apps/desktop/tests/e2e/destination_shorteners.rs · card R7-16 · $TS: apps/desktop/e2e/destination-shorteners.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## destination-text-hosts  (Rust: apps/desktop/tests/e2e/destination_text_hosts.rs · card R7-16 · $TS: apps/desktop/e2e/destination-text-hosts.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## destinations  (Rust: apps/desktop/tests/e2e/destinations.rs · card R7-16 · $TS: apps/desktop/e2e/destinations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## editor-annotations  (Rust: apps/desktop/tests/e2e/editor_annotations.rs · card R6-07 · $TS: apps/desktop/e2e/editor-annotations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| draws moves edits text and undoes the saved picture shows the result | | | pass | not run | not run | 2026-12-04 |

## editor-background  (Rust: apps/desktop/tests/e2e/editor_background.rs · card R6-07 · $TS: apps/desktop/e2e/editor-background.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| opens from the toolbar continue returns the picture framed by a red margin | | | pass | not run | not run | 2026-12-04 |
| opens the panel by itself every type slider smart padding and ratio drives core continue saves the framed picture | | | pass | not run | not run | 2026-12-04 |

## editor-canvas  (Rust: apps/desktop/tests/e2e/editor_canvas.rs · card R6-07 · $TS: apps/desktop/e2e/editor-canvas.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| draws a rectangle with the mouse through canvaskit and shows it on the canvas the wheel zooms | | | pass | not run | not run | 2026-12-04 |
| opens un maximized wide enough for the whole toolbar and shows every toolbar icon | | | pass | not run | not run | 2026-12-04 |

## editor-effects  (Rust: apps/desktop/tests/e2e/editor_effects.rs · card R6-07 · $TS: apps/desktop/e2e/editor-effects.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| applies an immediate effect a previewable effect with parameters and a raster effect undo restores the pixels | | | pass | not run | not run | 2026-12-04 |
| the browser lists the live effects of the original 32 adjustments 32 manipulations 13 drawings and 153 filters | | | pass | not run | not run | 2026-12-04 |

## editor-operations  (Rust: apps/desktop/tests/e2e/editor_operations.rs · card R6-07 · $TS: apps/desktop/e2e/editor-operations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the beautifier job opens the background panel | F-BEA-01, FS-14-01 | editor.beautify opens the editor with the Background panel (margin slider drawn) | pass | not run | not run | 2026-12-04 |
| the effects button opens the effects browser | F-ED-18, S-ED-05 | the Image effects toolbar button opens the browser with its search box | pass | not run | not run | 2026-12-04 |

## editor-pickers  (Rust: apps/desktop/tests/e2e/editor_pickers.rs · card R6-07 · $TS: apps/desktop/e2e/editor-pickers.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the emoji tool picks a glyph from the catalog and the cursor tool places a cursor picture | | | pass | not run | not run | 2026-12-04 |

## editor-save-as  (Rust: apps/desktop/tests/e2e/editor_save_as.rs · card R6-07 · $TS: apps/desktop/e2e/editor-save-as.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| jpeg gif bmp and png files carry their format s signature and decode to the 400 300 picture with no codec call on the main thread for it | | | pass | not run | not run | 2026-12-04 |

## editor-start-and-dialogs  (Rust: apps/desktop/tests/e2e/editor_start_and_dialogs.rs · card R6-07 · $TS: apps/desktop/e2e/editor-start-and-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a dirty editor asks before closing cancel stays no closes without saving | | | pass | not run | not run | 2026-12-04 |
| a recent file that no longer exists shows the original s status and leaves the list | | | pass | not run | not run | 2026-12-04 |
| a transparent new image is fully transparent | | | pass | not run | not run | 2026-12-04 |
| an empty box disables load a non web url a 404 and a non picture answer show the original s messages | | | pass | not run | not run | 2026-12-04 |
| exit on the start screen closes the editor | | | pass | not run | not run | 2026-12-04 |
| lists every emoji narrows by group shows the empty state for no match and cancel places nothing | | | pass | not run | not run | 2026-12-04 |
| new opens the new image dialog cancel returns to the start screen ok creates a solid picture of the chosen size | | | pass | not run | not run | 2026-12-04 |
| open loads the chosen file a cancelled dialog keeps the start screen the file is listed under recent next time | | | pass | not run | not run | 2026-12-04 |
| paste without a picture shows the status with a picture it loads it | | | pass | not run | not run | 2026-12-04 |
| pin opens a pinned window with the picture print opens the print options | | | not run | not run | not run | |
| save without a path writes the name pattern into the screenshots folder save as writes the chosen jpeg copy fills the clipboard | | | pass | not run | not run | 2026-12-04 |
| the image tool asks where to put the picture centre keeps the canvas below and right grow it | | | pass | not run | not run | 2026-12-04 |
| the url box is prefilled from a clipboard url load downloads and opens the picture cancel hides the box | | | pass | not run | not run | 2026-12-04 |
| upload runs an image task that sends the picture to the image destination | | | not run | not run | not run | |
| with autocloseeditorontask a task action closes the editor with autocopyimagetoclipboard the loaded picture is copied | | | pass | not run | not run | 2026-12-04 |
| with showexitconfirmation off a dirty editor closes at once | | | pass | not run | not run | 2026-12-04 |
| with showinsertimagedialog off the picture goes to the centre without asking | | | pass | not run | not run | 2026-12-04 |
| yes saves the picture then closes | | | pass | not run | not run | 2026-12-04 |

## editor-tool-matrix  (Rust: apps/desktop/tests/e2e/editor_tool_matrix.rs · card R6-07 · $TS: apps/desktop/e2e/editor-tool-matrix.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| crop with quick crop off esc drops the region enter applies it after the corners were dragged in | | | pass | not run | not run | 2026-12-04 |
| each parameter kind renders its control cancel leaves the picture apply changes it | | | pass | not run | not run | 2026-12-04 |
| editing keys undo redo duplicate delete delete all nudging z order annotation cut copy paste flatten crop enter esc | | | pass | not run | not run | 2026-12-04 |
| every command of the menu undo redo delete delete all flatten cut copy paste duplicate z order hide show toolbars | | | pass | not run | not run | 2026-12-04 |
| every tool hotkey of the default toolbar selects its tool | | | pass | not run | not run | 2026-12-04 |
| n51 edits keep 50 undo steps 6 canvas operations keep 5 | | | pass | not run | not run | 2026-12-04 |
| reorder begin group hide a key press hotkey and a rejected duplicate the editor follows reset restores the defaults | | | not run | not run | not run | |
| the smart eraser samples the picture and the cut out tool removes a strip | | | pass | not run | not run | 2026-12-04 |
| tools without options show an empty bar the shadow toggle opens the shadow popup on right click | | | pass | not run | not run | 2026-12-04 |
| window keys ctrl c copies ctrl s saves ctrl shift s saves as ctrl n new ctrl o open ctrl v pastes ctrl h toolbars ctrl p pin ctrl shift p print esc cl | | | pass | not run | not run | 2026-12-04 |

## editor-tools  (Rust: apps/desktop/tests/e2e/editor_tools.rs · card R6-07 · $TS: apps/desktop/e2e/editor-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the toolbar customization in the task settings hides a tool in the editor | | | not run | not run | not run | |
| tool buttons and hotkeys select tools the options bar styles the next shape options are saved | | | pass | not run | not run | 2026-12-04 |

## editor-window  (Rust: apps/desktop/tests/e2e/editor_window.rs · card R6-07 · $TS: apps/desktop/e2e/editor-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| cancel stops the task nothing is saved | | | pass | not run | not run | 2026-12-04 |
| draw a rectangle continue the saved file contains the annotation | | | pass | not run | not run | 2026-12-04 |
| the same round trip with a jpeg plan continue hands the pixels over the host encodes them once as jpeg and the annotation is in the file | | | pass | not run | not run | 2026-12-04 |

## editor-window-fit  (Rust: apps/desktop/tests/e2e/editor_window_fit.rs · card R6-07 · $TS: apps/desktop/e2e/editor-window-fit.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## ffmpeg-missing  (Rust: apps/desktop/tests/e2e/ffmpeg_missing.rs · card R8-09 · $TS: apps/desktop/e2e/ffmpeg-missing.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## harness  (Rust: apps/desktop/tests/e2e/harness.rs · card R5-16 · $TS: apps/desktop/e2e/harness.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| starts the app connects and resets between tests | F-APP-01 | Rust-only: the client starts the real app, authenticates, and every test begins from a reset. | pass | not run | not run | 2026-12-04 |
| reset empties the clipboard and the logs | F-APP-01 | Ignored: needs the clipboard and the shell, toast and sound logs (fakes of B-7 and later) | not run | not run | not run | |
| starts each test from a reset app | F-APP-01 | Ignored: needs the clipboard fake (B-7 and later) | not run | not run | not run | |
| reset closes extra windows but keeps the main one | F-APP-01 | Ignored: needs open_window and the editor window (R6-07) | pass | not run | not run | 2026-12-04 |
| records requests answers from the script and resets | F-APP-01 | records requests, answers from the script and resets | pass | not run | not run | 2026-12-04 |

## history-actions  (Rust: apps/desktop/tests/e2e/history_actions.rs · card R7-17 · $TS: apps/desktop/e2e/history-actions.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an existing picture shows in the preview and a click opens the viewer | F-HIST-03 F-HIST-05 | an existing picture shows in the preview and a click on it opens the viewer | pass | not run | not run | 2026-12-04 |
| click shift and ctrl select rows | F-HIST-03 F-HIST-05 | a plain click selects one row, Shift takes a range, Ctrl takes one out | pass | not run | not run | 2026-12-04 |
| copy file puts the file on the clipboard | F-HIST-05 FS-17-10 | Copy file puts the file itself on the clipboard | pass | not run | not run | 2026-12-04 |
| copy image and copy text put the picture and the text on the clipboard | F-HIST-05 FS-17-10 | Copy image puts the picture on the clipboard and Copy text the content of the text file | pass | not run | not run | 2026-12-04 |
| delete asks first and cancel keeps the row | F-HIST-06 FS-17-03 FS-17-07 | Delete asks first and Cancel keeps the row | pass | not run | not run | 2026-12-04 |
| edit item shows every field saves a new url and cancel keeps it | F-HIST-06 FS-17-03 | Edit item shows every field with a read-only date; Save stores a new URL and Cancel keeps the row | pass | not run | not run | 2026-12-04 |
| edit tag stores the tag and makes it searchable | F-HIST-06 FS-17-03 | Edit tag stores the tag and makes it searchable | pass | not run | not run | 2026-12-04 |
| enter double click and the open shortcuts open url file and folder | F-HIST-05 F-HIST-07 FS-17-07 | Enter, Ctrl+Enter, Shift+Enter and double-click open the shortened URL, the file and its folder | pass | not run | not run | 2026-12-04 |
| every copy entry puts the urls and link formats on the clipboard | F-HIST-05 FS-17-10 | every Copy entry that writes a URL or a link format puts the original's text on the clipboard | pass | not run | not run | 2026-12-04 |
| every open entry opens its url file or folder | F-HIST-05 FS-17-10 | every Open entry opens its URL, file or folder | pass | not run | not run | 2026-12-04 |
| favorite stars the row and unfavorite takes the star away | F-HIST-06 FS-17-03 | Favorite stars the row and a second time takes the star away; the stored tag follows | pass | not run | not run | 2026-12-04 |
| favorites shows only the starred rows | F-HIST-04 FS-17-08 | favourites shows only the starred rows and ignores the other filters | pass | not run | not run | 2026-12-04 |
| import adds the folders images skips duplicates and reports a missing folder | F-HIST-09 FS-17-05 | import adds the folder's images, skips duplicates and reports a missing folder | pass | not run | not run | 2026-12-04 |
| pin opens a pin window on the row picture | F-HIST-05 FS-17-10 | Pin opens a pin window on the row's picture | pass | not run | not run | 2026-12-04 |
| remember search text keeps the search for the next window | F-HIST-10 | the remember-search switch stores the search text and the next window starts with it | pass | not run | not run | 2026-12-04 |
| rename file renames the file and the row | F-HIST-06 FS-17-03 | Rename file renames the file on disk and the row | pass | not run | not run | 2026-12-04 |
| search filters by name wildcard and tag value | F-HIST-04 FS-17-02 FS-17-08 | search filters by name, wildcard and tag value; no match shows the filtered text | pass | not run | not run | 2026-12-04 |
| stats shows the statistics of every item and closes | F-HIST-08 FS-17-04 | statistics shows the numbers of every item and closes | pass | not run | not run | 2026-12-04 |
| the copy shortcuts copy url path file and picture | F-HIST-05 F-HIST-07 FS-17-07 | Ctrl+C copies the URL, Ctrl+Shift+C the file path, Shift+C the file, Alt+C the picture | pass | not run | not run | 2026-12-04 |
| the list shows the rows newest first with the count and the columns | F-HIST-03 S-HIST-01 | the list shows the rows newest first with the count in its heading and the three columns | pass | not run | not run | 2026-12-04 |
| the menu of several rows hides the single row entries | F-HIST-05 FS-17-10 | the menu of several rows hides the single-row entries and keeps Copy and Delete | pass | not run | not run | 2026-12-04 |
| the name url type host and date filters and reset | F-HIST-04 FS-17-02 | the name, URL, type, host and date filters narrow the list and Reset brings every row back | pass | not run | not run | 2026-12-04 |
| the preview says what it has for no selection and a text row | F-HIST-03 F-HIST-05 | the preview says "Select an item" with no selection and "No image preview" for text | pass | not run | not run | 2026-12-04 |
| the search box suggests names and a pick fills the box | F-HIST-04 FS-17-02 | the search box suggests the matching names and a picked suggestion fills the box | pass | not run | not run | 2026-12-04 |
| the tool entries open the viewer editor pin and analyze windows | F-HIST-05 FS-17-10 | the tool entries open the viewer, editor, pin and analyze windows on the row's file | pass | not run | not run | 2026-12-04 |
| the two deletes ask then remove the row and for the second the file | F-HIST-06 FS-17-03 | Delete from history asks for one item and keeps the file; Delete file and history item removes the file too | pass | not run | not run | 2026-12-04 |
| upload sends the rows file to the destination and adds a row | F-HIST-05 FS-17-10 | Upload sends the row's file to the image destination and the finished upload is a new row | pass | not run | not run | 2026-12-04 |

## history-append  (Rust: apps/desktop/tests/e2e/history_append.rs · card R7-17 · $TS: apps/desktop/e2e/history-append.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a window capture is appended with the window title and the process as tags | FS-17-01 F-HIST-01 F-HIST-02 | a window capture is appended with the window title and the process as tags | pass | not run | not run | 2026-12-04 |
| history check url keeps a link less capture out and turning it off lets it in | FS-17-01 F-HIST-01 | HistoryCheckURL keeps a link-less capture out and turning it off lets it in | pass | not run | not run | 2026-12-04 |
| sandbox completes the task and never creates the database | FS-17-01 F-HIST-01 | -sandbox completes the task and never creates the database | pass | not run | not run | 2026-12-04 |

## history-image  (Rust: apps/desktop/tests/e2e/history_image.rs · card R7-17 · $TS: apps/desktop/e2e/history-image.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| batches load near the end of the grid and all at once when it does not fill the window | F-HIST-11 FS-17-06 | batches: one batch at first, the next near the end of the grid, all when the grid does not fill the window | pass | not run | not run | 2026-12-04 |
| enter opens a video arrows move the selection and double click opens the viewer | F-HIST-05 F-HIST-11 FS-17-07 | Enter opens a video at once; arrows move the selection; double-click opens the viewer | pass | not run | not run | 2026-12-04 |
| images only off shows other files that ask first and hide missing drops the missing picture | F-HIST-11 FS-17-06 | settings: images only off shows other files, which ask before opening; hide missing drops the picture | pass | not run | not run | 2026-12-04 |
| remember search text keeps the search for the next window | F-HIST-10 | remember search text keeps the search for the next window | pass | not run | not run | 2026-12-04 |
| search with wildcards tag values suggestions favourites and the no match state | F-HIST-04 FS-17-02 FS-17-08 | search with wildcards and tag values, suggestions, favourites and the no-match state | pass | not run | not run | 2026-12-04 |
| the grid shows pictures and videos newest first counts them and has the toolbar | F-HIST-11 FS-17-06 | the grid shows pictures and videos newest first, counts them in the heading and has the toolbar | pass | not run | not run | 2026-12-04 |
| the item menu has open image first toggle favorite and no show image preview | F-HIST-05 FS-17-10 | the item menu: Open image first, Toggle favorite, no Show image preview | pass | not run | not run | 2026-12-04 |
| thumbnail size and header position change the tiles and are stored | F-HIST-11 | settings: thumbnail size and header position change the tiles at once and are stored | pass | not run | not run | 2026-12-04 |
| tiles have a header on top a play badge a star and a placeholder for a missing file | F-HIST-11 FS-17-06 | tiles: header on top, play badge on videos, star on favourites, placeholder for a missing file | pass | not run | not run | 2026-12-04 |
| a reopened grid starts at the top | F-HIST-11 FS-17-04 | Not a `$TS` case, derived from the original (a new form per open) and the `$TS` page lifetime: a reopened image history window starts at the top of the grid | pass | not run | not run | 2026-12-04 |

## history-no-os-thumbnails  (Rust: apps/desktop/tests/e2e/history_no_os_thumbnails.rs · card R7-17 · $TS: apps/desktop/e2e/history-no-os-thumbnails.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## history-window  (Rust: apps/desktop/tests/e2e/history_window.rs · card R7-17 · $TS: apps/desktop/e2e/history-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a file name filter is kept and reset clears it | F-HIST-04 | a file-name filter keeps its text and Reset clears it | pass | not run | not run | 2026-12-04 |
| a fresh profile shows the empty state and all toolbar controls | F-HIST-01 S-HIST-01 | a fresh profile shows the empty state and every toolbar control exactly once | pass | not run | not run | 2026-12-04 |
| filter value controls are disabled until their checkbox is ticked | F-HIST-04 | the date inputs are disabled until their checkbox is ticked | pass | not run | not run | 2026-12-04 |
| import opens and cancels | F-HIST-09 FS-17-05 | Import opens a popup with Browse, Import and Cancel; Cancel closes it | pass | not run | not run | 2026-12-04 |
| settings opens and is done | F-HIST-10 | Settings opens a popup that Done dismisses | pass | not run | not run | 2026-12-04 |
| stats opens and closes | F-HIST-08 FS-17-04 | Statistics opens a popup that Close dismisses | pass | not run | not run | 2026-12-04 |
| the advanced toggle opens and closes the filter panel | F-HIST-01 F-HIST-04 | the Advanced button opens and closes the filter panel with every filter field | pass | not run | not run | 2026-12-04 |
| the favorites button toggles the favourites only list | F-HIST-04 FS-17-08 | the Favorites button toggles the favourites-only list on and off | pass | not run | not run | 2026-12-04 |
| a reopened window starts clean | F-HIST-10 FS-17-04 | Not a `$TS` case, derived from the original (a new form per open) and the `$TS` page lifetime: a reopened window starts with no search, no panels and no selection | pass | not run | not run | 2026-12-04 |

## history-windows  (Rust: apps/desktop/tests/e2e/history_windows.rs · card R7-17 · $TS: apps/desktop/e2e/history.test.ts (open cases))

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the history window opens with its search box | F-HIST-01 | the history window opens with its search box | pass | not run | not run | 2026-12-04 |
| the image history window opens with its search box | F-HIST-02 | the image history window opens with its search box | pass | not run | not run | 2026-12-04 |
| the open history job opens the window | F-HIST-01 | the OpenHistory job opens the history window | pass | not run | not run | 2026-12-04 |
| the open image history job opens the window | F-HIST-02 | the OpenImageHistory job opens the image history window | pass | not run | not run | 2026-12-04 |

## host-impls  (Rust: apps/desktop/tests/e2e/host_impls.rs · card R9-14 · $TS: apps/desktop/e2e/host-impls.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## hotkeys-startup  (Rust: apps/desktop/tests/e2e/hotkeys_startup.rs · card R5-17 · $TS: apps/desktop/e2e/hotkeys-startup.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a second press inside the repeat limit is ignored | | | pass | not run | not run | 2026-12-04 |
| only failed hotkeys are listed in the one warning | | | not run | not run | not run | |
| task before the bare file applies to it | | | not run | not run | not run | |
| task uploads a bare file with the settings of the named workflow | | | not run | not run | not run | |
| workflow runs the saved workflow with its own settings | | | not run | not run | not run | |

## idle-release  (Rust: apps/desktop/tests/e2e/idle_release.rs · card R5-16 · $TS: apps/desktop/e2e/idle-release.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| after work and the idle delay the imaging process is a new one and the next capture is saved | F-PIPE-06 PERF-SOAK | Ignored: the Rust app has no imaging process to recycle; the soak check of the capture path is B-52 | not run | not run | not run | |
| an idle process that never worked is kept | F-PIPE-06 PERF-SOAK | Ignored: the Rust app has no imaging process to recycle; the soak check of the capture path is B-52 | not run | not run | not run | |
| an overlay that showed a frame is made again after the idle delay and the next region capture works on the new page | F-RGN-01 PERF-SOAK | Ignored: needs the region overlay: B-12 (blocked on OI-B1) | not run | not run | not run | |
| without the hook an e2e run never refreshes the overlay | F-RGN-01 PERF-SOAK | Ignored: needs the region overlay: B-12 (blocked on OI-B1) | not run | not run | not run | |
| after a toast and the idle delay the toast page is a new process and the next toast shows on it | F-TASK-10 PERF-SOAK | Ignored: the Rust toast is one egui window, not a web page to recreate; the soak check is B-52 | not run | not run | not run | |

## image-effects-operations  (Rust: apps/desktop/tests/e2e/image_effects_operations.rs · card R6-07 · $TS: apps/desktop/e2e/image-effects-operations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a package with every legacy effect imports previews and packages back with the same effects | | | pass | not run | not run | 2026-12-04 |
| asks for a name first refuses an empty path and assets outside the effects folder never overwrites silently opens the folder | | | pass | not run | not run | 2026-12-04 |
| new rename duplicate move up down and remove preset the list is saved to the settings | | | pass | not run | not run | 2026-12-04 |
| rejects each with the reason no preset is added and nothing is written | | | pass | not run | not run | 2026-12-04 |
| the add menu lists the 51 legacy effects by category every effect command delete refresh f5 and clear with no yes | | | pass | not run | not run | 2026-12-04 |

## image-effects-window  (Rust: apps/desktop/tests/e2e/image_effects_window.rs · card R6-07 · $TS: apps/desktop/e2e/image-effects-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| adding a preset lists it | S-FX-01, F-FX-03 | the preset-add button lists and selects a new preset | pass | not run | not run | 2026-12-04 |
| the package button opens the packager | S-FX-02 | Package opens the packager dialog; its close button closes it | pass | not run | not run | 2026-12-04 |
| the window opens with the preset and effect tools | S-FX-01 | the effects.open command opens the window with preset/effect tools and the manager footer | pass | not run | not run | 2026-12-04 |

## image-tools  (Rust: apps/desktop/tests/e2e/image_tools.rs · card R9-13 · $TS: apps/desktop/e2e/image-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## image-viewer  (Rust: apps/desktop/tests/e2e/image_viewer.rs · card R6-07 · $TS: apps/desktop/e2e/image-viewer.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a file opens with its folder and closes | | | pass | not run | not run | 2026-12-04 |

## import-wizard  (Rust: apps/desktop/tests/e2e/import_wizard.rs · card R5-16 · $TS: apps/desktop/e2e/import-wizard.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| lists the steps explains a folder without settings and an unreadable one and enables next only for a sharex folder | S-NEW-03 F-SET-20 | Ignored: needs a native folder dialog answer hook (R5-13 gap): B-19 follow-up | not run | not run | not run | |
| import a sxb backup hands over to the backup import dialog | S-NEW-03 F-SET-20 | Ignored: needs the wizard opened by id from the Settings page and a native dialog hook (R5-13 gap): B-19 follow-up | not run | not run | not run | |
| imports the ticked items with progress the report lists them and the accounts to reconnect reconnect opens the page | S-NEW-03 S-NEW-04 F-SET-20 FS-02-12 FS-10-10 | Ignored: needs a native folder dialog answer hook (R5-13 gap): B-19 follow-up | not run | not run | not run | |

## integration-cli  (Rust: apps/desktop/tests/e2e/integration_cli.rs · card R9-14 · $TS: apps/desktop/e2e/integration-cli.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## interaction-dialogs  (Rust: apps/desktop/tests/e2e/interaction_dialogs.rs · card R5-16 · $TS: apps/desktop/e2e/interaction-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a preset replaces the flags for this run save writes the file cancel writes nothing | F-PIPE-01 FS-06-02 | A preset replaces the flags for this run: Save writes the file; Cancel creates no task and writes nothing | pass | not run | not run | 2026-12-04 |
| continue with a new file name saves under that name cancel saves nothing | F-PIPE-02 FS-06-02 | Continue with a new file name saves under that name; Cancel saves nothing | pass | not run | not run | 2026-12-04 |
| copy puts the image on the clipboard only no file | F-PIPE-02 FS-06-02 | Copy puts the image on the clipboard only: no file | pass | not run | not run | 2026-12-04 |
| overwrite keeps one file unique name makes a second a new name uses it cancel skips the save | F-PIPE-29 FS-06-05 | Ignored: ported and run in pipeline_dialogs.rs (the file-exists dialog); not repeated here | not run | not run | not run | |

## jobs  (Rust: apps/desktop/tests/e2e/jobs.rs · card R5-17 · $TS: apps/desktop/e2e/jobs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| every capture upload recording and tool job passes the capability check of this os | FS-04-01 FS-04-02 FS-04-03 | The jobs feature holds the capability table (`jobs.unsupported` says configured); on macOS the refused list is empty, on other systems no refused job is PrintScreen, FileUpload, ClipboardUpload or ShortenURL | pass | not run | not run | 2026-12-04 |
| jobs status reports every job handled and none pending | FS-04-01 | Rust-only: `jobs.status` reports 81 handled, no job pending and none unhandled (what the five jobs that had no handler then do is checked by their `w3_mac_jobs` cases) | pass | not run | not run | 2026-12-04 |

## log-file  (Rust: apps/desktop/tests/e2e/log_file.rs · card R5-16 · $TS: apps/desktop/e2e/log-file.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the lines the app logs at start up reach the monthly file by themselves | F-APP-21 PS-18 | the lines the app logs at start-up reach the monthly file by themselves | pass | not run | not run | 2026-12-04 |
| the line of an uncaught exception is in the file while its window is still open | F-APP-21 PS-18 | Ignored: needs the error window and the panic hook of the app (not built yet) | not run | not run | not run | |

## login-launch  (Rust: apps/desktop/tests/e2e/login_launch.rs · card R5-16 · $TS: apps/desktop/e2e/login-launch.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a login launch comes up in the tray with the hotkeys and no main window like silent | F-INT-08 F-INT-01 PS-09 | Ignored: the start-up does not consume `SHAREX_E2E_LOGIN_LAUNCH` (login item start): B-51 | not run | not run | not run | |
| a normal start no login item still shows the main window | F-INT-08 F-INT-01 PS-09 | Ignored: needs a control hook that reports whether the main window is shown: B-51 (with the login launch) | not run | not run | not run | |
| a login launch with the tray icon off still shows the main window the app is never invisible | F-INT-08 F-INT-01 PS-09 | Ignored: the start-up does not consume `SHAREX_E2E_LOGIN_LAUNCH` (login item start): B-51 | not run | not run | not run | |

## main-window  (Rust: apps/desktop/tests/e2e/main_window.rs · card R5-20 · $TS: apps/desktop/e2e/main-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a capture appears as a tile double click the context menu and shortcuts act on its file | F-UI-01 | A capture gives one tile with title and picture; right click opens the tile menu (Upload disabled); Copy > File path puts the path on the clipboard; Delete removes the item and keeps the file | pass | not run | not run | 2026-12-04 |
| opens with the navigation the hotkey tips and no tiles | F-UI-01, S-SHELL-01 | Nav order capture to destinations, hint text, empty state, no tiles. The per-hotkey rows are in shell-main-window c13 | pass | not run | not run | 2026-12-04 |
| the capture submenu offers the cursor toggle and the delay radios choosing a delay is saved and marked | F-UI-08 | Show cursor is a checkbox, six delay radios; choosing 3 s closes the popup, marks that radio and saves ScreenshotDelay 3 in the default task settings | pass | not run | not run | 2026-12-04 |
| a double click on a tile opens its file and the click action setting picks what a click does | FS-19-07, F-UI-01 | ThumbnailClickAction Default: a double click opens the file once, a single click only selects; OpenFolder: a single click reveals the file. Source: flow 16 section 2 (`$TS` acts on a single click) | pass | not run | not run | 2026-12-04 |

## ocr  (Rust: apps/desktop/tests/e2e/ocr.rs · card R9-13 · $TS: apps/desktop/e2e/ocr.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## ocr-packs  (Rust: apps/desktop/tests/e2e/ocr_packs.rs · card R9-13 · $TS: apps/desktop/e2e/ocr-packs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an http error from the server is shown with its status | | | pass | not run | not run | 2026-12-04 |
| download shows progress with the button disabled then the refusal reason | | | pass | not run | not run | 2026-12-04 |
| manage languages lists every pack with its code size and state and the licence | | | pass | not run | not run | 2026-12-04 |
| remove deletes the pack from the tessdata folder and brings download back | | | pass | not run | not run | 2026-12-04 |
| the first ocr without the english pack downloads it and a corrupt pack is refused | | | pass | not run | not run | 2026-12-04 |

## onboarding  (Rust: apps/desktop/tests/e2e/onboarding.rs · card R5-16 · $TS: apps/desktop/e2e/onboarding.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| first run shows the onboarding with the denied permission continue closes it and writes the marker | S-NEW-01 S-NEW-02 | Ignored: needs the onboarding opened at start-up while a permission is missing (R5-15 gap): B-19 follow-up | not run | not run | not run | |
| a permission that was ignored brings the onboarding back at the next start until it is granted | S-NEW-01 S-NEW-02 | Ignored: needs the onboarding opened at start-up while a permission is missing (R5-15 gap): B-19 follow-up | not run | not run | not run | |
| the checklist page of the application settings lists permissions and hotkeys | S-NEW-01 S-NEW-02 | Ignored: needs the Checklist page reached by id from the Application settings window: B-19 follow-up | not run | not run | not run | |

## overlay-crash-recovery  (Rust: apps/desktop/tests/e2e/overlay_crash_recovery.rs · card R5-16 · $TS: apps/desktop/e2e/overlay-crash-recovery.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a crashed overlay ends its capture as cancelled gets a new window and the next capture works | F-RGN-01 | Ignored: needs the region overlay: B-12 (blocked on OI-B1) | not run | not run | not run | |

## overlay-lazy-annotation  (Rust: apps/desktop/tests/e2e/overlay_lazy_annotation.rs · card R5-18 · $TS: apps/desktop/e2e/overlay-lazy-annotation.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## permission-toast  (Rust: apps/desktop/tests/e2e/permission_toast.rs · card R5-16 · $TS: apps/desktop/e2e/permission-toast.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a screenshot without screen recording says what is missing clicking the message opens the checklist and closes the toast | S-NEW-02 S-SHELL-08 F-CAP-02 | Ignored: needs the toast tree and click action of a failed capture: B-30 | not run | not run | not run | |
| application settings that are open on another page come back on the checklist | S-NEW-02 S-SHELL-08 F-CAP-02 | Ignored: needs the toast click action of a failed capture: B-30 | not run | not run | not run | |
| a screenshot with screen recording granted shows no such message | S-NEW-02 S-SHELL-08 F-CAP-02 | Ignored: needs the toast tree of the capture result: B-30 | not run | not run | not run | |

## picture-size  (Rust: apps/desktop/tests/e2e/picture_size.rs · card R5-19 · $TS: apps/desktop/e2e/picture-size.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| opens sized to a 1280 x 720 capture without decoding it on the main thread | F-ED-03, S-ED-01, PS-13 | Ignored: the editor window is not built yet: B-22 | pass | not run | not run | 2026-12-04 |

## pin-to-screen  (Rust: apps/desktop/tests/e2e/pin_to_screen.rs · card R6-07 · $TS: apps/desktop/e2e/pin-to-screen.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a file pins into a window and close all removes it | | | pass | not run | not run | 2026-12-04 |
| the startup window offers region clipboard and file | | | pass | not run | not run | 2026-12-04 |

## pipeline-capture-flags  (Rust: apps/desktop/tests/e2e/pipeline_capture_flags.rs · card R5-19 · $TS: apps/desktop/e2e/pipeline-capture-flags.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a custom path is used when it is missing the secondary path takes over | F-PIPE-28, FS-06-06 | Custom path missing: the pipeline saves under the secondary path (B-16: the pipeline reads the folder from the application settings) | pass | not run | not run | 2026-12-04 |
| a png above the limit is saved as jpeg one below it stays png | F-PIPE-27, FS-06-03 | auto JPEG over the size limit: a PNG above the limit is saved as JPEG, one below it stays PNG | pass | not run | not run | 2026-12-04 |
| copies the folder of the saved file as text | F-PIPE-18, FS-06-01 | CopyFolderPathToClipboard copies the folder of the saved file as text | pass | not run | not run | 2026-12-04 |
| copies the saved files full path as text | F-PIPE-17, FS-06-01 | CopyFilePathToClipboard copies the saved file's full path as text | pass | not run | not run | 2026-12-04 |
| h reads the chosen zone when use custom time zone is on and the local clock when it is off | F-PIPE-31, FS-06-11 | Ignored: the pipeline name pattern has no UseCustomTimeZone setting yet (the settings page only stores it) | not run | not run | not run | |
| jpeg gif bmp and png are written with their own signature and extension | F-PIPE-26, FS-06-11 | encoding by image format: JPEG, GIF, BMP and PNG are written with their own signature and extension | pass | not run | not run | 2026-12-04 |
| opens a pin window with the captured picture | F-PIPE-10, FS-06-01 | Ignored: the pin window is built by B-27 (pin to screen) | pass | not run | not run | 2026-12-04 |
| opens the ocr window for the capture | F-PIPE-22, FS-06-01 | Ignored: the OCR window is built by B-30 (tool windows) | not run | not run | not run | |
| opens the qr code window scanning the saved picture | F-PIPE-21, FS-06-01 | Ignored: the QR code window is built by B-30 (tool windows) | not run | not run | not run | |
| overwrite reuses the name unique name appends a number cancel skips the save but the task finishes | FS-06-04 | file exists: Overwrite reuses the name, UniqueName appends a number, Cancel skips the save but the task finishes | pass | not run | not run | 2026-12-04 |
| puts the captured picture on the clipboard | F-PIPE-09, FS-06-01 | CopyImageToClipboard puts the captured picture on the clipboard | pass | not run | not run | 2026-12-04 |
| puts the saved file not its pixels on the clipboard as a file reference | F-PIPE-16, FS-06-01 | CopyFileToClipboard puts the saved file (not its pixels) on the clipboard as a file reference | pass | not run | not run | 2026-12-04 |
| reveals the saved file in the file manager | F-PIPE-19, FS-06-01 | ShowInExplorer reveals the saved file in the file manager | pass | not run | not run | 2026-12-04 |
| runs an active external program on the saved file | F-PIPE-15, FS-06-01 | Ignored: the tasks file job does not call `actions::run::run_all` yet, so PerformActions runs nothing (not B-17: the list editor is in settings-task-hotkey) | not run | not run | not run | |
| saves the capture and opens the analyze image window | F-PIPE-20, FS-06-01 | Ignored: the Analyze image window is built by B-30 (tool windows) | not run | not run | not run | |
| the sub folder pattern names the folder under the screenshots root | F-PIPE-28, FS-06-06 | `daily-%y` names the folder under the screenshots root (B-16) | pass | not run | not run | 2026-12-04 |
| the thumbnail is a jpeg file | F-PIPE-30, FS-06-01 | thumbnails are JPEG 90: the thumbnail is a JPEG file | pass | not run | not run | 2026-12-04 |
| with auto quality the jpeg quality is searched to fit the limit | F-PIPE-27, FS-06-03 | with auto quality the JPEG quality is searched to fit the limit | pass | not run | not run | 2026-12-04 |
| with thumbnail check size a picture smaller than the thumbnail is not thumbnailed | F-PIPE-14, FS-06-01 | with ThumbnailCheckSize a picture smaller than the thumbnail is not thumbnailed | pass | not run | not run | 2026-12-04 |
| writes a thumbnail next to the picture as a jpeg with the suffix on the name | F-PIPE-14, FS-06-01 | SaveThumbnailImageToFile writes a thumbnail next to the picture as a JPEG with the suffix on the name | pass | not run | not run | 2026-12-04 |
| writes the capture to the screenshots folder under the name pattern | F-PIPE-03, F-PIPE-12, FS-06-01 | SaveImageToFile writes the capture to the screenshots folder under the name pattern | pass | not run | not run | 2026-12-04 |
| writes the picture to the path chosen in the save dialog cancelling writes nothing | F-PIPE-13, FS-06-01 | Ignored: the dialogs fake cannot be answered over the control channel yet: B-14 follow-up (platform.fake.dialogs) | not run | not run | not run | |

## pipeline-dialogs  (Rust: apps/desktop/tests/e2e/pipeline_dialogs.rs · card R5-19 · $TS: apps/desktop/e2e/pipeline-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a capture asks before uploading prompt checked current host picture with size | S-PIPE-02, F-PIPE-23, F-UP-21, FS-08-05, FS-08-11 | Ignored: the pipeline does not ask the before-upload question yet: B-14 follow-up; the upload itself is B-33 | not run | not run | not run | |
| a file above the threshold asks first cancel uploads nothing | S-PIPE-05, F-UP-20, FS-08-05 | Ignored: the warning opens before an upload to the mock host: B-33 (E2E uploads) | not run | not run | not run | |
| a file upload asks too a non picture shows its name instead of a preview enter uploads | S-PIPE-02, F-PIPE-23, F-UP-21, FS-08-05, FS-08-11 | Ignored: the pipeline does not ask the before-upload question yet: B-14 follow-up; the upload itself is B-33 | not run | not run | not run | |
| an image url lists the image formats and the user s custom formats a non image url lists o | S-PIPE-03, F-UP-31, F-TASK-30, FS-07-07, FS-08-11, FS-16-06 | Ignored: the after-upload window opens after an upload: B-33 (E2E uploads) and the window follow-up of B-14 | not run | not run | not run | |
| cancel skips the upload and keeps the file the task ends without a url | S-PIPE-02, F-PIPE-23, F-UP-21, FS-08-05, FS-08-11 | Ignored: the pipeline does not ask the before-upload question yet: B-14 follow-up; the upload itself is B-33 | not run | not run | not run | |
| changed ticks apply to this run only the next capture shows the settings again | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | c02/c07/r1: changed ticks apply to this run only (copy instead of save); the next capture shows the settings again | pass | not run | not run | 2026-12-04 |
| close and esc close the window with the completion toast off the window does not open fs 0 | S-PIPE-03, F-UP-31, F-TASK-30, FS-07-07, FS-08-11 | Ignored: the after-upload window opens after an upload: B-33 (E2E uploads) and the window follow-up of B-14 | not run | not run | not run | |
| copy is enabled for a picture and copies it instead of saving | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | c06: Copy is enabled for a picture, named Copy image, and copies it instead of saving (the tooltip is not in the tree: not verified) | pass | not run | not run | 2026-12-04 |
| don t show this message again continue uploads and turns the warning off threshold 0 saved | S-PIPE-05, F-UP-20, FS-08-05 | Ignored: the warning opens before an upload to the mock host: B-33 (E2E uploads) | not run | not run | not run | |
| don t show this message again upload sends every file and turns the warning off saved | S-PIPE-06, F-UP-03, FS-08-01 | Ignored: the warning opens before an upload to the mock host: B-33 (E2E uploads) | not run | not run | not run | |
| enter continues esc cancels | S-PIPE-05, F-UP-20, FS-08-05 | Ignored: the warning opens before an upload to the mock host: B-33 (E2E uploads) | not run | not run | not run | |
| enter uses the new name esc cancels the save | S-PIPE-04, F-PIPE-29, FS-06-10 | k01: Enter uses the new name; Esc cancels the save | pass | not run | not run | 2026-12-04 |
| esc cancels enter uploads | S-PIPE-06, F-UP-03, FS-08-01 | Ignored: the warning opens before an upload to the mock host: B-33 (E2E uploads) | not run | not run | not run | |
| esc cancels the radios form one named group | S-PIPE-02, F-PIPE-23, F-UP-21, FS-08-05, FS-08-11 | Ignored: the pipeline does not ask the before-upload question yet: B-14 follow-up; the upload itself is B-33 | not run | not run | not run | |
| every control has a role and a name tab moves through them | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | a1: Continue and Cancel are buttons, the flags are check boxes, the name is a text input named File name; Tab puts the focus on a control of the window | pass | not run | not run | 2026-12-04 |
| fixed topmost window header existing path name field and the four cards with their files | S-PIPE-04, F-PIPE-29, FS-06-10 | o1/w1/c01/c02/c03/c04: fixed topmost window; header, existing path, name field and the four cards with their files | pass | not run | not run | 2026-12-04 |
| more than 10 files ask first cancel uploads none | S-PIPE-06, F-UP-03, FS-08-01 | Ignored: the warning opens before an upload to the mock host: B-33 (E2E uploads) | not run | not run | not run | |
| opens after a successful upload title names the file not topmost minimum 760 460 header sh | S-PIPE-03, F-UP-31, F-TASK-30, FS-07-07, FS-08-11 | Ignored: the after-upload window opens after an upload: B-33 (E2E uploads) and the window follow-up of B-14 | pass | not run | not run | 2026-12-04 |
| opens from the pipeline titled topmost and resizable with the minimum size | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | Ignored: the window opens from the pipeline now (plan B1); this case reads the native window title, minimum size, always-on-top and resizable state, which no control hook reads and the shell does not set per window kind | not run | not run | not run | |
| the actions open the link the file and its folder copy image copies the picture the previe | S-PIPE-03, F-UP-31, F-TASK-30, FS-07-07, FS-08-11 | Ignored: the after-upload window opens after an upload: B-33 (E2E uploads) and the window follow-up of B-14 | not run | not run | not run | |
| the destinations tab offers the configured hosts as radios the custom uploader by name the | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | Ignored: the window opens now (plan B1) but its Destinations tab lists none: the upload engine's destination choices (`list_destination_choices` has no caller) and a per-run destination in the upload step are the follow-up | not run | not run | not run | |
| the format rows follow the original order double click enter and cmd c copy the selected r | S-PIPE-03, F-UP-31, F-TASK-30, FS-07-07, FS-08-11 | Ignored: the after-upload window opens after an upload: B-33 (E2E uploads) and the window follow-up of B-14 | pass | not run | not run | 2026-12-04 |
| the name field is pre filled without extension enter continues with the new name esc cance | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | c05/k01: the name field is pre-filled without extension; Enter continues with the new name; Esc cancels | pass | not run | not run | 2026-12-04 |
| the preview shows the capture with its size badge its context menu copies the picture | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | c08: the preview shows the capture with its 320 × 200 badge; its context menu copies the picture to the clipboard | pass | not run | not run | 2026-12-04 |
| three tabs the lists hold the flags of this run without the two that open windows | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | c01/c02/c04: three tabs, After capture selected first; the lists hold the flags of this run without the two that open windows; the upload tab holds the after-upload ticks | pass | not run | not run | 2026-12-04 |

## pipeline-windows  (Rust: apps/desktop/tests/e2e/pipeline_windows.rs · card R5-12 · $TS: none, Rust-only cases for the toast window and the pipeline dialogs)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a notification opens the toast window which repaints until it closes | F-TASK-10, S-SHELL-08, S-COM-10 | `notifications.show` opens the toast viewport (the app stays busy while it counts down); closing it lets the app settle | pass | not run | not run | 2026-12-04 |
| no pipeline dialog is open while no task waits | S-SHELL-12, F-PIPE-01, S-PIPE-01, S-PIPE-04 | An idle app has no dialog open and settles | pass | not run | not run | 2026-12-04 |
| the toast window shows the title and the text of the notification | S-SHELL-08 | Ignored: the bridge records one tree for all immediate viewports | not run | not run | not run | |
| a waiting quick task question opens the menu and continue answers it | S-SHELL-12, F-PIPE-01, FS-06-09 | A capture whose flags name the menu opens it with Continue, the presets and Cancel; nothing runs while it is open; Continue answers it and the configured flags run | pass | not run | not run | 2026-12-04 |

## pipeline-flows  (Rust: apps/desktop/tests/e2e/pipeline_flows.rs · card R5-19 · $TS: apps/desktop/e2e/pipeline-flows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| every file below the folder is uploaded on its own without a zip | F-UP-02, FS-08-08 | Ignored: needs uploads: B-33 (mock host) | not run | not run | not run | |
| every upload entry refuses with the message and nothing reaches the host | F-UP-39, F-UP-40, FS-08-12 | Ignored: needs the upload entries and the mock host: B-33 | not run | not run | not run | |
| file upload use name pattern renames the upload process images during file upload runs the image pipeline | F-UP-06, FS-08-09 | Ignored: needs uploads: B-33 (mock host) | not run | not run | not run | |
| never more uploads at once than upload limit the next starts as one ends | F-TASK-02, F-TASK-03, FS-07-01 | Ignored: needs uploads: B-33 (mock host) | not run | not run | not run | |
| off the clipboard picture is only uploaded on it runs the after capture tasks first | F-UP-08, FS-08-02 | Ignored: needs uploads: B-33 (mock host) | not run | not run | not run | |
| stop uploads ends a running upload as stopped and keeps the file | F-TASK-06, FS-07-02 | Ignored: needs uploads: B-33 (mock host) | not run | not run | not run | |
| the file is deleted after a successful upload and kept when the upload fails | F-PIPE-24, F-PIPE-25, F-PIPE-32, FS-06-07 | Ignored: needs uploads: B-33 (mock host) | not run | not run | not run | |
| the output file replaces the captured file as the one that is uploaded | FS-06-08 | Ignored: needs uploads: B-33 (mock host); the action itself is B-16 | not run | not run | not run | |

## recorder-setup  (Rust: apps/desktop/tests/e2e/recorder_setup.rs · card R8-09 · $TS: apps/desktop/e2e/recorder-setup.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## recording  (Rust: apps/desktop/tests/e2e/recording.rs · card R8-09 · $TS: apps/desktop/e2e/recording.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## recording-options  (Rust: apps/desktop/tests/e2e/recording_options.rs · card R8-09 · $TS: apps/desktop/e2e/recording-options.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## region-capture-annotate  (Rust: apps/desktop/tests/e2e/region_capture_annotate.rs · card R5-18 · $TS: apps/desktop/e2e/region-capture-annotate.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## runtime-settings  (Rust: apps/desktop/tests/e2e/runtime_settings.rs · card R5-21 · $TS: apps/desktop/e2e/runtime-settings.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a manual proxy entered in the settings is used by the next upload none goes direct again | FS-01-10 F-APP-14 | Ignored: needs a recorded upload request to see the proxy used: B-33 (E2E uploads) | not run | not run | not run | |
| a new tray left click action runs on the next click | FS-01-10 | Ignored: the control channel has no tray icon click: B-10 (tray and menus E2E) | not run | not run | not run | |
| disable hotkeys unregisters the workflow hotkeys and re enabling registers them again | FS-01-10 F-APP-14 | Ignored: the app does not re-register hotkeys after a DisableHotkeys edit (the saved flag changes, the registered set does not): B-9 (the `DisableHotkeys` job itself is handled since plan step B3 and toggles the registered set, but nothing writes its result to ApplicationConfig or applies an edited flag at run time) | not run | not run | not run | |
| show tray icon off hides the tray icon at once on brings it back | FS-01-10 S-SET-01 | Ignored: the control channel cannot tell whether the tray icon is shown: B-10 (tray and menus E2E) | not run | not run | not run | |

## settings-appearance  (Rust: apps/desktop/tests/e2e/settings_appearance.rs · card R5-21 · $TS: apps/desktop/e2e/settings-appearance.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| choosing a language switches every open window at once right to left languages mirror automatic follows the os | F-L10N-01 | Ignored: the language switch of open windows and the right-to-left mirroring need the translations and themes E2E: B-51 | not run | not run | not run | |
| system light dark and the accent colour restyle every window | F-THEME-01 | Ignored: restyling every window needs the themes E2E and screenshots: B-51 | not run | not run | not run | |

## settings-application  (Rust: apps/desktop/tests/e2e/settings_application.rs · card R5-21 · $TS: apps/desktop/e2e/settings-application.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a checkbox a number and a combo are saved to application config json | S-SET-01 F-UI-18 | a checkbox, a number and a combo are saved to ApplicationConfig.json | pass | not run | not run | 2026-12-04 |
| a clipboard format is added through the overlay and saved | S-SET-01 F-UI-18 | a clipboard format is added through the overlay and saved | pass | not run | not run | 2026-12-04 |
| language needs a restart the banner appears | S-SET-01 F-UI-18 | language needs a restart: the banner appears | pass | not run | not run | 2026-12-04 |
| opens from the navigation with the design s pages and general selected | S-SET-01 F-UI-18 | opens from the navigation with the design's pages and General selected | pass | not run | not run | 2026-12-04 |
| search finds the proxy page s controls | S-SET-01 F-UI-18 | Ignored: the navigation search filters page titles only, there is no control search result view: B-16 follow-up (R5-13 application settings window) | not run | not run | not run | |

## settings-application-sweep  (Rust: apps/desktop/tests/e2e/settings_application_sweep.rs · card R5-21 · $TS: apps/desktop/e2e/settings-application-sweep.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| general install dev build is shown and enabled | S-SET-01 F-UPD-04 | General ▸ Install dev build… is shown and enabled (it checks the Dev channel; not clicked: network) | pass | not run | not run | 2026-12-04 |
| page advanced | P3-32 S-SET-01 F-UI-18 | page advanced: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| page checklist | P3-32 S-SET-01 F-UI-18 | page checklist: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| page clipboard formats | P3-32 S-SET-01 F-UI-18 | page clipboard-formats: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| page general | P3-32 S-SET-01 F-UI-18 | page general: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| page history | P3-32 S-SET-01 F-UI-18 | page history: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| page integration | P3-32 S-SET-01 F-UI-18 | page integration: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| page main window | P3-32 S-SET-01 F-UI-18 | page main-window: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| page paths | P3-32 S-SET-01 F-UI-18 | page paths: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| page print | P3-32 S-SET-01 F-UI-18 | page print: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| page proxy | P3-32 S-SET-01 F-UI-18 | page proxy: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| page settings | P3-32 S-SET-01 F-UI-18 | page settings: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| page theme | P3-32 S-SET-01 F-UI-18 | page theme: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| page upload | P3-32 S-SET-01 F-UI-18 | page upload: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-04 |
| paths the personal folder previews the folder in use browse cancelled keeps it open opens both folders | S-SET-01 F-APP-06 | Ignored: needs a native folder dialog answer hook and a shell-open log (R5-13 gap): B-19 follow-up | not run | not run | not run | |
| settings export settings and history choices export is disabled with neither | S-SET-01 F-SET-14 | Settings ▸ Export…: Settings and History choices; Export is disabled with neither | pass | not run | not run | 2026-12-04 |
| the proxy password is a secret typing it never writes it to application config json | S-SET-01 F-SET-13 | the proxy password is a secret: typing it never writes it to ApplicationConfig.json | pass | not run | not run | 2026-12-04 |

## settings-fanout  (Rust: apps/desktop/tests/e2e/settings_fanout.rs · card R5-21 · $TS: apps/desktop/e2e/settings-fanout.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| settings changes rebuild the menus from the last read and coming back to the app reads the windows again | F-UI-02 S-NEW-05 PS-03 | Ignored: needs a counter of the window listings the platform helper was asked for: B-53 (performance and soak) | not run | not run | not run | |

## settings-hotkeys  (Rust: apps/desktop/tests/e2e/settings_hotkeys.rs · card R5-17 · $TS: apps/desktop/e2e/settings-hotkeys.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a duplicate hotkey marks both rows and the second fails | | | pass | not run | not run | 2026-12-04 |
| add job and record saves and registers | | | pass | not run | not run | 2026-12-04 |
| command is the win flag and escape clears | | | pass | not run | not run | 2026-12-04 |
| duplicate move and remove change the saved list | | | pass | not run | not run | 2026-12-04 |
| edit task opens the task settings | | | pass | not run | not run | 2026-12-04 |
| only edited workflows show in the tray menu | | | not run | not run | not run | |
| recording ignores presses of other hotkeys | | | pass | not run | not run | 2026-12-04 |
| the disable hotkeys workflow toggles off and on | | | not run | not run | not run | 2026-11-27 |
| the job picker disables what this mac cannot run | | | not run | not run | not run | |
| the macos defaults are registered | | | pass | not run | not run | 2026-12-04 |
| the toolbar needs a selection | | | pass | not run | not run | 2026-12-04 |
| the tray disables and the banner enables | | | not run | not run | not run | |

## settings-lifecycle  (Rust: apps/desktop/tests/e2e/settings_lifecycle.rs · card R5-16 · $TS: apps/desktop/e2e/settings-lifecycle.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| fs 02 08 f set 01 f set 08 f hk 07 checkprereleaseupdates becomes updatechannel prerelease fs 02 11 hotkeyrepeatlimit 50 loads as 200 the save stamps the version | FS-02-08 F-SET-01 F-SET-08 F-HK-07 | CheckPreReleaseUpdates becomes UpdateChannel PreRelease; [FS-02-11] HotkeyRepeatLimit 50 loads as 200; the save stamps the version | pass | not run | not run | 2026-12-04 |
| fs 02 09 no migration updatechannel stays release fs 02 11 the repeat limit floor still applies | FS-02-09 | no migration: UpdateChannel stays Release; [FS-02-11] the repeat limit floor still applies | pass | not run | not run | 2026-12-04 |
| fs 02 13 path and device values written by windows survive the load save cycle untouched | FS-02-13 | path and device values written by Windows survive the load → save cycle untouched | pass | not run | not run | 2026-12-04 |
| fs 02 02 the wrong typed playsoundaftercapture falls back to its default alone fs 02 14 unknown values are written back | FS-02-02 | the wrong-typed PlaySoundAfterCapture falls back to its default alone; [FS-02-14] unknown values are written back | pass | not run | not run | 2026-12-04 |
| fs 02 12 the plaintext proxy password leaves the json for the secret store and is still in use | FS-02-12 | Ignored: needs a secret-store read hook: B-19 follow-up (control hook `platform.fake.secrets`) | not run | not run | not run | |
| fs 02 05 f set 03 usemachinespecificuploadersconfig uploadersconfig machine json is created from the shared file | FS-02-05 F-SET-03 | Ignored: needs the machine name of the e2e platform: B-29 | not run | not run | not run | |
| fs 02 10 f set 04 f set 02 the custom hotkeys folder is loaded and saved fs 02 04 a default using section is written as null | FS-02-10 F-SET-04 F-SET-02 | Ignored: needs the hotkey settings document written by the app: B-17 | not run | not run | not run | |
| fs 02 03 f set 10 f set 11 saves go through a temp file and keep a per save backup and one weekly backup | FS-02-03 F-SET-10 F-SET-11 | Ignored: needs the backup naming of the settings store checked end to end: B-16 follow-up | not run | not run | not run | |
| fs 02 06 f set 15 export writes the archive after a change import restores the exported file keeps the old one and asks for a restart | FS-02-06 F-SET-15 | Ignored: needs a native file dialog answer hook (R5-13 gap): B-19 follow-up | not run | not run | not run | |
| fs 02 01 f set 06 a corrupt file falls back to temp then the per save backup then the newest weekly backup then defaults | FS-02-01 F-SET-06 | a corrupt file falls back to .temp, then the per-save backup, then the newest weekly backup, then defaults | pass | not run | not run | 2026-12-04 |
| fs 02 07 f set 17 the temp folder is deleted and only the newest n backups and logs are kept | FS-02-07 F-SET-17 | Ignored: needs the start-up cleanup run on the seeded folder: B-16 follow-up | not run | not run | not run | |
| f set 16 reset settings deletes the files and loads the defaults | F-SET-16 | Reset settings deletes the files and loads the defaults | pass | not run | not run | 2026-12-04 |

## settings-secrets  (Rust: apps/desktop/tests/e2e/settings_secrets.rs · card R5-16 · $TS: apps/desktop/e2e/settings-secrets.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an unrelated change costs no encryption and no write of the secrets file a changed secret costs one encryption | F-SET-13 F-SET-19 PS-17 | Ignored: needs the secure store counters as a control hook (`platform.fake.secrets.counts`): B-19 follow-up | not run | not run | not run | |

## settings-task  (Rust: apps/desktop/tests/e2e/settings_task.rs · card R5-21 · $TS: apps/desktop/e2e/settings-task.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a workflow with overridden after capture tasks uses them when its hotkey is pressed | F-HK-02 FS-03-01 | Ignored: needs the workflow editing flow and a capture through the hotkey: B-15 (pipeline and tasks E2E) | not run | not run | not run | |
| the default task settings open from the navigation and a change is saved | S-SET-02 F-UI-19 | the default task settings open from the navigation and a change is saved | pass | not run | not run | 2026-12-04 |

## settings-task-sweep  (Rust: apps/desktop/tests/e2e/settings_task_sweep.rs · card R5-21 · $TS: apps/desktop/e2e/settings-task-sweep.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| capture preconfigured region boxes save as a rectangle the shadow options are windows only | S-SET-02 F-UI-19 | Ignored: the region editor is still the 'not available yet' placeholder: B-17 follow-up (R5-14 task settings custom editors) | not run | not run | not run | |
| notifications configure edits the toast buttons in the overlay save writes them cancel does not | S-SET-02c | Notifications ▸ Configure… edits the toast buttons in the overlay; Save writes them, Cancel does not | pass | not run | not run | 2026-12-04 |
| notifications toast options follow the toast switch browse fills a custom sound path | S-SET-02 F-UI-19 | Ignored: needs a native file dialog answer hook for Browse… (R5-14 gap): B-19 follow-up | not run | not run | not run | |
| ocr language and time zone are combos | S-SET-02 F-UI-19 | Ignored: the OCR language and time zone editors are still placeholders: B-42 (OCR languages) and B-17 follow-up | not run | not run | not run | |
| page t actions | P3-32 S-SET-02 F-UI-19 | page t-actions: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t advanced | P3-32 S-SET-02 F-UI-19 | page t-advanced: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t capture | P3-32 S-SET-02 F-UI-19 | Ignored: the ui-kit navigation selects the first leaf of a parent row, so the parent page cannot be opened: B-17 follow-up (R5-14 task settings window) | not run | not run | not run | |
| page t capture ocr | P3-32 S-SET-02 F-UI-19 | page t-capture-ocr: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t capture region | P3-32 S-SET-02 F-UI-19 | page t-capture-region: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t capture screen recorder | P3-32 S-SET-02 F-UI-19 | page t-capture-screen-recorder: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t general | P3-32 S-SET-02 F-UI-19 | Ignored: the ui-kit navigation selects the first leaf of a parent row, so the parent page cannot be opened: B-17 follow-up (R5-14 task settings window) | not run | not run | not run | |
| page t general notifications | P3-32 S-SET-02 F-UI-19 | page t-general-notifications: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t image | P3-32 S-SET-02 F-UI-19 | Ignored: the ui-kit navigation selects the first leaf of a parent row, so the parent page cannot be opened: B-17 follow-up (R5-14 task settings window) | not run | not run | not run | |
| page t image effects | P3-32 S-SET-02 F-UI-19 | page t-image-effects: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t image thumbnail | P3-32 S-SET-02 F-UI-19 | page t-image-thumbnail: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t tools | P3-32 S-SET-02 F-UI-19 | Ignored: the ui-kit navigation selects the first leaf of a parent row, so the parent page cannot be opened: B-17 follow-up (R5-14 task settings window) | not run | not run | not run | |
| page t tools image editor | P3-32 S-SET-02 F-UI-19 | page t-tools-image-editor: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t tools mouse highlighter | P3-32 S-SET-02 F-UI-19 | page t-tools-mouse-highlighter: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t upload | P3-32 S-SET-02 F-UI-19 | Ignored: the ui-kit navigation selects the first leaf of a parent row, so the parent page cannot be opened: B-17 follow-up (R5-14 task settings window) | not run | not run | not run | |
| page t upload clipboard | P3-32 S-SET-02 F-UI-19 | page t-upload-clipboard: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t upload file naming | P3-32 S-SET-02 F-UI-19 | page t-upload-file-naming: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t upload filters | P3-32 S-SET-02 F-UI-19 | page t-upload-filters: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| page t watch folders | P3-32 S-SET-02 F-UI-19 | page t-watch-folders: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-04 |
| screen recorder device combos list default first mouse highlighter options opens its page | S-SET-02 F-UI-19 | Ignored: the recorder device combos need the device catalog: B-36 (screen recorder devices) | not run | not run | not run | |

## settings-workflows  (Rust: apps/desktop/tests/e2e/settings_workflows.rs · card R5-17 · $TS: apps/desktop/e2e/settings-workflows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| add a workflow pick its job and record a hotkey | | | pass | not run | not run | 2026-12-04 |
| lists the default workflows with statuses and the toolbar state | | | pass | not run | not run | 2026-12-04 |
| reset asks for confirmation and restores the default list | | | pass | not run | not run | 2026-12-04 |

## shell-app-windows  (Rust: apps/desktop/tests/e2e/shell_app_windows.rs · card R5-20 · $TS: apps/desktop/e2e/shell-app-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| s new 02 o1 s new 02 c01 s new 02 p1 permission ffmpeg and hotkey rows open system settings opens the pane | S-NEW-02, F-NEW-02 | Settings > Checklist lists screen recording, accessibility, input monitoring (fake permissions); Open System Settings records the `x-apple.systempreferences:` ScreenCapture URL on the launcher fake (macOS only) | pass | not run | not run | 2026-12-04 |
| s shell 06 a1 every link is a named button reachable with tab | S-SHELL-06 | Every About link is a named button; Tab reaches them | pass | not run | not run | 2026-12-04 |
| s shell 06 c02 s shell 06 c04 team and links sections each link goes to its page | S-SHELL-06 | Website link reaches the launcher as a URL (skipped in `$TS`; run here because the launcher recorder exists) | pass | not run | not run | 2026-12-04 |
| s shell 06 c03 the update panel ends in one of the designed states with its text | S-SHELL-06 | The probe ends in the status line or the update link, with text (real network in the e2e build until R10) | pass | not run | not run | 2026-12-04 |
| s shell 06 o1 s shell 06 w1 s shell 06 c01 opens from the navigation brand panel with version and copyright | S-SHELL-06 | About opens from the navigation: version, commit, platform and copyright. The window is 520×420, not the `$TS` 920×540 (deviation, see handoff R5-15) | pass | not run | not run | 2026-12-04 |
| s shell 07 a1 esc on the confirmation cancels without uploading | S-SHELL-07 | Upload asks first; Esc cancels the confirmation and nothing is uploaded | pass | not run | not run | 2026-12-04 |
| s shell 07 c01 s shell 07 c02 loaded components appends the runtime versions copy all puts the whole log on the clipboard | S-SHELL-07 | Loaded components appends the build line; Copy all puts the whole log on the platform clipboard | pass | not run | not run | 2026-12-04 |
| s shell 07 c03 s shell 07 c06 open log file opens the log the startup path link reveals the app | S-SHELL-07 | Open log file opens the Logs folder; the startup path link reveals the app (launcher fake) | pass | not run | not run | 2026-12-04 |
| s shell 07 c04 s shell 07 c07 upload log asks first upload sends the log as a text task | S-SHELL-07 | Confirmation, then a text upload. Ignored: the text upload task arrives with R7-13 | not run | not run | not run | |
| s shell 07 o1 s shell 07 w1 s shell 07 c05 opens from debug show debug log new lines arrive live | S-SHELL-07 | Debug > Show debug log opens the window (800×500, not the `$TS` 850×600); new lines arrive live | pass | not run | not run | 2026-12-04 |

## shell-main-window  (Rust: apps/desktop/tests/e2e/shell_main_window.rs · card R5-20 · $TS: apps/desktop/e2e/shell-main-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| f app 20 fs 19 11 s shell 01 w1 closing hides to the tray the first time with the toast | F-APP-20, FS-19-11, S-SHELL-01 | The first close hides the window to the tray and shows the toast "ShareX is minimized to the system tray." (text read from the toast window) and clears FirstTimeMinimizeToTray; the second close hides with no toast. The hide waits (up to 3 s) for the toast window: eframe 0.37 cannot open a window while the root is hidden (bug row below) | pass | not run | not run | 2026-12-04 |
| fs 19 02 fs 19 10 s shell 03 o1 s shell 03 c01 tools opens the grid by category edit mode hides a tool and finish editing keeps it hidden | FS-19-02, FS-19-10, S-SHELL-03 | Tools flyout lists 5 categories; Edit tools gives each tool a switch (on for a shown tool, off for a hidden one); switching Ruler off and finishing hides it and saves MainMenuBuilder_Ruler in HiddenTools; switching it on shows it again. DEVIATION: the edit row is glyph + switch with the tool name, `$TS` keeps the tool button next to the switch | pass | not run | not run | 2026-12-04 |
| fs 19 02 s shell 02 c02 s shell 01 c04 with uploads disabled the upload entry is disabled not removed | FS-19-02, S-SHELL-02 | No test of its own: the fs 19 09 row checks that the Upload entry stays listed and is disabled with DisableUpload | not run | not run | not run | |
| fs 19 09 upload disabled gates upload after upload tasks destinations destination settings and custom uploader settings the rest stays enabled | FS-19-09, FS-19-02 | With DisableUpload the Upload, After upload, Destinations, Destination settings and Custom uploader settings entries are disabled but still listed; Capture, After capture, Application settings and Image history stay enabled; all enabled again when it is off | pass | not run | not run | 2026-12-04 |
| s shell 01 c01 the theme toggle switches the theme the pin toggles always on top on the native window | S-SHELL-01 | Theme toggle: label Dark to Light, ThemeOptions saved and the drawn background turns light (pixels read). BUG found in B4 and fixed: the saved theme never reached the appearance. The pin sets and clears the native window level (`window.state topmost`) | pass | not run | not run | 2026-12-04 |
| s shell 01 c05 c11 s shell 01 k01 tiles have title picture and selection ctrl and shift click select | S-SHELL-01 | Two captures give two tiles with title, no failed badge, kind image; plain click selects one, Ctrl/Cmd adds, Shift selects the range; ShowThumbnailTitle off hides the titles. The picture pixels are checked in task-grid-pictures | pass | not run | not run | 2026-12-04 |
| s shell 01 c12 s shell 01 s05 s shell 01 m25 dropping one image tile on another s vertical zone combines both into a new task | S-SHELL-01 | Tile drop combines. NOT DONE: the combine-horizontal and combine-vertical task actions have no handler (listed disabled in the tile menu, UNAVAILABLE_ACTIONS), so a drop has nothing to run (needs the image combine pipeline) | not run | not run | not run | |
| s shell 01 c13 s shell 01 s01 the empty state lists the configured hotkeys with their status | S-SHELL-01 | The empty state shows the hint text and one row per configured hotkey; every row carries the status registered or failed | pass | not run | not run | 2026-12-04 |
| s shell 01 c14 s shell 01 s04 dragging files over the window shows the drop overlay | S-SHELL-01 | Drop overlay while dragging. Ignored: channel cannot start an OS drag-enter (R5-07 follow-up) | not run | not run | not run | |
| s shell 01 k02 k15 enter copy and command shortcuts act on the selection | S-SHELL-01 | Shortcuts on the selection. Ignored: needs capture fake (R5-10), clipboard and opener fakes | not run | not run | not run | |
| s shell 01 m01 m28 the context menu of an image file lists the applicable entries in order the background menu clears | S-SHELL-01, F-TASK-25 | Right click on an image tile: the menu lists Open, Copy, Upload, Edit image, ... Clear in the `$TS` order, nested levels sit in their own columns; the background menu offers Clear. Unavailable actions (UNAVAILABLE_ACTIONS) are listed disabled | pass | not run | not run | 2026-12-04 |
| s shell 01 m29 dragging a tile starts an os file drag of its file | S-SHELL-01 | OS file drag. Ignored: needs capture fake (R5-10) and an OS drag observation | not run | not run | not run | |
| s shell 01 o1 s shell 01 w1 opens 900 720 at least 760 wide resizable titled sharex | S-SHELL-01 | Title "ShareX", content ≈892×712 (900×720 window). PARTIAL: the native min width 760 and resizability are not observable | pass | not run | not run | 2026-12-04 |
| s shell 02 c07 an after capture checkbox is saved to the default task settings | S-SHELL-02 | After capture > Pin to screen is a checkbox (off), a click saves it in DefaultTaskSettings.AfterCaptureJob and the menu shows it checked; a second click clears the flag again | pass | not run | not run | 2026-12-04 |
| s shell 02 c16 s shell 02 c18 history opens s hist 01 about opens s shell 06 | S-SHELL-02 | History and About windows open. Ignored: History not registered (R7-14); About is covered in shell-app-windows | not run | not run | not run | |
| s shell 02 o1 s shell 02 c01 c18 the navigation lists every entry submenus open with their items | S-SHELL-02, F-UI-09 | Entries in order, entry ids, Capture items, Debug submenu opens (a real pointer click opens each popup; `ui.clickId` does not) | pass | not run | not run | 2026-12-04 |
| a toast raised while the main window is hidden to the tray shows and the app keeps running | F-APP-20, FS-19-11, S-SHELL-01 | BUG FOUND in B4, NOT FIXED (not one of the 43 known failures): a toast opened while the main window is hidden to the tray ends the app (eframe 0.37 cannot create a window while the root is hidden; egui panics at context.rs:4714), so this test fails with "Timed out waiting for the toast". Affects the task-completion toasts too. Needs a design decision | pass | not run | not run | 2026-12-04 |

## shell-quick-windows  (Rust: apps/desktop/tests/e2e/shell_quick_windows.rs · card R5-20 · $TS: apps/desktop/e2e/shell-quick-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| c01 c02 a click on a button runs its job the separator entry draws a divider | S-SHELL-09 | Button runs its job; divider. Ignored: toolbar not built (R9-07) | pass | not run | not run | 2026-12-04 |
| c01 text dropped on the window is uploaded as text | S-SHELL-11 | BLOCKED: waits for R7-13 (drop window) | not run | not run | not run | |
| c02 an empty drop uploads nothing | S-SHELL-11 | BLOCKED: waits for R7-13 (drop window) | not run | not run | not run | |
| c02 c03 c04 c05 c06 add creates a named item move reorders remove deletes reset restores the defaults | S-SHELL-13 | Item add/move/remove/reset. Ignored: editor not built (R9-07) | pass | not run | not run | 2026-12-04 |
| c02 move down reorders and saves the list at once the strip follows | S-SHELL-10 | Move down saves at once. Ignored: toolbar editor not built (R9-07) | pass | not run | not run | 2026-12-04 |
| c03 c04 add offers every job in a menu and inserts the chosen one after the selection remove and delete take rows out | S-SHELL-10 | Add menu, insert, remove, delete. Ignored: toolbar editor not built (R9-07) | pass | not run | not run | 2026-12-04 |
| c03 the context menu has the lock stay on top run at start up edit and close entries | S-SHELL-09 | Context menu entries. Ignored: toolbar not built (R9-07) | pass | not run | not run | 2026-12-04 |
| c05 close closes the editor window | S-SHELL-10 | Close closes the editor. Ignored: toolbar editor not built (R9-07) | not run | not run | not run | |
| c07 the item dialog s cancel adds nothing | S-SHELL-13 | Cancel adds nothing. Ignored: editor not built (R9-07) | pass | not run | not run | 2026-12-04 |
| o1 c01 c02 lists the presets as buttons plus continue and cancel continue keeps the configured flags | S-SHELL-12 | o1/c01/c02: the menu opens with preset buttons, Continue and Cancel; Continue runs the configured flags (the file is saved); the window root id `s-shell-12` is not published by any dialog window: not verified | pass | not run | not run | 2026-12-04 |
| o1 c01 c06 lists the quick tasks reset asks first and cancel keeps the list | S-SHELL-13 | Reset asks first. Ignored: editor not built (R9-07) | pass | not run | not run | 2026-12-04 |
| o1 c01 lists one row per entry move up and move down are enabled only where they can act | S-SHELL-10 | Row per entry, move buttons enabled where they can act. Ignored: toolbar editor not built (R9-07) | pass | not run | not run | 2026-12-04 |

## shell-toast  (Rust: apps/desktop/tests/e2e/shell_toast.rs · card R5-19 · $TS: apps/desktop/e2e/shell-toast.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a left click runs the configured action close notification closes the toast | S-SHELL-08, S-COM-10, F-CAP-02, F-TASK-12 | Ignored: the toast click actions are not wired to the shell yet and the toast log fake does not exist: B-30 (windows follow-up) | not run | not run | not run | |
| ends by itself after the duration and the fade | S-SHELL-08, S-COM-10, F-CAP-02, F-TASK-12 | c02: ends by itself after the duration and the fade | pass | not run | not run | 2026-12-04 |
| shows the title and text of the tip under both the toast and its alias root | S-SHELL-08, S-COM-10, F-CAP-02, F-TASK-12 | Ignored: the toast viewport exposes no widget tree to the control channel: B-30 (windows follow-up) must make it inspectable | not run | not run | not run | 2026-11-27 |
| while the pointer is over the toast the timer is paused leaving restarts it | S-SHELL-08, S-COM-10, F-CAP-02, F-TASK-12 | Ignored: the toast's own hover cannot be addressed over the control channel yet: B-30 (windows follow-up) must add a toast pointer hook | not run | not run | not run | |

## shell-toolbar-drop  (Rust: apps/desktop/tests/e2e/shell_toolbar_drop.rs · card R5-20 · $TS: apps/desktop/e2e/shell-toolbar-drop.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| is placed by dropsize dropoffset and dropalignment uses dropopacity and closes with escape | F-UI-16, FS-19-06 | BLOCKED: waits for R7-13 (drop window) | not run | not run | not run | |
| opens the strip when actionstoolbarrunatstartup is on and stays closed when it is off | F-APP-13 | Strip opens at start-up per the setting. Ignored: toolbar not built (R9-07) | not run | not run | not run | |
| remembers the position after a move unless the position is locked the editor shows the job list | F-UI-15, FS-19-05 | Position memory and lock. Ignored: toolbar not built (R9-07) | not run | not run | not run | |
| shows one button per job and a separator the right click menu locks keeps on top and sets the startup option | F-UI-15, FS-19-05 | Buttons, separator, context menu. Ignored: toolbar not built (R9-07) | not run | not run | not run | |

## shell-tray-menu  (Rust: apps/desktop/tests/e2e/shell_tray_menu.rs · card R5-20 · $TS: apps/desktop/e2e/shell-tray-menu.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| f ui 12 fs 19 08 f task 09 fs 07 06 s shell 04 c01 s shell 04 s02 the icon shows with tooltip sharex the white variant follows the setting progress shows while a task runs | F-UI-12, F-TASK-09, S-SHELL-04 | Icon shown with tooltip ShareX; UseWhiteShareXIcon switches the white variant; a slow upload makes the icon carry a progress percent and the window title shows it (ShareX - N%), both gone when it ends | pass | not run | not run | 2026-12-04 |
| f ui 13 s shell 04 c02 left click runs trayleftclickaction middle click traymiddleclickaction | F-UI-13, S-SHELL-04 | Same actions as `$TS`: TrayLeftClickAction OpenScreenshotsFolder (no double-click action) runs at once and opens the screenshots folder through the launcher (shell log `path`): the default folder below the personal folder; a custom `CustomScreenshotsPath` when set; today's sub-folder (SaveImageSubFolderPattern) once it exists. TrayMiddleClickAction OpenHistory opens the history window (root `s-hist-01`). Found in B4: OpenScreenshotsFolder had no handler (fixed in the tasks feature) and the history window did not publish its root id (fixed) | pass | not run | not run | 2026-12-04 |
| f ui 14 f ui 02 f ui 03 f ui 06 f hk 11 s shell 04 o1 s shell 04 n1 s shell 04 m01 m21 the tray menu lists every entry of the design in order | F-UI-14, S-SHELL-04 | Top-level order incl. Recent items and the Capture/delay/Upload/Tools submenus via `tray.menu` (Show cursor marked, delay shown). PARTIAL: no separators, wording differs, no monitor names | pass | not run | not run | 2026-12-04 |
| fs 19 02 s shell 04 s01 with uploads disabled the upload entries are disabled not removed | FS-19-02, S-SHELL-04 | With DisableUpload the tray upload rows are disabled but still listed | pass | not run | not run | 2026-12-04 |
| s new 05 c01 a dock icon click activate shows the hidden main window | S-NEW-05 | Activate shows the window. Ignored: channel cannot send an activate event (R5-09 follow-up) | not run | not run | not run | |
| s new 05 m01 s new 05 m07 about sharex opens the about window help items open the web pages | S-NEW-05 | macOS app menu About/Help. Ignored: menu model not installed on NSMenu (R5-09 follow-up), About R5-15 | not run | not run | not run | |
| s new 05 m08 the dock menu offers the quick commands open history opens the history window | S-NEW-05 | Dock menu. Ignored: model only, not installed on the Dock (R5-09 follow-up) | not run | not run | not run | |
| s new 05 o1 s new 05 m01 m07 s new 05 n1 the menu bar has sharex file edit capture tools window and help | S-NEW-05 | macOS menu bar. Ignored: model only, not installed on the NSMenu (R5-09 follow-up) | not run | not run | not run | |
| s shell 04 m08 m16 s shell 04 m19 s shell 04 m20 commands open their windows the folder and the toolbar | S-SHELL-04 | Tray commands open windows. Ignored: windows not registered (R5-13, R5-14, R7-14, R9-07) | not run | not run | not run | |
| s shell 04 m11 s shell 04 s03 disable hotkeys turns into enable hotkeys and back | S-SHELL-04 | Label toggles. Ignored: no intent, tray not rebuilt on hotkey state change (B-18) | not run | not run | not run | |
| s shell 04 m18 recent items lists the last task with copy and open | S-SHELL-04, FS-16-07 | Recent items is disabled with no task, then lists the last task by file name with Copy and Open; Open launches the file and Copy puts its path on the clipboard | pass | not run | not run | 2026-12-04 |
| s shell 04 m21 show sharex keeps the main window reachable | S-SHELL-04 | ADDITION (not a `$TS` case wording): `tray.pick show-sharex` keeps the main window drawn; tests the `tray.pick` hook | pass | not run | not run | 2026-12-04 |
| s shell 04 p1 showtray off removes the icon the main window stays reachable | S-SHELL-04 | ShowTray off hides the tray icon (`tray.state shown` false) and the main window stays reachable | pass | not run | not run | 2026-12-04 |
| f ui 06 s shell 04 m05 m07 a checkbox and a destination radio change the default task settings | F-UI-06, S-SHELL-04 | Choosing a tray after-capture checkbox and a destination radio writes the default task settings | pass | not run | not run | 2026-12-04 |
| closing hides the main window to the tray and a double click on the icon shows it again | F-UI-13, F-APP-20, FS-19-11, S-SHELL-01 | The close button hides the window to the tray; a double click on the icon runs TrayLeftDoubleClickAction (OpenMainWindow) and shows it again | pass | not run | not run | 2026-12-04 |

## smoke  (Rust: apps/desktop/tests/e2e/smoke.rs · card R5-16 · $TS: apps/desktop/e2e/smoke.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| starts with an empty personal folder and shows the main window | F-APP-01 FS-01-01 | launch: starts with an empty personal folder and shows the main window (tray menu and default hotkeys: B-18) | pass | not run | not run | 2026-12-04 |
| printscreen on one display saves the exact pixels of the fixture | F-CAP-01 FS-05-01 | Ignored: needs the display fake (SHAREX_E2E_FAKE_CAPTURE, R5-13) and the capture pipeline | not run | not run | not run | |
| two displays with different scale factors are stitched into one virtual screen | F-CAP-01 FS-05-01 | Ignored: needs the display fake (SHAREX_E2E_FAKE_CAPTURE, R5-13) and the capture pipeline | not run | not run | not run | |
| a drag on the overlay saves exactly the selected rectangle and the rectangle is remembered | F-RGN-02 FS-05-03 | Ignored: needs the region overlay (B-24) and the display fake | not run | not run | not run | |
| escape cancels the capture no task no file | F-RGN-02 FS-05-03 | Ignored: needs the region overlay (B-24) and the display fake | not run | not run | not run | |
| pressing a registered accelerator runs its workflow | F-HK-03 | Ignored: needs the default hotkeys wired to workflows (B-18) and the press_accelerator helper | not run | not run | not run | |

## startup-features  (Rust: apps/desktop/tests/e2e/startup_features.rs · card R5-16 · $TS: apps/desktop/e2e/startup-features.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| autoactivate starts the highlighting with sharex one overlay per display without it nothing starts | F-APP-12 | Ignored: needs the mouse highlighter overlay: B-44 | not run | not run | not run | |
| an unwritable settings folder shows the failed to save settings toast with the antivirus folder access hint | F-APP-22 | Ignored: needs the toast tree of a settings save failure (hint `antivirus-or-folder-access`): B-30 | not run | not run | not run | |

## system-tools  (Rust: apps/desktop/tests/e2e/system_tools.rs · card R9-13 · $TS: apps/desktop/e2e/system-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## task-actions  (Rust: apps/desktop/tests/e2e/task_actions.rs · card R5-19 · $TS: apps/desktop/e2e/task-actions.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| f task 25 open each url variant the file its folder and the thumbnail file | F-TASK-25 | Open > each URL variant, the file, its folder and the thumbnail file | pass | not run | not run | 2026-12-04 |
| f task 25 enter opens the shortened link first | F-TASK-25 | Enter opens the shortened link first (default open) | pass | not run | not run | 2026-12-04 |
| f task 26 copy the urls the file names and the dimensions | F-TASK-26 | Copy > the URLs, the file names and the dimensions | pass | not run | not run | 2026-12-04 |
| f task 26 copy folder puts the folder of the file on the clipboard | F-TASK-26 | Copy > Folder puts the folder of the file on the clipboard (the last entry of the Copy submenu, which is taller than the 720 px window: the submenu scrolls and the test turns the wheel until the entry is inside the window) | pass | not run | not run | 2026-12-04 |
| f task 26 copy html forum and markdown forms of the link the image and the linked image | F-TASK-26 | Copy > HTML, forum and Markdown forms of the link, the image and the linked image | pass | not run | not run | 2026-12-04 |
| f task 26 the copy shortcut copies the shortened link | F-TASK-26 | the copy shortcut copies the shortened link (default copy) | pass | not run | not run | 2026-12-04 |
| fs 16 05 copying with several tasks selected joins one line per task | FS-16-05 | copying with several tasks selected joins one line per task | pass | not run | not run | 2026-12-04 |
| fs 16 04 each thumbnail click action acts on a click of the tile | FS-16-04 | each ThumbnailClickAction acts on a click of the tile (OpenURL, OpenFile, OpenFolder, EditImage). Not ported: the last `$TS` step, ThumbnailClickAction Default opens the viewer on a click (the Rust window keeps the original's rule, Default only selects on a click and opens on a double click, pinned by main_window.rs; the `$TS` step contradicts it) | pass | not run | not run | 2026-12-04 |
| fs 16 04 select only selects no window and no shell call | FS-16-04 | Select only selects: no window and no shell call | pass | not run | not run | 2026-12-04 |
| fs 16 04 show most recent task first puts the newest tile first | FS-16-04 | ShowMostRecentTaskFirst puts the newest tile first | pass | not run | not run | 2026-12-04 |

## task-completion  (Rust: apps/desktop/tests/e2e/task_completion.rs · card R5-19 · $TS: apps/desktop/e2e/task-completion.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| f task 04 a completed upload is appended to the history with its link | F-TASK-04, FS-07-03 | a completed upload is appended to the history with its link | pass | not run | not run | 2026-12-04 |
| f task 04 history save tasks off keeps the task out of the history | F-TASK-04 | HistorySaveTasks off keeps the task out of the history | pass | not run | not run | 2026-12-04 |
| f task 04 history check url skips a task that has no link | F-TASK-04 | HistoryCheckURL skips a task that has no link | pass | not run | not run | 2026-12-04 |
| fs 07 03 a failed upload shows an error toast with the first error and plays the error sound | FS-07-03, F-TASK-10 | a failed upload shows an error toast with the first error and plays the error sound | pass | not run | not run | 2026-12-04 |
| f task 05 recent tasks max count caps the list newest first by default | F-TASK-05 | RecentTasksMaxCount caps the list, newest first by default | pass | not run | not run | 2026-12-04 |
| fs 16 07 recent tasks tray menu most recent first off lists the oldest first | FS-16-07 | RecentTasksTrayMenuMostRecentFirst off lists the oldest first | pass | not run | not run | 2026-12-04 |
| fs 16 07 recent tasks save decides whether the list is kept in application config | FS-16-07, F-TASK-05 | RecentTasksSave decides whether the list is kept in ApplicationConfig.json | pass | not run | not run | 2026-12-04 |
| f task 08 the settings are saved once after a task only when save settings after task completed is on | F-TASK-08, FS-07-05 | the settings are saved once after a task, and only when SaveSettingsAfterTaskCompleted is on | pass | not run | not run | 2026-12-04 |
| f task 10 the task completed sound plays after an upload and play sound after upload off silences it | F-TASK-10, FS-07-08 | the task-completed sound plays after an upload, and PlaySoundAfterUpload off silences it | pass | not run | not run | 2026-12-04 |
| f task 10 a custom file replaces the built in sound | F-TASK-10 | a custom file replaces the built-in sound | pass | not run | not run | 2026-12-04 |
| fs 07 08 the error sound is gated by play sound after upload | FS-07-08 | the error sound is gated by PlaySoundAfterUpload | pass | not run | not run | 2026-12-04 |

## task-drop-remove  (Rust: apps/desktop/tests/e2e/task_drop_remove.rs · card R5-19 · $TS: apps/desktop/e2e/task-drop-remove.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a task is working with its status text in the tile tooltip then completed | F-TASK-01 | Ignored: needs a held upload: B-33 (mock host) | not run | not run | not run | |
| delete on a working tile stops its upload and takes it off the list | FS-07-10 | Ignored: needs a running upload: B-33 (mock host) | not run | not run | not run | |
| dropped text uploads as text and a dropped picture goes through the image pipeline | F-UP-19 | Ignored: the OS drop cannot be driven over the control channel yet: R7-13; uploads: B-33 | not run | not run | not run | |

## task-grid-pictures  (Rust: apps/desktop/tests/e2e/task_grid_pictures.rs · card R5-19 · $TS: apps/desktop/e2e/task-grid-pictures.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| five hundred tasks only the tiles near the screen ask for their picture | F-TASK-28, F-UI-08, PS-19 | Ignored: the task grid has no thumbnail loading yet and no way to seed 500 tasks: B-34 (history/grid follow-up) | not run | not run | not run | |

## task-tiles  (Rust: apps/desktop/tests/e2e/task_tiles.rs · card R5-19 · $TS: apps/desktop/e2e/task-tiles.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a capture that saves a file draws its tile from the file scaled by the scaler | F-TASK-28, F-UI-08, PS-01, PS-02 | Ignored: the tile picture and the scaler counters are not exposed yet: B-34 (grid follow-up) | not run | not run | not run | |
| a copy only capture shows a 320 x 180 tile made in the imaging process | F-TASK-28, F-UI-08, PS-01, PS-02 | Ignored: the tile picture and the imaging-process counters are not exposed yet: B-34 (grid follow-up) | not run | not run | not run | |
| an editor cancelled capture keeps its tile | F-TASK-28, F-UI-08, PS-01, PS-02 | Ignored: the editor window is not built yet: B-22; the tile picture: B-34 | not run | not run | not run | |

## task-toast-actions  (Rust: apps/desktop/tests/e2e/task_toast_actions.rs · card R5-19 · $TS: apps/desktop/e2e/task-toast-actions.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| f task 07 the toast text is balloon tip content format applied to the result | F-TASK-07, FS-07-09 | the toast text is BalloonTipContentFormat applied to the result | pass | not run | not run | 2026-12-04 |
| f task 11 an informational tip is a toast with the default title | F-TASK-11 | an informational tip is a toast with the default title | pass | not run | not run | 2026-12-04 |
| f task 13 close notification closes the toast | F-TASK-13, FS-16-01 | CloseNotification closes the toast | pass | not run | not run | 2026-12-04 |
| f task 14 annotate image opens the file in the editor | F-TASK-14, FS-16-01 | AnnotateImage opens the file in the editor | pass | not run | not run | 2026-12-04 |
| f task 15 copy image to clipboard puts the picture on the clipboard | F-TASK-15, FS-16-01 | CopyImageToClipboard puts the picture on the clipboard | pass | not run | not run | 2026-12-04 |
| f task 16 copy file puts the file on the clipboard | F-TASK-16, FS-16-01 | CopyFile puts the file on the clipboard | pass | not run | not run | 2026-12-04 |
| f task 17 copy file path copies the path as text | F-TASK-17, FS-16-01 | CopyFilePath copies the path as text | pass | not run | not run | 2026-12-04 |
| f task 18 copy url copies the link | F-TASK-18, FS-16-01 | CopyUrl copies the link | pass | not run | not run | 2026-12-04 |
| f task 19 open file opens the file with the system | F-TASK-19, FS-16-01 | OpenFile opens the file with the system | pass | not run | not run | 2026-12-04 |
| f task 20 open folder reveals the file in its folder | F-TASK-20, FS-16-01 | OpenFolder reveals the file in its folder | pass | not run | not run | 2026-12-04 |
| f task 21 open url opens the link in the browser | F-TASK-21, FS-16-01 | OpenUrl opens the link in the browser | pass | not run | not run | 2026-12-04 |
| f task 22 upload queues a new upload task for the file | F-TASK-22, FS-16-01 | Upload queues a new upload task for the file | pass | not run | not run | 2026-12-04 |
| f task 23 pin to screen opens a pin window with the picture | F-TASK-23, FS-16-01 | PinToScreen opens a pin window with the picture | pass | not run | not run | 2026-12-04 |
| f task 24 delete file asks first and deletes the file when confirmed | F-TASK-24, FS-16-01 | DeleteFile asks first (the confirmation dialog) and deletes the file when Yes is pressed | pass | not run | not run | 2026-12-04 |
| fs 16 02 a second toast replaces the first and its buttons show on hover | FS-16-02, F-TASK-12 | a second toast replaces the first and its buttons show on hover | pass | not run | not run | 2026-12-04 |
| fs 16 03 a text only tip offers only close | FS-16-03, F-TASK-12 | a text-only tip offers no file buttons | pass | not run | not run | 2026-12-04 |
| fs 16 03 a non image file offers no image actions | FS-16-03, F-TASK-12 | a non-image file offers no image actions | pass | not run | not run | 2026-12-04 |
| fs 16 04 the default buttons fit inside the toast window | FS-16-03, F-TASK-12 | the four default buttons are all inside the 320 px toast window (they share its width), so each one can be pressed | pass | not run | not run | 2026-12-04 |
| fs 16 01 toast window auto hide closes the toast when a new capture starts | FS-16-01 | ToastWindowAutoHide closes the toast when a new capture starts | pass | not run | not run | 2026-12-04 |
| f task 24 no keeps the file | F-TASK-24, FS-16-01 | DeleteFile asks first and No keeps the file | pass | not run | not run | 2026-12-04 |

## tool-windows  (Rust: apps/desktop/tests/e2e/tool_windows.rs · card R9-13 · $TS: apps/desktop/e2e/tool-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## tools-background-remover  (Rust: apps/desktop/tests/e2e/tools_background_remover.rs · card R9-13 · $TS: apps/desktop/e2e/tools-background-remover.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## tools-data  (Rust: apps/desktop/tests/e2e/tools_data.rs · card R9-13 · $TS: apps/desktop/e2e/tools-data.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## tools-scenarios  (Rust: apps/desktop/tests/e2e/tools_scenarios.rs · card R9-13 · $TS: apps/desktop/e2e/tools-scenarios.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## tools-video  (Rust: apps/desktop/tests/e2e/tools_video.rs · card R8-10 · $TS: apps/desktop/e2e/tools-video.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## update-flow  (Rust: apps/desktop/tests/e2e/update_flow.rs · card R9-14 · $TS: apps/desktop/e2e/update-flow.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## update-real-updater  (Rust: apps/desktop/tests/e2e/update_real_updater.rs · card R9-14 · $TS: apps/desktop/e2e/update-real-updater.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## upload-after-flags  (Rust: apps/desktop/tests/e2e/upload_after_flags.rs · card R7-16 · $TS: apps/desktop/e2e/upload-after-flags.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## upload-entries  (Rust: apps/desktop/tests/e2e/upload_entries.rs · card R7-16 · $TS: apps/desktop/e2e/upload-entries.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## upload-entry-windows  (Rust: apps/desktop/tests/e2e/upload_entry_windows.rs · card R7-16 · $TS: apps/desktop/e2e/upload-entry-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## uploads  (Rust: apps/desktop/tests/e2e/uploads.rs · card R7-16 · $TS: apps/desktop/e2e/uploads.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a capture uploads and the url reaches clipboard and history | | | pass | not run | not run | 2026-12-04 |
| a failing upload keeps the file and copies nothing | | | pass | not run | not run | 2026-12-04 |
| the clipboard upload window previews the clipboard text | | | pass | not run | not run | 2026-12-04 |
| the response window shows the host answer of a finished upload | | | pass | not run | not run | 2026-12-04 |
| the shorten url window opens when the clipboard holds no url | | | pass | not run | not run | 2026-12-04 |
| the text upload job without text opens the text window | | | pass | not run | not run | 2026-12-04 |
| the url upload job without a url opens the url window | | | pass | not run | not run | 2026-12-04 |
| upload in the clipboard window sends the text | | | pass | not run | not run | 2026-12-04 |

## visual-capture  (Rust: apps/desktop/tests/e2e/visual_capture.rs · card R5-18 · $TS: apps/desktop/e2e/visual-capture.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| s cap 01 region capture overlay | | | pass | not run | not run | 2026-12-04 |

## visual-common  (Rust: apps/desktop/tests/e2e/visual_common.rs · card R5-16 · $TS: apps/desktop/e2e/visual-common.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| s com 01 message box | D20 | Ignored: needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52 | not run | not run | not run | |
| s com 02 input box | D20 | Ignored: needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52 | not run | not run | not run | |
| s com 03 output box | D20 | Ignored: needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52 | not run | not run | not run | |
| s com 04 error window | D20 | Ignored: needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52 | not run | not run | not run | |
| s com 05 select box | D20 | Ignored: needs a prompt hook (`ui.askPrompt`) and the baseline images: B-52 | not run | not run | not run | |
| s new 06 ffmpeg missing prompt | D20 | Ignored: needs the FFmpeg missing prompt hook and the baseline images: B-52 | not run | not run | not run | |
| s com 06 color picker | D20 | Ignored: needs the colour picker window (B-44) and the baseline images (B-52) | not run | not run | not run | |
| s com 07 print options | D20 | Ignored: needs the print options window (B-48), the editor (B-22) and the baseline images (B-52) | not run | not run | not run | |
| s com 08 update available | D20 | Ignored: needs the update window (B-51) and the baseline images (B-52) | not run | not run | not run | |
| s new 01 s new 02 onboarding and checklist page | D20 | Ignored: needs the start-up onboarding (R5-15 gap) and the baseline images: B-52 | not run | not run | not run | |

## visual-destinations  (Rust: apps/desktop/tests/e2e/visual_destinations.rs · card R7-16 · $TS: apps/desktop/e2e/visual-destinations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## visual-editor  (Rust: apps/desktop/tests/e2e/visual_editor.rs · card R6-07 · $TS: apps/desktop/e2e/visual-editor.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| s ed 01 editor with a rectangle s ed 04 exit confirmation | | | fail | not run | not run | 2026-12-04 |
| s ed 02 start screen and s ed 03 new image | | | fail | not run | not run | 2026-12-04 |
| s ed 05 insert image and s ed 06 emoji picker | | | not run | not run | not run | |
| s ed 07 effect parameter dialog | | | fail | not run | not run | 2026-12-04 |
| s ed 08 toolbar customization | | | fail | not run | not run | 2026-12-04 |
| the image viewer on a grey picture | | | not run | not run | not run | |
| the startup window a pinned picture and its options | | | not run | not run | not run | |
| the window with one effect the packager and the clear confirmation | | | not run | not run | not run | |
| s ed 05 insert image s ed 06 emoji picker | | | fail | not run | not run | 2026-12-04 |
| s fx 01 the window s fx 02 the packager s fx 03 the clear confirmation | | | fail | not run | not run | 2026-12-04 |
| s pin 01 startup s pin 02 pinned picture s pin 03 options | | | fail | not run | not run | 2026-12-04 |
| s view 01 the image viewer on a grey picture | | | fail | not run | not run | 2026-12-04 |

## visual-history  (Rust: apps/desktop/tests/e2e/visual_history.rs · card R7-17 · $TS: apps/desktop/e2e/visual-history.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## visual-pipeline  (Rust: apps/desktop/tests/e2e/visual_pipeline.rs · card R5-19 · $TS: apps/desktop/e2e/visual-pipeline.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| s pipe 01 after capture window | D20, S-PIPE-01 | Ignored: visual baseline of visual-pipeline; the window opens now (plan B1) but no baseline is made in B1 | not run | not run | not run | |
| s pipe 02 before upload window | D20, S-PIPE-02 | Ignored: the pipeline does not ask the before-upload question yet and needs uploads: B-14 follow-up, B-33 | not run | not run | not run | |
| s pipe 03 after upload window | D20, S-PIPE-03 | Ignored: needs a finished upload: B-33 (mock host) | not run | not run | not run | |
| s pipe 04 file exists window | D20, S-PIPE-04 | Ignored: `ui.screenshot` of a child viewport times out (the read-back never arrives for the dialog window): B-30 (windows follow-up) must make dialog windows capturable | not run | not run | not run | 2026-11-27 |
| s pipe 05 large file warning | D20, S-PIPE-05 | Ignored: the pipeline does not ask the large-file question yet: B-14 follow-up | not run | not run | not run | |
| s pipe 06 multi file upload confirmation | D20, S-PIPE-06 | Ignored: the pipeline does not ask the multi-file question yet and needs uploads: B-14 follow-up, B-33 | not run | not run | not run | |
| s upl 01 clipboard upload window | D20, S-UPL-01 | Ignored: the upload windows are not built yet: B-30 (windows follow-up) and B-33 | not run | not run | not run | |
| s upl 02 url upload window | D20, S-UPL-02 | Ignored: the upload windows are not built yet: B-30 (windows follow-up) and B-33 | not run | not run | not run | |
| s upl 03 shorten url window | D20, S-UPL-03 | Ignored: the upload windows are not built yet: B-30 (windows follow-up) and B-33 | not run | not run | not run | |
| s upl 04 text upload window | D20, S-UPL-04 | Ignored: the upload windows are not built yet: B-30 (windows follow-up) and B-33 | not run | not run | not run | |

## visual-settings  (Rust: apps/desktop/tests/e2e/visual_settings.rs · card R5-21 · $TS: apps/desktop/e2e/visual-settings.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| action editor | P3-32 D20 S-SET-02a | Ignored: the settings baselines are produced by the visual comparison sheet: B-52 | not run | not run | not run | |
| application settings every page | P3-32 D20 S-SET-01 | Ignored: the settings baselines are produced by the visual comparison sheet: B-52 | not run | not run | not run | |
| clipboard format editor overlay | P3-32 D20 S-SET-01a | Ignored: the settings baselines are produced by the visual comparison sheet: B-52 | not run | not run | not run | |
| default task settings general page | P3-32 D20 S-SET-02 | Ignored: the settings baselines are produced by the visual comparison sheet: B-52 | not run | not run | not run | |
| hotkey settings with the macos defaults | P3-32 D20 S-SET-03 | Ignored: the settings baselines are produced by the visual comparison sheet: B-52 | not run | not run | not run | |
| image editor toolbar editor | P3-32 D20 S-SET-02d | Ignored: the settings baselines are produced by the visual comparison sheet: B-52 | not run | not run | not run | |
| notification buttons editor | P3-32 D20 S-SET-02c | Ignored: the settings baselines are produced by the visual comparison sheet: B-52 | not run | not run | not run | |
| task settings of a workflow every page | P3-32 D20 S-SET-02 | Ignored: the settings baselines are produced by the visual comparison sheet: B-52 | not run | not run | not run | |
| watch folder editor | P3-32 D20 S-SET-02b | Ignored: the settings baselines are produced by the visual comparison sheet: B-52 | not run | not run | not run | |

## visual-shell  (Rust: apps/desktop/tests/e2e/visual_shell.rs · card R5-20 · $TS: apps/desktop/e2e/visual-shell.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| s shell 01 main window with its hotkey empty state | D20, S-SHELL-01 | Screenshot equals the dark baseline (light waits for theme follow-setting) | pass | not run | not run | 2026-12-04 |
| s shell 01a main window with thumbnails | D20, S-SHELL-01a | Ignored: needs capture fake (R5-10) | not run | not run | not run | |
| s shell 02 navigation rail | D20, S-SHELL-02 | Screenshot equals the dark baseline | pass | not run | not run | 2026-12-04 |
| s shell 03 tools flyout | D20, S-SHELL-03 | Screenshot with the Tools grid open equals the dark baseline | pass | not run | not run | 2026-12-04 |
| s shell 05 start screen | D20, S-SHELL-05 | Ignored: baseline not recorded; the window is covered by unit tests (R5-15) | not run | not run | not run | |
| s shell 06 about | D20, S-SHELL-06 | Ignored: About baseline not recorded (R5-15) | not run | not run | not run | |
| s shell 07 debug log | D20, S-SHELL-07 | Ignored: debug log baseline not recorded (R5-15) | not run | not run | not run | |
| s shell 08 s com 10 toast notification | D20, S-SHELL-08, S-COM-10 | Ignored: toast window not built (R5-12) | not run | not run | not run | |
| s shell 09 actions toolbar | D20, S-SHELL-09 | Ignored: toolbar not built (R9-07) | not run | not run | not run | |
| s shell 10 actions toolbar editor | D20, S-SHELL-10 | Ignored: toolbar editor not built (R9-07) | not run | not run | not run | |
| s shell 11 drop window | D20, S-SHELL-11 | BLOCKED: waits for R7-13 (drop window) | not run | not run | not run | |
| s shell 12 quick task menu | D20, S-SHELL-12 | Ignored: visual baseline of visual-shell; the menu opens now (plan B1) but no baseline is made in B1 | not run | not run | not run | |
| s shell 13 quick task menu editor | D20, S-SHELL-13 | Ignored: editor not built (R9-07) | not run | not run | not run | |

## visual-tools  (Rust: apps/desktop/tests/e2e/visual_tools.rs · card R9-13 · $TS: apps/desktop/e2e/visual-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## visual-w3-tools-b  (Rust: apps/desktop/tests/e2e/visual_w3_tools_b.rs · card R9-13 · $TS: apps/desktop/e2e/visual-w3-tools-b.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-int-capture  (Rust: apps/desktop/tests/e2e/w3_int_capture.rs · card R5-18 · $TS: apps/desktop/e2e/w3-int-capture.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-int-hotkeys  (Rust: apps/desktop/tests/e2e/w3_int_hotkeys.rs · card R5-17 · $TS: apps/desktop/e2e/w3-int-hotkeys.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a failed prtsc on windows names the snipping tool | | | not run | not run | not run | |
| disable on fullscreen ignores hotkeys in front of a fullscreen app | | | not run | not run | not run | |

## w3-int-integration  (Rust: apps/desktop/tests/e2e/w3_int_integration.rs · card R9-14 · $TS: apps/desktop/e2e/w3-int-integration.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-int-launch  (Rust: apps/desktop/tests/e2e/w3_int_launch.rs · card R5-16 · $TS: apps/desktop/e2e/w3-int-launch.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| run once the reload ends exactly once and are dropped when it takes longer than 5 s | FS-18-09 | Ignored: needs a launch router pause / resume control hook and the forwarded `-PrintScreen` job: B-51 | not run | not run | not run | |

## w3-int-settings  (Rust: apps/desktop/tests/e2e/w3_int_settings.rs · card R5-21 · $TS: apps/desktop/e2e/w3-int-settings.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an encrypted secret that cannot be decrypted here is blanked listed to re enter and not saved | F-SET-19 | Ignored: needs a native file dialog answer hook for the import wizard (R5-13 gap): B-19 follow-up | not run | not run | not run | |

## w3-mac-frozen-tools  (Rust: apps/desktop/tests/e2e/w3_mac_frozen_tools.rs · card R9-13 · $TS: apps/desktop/e2e/w3-mac-frozen-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-mac-integration  (Rust: apps/desktop/tests/e2e/w3_mac_integration.rs · card R9-14 · $TS: apps/desktop/e2e/w3-mac-integration.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-mac-jobs  (Rust: apps/desktop/tests/e2e/w3_mac_jobs.rs · card R5-17 · $TS: apps/desktop/e2e/w3-mac-jobs.test.ts)

One app per job (see the file's header). "Ignored" rows have no Rust test: the job has no observable effect in the Rust app yet, or the check needs a fake that does not exist; each reason is a finding of the port.

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the table covers every job but none | MAC-39 | The ported jobs and the not-ported ones together are exactly the 81 jobs of the catalog (the `$TS` table of 81 entries) | pass | not run | not run | 2026-12-04 |
| file upload | MAC-39 | FileUpload: The run carries the fixture picture (the shell's dialog answer); the upload task completes and the mock host got one upload | pass | not run | not run | 2026-12-04 |
| folder upload | MAC-39 | FolderUpload: The run carries the fixture folder; its file's upload task completes and the mock host got one upload | pass | not run | not run | 2026-12-04 |
| clipboard upload | MAC-39 | ClipboardUpload: The clipboard holds text; the text upload task completes against the mock host | pass | not run | not run | 2026-12-04 |
| clipboard upload with content viewer | MAC-39 | ClipboardUploadWithContentViewer: The `clipboard-upload` window draws (the `$TS` `dialog`) | pass | not run | not run | 2026-12-04 |
| upload text | MAC-39 | UploadText: The `text-upload` window draws (the `$TS` `dialog`) | pass | not run | not run | 2026-12-04 |
| upload url | MAC-39 | UploadURL: The `url-upload` window draws (the `$TS` `dialog`) | pass | not run | not run | 2026-12-04 |
| drag drop upload | MAC-39 | Ignored: DragDropUpload: opens no drop window: the job is the file upload, which needs a file the shell picks | not run | not run | not run | |
| shorten url | MAC-39 | ShortenURL: The `url-upload` window draws (the `$TS` `dialog`) | pass | not run | not run | 2026-12-04 |
| stop uploads | MAC-39 | StopUploads: An upload held 15 s by the mock host is running; the job stops it: the task ends cancelled, never completed, within 5 s of firing the job (measured about 0.1 s; before the upload engine handed the task's stop token to the HTTP client it ended 15.07 s after the stop, when the host answered) | pass | not run | not run | 2026-12-04 |
| print screen | MAC-39 | PrintScreen: Full-screen capture saved: a task completes and one picture is on disk | pass | not run | not run | 2026-12-04 |
| active window | MAC-39 | Ignored: ActiveWindow: the fake capture cannot capture a window: the capture ends with error.capture | not run | not run | not run | |
| custom window | MAC-39 | Ignored: CustomWindow: the fake capture cannot capture a window: the capture ends with error.capture | not run | not run | not run | |
| active monitor | MAC-39 | ActiveMonitor: Capture of the active monitor saved: a task completes and one picture is on disk | pass | not run | not run | 2026-12-04 |
| rectangle region | MAC-39 | RectangleRegion: The region overlay shows; Escape cancels it and no task starts | pass | not run | not run | 2026-12-04 |
| custom region | MAC-39 | CustomRegion: Capture of the configured custom region saved: a task completes and one picture is on disk | pass | not run | not run | 2026-12-04 |
| last region | MAC-39 | LastRegion: The region overlay shows; Escape cancels it and no task starts | pass | not run | not run | 2026-12-04 |
| scrolling capture | MAC-39 | ScrollingCapture: The `scrolling-capture` window draws | pass | not run | not run | 2026-12-04 |
| auto capture | MAC-39 | AutoCapture: The `auto-capture` window draws | pass | not run | not run | 2026-12-04 |
| start auto capture | MAC-39 | StartAutoCapture: Auto capture starts without its window (repeat time 1 s, no wait for uploads, no minimise): a capture task completes; StopAutoCapture ends it | pass | not run | not run | 2026-12-04 |
| stop auto capture | MAC-39 | StopAutoCapture: Auto capture started (repeat time 1 s, no wait for uploads), first shot taken; after the job no further shot is taken in 3 intervals | pass | not run | not run | 2026-12-04 |
| screen recorder | MAC-39 | ScreenRecorder: The region overlay shows; Escape cancels it and the recorder records nothing (the recorder bar stays on `Waiting...`: finding) | pass | not run | not run | 2026-12-04 |
| screen recorder active window | MAC-39 | Ignored: ScreenRecorderActiveWindow: the recorder cannot record the fake active window: it answers not started | not run | not run | not run | |
| screen recorder custom region | MAC-39 | ScreenRecorderCustomRegion: A recording of the custom region starts (fake FFmpeg): the bar reads Recording and the engine is running | pass | not run | not run | 2026-12-04 |
| start screen recorder | MAC-39 | Ignored: StartScreenRecorder: without a last region the recorder answers not started; $TS falls back to the custom region | not run | not run | not run | |
| screen recorder gif | MAC-39 | ScreenRecorderGIF: The region overlay shows; Escape cancels it and the recorder records nothing (the recorder bar stays on `Waiting...`: finding) | pass | not run | not run | 2026-12-04 |
| screen recorder gif active window | MAC-39 | Ignored: ScreenRecorderGIFActiveWindow: the recorder cannot record the fake active window: it answers not started | not run | not run | not run | |
| screen recorder gif custom region | MAC-39 | ScreenRecorderGIFCustomRegion: A GIF recording of the custom region starts (fake FFmpeg): the bar reads Recording and the engine is running | pass | not run | not run | 2026-12-04 |
| start screen recorder gif | MAC-39 | Ignored: StartScreenRecorderGIF: without a last region the recorder answers not started; $TS falls back to the custom region | not run | not run | not run | |
| stop screen recording | MAC-39 | StopScreenRecording: A custom-region recording is running; the job stops it, the bar goes and a video file is saved | pass | not run | not run | 2026-12-04 |
| pause screen recording | MAC-39 | PauseScreenRecording: A recording is running; the job pauses it (bar reads Paused) and again resumes it (Recording) | pass | not run | not run | 2026-12-04 |
| abort screen recording | MAC-39 | AbortScreenRecording: A recording is running; the job aborts it: the bar goes, no file is saved and the engine counts one abort | pass | not run | not run | 2026-12-04 |
| color picker | MAC-39 | ColorPicker: The `color-picker` window draws | pass | not run | not run | 2026-12-04 |
| screen color picker | MAC-39 | ScreenColorPicker: The `screen-color-picker` window draws | pass | not run | not run | 2026-12-04 |
| ruler | MAC-39 | Ruler: The `ruler` window draws | pass | not run | not run | 2026-12-04 |
| mouse highlighter | MAC-39 | MouseHighlighter: The `mouse-highlighter` window draws | pass | not run | not run | 2026-12-04 |
| pin to screen | MAC-39 | PinToScreen: The `pin-startup` window draws | pass | not run | not run | 2026-12-04 |
| pin to screen from screen | MAC-39 | Ignored: PinToScreenFromScreen: the app panics intermittently with the region overlay of this job (egui: the user callback was never called) | not run | not run | not run | |
| pin to screen from clipboard | MAC-39 | PinToScreenFromClipboard: A picture is on the clipboard; a `pin` window draws | pass | not run | not run | 2026-12-04 |
| pin to screen from file | MAC-39 | PinToScreenFromFile: The open dialog answers with the fixture picture; a `pin` window draws | pass | not run | not run | 2026-12-04 |
| pin to screen close all | MAC-39 | PinToScreenCloseAll: A pin is open (from a file); the job closes every pin | pass | not run | not run | 2026-12-04 |
| image editor | MAC-39 | ImageEditor: The open dialog answers with the fixture picture; the `editor` window draws | pass | not run | not run | 2026-12-04 |
| image beautifier | MAC-39 | ImageBeautifier: The open dialog answers with the fixture picture; the `editor` window draws | pass | not run | not run | 2026-12-04 |
| image effects | MAC-39 | ImageEffects: The open dialog answers with the fixture picture; the `image-effects` window draws | pass | not run | not run | 2026-12-04 |
| image viewer | MAC-39 | ImageViewer: The open dialog answers with the fixture picture; the `viewer` window draws | pass | not run | not run | 2026-12-04 |
| background remover | MAC-39 | BackgroundRemover: The `background-remover` window draws | pass | not run | not run | 2026-12-04 |
| image comparer | MAC-39 | ImageComparer: The `image-comparer` window draws | pass | not run | not run | 2026-12-04 |
| icon converter | MAC-39 | IconConverter: The `icon-converter` window draws | pass | not run | not run | 2026-12-04 |
| image combiner | MAC-39 | ImageCombiner: The `image-combiner` window draws | pass | not run | not run | 2026-12-04 |
| image splitter | MAC-39 | ImageSplitter: The `image-splitter` window draws | pass | not run | not run | 2026-12-04 |
| image resizer | MAC-39 | ImageResizer: The `image-resizer` window draws | pass | not run | not run | 2026-12-04 |
| image converter | MAC-39 | ImageConverter: The `image-converter` window draws | pass | not run | not run | 2026-12-04 |
| image watermark | MAC-39 | ImageWatermark: The `image-watermark` window draws | pass | not run | not run | 2026-12-04 |
| image thumbnailer | MAC-39 | ImageThumbnailer: The `image-thumbnailer` window draws | pass | not run | not run | 2026-12-04 |
| video converter | MAC-39 | VideoConverter: The `video-converter` window draws | pass | not run | not run | 2026-12-04 |
| video trimmer | MAC-39 | VideoTrimmer: The `video-trimmer` window draws | pass | not run | not run | 2026-12-04 |
| video thumbnailer | MAC-39 | VideoThumbnailer: The `video-thumbnailer` window draws | pass | not run | not run | 2026-12-04 |
| analyze image | MAC-39 | AnalyzeImage: The `analyze-image` window draws | pass | not run | not run | 2026-12-04 |
| ocr | MAC-39 | Ignored: OCR: the OCR region source is not wired (NoRegion): the job opens nothing | not run | not run | not run | |
| qr code | MAC-39 | QRCode: The `qr-code` window draws | pass | not run | not run | 2026-12-04 |
| qr code decode from screen | MAC-39 | QRCodeDecodeFromScreen: The `qr-code` window draws | pass | not run | not run | 2026-12-04 |
| qr code scan region | MAC-39 | QRCodeScanRegion: The `qr-code` window draws | pass | not run | not run | 2026-12-04 |
| hash check | MAC-39 | HashCheck: The `hash-checker` window draws | pass | not run | not run | 2026-12-04 |
| metadata | MAC-39 | Metadata: The `metadata-tool` window draws | pass | not run | not run | 2026-12-04 |
| strip metadata | MAC-39 | Ignored: StripMetadata: the result message has no toast yet (the data tools' silent-mode sink is empty) | not run | not run | not run | |
| index folder | MAC-39 | IndexFolder: The folder dialog answers with the fixture folder; the index file task completes | pass | not run | not run | 2026-12-04 |
| clipboard viewer | MAC-39 | ClipboardViewer: The `clipboard-viewer` window draws | pass | not run | not run | 2026-12-04 |
| borderless window | MAC-39 | BorderlessWindow: The `borderless-window` window draws | pass | not run | not run | 2026-12-04 |
| active window borderless | MAC-39 | Ignored: ActiveWindowBorderless: the fake window controller keeps no call log to read | not run | not run | not run | |
| active window top most | MAC-39 | Ignored: ActiveWindowTopMost: the fake window controller keeps no call log to read | not run | not run | not run | |
| inspect window | MAC-39 | InspectWindow: The `inspect-window` window draws | pass | not run | not run | 2026-12-04 |
| network monitor | MAC-39 | NetworkMonitor: The `network-monitor` window draws | pass | not run | not run | 2026-12-04 |
| monitor test | MAC-39 | MonitorTest: The `monitor-test` window draws | pass | not run | not run | 2026-12-04 |
| disable hotkeys | MAC-39 | DisableHotkeys: Registered accelerators drop to none with the tip `Hotkeys disabled.`; a second press restores them | pass | not run | not run | 2026-12-04 |
| open main window | MAC-39 | Ignored: OpenMainWindow: the shell event of this job has no subscriber: nothing happens | not run | not run | not run | |
| open screenshots folder | MAC-39 | OpenScreenshotsFolder: the shell is asked to open the screenshots folder (launcher log `path`, the default folder below the personal folder). Was "no subscriber" until B4 | pass | not run | not run | 2026-12-04 |
| open history | MAC-39 | OpenHistory: The `history` window draws | pass | not run | not run | 2026-12-04 |
| open image history | MAC-39 | OpenImageHistory: The `image-history` window draws | pass | not run | not run | 2026-12-04 |
| toggle actions toolbar | MAC-39 | Ignored: ToggleActionsToolbar: the toolbar toggles, but the control channel does not know its viewport (`unknown viewport actions-toolbar`) | not run | not run | not run | |
| toggle tray menu | MAC-39 | Ignored: ToggleTrayMenu: the shell event of this job has no subscriber: nothing happens | not run | not run | not run | |
| exit share x | MAC-39 | Ignored: ExitShareX: the shell event of this job has no subscriber: the app keeps running | not run | not run | not run | |
| animated gif trimmer | MAC-39 | AnimatedGifTrimmer: The `gif-trimmer` window draws | pass | not run | not run | 2026-12-04 |
| exit sharex quits the app | MAC-39 | Ignored: the shell event of ExitShareX has no subscriber, so the app keeps running (see `exit share x`) | not run | not run | not run | |

## w3-mac-permissions  (Rust: apps/desktop/tests/e2e/w3_mac_permissions.rs · card R5-16 · $TS: apps/desktop/e2e/w3-mac-permissions.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a never asked permission shows as not granted the start opens the screen recording pane and each open system settings button opens its pane | S-NEW-01 S-NEW-02 F-UI-18 | Ignored: needs the start-up onboarding and the pane opened at start (R5-15 gap): B-19 follow-up | not run | not run | not run | |
| the checklist settings page opens the same panes | S-NEW-01 S-NEW-02 F-UI-18 | Ignored: needs the Checklist page reached by id from the Application settings window: B-19 follow-up | not run | not run | not run | |
| a granted screen recording permission opens no pane at the start even while accessibility is missing | S-NEW-01 S-NEW-02 F-UI-18 | Ignored: needs the start-up onboarding (R5-15 gap): B-19 follow-up | not run | not run | not run | |

## w3-tools-a-analyze-indexer  (Rust: apps/desktop/tests/e2e/w3_tools_a_analyze_indexer.rs · card R9-13 · $TS: apps/desktop/e2e/w3-tools-a-analyze-indexer.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-tools-a-image-tools  (Rust: apps/desktop/tests/e2e/w3_tools_a_image_tools.rs · card R9-13 · $TS: apps/desktop/e2e/w3-tools-a-image-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-tools-a-ocr-color-metadata  (Rust: apps/desktop/tests/e2e/w3_tools_a_ocr_color_metadata.rs · card R9-13 · $TS: apps/desktop/e2e/w3-tools-a-ocr-color-metadata.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-tools-a-video  (Rust: apps/desktop/tests/e2e/w3_tools_a_video.rs · card R8-10 · $TS: apps/desktop/e2e/w3-tools-a-video.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-tools-b-actions  (Rust: apps/desktop/tests/e2e/w3_tools_b_actions.rs · card R9-13 · $TS: apps/desktop/e2e/w3-tools-b-actions.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-tools-b-capture  (Rust: apps/desktop/tests/e2e/w3_tools_b_capture.rs · card R5-18 · $TS: apps/desktop/e2e/w3-tools-b-capture.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-tools-b-ffmpeg-download  (Rust: apps/desktop/tests/e2e/w3_tools_b_ffmpeg_download.rs · card R8-09 · $TS: apps/desktop/e2e/w3-tools-b-ffmpeg-download.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-tools-b-ruler  (Rust: apps/desktop/tests/e2e/w3_tools_b_ruler.rs · card R9-13 · $TS: apps/desktop/e2e/w3-tools-b-ruler.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-tools-b-video  (Rust: apps/desktop/tests/e2e/w3_tools_b_video.rs · card R8-10 · $TS: apps/desktop/e2e/w3-tools-b-video.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-tools-b-window-tools  (Rust: apps/desktop/tests/e2e/w3_tools_b_window_tools.rs · card R9-13 · $TS: apps/desktop/e2e/w3-tools-b-window-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## watch-folders  (Rust: apps/desktop/tests/e2e/watch_folders.rs · card R7-17 · $TS: apps/desktop/e2e/watch-folders.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## watch-folders-settings  (Rust: apps/desktop/tests/e2e/watch_folders_settings.rs · card R7-17 · $TS: apps/desktop/e2e/watch-folders-settings.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## watch-folders-timing  (Rust: apps/desktop/tests/e2e/watch_folders_timing.rs · card R7-17 · $TS: apps/desktop/e2e/watch-folders-timing.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## window-host-release  (Rust: apps/desktop/tests/e2e/window_host_release.rs · card R5-16 · $TS: apps/desktop/e2e/window-host-release.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| f app 01 creating and destroying windows leaves the main process heap flat | F-APP-01 | Ignored: no Rust analogue: egui windows hold no protocol host; the open/close soak of windows is B-52 | not run | not run | not run | |

## Leak fix: the app ends with its launcher  (Rust: apps/desktop/tests/control.rs `the_app_ends_when_its_launcher_exits_without_closing_it` + unit `orphan_watch_fires_when_the_parent_changes`)

`Session` passes `SHAREX_E2E_PARENT_PID`; the app polls its parent every 500 ms and exits when it changes. macOS: pass (red without the env var). Windows: not implemented (unix only), NOT VERIFIED.

## settings-window  (Rust: apps/desktop/tests/e2e/settings_window.rs, app_lifecycle.rs · card R5-13 / B-16)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the tray row opens the settings window on the general page | S-SET-01 | window opens on General | pass | not run | not run | 2026-12-04 |
| a checkbox change is saved to the application config | S-SET-01 | ApplicationConfig.json holds the new value | pass | not run | not run | 2026-12-04 |
| the export button opens the backup dialog and close closes it | S-NEW-03 | dialog viewport opens and closes | pass | not run | not run | 2026-12-04 |
| the import existing button opens the wizard | S-NEW-03 | wizard viewport opens | pass | not run | not run | 2026-12-04 |
| the integration page lists the os integrations | F-SET-14 | five toggles present | pass | not run | not run | 2026-12-04 |
| the thumbnail size editor is shown and its value is saved | F-SET-14 | boxes and Reset shown, object saved | pass | not run | not run | 2026-12-04 |
| a clipboard format is added with a variable and removed | F-SET-14 | row saved as `$url`, then removed | pass | not run | not run | 2026-12-04 |
| restart now relaunches (app_lifecycle) | S-SET-01 | quit with relaunch request | pass | not run | not run | 2026-11-27 |

Flake root cause: debounced saves are kernel timers fired once per frame; an idle shell requested no repaint for the
next timer deadline, so a save waited for some other event. Fixed in `Shell::schedule_repaint`; 4 consecutive green runs.

## settings-task-hotkey  (Rust: apps/desktop/tests/e2e/settings_task_hotkey.rs · card R5-14 / B-17)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the navigation opens the hotkey settings window | S-SET-03, F-UI-19, F-HK-01 | window opens with the Add and Reset buttons | pass | not run | not run | 2026-12-04 |
| adding a hotkey lists a new row | S-SET-03, F-UI-19, F-HK-01 | Add draws the new row's job button | pass | not run | not run | 2026-12-04 |
| the navigation opens the task settings window | S-SET-02, F-UI-19, F-WF-04 | window opens with the page tree and its search box | pass | not run | not run | 2026-12-04 |
| the action editor saves a program after approval | S-SET-02a, F-UI-19, F-ACT-01 | empty save keeps the editor open; valid save asks for approval (RF-24); ApplicationConfig.json holds the program | pass | not run | not run | 2026-12-04 |

## editor-start  (Rust: apps/desktop/tests/e2e/editor_start.rs · card R6-04 · Rust-only: the $TS start cases live in editor-start-and-dialogs)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the editor job without a file shows the start screen | S-ED-01, F-ED-01 | the entries New, Open, Clipboard, URL and Exit are drawn; editor.close removes them | pass | not run | not run | 2026-12-04 |
| new image opens the size dialog | S-ED-03, F-ED-01 | clicking New draws the width field of the dialog | pass | not run | not run | 2026-12-04 |
| a text file is refused | F-ED-01 | editor.open on a .txt fails and no canvas is drawn | pass | not run | not run | 2026-12-04 |

## editor-toolbars  (Rust: apps/desktop/tests/e2e/editor_toolbars.rs · card R6-02 · Rust-only: the $TS toolbar cases live in editor-canvas)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a file opens the canvas with its bars | S-ED-02, F-ED-04 | the canvas, the File button and the bottom bar's Save are drawn | pass | not run | not run | 2026-12-04 |
| a tool button click keeps the editor responsive | S-ED-02, F-ED-05 | clicking the Rectangle button leaves the canvas drawn | pass | not run | not run | 2026-12-04 |

## ocr-packs  (Rust: apps/desktop/tests/e2e/ocr_packs.rs · card R9-01 · port of $TS ocr-packs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the first OCR without the English pack downloads it and a corrupt pack is refused | F-T-01, FS-15-01, S-TOOL-10, S-NEW-09 | the pack request reaches the mock host; the checksum failure reason is shown and nothing is kept | pass | not run | not run | 2026-11-29 |
| Manage languages lists every pack with its code, size and state, and the licence | F-T-01, FS-15-01, S-TOOL-10, S-NEW-09 | 27 rows, Installed/Not installed, Download or Remove, sizes, licence text | pass | not run | not run | 2026-11-29 |
| Download shows progress with the button disabled, then the refusal reason | F-T-01, FS-15-01, S-TOOL-10, S-NEW-09 | "Downloading…" with the button disabled, then the row's refusal and the button back | pass | not run | not run | 2026-11-29 |
| an HTTP error from the server is shown with its status | F-T-01, FS-15-01, S-TOOL-10, S-NEW-09 | 503 shows "could not be downloaded (HTTP 503)" | pass | not run | not run | 2026-11-29 |
| Remove deletes the pack from the Tessdata folder and brings Download back | F-T-01, FS-15-01, S-TOOL-10, S-NEW-09 | the file is gone and Download returns | pass | not run | not run | 2026-11-29 |

## tools-image-windows  (Rust: apps/desktop/tests/e2e/tools_image_windows.rs · card R9-02 · $TS: apps/desktop/e2e/tools-background-remover.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the remover opens empty with its actions disabled | S-TOOL-BGREMOVER | empty remover: Browse enabled, run/save disabled | pass | not run | not run | 2026-12-04 |
| browse loads the chosen picture | S-TOOL-BGREMOVER | Browse answered by the open dialog loads the picture | pass | not run | not run | 2026-12-04 |
| a picture handed over by the job loads at once | S-TOOL-BGREMOVER | job file shows in the remover | pass | not run | not run | 2026-12-04 |
| analyze opens empty and with a file | S-TOOL-ANALYZE | analyze window empty and with a job file | pass | not run | not run | 2026-12-04 |
| the options window opens and cancel closes it | S-TOOL-ANALYZE | options opens; Cancel (pinned footer) closes it | pass | not run | not run | 2026-12-04 |

## tools-screen-windows  (Rust: apps/desktop/tests/e2e/tools_screen_windows.rs · card R9-03 · $TS: apps/desktop/e2e/tools-color-picker.test.ts, tools-ruler.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| colour picker hex to boxes | S-COM-06 | typed hex fills the RGB boxes | pass | not run | not run | 2026-11-29 |
| screen picker copies FFFFFF | S-CAP-02 | click on a white pixel copies FFFFFF | pass | not run | not run | 2026-11-29 |
| ruler measures the stripe and box | S-TOOL-24 | ruler reports stripe and box size | pass | not run | not run | 2026-11-29 |
| ruler drag, right-click remove and close | S-TOOL-24 | drag measures, right-click removes, Esc closes | pass | not run | not run | 2026-11-29 |
| highlighter window opens and reports a refused start | S-TOOL-25 | macOS has no global mouse hook: refusal text shown | pass | not run | not run | 2026-11-29 |
| the colour picker starts on red and hex fills the boxes | | | pass | not run | not run | 2026-12-04 |
| the highlighter window opens and reports a refused start | | | pass | not run | not run | 2026-12-04 |
| the ruler drag snaps and right click removes or closes | | | pass | not run | not run | 2026-12-04 |
| the ruler measures the stripe and the box | | | pass | not run | not run | 2026-12-04 |
| the screen picker copies the pixel under the pointer | | | pass | not run | not run | 2026-12-04 |

## tools-data-windows  (Rust: apps/desktop/tests/e2e/tools_data_windows.rs · card R9-04 · $TS: apps/desktop/e2e/tools-data.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| QR starts empty, types a code, Copy, clear | S-TOOL-11 | hint, locked outputs, preview, image on the clipboard | pass | not run | not run | 2026-11-29 |
| QR Save writes a PNG and Scan image reads it back | S-TOOL-11 | PNG on disk, "QR code saved.", decoded text in the box | pass | not run | not run | 2026-11-29 |
| metadata starts empty and opens a file | S-TOOL-12 | empty hints, dialog file shows name, path, row count | pass | not run | not run | 2026-11-29 |
| metadata reads the job file | S-TOOL-12 | the command's file is read on open | pass | not run | not run | 2026-11-29 |
| hash of the job file, match and differ | S-TOOL-20 | SHA-256 of "abc", target match / differ | pass | not run | not run | 2026-11-29 |
| hash compare adds the second file | S-TOOL-20 | second row appears | pass | not run | not run | 2026-11-29 |
| indexer lists the folder, honours depth | S-TOOL-21 | locked until a folder, text lists both files, depth 1 drops the nested one | pass | not run | not run | 2026-11-29 |
| indexer Save as writes the listing | S-TOOL-21 | file written, notice "Saved." | pass | not run | not run | 2026-11-29 |
| the hash window compare adds the second file | | | pass | not run | not run | 2026-12-04 |
| the hash window hashes the job file and compares the target | | | pass | not run | not run | 2026-12-04 |
| the indexer window lists the folder and honours the depth | | | pass | not run | not run | 2026-12-04 |
| the indexer window saves the listing | | | pass | not run | not run | 2026-12-04 |
| the metadata window reads the job file | | | pass | not run | not run | 2026-12-04 |
| the metadata window starts empty and opens a file | | | pass | not run | not run | 2026-12-04 |
| the qr window saves a png and scans it back | | | pass | not run | not run | 2026-12-04 |
| the qr window starts empty and copies a typed code | | | pass | not run | not run | 2026-12-04 |

## tools-image-batch-windows  (Rust: apps/desktop/tests/e2e/tools_image_batch_windows.rs · card R9-05 · $TS: apps/desktop/e2e/tools-image.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| Resizer lists, shows options, resizes | S-TOOL-03 | options drawn, no JPEG card, file written | pass | not run | not run | 2026-11-29 |
| Resizer Remove and disabled Resize | S-TOOL-03 | count follows, Resize off when empty | pass | not run | not run | 2026-11-29 |
| Converter PNG options and convert | S-TOOL-04 | PNG rows first, file written | pass | not run | not run | 2026-11-29 |
| Thumbnailer size and quality, writes JPEG | S-TOOL-06 | controls drawn, thumbnail on disk | pass | not run | not run | 2026-11-29 |
| Watermark text/image card switch | S-TOOL-05 | image card replaces text card | pass | not run | not run | 2026-11-29 |
| Combiner needs two pictures | S-TOOL-01 | Combine off with one, hand-over message with two | pass | not run | not run | 2026-11-29 |
| Splitter grid and tiles | S-TOOL-02 | grid fields, tiles written | pass | not run | not run | 2026-11-29 |
| Comparer two pictures and similarity | S-TOOL-07 | asks for two, then similarity | pass | not run | not run | 2026-11-29 |
| Icon converter sizes, depths, saves | S-TOOL-08 | six sizes, two depths, icon on disk | pass | not run | not run | 2026-11-29 |
| the combiner needs two pictures | | | pass | not run | not run | 2026-12-04 |
| the comparer shows the similarity | | | pass | not run | not run | 2026-12-04 |
| the converter shows png options and converts | | | pass | not run | not run | 2026-12-04 |
| the icon converter saves an icon | | | pass | not run | not run | 2026-12-04 |
| the resizer removes the selected row | | | pass | not run | not run | 2026-12-04 |
| the resizer resizes the listed picture | | | pass | not run | not run | 2026-12-04 |
| the splitter splits into tiles | | | pass | not run | not run | 2026-12-04 |
| the thumbnailer writes a thumbnail | | | pass | not run | not run | 2026-12-04 |
| the watermark switches cards | | | pass | not run | not run | 2026-12-04 |

## video-tools  (Rust: apps/desktop/tests/e2e/video_tools.rs · card R8-10 · $TS: cov-b-video-converter, cov-b-video-thumbnailer, cov-b-video-trimmer, cov-b-video-player, cov-b-gif-maker, cov-b-gif-trimmer; 6 of the $TS cases ported, the rest not run)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the thumbnailer creates files from a chosen video | S-TOOL-15 F-T-17 | Browse picks the video, Create ends with `Created N file(s).` | pass | not run | not run | 2026-12-04 |
| the trimmer saves a cut of a chosen video | S-TOOL-16 F-T-18 | open, save dialog answer, status `Saved: …`, file exists | pass | not run | not run | 2026-12-04 |
| the player opens on a video and loads its length | S-TOOL-17 F-T-25 | window opens on `video_player.open`, loading hint goes once FFmpeg reports the length | pass | not run | not run | 2026-12-04 |
| the gif maker creates a gif from two pictures | S-TOOL-18 F-T-19 | two pictures added, output via Browse, `Animated GIF created.`, file exists | pass | not run | not run | 2026-12-04 |
| the gif trimmer saves a cut of a chosen gif | S-TOOL-19 F-T-20 | open, save dialog answer, status `Saved: …`, file exists | pass | not run | not run | 2026-12-04 |
| the idle window asks for a video and a conversion reports its output | S-TOOL-14 F-T-16 | idle status, Browse picks the video, real FFmpeg writes the file, status `Conversion complete` | pass | not run | not run | 2026-12-04 |

## auto-capture  (Rust: apps/desktop/tests/e2e/auto_capture.rs · card R8-10 · $TS: cov-b-auto-capture; 1 case ported, the rest not run)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the timing options lock while the run is active and unlock on stop | S-CAP-05 F-AUTO-02 | Ready status; repeat, minimize, wait disabled while running, enabled after Stop | pass | not run | not run | 2026-12-04 |

## scrolling  (Rust: apps/desktop/tests/e2e/scrolling.rs · card R8-10 · $TS: cov-b-scrolling; 1 case ported, the scroll loop is not run)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the scrolling job opens the window with capture and options | S-CAP-03 F-SCR-01 | window drawn with Capture, no preview before a capture | pass | not run | not run | 2026-12-04 |

## recording-bar  (Rust: apps/desktop/tests/e2e/recording_bar.rs · card R8-09 · $TS: apps/desktop/e2e/recording.test.ts)
- 5 cases (stop, abort, controls/argv/pause-resume/concat, abort asks inline, restart): pass, macOS, 2026-11-29, `cargo test -p sharex-desktop --features e2e --test recording_bar -- --test-threads=1` = `5 passed; 0 failed` with the fake FFmpeg under the screen lock. A run beside another agent's load timed out once ("still busy: jobs"); the cases share one app and a failure cascades.
- Not ported: start delay/countdown, GIF, recorder tray (no separate recorder tray in Rust), recording-options, recorder-setup, cov-b-recorder, cov-c-ffmpeg-options, ffmpeg-missing, w3-tools-b-ffmpeg-download.
| abort asks inline cancel keeps recording abort ends it | | | fail | not run | not run | 2026-11-29 |
| abort removes the recording and closes the bar | | | fail | not run | not run | 2026-11-29 |
| controls argv pause resume and a joined file | | | pass | not run | not run | 2026-12-04 |
| restart records again from scratch | | | pass | not run | not run | 2026-12-04 |
| stop keeps the recorded file and closes the bar | | | pass | not run | not run | 2026-12-04 |
| abort asks inline cancel keeps recording abort ends it | | | pass | not run | not run | 2026-12-04 |
| abort removes the recording and closes the bar | | | pass | not run | not run | 2026-12-04 |

## remote-storage-window  (Rust: apps/desktop/tests/e2e/remote_storage_window.rs · card R7-15 · $TS: apps/desktop/e2e/remote-storage.test.ts; 1 case ported, listing against a server is not run)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the browser opens and says that no account is configured | S-DEST-07 F-T-31 | window drawn with Upload and the empty text | pass | not run | not run | 2026-12-04 |
