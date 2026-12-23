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
| `cargo xtask e2e --host own --suite <name>` | The same suite on the own frame loop (`host-own`, ADR 0024) with the UI stack kept up (`SHAREX_E2E_UI=always`); the result goes into the section `Own host runs` at the end of this report, not into the eframe rows |
| `cargo xtask e2e --host own --lifecycle --suite <name>` | The own host with its real UI-stack lifecycle (Down, Warming, Up, Linger); `ui_lifecycle` and `flows_from_down` always run this way |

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
  tests that run. Their rows stay in this report. Eight `#[ignore]`d tests remained: four real cases that need a display
  or an OS permission (`capture_kinds`, `capture_overlay`, `editor_start_and_dialogs` ×2) and four empty-body
  placeholders (`cov_d_image_effects`, `editor_tool_matrix`, `image_viewer_cases`, `pin_to_screen_cases`). Since
  2026-12-13 the `pin_to_screen_cases` placeholder is a real test (`pintoscreenfromscreen pins the dragged region over
  its place on the screen`, 50 of 50 runs passed), so seven remain.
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
- **Design-kit parity run (macOS arm64, 2026-12-14, working tree on `f1ae3a3c` with the `docs/plan/v4/03` changes):** full
  `cargo xtask ci`: 138 suites, 878 results, **20 failed**, 8 ignored. The same 7 suites were run again on a clean `f1ae3a3c`
  worktree on the same machine: **17 of the 20 fail there too**, so they are not caused by the kit changes: `app_lifecycle` 4
  (`a_file_named_on_the_command_line_…` ×2 time out waiting for the upload and `main_window_opens_at_the_saved_size_and_position`
  gets (80, 140) for (120, 140): causes not examined; the personal-folder test is the known RED product bug), `custom_uploader` 1 (the window is 1080
  wide for 1120: the display), `history_image` 2 (tiles 248 wide for 250, and a timeout; cause not examined), `layout_parity` 1 (`s_ed_01`,
  "wrong data size, expected 2763216 got 2764800": the display), `visual_capture` 1 (`s_cap_01`), `visual_editor` 8 (the known
  display failures). **The other 3 are new and are caused by the change:** `visual_shell` `s_shell_01` (4.40 % of pixels),
  `s_shell_02` (4.40 %) and `s_shell_03` (2.75 %). They pass on `f1ae3a3c`. The screenshots differ because the font is now the
  system face (SF Pro on macOS, the face Electron shows when Inter is not installed) and because heights and weights follow the
  design; compare `apps/desktop/tests/e2e/visual/mac/s-shell-0N.dark.png` (baseline) with `…dark.actual.png` (new, untracked).
  The baselines are NOT regenerated: that needs the owner's review (`cargo xtask e2e --suite visual_shell --update-baselines`).
  The restyled dialogs (`s-ed-05` to `s-ed-08`, `s-fx-02`, `s-fx-03`) are NOT VERIFIED visually for the same reason as before:
  `visual_editor` needs a display of at least 1200 px.
- **Bug found in step B4 (macOS, 2026-12-03), fixed in Stage A4 (2026-12-05):** a toast opened while the main window is
  hidden to the tray ended the app (eframe 0.37 cannot create a window while the root window is invisible; egui
  panicked at `context.rs:4714`). The fix is in `crates/shell/src/lib.rs`: the toast windows are created once, parked
  invisible, and only shown or hidden later. The test `a toast raised while the main window is hidden to the tray
  shows and the app keeps running` (`shell-main-window`) now passes; `shell_main_window` is 11/11 in the 2026-12-05
  run. The first-close hint had worked around the bug by hiding the window only after the hint's own window exists.
  The same bug also hit the windows that open later (after-capture, questions, region overlay, a second launch's question): since 2026-12-11 `crates/shell` and the capture overlay create them through `sx_ui_kit::viewport::show_immediate`, which creates a missing window hidden and shows it after one forced root repaint.
- **Fixed in step B4 after review:** the `OpenScreenshotsFolder` job had no handler (the tray left click and the hotkey did
  nothing) and the history windows did not publish their root ids `s-hist-01` and `s-hist-02`. `w3-mac-jobs` now has 66
  tests (one more than before: `open screenshots folder` moved from the not-ported table to a real test).
- **Step B5 (history windows, macOS, 2026-12-03):** `history_window` 9, `history_actions` 27, `history_image` 10, `history_append` 3 and
  `history_windows` 4 tests run and pass, alone and in the shared run. Not ported, with the reason: dragging a row or tile
  (no drag-out API in `crates/platform`), the `History.json` and `History.xml` migration cases (legacy import, not a
  screen behaviour), the window title and the maximised half of "remember" (the control bridge cannot maximise a window; the size and place
  half is covered by the three `remember` rows below), decoded thumbnail pixels (a tile shows a picture frame until the image library lands) and the history-neighbour
  paging of the viewer (the viewer opens the file's folder pictures). Bugs found and fixed in the app: the history
  windows had no list, grid, preview or heading nodes to drive; a failed import reported success after the list
  refreshed; Browse never answered; remember-search switched off kept the stored text; the search suggestions did not
  reopen when the rows arrived after typing; a select inside a dialog ignored its pick after the dialog was closed and
  opened again (egui layer order; the image history header position could not be changed twice); a reopened window kept
  its scroll position; the toolbar and tiles did not publish `selected`; History.db was not covered for `-sandbox`
  (the old test looked in the wrong folder and could not fail). `shell-main-window` read 10 of 11 in some runs and 8 or 9 of 11
  in others, with the same code (`closing hides to the tray the first time` and `the context menu of an image file`
  failed in the shared run and passed alone; the toast bug failed in every run and is fixed, see the B4 bullet above);
  the cause of the shared-run failures was not known and the history code is not used by those tests. They did not
  reproduce after the control bridge fix (see the set-up notes below).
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
  - `image_viewer_cases` no longer waits a fixed 1.5 s for the OS to give the window focus
    (`apps/desktop/tests/e2e/image_viewer_cases.rs`): `open()` triggers the viewer and waits, with a 15 s limit, until it is
    drawn, idle (`settled`) and still open. No new control command was added: the e2e bridge (`crates/control/src/bridge.rs`)
    reports every window focused, drops the OS focus events and `Focus` commands and gives a new window one
    `WindowFocused(true)` itself, so no OS focus change can close the viewer and there is nothing to wait for (a `ui.focus`
    command would have had to bypass that guard; dropped by the orchestrator on 2026-12-13). Measured 2026-12-13: the suite
    passed 10 of 10 runs (5 passed, 1 ignored each, on a real display, before the merge of `rust_migrate`). The 20-run loop
    on the final build is still to be run.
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
| sandbox creates no files and nothing is written to the settings folder | FS-01-02 F-APP-07 | -sandbox creates no files: nothing is written to the settings folder | pass | not run | not run | 2026-12-23 |
| multi starts an independent instance next to a running one | F-APP-02 | -multi starts an independent instance next to a running one | pass | not run | not run | 2026-12-23 |
| a second launch forwards to the first instance and exits with zero | F-APP-02 | Rust-only: a second launch of a single-instance app forwards its arguments and exits with 0 | pass | not run | not run | 2026-12-23 |
| personal folder sandbox wins over every other rule and creates nothing | FS-01-01 F-APP-05 FS-01-02 | Row 1 of flow 01 §2. With `SHAREX_E2E_RESOLVE_FOLDER=1`, `-sandbox -portable`, a Portable file, a PersonalPath policy and both PersonalPath.cfg files: nothing is created (no `<exe>/ShareX`, no policy or cfg folder, the default folder keeps only its cfg, the harness folder only `app.log`). | pass | not run | not run | 2026-12-23 |
| personal folder portable flag uses the exe folder over policy and cfg | FS-01-01 F-APP-05 | Row 2. `-portable` with a policy and both cfg files and no Portable file: the history database appears in `<exe>/ShareX` and in no other candidate. | pass | not run | not run | 2026-12-23 |
| personal folder portable file uses the exe folder over policy and cfg | FS-01-01 F-APP-05 | Row 3. A `Portable` file beside the executable (no flag) beats the policy and both cfg files: `<exe>/ShareX` is used. | pass | not run | not run | 2026-12-23 |
| personal folder policy beats both cfg files | FS-01-01 F-APP-05 | Row 4. The `PersonalPath` policy (`SHAREX_E2E_POLICIES`) beats a cfg beside the exe and a cfg in the default folder. | pass | not run | not run | 2026-12-23 |
| personal folder cfg beside the exe beats the cfg in the default folder | FS-01-01 F-APP-05 | Row 5. Two PersonalPath.cfg files naming different folders: the one beside the executable is used. | pass | not run | not run | 2026-12-23 |
| personal folder cfg in the default folder names the folder | FS-01-01 F-APP-05 | Row 5. Only `Documents/ShareX/PersonalPath.cfg` exists: the folder it names is used, the default folder is not. | pass | not run | not run | 2026-12-23 |
| personal folder default is documents sharex | FS-01-01 F-APP-05 | Row 6. No rule applies: `Documents/ShareX` is created and used, not the executable's folder. | pass | not run | not run | 2026-12-23 |
| personal folder cfg expands the mydocuments variable | FS-01-01 F-APP-05 | `%MyDocuments%/expanded-folder` in the cfg is the folder below the (test) Documents folder; no folder with the literal variable appears. | pass | not run | not run | 2026-12-23 |
| personal folder relative cfg path resolves against the exe folder | FS-01-01 F-APP-05 | A relative path in a cfg that sits in the default folder is resolved against the executable's folder, not the cfg's folder. | pass | not run | not run | 2026-12-23 |
| personal folder empty cfg is ignored | FS-01-01 F-APP-05 | An empty PersonalPath.cfg beside the exe is skipped and the one in the default folder is read; with only the empty file the default folder is used. | pass | not run | not run | 2026-12-23 |
| personal folder that cannot be created falls back to the default with a notice | FS-01-01 F-APP-05 | A cfg naming a folder below a plain file: the default folder is used and an error dialog `ShareX - Error` (`s-com-01`) names the path, `Personal path detection method: PersonalPath.cfg file` and the default folder used instead; no log holds the test's paths. | pass | not run | not run | 2026-12-23 |
| personal folder changed in settings is used after a restart and changing it back works | FS-01-01 F-APP-05 F-SET-14 | Round trip: Paths page shows the default folder; `settings.backup.run` with a new folder says `Restart ShareX to apply the change.`; the restart uses the new folder (history database + Paths page); changing back from there works (the cfg is stored where the next start reads it) and the third start is in the default folder again. | pass | not run | not run | 2026-12-23 |
| personal folder chosen in the folder dialog is stored and the dialog says to restart | F-APP-06 F-SET-14 | `$TS` cov-c-backup "choosing a folder says to restart" (first half): Paths > Browse > `Choose a folder…` answered by the fake folder dialog should store the folder and say `Restart ShareX to apply the change.`. RED (product bug): the folder dialog is asked but nothing is stored and the dialog shows no status. The second half of the `$TS` case (same folder again says it could not be saved) is not ported. | pass | not run | not run | 2026-12-23 |
| personal folder change is refused with the portable flag | FS-01-01 F-SET-14 | With `-portable` the change is refused (`The personal folder could not be stored.`), no PersonalPath.cfg is written anywhere and the target folder is not made. | pass | not run | not run | 2026-12-23 |
| personal folder change is refused with a portable file | FS-01-01 F-SET-14 | Same with a `Portable` file beside the executable. | pass | not run | not run | 2026-12-23 |
| personal folder change is refused with the personal path policy | FS-01-01 F-SET-14 | Same with the `PersonalPath` policy. | pass | not run | not run | 2026-12-23 |
| personal folder change is refused in the sandbox | FS-01-01 FS-01-02 F-SET-14 | Same with `-sandbox`; the sandbox still creates no folder in Documents or beside the executable. | pass | not run | not run | 2026-12-23 |
| personal folder named by the environment alone is still used over every rule | FS-01-01 | Without `SHAREX_E2E_RESOLVE_FOLDER` the folder the harness names (`SHAREX_PERSONAL_FOLDER`) is used although a Portable file, a policy and a cfg would each win under the rules. | pass | not run | not run | 2026-12-23 |
| silent starts hidden with tray and hotkeys a second launch forwards and quits | FS-01-04 F-APP-02 F-APP-04 F-APP-10 | Ignored: needs the tray and window state fakes, the default hotkeys (B-18) and the region overlay | not run | not run | not run | |
| arguments that arrive while the first instance is still starting run once it is ready exactly once | FS-01-04 F-APP-03 | Ignored: needs the region overlay and the job arguments of a forwarded launch | not run | not run | not run | |
| silent with the tray icon off still shows the main window | FS-01-06 F-APP-11 | `$TS` `startup.test.ts`: -silent with ShowTray off still opens the main window (the app is never invisible) | pass | not run | not run | 2026-12-23 |
| exit saves the settings synchronously even though the async save has not run yet | FS-01-07 F-APP-15 | Ignored: needs the settings service wired into the app (B-18) | not run | not run | not run | |
| the end of the os session runs the close sequence | FS-01-08 F-APP-18 | Ignored: needs the session-end fake (platform.fake.*) and the settings service | not run | not run | not run | |
| restart now relaunches with silent and leaves the running app | FS-01-09 F-APP-19 | Restart now relaunches with -silent and leaves the running app | pass | not run | not run | 2026-12-23 |
| auto close ends the app with code zero once the upload is done | F-APP-17 FS-07-04 | `-AutoClose`, a `FileUpload` job (control channel) to the mock host, answer delayed 3 s: the host got the file, then the process exits with code 0 and not before the host's answer was due; no recording question. | pass | not run | not run | 2026-12-23 |
| auto close with two uploads ends only after the second has reached the host | F-APP-17 FS-07-04 | Two uploads one after the other: the app is still running after the first reached the host and exits with 0 only after the second one's answer. | pass | not run | not run | 2026-12-23 |
| without auto close the app keeps running after the upload | F-APP-17 | The same upload without the flag: the app is still running after 8 s. | pass | not run | not run | 2026-12-23 |
| auto close without any task keeps the app running | F-APP-17 | `-AutoClose` and no task: the idle state was never reached by a task, the app keeps running. | pass | not run | not run | 2026-12-23 |
| auto close still ends the app when the upload fails | F-APP-17 FS-07-04 | The mock host answers 500: the task fails and the app still exits with code 0. | pass | not run | not run | 2026-12-23 |
| a file named with auto close on the command line is uploaded then the app ends with code zero | F-APP-17 FS-07-04 | `$TS` "the app leaves by itself once the queue of the file given on the command line is idle": `<file> -AutoClose` as launch arguments. RED (product bug): launch arguments of the first instance are not run, so nothing reaches the host (`Timed out waiting for the uploads to reach the host`). | pass | not run | not run | 2026-12-23 |
| a file named on the command line is uploaded when the app starts | F-APP-17 | Flow 01 §1 step 9.9: a file given as the only launch argument is uploaded. RED for the same reason. | pass | not run | not run | 2026-12-23 |
| disable upload disable update check and disable logging policies | FS-01-03 F-APP-08 F-SET-09 | Ignored: needs the policy source (SHAREX_E2E_POLICIES) and the settings screens | not run | not run | not run | |
| the log goes to logs sharex log yyyy mm txt one file per month | F-APP-21 | Ignored: covered by the log_file suite for the file name; the month rollover needs the clock fake | not run | not run | not run | |
| a second launch with an uploader file over a hidden main window asks its question and the app keeps running | F-APP-02 FS-01-04 FS-09-13 | Rust-only. The main window is hidden to the tray; a second launch with `-CustomUploader <file>` makes the first instance ask S-COM-01 (`Would you like to set "Opened" as the active custom uploader for images/urls?`) and the app keeps answering; Cancel imports nothing. The question window opens over the hidden main window through `sx_ui_kit::viewport::show_immediate` (it panicked before, exit 101, egui context.rs:4714) | pass | not run | not run | 2026-12-23 |
| a second launch with arguments leaves a hidden main window hidden | F-APP-02 FS-01-04 | `$TS` `planSecondLaunch`: with arguments only an already visible window is brought forward. The main window is hidden to the tray; a second launch with `-StopUploads` (a job that opens no window) must leave it hidden. Was red until fixed: the receiver in `apps/desktop/src/lib.rs` showed the main window on every second launch. Not covered: the tray refresh of `planSecondLaunch` | pass | not run | not run | 2026-12-23 |
| a second launch without arguments shows a hidden main window | F-APP-02 FS-01-04 | `$TS` `planSecondLaunch`: without arguments the window is always activated. The main window is hidden to the tray; a second launch without arguments exits with 0 and the main window is visible again | pass | not run | not run | 2026-12-23 |
| the first instance runs the arguments of a second launch | F-APP-02 FS-09-13 | `$TS` `second-instance`: the forwarded arguments run like launch arguments. No question before; a second launch with `-CustomUploader <Opened.sxcu>` exits with 0 and the first instance shows S-COM-01 `Would you like to set "Opened" as the active custom uploader for images/urls?`; Cancel | pass | not run | not run | 2026-12-23 |
| main window opens at the saved size and position | F-APP-12 FS-01-07 | Both `RememberMainFormSize/Position` on, saved 1000 x 800 at (120, 140): the main viewport is 1000 x 800 (`ui.screenshot`) and the OS window is at (120, 140) (CoreGraphics window list, two points of rounding allowed). macOS only: no control method reports the window position. Fails on a 1080 px wide display (checked 2026-12-16: `system_profiler` says 1080 x 1920): the OS keeps a 1000 px window inside the screen, so x 120 becomes 80 = 1080 - 1000. | pass | not run | not run | 2026-12-23 |
| main window ignores saved bounds when both remember settings are off and writes nothing | F-APP-12 FS-01-07 | Both off with saved bounds: 900 x 720 at the default place; a two-step resize leaves `ApplicationConfig.json` byte for byte the seed for 6 s; the same resize with the size setting on is written exactly once (control). | pass | not run | not run | 2026-12-23 |
| main window with only the position remembered keeps the default size | F-APP-12 FS-01-07 | Position on, size off: 900 x 720 at the saved (120, 140). | pass | not run | not run | 2026-12-23 |
| main window with only the size remembered does not use the saved position | F-APP-12 FS-01-07 | Size on, position off: 1000 x 800 and not at the saved (120, 140). | pass | not run | not run | 2026-12-23 |
| main window saved width below the minimum is raised to 760 | F-APP-12 FS-01-07 | Saved width 300 (height 800): the window opens 760 x 800. | pass | not run | not run | 2026-12-23 |
| main window broken settings give the default bounds and the app runs | F-APP-12 FS-01-07 | A file that is not JSON and a JSON file with values of the wrong type both give 900 x 720 at the default place and a running app. | pass | not run | not run | 2026-12-23 |
| main window saved position on no display is dropped for the default position | F-APP-12 FS-01-07 | Q4: saved positions (30000, 30000) and (-30000, -30000) are dropped; the window is where a window with no saved position is. | pass | not run | not run | 2026-12-23 |
| main window resize is written once at the end and the next start opens at that size | F-APP-12 FS-01-07 | Size on, a four step drag ending at 1000 x 800 with the app drawing its frames after each step: `ApplicationConfig.json` is written exactly once (distinct modification times) with `MainFormSize` 1000 x 800; a start with that file opens 1000 x 800. A resize in the first moments after start is not remembered (the tests wait 3 s). | pass | not run | not run | 2026-12-23 |
| the silent run setting keeps the main window closed at start | F-APP-01 F-INT-01 | SilentRun in ApplicationConfig.json hides the main window at start like -silent | pass | not run | not run | 2026-12-23 |
| exit saves the settings synchronously even though the debounced save has not run yet | | | pass | not run | not run | 2026-12-23 |
| a second launch without arguments puts the tray icon back and one with arguments does not | | | pass | not run | not run | 2026-12-23 |
| the open buttons of the paths page open the personal and the screenshots folder | UI-S-04-13 S-SET-01 | The Paths page of the real app: Open… of the personal folder puts the folder in use (`<documents>/ShareX`) into the launcher recorder (`platform.fake.shell.log`, kind `path`), then Open… of the screenshots folder puts `<personal folder>/Screenshots` behind it; no file manager opens (the e2e launcher is a recorder). Red when either button sends nothing (break-its B6, B7 in `docs/plan/v6/ui-parity-fix/logs/S-04-breakit-06.txt`) | pass | not run | not run | 2026-12-23 |
| a second launch writes launch received and the window first frame follows | | | pass | not run | not run | 2026-12-23 |
| a silent start writes the start marks in order | | | pass | not run | not run | 2026-12-23 |
| the overlay and the toast write their first frame marks | | | pass | not run | not run | 2026-12-23 |
| without the perf variable nothing is written | | | pass | not run | not run | 2026-12-23 |
| app counters answers after a silent start | | | pass | not run | not run | 2026-12-23 |
| a region capture writes the six capture marks in order | | | pass | not run | not run | 2026-12-23 |
| a hotkey with the main window hidden reaches the kernel within 10 ms | | | pass | not run | not run | 2026-12-23 |
| both overlay windows of two displays are made while the screen is still being grabbed | | | pass | not run | not run | 2026-12-23 |
| the overlay window is made while the screen is still being grabbed | | | pass | not run | not run | 2026-12-23 |

## app-windows  (Rust: apps/desktop/tests/e2e/app_windows.rs · card R5-16 · $TS: apps/desktop/e2e/app-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| about opens from the navigation with the versions and links | S-SHELL-06 S-SHELL-07 S-SHELL-05 | About opens from the navigation with the versions and links | pass | not run | not run | 2026-12-23 |
| debug show debug log opens the log a secret written to the log is redacted | S-SHELL-06 S-SHELL-07 S-SHELL-05 | Ignored: needs a control hook that writes a line to the app log (`app.log.write`): B-19 follow-up | not run | not run | not run | |
| f app 09 fs 01 11 the start screen opens while showstartscreen is on get started closes it for good | F-APP-09 FS-01-11 | the start screen opens while ShowStartScreen is on; Get started closes it for good | pass | not run | not run | 2026-12-23 |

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
| a fullscreen capture saves the exact pixels of the fixture and adds a task | F-CAP-01 FS-05-01 | `capture.fullscreen` via control with the one-display fixture: one PNG in Screenshots with the fixture's exact pixels and the file named in the state (task) | pass | not run | not run | 2026-12-23 |
| a monitor capture and a second fullscreen each save a file | F-CAP-02 FS-05-02 | `capture.monitor` index 0 then `capture.fullscreen`: two distinct files | pass | not run | not run | 2026-12-23 |
| a real fullscreen capture saves a file or reports the missing permission | F-CAP-01 FS-05-01 | Real macOS capture, no fake: a file is saved (Screen Recording granted) or the permission toast shows. Ignored by default: `cargo test -p sharex-desktop --features e2e --test capture_kinds -- --ignored --nocapture`. Run here: GRANTED, a JPG was saved | not run | not run | not run | 2026-11-27 |
| the tray capture menu lists the monitors and has every capture row | F-CAP-03 FS-05-04 | `tray.menu` has `1. 320x200`, Window submenu, PrintScreen, Region and Last region rows (windows are the real desktop's) | pass | not run | not run | 2026-12-23 |

## capture-overlay  (Rust: apps/desktop/tests/e2e/capture_overlay.rs · card R5-18 · $TS: apps/desktop/e2e/capture-overlay.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a quick drag saves exactly the dragged rectangle | | | pass | not run | not run | 2026-12-23 |
| an annotation drawn in the overlay is flattened into the saved file | | | pass | not run | not run | 2026-12-23 |
| the overlay appears within 150 ms of the request | | | not run | not run | not run | 2026-12-18 |
| a double click inside the selection confirms it | | | pass | not run | not run | 2026-12-23 |
| a right click with nothing selected cancels | | | pass | not run | not run | 2026-12-23 |
| a right press while creating cancels only the creation | | | pass | not run | not run | 2026-12-23 |
| a tiny drag on a window captures the window | | | pass | not run | not run | 2026-12-23 |
| active monitor mode shows one overlay | | | not run | not run | not run | |
| adjust mode moves the selection and enter saves it | | | pass | not run | not run | 2026-12-23 |
| arrow keys warp the cursor | | | pass | not run | not run | 2026-12-23 |
| ctrl moves the selection while it is created | | | pass | not run | not run | 2026-12-23 |
| delete and escape clear then cancel | | | pass | not run | not run | 2026-12-23 |
| dragging a resize node changes the size | | | pass | not run | not run | 2026-12-23 |
| keys in the first 500 ms are ignored | | | pass | not run | not run | 2026-12-23 |
| last region repeats the last rectangle | | | pass | not run | not run | 2026-12-23 |
| last region without a memory opens the overlay | | | pass | not run | not run | 2026-12-23 |
| shift makes the selection square | | | pass | not run | not run | 2026-12-23 |
| space captures the whole virtual screen | | | pass | not run | not run | 2026-12-23 |
| tab selects the region tool and ctrl h toggles the toolbar | | | pass | not run | not run | 2026-12-23 |
| the crosshair draws lines through the pointer | | | pass | not run | not run | 2026-12-23 |
| the dim strength darkens the frame | | | pass | not run | not run | 2026-12-23 |
| the info text expands a custom format | | | pass | not run | not run | 2026-12-23 |
| the magnifier can be switched off | | | pass | not run | not run | 2026-12-23 |
| the middle button swaps the tool type | | | pass | not run | not run | 2026-12-23 |
| the selection label shows the size | | | pass | not run | not run | 2026-12-23 |
| the smallest window wins and a click captures it | | | pass | not run | not run | 2026-12-23 |
| the wheel changes the magnifier pixel count | | | pass | not run | not run | 2026-12-23 |
| tilde captures the display under the pointer | | | pass | not run | not run | 2026-12-23 |
| with control detection off only the window is found | | | pass | not run | not run | 2026-12-23 |
| with window detection off nothing is highlighted | | | pass | not run | not run | 2026-12-23 |
| x1 saves the whole virtual screen | | | pass | not run | not run | 2026-12-23 |
| x2 saves the clicked display | | | pass | not run | not run | 2026-12-23 |
| an overlay made for a capture is gone after it | F-RGN-01 PERF-SOAK | The Rust meaning of the `$TS` "overlay is made again after the idle delay": an overlay is created for one request and dropped with it, so none is kept to be refreshed. After Esc, and after a drag that saves, neither display draws an overlay (plan v6 card X3-a, guard of card G2: expected green today) | pass | not run | not run | 2026-12-23 |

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
| ui f 8 01 the checklist page lists seven rows with ffmpeg sixth | | | pass | not run | not run | 2026-12-23 |
| ui f 8 01 the ffmpeg row is not granted when no program is found | | | pass | not run | not run | 2026-12-23 |

## common-dialogs  (Rust: apps/desktop/tests/e2e/common_dialogs.rs · card R5-16 · $TS: apps/desktop/e2e/common-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an unhandled exception opens the error window and continue keeps the app | F-UI-20, UI-F-2-01, UI-F-2-02, UI-F-2-04 | A real panic (`app.panic`, D9 panic hook) opens the error window with the message and details without the secret, read-only details, Continue + Quit + Open log file and no OK; Open log file hands `ShareX-Log-yyyy-MM.txt` to the launcher and the window stays; Continue closes it and the app runs on | pass | not run | not run | 2026-12-23 |
| quit on the error window closes the app | F-UI-20, UI-F-2-03 | Quit on the error window ends the process | pass | not run | not run | 2026-12-23 |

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
| s com 02 o1 c01 c02 asks with the default value selected ok sends the typed value cancel ends the upload | S-COM-02 F-CU-06 F-UI-20 | A capture uploads through a custom uploader whose URL holds an inputbox titled "Your name" with the default "Bob" and an outputbox titled "Result" with the text "shown", against the mock host: the input box opens as "ShareX - Your name", 520 x 220, pre-filled "Bob"; typing Ada and OK sends `/upload/Ada`; the output box follows and Close ends the task; a second run with Cancel sends `/upload/` (empty text: the original `InputBox.Show` returns null and `$TS` `inputBox` returns undefined, so Cancel does not end the upload, whatever the `$TS` title says: open question). "Selected" is the next row. Red check: the input answer replaced by a fixed text gives "Timed out waiting for the typed name in the request" | pass | not run | not run | 2026-12-23 |
| s com 03 c01 c02 shows the text read only copy all puts it on the clipboard | S-COM-03 F-CU-06 F-UI-20 | Same flow with the default answered: the output box shows `shown`; Copy all puts `shown` on the clipboard (fake clipboard); Close ends a completed task. NOT VERIFIED: read-only (no hook reads the flag or the focus, and the box redraws its text each frame; the mutation `read_only: false` left an earlier typing check green, so it was removed). Red check: Copy all sending an empty text gives "Timed out waiting for the copied output" | pass | not run | not run | 2026-12-23 |
| s com 02 the default value is selected so typing replaces it | S-COM-02 F-UI-20 | Design S-COM-02 "pre-filled default value, selected"; Original `InputBoxWindow.OnOpened`: `InputTextBox.Focus(); InputTextBox.SelectAll()`. The input box opens with "Bob"; typing "Ada" without selecting first must leave "Ada". The cleanup answers the open question first (`dismiss_questions`: Cancel of the input box, then Close of the output box that follows), because `tasks.stop_all` does not end an open question (the input box is modal, as in the original). Red check: with the `render_select_all_once` call of `render_input_box` commented out the case fails with `left: "BobAda"`, `right: "Ada"` | pass | not run | not run | 2026-12-23 |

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
| rows select edit and the close button of the overlay the variable list and remove work | S-SET-01a F-SET-14 | rows select, Edit… and Cancel of the overlay, the variable buttons and Remove work | pass | not run | not run | 2026-12-23 |

## cov-c-backup  (Rust: apps/desktop/tests/e2e/cov_c_backup.rs · card R5-16 · $TS: apps/desktop/e2e/cov-c-backup.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an encrypted export with history imports back the form asks for the password offers the history and then asks for a restart | S-SET-01 F-SET-14 F-SET-15 | Ignored: needs a native file dialog answer hook and a password-encrypted export (R5-13 gap): B-19 follow-up | not run | not run | not run | |
| restart now relaunches the app and quits it | S-SET-01 F-SET-14 F-SET-15 | Ignored: needs a native file dialog answer hook and a relaunch recorder (R5-13 gap): B-19 follow-up | not run | not run | not run | |
| choosing a folder says to restart choosing the same folder again says it could not be saved | S-SET-01 F-APP-06 | First half ported as `personal_folder_chosen_in_the_folder_dialog_is_stored_and_the_dialog_says_to_restart` (app-lifecycle, red). Second half (same folder again says it could not be saved): Ignored, no flow 01 line asks for it | not run | not run | not run | |
| an export with a password keeps the secrets out of the sxb in plain text | F-SET-14 FS-02-06 | R-17 / ADR 0021. A token and the proxy password are set through `settings.set`; the export with a password has no plain secret in the file or in any unpacked entry, `Secrets.enc` opens with that password only (WrongPassword for another), and an export without a password carries no `Secrets.enc` (`hasSecrets` false). | pass | not run | not run | 2026-12-23 |
| an export with a password imports into an empty folder and the token is back in the secure store | F-SET-14 F-SET-15 FS-02-06 | The archive asks for its password (`needsPassword`), the import with it reports `secretsRestored` and `restartRequired`; the second app's own export under a new password holds the token and the proxy password; no settings file of the second app holds a secret in plain text. | pass | not run | not run | 2026-12-23 |
| an import with a wrong password is refused with import wrong password and changes nothing on disk | F-SET-15 FS-02-06 | A wrong password and a damaged bundle give `settings.import_wrong_password`, a missing password only asks for one; the personal folder (every file and its bytes) is identical before and after, no secret is restored, and the right password then changes the folder (the comparison can fail). | pass | not run | not run | 2026-12-23 |

## cov-c-custom-uploader  (Rust: apps/desktop/tests/e2e/cov_c_custom_uploader.rs · card R7-16 · $TS: apps/desktop/e2e/cov-c-custom-uploader.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| each tab shows its own section panel and the overview summarizes the endpoint | S-CU-01 F-CU-06 | Overview panel first; its endpoint summary contains `POST <mock host>/upload`; each of Request, Body, Response, Test shows its own `section-<tab>` panel and the Overview panel is gone | pass | not run | not run | 2026-12-23 |
| exporting a uploader that holds a credential opens the confirmation dialog cancel closes it | S-CU-01 F-CU-06 | Import a .sxcu with an Authorization header; Export all opens `secrets-dialog` whose message contains "will contain credentials"; Cancel closes it | pass | not run | not run | 2026-12-23 |
| the guide button opens the custom uploader documentation in the browser | S-CU-01 F-CU-06 | The guide button next to the library title makes the launcher fake record a link containing `custom-uploader` | pass | not run | not run | 2026-12-23 |
| the test tab lists a select per destination type holding the librarys uploaders | S-CU-01 F-CU-06 | Test tab image select shows "First host", lists 2 rows (First host, Second host); choosing the second shows it and saves `CustomImageUploaderSelected` 1 | pass | not run | not run | 2026-12-23 |

## cov-c-destination-editors  (Rust: apps/desktop/tests/e2e/cov_c_destination_editors.rs · card R7-16 · $TS: apps/desktop/e2e/cov-c-destination-editors.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| box browser refresh lists the folders a click picks one open folder goes in back and root go up use root folder resets the pick | S-DEST-01 F-DST-026 | Box page: before Refresh the hint "Select Refresh to load folders" shows and Open folder, Back, Root are disabled; Refresh lists only the 2 folders (not the file) with "2 folder(s)"; a click picks one and enables Open folder; Open folder goes in, Back and Root enable; Back, a double click and Root navigate; Use root folder resets the pick and disables itself | pass | not run | not run | 2026-12-23 |
| box browser refresh then a double click on a folder opens it | S-DEST-01 F-DST-026 | Box page: after Refresh a double click on a folder row opens it (the Rust list has no double click yet: real gap); split from the browser case so it does not hide the other steps | pass | not run | not run | 2026-12-23 |
| box browser with no account a failed listing shows the message in the status line | S-DEST-01 F-DST-026 | Refresh without a connected Box account shows "Connect the account first." in the browser status line instead of the hint. Must sort after the test above (the window keeps the browser state between tests) | pass | not run | not run | 2026-12-23 |
| is disabled while disconnected and asks the provider for a new token when connected | S-DEST-02 F-DST-026 | Refresh token is disabled without a saved token; with one it is enabled and a click posts to the provider token endpoint (www.box.com/api/oauth2/token), the account stays connected | pass | not run | not run | 2026-12-23 |
| selecting an ftp account shows its details removing the last account hides them | S-DEST-01 F-UP-24 | Add and select an FTP account: its detail inputs (s-dest-control-ftp-ftpaccountlist-*) show; Remove of the last account hides them | pass | not run | not run | 2026-12-23 |
| box browser with a listing choosing another page and coming back shows the initial state | S-DEST-01 F-DST-026 | Box page: after Refresh lists 2 folders, choosing Imgur and then Box again shows the initial browser (hint "Select Refresh to load folders", no folder rows, no "2 folder(s)", Open folder, Back and Root disabled); catches a window that keeps the browser state of an earlier visit (`go` of features/domain/upload/src/ui/window.rs clears it). Rust-only case; sorts after the two browser tests above | pass | not run | not run | 2026-12-23 |

## cov-c-ffmpeg-options  (Rust: apps/desktop/tests/e2e/cov_c_ffmpeg_options.rs · card R8-09 · $TS: apps/desktop/e2e/cov-c-ffmpeg-options.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-hotkeys  (Rust: apps/desktop/tests/e2e/cov_c_hotkeys.rs · card R5-17 · $TS: apps/desktop/e2e/cov-c-hotkeys.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| reset asks first and an empty list shows its message | | | pass | not run | not run | 2026-12-23 |
| the job menu opens from a row and an edited workflow has the marker | | | pass | not run | not run | 2026-12-23 |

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
| a picture capture shows the image preview surface with its size badge | S-PIPE-02, F-PIPE-23 | `$TS` cov-c-pipeline.test.ts:54. A picture capture with `ShowBeforeUploadWindow` shows the image preview surface (one `s-pipe-preview-image`, no `No preview available`) with the badge `320 × 200`. Was red in C5, fixed since: the before-upload question carried no picture, so the window drew `No preview available` and no badge | pass | not run | not run | 2026-12-23 |
| lists the presets and cancel answers the window and the task ends | S-PIPE-01, FS-14-04 | Ignored: the image effects choice window is not asked by the pipeline yet: B-14 follow-up (effects: B-24) | not run | not run | not run | |
| the capture tab lists the capture flags and the upload tab lists the upload flags | S-PIPE-01, F-PIPE-02 | The capture tab lists the capture flags (not the upload ones), the upload tab swaps to the upload flags (not the capture ones), each with its own list | pass | not run | not run | 2026-12-23 |
| without presets the window says so | S-PIPE-01, FS-14-04 | Ignored: the image effects choice window is not asked by the pipeline yet: B-14 follow-up (effects: B-24) | not run | not run | not run | |

## cov-c-service-cards  (Rust: apps/desktop/tests/e2e/cov_c_service_cards.rs · card R5-21 · $TS: apps/desktop/e2e/cov-c-service-cards.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| image shack log in needs both credentials a refused login shows the message the profile link opens | S-DEST-01 F-DST-009 F-DST-002 | ImageShack: Log in is disabled until both credentials are set; a login without a token shows the host message under the card; the profile link opens imageshack.com | pass | not run | not run | 2026-12-23 |
| pastebin card is the page card and paste ee shows get user key that opens the authorization page | S-DEST-01 F-DST-009 F-DST-002 | Pastebin has the page card; Paste.ee shows Get user key, which opens the authorization page | pass | not run | not run | 2026-12-23 |
| email and password fields enable log in a login without a key shows the failure text | S-DEST-01 F-DST-009 | puush: Log in enables once e-mail and password are typed; a login that returns no key shows the failure text | pass | not run | not run | 2026-12-23 |
| a successful login stores the key reports it and clears the password field | S-DEST-01 F-DST-009 | puush: a successful login stores the key (masked in the settings view), reports "API key retrieved" and clears the password field | pass | not run | not run | 2026-12-23 |
| pushbullet the device picker lists the saved devices picking saves the position refresh loads the list | S-DEST-01 F-DST-028 | Pushbullet: the picker lists the saved devices, picking saves the position, Refresh loads the list from the host | pass | not run | not run | 2026-12-23 |
| imgur without a connected account refresh albums is disabled and the picker is empty | S-DEST-01 F-DST-028 | Imgur: without a connected account Refresh albums is disabled and the picker is empty | pass | not run | not run | 2026-12-23 |
| log in is disabled without credentials disconnect clears a saved session | S-DEST-01 F-DST-027 | MEGA: Log in is disabled without credentials; Disconnect clears a saved session | pass | not run | not run | 2026-12-23 |
| a refused login shows mega s message under the card | S-DEST-01 F-DST-027 | MEGA: a refused login shows the service message under the card | pass | not run | not run | 2026-12-23 |
| shows the endpoint presets the console links and the preview a preset fills the endpoint | S-DEST-01 F-DST-002 | Amazon S3: the 27 endpoint presets, the console links and the live preview; a preset fills endpoint and region | pass | not run | not run | 2026-12-23 |

## cov-c-task-editors  (Rust: apps/desktop/tests/e2e/cov_c_task_editors.rs · card R5-21 · $TS: apps/desktop/e2e/cov-c-task-editors.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a workflow s task page lists every after upload flag the override switch enables them and a flag is stored | S-SET-02 F-UI-19 | Ignored: the workflow Task page opens from a hotkey row's Edit task, which needs the workflow editing flow: B-15 (pipeline and tasks E2E) | not run | not run | not run | |
| add select update and remove rows with the uploader and extension boxes | S-SET-02 F-UI-19 | Add, select, Update and Remove rows with the uploader and extension boxes | pass | not run | not run | 2026-12-23 |
| shows the summary the overlay lists the buttons adds from the menu moves up and down and shows the empty note | S-SET-02c F-UI-19 | the overlay lists the buttons, moves them up and down and removes them again | pass | not run | not run | 2026-12-23 |
| the editor validates name and path saves a program toggles it duplicates edits and removes it | S-SET-02a F-UI-19 | Ignored: the Rust editor saves through the approval overlay and has no per-row Active box, error labels or Duplicate round trip port yet: B-17 follow-up (R5-14 task settings action editor) | not run | not run | not run | |
| the page shows the editor with its list and toolbar | S-SET-02b F-UI-19 | the page shows the editor with its list and toolbar | pass | not run | not run | 2026-12-23 |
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
| an effect without properties says so | | | pass | not run | not run | 2026-12-23 |
| browse fills the assets folder and the package file from the native dialogs | | | pass | not run | not run | 2026-12-23 |
| close closes the window | | | pass | not run | not run | 2026-12-23 |
| load from clipboard takes the picture on the clipboard | | | pass | not run | not run | 2026-12-23 |
| open image replaces the sample with the chosen picture | | | pass | not run | not run | 2026-12-23 |
| save image writes the effected picture where the dialog says | | | pass | not run | not run | 2026-12-23 |
| the gradient editor of draw border edits direction and colour stops | | | pass | not run | not run | 2026-12-23 |
| the page button opens the image effects documentation in the browser | | | pass | not run | not run | 2026-12-23 |
| the presets effects and preview panels are there the preview area is idle once rendered | | | pass | not run | not run | 2026-12-23 |
| upload image sends the effected picture through a normal image task | | | not run | not run | not run | |

## cov-d-main-window  (Rust: apps/desktop/tests/e2e/cov_d_main_window.rs · card R5-20 · $TS: apps/desktop/e2e/cov-d-main-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a running upload s tile has a progress bar that goes away when the task completes | S-SHELL-01, F-UI-01 | Progress bar while uploading, gone on completion. Ignored: needs capture fake (R5-10) and upload (R7-13) | not run | not run | not run | |
| a video file s tile has the play badge and its right click opens the task menu | S-SHELL-01, F-UI-01 | A video file's tile has the play badge (the image tiles do not) and its right click opens the task menu | pass | not run | not run | 2026-12-23 |
| shows the title bar with the app name and with no tasks the configured hotkeys as tips | S-SHELL-01, F-UI-01 | Title "ShareX", empty state with its hint, no grid. The per-hotkey rows are in shell-main-window c13 | pass | not run | not run | 2026-12-23 |
| the run action submenu lists the actions and runs the chosen program on the file | | | pass | not run | not run | 2026-12-23 |
| the accent colour of the theme options colours the title bar logo | | | pass | not run | not run | 2026-12-23 |

## cov-d-pin-options  (Rust: apps/desktop/tests/e2e/cov_d_pin_options.rs · card R6-07 · $TS: apps/desktop/e2e/cov-d-pin-options.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| shows the defaults saves edited values and loads them again cancel keeps the saved ones | | | pass | not run | not run | 2026-12-23 |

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
| the hero note names the platform | S-SHELL-05 F-APP-09 | the hero note names the platform | pass | not run | not run | 2026-12-23 |
| theme and accent pickers save the choice the follow system switches lock them | S-SHELL-05 F-APP-09 | theme and accent pickers save the choice; the follow-system switches lock them | pass | not run | not run | 2026-12-23 |
| the run at startup switch reads and changes the startup integration | S-SHELL-05 F-APP-09 | Ignored: the switch is disabled: the e2e build does not swap in the fake OS integration (`SHAREX_E2E_FAKE_INTEGRATION` is not consumed): B-51 | not run | not run | not run | |
| the startup switch flips on a click and flips back | UI-S-03-01 S-SHELL-05 F-APP-09 | the startup switch of the rebuilt screen flips on a click and flips back, against the in-memory integration (`SHAREX_E2E_FAKE_INTEGRATION`): it starts off and enabled, the OS answer is read back every frame | pass | not run | not run | 2026-12-23 |

## cov-d-toast-viewer  (Rust: apps/desktop/tests/e2e/cov_d_toast_viewer.rs · card R5-19 · $TS: apps/desktop/e2e/cov-d-toast-viewer.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| holds the picture the wheel over the stage steps to the next picture of the folder | S-VIEW-01, F-VIEW-01 | Ignored: the image viewer window is not built yet: B-28 | pass | not run | not run | 2026-12-23 |
| the completion toast of an uploaded picture shows the picture as its thumbnail | S-SHELL-08, F-TASK-07 | `$TS` cov-d-toast-viewer.test.ts:42. The completion toast of an uploaded picture (mock host) draws the picture as its thumbnail: an Image node of the picture's 2:1 shape (a 64 × 32 file reads 68 × 34 points). NOT VERIFIED: the decoded pixels (the tree has the node and its size only). Red proofs: expected shape 1:1 fails; production mutation (`toast_params` without `imagePath`) fails | pass | not run | not run | 2026-12-23 |
| the toast is 400 by 68 and its window grows by the button row while hovered | UI-S-03-03, S-SHELL-08 | The toast window of a file toast is 400 x 68 points (read from the pixels of its screenshot over the stated scale); the pointer over it makes it 400 x 103 (the 35 point button row), the pointer away makes it 400 x 68 again. Source: old picture `s-shell-08` (400 x 68), `$TS` `.toast .actions` shown on hover only | pass | not run | not run | 2026-12-23 |

## cov-d-update  (Rust: apps/desktop/tests/e2e/cov_d_update.rs · card R9-14 · $TS: apps/desktop/e2e/cov-d-update.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-e-editor-canvas  (Rust: apps/desktop/tests/e2e/cov_e_editor_canvas.rs · card R6-07 · $TS: apps/desktop/e2e/cov-e-editor-canvas.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a click just below a text being typed starts a third text instead of appending to the open box | | | pass | not run | not run | 2026-12-23 |
| apply crop crops to the region cancel drops it and keeps the picture | | | pass | not run | not run | 2026-12-23 |
| click a type first click b type second ctrl enter two text annotations at the two points | | | pass | not run | not run | 2026-12-23 |
| delete removes the selection delete all clears every annotation both are disabled when they cannot act | | | pass | not run | not run | 2026-12-23 |
| enter adds a line a click outside finishes the text which stays drawn at its place and can be moved and edited | | | pass | not run | not run | 2026-12-23 |
| right click lists every command with its shortcut hint the scrim and a command close it | | | pass | not run | not run | 2026-12-23 |
| right click on image effects lists the favourite effects choosing one applies it | | | pass | not run | not run | 2026-12-23 |
| shows the zoom list and the standalone actions the zoom choice changes the canvas zoom | | | pass | not run | not run | 2026-12-23 |
| speech balloon a drag or a plain click each start a new balloon with its own text | | | pass | not run | not run | 2026-12-23 |
| the file menu lists new open save save as and exit exit closes the editor | | | pass | not run | not run | 2026-12-23 |

## cov-e-editor-panels  (Rust: apps/desktop/tests/e2e/cov_e_editor_panels.rs · card R6-07 · $TS: apps/desktop/e2e/cov-e-editor-panels.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an effect with parameters opens the dialog with its controls over a modal scrim a click on the scrim cancels | | | pass | not run | not run | 2026-12-23 |
| auto crop the tolerance slider is in the dialog apply crops the uniform border | | | pass | not run | not run | 2026-12-23 |
| browse shows the chosen picture s path the colour picker offers pick color from screen | | | not run | not run | not run | |
| lists the groups right click adds removes a favourite and removes a recent entry | | | pass | not run | not run | 2026-12-23 |
| move down puts a tool below its successor the last row s button is disabled | | | pass | not run | not run | 2026-12-23 |
| resize canvas the side fields and the colour grow the canvas | | | pass | not run | not run | 2026-12-23 |
| resize image keep ratio ties height to width off decouples them cancel changes nothing | | | pass | not run | not run | 2026-12-23 |
| rotate custom angle the angle and the resize to fit switch decide the new size | | | pass | not run | not run | 2026-12-23 |
| the emoji summary follows the search and the group the insert dialog closes with its x | | | pass | not run | not run | 2026-12-23 |
| the manipulations panel of the old design is not mounted operations run from the effects browser | | | pass | not run | not run | 2026-12-23 |
| with no recent files the hint shows the x closes the editor | | | pass | not run | not run | 2026-12-23 |
| browse shows the chosen picture s path | | | pass | not run | not run | 2026-12-23 |
| the colour picker offers pick color from screen | | | not run | not run | not run | |

## cov-e-navigation  (Rust: apps/desktop/tests/e2e/cov_e_navigation.rs · card R5-20 · $TS: apps/desktop/e2e/cov-e-navigation.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a submenu s flyout lists its items opening another row replaces it escape closes | S-SHELL-02, F-UI-08 | Capture flyout lists its items; another row replaces it; Escape closes | pass | not run | not run | 2026-12-23 |
| s shell 03 the tools grid has a cell per tool with its button clicking outside closes the grid | S-SHELL-03 | Tools grid cells with their buttons; an outside press closes it. PARTIAL: edit mode pending (R5-09 follow-up) | pass | not run | not run | 2026-12-23 |
| with capture open hovering tools closes it and opens the tools grid hovering a plain row closes the popup | S-SHELL-02, F-UI-08 | Hover switches popups (`ui.hoverId`); a plain row closes the popup | pass | not run | not run | 2026-12-23 |
| without an open popup hovering opens nothing the window blur closes an open popup | S-SHELL-02, F-UI-08 | Hover alone opens nothing; `ui.blur` closes an open popup | pass | not run | not run | 2026-12-23 |
| ui f 5 01 the tools flyout row animated gif maker opens the gif maker window | | | pass | not run | not run | 2026-12-23 |
| ui f 5 02 the tools flyout row index folder opens the directory indexer window | | | pass | not run | not run | 2026-12-23 |

Flake fixed (macOS, 2026-11-27): with more than one test thread the first tests of a file launched two apps at once; their window focus fights closed the popups under test. `run_test` now serialises the launch (`sx-e2e-client` `parallel_first_uses_launch_one_session`); 8 parallel runs of this file and `shell_main_window` passed, 4/4 each.

## custom-uploader  (Rust: apps/desktop/tests/e2e/custom_uploader.rs · card R7-16 · $TS: apps/desktop/e2e/custom-uploader.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an empty url template uses the body an error message template maps the error a body that is not json says so | FS-09-04 FS-09-11 F-CU-08 | Empty URL template: the response body `https://mock.example/plain.png` lands on the clipboard; ErrorMessage `{json:error.message}` puts "Quota exceeded" in the failed task's response window; a non-JSON body for a `{json:...}` template says "Invalid JSON response from" | pass | not run | not run | 2026-12-23 |
| an image multipart without a form name fails before sending a text multipart without one sends only its arguments | FS-09-04 FS-09-11 F-CU-08 | Image multipart with an empty FileFormName: task failed, no request reaches the host, the capture file is kept; text multipart without one sends the `kind` argument and no file part | pass | not run | not run | 2026-12-23 |
| an imported authorization header goes to the secure store not the json exporting it warns before writing the credential | FS-09-07 FS-09-08 F-CU-01 F-CU-09 F-CU-11 | Imported `Authorization: Bearer e2e-very-secret` is absent from UploadersConfig.json; Export all warns ("will contain credentials"); Cancel writes nothing; Continue writes Secret.sxcu containing the credential | pass | not run | not run | 2026-12-23 |
| data bodies input is json escaped in a json body and xml escaped in an xml body other braces stay text | FS-09-01 FS-09-03 FS-09-05 F-CU-04 F-CU-07 | Clipboard text with quotes, angle brackets and an ampersand: the JSON body parses back to the same text and keeps `{json:x}` as text; the XML body has `&lt;b&gt;` and `&amp;` and no raw `<b>` | pass | not run | not run | 2026-12-23 |
| every editor tab edits its fields capabilities method parameters headers body types response templates and variable menus | S-CU-01 FS-09-10 F-CU-02 F-CU-03 | Overview capability URLSharingService saved; Request method PUT, parameter and header rows, `{input}` from the URL variable menu; Body file form name, JSON data Beautify/Minify, Binary shows no fields; Response templates saved. Was red until fixed: `Parameters` and `Headers` were saved as `{}` in UploadersConfig.json, because the whole dictionaries went to the secure store instead of only the values named Authorization/token/key/secret/password (flow 09 secrets section) | pass | not run | not run | 2026-12-23 |
| form text json url shortener and binary file bodies have their content types and payloads | FS-09-01 FS-09-03 FS-09-05 F-CU-04 F-CU-07 | Form text: urlencoded `text=form & text`; binary file `data.zip`: raw bytes with application/zip; JSON shortener (URL given to the job): `{"long": url}` as application/json. Was red until fixed: the `ShortenURL` job with a URL on the clipboard shortened it at once, while flow 08 section 5 says the job opens the shorten dialog prefilled from the clipboard (S-UPL-03), so the `url-upload` window never opened | pass | not run | not run | 2026-12-23 |
| importing old files a query string moves into parameters a 13x files dollar syntax is migrated and uploads a 1231 file is refused | FS-09-06 FS-09-12 F-CU-10 | 12.3.1 file refused ("Unsupported custom uploader", nothing added); 15.0 file's URL query moves into Parameters (one `?`, a=1, b=kept); 13.1 file's `$json:link$` is migrated and uploads (clipboard `https://mock.example/old.png`). The picker fake answers one file, so the files `$TS` hands to one picker are separate picks | pass | not run | not run | 2026-12-23 |
| imports sxcu files by the picker export all writes them back and a re import is equal | FS-09-07 FS-09-08 F-CU-01 F-CU-09 F-CU-11 | Import Round trip.sxcu through the picker; Export all into a chosen folder writes exactly [Round trip.sxcu] with Name, DestinationType "ImageUploader, FileUploader", RequestURL, FileFormName "f", URL "{json:url}" and no Headers or ThumbnailURL; importing it again gives an equal second item | pass | not run | not run | 2026-12-23 |
| multipart image the file goes as the form name filename is url encoded in the url only parameters and arguments are sent | FS-09-01 FS-09-03 FS-09-05 F-CU-04 F-CU-07 | Capture named "Screen shot": request path `/shape/Screen%20shot.png`, query b="two words"; multipart part `name="file"; filename="Screen shot.png"` and argument `note` = `name=Screen shot.png` (not encoded) | pass | not run | not run | 2026-12-23 |
| new duplicate remove search and clear all edit the library saved on disk | S-CU-01 FS-09-10 F-CU-02 F-CU-03 | New, Duplicate, Remove, search ("1 of 2", "No uploaders match this search.") and Clear all (Cancel keeps item-0, Yes empties) with their status lines; the saved file no longer holds first.example.com | pass | not run | not run | 2026-12-23 |
| opening a sxcu from the os no only adds it cancel imports nothing | FS-09-13 F-CU-09 F-INT-09 | A launch with `-CustomUploader <file>` asks Yes/No/Cancel (S-COM-01): No adds the uploader, Cancel imports nothing. Was red until fixed: the deferred `import-custom-uploader` intent had no handler, so no question opened | pass | not run | not run | 2026-12-23 |
| opening a sxcu from the os yes adds it and makes it the active uploader for its types switching the default destinations | FS-09-13 F-CU-09 F-INT-09 | A launch with `-CustomUploader <file>` asks "Would you like to set \"Opened\" as the active custom uploader for images/urls?"; Yes adds it and sets ImageDestination CustomImageUploader. Was red until fixed: the deferred `import-custom-uploader` intent had no handler, so no question opened | pass | not run | not run | 2026-12-23 |
| opens from the main navigation at 1120 by 760 with the empty library and the applied immediately status | S-CU-01 FS-09-10 F-CU-02 F-CU-03 | Window "ShareX - Custom uploader settings" opens at 1120 x 760 with "Create a custom uploader or import an .sxcu file.", "Select an uploader to edit", "0 uploaders", "Changes are applied immediately." and Duplicate, Remove, Clear all disabled. NOT VERIFIED: minimum size 900 x 620 and `resizable` (Stage F F1: no minimum size in the window spec) | pass | not run | not run | 2026-12-23 |
| select asks through the parser select window one button per option in a sharex select window the clicked option goes into the request | S-DEST-06 FS-09-02 F-CU-06 F-UI-20 | `{select:alpha\ | pass | gamma}` in the request URL opens a "ShareX - Select" window (`s-dest-06`) with one button per option; clicking beta sends `/upload/beta` and the task completes. RED (known production gap, plan step C4): no select window exists, `{select:...}` becomes empty and the request goes to `/upload/`. NOT VERIFIED: `resizable == false` | fail | 2026-12-23 |
| test runs each destination type against the mock host and shows the response the text test asks for its text first | S-CU-01 FS-09-10 F-CU-02 F-CU-03 | Image test posts once to the mock host and the result dialog shows "URL: https://mock.example/x.png" with status "Test completed."; text test asks for the text first (Cancel runs nothing), the typed text reaches the host; a 500 host gives "Test failed." | pass | not run | not run | 2026-12-23 |
| the url syntax overlay opens with the sample response and the result url template evaluates live and close returns | S-CU-01a F-CU-06 FS-09-10 | Overlay defaults (sample response with `link`, expression `{json:data.link}`, result `https://example.com/image.png`); changing the expression to `{json:status}` gives 200, the response to `{"status": 404}` gives 404; Close detaches the overlay and leaves the Result URL template empty | pass | not run | not run | 2026-12-23 |
| opening a sxcu from the os that cannot be read or is not supported asks nothing and shows the reason | FS-09-13 F-CU-09 F-INT-09 | `$TS` `import-custom-uploader` handler: a launch with `-CustomUploader <file>` for a missing file shows `The custom uploader file could not be read.`, for a 12.0.0 file `Unsupported custom uploader: Mine`; each as the error message box with only OK (no Yes/No/Cancel), and after OK the library is empty and nothing was saved | pass | not run | not run | 2026-12-23 |

## destination-account-files  (Rust: apps/desktop/tests/e2e/destination_account_files.rs · card R7-16 · $TS: apps/desktop/e2e/destination-account-files.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| mediafire gets a session token posts the file polls the upload and copies the quick key link | F-DST-034 | In order: POST get_session_token.php, POST upload/simple.php, POST upload/poll_upload.php; the clipboard holds `http://www.mediafire.com/view/qk1` | pass | not run | not run | 2026-12-23 |
| pushbullet requests the upload posts the file to the slot then pushes it and copies the push link | F-DST-035 | In order: POST v2/upload-request with `Basic` of `pbk:`, POST to the answered slot, POST v2/pushes with `Basic` of `pbk:`; the clipboard holds `https://www.pushbullet.com/pushes?push_iden=push1` | pass | not run | not run | 2026-12-23 |
| sendspace asks the anonymous upload info then posts the file and copies the file page link | F-DST-036 | In order: GET api.sendspace.com/rest/, POST to the answered upload URL; the clipboard holds `http://www.sendspace.com/file/abc123` | pass | not run | not run | 2026-12-23 |

## destination-cloud-files  (Rust: apps/desktop/tests/e2e/destination_cloud_files.rs · card R7-16 · $TS: apps/desktop/e2e/destination-cloud-files.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| onedrive creates the upload session puts the file then creates the share link and copies it | F-DST-023 | With a connected account (token valid for an hour), in order: POST createUploadSession with `Bearer od-token`, PUT to the session URL, POST createLink with `Bearer od-token`; the clipboard holds `https://1drv.ms/u/shared` | pass | not run | not run | 2026-12-23 |
| box posts the file with the bearer token then shares the answered file and copies the link | F-DST-026 | In order: POST to upload.box.com files/content and PUT to api.box.com files/file9, both with `Bearer box-token`; the clipboard holds `https://app.box.com/s/abc` | pass | not run | not run | 2026-12-23 |
| google cloud storage posts the object with the bearer token and copies the public object url | F-DST-029 | The POST to the bucket upload route carries `Bearer gcs-token`; the clipboard holds `https://storage.googleapis.com/my-bucket/report.bin` | pass | not run | not run | 2026-12-23 |
| azure storage puts the blob signed with the shared key and copies the blob url | F-DST-030 | The PUT to acct.blob.core.windows.net/shots/report.bin carries an `Authorization` that contains `SharedKey acct:` (signed with the base64 account key); the clipboard holds `https://acct.blob.core.windows.net/shots/report.bin` | pass | not run | not run | 2026-12-23 |
| backblaze b2 authorizes looks up the bucket asks the upload url posts the file and copies the download link | F-DST-031 | In order: GET b2_authorize_account with `Basic` of `keyid:appkey`, POST b2_list_buckets and b2_get_upload_url with `auth-tok`, POST to the pod upload URL with `up-tok`; the clipboard holds `https://f001.b2.example/file/bucket1/report.bin` | pass | not run | not run | 2026-12-23 |

## destination-file-hosts  (Rust: apps/desktop/tests/e2e/destination_file_hosts.rs · card R7-16 · $TS: apps/desktop/e2e/destination-file-hosts.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| puush posts the file with the api key and copies the answered link | F-DST-025 | `report.bin` is uploaded with `jobs.run FileUpload`; the POST to puush.me/api/up has `k=pk1` and the file name `report.bin`; the clipboard holds `http://puush.me/abc` (second field of the answer) | pass | not run | not run | 2026-12-23 |
| hostr posts the file with basic authentication and copies the answered href | F-DST-037 | The POST to api.hostr.co/file carries `Authorization: Basic` of `me@example.org:pw`; the clipboard holds the answered `href` `https://hostr.co/h1` | pass | not run | not run | 2026-12-23 |
| lambda puts the file with the api key and copies the upload url with the answered path | F-DST-038 | The PUT to lbda.net/api/upload has `api_key=lk`; the clipboard holds the upload URL plus the answered path `https://lbda.net/f/abc` | pass | not run | not run | 2026-12-23 |
| imgfish posts the file with the id length and the api key header and copies the answered link | F-DST-039 | The POST to img.fish/up has `length=10` and header `X-API-Key: ik`; the clipboard holds `https://img.fish/abc` | pass | not run | not run | 2026-12-23 |
| pomf posts the file as files and copies the result url with the answered file | F-DST-040 | The POST to the configured upload URL has the multipart field `files[]`; the clipboard holds the result URL plus the answered file `https://cdn.example.org/abc.txt` | pass | not run | not run | 2026-12-23 |
| uguu posts the file as files with the text output and copies the answered text | F-DST-041 | The POST to uguu.se/upload.php has `output=text` and the multipart field `files[]`; the clipboard holds the answered text `https://a.uguu.se/abc.txt` | pass | not run | not run | 2026-12-23 |
| sul posts the file with the api key and wizard and copies the link built from the answer | F-DST-044 | The POST to s-ul.eu/api/v1/upload has `key=sk` and `wizard=true`; the clipboard holds the link built from protocol, domain, filename and extension `https://s-ul.eu/ab.txt` | pass | not run | not run | 2026-12-23 |
| lobfile posts the file with the api key and copies the answered url | F-DST-045 | The POST to lobfile.com/api/v3/upload has `api_key=lbk`; the clipboard holds the answered URL `https://lobfile.com/f/1` | pass | not run | not run | 2026-12-23 |
| transfersh posts the file as file and copies the answered link | F-DST-046 | The POST to transfer.sh/ has the multipart field `file`; the clipboard holds the answered link with its trailing newline trimmed `https://transfer.sh/abc/report.bin` | pass | not run | not run | 2026-12-23 |

## destination-hosted-files  (Rust: apps/desktop/tests/e2e/destination_hosted_files.rs · card R7-16 · $TS: apps/desktop/e2e/destination-hosted-files.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| owncloud puts the file with basic authentication then creates the share and copies its url | F-DST-032 | In order: PUT to the WebDAV path `/Shots/report.bin` with `Authorization: Basic` of `me:pw`, then the share POST with `OCS-APIRequest: true`; the clipboard holds `https://cloud.example.org/s/tok` | pass | not run | not run | 2026-12-23 |
| immich posts the asset with the api key and copies the photo page of the asset id | F-DST-033 | The POST to photos.example.org/api/assets carries `x-api-key: imk`; the clipboard holds the photo page of the asset id `https://photos.example.org/photos/asset-1` | pass | not run | not run | 2026-12-23 |
| seafile asks the upload link posts the file then creates the shared link and copies its location | F-DST-042 | In order: GET of the upload link with `Authorization: Token tok`, POST to the answered upload URL, PUT of the shared link; the clipboard holds the answered `Location` `https://sea.example.org/f/shared1/` | pass | not run | not run | 2026-12-23 |
| streamable posts the video with basic authentication then polls the shortcode and copies the page url | F-DST-043 | In order: POST to api.streamable.com/upload with `Authorization: Basic` of `me@example.org:pw`, then GET of videos/sc1; the clipboard holds `https://streamable.com/sc1` | pass | not run | not run | 2026-12-23 |
| plik creates the upload with the api token then posts the file with the upload token and copies the file url | F-DST-047 | In order: POST to /upload with `X-PlikToken: plk`, then POST to /file/up1/f1/report.bin with `X-UploadToken: utok`; the clipboard holds `https://plik.example.org/file/up1/f1/report.bin` | pass | not run | not run | 2026-12-23 |

## destination-image-hosts  (Rust: apps/desktop/tests/e2e/destination_image_hosts.rs · card R7-16 · $TS: apps/desktop/e2e/destination-image-hosts.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| flickr uploads the photo with oauth and title and copies the largest size link | F-DST-003 | The capture is saved as shot.png and uploaded through the real engine; the POST to up.flickr.com/services/upload/ has the `photo` form field, `shot.png`, `oauth_consumer_key=ck`, `oauth_token=ut` and `title=My shot` (query or form field); the size lookup answer picks the biggest size and the clipboard holds `https://farm.example/big.png` | pass | not run | not run | 2026-12-23 |
| photobucket uploads to the account subdomain with album and type and copies the image link | F-DST-004 | The capture is saved as shot.png and uploaded through the real engine; the POST to the account subdomain `api1.pb.example.org/album/!/upload` has the `uploadfile` field, `id=album1`, `type=image` and `oauth_consumer_key=ck`; the clipboard holds `https://pb.example.org/i.png` | pass | not run | not run | 2026-12-23 |
| chevereto uploads the source with key and format and copies the direct image link | F-DST-005 | The capture is saved as shot.png and uploaded through the real engine; the POST to the configured API URL has the `source` field, `key=chk` and `format=json`; the clipboard holds `https://chev.example.org/i.png` | pass | not run | not run | 2026-12-23 |
| vgyme uploads the file with the user key and copies the image link | F-DST-006 | The capture is saved as shot.png and uploaded through the real engine; the POST to vgy.me/upload has the `file` field and `userkey=vk`; the clipboard holds `https://i.vgy.me/abc.png` | pass | not run | not run | 2026-12-23 |

## destination-sharing  (Rust: apps/desktop/tests/e2e/destination_sharing.rs · card R7-16 · $TS: apps/desktop/e2e/destination-sharing.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| facebook opens the share page with the uploaded link encoded in it | F-DST-067 | The task picks Facebook as the sharing service; after the capture is saved and uploaded to the mock host the launcher fake got a URL starting `https://www.facebook.com/sharer/sharer.php?u=` whose first query member, decoded, holds the uploaded address `<mock host>/i/shot.png`. Was red until fixed: `Ports.open_url` was not wired in the upload engine, so `sharing::open_page` recorded "Opening a browser is not available on this platform.", the launcher fake got no URL and the task completed with 1 error | pass | not run | not run | 2026-12-23 |
| reddit opens the share page with the uploaded link encoded in it | F-DST-068 | The task picks Reddit as the sharing service; after the capture is saved and uploaded to the mock host the launcher fake got a URL starting `https://www.reddit.com/submit?url=` whose first query member, decoded, holds the uploaded address `<mock host>/i/shot.png`. Was red until fixed: `Ports.open_url` was not wired in the upload engine, so `sharing::open_page` recorded "Opening a browser is not available on this platform.", the launcher fake got no URL and the task completed with 1 error | pass | not run | not run | 2026-12-23 |
| pinterest opens the share page with the uploaded link encoded in it | F-DST-069 | The task picks Pinterest as the sharing service; after the capture is saved and uploaded to the mock host the launcher fake got a URL starting `https://pinterest.com/pin/create/button/?url=` whose first query member, decoded, holds the uploaded address `<mock host>/i/shot.png`. Was red until fixed: `Ports.open_url` was not wired in the upload engine, so `sharing::open_page` recorded "Opening a browser is not available on this platform.", the launcher fake got no URL and the task completed with 1 error | pass | not run | not run | 2026-12-23 |
| tumblr opens the share page with the uploaded link encoded in it | F-DST-070 | The task picks Tumblr as the sharing service; after the capture is saved and uploaded to the mock host the launcher fake got a URL starting `https://www.tumblr.com/share?v=3&u=` whose first query member, decoded, holds the uploaded address `<mock host>/i/shot.png`. Was red until fixed: `Ports.open_url` was not wired in the upload engine, so `sharing::open_page` recorded "Opening a browser is not available on this platform.", the launcher fake got no URL and the task completed with 1 error | pass | not run | not run | 2026-12-23 |
| linkedin opens the share page with the uploaded link encoded in it | F-DST-071 | The task picks LinkedIn as the sharing service; after the capture is saved and uploaded to the mock host the launcher fake got a URL starting `https://www.linkedin.com/shareArticle?url=` whose first query member, decoded, holds the uploaded address `<mock host>/i/shot.png`. Was red until fixed: `Ports.open_url` was not wired in the upload engine, so `sharing::open_page` recorded "Opening a browser is not available on this platform.", the launcher fake got no URL and the task completed with 1 error | pass | not run | not run | 2026-12-23 |
| stumbleupon opens the share page with the uploaded link encoded in it | F-DST-072 | The task picks StumbleUpon as the sharing service; after the capture is saved and uploaded to the mock host the launcher fake got a URL starting `http://www.stumbleupon.com/submit?url=` whose first query member, decoded, holds the uploaded address `<mock host>/i/shot.png`. Was red until fixed: `Ports.open_url` was not wired in the upload engine, so `sharing::open_page` recorded "Opening a browser is not available on this platform.", the launcher fake got no URL and the task completed with 1 error | pass | not run | not run | 2026-12-23 |
| delicious opens the share page with the uploaded link encoded in it | F-DST-073 | The task picks Delicious as the sharing service; after the capture is saved and uploaded to the mock host the launcher fake got a URL starting `https://delicious.com/save?v=5&url=` whose first query member, decoded, holds the uploaded address `<mock host>/i/shot.png`. Was red until fixed: `Ports.open_url` was not wired in the upload engine, so `sharing::open_page` recorded "Opening a browser is not available on this platform.", the launcher fake got no URL and the task completed with 1 error | pass | not run | not run | 2026-12-23 |
| vk opens the share page with the uploaded link encoded in it | F-DST-074 | The task picks VK as the sharing service; after the capture is saved and uploaded to the mock host the launcher fake got a URL starting `https://vk.com/share.php?url=` whose first query member, decoded, holds the uploaded address `<mock host>/i/shot.png`. Was red until fixed: `Ports.open_url` was not wired in the upload engine, so `sharing::open_page` recorded "Opening a browser is not available on this platform.", the launcher fake got no URL and the task completed with 1 error | pass | not run | not run | 2026-12-23 |
| google image search opens the share page with the uploaded link encoded in it | F-DST-076 | The task picks GoogleImageSearch as the sharing service; after the capture is saved and uploaded to the mock host the launcher fake got a URL starting `https://lens.google.com/uploadbyurl?url=` whose first query member, decoded, holds the uploaded address `<mock host>/i/shot.png`. Was red until fixed: `Ports.open_url` was not wired in the upload engine, so `sharing::open_page` recorded "Opening a browser is not available on this platform.", the launcher fake got no URL and the task completed with 1 error | pass | not run | not run | 2026-12-23 |
| bing visual search opens the share page with the uploaded link encoded in it | F-DST-077 | The task picks BingVisualSearch as the sharing service; after the capture is saved and uploaded to the mock host the launcher fake got a URL starting `https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:` whose first query member, decoded, holds the uploaded address `<mock host>/i/shot.png`. Was red until fixed: `Ports.open_url` was not wired in the upload engine, so `sharing::open_page` recorded "Opening a browser is not available on this platform.", the launcher fake got no URL and the task completed with 1 error | pass | not run | not run | 2026-12-23 |
| pushbullet pushes the uploaded link to the selected device | F-DST-075 | With a Pushbullet key and device `dev1` configured and the service picked, the POST to api.pushbullet.com/v2/pushes holds `dev1`, the push type `link` and the uploaded address | pass | not run | not run | 2026-12-23 |
| email asks for the recipient before anything is sent | F-DST-066 | With SMTP settings and the Email service picked, the send-email window (`s-dest-03`) opens for the link with its address field (`s-dest-03-to`); Cancel ends the task and the queue goes idle. NOT VERIFIED: the placeholder `name@example.com` of the address field (the tree does not publish placeholders) | pass | not run | not run | 2026-12-23 |
| a clipboard url is shared without uploading anything and without a completion toast | F-UP-18 | With ClipboardUploadShareURL on and Reddit picked, a URL on the clipboard run through the ClipboardUpload job opens the Reddit share page with that URL, uploads nothing to the mock host and shows no completion toast. Was red until fixed: `tasks.job_clipboard` sent every clipboard URL to `tasks.job_shorten` and no feature read ClipboardUploadShareURL, so a shorten task named `url` completed and no share page opened | pass | not run | not run | 2026-12-23 |
| a custom sharing service sends the uploaded link to the users sharing url | F-DST-078 | With a custom URLSharingService uploader (GET https://share.example.org/go with parameter `u={input}`) picked, the request at share.example.org/go carries the uploaded address | pass | not run | not run | 2026-12-23 |
| the custom uploader takes an image a text a file and a url to shorten each as its own request | F-DST-007 F-DST-019 F-DST-051 F-DST-065 | The custom uploader gets, each as its own request: the capture as `shot.png`, the clipboard text as a `.txt`, `report.bin` as a file, and the clipboard URL through the Shorten window (Enter) to the custom shortener; the clipboard holds `<mock host>/s/1` and every task is completed | pass | not run | not run | 2026-12-23 |
| an image or text sent to the file uploader destination goes to the file destination | F-DST-008 F-DST-020 | With image and text destinations FileUploader and both file destinations the custom file uploader, a capture and a clipboard text both reach the mock host (2 uploads) | pass | not run | not run | 2026-12-23 |
| a shared folder copies the file into the folder and copies the address built from its web home | F-DST-049 | With a SharedFolder account (web home `https://files.example.org/pub`), uploading `folder.bin` copies it into the account folder with its body and copies `https://files.example.org/pub/folder.bin`. Was red until fixed: `Ports.files` was not wired in the upload engine, so `shared_folder::upload` had no local-files port, no file was copied and the task failed (1 error) | pass | not run | not run | 2026-12-23 |

## destination-shorteners  (Rust: apps/desktop/tests/e2e/destination_shorteners.rs · card R7-16 · $TS: apps/desktop/e2e/destination-shorteners.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| isgd gets the simple format with the url and copies the answered short link | F-DST-053 | Clipboard URL `https://example.com/a/very/long/url` goes through the Shorten URL window (prefilled, Enter submits); the GET to is.gd/create.php holds `format=simple` and `url=https://example.com` (decoded); the clipboard holds the answered `https://is.gd/abc` | pass | not run | not run | 2026-12-23 |
| vgd gets the simple format and copies the answered short link | F-DST-054 | The GET to v.gd/create.php holds `format=simple`; the clipboard holds the answered `https://v.gd/xyz` | pass | not run | not run | 2026-12-23 |
| tinyurl gets the url and copies the answered short link | F-DST-055 | The GET to tinyurl.com/api-create.php holds `url=https://example.com`; the clipboard holds the answered `https://tinyurl.com/t1` | pass | not run | not run | 2026-12-23 |
| turl gets the url and copies the link built from the success code | F-DST-056 | The GET to turl.ca/api.php holds `url=`; the answer `SUCCESS:q9` becomes `http://turl.ca/q9` on the clipboard | pass | not run | not run | 2026-12-23 |
| yourls posts the signature and the shorturl action and copies the answered short link | F-DST-057 | With the API URL and signature `sig1` configured, the POST to y.example.org/yourls-api.php holds `sig1` and `shorturl`; the clipboard holds `https://y.example.org/k` | pass | not run | not run | 2026-12-23 |
| qr net gets the longurl and copies the url of the answered json | F-DST-058 | The GET to qr.net/api/short holds `longurl=`; the clipboard holds the `url` of the answered JSON, `http://qr.net/q` | pass | not run | not run | 2026-12-23 |
| vurl gets the url and copies the answered short link | F-DST-059 | The GET to vurl.com/api.php holds `url=`; the clipboard holds the answered `http://vurl.com/v1` | pass | not run | not run | 2026-12-23 |
| two gp gets the longurl and copies the url of the answered json | F-DST-060 | The GET to 2.gp/api/short holds `longurl=`; the clipboard holds the `url` of the answered JSON, `http://2.gp/g` | pass | not run | not run | 2026-12-23 |
| polr gets the key and the url from the configured api and copies the answered short link | F-DST-061 | With host and key `pk` configured, the GET to polr.example.org/api/v2/action/shorten holds `key=pk` and `url=`; the clipboard holds `https://polr.example.org/p` | pass | not run | not run | 2026-12-23 |
| firebase posts the key and the link domain and copies the answered short link | F-DST-062 | The POST to firebasedynamiclinks.googleapis.com/v1/shortLinks holds `key=fk` and the domain `x.page.link`; the clipboard holds the answered `shortLink` `https://x.page.link/f` | pass | not run | not run | 2026-12-23 |
| kutt posts the target to the hosts links api and copies the answered link | F-DST-063 | With host `https://kutt.example.org` and API key configured, the POST to kutt.example.org/api/v2/links holds `"target"`; the clipboard holds the answered `link` `https://kutt.example.org/k` | pass | not run | not run | 2026-12-23 |
| zero width posts the url to the default api and copies the link built from the short code | F-DST-064 | With an empty `ZeroWidthShortenerURL`, the POST to api.zws.im/ holds `"url"`; the answered `short` code `zw` becomes `https://zws.im/zw` on the clipboard | pass | not run | not run | 2026-12-23 |
| bitly posts the long url and the domain with the account and copies the answered link | F-DST-052 | With a connected bit.ly account (token `bit-token`), the POST to api-ssl.bitly.com/v4/shorten holds `long_url` and the default domain `bit.ly`; the clipboard holds the answered `link` `https://bit.ly/b1` | pass | not run | not run | 2026-12-23 |

## destination-text-hosts  (Rust: apps/desktop/tests/e2e/destination_text_hosts.rs · card R7-16 · $TS: apps/desktop/e2e/destination-text-hosts.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| paste2 posts the text with the lang field | F-DST-010 | Clipboard text `hello destination` goes to the text destination with no content window; the POST to paste2.org/ holds the text and the `lang` form field; the last task has a name (no link is asserted: the real link is the page the site redirects to, the mock cannot redirect) | pass | not run | not run | 2026-12-23 |
| slexy posts the text with the raw paste and permissions fields | F-DST-011 | The POST to slexy.org/index.php/submit holds the text and the `raw_paste` and `permissions` form fields; the last task has a name (no link asserted, redirect) | pass | not run | not run | 2026-12-23 |
| paste ee posts the sections with the auth token and copies the answered link | F-DST-012 | The POST to api.paste.ee/v1/pastes holds the text and `"sections"` with header `X-Auth-Token: pe-key`; the clipboard holds `https://paste.ee/p/abc` | pass | not run | not run | 2026-12-23 |
| gist posts a public gist with the token and copies the answered link | F-DST-013 | The POST to api.github.com/gists holds the text and `"public":true` with header `Authorization: token gh-token`; the clipboard holds `https://gist.github.com/u/1` | pass | not run | not run | 2026-12-23 |
| upaste posts the text with the privacy field and the user key and copies the answered link | F-DST-014 | The POST to upaste.me/api/v2/paste holds the text and the `privacy` form field with header `Authorization: up-key`; the clipboard holds `https://upaste.me/abc` | pass | not run | not run | 2026-12-23 |
| hastebin posts the text to the custom domain and copies the domain with the answered key | F-DST-015 | The POST to haste.example.org/documents holds the text; the clipboard holds the domain plus the answered key `https://haste.example.org/kkk` | pass | not run | not run | 2026-12-23 |
| onetimesecret posts the secret with basic authentication and copies the secret page link | F-DST-016 | The POST to onetimesecret.com/api/v1/share holds the text and the `secret` form field with `Authorization: Basic` of `me@example.org:otk`; the clipboard holds `https://onetimesecret.com/secret/sk1` | pass | not run | not run | 2026-12-23 |
| pastie posts the body and restricted form fields for a private paste | F-DST-017 | The POST to pastie.org/pastes holds `paste[body]=hello destination` and `paste[restricted]=1` (form encoding decoded); the last task has a name (no link asserted, redirect) | pass | not run | not run | 2026-12-23 |
| privatebin posts an encrypted v2 paste with the one week expiry and the json request header | F-DST-018 | The POST to bin.example.org/ holds `"v":2`, `"ct"` and `"expire":"1week"` (expiry W1) with header `X-Requested-With: JSONHttpRequest`; the last task has a name (no link asserted) | pass | not run | not run | 2026-12-23 |

## destinations  (Rust: apps/desktop/tests/e2e/destinations.rs · card R7-16 · $TS: apps/desktop/e2e/destinations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| opens from the main navigation with its title and size and every page opens with its status card | S-DEST-01 FS-10-11 F-UP-24 F-CU-16 | Opens from the main navigation; root s-dest-01; 1100 x 760 (content height only; title and width NOT VERIFIED, no window.state for this window; the 880 x 620 minimum is Stage F F1); four categories in order with titles; each of the 48 pages opens under its title with its status card. Was red until fixed: the window published no root node s-dest-01 (the other checks passed) | pass | not run | not run | 2026-12-23 |
| the ftp account list adds duplicates and removes accounts in the saved file the empty list says so | S-DEST-01 FS-10-11 F-UP-24 F-CU-16 | Empty list: Duplicate and Remove disabled; Add then Duplicate saves 2 accounts, Remove saves 1 (read from UploadersConfig.json) | pass | not run | not run | 2026-12-23 |
| service cards pastebin logs in to a user key paste ee image shack and amazon s3 links open s3 shows the live preview url | S-DEST-01 F-DST-009 F-DST-002 F-DST-028 | Pastebin Log in posts api_user_name and api_user_password and stores the key; Register, ImageShack and Amazon S3 console links open; the S3 preview shows the bucket and example.png | pass | not run | not run | 2026-12-23 |
| mega login with the two factor prompt error 26 opens the code prompt the code goes with the next login cancel closes it | FS-10-09 F-DST-027 S-DEST-01 | MEGA error -26 opens the code prompt; the code goes with the next login as mfa; the prompt asks again; Cancel closes it and the status stays "Not logged in" | pass | not run | not run | 2026-12-23 |
| configuration checks page status and the before upload list | FS-10-01 FS-10-05 F-CU-17 | FTP page status: "Not configured yet" with empty lists, "Ready to upload" with one FTP account and one custom uploader; the before-upload list offers Imgur, the custom uploader and FTP only when configured. Was red until fixed: the page status never turned to Ready to upload (the UploaderConfig of the upload feature was built over an empty destination registry, see the C1-TEST report), and the before-upload window was not an addressable e2e viewport (unknown viewport before-upload), so its list could not be read | pass | not run | not run | 2026-12-23 |
| imgur pin the pin connects the account an upload refused for an invalid token refreshes once and is sent again | FS-10-07 F-CU-20 F-DST-001 | Imgur PIN: Open authorization page opens api.imgur.com/oauth2/authorize with client_id and response_type=pin; the PIN goes as grant_type=pin and pin=1234567 and the account connects, and the saved UploadersConfig JSON holds neither of its tokens ("pin-token", "pin-refresh"); an upload refused with 403 "The access token provided is invalid." refreshes once (grant_type=refresh_token) and is sent again: the mock host sees exactly token, upload, token, upload and the task completes. Was red until fixed: a third upload went out (token, upload, token, upload, upload) because the retry loop of the upload step treated an attempt with errors as failed even when a URL came back; `$TS` isResultError needs errors and no URL | pass | not run | not run | 2026-12-23 |
| oauth 1 verifier open asks for a request token and opens the authorize page the verification code is exchanged for the access token | FS-10-08 F-CU-14 | Flickr: Open sends one signed request-token call (oauth_consumer_key e2e-flickr, oauth_signature_method HMAC-SHA1, a non-empty oauth_signature) and opens flickr.com/services/oauth/authorize with oauth_token=req-token and perms=write; the verification code 123-456-789 goes with the access-token call (oauth_verifier, oauth_token=req-token) and the account connects; after settings.save the access secret is not in UploadersConfig.json (the file holds the consumer key) | pass | not run | not run | 2026-12-23 |
| oauth loopback cancel stops the waiting window and leaves the account as it was | S-DEST-02 FS-10-02 F-DST-024 | Google Drive, connected account: Connect opens the S-DEST-02 window and the Google page; Cancel closes the window, the account stays connected, the card shows a non-empty reason (s-dest-account-message) and no code is exchanged | pass | not run | not run | 2026-12-23 |
| oauth loopback the waiting window shows while the browser runs a wrong state fails without a token the right one stores it outside the json | S-DEST-02 FS-10-02 F-DST-024 F-CU-12 F-CU-15 | Google Drive: Connect opens the window "ShareX - Authorization" (viewport oauth-listener, 500 wide, Cancel inside its height) with "Waiting for authorization in your browser to complete...", an indeterminate bar and Cancel, and the Google page; a return to the loopback redirect with a forged state answers 400 "Invalid state parameter.", closes the window and asks the token endpoint for nothing; a second Connect with the right state answers 200 "Authorization completed successfully.", exchanges the code (code=good-code), connects the account; after settings.save the access and refresh tokens are not in UploadersConfig.json (the file holds the account's client id) | pass | not run | not run | 2026-12-23 |
| paste code open authorization page opens the provider a refused code is an error an accepted one connects the account | FS-10-06 F-DST-021 F-CU-19 | Dropbox: Complete authorization is disabled before a code is typed; Open authorization page opens dropbox.com/oauth2/authorize with client_id e2e-dropbox; a code the provider refuses (400 invalid_grant) shows a non-empty error and leaves the account disconnected; a code it accepts connects (the token endpoint saw the refused code, then good-code); after settings.save the token is not in UploadersConfig.json; Disconnect forgets the account (still not connected after settings.save and settings.load) | pass | not run | not run | 2026-12-23 |
| token refresh a refreshed token outlives the upload and the settings reload | FS-10-03 F-DST-001 | Imgur (new case, no `$TS` counterpart): an expired token is refreshed by the first upload (one token call); after settings.save the saved UploadersConfig JSON holds none of the tokens (the old pair "old"/"refresh-e2e" and the refreshed pair "fresh"/"refresh-2" live in the secret store); after settings.load the account is still connected and the next upload goes out alone (no second token call) with Authorization "Bearer fresh" | pass | not run | not run | 2026-12-23 |
| token refresh an expired token is refreshed before the upload goes out a refused refresh fails the task with the error | FS-10-03 F-DST-001 F-CU-13 | Imgur: an expired token is refreshed first (token call, then upload with Authorization "Bearer fresh"); a refused refresh (400) sends no upload, the task fails, the capture stays on disk and the task's response window shows "Refreshing the access token failed." | pass | not run | not run | 2026-12-23 |
| a reset cancels a waiting sign in closes its window and leaves no job running | S-DEST-02 FS-10-02 F-DST-024 | Google Drive: Connect opens the S-DEST-02 window; the harness reset (`app.reset`), with no Cancel before it, closes the window and the app gets idle (no job left); the account is not connected. Rust-only case | pass | not run | not run | 2026-12-23 |
| an ftp account without a name is listed by its host else by its position and its copy is named after that | S-DEST-01 F-UP-24 | Owner decision: a row of the FTP account list reads `Name`, else `Host`, else `#<position>`. Accounts {Name "", Host "ftp.example.com"} and {Name "", Host ""} read "ftp.example.com" and "#2"; Duplicate of the first adds a row "ftp.example.com (copy)" saved as `Name` with no lowercase `name` key. Was red until fixed: the list read and wrote the lowercase keys `name`/`host`, so the rows read "#1" and "#1 (copy)" and the copy was saved as `name` | pass | not run | not run | 2026-12-23 |
| the ftp account list rows read the name and duplicate saves name copy under the name key | S-DEST-01 F-UP-24 | Owner decision: an account {Name "alpha", Host "ftp.example.com"} reads "alpha"; Duplicate adds a second row "alpha (copy)" and the saved UploadersConfig FTPAccountList entry 2 has `Name` "alpha (copy)" and no lowercase `name` key. Was red until fixed: the same bug as the test above (rows read "#1" and "#1 (copy)", the copy carried `name` "#1 (copy)") | pass | not run | not run | 2026-12-23 |
| an email upload asks for the address cancel sends nothing send hands the message to the smtp server | S-DEST-03 F-DST-050 | An Email upload (SMTP host = a bare listener of the test): the window opens as "ShareX - Send email", 620 x 480, subject "Shot", Send disabled while To is empty; Cancel never contacts the server and keeps the capture (`shot.png`); Send with you@example.com contacts the server (the STARTTLS that follows cannot complete) and the address is saved as EmailLastTo (EmailRememberLastTo on; beyond the `$TS` body). A failed send is retried and asks again: the case cancels the retry. NOT VERIFIED: the placeholder name@example.com (the tree publishes none). Red checks: the answer's `to` dropped gives "Timed out waiting for the SMTP contact"; `to` replaced by another address gives "the typed address is not remembered"; Cancel answered like Send gives "settle timed out; still busy: jobs" | pass | not run | not run | 2026-12-23 |
| with show dialog on an upload asks for title description and visibility ok sends them cancel sends nothing | S-DEST-04 F-DST-048 | A FileUpload to YouTube (account with a far-future token, ShowDialog on, default Unlisted): the window opens as "ShareX - YouTube video options", 600 x 460, visibility "Unlisted"; Cancel sends nothing; OK with title "E2E title", description "E2E description" and visibility Private sends exactly one request whose metadata is `{"snippet":{"title":"E2E title","description":"E2E description"},"status":{"privacyStatus":"Private"}}` and the task completes (the `$TS` body checked the title only). Red checks: the visibility answer fixed to "Public" gives "the metadata is not what the window gave"; Cancel answered like OK gives "Cancel sent the video" | pass | not run | not run | 2026-12-23 |
| each debug test entry sends its request to the chosen destination all are disabled while uploads are disabled | FS-10-12 F-CU-18 | `$TS` :614. Five custom uploaders (image, text, file, shorten, share on `/t-image`, `/t-text`, `/t-file`, `/t-shorten`, `/t-share`), `DisableUpload` off: clicking each Debug ▸ Test entry sends exactly those five POSTs in that order, the text one carrying "Text upload test" and the shorten one "https://getsharex.com"; with `DisableUpload` on all five test entries are disabled and Show debug log is not. Was red until fixed: every Debug entry opened the debug log, so no request was sent (the disabled-state half passed) | pass | not run | not run | 2026-12-23 |
| response window panels result is the default response info lists status and body and copies them response text formats xml | S-DEST-05 F-TASK-27 | `$TS` cov-d-response.test.ts:35. A custom uploader answering an XML body (link read with `{xml:/root/link}`: the original's XPath starts at the document node, so `{xml:link}` of `$TS` finds nothing): Result is the default panel; Response info lists "Status code: 200" and the body, with "Copy response info" and "Open response URL"; Copy puts the info on the clipboard; Open response URL hands the `/upload` URL to the launcher; Response text formats XML to `<root>` and an indented `<link>`, Copy response copies it, and text that is not XML shows "Formatting failed." and stays. | pass | not run | not run | 2026-12-23 |
| the override index picks the second custom uploader and the second ftp account instead of the selected ones | FS-10-04 F-UP-25 F-DST-022 F-CU-17 | `$TS` :584. Custom uploaders `first` and `second`, selected 0, override on with index 1: the one POST goes to `/second`. Two SFTP accounts `a` and `b` (real sshd, folders `a` and `b`), selected 0, FTP override on with index 1: the file lands in `b` (0 files in `a`, 1 in `b`). Was red until fixed: both halves used the selected one (`/first`; 1 file in `a`) because the `DefaultTaskSettings` override members of the application document were never read into the upload settings | pass | not run | not run | 2026-12-23 |
| the remote storage browser opens from the ftp page lists creates a folder filters sorts and goes up on the sftp account | S-DEST-07 F-T-31 F-DST-022 | `$TS` :338 on a real SFTP server (the machine's `sshd`, key login): the FTP page's Remote Storage Browser button opens "ShareX - Remote Storage Browser" 1000 x 650; the folder lists `b.png` and `a.txt` and the folder `old` with "2 file(s), 1 folder(s)"; Search `a.t` leaves one row; the Name header flips its arrow on each click; Create folder with Enter makes `made-by-e2e` on the server; a double click on `old` opens it (empty text) and Up returns. | pass | not run | not run | 2026-12-23 |
| the response window opens from the task menu the result buttons follow the values the response text formats as json | S-DEST-05 F-TASK-27 | `$TS` :457. A custom uploader answering a link but no thumbnail or deletion URL: Task menu ▸ Show response opens "ShareX - Response" 820 x 600; the summary reads the upload response; Copy URL and Open URL exist, the thumbnail and deletion buttons do not; Response text formats JSON re-indented. | pass | not run | not run | 2026-12-23 |
| the server trust prompt shows host port and the new fingerprint cancel upload keeps the file trust and continue uploads and pins the key | S-NEW-10 F-DST-022 | `$TS` :288 on a real SFTP server whose key differs from the account's saved fingerprint: the prompt shows host, port and the new fingerprint; Cancel upload keeps the file and fails the task (the retry's prompt is cancelled too); Trust and continue uploads and pins the fingerprint; a third upload asks nothing. Was red until fixed: at the first step no prompt opened and the upload completed, because the remote connector ignored the trust callback and the account's pin. All four steps run and pass now | pass | not run | not run | 2026-12-23 |

## editor-annotations  (Rust: apps/desktop/tests/e2e/editor_annotations.rs · card R6-07 · $TS: apps/desktop/e2e/editor-annotations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| draws moves edits text and undoes the saved picture shows the result | | | pass | not run | not run | 2026-12-23 |

## editor-background  (Rust: apps/desktop/tests/e2e/editor_background.rs · card R6-07 · $TS: apps/desktop/e2e/editor-background.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| opens from the toolbar continue returns the picture framed by a red margin | | | pass | not run | not run | 2026-12-23 |
| opens the panel by itself every type slider smart padding and ratio drives core continue saves the framed picture | | | pass | not run | not run | 2026-12-23 |

## editor-canvas  (Rust: apps/desktop/tests/e2e/editor_canvas.rs · card R6-07 · $TS: apps/desktop/e2e/editor-canvas.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| draws a rectangle with the mouse through canvaskit and shows it on the canvas the wheel zooms | | | pass | not run | not run | 2026-12-23 |
| opens un maximized wide enough for the whole toolbar and shows every toolbar icon | | | pass | not run | not run | 2026-12-23 |

## editor-effects  (Rust: apps/desktop/tests/e2e/editor_effects.rs · card R6-07 · $TS: apps/desktop/e2e/editor-effects.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| applies an immediate effect a previewable effect with parameters and a raster effect undo restores the pixels | | | pass | not run | not run | 2026-12-23 |
| the browser lists the live effects of the original 32 adjustments 32 manipulations 13 drawings and 153 filters | | | pass | not run | not run | 2026-12-23 |

## editor-operations  (Rust: apps/desktop/tests/e2e/editor_operations.rs · card R6-07 · $TS: apps/desktop/e2e/editor-operations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the beautifier job opens the background panel | F-BEA-01, FS-14-01 | editor.beautify opens the editor with the Background panel (margin slider drawn) | pass | not run | not run | 2026-12-23 |
| the effects button opens the effects browser | F-ED-18, S-ED-05 | the Image effects toolbar button opens the browser with its search box | pass | not run | not run | 2026-12-23 |

## editor-pickers  (Rust: apps/desktop/tests/e2e/editor_pickers.rs · card R6-07 · $TS: apps/desktop/e2e/editor-pickers.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the emoji tool picks a glyph from the catalog and the cursor tool places a cursor picture | | | pass | not run | not run | 2026-12-23 |

## editor-save-as  (Rust: apps/desktop/tests/e2e/editor_save_as.rs · card R6-07 · $TS: apps/desktop/e2e/editor-save-as.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| jpeg gif bmp and png files carry their format s signature and decode to the 400 300 picture with no codec call on the main thread for it | | | pass | not run | not run | 2026-12-23 |

## editor-start-and-dialogs  (Rust: apps/desktop/tests/e2e/editor_start_and_dialogs.rs · card R6-07 · $TS: apps/desktop/e2e/editor-start-and-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a dirty editor asks before closing cancel stays no closes without saving | | | pass | not run | not run | 2026-12-23 |
| a recent file that no longer exists shows the original s status and leaves the list | | | pass | not run | not run | 2026-12-23 |
| a transparent new image is fully transparent | | | pass | not run | not run | 2026-12-23 |
| an empty box disables load a non web url a 404 and a non picture answer show the original s messages | | | pass | not run | not run | 2026-12-23 |
| exit on the start screen closes the editor | | | pass | not run | not run | 2026-12-23 |
| lists every emoji narrows by group shows the empty state for no match and cancel places nothing | | | pass | not run | not run | 2026-12-23 |
| new opens the new image dialog cancel returns to the start screen ok creates a solid picture of the chosen size | | | pass | not run | not run | 2026-12-23 |
| open loads the chosen file a cancelled dialog keeps the start screen the file is listed under recent next time | | | pass | not run | not run | 2026-12-23 |
| paste without a picture shows the status with a picture it loads it | | | pass | not run | not run | 2026-12-23 |
| pin opens a pinned window with the picture print opens the print options | | | pass | not run | not run | 2026-12-23 |
| save without a path writes the name pattern into the screenshots folder save as writes the chosen jpeg copy fills the clipboard | | | pass | not run | not run | 2026-12-23 |
| the image tool asks where to put the picture centre keeps the canvas below and right grow it | | | pass | not run | not run | 2026-12-23 |
| the url box is prefilled from a clipboard url load downloads and opens the picture cancel hides the box | | | pass | not run | not run | 2026-12-23 |
| upload runs an image task that sends the picture to the image destination | | | not run | not run | not run | |
| with autocloseeditorontask a task action closes the editor with autocopyimagetoclipboard the loaded picture is copied | | | pass | not run | not run | 2026-12-23 |
| with showexitconfirmation off a dirty editor closes at once | | | pass | not run | not run | 2026-12-23 |
| with showinsertimagedialog off the picture goes to the centre without asking | | | pass | not run | not run | 2026-12-23 |
| yes saves the picture then closes | | | pass | not run | not run | 2026-12-23 |
| a picture dropped on an open editor asks where to put it | F-ED-15 S-ED-05 | A picture file dropped on an editor that has a picture opens the placement dialog ("Incoming image: 100 x 50px") and places nothing yet; Centre places it as one image object, keeps the 400 x 300 canvas and says "Image inserted." | pass | not run | not run | 2026-12-23 |
| a picture dropped on the start screen opens without binding its file | F-ED-02 S-ED-02 | A dropped text file leaves the start screen; a dropped picture (with a text file beside it) opens as the 200 x 120 canvas, the start screen goes, `file` stays null and it is not a recent file | pass | not run | not run | 2026-12-23 |
| with showinsertimagedialog off dropped pictures go to the centre without asking | F-ED-15 S-ED-05 | With `ShowInsertImageDialog` false two dropped pictures are both placed at the centre (two image objects) and the dialog never opens | pass | not run | not run | 2026-12-23 |

## editor-tool-matrix  (Rust: apps/desktop/tests/e2e/editor_tool_matrix.rs · card R6-07 · $TS: apps/desktop/e2e/editor-tool-matrix.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| crop with quick crop off esc drops the region enter applies it after the corners were dragged in | | | pass | not run | not run | 2026-12-23 |
| each parameter kind renders its control cancel leaves the picture apply changes it | | | pass | not run | not run | 2026-12-23 |
| editing keys undo redo duplicate delete delete all nudging z order annotation cut copy paste flatten crop enter esc | | | pass | not run | not run | 2026-12-23 |
| every command of the menu undo redo delete delete all flatten cut copy paste duplicate z order hide show toolbars | | | pass | not run | not run | 2026-12-23 |
| every tool hotkey of the default toolbar selects its tool | | | pass | not run | not run | 2026-12-23 |
| n51 edits keep 50 undo steps 6 canvas operations keep 5 | | | pass | not run | not run | 2026-12-23 |
| reorder begin group hide a key press hotkey and a rejected duplicate the editor follows reset restores the defaults | | | not run | not run | not run | |
| the smart eraser samples the picture and the cut out tool removes a strip | | | pass | not run | not run | 2026-12-23 |
| tools without options show an empty bar the shadow toggle opens the shadow popup on right click | | | pass | not run | not run | 2026-12-23 |
| window keys ctrl c copies ctrl s saves ctrl shift s saves as ctrl n new ctrl o open ctrl v pastes ctrl h toolbars ctrl p pin ctrl shift p print esc cl | | | pass | not run | not run | 2026-12-23 |
| the show notifications setting decides whether the editor says it saved | F-ED-01, S-SET-01 | FR-54 A-11: with ShowNotifications off the editor shows no `Image saved to file` notice after Save; with it on (default) the notice is visible | pass | not run | not run | 2026-12-23 |
| the zoom to fit on open setting decides how a picture opens | F-ED-01, S-SET-01 | FR-54 A-11: a picture larger than the window opens at 100% when ZoomToFitOnOpen is off (default) and fitted to the window when it is on | pass | not run | not run | 2026-12-23 |

## editor-tools  (Rust: apps/desktop/tests/e2e/editor_tools.rs · card R6-07 · $TS: apps/desktop/e2e/editor-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the toolbar customization in the task settings hides a tool in the editor | | | not run | not run | not run | |
| tool buttons and hotkeys select tools the options bar styles the next shape options are saved | | | pass | not run | not run | 2026-12-23 |

## editor-window  (Rust: apps/desktop/tests/e2e/editor_window.rs · card R6-07 · $TS: apps/desktop/e2e/editor-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| cancel stops the task nothing is saved | | | pass | not run | not run | 2026-12-23 |
| draw a rectangle continue the saved file contains the annotation | | | pass | not run | not run | 2026-12-23 |
| the same round trip with a jpeg plan continue hands the pixels over the host encodes them once as jpeg and the annotation is in the file | | | pass | not run | not run | 2026-12-23 |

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
| starts the app connects and resets between tests | F-APP-01 | Rust-only: the client starts the real app, authenticates, and every test begins from a reset. | pass | not run | not run | 2026-12-23 |
| reset empties the clipboard and the logs | F-APP-01 | Ignored: needs the clipboard and the shell, toast and sound logs (fakes of B-7 and later) | not run | not run | not run | |
| starts each test from a reset app | F-APP-01 | Ignored: needs the clipboard fake (B-7 and later) | not run | not run | not run | |
| reset closes extra windows but keeps the main one | F-APP-01 | Ignored: needs open_window and the editor window (R6-07) | pass | not run | not run | 2026-12-23 |
| records requests answers from the script and resets | F-APP-01 | records requests, answers from the script and resets | pass | not run | not run | 2026-12-23 |

## history-actions  (Rust: apps/desktop/tests/e2e/history_actions.rs · card R7-17 · $TS: apps/desktop/e2e/history-actions.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an existing picture shows in the preview and a click opens the viewer | F-HIST-03 F-HIST-05 | an existing picture shows in the preview and a click on it opens the viewer | pass | not run | not run | 2026-12-23 |
| click shift and ctrl select rows | F-HIST-03 F-HIST-05 | a plain click selects one row, Shift takes a range, Ctrl takes one out | pass | not run | not run | 2026-12-23 |
| copy file puts the file on the clipboard | F-HIST-05 FS-17-10 | Copy file puts the file itself on the clipboard | pass | not run | not run | 2026-12-23 |
| copy image and copy text put the picture and the text on the clipboard | F-HIST-05 FS-17-10 | Copy image puts the picture on the clipboard and Copy text the content of the text file | pass | not run | not run | 2026-12-23 |
| delete asks first and cancel keeps the row | F-HIST-06 FS-17-03 FS-17-07 | Delete asks first and Cancel keeps the row | pass | not run | not run | 2026-12-23 |
| edit item shows every field saves a new url and cancel keeps it | F-HIST-06 FS-17-03 | Edit item shows every field with a read-only date; Save stores a new URL and Cancel keeps the row | pass | not run | not run | 2026-12-23 |
| edit tag stores the tag and makes it searchable | F-HIST-06 FS-17-03 | Edit tag stores the tag and makes it searchable | pass | not run | not run | 2026-12-23 |
| enter double click and the open shortcuts open url file and folder | F-HIST-05 F-HIST-07 FS-17-07 | Enter, Ctrl+Enter, Shift+Enter and double-click open the shortened URL, the file and its folder | pass | not run | not run | 2026-12-23 |
| every copy entry puts the urls and link formats on the clipboard | F-HIST-05 FS-17-10 | every Copy entry that writes a URL or a link format puts the original's text on the clipboard | pass | not run | not run | 2026-12-23 |
| every open entry opens its url file or folder | F-HIST-05 FS-17-10 | every Open entry opens its URL, file or folder | pass | not run | not run | 2026-12-23 |
| favorite stars the row and unfavorite takes the star away | F-HIST-06 FS-17-03 | Favorite stars the row and a second time takes the star away; the stored tag follows | pass | not run | not run | 2026-12-23 |
| favorites shows only the starred rows | F-HIST-04 FS-17-08 | favourites shows only the starred rows and ignores the other filters | pass | not run | not run | 2026-12-23 |
| import adds the folders images skips duplicates and reports a missing folder | F-HIST-09 FS-17-05 | import adds the folder's images, skips duplicates and reports a missing folder | pass | not run | not run | 2026-12-23 |
| pin opens a pin window on the row picture | F-HIST-05 FS-17-10 | Pin opens a pin window on the row's picture | pass | not run | not run | 2026-12-23 |
| remember search text keeps the search for the next window | F-HIST-10 | the remember-search switch stores the search text and the next window starts with it | pass | not run | not run | 2026-12-23 |
| rename file renames the file and the row | F-HIST-06 FS-17-03 | Rename file renames the file on disk and the row | pass | not run | not run | 2026-12-23 |
| search filters by name wildcard and tag value | F-HIST-04 FS-17-02 FS-17-08 | search filters by name, wildcard and tag value; no match shows the filtered text | pass | not run | not run | 2026-12-23 |
| stats shows the statistics of every item and closes | F-HIST-08 FS-17-04 | statistics shows the numbers of every item and closes | pass | not run | not run | 2026-12-23 |
| the copy shortcuts copy url path file and picture | F-HIST-05 F-HIST-07 FS-17-07 | Ctrl+C copies the URL, Ctrl+Shift+C the file path, Shift+C the file, Alt+C the picture | pass | not run | not run | 2026-12-23 |
| the list shows the rows newest first with the count and the columns | F-HIST-03 S-HIST-01 | the list shows the rows newest first with the count in its heading and the three columns | pass | not run | not run | 2026-12-23 |
| the menu of several rows hides the single row entries | F-HIST-05 FS-17-10 | the menu of several rows hides the single-row entries and keeps Copy and Delete | pass | not run | not run | 2026-12-23 |
| the name url type host and date filters and reset | F-HIST-04 FS-17-02 | the name, URL, type, host and date filters narrow the list and Reset brings every row back | pass | not run | not run | 2026-12-23 |
| the preview says what it has for no selection and a text row | F-HIST-03 F-HIST-05 | the preview says "Select an item" with no selection and "No image preview" for text | pass | not run | not run | 2026-12-23 |
| the search box suggests names and a pick fills the box | F-HIST-04 FS-17-02 | the search box suggests the matching names and a picked suggestion fills the box | pass | not run | not run | 2026-12-23 |
| the tool entries open the viewer editor pin and analyze windows | F-HIST-05 FS-17-10 | the tool entries open the viewer, editor, pin and analyze windows on the row's file | pass | not run | not run | 2026-12-23 |
| the two deletes ask then remove the row and for the second the file | F-HIST-06 FS-17-03 | Delete from history asks for one item and keeps the file; Delete file and history item removes the file too | pass | not run | not run | 2026-12-23 |
| upload sends the rows file to the destination and adds a row | F-HIST-05 FS-17-10 | Upload sends the row's file to the image destination and the finished upload is a new row | pass | not run | not run | 2026-12-23 |

## history-append  (Rust: apps/desktop/tests/e2e/history_append.rs · card R7-17 · $TS: apps/desktop/e2e/history-append.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a window capture is appended with the window title and the process as tags | FS-17-01 F-HIST-01 F-HIST-02 | a window capture is appended with the window title and the process as tags | pass | not run | not run | 2026-12-23 |
| history check url keeps a link less capture out and turning it off lets it in | FS-17-01 F-HIST-01 | HistoryCheckURL keeps a link-less capture out and turning it off lets it in | pass | not run | not run | 2026-12-23 |
| sandbox completes the task and never creates the database | FS-17-01 F-HIST-01 | -sandbox completes the task and never creates the database | pass | not run | not run | 2026-12-23 |

## history-image  (Rust: apps/desktop/tests/e2e/history_image.rs · card R7-17 · $TS: apps/desktop/e2e/history-image.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| batches load near the end of the grid and all at once when it does not fill the window | F-HIST-11 FS-17-06 | batches: one batch at first, the next near the end of the grid, all when the grid does not fill the window | pass | not run | not run | 2026-12-23 |
| enter opens a video arrows move the selection and double click opens the viewer | F-HIST-05 F-HIST-11 FS-17-07 | Enter opens a video at once; arrows move the selection; double-click opens the viewer | pass | not run | not run | 2026-12-23 |
| images only off shows other files that ask first and hide missing drops the missing picture | F-HIST-11 FS-17-06 | settings: images only off shows other files, which ask before opening; hide missing drops the picture | pass | not run | not run | 2026-12-23 |
| remember search text keeps the search for the next window | F-HIST-10 | remember search text keeps the search for the next window | pass | not run | not run | 2026-12-23 |
| search with wildcards tag values suggestions favourites and the no match state | F-HIST-04 FS-17-02 FS-17-08 | search with wildcards and tag values, suggestions, favourites and the no-match state | pass | not run | not run | 2026-12-23 |
| the grid shows pictures and videos newest first counts them and has the toolbar | F-HIST-11 FS-17-06 | the grid shows pictures and videos newest first, counts them in the heading and has the toolbar | pass | not run | not run | 2026-12-23 |
| the item menu has open image first toggle favorite and no show image preview | F-HIST-05 FS-17-10 | the item menu: Open image first, Toggle favorite, no Show image preview | pass | not run | not run | 2026-12-23 |
| thumbnail size and header position change the tiles and are stored | F-HIST-11 | settings: thumbnail size and header position change the tiles at once and are stored | pass | not run | not run | 2026-12-23 |
| tiles have a header on top a play badge a star and a placeholder for a missing file | F-HIST-11 FS-17-06 | tiles: header on top, play badge on videos, star on favourites, placeholder for a missing file | pass | not run | not run | 2026-12-23 |
| a reopened grid starts at the top | F-HIST-11 FS-17-04 | Not a `$TS` case, derived from the original (a new form per open) and the `$TS` page lifetime: a reopened image history window starts at the top of the grid | pass | not run | not run | 2026-12-23 |

## history-no-os-thumbnails  (Rust: apps/desktop/tests/e2e/history_no_os_thumbnails.rs · card R7-17 · $TS: apps/desktop/e2e/history-no-os-thumbnails.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## history-window  (Rust: apps/desktop/tests/e2e/history_window.rs · card R7-17 · $TS: apps/desktop/e2e/history-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a file name filter is kept and reset clears it | F-HIST-04 | a file-name filter keeps its text and Reset clears it | pass | not run | not run | 2026-12-23 |
| a fresh profile shows the empty state and all toolbar controls | F-HIST-01 S-HIST-01 | a fresh profile shows the empty state and every toolbar control exactly once | pass | not run | not run | 2026-12-23 |
| filter value controls are disabled until their checkbox is ticked | F-HIST-04 | the date inputs are disabled until their checkbox is ticked | pass | not run | not run | 2026-12-23 |
| import opens and cancels | F-HIST-09 FS-17-05 | Import opens a popup with Browse, Import and Cancel; Cancel closes it | pass | not run | not run | 2026-12-23 |
| settings opens and is done | F-HIST-10 | Settings opens a popup that Done dismisses | pass | not run | not run | 2026-12-23 |
| stats opens and closes | F-HIST-08 FS-17-04 | Statistics opens a popup that Close dismisses | pass | not run | not run | 2026-12-23 |
| the advanced toggle opens and closes the filter panel | F-HIST-01 F-HIST-04 | the Advanced button opens and closes the filter panel with every filter field | pass | not run | not run | 2026-12-23 |
| the favorites button toggles the favourites only list | F-HIST-04 FS-17-08 | the Favorites button toggles the favourites-only list on and off | pass | not run | not run | 2026-12-23 |
| a reopened window starts clean | F-HIST-10 FS-17-04 | Not a `$TS` case, derived from the original (a new form per open) and the `$TS` page lifetime: a reopened window starts with no search, no panels and no selection | pass | not run | not run | 2026-12-23 |

## history-windows  (Rust: apps/desktop/tests/e2e/history_windows.rs · card R7-17 · $TS: apps/desktop/e2e/history.test.ts (open cases))

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the history window opens with its search box | F-HIST-01 | the history window opens with its search box | pass | not run | not run | 2026-12-23 |
| the image history window opens with its search box | F-HIST-02 | the image history window opens with its search box | pass | not run | not run | 2026-12-23 |
| the open history job opens the window | F-HIST-01 | the OpenHistory job opens the history window | pass | not run | not run | 2026-12-23 |
| the open image history job opens the window | F-HIST-02 | the OpenImageHistory job opens the image history window | pass | not run | not run | 2026-12-23 |
| a history window opens at its saved size and place | F-HIST-10, S-HIST-01, S-HIST-02 | with Remember window state on a history window opens at the saved size and place, a place on no display is dropped and the size stays, and with it off the default 1300 x 700 is used | pass | not run | not run | 2026-12-23 |
| a resized history window stores its size and opens at it again | F-HIST-10, S-HIST-02 | a resized image history window writes `ImageHistorySettings.WindowState.Size` to ApplicationConfig.json and opens at that size after it was closed | pass | not run | not run | 2026-12-23 |
| nothing is stored while a history window does not remember | F-HIST-10, S-HIST-01 | with Remember window state off a resize writes no `WindowState` | pass | not run | not run | 2026-12-23 |

## host-impls  (Rust: apps/desktop/tests/e2e/host_impls.rs · card R9-14 · $TS: apps/desktop/e2e/host-impls.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## hotkeys-startup  (Rust: apps/desktop/tests/e2e/hotkeys_startup.rs · card R5-17 · $TS: apps/desktop/e2e/hotkeys-startup.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a second press inside the repeat limit is ignored | | | pass | not run | not run | 2026-12-23 |
| only failed hotkeys are listed in the one warning | | | not run | not run | not run | |
| task before the bare file applies to it | | | not run | not run | not run | |
| task uploads a bare file with the settings of the named workflow | | | pass | not run | not run | 2026-12-23 |
| workflow runs the saved workflow with its own settings | | | not run | not run | not run | |
| task before the bare file applies to it and a different case does not match | | | pass | not run | not run | 2026-12-23 |

## idle-release  (Rust: apps/desktop/tests/e2e/idle_release.rs · card R5-16 · $TS: apps/desktop/e2e/idle-release.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| after work and the idle delay the imaging process is a new one and the next capture is saved | F-PIPE-06 PERF-SOAK | Ignored: the Rust app has no imaging process to recycle; the soak check of the capture path is B-52 | not run | not run | not run | |
| an idle process that never worked is kept | F-PIPE-06 PERF-SOAK | Ignored: the Rust app has no imaging process to recycle; the soak check of the capture path is B-52 | not run | not run | not run | |
| an overlay that showed a frame is made again after the idle delay and the next region capture works on the new page | F-RGN-01 PERF-SOAK | Ignored: needs the region overlay: B-12 (blocked on OI-B1) | not run | not run | not run | |
| without the hook an e2e run never refreshes the overlay | F-RGN-01 PERF-SOAK | Ignored: needs the region overlay: B-12 (blocked on OI-B1) | not run | not run | not run | |
| after a toast and the idle delay the toast page is a new process and the next toast shows on it | F-TASK-10 PERF-SOAK | Ignored: the Rust toast is one egui window, not a web page to recreate; the soak check is B-52 | not run | not run | not run | |
| thirty five captures grow the footprint by at most 20 MB | PERF-SOAK | 35 captures of the plan's mix (15 of 1080p, 15 of 4K, 5 of 5760 x 2160) through a three-display fake screen with their toasts, then 90 s: the footprint is at most 20 MB over its value 30 s after the start. Plan v6 card L1; ids to be given by card X3-a (E-34). Before the thumbnails: +1693.0 MB; after: +11.0 MB | not run | not run | not run | 2026-12-21 |
| five editor sessions grow the footprint by at most 5 MB | PERF-SOAK | Five sessions of the editor on a 4K picture (open, File > Exit), then 90 s: the footprint is at most 5 MB over its value 30 s after the start. Plan v6 card L5 (row E-20); ids to be given by card X3-a (E-34). **Red:** +77, +212, +17 MB in three runs (the last with the user at the Mac for 55 of 130 s). Root cause (vmmap, malloc stack logging): `libFontParser` `CopyDecryptedData` grows a CFData up to a 31.7 MiB font block through the system malloc each time a normal window shows its title bar and menu text, and the freed blocks stay in the allocator's cache as "Malloc Large (empty)" (118 MB after one session, 192 MB after five); textures are released (the 33 MB canvas goes at the close). `malloc_zone_pressure_relief` at the release did not return them (192 MB after). Owner decision D14 | not run | not run | not run | 2026-12-21 |
| an idle app returns to its start footprint and draws no frame | PERF-SOAK T1c T2c | Seven captures (3 + 3 + 1 of the three fake displays), 90 s, then 5 s of watching: the frame counter does not move and the footprint is at most 3 MB over its value 30 s after the start (gate T1c). Plan v6 card X3-a (row U-11); quiet-only (`cargo xtask e2e --quiet --suite idle_release`). **Known FAIL on the footprint half (T1c, card U-02/F-03):** 2026-12-21: S0 133.0 MB, after 139.0 MB, **+6.0 MB** against 3; the frame half passes (495 to 495) | not run | not run | not run | 2026-12-21 |

## ui-lifecycle  (Rust: apps/desktop/tests/e2e/ui_lifecycle.rs · plan v6 design B, card R-02 of revision 6 (contract RC4) · no `$TS` counterpart)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a tray only app holds no ui object | R-02 RC4 | After a silent start with the tray and 5 s of rest, the gauge `live_ui_objects` of `app.counters` (the native windows the shell has created and not released, root window included) is 0, the state Down of design B. **Known FAIL by construction, until card U-19:** today's host creates its root window `Main` at start and keeps it (2026-12-21: `1 UI objects are alive in a tray-only app`); `#[ignore]`d with the reason, run with `-- --ignored --exact a_tray_only_app_holds_no_ui_object` | not run | not run | not run | 2026-12-21 |
| a silent start leaves the lazy catalogs unparsed | | | pass | not run | not run | 2026-12-23 |
| a window that needs a lazy catalog parses the pending ones | | | pass | not run | not run | 2026-12-23 |

## image-effects-operations  (Rust: apps/desktop/tests/e2e/image_effects_operations.rs · card R6-07 · $TS: apps/desktop/e2e/image-effects-operations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a package with every legacy effect imports previews and packages back with the same effects | | | pass | not run | not run | 2026-12-23 |
| asks for a name first refuses an empty path and assets outside the effects folder never overwrites silently opens the folder | | | pass | not run | not run | 2026-12-23 |
| new rename duplicate move up down and remove preset the list is saved to the settings | | | pass | not run | not run | 2026-12-23 |
| rejects each with the reason no preset is added and nothing is written | | | pass | not run | not run | 2026-12-23 |
| the add menu lists the 51 legacy effects by category every effect command delete refresh f5 and clear with no yes | | | pass | not run | not run | 2026-12-23 |

## image-effects-window  (Rust: apps/desktop/tests/e2e/image_effects_window.rs · card R6-07 · $TS: apps/desktop/e2e/image-effects-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| adding a preset lists it | S-FX-01, F-FX-03 | the preset-add button lists and selects a new preset | pass | not run | not run | 2026-12-23 |
| the package button opens the packager | S-FX-02 | Package opens the packager dialog; its close button closes it | pass | not run | not run | 2026-12-23 |
| the window opens with the preset and effect tools | S-FX-01 | the effects.open command opens the window with preset/effect tools and the manager footer | pass | not run | not run | 2026-12-23 |

## image-effects-window-cases  (Rust: apps/desktop/tests/e2e/image_effects_window_cases.rs · card R6-07 · $TS: apps/desktop/e2e/image-effects-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| builds a preset, previews it, packages it to sxie, imports it by drop and applies it to a capture | F-PIPE-07, F-FX-03, F-FX-04, F-FX-05, S-FX-01, S-FX-02 | a preset built from the legacy effects is previewed, packaged to .sxie, imported again by dropping the package and applied to a workflow capture | pass | not run | not run | 2026-12-23 |
| a preset stored while the app runs is the one the next capture applies | F-PIPE-07, F-FX-03 | a preset list written to the settings while the app runs is the one the next capture applies: a stored preset without effects leaves a 320 x 200 capture at 320 x 200 (the default preset makes it 320 x 230) | pass | not run | not run | 2026-12-23 |
| the effects chooser opens after capture and applies the picked preset | F-PIPE-07, F-FX-03, S-FX-01 | FR-22: with "Show image effects window after capture" the capture waits at the `image-effects-choice` window (nothing saved); picking the second preset and Continue saves a 320 x 230 picture and stores index 1 as the selected preset | pass | not run | not run | 2026-12-23 |
| cancel in the effects chooser keeps the selected preset and the capture goes on | F-PIPE-07, F-FX-03, S-FX-01 | FR-22 (`$TS` `chooseImageEffects`): Cancel after moving the pick keeps the preset the window opened on; the capture is not stopped (320 x 230) | pass | not run | not run | 2026-12-23 |
| use random image effect applies one of the presets and without it an invalid index applies none | F-PIPE-07, F-FX-03 | FR-22: with the random switch off an index past the list leaves the picture 320 x 200; with it on one of the two presets applies (230 or 260 high) whatever is selected | pass | not run | not run | 2026-12-23 |

## image-tools  (Rust: apps/desktop/tests/e2e/image_tools.rs · card R9-13 · $TS: apps/desktop/e2e/image-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## image-viewer  (Rust: apps/desktop/tests/e2e/image_viewer.rs · card R6-07 · $TS: apps/desktop/e2e/image-viewer.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a file opens with its folder and closes | | | pass | not run | not run | 2026-12-23 |

## image-viewer-cases  (Rust: apps/desktop/tests/e2e/image_viewer_cases.rs · card R6-07 · $TS: apps/desktop/e2e/image-viewer.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| opens over the screen with the folder s pictures at the given file arrows wheel and the chevrons navigate without wrapping | F-VIEW-01, S-VIEW-01, FS-14-13 | `open()` has no fixed sleep: it waits until the viewer is open, drawn and idle (the e2e bridge reports every window focused, so no OS focus has to be waited for). 10 of 10 runs passed before the merge; the 20-run loop on the final build is still to be run | pass | not run | not run | 2026-12-23 |
| ctrl wheel zooms by 1 2 per notch within 0 1 10 and a middle click resets a new picture starts unzoomed | F-VIEW-01, S-VIEW-01, FS-14-13 | Same `open()` | pass | not run | not run | 2026-12-23 |
| esc enter space and a left or right click close the viewer a non picture file opens nothing | F-VIEW-01, S-VIEW-01, FS-14-13 | Same `open()` | pass | not run | not run | 2026-12-23 |
| losing focus closes the viewer | F-VIEW-01, S-VIEW-01, FS-14-13 | Same `open()`, then a `ui.blur` closes the viewer | pass | not run | not run | 2026-12-23 |
| the imageviewer job without a file asks for one no dialog answer closes it | F-VIEW-01, S-VIEW-01, FS-14-13 | The job asks for a file; no dialog answer closes the viewer (does not use `open()`) | pass | not run | not run | 2026-12-23 |
| the default thumbnail click on a picture tile opens the viewer on the shown pictures ctrl click only selects | | | not run | not run | not run | |

## import-wizard  (Rust: apps/desktop/tests/e2e/import_wizard.rs · card R5-16 · $TS: apps/desktop/e2e/import-wizard.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| lists the steps explains a folder without settings and an unreadable one and enables next only for a sharex folder | S-NEW-03 F-SET-20 | Ignored: needs a native folder dialog answer hook (R5-13 gap): B-19 follow-up | not run | not run | not run | |
| import a sxb backup hands over to the backup import dialog | S-NEW-03 F-SET-20 | Ignored: needs the wizard opened by id from the Settings page and a native dialog hook (R5-13 gap): B-19 follow-up | not run | not run | not run | |
| imports the ticked items with progress the report lists them and the accounts to reconnect reconnect opens the page | S-NEW-03 S-NEW-04 F-SET-20 FS-02-12 FS-10-10 | Ignored: needs a native folder dialog answer hook (R5-13 gap): B-19 follow-up | not run | not run | not run | |

## integration-cli  (Rust: apps/desktop/tests/e2e/integration_cli.rs · card R9-14 · $TS: apps/desktop/e2e/integration-cli.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a bare file is uploaded by the first instance | | | pass | not run | not run | 2026-12-23 |
| a bare url is downloaded and uploaded by the first instance | | | pass | not run | not run | 2026-12-23 |
| a native message file that is no message is deleted and uploads nothing | | | pass | not run | not run | 2026-12-23 |
| a native message shorten url sends the link to the shortener | | | pass | not run | not run | 2026-12-23 |
| a native message upload image with a data url uploads the decoded picture | | | pass | not run | not run | 2026-12-23 |
| a native message upload text uploads the text and deletes the message file | | | pass | not run | not run | 2026-12-23 |
| a native message with an unknown action and text uploads the text | | | pass | not run | not run | 2026-12-23 |
| image effect answered no adds nothing | | | pass | not run | not run | 2026-12-23 |
| image effect asks before it adds the preset and then offers to enable the effects | | | pass | not run | not run | 2026-12-23 |

## interaction-dialogs  (Rust: apps/desktop/tests/e2e/interaction_dialogs.rs · card R5-16 · $TS: apps/desktop/e2e/interaction-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a preset replaces the flags for this run save writes the file cancel writes nothing | F-PIPE-01 FS-06-02 | A preset replaces the flags for this run: Save writes the file; Cancel creates no task and writes nothing | pass | not run | not run | 2026-12-23 |
| continue with a new file name saves under that name cancel saves nothing | F-PIPE-02 FS-06-02 | Continue with a new file name saves under that name; Cancel saves nothing | pass | not run | not run | 2026-12-23 |
| copy puts the image on the clipboard only no file | F-PIPE-02 FS-06-02 | Copy puts the image on the clipboard only: no file | pass | not run | not run | 2026-12-23 |
| overwrite keeps one file unique name makes a second a new name uses it cancel skips the save | F-PIPE-29 FS-06-05 | Ignored: ported and run in pipeline_dialogs.rs (the file-exists dialog); not repeated here | not run | not run | not run | |

## jobs  (Rust: apps/desktop/tests/e2e/jobs.rs · card R5-17 · $TS: apps/desktop/e2e/jobs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| every capture upload recording and tool job passes the capability check of this os | FS-04-01 FS-04-02 FS-04-03 | The jobs feature holds the capability table (`jobs.unsupported` says configured); on macOS the refused list is empty, on other systems no refused job is PrintScreen, FileUpload, ClipboardUpload or ShortenURL | pass | not run | not run | 2026-12-23 |
| jobs status reports every job handled and none pending | FS-04-01 | Rust-only: `jobs.status` reports 81 handled, no job pending and none unhandled (what the five jobs that had no handler then do is checked by their `w3_mac_jobs` cases) | pass | not run | not run | 2026-12-23 |

## log-file  (Rust: apps/desktop/tests/e2e/log_file.rs · card R5-16 · $TS: apps/desktop/e2e/log-file.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the lines the app logs at start up reach the monthly file by themselves | F-APP-21 PS-18 | the lines the app logs at start-up reach the monthly file by themselves | pass | not run | not run | 2026-12-23 |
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
| a capture appears as a tile double click the context menu and shortcuts act on its file | F-UI-01 | A capture gives one tile with title and picture; right click opens the tile menu (Upload disabled); Copy > File path puts the path on the clipboard; Delete removes the item and keeps the file | pass | not run | not run | 2026-12-23 |
| opens with the navigation the hotkey tips and no tiles | F-UI-01, S-SHELL-01 | Nav order capture to destinations, hint text, empty state, no tiles. The per-hotkey rows are in shell-main-window c13 | pass | not run | not run | 2026-12-23 |
| the capture submenu offers the cursor toggle and the delay radios choosing a delay is saved and marked | F-UI-08 | Show cursor is a checkbox, six delay radios; choosing 3 s closes the popup, marks that radio and saves ScreenshotDelay 3 in the default task settings | pass | not run | not run | 2026-12-23 |
| a double click on a tile opens its file under select and the click action setting picks what a click does | FS-19-07, FS-16-04, F-UI-01 | ThumbnailClickAction Select: one single click only selects (no launch); a double click opens the file once. OpenFolder: a single click reveals the file. Source: flow 16 section 2 and the original `OnThumbnailDoubleTapped` (BUG-14): only Select opens on a double click. The case said the reverse (Default) until 2026-12-13 and failed once BUG-14 fixed the product. Red check: with `("Select", true)` returning `None` the case failed (`Timed out waiting for the open call`) | pass | not run | not run | 2026-12-23 |
| a tile is titled by the name of its saved file | UI-S-02-06, S-SHELL-01 | After a capture is saved, the second tile's title is the basename of the file the task wrote (`shot (2).png`), read from the tile's title node `value`; before the fix it kept the task name `shot.png`. Source: old picture `s-shell-01a` (tile caption = saved file name) | pass | not run | not run | 2026-12-23 |

## ocr  (Rust: apps/desktop/tests/e2e/ocr.rs · card R9-13 · $TS: apps/desktop/e2e/ocr.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## ocr-packs  (Rust: apps/desktop/tests/e2e/ocr_packs.rs · card R9-13 · $TS: apps/desktop/e2e/ocr-packs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an http error from the server is shown with its status | | | pass | not run | not run | 2026-12-23 |
| download shows progress with the button disabled then the refusal reason | | | pass | not run | not run | 2026-12-23 |
| manage languages lists every pack with its code size and state and the licence | | | pass | not run | not run | 2026-12-23 |
| remove deletes the pack from the tessdata folder and brings download back | | | pass | not run | not run | 2026-12-23 |
| the first ocr in a language the engine does not read downloads its pack and a corrupt pack is refused | F-T-01, FS-15-01, S-TOOL-10, S-NEW-09 | OCR started in Hebrew (`he`): the `heb` pack request reaches the mock host, the reason is "The downloaded Hebrew language pack is corrupted and was discarded." and nothing is kept. Changed 2026-12-13: on macOS Vision reads English with no pack (ADR 0014, D5 `833be03d`), so the English first run no longer fails; the four manager cases now wait for the OCR window's Manage languages button instead of that error. Red check: with every language treated as needing no pack the case failed; with Remove deleting nothing the Remove case failed | pass | not run | not run | 2026-12-23 |
| the ocr windows switch survives a restart | F-T-01 S-TOOL-10 S-SET-01 | fresh install: Single line is off; turned on it is saved as `DefaultTaskSettings.CaptureSettings.OCROptions.SingleLine` in `ApplicationConfig.json`; a second launch over that file shows it on | pass | pass | not run | 2026-12-23 |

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
| opens sized to a 1280 x 720 capture without decoding it on the main thread | F-ED-03, S-ED-01, PS-13 | Ignored: the editor window is not built yet: B-22 | pass | not run | not run | 2026-12-23 |

## pin-to-screen  (Rust: apps/desktop/tests/e2e/pin_to_screen.rs · card R6-07 · $TS: apps/desktop/e2e/pin-to-screen.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a file pins into a window and close all removes it | | | pass | not run | not run | 2026-12-23 |
| the startup window offers region clipboard and file | | | pass | not run | not run | 2026-12-23 |

## pin-to-screen-cases  (Rust: apps/desktop/tests/e2e/pin_to_screen_cases.rs · card R6-07 · $TS: apps/desktop/e2e/pin-to-screen.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| pintoscreenfromscreen pins the dragged region over its place on the screen | F-PIN-02, F-PIN-03, FS-14-05 | The job `PinToScreenFromScreen` shows the region overlay; a drag of a region (twice, two sizes and places, one app) pins a window of picture + 24 px at the region's place minus the 12 px frame (1x or 2x points); the overlay goes and the hub no longer waits. 50 of 50 runs passed (the old intermittent panic `the user callback was never called` did not occur; fixed by `show_immediate`, 8cf480ed). The pin's pixels are not readable through `pin.probe`: only its size | pass | not run | not run | 2026-12-23 |
| arrows move 1 px shift arrows 10 px zoom ctrl c copies the picture a drag moves the window right click closes | | | pass | not run | not run | 2026-12-23 |
| fromclipboard without a picture pins nothing fromfile pins the given file closeall closes every pin | | | pass | not run | not run | 2026-12-23 |
| opens from the toolbar a saved border size resizes the pin the initial scale applies to the next pin cancel changes nothing | | | pass | not run | not run | 2026-12-23 |
| pintoscreen opens the startup window the clipboard source shows the original s message then pins and closes the window | | | pass | not run | not run | 2026-12-23 |
| pintoscreenfromclipboard pins a 200 100 picture in a 224 124 window picture 2 px border 10 px shadow | | | pass | not run | not run | 2026-12-23 |
| the hover toolbar copies resets the scale opens the options and closes | | | pass | not run | not run | 2026-12-23 |
| wheel scales ctrl wheel changes opacity middle click resets double click minimizes and restores | | | pass | not run | not run | 2026-12-23 |

## pipeline-capture-flags  (Rust: apps/desktop/tests/e2e/pipeline_capture_flags.rs · card R5-19 · $TS: apps/desktop/e2e/pipeline-capture-flags.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a custom path is used when it is missing the secondary path takes over | F-PIPE-28, FS-06-06 | Custom path missing: the pipeline saves under the secondary path (B-16: the pipeline reads the folder from the application settings) | pass | not run | not run | 2026-12-23 |
| a png above the limit is saved as jpeg one below it stays png | F-PIPE-27, FS-06-03 | auto JPEG over the size limit: a PNG above the limit is saved as JPEG, one below it stays PNG | pass | not run | not run | 2026-12-23 |
| copies the folder of the saved file as text | F-PIPE-18, FS-06-01 | CopyFolderPathToClipboard copies the folder of the saved file as text | pass | not run | not run | 2026-12-23 |
| copies the saved files full path as text | F-PIPE-17, FS-06-01 | CopyFilePathToClipboard copies the saved file's full path as text | pass | not run | not run | 2026-12-23 |
| h reads the chosen zone when use custom time zone is on and the local clock when it is off | F-PIPE-31, FS-06-11 | Ignored: the pipeline name pattern has no UseCustomTimeZone setting yet (the settings page only stores it) | not run | not run | not run | |
| jpeg gif bmp and png are written with their own signature and extension | F-PIPE-26, FS-06-11 | encoding by image format: JPEG, GIF, BMP and PNG are written with their own signature and extension | pass | not run | not run | 2026-12-23 |
| opens a pin window with the captured picture | F-PIPE-10, FS-06-01 | Ignored: the pin window is built by B-27 (pin to screen) | pass | not run | not run | 2026-12-23 |
| opens the ocr window for the capture | F-PIPE-22, FS-06-01 | Ignored: the OCR window is built by B-30 (tool windows) | not run | not run | not run | |
| opens the qr code window scanning the saved picture | F-PIPE-21, FS-06-01 | Ignored: the QR code window is built by B-30 (tool windows) | not run | not run | not run | |
| overwrite reuses the name unique name appends a number cancel skips the save but the task finishes | FS-06-04 | file exists: Overwrite reuses the name, UniqueName appends a number, Cancel skips the save but the task finishes | pass | not run | not run | 2026-12-23 |
| puts the captured picture on the clipboard | F-PIPE-09, FS-06-01 | CopyImageToClipboard puts the captured picture on the clipboard | pass | not run | not run | 2026-12-23 |
| puts the saved file not its pixels on the clipboard as a file reference | F-PIPE-16, FS-06-01 | CopyFileToClipboard puts the saved file (not its pixels) on the clipboard as a file reference | pass | not run | not run | 2026-12-23 |
| reveals the saved file in the file manager | F-PIPE-19, FS-06-01 | ShowInExplorer reveals the saved file in the file manager | pass | not run | not run | 2026-12-23 |
| runs an active external program on the saved file | F-PIPE-15, FS-06-01 | Ignored: the tasks file job does not call `actions::run::run_all` yet, so PerformActions runs nothing (not B-17: the list editor is in settings-task-hotkey) | not run | not run | not run | |
| saves the capture and opens the analyze image window | F-PIPE-20, FS-06-01 | Ignored: the Analyze image window is built by B-30 (tool windows) | not run | not run | not run | |
| the sub folder pattern names the folder under the screenshots root | F-PIPE-28, FS-06-06 | `daily-%y` names the folder under the screenshots root (B-16) | pass | not run | not run | 2026-12-23 |
| the thumbnail is a jpeg file | F-PIPE-30, FS-06-01 | thumbnails are JPEG 90: the thumbnail is a JPEG file | pass | not run | not run | 2026-12-23 |
| with auto quality the jpeg quality is searched to fit the limit | F-PIPE-27, FS-06-03 | with auto quality the JPEG quality is searched to fit the limit | pass | not run | not run | 2026-12-23 |
| with thumbnail check size a picture smaller than the thumbnail is not thumbnailed | F-PIPE-14, FS-06-01 | with ThumbnailCheckSize a picture smaller than the thumbnail is not thumbnailed | pass | not run | not run | 2026-12-23 |
| writes a thumbnail next to the picture as a jpeg with the suffix on the name | F-PIPE-14, FS-06-01 | SaveThumbnailImageToFile writes a thumbnail next to the picture as a JPEG with the suffix on the name | pass | not run | not run | 2026-12-23 |
| writes the capture to the screenshots folder under the name pattern | F-PIPE-03, F-PIPE-12, FS-06-01 | SaveImageToFile writes the capture to the screenshots folder under the name pattern | pass | not run | not run | 2026-12-23 |
| writes the picture to the path chosen in the save dialog cancelling writes nothing | F-PIPE-13, FS-06-01 | Ignored: the dialogs fake cannot be answered over the control channel yet: B-14 follow-up (platform.fake.dialogs) | not run | not run | not run | |
| a workflow with its own image format saves in that format and the default run does not | F-PIPE-26, FS-06-11 | a PrintScreen job whose workflow owns its image settings (JPEG) saves a .jpg with the JPEG signature, and an ordinary run saves a .png (ADR 0023) | pass | not run | not run | 2026-12-23 |
| a workflow with its own screenshots folder saves there and the default run does not | F-PIPE-28, FS-06-06 | a PrintScreen job whose workflow overrides the screenshots folder saves its PNG into that folder (the whole folder, not below the root); an ordinary run saves under the screenshots root and leaves the workflow's folder uncreated (`TaskHelpers.GetScreenshotsFolder`) | pass | not run | not run | 2026-12-23 |
| the image format set in the settings document decides the saved file | F-PIPE-26 | JPEG then GIF chosen through settings.set are saved with their own extension and signature | pass | not run | not run | 2026-12-23 |
| a relative screenshots folder starts at the application folder | | | pass | not run | not run | 2026-12-23 |
| a screenshots folder with a variable is expanded to the documents folder | | | pass | not run | not run | 2026-12-23 |
| a custom path with a variable is expanded and used when its folder exists | | | pass | not run | not run | 2026-12-23 |
| a workflow folder with a variable is expanded before the capture is saved | | | pass | not run | not run | 2026-12-23 |

## pipeline-dialogs  (Rust: apps/desktop/tests/e2e/pipeline_dialogs.rs · card R5-19 · $TS: apps/desktop/e2e/pipeline-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a capture asks before uploading prompt checked current host picture with size | S-PIPE-02, F-PIPE-23, F-UP-21, FS-08-05, FS-08-11 | `$TS` :179. A capture with `ShowBeforeUploadWindow` asks first: the window is titled `ShareX - Before upload`, names the file and the current host, the current host's radio is checked, the picture shows with its size badge, and Upload sends it. Was red in C5, fixed since: the title was the kind id `before-upload`, the prompt text was not drawn, the preview read `No preview available` with no badge, and Upload lay below the 560 px window so a click could not land and nothing was uploaded | pass | not run | not run | 2026-12-23 |
| a file above the threshold asks first cancel uploads nothing | S-PIPE-05, F-UP-20, FS-08-05 | `$TS` :409. A file above `ShowLargeFileSizeWarning` asks first; Cancel uploads nothing. Was red in C5, fixed since: the question was never asked, because `show_large_file_size_warning` was set by no document path or command | pass | not run | not run | 2026-12-23 |
| a file upload asks too a non picture shows its name instead of a preview enter uploads | S-PIPE-02, F-PIPE-23, F-UP-21, FS-08-05, FS-08-11 | `$TS` :204. A file upload asks too; a non-picture shows its name instead of a preview; Enter uploads. Was red in C5, fixed since: a `FileUpload` did not open the window with the document's `AfterCaptureJob` flag (only `tasks.configure_pipeline` `afterCapture` opened it) | pass | not run | not run | 2026-12-23 |
| an image url lists the image formats and the user s custom formats a non image url lists o | S-PIPE-03, F-UP-31, F-TASK-30, FS-07-07, FS-08-11, FS-16-06 | `$TS` :277. An image URL lists the image formats and the user's custom formats; a non-image URL lists only the link formats. Was red in C5, fixed since: `ClipboardContentFormats` never became Custom rows (the custom row read empty) | pass | not run | not run | 2026-12-23 |
| cancel skips the upload and keeps the file the task ends without a url | S-PIPE-02, F-PIPE-23, F-UP-21, FS-08-05, FS-08-11 | `$TS` :194. Cancel skips the upload, keeps the file, and the task ends without a URL. Was red in C5, fixed since: `s-pipe-before-cancel` lay below the 560 px window, so the click could not land and the task stayed running | pass | not run | not run | 2026-12-23 |
| changed ticks apply to this run only the next capture shows the settings again | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | c02/c07/r1: changed ticks apply to this run only (copy instead of save); the next capture shows the settings again | pass | not run | not run | 2026-12-23 |
| close and esc close the window with the completion toast off the window does not open fs 0 | S-PIPE-03, F-UP-31, F-TASK-30, FS-07-07, FS-08-11 | `$TS` :326. Close and Esc close the window; with the completion toast off the window does not open (FS-07-07). Was red in C5, fixed since: `s-pipe-afterupload-close` lay below the 420 px window so the click could not land, and Esc of a second upload's window left it open because `AfterUploadWindow` kept one `dismissed` id. The FS-07-07 step (toast off, no window) is only judged once Esc closed the window, and the test judges it now | pass | not run | not run | 2026-12-23 |
| copy is enabled for a picture and copies it instead of saving | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | c06: Copy is enabled for a picture, named Copy image, and copies it instead of saving (the tooltip is not in the tree: not verified) | pass | not run | not run | 2026-12-23 |
| don t show this message again continue uploads and turns the warning off threshold 0 saved | S-PIPE-05, F-UP-20, FS-08-05 | `$TS` :425. `Don't show this message again` + Continue uploads and saves the threshold 0. Was red in C5, fixed since: the large-file question was never asked (same cause as `a file above the threshold asks first`) | pass | not run | not run | 2026-12-23 |
| don t show this message again upload sends every file and turns the warning off saved | S-PIPE-06, F-UP-03, FS-08-01 | `$TS` :482. `Don't show this message again` + Upload sends every file and saves the warning off. Was red in C5, fixed since: the multi-file question was never asked (same cause as `more than 10 files ask first`) | pass | not run | not run | 2026-12-23 |
| enter continues esc cancels | S-PIPE-05, F-UP-20, FS-08-05 | `$TS` :441. a1: Enter continues, Esc cancels the large-file question. Was red in C5, fixed since: the large-file question was never asked (same cause as `a file above the threshold asks first`) | pass | not run | not run | 2026-12-23 |
| enter uses the new name esc cancels the save | S-PIPE-04, F-PIPE-29, FS-06-10 | k01: Enter uses the new name; Esc cancels the save | pass | not run | not run | 2026-12-23 |
| esc cancels enter uploads | S-PIPE-06, F-UP-03, FS-08-01 | `$TS` :495. a1: Esc cancels, Enter uploads the multi-file question. Was red in C5, fixed since: the multi-file question was never asked (same cause as `more than 10 files ask first`) | pass | not run | not run | 2026-12-23 |
| esc cancels the radios form one named group | S-PIPE-02, F-PIPE-23, F-UP-21, FS-08-05, FS-08-11 | `$TS` :219. a1: Esc cancels the question (nothing is uploaded, the task leaves the window) and the destination radios form one group named Destination. Passes. Red proofs: expected 2 groups fails; the native window title, minimum size and always-on-top are NOT VERIFIED (no hook reads them) | pass | not run | not run | 2026-12-23 |
| every control has a role and a name tab moves through them | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | a1: Continue and Cancel are buttons, the flags are check boxes, the name is a text input named File name; Tab puts the focus on a control of the window | pass | not run | not run | 2026-12-23 |
| fixed topmost window header existing path name field and the four cards with their files | S-PIPE-04, F-PIPE-29, FS-06-10 | o1/w1/c01/c02/c03/c04: fixed topmost window; header, existing path, name field and the four cards with their files | pass | not run | not run | 2026-12-23 |
| more than 10 files ask first cancel uploads none | S-PIPE-06, F-UP-03, FS-08-01 | `$TS` :467. More than 10 files ask first; Cancel uploads none. Was red in C5, fixed since: no producer of the multi-file question existed (only `upload.large_file`) | pass | not run | not run | 2026-12-23 |
| opens after a successful upload title names the file not topmost minimum 760 460 header sh | S-PIPE-03, F-UP-31, F-TASK-30, FS-07-07, FS-08-11 | `$TS` :240. After a successful upload the window opens; the title names the file, not topmost, content at least 760 × 460, the header shows the URL. Was red in C5, fixed since: the title was the kind id `after-upload` and the window was 560 × 420. Not topmost, resizable and the minimum size are NOT VERIFIED (no hook reads them) | pass | not run | not run | 2026-12-23 |
| opens from the pipeline titled topmost and resizable with the minimum size | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | Ignored: the window opens from the pipeline now (plan B1); this case reads the native window title, minimum size, always-on-top and resizable state, which no control hook reads and the shell does not set per window kind | not run | not run | not run | |
| the actions open the link the file and its folder copy image copies the picture the previe | S-PIPE-03, F-UP-31, F-TASK-30, FS-07-07, FS-08-11 | `$TS` :298. The actions open the link, the file and its folder; Copy image copies the picture; the preview has its size badge. Was red in C5, fixed since: Open folder and Close lay below the 420 px window, so only two shell requests were seen, and the preview had no size badge (width and height were None) | pass | not run | not run | 2026-12-23 |
| the destinations tab offers the configured hosts as radios the custom uploader by name the | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | R-04: the Destinations tab lists the hosts as radios (the custom uploader as "Custom [Mock host]" selected as the saved default, Imgur not selected); the list equals the before-upload window's; choosing Imgur and Continue sends this run's upload to `api.imgur.com` and none to the custom host; the next capture offers the custom host selected again and Continue uploads there | pass | not run | not run | 2026-12-23 |
| the format rows follow the original order double click enter and cmd c copy the selected r | S-PIPE-03, F-UP-31, F-TASK-30, FS-07-07, FS-08-11 | `$TS` :254. The format rows follow the original order; double-click, Enter and Cmd+C copy the selected row. Was red in C5, fixed since: the three Linked rows (forum, HTML, wiki) were left out without a thumbnail URL, while the original lists them. Cmd+C is NOT VERIFIED (`ui.key` injects key events only, no copy event), the `Copy selected format` button stands in | pass | not run | not run | 2026-12-23 |
| the name field is pre filled without extension enter continues with the new name esc cance | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | c05/k01: the name field is pre-filled without extension; Enter continues with the new name; Esc cancels | pass | not run | not run | 2026-12-23 |
| the preview shows the capture with its size badge its context menu copies the picture | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | c08: the preview shows the capture with its 320 × 200 badge; its context menu copies the picture to the clipboard | pass | not run | not run | 2026-12-23 |
| three tabs the lists hold the flags of this run without the two that open windows | S-PIPE-01, F-PIPE-02, F-PIPE-05, FS-06-09 | c01/c02/c04: three tabs, After capture selected first; the lists hold the flags of this run without the two that open windows; the upload tab holds the after-upload ticks | pass | not run | not run | 2026-12-23 |
| the after upload window closes by itself after a minute when the task asks | S-PIPE-03 F-TASK-27 | `$TS` `upload-windows.test.tsx`: with AutoCloseAfterUploadForm on the window closes 60 s after it opened (Original `_closeTimer`) | pass | not run | not run | 2026-12-23 |
| the after upload window stays open past a minute when the task does not ask | S-PIPE-03 F-TASK-27 | `$TS` `upload-windows.test.tsx`: with AutoCloseAfterUploadForm off (the default) the window is still open after a minute | pass | not run | not run | 2026-12-23 |

## pipeline-windows  (Rust: apps/desktop/tests/e2e/pipeline_windows.rs · card R5-12 · $TS: none, Rust-only cases for the toast window and the pipeline dialogs)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| no pipeline dialog is open while no task waits | S-SHELL-12, F-PIPE-01, S-PIPE-01, S-PIPE-04 | An idle app has no dialog open and settles | pass | not run | not run | 2026-12-23 |
| the toast window shows the title and the text of the notification | S-SHELL-08 | Ignored: the bridge records one tree for all immediate viewports | not run | not run | not run | |
| a waiting quick task question opens the menu and continue answers it | S-SHELL-12, F-PIPE-01, FS-06-09 | A capture whose flags name the menu opens it with Continue, the presets and Cancel; nothing runs while it is open; Continue answers it and the configured flags run | pass | not run | not run | 2026-12-23 |
| a notification opens the toast window which waits without frames until it closes | F-TASK-10, S-SHELL-08, S-COM-10 | `notifications.show` opens the toast viewport; while it only counts down it draws no frame, so the app settles (plan v6 card C2 (3): before, it asked for a frame every 16 ms); closing it keeps the app settled | pass | not run | not run | 2026-12-23 |

## pipeline-flows  (Rust: apps/desktop/tests/e2e/pipeline_flows.rs · card R5-19 · $TS: apps/desktop/e2e/pipeline-flows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| every file below the folder is uploaded on its own without a zip | F-UP-02, FS-08-08 | `$TS` :139. Every file below a folder is uploaded on its own, without a zip. Was red in C5, fixed since: `FileUpload` on a folder did not walk it (the path went as one file; `FolderUpload` walks), 0 uploads, expected a.txt, b.txt, c.txt | pass | not run | not run | 2026-12-23 |
| every upload entry refuses with the message and nothing reaches the host | F-UP-39, F-UP-40, FS-08-12 | `$TS` :194. With `DisableUpload` every upload entry refuses with the message and nothing reaches the host. Was red in C5, fixed since: the document's `DisableUpload` was not followed (only `tasks.configure_upload` set it), so 3 uploads reached the host, expected 0 | pass | not run | not run | 2026-12-23 |
| file upload use name pattern renames the upload process images during file upload runs the image pipeline | F-UP-06, FS-08-09 | `$TS` :153. `FileUploadUseNamePattern` renames the upload; `ProcessImagesDuringFileUpload` runs the image pipeline. Was red in C5, fixed since: `ProcessImagesDuringFileUpload` was read by no production code (it existed only in the config schema and workflow defs), so the picture was not saved as a capture first (saved: none, expected `shot.png`) | pass | not run | not run | 2026-12-23 |
| never more uploads at once than upload limit the next starts as one ends | F-TASK-02, F-TASK-03, FS-07-01 | `$TS` :97. Never more uploads at once than `UploadLimit`; the next starts as one ends. Was red in C5, fixed since: the document's `UploadLimit` was not followed (only `tasks.configure_upload` set it): 4 uploads ran at once, expected 1 | pass | not run | not run | 2026-12-23 |
| off the clipboard picture is only uploaded on it runs the after capture tasks first | F-UP-08, FS-08-02 | `$TS` :178. Off: the clipboard picture is only uploaded; on: it runs the after-capture tasks first. Was red in C5, fixed since: `ProcessImagesDuringClipboardUpload` was read by no production code, so with it on the picture was not saved first (saved: none, expected `shot.png`) | pass | not run | not run | 2026-12-23 |
| stop uploads ends a running upload as stopped and keeps the file | F-TASK-06, FS-07-02 | `$TS` :122. The `StopUploads` job ends a held upload as stopped (`cancelled`) and keeps the file. Passes. Red proofs: expected the file gone fails; production mutation (`tasks.stop_all` a no-op) fails (`completed` instead of `cancelled`) | pass | not run | not run | 2026-12-23 |
| the file is deleted after a successful upload and kept when the upload fails | F-PIPE-24, F-PIPE-25, F-PIPE-32, FS-06-07 | `$TS` :80. With `DeleteFile` after the upload the host has the picture and the local copy is gone; on an HTTP 500 the capture is kept and the task fails. Passes. Red proofs: expected 2 uploads fails; production mutation (the delete effect of features/domain/tasks/src/pipeline/complete.rs:240-249 skipped) fails | pass | not run | not run | 2026-12-23 |
| the output file replaces the captured file as the one that is uploaded | FS-06-08 | Ignored: `$TS` :215. `PerformActions` is not wired into the running pipeline (`PipelineHooks::run_actions` is the unavailable default of features/domain/tasks/src/pipeline/store.rs:44 and `PinHooks` of image_host.rs:56 does not override it): B-16. The upload half runs against the mock host | not run | not run | not run | |
| the capture is named by the name format pattern of the document | | Rust-only. `DefaultTaskSettings.UploadSettings.NameFormatPattern` names the capture (`$TS` sets `nameFormatPattern: "shot"` in `beforeEach` and every case reads `shot.png`). Was red in C5, fixed since: `runtime_settings::frame_hook` handed the pipeline only the save folder and the completion settings, so the capture kept the default name | pass | not run | not run | 2026-12-23 |

## recorder-setup  (Rust: apps/desktop/tests/e2e/recorder_setup.rs · card R8-09 · $TS: apps/desktop/e2e/recorder-setup.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## recording  (Rust: apps/desktop/tests/e2e/recording.rs · card R8-09 · $TS: apps/desktop/e2e/recording.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## recording-setup  (Rust: apps/desktop/tests/e2e/recording_setup.rs · card R8-09 · $TS: apps/desktop/e2e/recorder-setup.test.ts)
- The cases run on the fake FFmpeg (`target/fake-ffmpeg`). The two device cases (FR-30) put it alone on the app's PATH with `FAKE_FFMPEG_DEVICES=1`, so it lists a camera, a microphone, a loopback device and a screen. The three saved-options cases (FR-31) share one session and the scripted file dialog (`platform.fake.dialogs.answer`). Not ported to E2E from `cov-c-ffmpeg-options`: the x264, Xvid, AMD, Intel, GIF, WebP and audio panels; `ui_ffmpeg_options` (window level) covers the x264, NVENC, GIF, audio and Advanced behaviour, and nothing covers the Xvid, AMD, Intel and WebP panels.

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a recording without ffmpeg opens the prompt and cancel closes it | S-NEW-06 S-COM-09 | a recording on an app with no FFmpeg on the PATH opens the FFmpeg-missing prompt; Cancel closes it | pass | not run | not run | 2026-12-23 |
| record on the setup bar starts the recording | S-REC-02 F-REC-21 | Record on the setup bar continues into the recorder bar | pass | not run | not run | 2026-12-23 |
| the ffmpeg options window lists the devices ffmpeg reports | F-REC-02 S-REC-03 | FR-30: the options window asks for the device list when it opens; its status line counts the camera, the microphone and the loopback device of the fake (3), not the screen | pass | not run | not run | 2026-12-23 |
| the ffmpeg options window opens | S-REC-03 | the `recording.open_options` job opens the window and it draws its content | pass | not run | not run | 2026-12-23 |
| the setup bar offers the microphone ffmpeg reports | F-REC-21 S-REC-02 | FR-30: the bar opens, asks for the device list, and its microphone button then names `Test Microphone` | pass | not run | not run | 2026-12-23 |
| the setup bar opens first and cancel records nothing | S-REC-02 F-REC-21 | with the bar on, the setup bar opens first and nothing records; Cancel closes it and starts nothing | pass | not run | not run | 2026-12-23 |
| browse in the ffmpeg options window stores the picked program | F-REC-03 S-REC-03 | FR-31: with the custom path on, Browse… asks the (scripted) file dialog; the picked program is in the path box and in `ApplicationConfig.json` | pass | not run | not run | 2026-12-23 |
| the ffmpeg options window shows the saved options and reset keeps the path and sources | F-REC-03 S-REC-03 | FR-31: the window opens on the saved custom path; Reset asks first, then the file has the default codec, the saved path and audio source, all under the file's own keys (no `cliPath`) | pass | not run | not run | 2026-12-23 |
| the video tab shows the panel of the saved codec | F-REC-03 S-REC-03 | FR-31 (`$TS` cov-c-ffmpeg-options, NVIDIA panel): a saved `h264_nvenc` shows the NVENC panel and not the x264 one | pass | not run | not run | 2026-12-23 |
| the device list uses the custom ffmpeg path of the settings | | | pass | not run | not run | 2026-12-23 |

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
| a manual proxy entered in the settings is used by the next upload none goes direct again | FS-01-10 F-APP-14 | `$TS` runtime-settings.test.ts:111. A manual proxy typed in the settings (Manual, host, port) is saved and used by the next upload; None goes direct again (a recording forward proxy sees the mock host's request, then nothing). Was red in C5, fixed since: the settings were saved but no upload used them, the proxy saw no request (`HttpConfig.proxy_url` had no producer from `ProxySettings`) | pass | not run | not run | 2026-12-23 |
| a new tray left click action runs on the next click | FS-01-10 | Ignored: the control channel has no tray icon click: B-10 (tray and menus E2E) | not run | not run | not run | |
| disable hotkeys unregisters the workflow hotkeys and re enabling registers them again | FS-01-10 F-APP-14 | Ignored: the app does not re-register hotkeys after a DisableHotkeys edit (the saved flag changes, the registered set does not): B-9 (the `DisableHotkeys` job itself is handled since plan step B3 and toggles the registered set, but nothing writes its result to ApplicationConfig or applies an edited flag at run time) | not run | not run | not run | |
| show tray icon off hides the tray icon at once on brings it back | FS-01-10 S-SET-01 | Ignored: the control channel cannot tell whether the tray icon is shown: B-10 (tray and menus E2E) | not run | not run | not run | |
| a manual proxy with credentials sends basic proxy authorization and keeps the password out of state and files | FS-01-10 F-APP-14 | Manual proxy with a user name and a password that hold `:`, `@` and `%` (`pa:ss@wo%41:rd`): a request to the mock host reaches the proxy with `Proxy-Authorization: Basic cHJveHktdXNlcjpwYTpzc0B3byU0MTpyZA==` (the base64 of `proxy-user:pa:ss@wo%41:rd`); the password (raw, percent-escaped and base64) is absent from `state.inspect` and from every saved JSON file of the personal folder; an empty user name sends no `Proxy-Authorization`. Red check: with the userinfo escaping disabled the header was `Basic cHJveHktdXNlcjpwYTpzc0B3b0E6cmQ=` and the case failed | pass | not run | not run | 2026-12-23 |

## settings-appearance  (Rust: apps/desktop/tests/e2e/settings_appearance.rs · card R5-21 · $TS: apps/desktop/e2e/settings-appearance.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| choosing a language switches every open window at once right to left languages mirror automatic follows the os | F-L10N-01 | Ignored: the language switch of open windows and the right-to-left mirroring need the translations and themes E2E: B-51 | not run | not run | not run | |
| system light dark and the accent colour restyle every window | F-THEME-01 | Ignored: restyling every window needs the themes E2E and screenshots: B-51 | not run | not run | not run | |

## settings-application  (Rust: apps/desktop/tests/e2e/settings_application.rs · card R5-21 · $TS: apps/desktop/e2e/settings-application.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a checkbox a number and a combo are saved to application config json | S-SET-01 F-UI-18 | a checkbox, a number and a combo are saved to ApplicationConfig.json | pass | not run | not run | 2026-12-23 |
| a clipboard format is added through the overlay and saved | S-SET-01 F-UI-18 | a clipboard format is added through the overlay and saved | pass | not run | not run | 2026-12-23 |
| language needs a restart the banner appears | S-SET-01 F-UI-18 | language needs a restart: the banner appears | pass | not run | not run | 2026-12-23 |
| opens from the navigation with the design s pages and general selected | S-SET-01 F-UI-18 | opens from the navigation with the design's pages and General selected | pass | not run | not run | 2026-12-23 |
| search finds the proxy page s controls | S-SET-01 F-UI-18 | Ignored: the navigation search filters page titles only, there is no control search result view: B-16 follow-up (R5-13 application settings window) | not run | not run | not run | |

## settings-application-sweep  (Rust: apps/desktop/tests/e2e/settings_application_sweep.rs · card R5-21 · $TS: apps/desktop/e2e/settings-application-sweep.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| general install dev build is shown and enabled | S-SET-01 F-UPD-04 | General ▸ Install dev build… is shown and enabled (it checks the Dev channel; not clicked: network) | pass | not run | not run | 2026-12-23 |
| page advanced | P3-32 S-SET-01 F-UI-18 | page advanced: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| page checklist | P3-32 S-SET-01 F-UI-18 | page checklist: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| page clipboard formats | P3-32 S-SET-01 F-UI-18 | page clipboard-formats: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| page general | P3-32 S-SET-01 F-UI-18 | page general: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| page history | P3-32 S-SET-01 F-UI-18 | page history: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| page integration | P3-32 S-SET-01 F-UI-18 | page integration: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| page main window | P3-32 S-SET-01 F-UI-18 | page main-window: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| page paths | P3-32 S-SET-01 F-UI-18 | page paths: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| page print | P3-32 S-SET-01 F-UI-18 | page print: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| page proxy | P3-32 S-SET-01 F-UI-18 | page proxy: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| page settings | P3-32 S-SET-01 F-UI-18 | page settings: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| page theme | P3-32 S-SET-01 F-UI-18 | page theme: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| page upload | P3-32 S-SET-01 F-UI-18 | page upload: every control's state, and every change saves to ApplicationConfig.json and reverts | pass | not run | not run | 2026-12-23 |
| paths the personal folder previews the folder in use browse cancelled keeps it open opens both folders | S-SET-01 F-APP-06 | Ignored: needs a native folder dialog answer hook and a shell-open log (R5-13 gap): B-19 follow-up | not run | not run | not run | |
| settings export settings and history choices export is disabled with neither | S-SET-01 F-SET-14 | Settings ▸ Export…: Settings and History choices; Export is disabled with neither | pass | not run | not run | 2026-12-23 |
| the proxy password is a secret typing it never writes it to application config json | S-SET-01 F-SET-13 | the proxy password is a secret: typing it never writes it to ApplicationConfig.json | pass | not run | not run | 2026-12-23 |

## settings-fanout  (Rust: apps/desktop/tests/e2e/settings_fanout.rs · card R5-21 · $TS: apps/desktop/e2e/settings-fanout.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| settings changes rebuild the menus from the last read and coming back to the app reads the windows again | F-UI-02 S-NEW-05 PS-03 | Ignored: needs a counter of the window listings the platform helper was asked for: B-53 (performance and soak) | not run | not run | not run | |

## settings-hotkeys  (Rust: apps/desktop/tests/e2e/settings_hotkeys.rs · card R5-17 · $TS: apps/desktop/e2e/settings-hotkeys.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a duplicate hotkey marks both rows and the second fails | | | pass | not run | not run | 2026-12-23 |
| add job and record saves and registers | | | pass | not run | not run | 2026-12-23 |
| command is the win flag and escape clears | | | pass | not run | not run | 2026-12-23 |
| duplicate move and remove change the saved list | | | pass | not run | not run | 2026-12-23 |
| edit task opens the task settings | | | pass | not run | not run | 2026-12-23 |
| only edited workflows show in the tray menu | | | not run | not run | not run | |
| recording ignores presses of other hotkeys | | | pass | not run | not run | 2026-12-23 |
| the disable hotkeys workflow toggles off and on | | | not run | not run | not run | 2026-11-27 |
| the job picker disables what this mac cannot run | | | not run | not run | not run | |
| the macos defaults are registered | | | pass | not run | not run | 2026-12-23 |
| the toolbar needs a selection | | | pass | not run | not run | 2026-12-23 |
| the tray disables and the banner enables | | | not run | not run | not run | |

## settings-lifecycle  (Rust: apps/desktop/tests/e2e/settings_lifecycle.rs · card R5-16 · $TS: apps/desktop/e2e/settings-lifecycle.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| fs 02 08 f set 01 f set 08 f hk 07 checkprereleaseupdates becomes updatechannel prerelease fs 02 11 hotkeyrepeatlimit 50 loads as 200 the save stamps the version | FS-02-08 F-SET-01 F-SET-08 F-HK-07 | CheckPreReleaseUpdates becomes UpdateChannel PreRelease; [FS-02-11] HotkeyRepeatLimit 50 loads as 200; the save stamps the version | pass | not run | not run | 2026-12-23 |
| fs 02 09 no migration updatechannel stays release fs 02 11 the repeat limit floor still applies | FS-02-09 | no migration: UpdateChannel stays Release; [FS-02-11] the repeat limit floor still applies | pass | not run | not run | 2026-12-23 |
| fs 02 13 path and device values written by windows survive the load save cycle untouched | FS-02-13 | path and device values written by Windows survive the load → save cycle untouched | pass | not run | not run | 2026-12-23 |
| fs 02 02 the wrong typed playsoundaftercapture falls back to its default alone fs 02 14 unknown values are written back | FS-02-02 | the wrong-typed PlaySoundAfterCapture falls back to its default alone; [FS-02-14] unknown values are written back | pass | not run | not run | 2026-12-23 |
| fs 02 12 the plaintext proxy password leaves the json for the secret store and is still in use | FS-02-12 | Ignored: needs a secret-store read hook: B-19 follow-up (control hook `platform.fake.secrets`) | not run | not run | not run | |
| fs 02 05 f set 03 usemachinespecificuploadersconfig uploadersconfig machine json is created from the shared file | FS-02-05 F-SET-03 | Ignored: needs the machine name of the e2e platform: B-29 | not run | not run | not run | |
| fs 02 10 f set 04 f set 02 the custom hotkeys folder is loaded and saved fs 02 04 a default using section is written as null | FS-02-10 F-SET-04 F-SET-02 | Ignored: needs the hotkey settings document written by the app: B-17 | not run | not run | not run | |
| fs 02 03 f set 10 f set 11 saves go through a temp file and keep a per save backup and one weekly backup | FS-02-03 F-SET-10 F-SET-11 | Ignored: needs the backup naming of the settings store checked end to end: B-16 follow-up | not run | not run | not run | |
| fs 02 06 f set 15 export writes the archive after a change import restores the exported file keeps the old one and asks for a restart | FS-02-06 F-SET-15 | Ignored: needs a native file dialog answer hook (R5-13 gap): B-19 follow-up | not run | not run | not run | |
| fs 02 01 f set 06 a corrupt file falls back to temp then the per save backup then the newest weekly backup then defaults | FS-02-01 F-SET-06 | a corrupt file falls back to .temp, then the per-save backup, then the newest weekly backup, then defaults | pass | not run | not run | 2026-12-23 |
| fs 02 07 f set 17 the temp folder is deleted and only the newest n backups and logs are kept | FS-02-07 F-SET-17 | Ignored: needs the start-up cleanup run on the seeded folder: B-16 follow-up | not run | not run | not run | |
| f set 16 reset settings deletes the files and loads the defaults | F-SET-16 | Reset settings deletes the files and loads the defaults | pass | not run | not run | 2026-12-23 |

## settings-secrets  (Rust: apps/desktop/tests/e2e/settings_secrets.rs · card R5-16 · $TS: apps/desktop/e2e/settings-secrets.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| an unrelated change costs no encryption and no write of the secrets file a changed secret costs one encryption | F-SET-13 F-SET-19 PS-17 | Ignored: needs the secure store counters as a control hook (`platform.fake.secrets.counts`): B-19 follow-up | not run | not run | not run | |

## settings-task  (Rust: apps/desktop/tests/e2e/settings_task.rs · card R5-21 · $TS: apps/desktop/e2e/settings-task.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a workflow with overridden after capture tasks uses them when its hotkey is pressed | F-HK-02 FS-03-01 | Ignored: needs the workflow editing flow and a capture through the hotkey: B-15 (pipeline and tasks E2E) | not run | not run | not run | |
| the default task settings open from the navigation and a change is saved | S-SET-02 F-UI-19 | the default task settings open from the navigation and a change is saved | pass | not run | not run | 2026-12-23 |
| ui f 7 01 a group row opens the group page in the real window | | | pass | not run | not run | 2026-12-23 |

## settings-task-sweep  (Rust: apps/desktop/tests/e2e/settings_task_sweep.rs · card R5-21 · $TS: apps/desktop/e2e/settings-task-sweep.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| capture preconfigured region boxes save as a rectangle the shadow options are windows only | S-SET-02 F-UI-19 | Ignored: the region editor is still the 'not available yet' placeholder: B-17 follow-up (R5-14 task settings custom editors) | not run | not run | not run | |
| notifications configure edits the toast buttons in the overlay save writes them cancel does not | S-SET-02c | Notifications ▸ Configure… edits the toast buttons in the overlay; Save writes them, Cancel does not | pass | not run | not run | 2026-12-23 |
| notifications toast options follow the toast switch browse fills a custom sound path | S-SET-02 F-UI-19 | Ignored: needs a native file dialog answer hook for Browse… (R5-14 gap): B-19 follow-up | not run | not run | not run | |
| ocr language and time zone are combos | S-SET-02 F-UI-19 | Ignored: the OCR language and time zone editors are still placeholders: B-42 (OCR languages) and B-17 follow-up | not run | not run | not run | |
| page t actions | P3-32 S-SET-02 F-UI-19 | page t-actions: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t advanced | P3-32 S-SET-02 F-UI-19 | page t-advanced: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t capture | P3-32 S-SET-02 F-UI-19 | Ignored: the page opens since UI-F-7-01 but holds only the override card, buttons and hints (no persisted control of its own to sweep); its content is checked by the kittest `ui_task.rs` UI-F-7-02..04 | not run | not run | not run | |
| page t capture ocr | P3-32 S-SET-02 F-UI-19 | page t-capture-ocr: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t capture region | P3-32 S-SET-02 F-UI-19 | page t-capture-region: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t capture screen recorder | P3-32 S-SET-02 F-UI-19 | page t-capture-screen-recorder: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t general | P3-32 S-SET-02 F-UI-19 | Ignored: the page opens since UI-F-7-01 but holds only the override card, buttons and hints (no persisted control of its own to sweep); its content is checked by the kittest `ui_task.rs` UI-F-7-02..04 | not run | not run | not run | |
| page t general notifications | P3-32 S-SET-02 F-UI-19 | page t-general-notifications: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t image | P3-32 S-SET-02 F-UI-19 | Ignored: the page opens since UI-F-7-01 but holds only the override card, buttons and hints (no persisted control of its own to sweep); its content is checked by the kittest `ui_task.rs` UI-F-7-02..04 | not run | not run | not run | |
| page t image effects | P3-32 S-SET-02 F-UI-19 | page t-image-effects: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t image thumbnail | P3-32 S-SET-02 F-UI-19 | page t-image-thumbnail: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t tools | P3-32 S-SET-02 F-UI-19 | page t-tools: every control's state, and every change saves to DefaultTaskSettings and reverts (the Screen color picker card; the parent row opens its own page since UI-F-7-01) | pass | not run | not run | 2026-12-23 |
| page t tools image editor | P3-32 S-SET-02 F-UI-19 | page t-tools-image-editor: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t tools mouse highlighter | P3-32 S-SET-02 F-UI-19 | page t-tools-mouse-highlighter: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t upload | P3-32 S-SET-02 F-UI-19 | Ignored: the page opens since UI-F-7-01 but holds only the override card, buttons and hints (no persisted control of its own to sweep); its content is checked by the kittest `ui_task.rs` UI-F-7-02..04 | not run | not run | not run | |
| page t upload clipboard | P3-32 S-SET-02 F-UI-19 | page t-upload-clipboard: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t upload file naming | P3-32 S-SET-02 F-UI-19 | page t-upload-file-naming: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t upload filters | P3-32 S-SET-02 F-UI-19 | page t-upload-filters: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| page t watch folders | P3-32 S-SET-02 F-UI-19 | page t-watch-folders: every control's state, and every change saves to DefaultTaskSettings and reverts | pass | not run | not run | 2026-12-23 |
| screen recorder device combos list default first mouse highlighter options opens its page | S-SET-02 F-UI-19 | the three recorder device combos (system audio, microphone, camera) list their Default entry first and then the devices the system's FFmpeg reports (BlackHole 2ch, Test Microphone, Test Camera of the fake); Mouse highlighter options… opens the highlighter page | pass | not run | not run | 2026-12-23 |
| the ocr language combo lists the ocr hosts languages | S-SET-02 F-UI-19 | FR-30: the OCR language combo of the task settings lists the OCR host's languages (more than one), sorted by display name, English among them | pass | not run | not run | 2026-12-23 |

## settings-workflows  (Rust: apps/desktop/tests/e2e/settings_workflows.rs · card R5-17 · $TS: apps/desktop/e2e/settings-workflows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| add a workflow pick its job and record a hotkey | | | pass | not run | not run | 2026-12-23 |
| lists the default workflows with statuses and the toolbar state | | | pass | not run | not run | 2026-12-23 |
| reset asks for confirmation and restores the default list | | | pass | not run | not run | 2026-12-23 |

## shell-app-windows  (Rust: apps/desktop/tests/e2e/shell_app_windows.rs · card R5-20 · $TS: apps/desktop/e2e/shell-app-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| s new 02 o1 s new 02 c01 s new 02 p1 permission ffmpeg and hotkey rows open system settings opens the pane | S-NEW-02, F-NEW-02 | Settings > Checklist lists screen recording, accessibility, input monitoring (fake permissions); Open System Settings records the `x-apple.systempreferences:` ScreenCapture URL on the launcher fake (macOS only) | pass | not run | not run | 2026-12-23 |
| s shell 06 a1 every link is a named button reachable with tab | S-SHELL-06 | Every About link is a named button; Tab reaches them | pass | not run | not run | 2026-12-23 |
| s shell 06 c02 s shell 06 c04 team and links sections each link goes to its page | S-SHELL-06 | Website link reaches the launcher as a URL (skipped in `$TS`; run here because the launcher recorder exists) | pass | not run | not run | 2026-12-23 |
| s shell 06 c03 the update panel ends in one of the designed states with its text | S-SHELL-06 | The probe ends in the status line or the update link, with text (real network in the e2e build until R10) | pass | not run | not run | 2026-12-23 |
| s shell 06 o1 s shell 06 w1 s shell 06 c01 opens from the navigation brand panel with version and copyright | S-SHELL-06 | About opens from the navigation: version, commit, platform and copyright. The window is 520×420, not the `$TS` 920×540 (deviation, see handoff R5-15) | pass | not run | not run | 2026-12-23 |
| s shell 07 a1 esc on the confirmation cancels without uploading | S-SHELL-07 | Upload asks first; Esc cancels the confirmation and nothing is uploaded | pass | not run | not run | 2026-12-23 |
| s shell 07 c01 s shell 07 c02 loaded components appends the runtime versions copy all puts the whole log on the clipboard | S-SHELL-07 | Loaded components appends the build line; Copy all puts the whole log on the platform clipboard | pass | not run | not run | 2026-12-23 |
| s shell 07 c03 s shell 07 c06 open log file opens the log the startup path link reveals the app | S-SHELL-07 | Open log file opens the Logs folder; the startup path link reveals the app (launcher fake) | pass | not run | not run | 2026-12-23 |
| s shell 07 c04 s shell 07 c07 upload log asks first upload sends the log as a text task | S-SHELL-07 | With the mock host as the custom text uploader (seeded `UploadersConfig.json`, `DefaultTaskSettings.TextDestination` = `CustomTextUploader`) and a line written with `logs.write`: Upload log… opens the confirmation titled "Upload debug log?" with the warning "The debug log can contain sensitive information. Are you sure you want to proceed?" and no request has reached the host; Escape closes it, still no request has reached the host and no task exists, and the question can be asked again; Upload closes it and exactly one `POST` reaches the host with the logged line in its multipart body; the one task is a text task (`dataType` `text`) in the phase `completed`. Runs in a third app (the seeded host would count against the Esc case). Red checks: `upload_log` a no-op gives "Timed out waiting for the log upload"; `upload_log` posting another text fails the body assertion | pass | not run | not run | 2026-12-23 |
| s shell 07 o1 s shell 07 w1 s shell 07 c05 opens from debug show debug log new lines arrive live | S-SHELL-07 | Debug > Show debug log opens the window (800×500, not the `$TS` 850×600); new lines arrive live | pass | not run | not run | 2026-12-23 |

## shell-main-window  (Rust: apps/desktop/tests/e2e/shell_main_window.rs · card R5-20 · $TS: apps/desktop/e2e/shell-main-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| f app 20 fs 19 11 s shell 01 w1 closing hides to the tray the first time with the toast | F-APP-20, FS-19-11, S-SHELL-01 | The first close hides the window to the tray and shows the toast "ShareX is minimized to the system tray." (text read from the toast window) and clears FirstTimeMinimizeToTray; the second close hides with no toast. The hide waits (up to 3 s) for the toast window: eframe 0.37 cannot open a window while the root is hidden (bug row below) | pass | not run | not run | 2026-12-23 |
| fs 19 02 fs 19 10 s shell 03 o1 s shell 03 c01 tools opens the grid by category edit mode hides a tool and finish editing keeps it hidden | FS-19-02, FS-19-10, S-SHELL-03 | Tools flyout lists 5 categories; Edit tools gives each tool a switch (on for a shown tool, off for a hidden one); switching Ruler off and finishing hides it and saves MainMenuBuilder_Ruler in HiddenTools; switching it on shows it again. DEVIATION: the edit row is glyph + switch with the tool name, `$TS` keeps the tool button next to the switch | pass | not run | not run | 2026-12-23 |
| fs 19 02 s shell 02 c02 s shell 01 c04 with uploads disabled the upload entry is disabled not removed | FS-19-02, S-SHELL-02 | No test of its own: the fs 19 09 row checks that the Upload entry stays listed and is disabled with DisableUpload | not run | not run | not run | |
| fs 19 09 upload disabled gates upload after upload tasks destinations destination settings and custom uploader settings the rest stays enabled | FS-19-09, FS-19-02 | With DisableUpload the Upload, After upload, Destinations, Destination settings and Custom uploader settings entries are disabled but still listed; Capture, After capture, Application settings and Image history stay enabled; all enabled again when it is off | pass | not run | not run | 2026-12-23 |
| s shell 01 c01 the theme toggle switches the theme the pin toggles always on top on the native window | S-SHELL-01 | Theme toggle: label Dark to Light, ThemeOptions saved and the drawn background turns light (pixels read). BUG found in B4 and fixed: the saved theme never reached the appearance. The pin sets and clears the native window level (`window.state topmost`) | pass | not run | not run | 2026-12-23 |
| s shell 01 c05 c11 s shell 01 k01 tiles have title picture and selection ctrl and shift click select | S-SHELL-01 | Two captures give two tiles with title, no failed badge, kind image; plain click selects one, Ctrl/Cmd adds, Shift selects the range; ShowThumbnailTitle off hides the titles. The picture pixels are checked in task-grid-pictures | pass | not run | not run | 2026-12-23 |
| s shell 01 c12 s shell 01 s05 s shell 01 m25 dropping one image tile on another s vertical zone combines both into a new task | S-SHELL-01 | Tile drop combines. NOT RE-RUN: the combine-horizontal and combine-vertical task actions now have a handler and are no longer in UNAVAILABLE_ACTIONS (BUG-11, `tasks.action` in `apps/desktop/tests/task_menu_actions.rs`); the drop sends them (`finish_combine`), so it should now run, but this e2e case was not re-run after that change (the columns stay "not run") | not run | not run | not run | |
| s shell 01 c13 s shell 01 s01 the empty state lists the configured hotkeys with their status | S-SHELL-01 | The empty state shows the hint text and one row per configured hotkey; every row carries the status registered or failed | pass | not run | not run | 2026-12-23 |
| s shell 01 c14 s shell 01 s04 dragging files over the window shows the drop overlay | S-SHELL-01 | Drop overlay while dragging. Ignored: channel cannot start an OS drag-enter (R5-07 follow-up) | not run | not run | not run | |
| s shell 01 k02 k15 enter copy and command shortcuts act on the selection | S-SHELL-01 | Shortcuts on the selection. Ignored: needs capture fake (R5-10), clipboard and opener fakes | not run | not run | not run | |
| s shell 01 m01 m28 the context menu of an image file lists the applicable entries in order the background menu clears | S-SHELL-01, F-TASK-25 | Right click on an image tile: the menu lists Open, Copy, Upload, Edit image, ... Clear in the `$TS` order, nested levels sit in their own columns; the background menu offers Clear. Of the actions only the 10 that `$TS` keeps without a handler stay listed disabled (UNAVAILABLE_ACTIONS: upload, download, resize-image, delete-remote, shorten-url, share-url, lens-search, bing-search, show-qr, ocr); the 13 others (BUG-11) are enabled when they apply. The `pass` of this row is from before BUG-11: this e2e case was not re-run after that change | pass | not run | not run | 2026-12-23 |
| s shell 01 m29 dragging a tile starts an os file drag of its file | S-SHELL-01 | OS file drag. Ignored: needs capture fake (R5-10) and an OS drag observation | not run | not run | not run | |
| s shell 01 o1 s shell 01 w1 opens 900 720 at least 760 wide resizable titled sharex | S-SHELL-01 | Title "ShareX", content ≈892×712 (900×720 window). PARTIAL: the native min width 760 and resizability are not observable | pass | not run | not run | 2026-12-23 |
| s shell 02 c07 an after capture checkbox is saved to the default task settings | S-SHELL-02 | After capture > Pin to screen is a checkbox (off), a click saves it in DefaultTaskSettings.AfterCaptureJob and the menu shows it checked; a second click clears the flag again | pass | not run | not run | 2026-12-23 |
| s shell 02 c16 s shell 02 c18 history opens s hist 01 about opens s shell 06 | S-SHELL-02 | History and About windows open. Ignored: History not registered (R7-14); About is covered in shell-app-windows | not run | not run | not run | |
| s shell 02 o1 s shell 02 c01 c18 the navigation lists every entry submenus open with their items | S-SHELL-02, F-UI-09 | Entries in order, entry ids, Capture items, Debug submenu opens (a real pointer click opens each popup; `ui.clickId` does not) | pass | not run | not run | 2026-12-23 |
| a toast raised while the main window is hidden to the tray shows and the app keeps running | F-APP-20, FS-19-11, S-SHELL-01 | A toast raised while the main window is hidden to the tray (`window.close`) shows and the app keeps answering. Fixed in Stage A4: the toast windows are created once, parked invisible, and only shown or hidden later (eframe 0.37 cannot create a window while the root is hidden; egui panics at context.rs:4714). Passes in the 2026-12-11 run | pass | not run | not run | 2026-12-23 |
| a capture while the main window is hidden to the tray saves the file and the app keeps running | F-CAP-01, FS-05-01, F-RGN-04, FS-05-03, F-APP-20, FS-19-11, S-SHELL-01 | Three steps, each on an app of its own, main window hidden to the tray (ShowTray on, FirstTimeMinimizeToTray off, `window.close`): (1) fullscreen with SaveImageToFile only saves `shot.png` and the app answers (passes); (2) fullscreen with ShowAfterCaptureWindow + SaveImageToFile opens the after-capture window and Continue saves; (3) region: the overlay opens and a drag saves. FIXED, 2026-12-11: the app ended with exit 101 ("egui backend is implemented incorrectly - the user callback was never called", egui-0.37.0 context.rs:4714) when a capture opened a window of its own over the hidden main window. Cause: eframe 0.37 repaints a hidden root outside the event-loop context, so `show_viewport_immediate` cannot create the window and returns without calling the content. The after-capture, question and region-overlay windows now go through `sx_ui_kit::viewport::show_immediate` (`crates/ui-kit/src/viewport.rs`): it creates a missing window hidden by a deferred viewport, forces one root repaint, and shows the window once it exists. Before the fix: 6 of 6 runs red (steps 2 and 3 both ended the app). Also fixed for step 3: the region overlay lets the pointer through the toolbar while a drag is on (`$TS` `passThrough`), otherwise a release over the toolbar was swallowed and the drag never ended. After the fix: 36 of 36 runs green (12 + 24 on the final code) with the window list faked empty (`SHAREX_E2E_FAKE_WINDOWS='{"windows":[],"active":""}'`). STILL RED when the test is run as is on a machine that has a real window under the dragged area (here VS Code): step 3 saves `Code_<date>.png` instead of `shot.png`, because the region takes the real window under its centre and names the file with the active-window pattern (`NameFormatPatternActiveWindow`). The test sets only `SHAREX_E2E_FAKE_CAPTURE`, not `SHAREX_E2E_FAKE_WINDOWS`, so its step 3 depends on the desktop it runs on. Needs an owner decision (add the fake window list to the test, or make the e2e app use an empty window list when only a fake capture is set) | pass | not run | not run | 2026-12-23 |

## shell-quick-windows  (Rust: apps/desktop/tests/e2e/shell_quick_windows.rs · card R5-20 · $TS: apps/desktop/e2e/shell-quick-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| c01 c02 a click on a button runs its job the separator entry draws a divider | S-SHELL-09 | Button runs its job; divider. Ignored: toolbar not built (R9-07) | pass | not run | not run | 2026-12-23 |
| c01 text dropped on the window is uploaded as text | S-SHELL-11 | BLOCKED: waits for R7-13 (drop window) | not run | not run | not run | |
| c02 an empty drop uploads nothing | S-SHELL-11 | BLOCKED: waits for R7-13 (drop window) | not run | not run | not run | |
| c02 c03 c04 c05 c06 add creates a named item move reorders remove deletes reset restores the defaults | S-SHELL-13 | Item add/move/remove/reset. Ignored: editor not built (R9-07) | pass | not run | not run | 2026-12-23 |
| c02 move down reorders and saves the list at once the strip follows | S-SHELL-10 | Move down saves at once. Ignored: toolbar editor not built (R9-07) | pass | not run | not run | 2026-12-23 |
| c03 c04 add offers every job in a menu and inserts the chosen one after the selection remove and delete take rows out | S-SHELL-10 | Add menu, insert, remove, delete. Ignored: toolbar editor not built (R9-07) | pass | not run | not run | 2026-12-23 |
| c03 the context menu has the lock stay on top run at start up edit and close entries | S-SHELL-09 | Context menu entries. Ignored: toolbar not built (R9-07) | pass | not run | not run | 2026-12-23 |
| c05 close closes the editor window | S-SHELL-10 | Close closes the editor. Ignored: toolbar editor not built (R9-07) | not run | not run | not run | |
| c07 the item dialog s cancel adds nothing | S-SHELL-13 | Cancel adds nothing. Ignored: editor not built (R9-07) | pass | not run | not run | 2026-12-23 |
| o1 c01 c02 lists the presets as buttons plus continue and cancel continue keeps the configured flags | S-SHELL-12 | o1/c01/c02: the menu opens with preset buttons, Continue and Cancel; Continue runs the configured flags (the file is saved); the window root id `s-shell-12` is not published by any dialog window: not verified | pass | not run | not run | 2026-12-23 |
| o1 c01 c06 lists the quick tasks reset asks first and cancel keeps the list | S-SHELL-13 | Reset asks first. Ignored: editor not built (R9-07) | pass | not run | not run | 2026-12-23 |
| o1 c01 lists one row per entry move up and move down are enabled only where they can act | S-SHELL-10 | Row per entry, move buttons enabled where they can act. Ignored: toolbar editor not built (R9-07) | pass | not run | not run | 2026-12-23 |

## shell-toast  (Rust: apps/desktop/tests/e2e/shell_toast.rs · card R5-19 · $TS: apps/desktop/e2e/shell-toast.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a left click runs the configured action close notification closes the toast | S-SHELL-08, S-COM-10, F-CAP-02, F-TASK-12 | Ignored: the toast click actions are not wired to the shell yet and the toast log fake does not exist: B-30 (windows follow-up) | not run | not run | not run | |
| ends by itself after the duration and the fade | S-SHELL-08, S-COM-10, F-CAP-02, F-TASK-12 | c02: ends by itself after the duration and the fade | pass | not run | not run | 2026-12-23 |
| shows the title and text of the tip under both the toast and its alias root | S-SHELL-08, S-COM-10, F-CAP-02, F-TASK-12 | Ignored: the toast viewport exposes no widget tree to the control channel: B-30 (windows follow-up) must make it inspectable | not run | not run | not run | 2026-11-27 |
| while the pointer is over the toast the timer is paused leaving restarts it | S-SHELL-08, S-COM-10, F-CAP-02, F-TASK-12 | Ignored: the toast's own hover cannot be addressed over the control channel yet: B-30 (windows follow-up) must add a toast pointer hook | not run | not run | not run | |
| each toast opens where its placement names | S-SHELL-08, FS-16-01 | FR-51: five toasts with placements TopLeft, TopRight, MiddleCenter, BottomRight, BottomLeft open at the corner/centre of the fake display's work area (0,60 1280x660, 10 point margin) and the OS reports the 320x96 window at exactly that spot | pass | not run | not run | 2026-12-23 |
| the drop window opens where its settings name and esc closes it | S-SHELL-11, F-UI-16, FS-19-06 | FR-52: after DropSize 400, DropOffset 20, DropAlignment TopLeft the `DragDropUpload` job opens the drop window at 400x400 and (20, 80) inside the fake display's work area (0,60 1280x660); Esc closes it | pass | not run | not run | 2026-12-23 |
| a toast window is gone after it expires | | | pass | not run | not run | 2026-12-23 |

## shell-toolbar-drop  (Rust: apps/desktop/tests/e2e/shell_toolbar_drop.rs · card R5-20 · $TS: apps/desktop/e2e/shell-toolbar-drop.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| is placed by dropsize dropoffset and dropalignment uses dropopacity and closes with escape | F-UI-16, FS-19-06 | Placement and Esc: covered by shell-toast `the drop window opens where its settings name and esc closes it`. Opacity on screen: no pixel probe in the channel, covered only by unit tests (`drop_opacity_bytes`, `show_drop`) | not run | not run | not run | |
| opens the strip when actionstoolbarrunatstartup is on and stays closed when it is off | F-APP-13 | Strip opens at start-up per the setting. Ignored: toolbar not built (R9-07) | not run | not run | not run | |
| remembers the position after a move unless the position is locked the editor shows the job list | F-UI-15, FS-19-05 | Position memory and lock. Ignored: toolbar not built (R9-07) | not run | not run | not run | |
| shows one button per job and a separator the right click menu locks keeps on top and sets the startup option | F-UI-15, FS-19-05 | Buttons, separator, context menu. Ignored: toolbar not built (R9-07) | not run | not run | not run | |

## shell-tray-menu  (Rust: apps/desktop/tests/e2e/shell_tray_menu.rs · card R5-20 · $TS: apps/desktop/e2e/shell-tray-menu.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| f ui 12 fs 19 08 f task 09 fs 07 06 s shell 04 c01 s shell 04 s02 the icon shows with tooltip sharex the white variant follows the setting progress shows while a task runs | F-UI-12, F-TASK-09, S-SHELL-04 | Icon shown with tooltip ShareX; UseWhiteShareXIcon switches the white variant; a slow upload makes the icon carry a progress percent and the window title shows it (ShareX - N%), both gone when it ends | pass | not run | not run | 2026-12-23 |
| f ui 13 s shell 04 c02 left click runs trayleftclickaction middle click traymiddleclickaction | F-UI-13, S-SHELL-04 | Same actions as `$TS`: TrayLeftClickAction OpenScreenshotsFolder (no double-click action) runs at once and opens the screenshots folder through the launcher (shell log `path`): the default folder below the personal folder; a custom `CustomScreenshotsPath` when set; today's sub-folder (SaveImageSubFolderPattern) once it exists. TrayMiddleClickAction OpenHistory opens the history window (root `s-hist-01`). Found in B4: OpenScreenshotsFolder had no handler (fixed in the tasks feature) and the history window did not publish its root id (fixed) | pass | not run | not run | 2026-12-23 |
| f ui 14 f ui 02 f ui 03 f ui 06 f hk 11 s shell 04 o1 s shell 04 n1 s shell 04 m01 m21 the tray menu lists every entry of the design in order | F-UI-14, S-SHELL-04 | Top-level order incl. Recent items and the Capture/delay/Upload/Tools submenus via `tray.menu` (Show cursor marked, delay shown). PARTIAL: no separators, wording differs, no monitor names | pass | not run | not run | 2026-12-23 |
| fs 19 02 s shell 04 s01 with uploads disabled the upload entries are disabled not removed | FS-19-02, S-SHELL-04 | With DisableUpload the tray upload rows are disabled but still listed | pass | not run | not run | 2026-12-23 |
| s new 05 c01 a dock icon click activate shows the hidden main window | S-NEW-05 | Activate shows the window. Ignored: channel cannot send an activate event (R5-09 follow-up) | not run | not run | not run | |
| s new 05 m01 s new 05 m07 about sharex opens the about window help items open the web pages | S-NEW-05 FS-19-12 | `tray.pick` with the application-menu row ids: `app:about` opens the About window (`s-about-version`), `help:docs` and `help:issues` reach the launcher in this order as `https://getsharex.com/docs` and `https://github.com/ShareX/ShareX/issues`. NOT VERIFIED: the rows in the real macOS menu bar | pass | not run | not run | 2026-12-23 |
| s new 05 m08 the dock menu offers the quick commands open history opens the history window | S-NEW-05 FS-19-12 | `tray.pick` with the Dock row id `dock:OpenHistory` opens the history window (`s-hist-01`). The Dock menu's rows and order are tested on the model (`features/domain/tray/tests/native_menus.rs`). NOT VERIFIED: the rows on the real Dock icon | pass | not run | not run | 2026-12-23 |
| s new 05 o1 s new 05 m01 m07 s new 05 n1 the menu bar has sharex file edit capture tools window and help | S-NEW-05 | macOS menu bar. Ignored: the installed NSMenu cannot be read through the control channel (no `platform.fake.appmenus` method). The model (menus, order, labels, shortcuts, no Edit menu per ADR 0022, language change) is tested in `features/domain/tray/tests/native_menus.rs`; the real menu bar is NOT VERIFIED (owner: `cargo run -p sharex-desktop`) | not run | not run | not run | |
| the file menu upload file row runs the file upload job and the chosen file reaches the host | S-NEW-05 FS-19-12 | `tray.pick` with the File menu row id `file:upload` (the event the native menu sends): the open dialog (`ShareX - File upload`) is asked, the file it answers reaches the upload host. NOT VERIFIED: that the row is installed in the macOS menu bar. | pass | not run | not run | 2026-12-23 |
| quit in the sharex menu ends the app with code zero while no window is open | S-NEW-05 FS-19-12 F-APP-15 | `tray.pick` with `app:quit` while the main window is hidden to the tray: the process exits with code 0. | pass | not run | not run | 2026-12-23 |
| s shell 04 m08 m16 s shell 04 m19 s shell 04 m20 commands open their windows the folder and the toolbar | S-SHELL-04 | Tray commands open windows. Ignored: windows not registered (R5-13, R5-14, R7-14, R9-07) | not run | not run | not run | |
| s shell 04 m11 s shell 04 s03 disable hotkeys turns into enable hotkeys and back | S-SHELL-04 | Label toggles. Ignored: no intent, tray not rebuilt on hotkey state change (B-18) | not run | not run | not run | |
| s shell 04 m18 recent items lists the last task with copy and open | S-SHELL-04, FS-16-07 | Recent items is disabled with no task, then lists the last task by file name with Copy and Open; Open launches the file and Copy puts its path on the clipboard | pass | not run | not run | 2026-12-23 |
| fs 16 07 a start with recent tasks save on shows the stored tasks in recent items | FS-16-07, F-APP-14, S-SHELL-04 | A document that stores three tasks with RecentTasksSave on: a fresh start lists them under Recent items by file name or link in the RecentTasksTrayMenuMostRecentFirst order (newest.png, the link of the task that has one, older.png), Open launches the stored file, and an edit of the order and cap settings reorders the same three tasks without loading or duplicating them. Red check: with the `recent.load` call of `recent_settings.rs` disabled the case fails (`Timed out waiting for the stored tasks in Recent items`) | pass | not run | not run | 2026-12-23 |
| fs 16 07 a start with recent tasks save off does not load the stored tasks | FS-16-07, F-APP-14, S-SHELL-04 | The same document with RecentTasksSave off: Recent items stays disabled with no entry, also after a settings edit. Red check: with both guards (the start-up `save` test and the `recent.load` command's own) removed the case fails; with only one removed it still passes, as the other guard holds | pass | not run | not run | 2026-12-23 |
| s shell 04 m21 show sharex keeps the main window reachable | S-SHELL-04 | ADDITION (not a `$TS` case wording): `tray.pick show-sharex` keeps the main window drawn; tests the `tray.pick` hook | pass | not run | not run | 2026-12-23 |
| s shell 04 p1 showtray off removes the icon the main window stays reachable | S-SHELL-04 | ShowTray off hides the tray icon (`tray.state shown` false) and the main window stays reachable | pass | not run | not run | 2026-12-23 |
| f ui 06 s shell 04 m05 m07 a checkbox and a destination radio change the default task settings | F-UI-06, S-SHELL-04 | Choosing a tray after-capture checkbox and a destination radio writes the default task settings | pass | not run | not run | 2026-12-23 |
| closing hides the main window to the tray and a double click on the icon shows it again | F-UI-13, F-APP-20, FS-19-11, S-SHELL-01 | The close button hides the window to the tray; a double click on the icon runs TrayLeftDoubleClickAction (OpenMainWindow) and shows it again | pass | not run | not run | 2026-12-23 |
| the actions toolbar tray entry opens and closes the strip | S-SHELL-09, F-UI-02 | R-13: `tray.pick` on the row `actions-toolbar` opens the strip (its `s-at-handle` node draws in the `actions-toolbar` viewport); a second pick closes it (the row was dropped by `menu_intent`: a click did nothing) | pass | not run | not run | 2026-12-23 |
| the gif maker and video player tool entries open their windows | S-TOOL-17, S-TOOL-18, F-UI-02 | R-13: `tray.pick` on the rows `tool:AnimatedGifMaker` and `tool:VideoPlayer` opens the `gif-maker` and the `video-player` window (both rows were dropped by `menu_intent`: a click did nothing). The Actions toolbar entry has its own row below | pass | not run | not run | 2026-12-23 |
| ui f 5 03 a tray click with the indexfolder action asks for a folder and opens no window | | | pass | not run | not run | 2026-12-23 |

## smoke  (Rust: apps/desktop/tests/e2e/smoke.rs · card R5-16 · $TS: apps/desktop/e2e/smoke.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| starts with an empty personal folder and shows the main window | F-APP-01 FS-01-01 | launch: starts with an empty personal folder and shows the main window (tray menu and default hotkeys: B-18) | pass | not run | not run | 2026-12-23 |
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
| f task 25 open each url variant the file its folder and the thumbnail file | F-TASK-25 | Open > each URL variant, the file, its folder and the thumbnail file | pass | not run | not run | 2026-12-23 |
| f task 25 enter opens the shortened link first | F-TASK-25 | Enter opens the shortened link first (default open) | pass | not run | not run | 2026-12-23 |
| f task 26 copy the urls the file names and the dimensions | F-TASK-26 | Copy > the URLs, the file names and the dimensions | pass | not run | not run | 2026-12-23 |
| f task 26 copy folder puts the folder of the file on the clipboard | F-TASK-26 | Copy > Folder puts the folder of the file on the clipboard (the last entry of the Copy submenu, which is taller than the 720 px window: the submenu scrolls and the test turns the wheel until the entry is inside the window) | pass | not run | not run | 2026-12-23 |
| f task 26 copy html forum and markdown forms of the link the image and the linked image | F-TASK-26 | Copy > HTML, forum and Markdown forms of the link, the image and the linked image | pass | not run | not run | 2026-12-23 |
| f task 26 the copy shortcut copies the shortened link | F-TASK-26 | the copy shortcut copies the shortened link (default copy) | pass | not run | not run | 2026-12-23 |
| fs 16 05 copying with several tasks selected joins one line per task | FS-16-05 | copying with several tasks selected joins one line per task | pass | not run | not run | 2026-12-23 |
| fs 16 04 each thumbnail click action acts on a click of the tile | FS-16-04 | each ThumbnailClickAction acts on a click of the tile (OpenURL, OpenFile, OpenFolder, EditImage). Not ported: the last `$TS` step, ThumbnailClickAction Default opens the viewer on a click (since BUG-14 (2026-12-13) the Rust window follows the same rule as `$TS` (Default opens on a click, only Select opens on a double click), so this step can be ported) | pass | not run | not run | 2026-12-23 |
| fs 16 04 select only selects no window and no shell call | FS-16-04 | Select only selects: no window and no shell call | pass | not run | not run | 2026-12-23 |
| fs 16 04 show most recent task first puts the newest tile first | FS-16-04 | ShowMostRecentTaskFirst puts the newest tile first | pass | not run | not run | 2026-12-23 |

## task-completion  (Rust: apps/desktop/tests/e2e/task_completion.rs · card R5-19 · $TS: apps/desktop/e2e/task-completion.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| f task 04 a completed upload is appended to the history with its link | F-TASK-04, FS-07-03 | a completed upload is appended to the history with its link | pass | not run | not run | 2026-12-23 |
| f task 04 history save tasks off keeps the task out of the history | F-TASK-04 | HistorySaveTasks off keeps the task out of the history | pass | not run | not run | 2026-12-23 |
| f task 04 history check url skips a task that has no link | F-TASK-04 | HistoryCheckURL skips a task that has no link | pass | not run | not run | 2026-12-23 |
| fs 07 03 a failed upload shows an error toast with the first error and plays the error sound | FS-07-03, F-TASK-10 | a failed upload shows an error toast with the first error and plays the error sound | pass | not run | not run | 2026-12-23 |
| f task 05 recent tasks max count caps the list newest first by default | F-TASK-05 | RecentTasksMaxCount caps the list, newest first by default | pass | not run | not run | 2026-12-23 |
| fs 16 07 recent tasks tray menu most recent first off lists the oldest first | FS-16-07 | RecentTasksTrayMenuMostRecentFirst off lists the oldest first | pass | not run | not run | 2026-12-23 |
| fs 16 07 recent tasks save decides whether the list is kept in application config | FS-16-07, F-TASK-05 | RecentTasksSave decides whether the list is kept in ApplicationConfig.json | pass | not run | not run | 2026-12-23 |
| f task 08 the settings are saved once after a task only when save settings after task completed is on | F-TASK-08, FS-07-05 | the settings are saved once after a task, and only when SaveSettingsAfterTaskCompleted is on | pass | not run | not run | 2026-12-23 |
| f task 10 the task completed sound plays after an upload and play sound after upload off silences it | F-TASK-10, FS-07-08 | the task-completed sound plays after an upload, and PlaySoundAfterUpload off silences it | pass | not run | not run | 2026-12-23 |
| f task 10 a custom file replaces the built in sound | F-TASK-10 | a custom file replaces the built-in sound | pass | not run | not run | 2026-12-23 |
| fs 07 08 the error sound is gated by play sound after upload | FS-07-08 | the error sound is gated by PlaySoundAfterUpload | pass | not run | not run | 2026-12-23 |

## task-drop-remove  (Rust: apps/desktop/tests/e2e/task_drop_remove.rs · card R5-19 · $TS: apps/desktop/e2e/task-drop-remove.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a task is working with its status text in the tile tooltip then completed | F-TASK-01 | `$TS` :77. A held upload is working with a status text, then completed with its URL. Was red in C5, fixed since: the running row had an empty `statusText` (`$TS` `Starting`/`Preparing`). The tile tooltip drawing is NOT VERIFIED (not in the tree) | pass | not run | not run | 2026-12-23 |
| delete on a working tile stops its upload and takes it off the list | FS-07-10 | `$TS` :56. Delete on a working tile stops its upload and takes it off the list long before the held request answers. Passes. Red proofs: expected the task still listed fails; production mutation (the `delete-item` removal of features/domain/tasks/src/commands.rs skipped) fails ("Timed out waiting for no node s-main-tile-0") | pass | not run | not run | 2026-12-23 |
| dropped text uploads as text and a dropped picture goes through the image pipeline | F-UP-19 | Ignored: the main window reads dropped file paths only (features/domain/main-window/src/ui/grid.rs:602-611) and `ui.dropFiles` carries paths only, so a dropped text or picture cannot be driven: R7-13 (OS file drop) | not run | not run | not run | |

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
| f task 07 the toast text is balloon tip content format applied to the result | F-TASK-07, FS-07-09 | the toast text is BalloonTipContentFormat applied to the result | pass | not run | not run | 2026-12-23 |
| f task 11 an informational tip is a toast with the default title | F-TASK-11 | an informational tip is a toast with the default title | pass | not run | not run | 2026-12-23 |
| f task 13 close notification closes the toast | F-TASK-13, FS-16-01 | CloseNotification closes the toast | pass | not run | not run | 2026-12-23 |
| f task 14 annotate image opens the file in the editor | F-TASK-14, FS-16-01 | AnnotateImage opens the file in the editor | pass | not run | not run | 2026-12-23 |
| f task 15 copy image to clipboard puts the picture on the clipboard | F-TASK-15, FS-16-01 | CopyImageToClipboard puts the picture on the clipboard | pass | not run | not run | 2026-12-23 |
| f task 16 copy file puts the file on the clipboard | F-TASK-16, FS-16-01 | CopyFile puts the file on the clipboard | pass | not run | not run | 2026-12-23 |
| f task 17 copy file path copies the path as text | F-TASK-17, FS-16-01 | CopyFilePath copies the path as text | pass | not run | not run | 2026-12-23 |
| f task 18 copy url copies the link | F-TASK-18, FS-16-01 | CopyUrl copies the link | pass | not run | not run | 2026-12-23 |
| f task 19 open file opens the file with the system | F-TASK-19, FS-16-01 | OpenFile opens the file with the system | pass | not run | not run | 2026-12-23 |
| f task 20 open folder reveals the file in its folder | F-TASK-20, FS-16-01 | OpenFolder reveals the file in its folder | pass | not run | not run | 2026-12-23 |
| f task 21 open url opens the link in the browser | F-TASK-21, FS-16-01 | OpenUrl opens the link in the browser | pass | not run | not run | 2026-12-23 |
| f task 22 upload queues a new upload task for the file | F-TASK-22, FS-16-01 | Upload queues a new upload task for the file | pass | not run | not run | 2026-12-23 |
| f task 23 pin to screen opens a pin window with the picture | F-TASK-23, FS-16-01 | PinToScreen opens a pin window with the picture | pass | not run | not run | 2026-12-23 |
| f task 24 delete file asks first and sends the file to the trash when confirmed | F-TASK-24, FS-16-01 | DeleteFile asks first (the confirmation dialog); Yes moves the file into the user's `~/.Trash` under its own unique name (original: `FileHelpers.DeleteFile(path, true)` = Recycle Bin; `$TS` deleted for good, not followed); the test removes only that Trash entry. FAIL until `FileSystem::trash` is built: the file is deleted for good (gone from its place, no Trash entry) | pass | not run | not run | 2026-12-23 |
| fs 16 02 a second toast replaces the first and its buttons show on hover | FS-16-02, F-TASK-12 | a second toast replaces the first and its buttons show on hover | pass | not run | not run | 2026-12-23 |
| fs 16 03 a text only tip offers only close | FS-16-03, F-TASK-12 | a text-only tip offers no file buttons | pass | not run | not run | 2026-12-23 |
| fs 16 03 a non image file offers no image actions | FS-16-03, F-TASK-12 | a non-image file offers no image actions | pass | not run | not run | 2026-12-23 |
| fs 16 04 the default buttons fit inside the toast window | FS-16-03, F-TASK-12 | the four default buttons are all inside the 320 px toast window (they share its width), so each one can be pressed | pass | not run | not run | 2026-12-23 |
| fs 16 01 toast window auto hide closes the toast when a new capture starts | FS-16-01 | ToastWindowAutoHide closes the toast when a new capture starts | pass | not run | not run | 2026-12-23 |
| f task 24 no keeps the file | F-TASK-24, FS-16-01 | DeleteFile asks first and No keeps the file | pass | not run | not run | 2026-12-23 |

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
| copy url to clipboard copies the uploaded link | F-UP-34 FS-08-07 | `$TS` `upload-after-flags` :47. After-upload flag `CopyURLToClipboard` (`DefaultTaskSettings.AfterUploadJob`), one capture to the mock host: the clipboard holds `<host>/i/shot.png`. Was red until fixed: the clipboard was empty because the document's `AfterUploadJob` never reached the upload step (`follow_settings` followed only the image, text and file destinations). | pass | not run | not run | 2026-12-23 |
| a workflow with its own after upload tasks runs them and the default run does not | F-UP-34 FS-08-07 | FR-21 (ADR 0023): a `PrintScreen` job whose workflow owns its after-upload job (`UseDefaultAfterUploadJob` false, `CopyURLToClipboard`) copies the uploaded link; the same job without a workflow of its own leaves the clipboard alone | pass | not run | not run | 2026-12-23 |
| use url shortener sends the link to the shortener and copies the short link | F-UP-32 FS-08-07 | `$TS` :54. `UseURLShortener, CopyURLToClipboard`: the clipboard holds `<host>/s/1` and the shortener's body holds the uploaded link. Was red until fixed: empty clipboard, `AfterUploadJob` and `URLShortenerDestination` of the document were not followed. | pass | not run | not run | 2026-12-23 |
| share url opens the sharing page with the link and after shortening with the short link | F-UP-33 FS-08-07 | `$TS` :64. `ShareURL` opens the Facebook sharer page whose decoded address holds the uploaded link; `UseURLShortener, ShareURL` holds the short link. Was red until fixed: no page opened, same cause. | pass | not run | not run | 2026-12-23 |
| open url opens the uploaded link in the browser | F-UP-35 FS-08-07 | `$TS` :76. `OpenURL`: the launcher fake got the uploaded link. Was red until fixed: the launcher got nothing, same cause. | pass | not run | not run | 2026-12-23 |
| show qr code opens the qr code window for the uploaded link | F-UP-36 FS-08-07 | `$TS` :83. `ShowQRCode`: the `qr-code` window opens. Was red until fixed: two causes: the flag was not followed, and `DesktopUploads` (apps/desktop/src/upload_host.rs) did not override `UploadPort::show_qr`, which is a no-op by default. | pass | not run | not run | 2026-12-23 |
| the url regex rewrites the link before it is copied | F-UP-37 FS-08-07 | `$TS` :90. `URLRegexReplace` with pattern `/i/` and replacement `/img/`: the clipboard holds `<host>/img/shot.png`. Was red until fixed: empty clipboard; `UploadSettingsPatch` had no URL-regex members, so no command could set it either. | pass | not run | not run | 2026-12-23 |
| result force https turns http into https | F-UP-37 FS-08-07 | `$TS` :96. `AdvancedSettings.ResultForceHTTPS`: the clipboard holds `https://<host>/i/shot.png`. Was red until fixed: empty clipboard, `AfterUploadJob` and `ResultForceHTTPS` of the document were not followed. | pass | not run | not run | 2026-12-23 |
| auto shorten url length shortens a longer link and keeps a shorter one | F-UP-37 FS-08-07 | `$TS` :102. `AutoShortenURLLength` 10: the clipboard holds the short link; 500: the uploaded link. Was red until fixed: empty clipboard; `UploadSettingsPatch` had no auto-shorten member. | pass | not run | not run | 2026-12-23 |

## upload-entries  (Rust: apps/desktop/tests/e2e/upload_entries.rs · card R7-16 · $TS: apps/desktop/e2e/upload-entries.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the picked file is uploaded and its folder becomes the dialogs start folder | F-UP-01 FS-08-01 | `$TS` `upload-entries` :79. `FileUpload` without a file, the open-dialog fake answers with a file: `/file` receives it and `FileUploadDefaultDirectory` is saved; a cancelled dialog uploads nothing. Was red until fixed: nothing was uploaded and no picker was shown (`platform.fake.dialogs.shown` was empty): `tasks.job_file` answered `no file to upload` and left the dialog to "the shell", which had none. | pass | not run | not run | 2026-12-23 |
| image text and other files go to their own uploader and the lists decide | F-UP-04 FS-08-01 | `$TS` :99. `a.png`, `a.txt`, `a.bin` go to `/img`, `/txt`, `/file`; `TextExtensions [".BIN"]` sends `b.bin` to `/txt`. Was red until fixed: the result was `[/img, /file, /file]`: `UploadStep::load` passed fixed image extensions and an empty text list to `data_type_by_extension`, not the document's lists. | pass | not run | not run | 2026-12-23 |
| the first filter listing the extension picks the service and unknown or non-generic names are ignored | F-UP-22 FS-08-06 FS-08-10 | `$TS` :111. `UploaderFilters` `[CustomFileUploader: png]` sends `f.png` to `/file`; filters naming an unknown service or a shortener are ignored (`g.png` to `/img`). Was red until fixed: the result was `[/img]`, expected `[/file]`: the document's `UploaderFilters` did not reach `UploadSettings.filters` (`follow_settings`). | pass | not run | not run | 2026-12-23 |
| file upload use name pattern names the upload after the pattern and keeps the extension | F-UP-05 FS-08-01 | `$TS` :124. `FileUploadUseNamePattern`: the part header holds `filename="shot.bin"`. Was red until fixed: the header held `filename="original.bin"`: the option was not followed (no `UploadSettingsPatch` member set it). | pass | not run | not run | 2026-12-23 |
| bidi controls are always removed and reserved characters become underscores only when the option is on | F-UP-28 FS-08-06 | `$TS` :132. `a<RLO>b c.bin` uploads as `ab c.bin` (passes); with `FileUploadReplaceProblematicCharacters` `d e.bin` uploads as `d_e.bin`. The second step was red until fixed: the header held `filename="d e.bin"`, the option was not followed. | pass | not run | not run | 2026-12-23 |
| a failing upload is retried max upload fail retry times then succeeds and at zero retries it fails after one try | F-UP-29 FS-08-06 | `$TS` :145. `MaxUploadFailRetry` 2 with two 500s then success: three requests and a completed task; 0: one request and a failed task. Was red until fixed: the result was `[/file, /file]`, expected three: the step kept its own default of 1 retry (`UploadSettings::default`) and did not follow the document's value. | pass | not run | not run | 2026-12-23 |
| the clipboard is emptied when a task with an upload starts and left alone when the option is off | F-UP-30 FS-08-06 | `$TS` :163. `AutoClearClipboard` off: the old clipboard text survives an upload; on: the clipboard is empty. The first step was red until fixed: the clipboard was `""`, expected `"old clipboard"`, because `PipelineSettings` started with `auto_clear_clipboard: true` and did not follow the document. | pass | not run | not run | 2026-12-23 |
| any buffer size power uploads the file with identical bytes | F-UP-26 | `$TS` :177. `BufferSizePower` 0 and 15: a 300 000 byte file uploads whole (multipart body longer than the file) and the task completes. | pass | not run | not run | 2026-12-23 |
| clipboard url contents download and upload then shorten then share in that precedence | F-UP-09 FS-08-03 | `$TS` :193. URL on the clipboard with contents, shorten and share on: the file is downloaded and uploaded to `/img` (passes); contents off: one request to `/shorten`; shorten off: the Facebook sharer page opens. The second step was red until fixed: 0 requests, expected 1, because the URL shortener destination of the document was not followed (the shortener of the step stayed `BITLY`). | pass | not run | not run | 2026-12-23 |
| a clipboard folder path is indexed and the index uploaded as text | F-UP-10 FS-08-03 | `$TS` :218. `ClipboardUploadAutoIndexFolder`: the folder is indexed and `alpha.bin` is in the text upload on `/txt`. Was red until fixed: the index task `index-<ts>.html` completed but the host got no request: `start_uploads` started it with `tasks.start_file` without `upload: true`, so the file task followed the capture flags and did not upload. | pass | not run | not run | 2026-12-23 |
| text custom wraps the clipboard text at input html encoded when asked | F-UP-12 FS-08-03 | `$TS` :231. `TextCustom` `<p>%input</p>` with `TextCustomEncodeInput`: the text upload holds `<p>a&lt;b&gt;&amp;c</p>`. Was red until fixed: the upload held `a<b>&c`: the wrapper was not followed. | pass | not run | not run | 2026-12-23 |
| text task save as file uploads the text as a named txt file | F-UP-14 FS-08-03 | `$TS` :244. `TextTaskSaveAsFile`: the text uploads with a `filename="….txt"` part holding `plain text`. | pass | not run | not run | 2026-12-23 |
| the early link is on the clipboard while the upload runs and is cleared when it fails | F-UP-27 FS-08-06 | `$TS` :256. `EarlyCopyURL` with Azure Storage held back 4 s: the blob address is on the clipboard within 3.5 s; a failing PUT clears it again. Was red until fixed: the PUT reached the host but the clipboard stayed empty, because `EarlyCopyURL` was not followed. | pass | not run | not run | 2026-12-23 |

## upload-entry-windows  (Rust: apps/desktop/tests/e2e/upload_entry_windows.rs · card R7-16 · $TS: apps/desktop/e2e/upload-entry-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| text on the clipboard shows the summary and the preview and upload sends it | S-UPL-01 F-UP-07 F-UP-11 FS-08-11 | `$TS` `upload-entry-windows` :44. `ClipboardUploadWithContentViewer` with `hello clipboard`: root `s-upl-01`, title `ShareX - Clipboard upload`, summary `Clipboard content: Text, Length: 15`, preview text, no "don't show again" box; Upload sends the text. Every check passes (summary, preview, no box, upload, root, title). Was red until fixed: the root `s-upl-01` was not drawn and the window title was the kind id `clipboard-upload`. NOT VERIFIED: minimum size 480 x 380, `resizable` and the preview's read-only attribute (`window.state` and the tree do not report them). | pass | not run | not run | 2026-12-23 |
| a picture on the clipboard shows its size and the preview and upload sends it to the host | S-UPL-01 F-UP-07 F-UP-11 FS-08-02 FS-08-11 | `$TS` :62. A 40 x 30 picture: summary `Clipboard content: Image, Size: 40 x 30`, picture preview, Upload sends a PNG and the link is copied. Every check passes (summary, picture preview, PNG upload, copied link). Was red until fixed: the window drew no picture preview and the link was not copied (`AfterUploadJob` of the document was not followed). | pass | not run | not run | 2026-12-23 |
| an empty clipboard says so and upload is disabled and cancel and esc upload nothing | S-UPL-01 F-UP-07 F-UP-11 FS-08-11 | `$TS` :75. Empty clipboard: `Clipboard is empty or contains unsupported data.`, Upload disabled, Cancel closes, Esc on a text clipboard uploads nothing. | pass | not run | not run | 2026-12-23 |
| the tray upload from clipboard offers dont show again and ticking it turns the viewer off | S-UPL-01 F-UP-07 FS-08-11 | `$TS` :89. Tray Upload > Upload from clipboard with the viewer on opens the window with the box; ticking it and Upload saves `ShowClipboardContentViewer` false; the next use uploads at once. Was red until fixed: the tray item was the `ClipboardUpload` job, not the viewer variant, and uploaded at once, so the window never opened. | pass | not run | not run | 2026-12-23 |
| the clipboard upload hotkey job uploads directly without the window | S-UPL-01 F-UP-07 FS-08-11 | `$TS` :107. The `ClipboardUpload` job uploads the clipboard text at once and opens no window. | pass | not run | not run | 2026-12-23 |
| the url window is prefilled from a clipboard url and upload downloads the file and uploads it | S-UPL-02 F-UP-15 F-UP-16 FS-08-04 FS-08-11 | `$TS` :118. `UploadURL` with a URL on the clipboard: root `s-upl-02`, title `ShareX - URL upload`, field holds the URL, button `Upload`; Upload downloads `doc.txt` and uploads it. Every check passes (prefill, button, download, upload, root, title). Was red until fixed: the root `s-upl-02` was not drawn and the window title was the kind id `url-upload`. NOT VERIFIED: `resizable: false`, `alwaysOnTop: true`, the placeholder (no read path). Not ported: the last `$TS` line `expect(server.received).toHaveLength(0)` contradicts the upload check before it (`uploadsOf` filters `received`). | pass | not run | not run | 2026-12-23 |
| a typed text that is no http or ftp url disables upload with the message and esc cancels | S-UPL-02 F-UP-15 F-UP-16 FS-08-04 FS-08-11 | `$TS` :138. Plain words are not prefilled; `mailto:` shows `Enter a valid HTTP, HTTPS, or FTP URL.`, disables Upload and Enter keeps the window; `ftp://` enables it; Esc sends nothing. | pass | not run | not run | 2026-12-23 |
| the shorten window is titled and prefilled and enter shortens and copies the short link | S-UPL-03 F-UP-17 FS-08-11 | `$TS` :160. `ShortenURL` with a long URL: root `s-upl-03`, title `ShareX - Shorten URL`, prefilled field, button `Shorten`; Enter sends the URL to the shortener and the short link is copied. Every check passes (prefill, button, root, title, the shortener's request, the copied short link). Was red until fixed: the root `s-upl-03` was not drawn, the title was the kind id `url-upload`, the shortener got no request (the shortener destination of the document was not followed) and the clipboard kept the long URL. NOT VERIFIED: `resizable: false`, the placeholder. | pass | not run | not run | 2026-12-23 |
| an empty shorten box disables shorten and cancel sends nothing | S-UPL-03 F-UP-17 FS-08-11 | `$TS` :178. Empty clipboard: Shorten is disabled; Cancel sends nothing to the host. | pass | not run | not run | 2026-12-23 |
| the text window is prefilled from the clipboard with a counter and upload sends the edited text | S-UPL-04 F-UP-13 FS-08-11 | `$TS` :190. `UploadText` with `abc` on the clipboard: root `s-upl-04`, title `ShareX - Text upload`, field `abc`, counter `3 character(s)`, `1,234 character(s)` for a long text; Upload sends the edited text. Every check passes (root, title, prefill, counter, upload). Was red until fixed: the root `s-upl-04` was not drawn, the title was the kind id `text-upload`, the field was empty (`Prompt::Text` had no initial text) and the counter read `0 character(s)`. NOT VERIFIED: minimum size 480 x 380 and `resizable`. | pass | not run | not run | 2026-12-23 |
| empty text disables upload and cancel and esc send nothing | S-UPL-04 F-UP-13 FS-08-11 | `$TS` :208. Empty clipboard: empty field, Upload disabled; Cancel closes; typed text dropped by Esc sends nothing. | pass | not run | not run | 2026-12-23 |
| a second clipboard picture in the same session shows its own size and preview | S-UPL-01 F-UP-07 F-UP-11 | Two clipboard pictures in one session: 40 x 30 shows "Clipboard content: Image, Size: 40 × 30" and a 4:3 preview; after Cancel a 120 x 50 picture shows "Size: 120 × 50" and a 12:5 preview (the first picture's preview is not reused); no upload reaches the host. Red check: with the picture cache not forgotten the second preview stayed at the first picture's size | pass | not run | not run | 2026-12-23 |

## uploads  (Rust: apps/desktop/tests/e2e/uploads.rs · card R7-16 · $TS: apps/desktop/e2e/uploads.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a capture uploads and the url reaches clipboard and history | | | pass | not run | not run | 2026-12-23 |
| a failing upload keeps the file and copies nothing | | | pass | not run | not run | 2026-12-23 |
| the clipboard upload window previews the clipboard text | | | pass | not run | not run | 2026-12-23 |
| the response window shows the host answer of a finished upload | | | pass | not run | not run | 2026-12-23 |
| the shorten url window opens when the clipboard holds no url | | | pass | not run | not run | 2026-12-23 |
| the text upload job without text opens the text window | | | pass | not run | not run | 2026-12-23 |
| the url upload job without a url opens the url window | | | pass | not run | not run | 2026-12-23 |
| upload in the clipboard window sends the text | | | pass | not run | not run | 2026-12-23 |
| the url upload window is prefilled with a clipboard url and empty for other text | F-UP-13 | `$TS` `uploadUrlDialog`: clipboard `https://example.com/a.png`, job UploadURL without a URL: the `url-upload` window opens with that text in `s-upl-url-input`; clipboard `not a url`: it opens with an empty field. Starts from a window that was answered once (see the replace case below). The shorten prefill is asserted in `custom_uploader` (form text, JSON URL shortener step 4) | pass | not run | not run | 2026-12-23 |
| a url job that replaces the open url window prefills it with the current clipboard url | F-UP-13 F-UP-17 | `$TS` `shortenUrlDialog`: every opening asks with the clipboard URL of that moment. UploadURL opens with `first.png`; with `second.png` on the clipboard, ShortenURL while that window is open must show `second.png`. Was red until fixed: `UrlUploadWindow` seeded its field once and forgot it only when the window itself answered, so the field kept `first.png` (an app reset left the same stale text) | pass | not run | not run | 2026-12-23 |
| an upload to a destination that is not set up opens its settings page | F-UP-06, FS-08-06 | R-18: an upload to the configured custom host completes and opens no `destination-settings` window; with Imgur set to a user account without login the upload task fails, no request is posted to any host, and the `destination-settings` window opens on the Imgur page (its cards `s-dest-card-imgur-…`). Run in an app of its own | pass | not run | not run | 2026-12-23 |

## visual-capture  (Rust: apps/desktop/tests/e2e/visual_capture.rs · card R5-18 · $TS: apps/desktop/e2e/visual-capture.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| s cap 01 region capture overlay | D20, S-CAP-01 | The overlay picture's dimmed-only pixels (five points outside the window frame, label, magnifier and toolbar) equal the fixture under the spec's 20 % dim (`BackgroundDimStrength` default 20, ±2 per channel), then both baselines match. Changed 2026-12-13: the 2026-11-29 baselines came from another colour pipeline (red 44 became 0) and failed in 73.76 % of pixels while today's picture is exactly fixture × 0.8; the spec check was added and the baselines regenerated (`UPDATE_BASELINES=all`) with the owner's OK. Red check: with the expected dim at 30 % the spec check failed | fail | not run | not run | 2026-12-23 |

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
| s com 08 update available | D20 | Opened by `layout_parity` `s_com_08` on the scripted update feed; the baseline comparison is `cargo xtask parity` | pass | not run | not run | 2026-12-16 |
| s new 01 s new 02 onboarding and checklist page | D20 | Ignored: needs the start-up onboarding (R5-15 gap) and the baseline images: B-52 | not run | not run | not run | |

## visual-destinations  (Rust: apps/desktop/tests/e2e/visual_destinations.rs · card R7-16 · $TS: apps/desktop/e2e/visual-destinations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## visual-editor  (Rust: apps/desktop/tests/e2e/visual_editor.rs · card R6-07 · $TS: apps/desktop/e2e/visual-editor.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| s ed 01 editor with a rectangle s ed 04 exit confirmation | | | fail | not run | not run | 2026-12-23 |
| s ed 02 start screen and s ed 03 new image | | | fail | not run | not run | 2026-12-23 |
| s ed 05 insert image and s ed 06 emoji picker | | | not run | not run | not run | |
| s ed 07 effect parameter dialog | | | fail | not run | not run | 2026-12-23 |
| s ed 08 toolbar customization | | | fail | not run | not run | 2026-12-23 |
| the image viewer on a grey picture | | | not run | not run | not run | |
| the startup window a pinned picture and its options | | | not run | not run | not run | |
| the window with one effect the packager and the clear confirmation | | | not run | not run | not run | |
| s ed 05 insert image s ed 06 emoji picker | | | pass | not run | not run | 2026-12-23 |
| s fx 01 the window s fx 02 the packager s fx 03 the clear confirmation | | | fail | not run | not run | 2026-12-23 |
| s pin 01 startup s pin 02 pinned picture s pin 03 options | | | fail | not run | not run | 2026-12-23 |
| s view 01 the image viewer on a grey picture | | | fail | not run | not run | 2026-12-23 |

## visual-history  (Rust: apps/desktop/tests/e2e/visual_history.rs · card R7-17 · $TS: apps/desktop/e2e/visual-history.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## visual-pipeline  (Rust: apps/desktop/tests/e2e/visual_pipeline.rs · card R5-19 · $TS: apps/desktop/e2e/visual-pipeline.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| s pipe 01 after capture window | D20, S-PIPE-01 | Ignored: visual baseline of visual-pipeline; the window opens now (plan B1) but no baseline is made in B1 | not run | not run | not run | |
| s pipe 02 before upload window | D20, S-PIPE-02 | Ignored: NOT VERIFIED on this machine. The one display is portrait 1080 × 1920 and has no baseline for the 900 × 560 window; `ui.screenshot` of a child viewport times out (see S-PIPE-04). The window is built (plan B1) but its content differs from the original (see the before-upload cases of pipeline-dialogs) | not run | not run | not run | |
| s pipe 03 after upload window | D20, S-PIPE-03 | Ignored: NOT VERIFIED on this machine. The one display is portrait 1080 × 1920 and has no baseline; `ui.screenshot` of the `after-upload` child viewport fails with `screenshot timed out: timed out waiting on channel` after 5 s. The window is built (560 × 420; the `$TS` minimum is 760 × 460) | not run | not run | not run | |
| s pipe 04 file exists window | D20, S-PIPE-04 | Ignored: `ui.screenshot` of a child viewport times out (the read-back never arrives for the dialog window): B-30 (windows follow-up) must make dialog windows capturable | not run | not run | not run | 2026-11-27 |
| s pipe 05 large file warning | D20, S-PIPE-05 | Ignored: the pipeline does not ask the large-file question yet: B-14 follow-up | not run | not run | not run | |
| s pipe 06 multi file upload confirmation | D20, S-PIPE-06 | Ignored: NOT VERIFIED on this machine (portrait 1080 × 1920 display, no baseline, child viewport screenshot times out); the multi-file question is also not asked yet (see pipeline-dialogs `more than 10 files ask first`) | not run | not run | not run | |
| s upl 01 clipboard upload window | D20, S-UPL-01 | Ignored: NOT VERIFIED on this machine. The upload windows are built now; the portrait 1080 × 1920 display has no baseline and a child viewport screenshot times out | not run | not run | not run | |
| s upl 02 url upload window | D20, S-UPL-02 | Ignored: NOT VERIFIED on this machine. The upload windows are built now; the portrait 1080 × 1920 display has no baseline and a child viewport screenshot times out | not run | not run | not run | |
| s upl 03 shorten url window | D20, S-UPL-03 | Ignored: NOT VERIFIED on this machine. The upload windows are built now; the portrait 1080 × 1920 display has no baseline and a child viewport screenshot times out | not run | not run | not run | |
| s upl 04 text upload window | D20, S-UPL-04 | Ignored: NOT VERIFIED on this machine. The upload windows are built now; the portrait 1080 × 1920 display has no baseline and a child viewport screenshot times out | not run | not run | not run | |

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
| s shell 01 main window with its hotkey empty state | D20, S-SHELL-01 | Screenshot equals the dark baseline (light waits for theme follow-setting) | pass | not run | not run | 2026-12-23 |
| s shell 01a main window with thumbnails | D20, S-SHELL-01a | Ignored: needs capture fake (R5-10) | not run | not run | not run | |
| s shell 02 navigation rail | D20, S-SHELL-02 | Screenshot equals the dark baseline | pass | not run | not run | 2026-12-23 |
| s shell 03 tools flyout | D20, S-SHELL-03 | Screenshot with the Tools grid open equals the dark baseline | pass | not run | not run | 2026-12-23 |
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
| the table covers every job but none | MAC-39 | The ported jobs and the not-ported ones together are exactly the 81 jobs of the catalog (the `$TS` table of 81 entries) | pass | not run | not run | 2026-12-23 |
| file upload | MAC-39 | FileUpload: The run carries the fixture picture (the shell's dialog answer); the upload task completes and the mock host got one upload | pass | not run | not run | 2026-12-23 |
| folder upload | MAC-39 | FolderUpload: The run carries the fixture folder; its file's upload task completes and the mock host got one upload | pass | not run | not run | 2026-12-23 |
| clipboard upload | MAC-39 | ClipboardUpload: The clipboard holds text; the text upload task completes against the mock host | pass | not run | not run | 2026-12-23 |
| clipboard upload with content viewer | MAC-39 | ClipboardUploadWithContentViewer: The `clipboard-upload` window draws (the `$TS` `dialog`) | pass | not run | not run | 2026-12-23 |
| upload text | MAC-39 | UploadText: The `text-upload` window draws (the `$TS` `dialog`) | pass | not run | not run | 2026-12-23 |
| upload url | MAC-39 | UploadURL: The `url-upload` window draws (the `$TS` `dialog`) | pass | not run | not run | 2026-12-23 |
| drag drop upload | MAC-39 | DragDropUpload: The `drop` window draws (the job opens the drag-and-drop upload window; before FR-52 it opened a file dialog) | pass | not run | not run | 2026-12-23 |
| shorten url | MAC-39 | ShortenURL: The `url-upload` window draws (the `$TS` `dialog`) | pass | not run | not run | 2026-12-23 |
| stop uploads | MAC-39 | StopUploads: An upload held 15 s by the mock host is running; the job stops it: the task ends cancelled, never completed, within 5 s of firing the job (measured about 0.1 s; before the upload engine handed the task's stop token to the HTTP client it ended 15.07 s after the stop, when the host answered) | pass | not run | not run | 2026-12-23 |
| print screen | MAC-39 | PrintScreen: Full-screen capture saved: a task completes and one picture is on disk | pass | not run | not run | 2026-12-23 |
| active window | MAC-39 | Ignored: ActiveWindow: the fake capture cannot capture a window: the capture ends with error.capture | not run | not run | not run | |
| custom window | MAC-39 | Ignored: CustomWindow: the fake capture cannot capture a window: the capture ends with error.capture | not run | not run | not run | |
| active monitor | MAC-39 | ActiveMonitor: Capture of the active monitor saved: a task completes and one picture is on disk | pass | not run | not run | 2026-12-23 |
| rectangle region | MAC-39 | RectangleRegion: The region overlay shows; Escape cancels it and no task starts | pass | not run | not run | 2026-12-23 |
| custom region | MAC-39 | CustomRegion: Capture of the configured custom region saved: a task completes and one picture is on disk | pass | not run | not run | 2026-12-23 |
| last region | MAC-39 | LastRegion: The region overlay shows; Escape cancels it and no task starts | pass | not run | not run | 2026-12-23 |
| scrolling capture | MAC-39 | ScrollingCapture: The `scrolling-capture` window draws | pass | not run | not run | 2026-12-23 |
| auto capture | MAC-39 | AutoCapture: The `auto-capture` window draws | pass | not run | not run | 2026-12-23 |
| start auto capture | MAC-39 | StartAutoCapture: Auto capture starts without its window (repeat time 1 s, no wait for uploads, no minimise): a capture task completes; StopAutoCapture ends it | pass | not run | not run | 2026-12-23 |
| stop auto capture | MAC-39 | StopAutoCapture: Auto capture started (repeat time 1 s, no wait for uploads), first shot taken; after the job no further shot is taken in 3 intervals | pass | not run | not run | 2026-12-23 |
| screen recorder | MAC-39 | ScreenRecorder: The region overlay shows; Escape cancels it and the recorder records nothing (the recorder bar stays on `Waiting...`: finding) | pass | not run | not run | 2026-12-23 |
| screen recorder active window | MAC-39, F-REC-01 | ScreenRecorderActiveWindow (R-08): the fake active window is 200 × 120 at (20, 30); the recording starts (the bar reads Recording, the engine is running) and the first recording run of the fake FFmpeg crops that window: `crop=200:120:20:30`. Was "not started" until R-08 | pass | not run | not run | 2026-12-23 |
| screen recorder custom region | MAC-39 | ScreenRecorderCustomRegion: A recording of the custom region starts (fake FFmpeg): the bar reads Recording and the engine is running | pass | not run | not run | 2026-12-23 |
| start screen recorder | MAC-39 | Ignored: StartScreenRecorder: without a last region the recorder answers not started; $TS falls back to the custom region | not run | not run | not run | |
| screen recorder gif | MAC-39 | ScreenRecorderGIF: The region overlay shows; Escape cancels it and the recorder records nothing (the recorder bar stays on `Waiting...`: finding) | pass | not run | not run | 2026-12-23 |
| screen recorder gif active window | MAC-39, F-REC-01 | ScreenRecorderGIFActiveWindow (R-08): the same fake active window; the GIF recording starts (the bar reads Recording, the engine is running) and FFmpeg crops `crop=200:120:20:30`. Was "not started" until R-08 | pass | not run | not run | 2026-12-23 |
| screen recorder gif custom region | MAC-39 | ScreenRecorderGIFCustomRegion: A GIF recording of the custom region starts (fake FFmpeg): the bar reads Recording and the engine is running | pass | not run | not run | 2026-12-23 |
| start screen recorder gif | MAC-39 | Ignored: StartScreenRecorderGIF: without a last region the recorder answers not started; $TS falls back to the custom region | not run | not run | not run | |
| stop screen recording | MAC-39 | StopScreenRecording: A custom-region recording is running; the job stops it, the bar goes and a video file is saved | pass | not run | not run | 2026-12-23 |
| pause screen recording | MAC-39 | PauseScreenRecording: A recording is running; the job pauses it (bar reads Paused) and again resumes it (Recording) | pass | not run | not run | 2026-12-23 |
| abort screen recording | MAC-39 | AbortScreenRecording: A recording is running; the job aborts it: the bar goes, no file is saved and the engine counts one abort | pass | not run | not run | 2026-12-23 |
| color picker | MAC-39 | ColorPicker: The `color-picker` window draws | pass | not run | not run | 2026-12-23 |
| screen color picker | MAC-39 | ScreenColorPicker: The `screen-color-picker` window draws | pass | not run | not run | 2026-12-23 |
| ruler | MAC-39 | Ruler: The `ruler` window draws | pass | not run | not run | 2026-12-23 |
| mouse highlighter | MAC-39 | MouseHighlighter: The `mouse-highlighter` window draws | pass | not run | not run | 2026-12-23 |
| pin to screen | MAC-39 | PinToScreen: The `pin-startup` window draws | pass | not run | not run | 2026-12-23 |
| pin to screen from screen | MAC-39 | PinToScreenFromScreen: The region overlay shows and Escape cancels it (the drag that pins a region is `pin-to-screen-cases`). Was Ignored for an intermittent egui panic; 50 of 50 runs passed | pass | not run | not run | 2026-12-23 |
| pin to screen from clipboard | MAC-39 | PinToScreenFromClipboard: A picture is on the clipboard; a `pin` window draws | pass | not run | not run | 2026-12-23 |
| pin to screen from file | MAC-39 | PinToScreenFromFile: The open dialog answers with the fixture picture; a `pin` window draws | pass | not run | not run | 2026-12-23 |
| pin to screen close all | MAC-39 | PinToScreenCloseAll: A pin is open (from a file); the job closes every pin | pass | not run | not run | 2026-12-23 |
| image editor | MAC-39 | ImageEditor: The open dialog answers with the fixture picture; the `editor` window draws | pass | not run | not run | 2026-12-23 |
| image beautifier | MAC-39 | ImageBeautifier: The open dialog answers with the fixture picture; the `editor` window draws | pass | not run | not run | 2026-12-23 |
| image effects | MAC-39 | ImageEffects: The open dialog answers with the fixture picture; the `image-effects` window draws | pass | not run | not run | 2026-12-23 |
| image viewer | MAC-39 | ImageViewer: The open dialog answers with the fixture picture; the `viewer` window draws | pass | not run | not run | 2026-12-23 |
| background remover | MAC-39 | BackgroundRemover: The `background-remover` window draws | pass | not run | not run | 2026-12-23 |
| image comparer | MAC-39 | ImageComparer: The `image-comparer` window draws | pass | not run | not run | 2026-12-23 |
| icon converter | MAC-39 | IconConverter: The `icon-converter` window draws | pass | not run | not run | 2026-12-23 |
| image combiner | MAC-39 | ImageCombiner: The `image-combiner` window draws | pass | not run | not run | 2026-12-23 |
| image splitter | MAC-39 | ImageSplitter: The `image-splitter` window draws | pass | not run | not run | 2026-12-23 |
| image resizer | MAC-39 | ImageResizer: The `image-resizer` window draws | pass | not run | not run | 2026-12-23 |
| image converter | MAC-39 | ImageConverter: The `image-converter` window draws | pass | not run | not run | 2026-12-23 |
| image watermark | MAC-39 | ImageWatermark: The `image-watermark` window draws | pass | not run | not run | 2026-12-23 |
| image thumbnailer | MAC-39 | ImageThumbnailer: The `image-thumbnailer` window draws | pass | not run | not run | 2026-12-23 |
| video converter | MAC-39 | VideoConverter: The `video-converter` window draws | pass | not run | not run | 2026-12-23 |
| video trimmer | MAC-39 | VideoTrimmer: The `video-trimmer` window draws | pass | not run | not run | 2026-12-23 |
| video thumbnailer | MAC-39 | VideoThumbnailer: The `video-thumbnailer` window draws | pass | not run | not run | 2026-12-23 |
| analyze image | MAC-39 | AnalyzeImage: The `analyze-image` window draws | pass | not run | not run | 2026-12-23 |
| ocr | MAC-39, F-T-10 | OCR (R-03): the region overlay shows while no `ocr` window exists; a drag of 100 × 60 at (20, 20) closes the overlay and opens the `ocr` window with its picture frame; the OCR feature counts one job started and none refused. Was "the job opens nothing" (NoRegion) until R-03 | pass | not run | not run | 2026-12-23 |
| qr code | MAC-39 | QRCode: The `qr-code` window draws | pass | not run | not run | 2026-12-23 |
| qr code decode from screen | MAC-39 | QRCodeDecodeFromScreen: The `qr-code` window draws | pass | not run | not run | 2026-12-23 |
| qr code scan region | MAC-39 | QRCodeScanRegion: The `qr-code` window draws | pass | not run | not run | 2026-12-23 |
| hash check | MAC-39 | HashCheck: The `hash-checker` window draws | pass | not run | not run | 2026-12-23 |
| metadata | MAC-39 | Metadata: The `metadata-tool` window draws | pass | not run | not run | 2026-12-23 |
| strip metadata | MAC-39 | Ignored: StripMetadata: the result message has no toast yet (the data tools' silent-mode sink is empty) | not run | not run | not run | |
| index folder | MAC-39 | IndexFolder: The folder dialog answers with the fixture folder; the index file task completes | pass | not run | not run | 2026-12-23 |
| clipboard viewer | MAC-39 | ClipboardViewer: The `clipboard-viewer` window draws | pass | not run | not run | 2026-12-23 |
| borderless window | MAC-39 | BorderlessWindow: The `borderless-window` window draws | pass | not run | not run | 2026-12-23 |
| active window borderless | MAC-39 | Ignored: ActiveWindowBorderless: the fake window controller keeps no call log to read | not run | not run | not run | |
| active window top most | MAC-39 | Ignored: ActiveWindowTopMost: the fake window controller keeps no call log to read | not run | not run | not run | |
| inspect window | MAC-39 | InspectWindow: The `inspect-window` window draws | pass | not run | not run | 2026-12-23 |
| network monitor | MAC-39 | NetworkMonitor: The `network-monitor` window draws | pass | not run | not run | 2026-12-23 |
| monitor test | MAC-39 | MonitorTest: The `monitor-test` window draws | pass | not run | not run | 2026-12-23 |
| disable hotkeys | MAC-39 | DisableHotkeys: Registered accelerators drop to none with the tip `Hotkeys disabled.`; a second press restores them | pass | not run | not run | 2026-12-23 |
| open main window | MAC-39 | OpenMainWindow: with `ShowTray` on, closing hides the main window to the tray (`window.state` visible false); the job shows it again (visible true). Was "no subscriber" until R-21 | pass | not run | not run | 2026-12-23 |
| open screenshots folder | MAC-39 | OpenScreenshotsFolder: the shell is asked to open the screenshots folder (launcher log `path`, the default folder below the personal folder). Was "no subscriber" until B4 | pass | not run | not run | 2026-12-23 |
| open history | MAC-39 | OpenHistory: The `history` window draws | pass | not run | not run | 2026-12-23 |
| open image history | MAC-39 | OpenImageHistory: The `image-history` window draws | pass | not run | not run | 2026-12-23 |
| toggle actions toolbar | MAC-39 | ToggleActionsToolbar: the job opens the strip (the `actions-toolbar` window draws), a second run closes it. Was ignored as "unknown viewport actions-toolbar"; the viewport is registered in `apps/desktop/src/e2e.rs` | pass | not run | not run | 2026-12-23 |
| toggle tray menu | MAC-39 | Ignored: ToggleTrayMenu: the job pops the real macOS menu up and blocks in the menu's own event loop until a person closes it, so no E2E can run it. The job reaching the app is `wiring_shell_jobs`, the app acting on it is `app_shell_jobs` (fake tray), the request on the icon is a `sx-platform` test. By hand (macOS, 2026-12-13, `-sandbox` build): a second launch `-ToggleTrayMenu` popped the real menu up under the icon, with the main window shown and hidden, and Escape closed it; a `-ToggleTrayMenu` in the app's own start-up arguments showed no menu (open edge, see plan 8.3 R-21) | not run | not run | not run | |
| animated gif trimmer | MAC-39 | AnimatedGifTrimmer: The `gif-trimmer` window draws | pass | not run | not run | 2026-12-23 |
| exit sharex | MAC-39, FS-01-05 | ExitShareX with nothing recording: the app process ends with exit code 0 within 20 s. Was "no subscriber: the app keeps running" until R-21 | pass | not run | not run | 2026-12-23 |
| a recording of the active window without one answers not started | MAC-39, F-REC-01 | R-08: with no active window in the fake window list the job ScreenRecorderActiveWindow ends as not started: the engine is not running and counts one `notStarted`, no media file is written and FFmpeg never starts a recording run | pass | not run | not run | 2026-12-23 |
| analyze image captures a region through the overlay | MAC-39, F-T-12 | R-03: in the `analyze-image` window the Region button shows the overlay; a drag of 100 × 60 at (20, 20) gives the window a picture named "Captured region" and closes the overlay | pass | not run | not run | 2026-12-23 |
| qr code scan region decodes a drawn code in the picked region | MAC-39, F-T-11 | R-03: the screen shows the QR code of `https://example.test/qr-region?id=42` (300 × 300 display, code 200 × 200 centred); QRCodeScanRegion opens the `qr-code` window and the overlay with the content box empty; a drag around the code puts exactly that text in the content box | pass | not run | not run | 2026-12-23 |
| the gif trimmer job opens the window on its file and length | MAC-39, F-T-19 | R-10: AnimatedGifTrimmer with a missing file opens `gif-trimmer` with "This is not a valid animated GIF."; with a 2 s GIF (made by the machine's FFmpeg) it shows that path in `gt-file` and "Duration: 00:02…" in `gt-duration` | pass | not run | not run | 2026-12-23 |
| the ocr region job keeps the app answering until the user decides | MAC-39, F-T-10 | R-03 freeze test: the OCR job is started and left unanswered for 2 s; `state.inspect` answers at least 10 times (every 100 ms), the overlay stays and no `ocr` window opens; Escape closes the overlay, no window opens and no job is refused; a second start shows the overlay again | pass | not run | not run | 2026-12-23 |
| the video converter job opens the window on its file | MAC-39, F-T-16 | R-10: VideoConverter without a file opens `video-converter` with an empty `vc-input`; the same job with a file puts that path in `vc-input` | pass | not run | not run | 2026-12-23 |
| the video trimmer job opens the window on its file and length | MAC-39, F-T-18 | R-10: VideoTrimmer with a missing file opens `video-trimmer` with "The video could not be read."; with a 2 s video (made by the machine's FFmpeg) it shows that path in `vt-file` and "Duration: 00:02…" in `vt-duration` | pass | not run | not run | 2026-12-23 |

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
| the tray row opens the settings window on the general page | S-SET-01 | window opens on General | pass | not run | not run | 2026-12-23 |
| a checkbox change is saved to the application config | S-SET-01 | ApplicationConfig.json holds the new value | pass | not run | not run | 2026-12-23 |
| the export button opens the backup dialog and close closes it | S-NEW-03 | dialog viewport opens and closes | pass | not run | not run | 2026-12-23 |
| the import existing button opens the wizard | S-NEW-03 | wizard viewport opens | pass | not run | not run | 2026-12-23 |
| the integration page lists the os integrations | F-SET-14, UI-F-9-01 | macOS: the switches of Start ShareX, Chrome and Firefox and a store button on the two browser rows, none of the Windows rows; other systems: the platform's five toggles | pass | not run | not run | 2026-12-23 |
| the thumbnail size editor is shown and its value is saved | F-SET-14 | boxes and Reset shown, object saved | pass | not run | not run | 2026-12-23 |
| a clipboard format is added with a variable and removed | F-SET-14 | row saved as `$url`, then removed | pass | not run | not run | 2026-12-23 |
| restart now relaunches (app_lifecycle) | S-SET-01 | quit with relaunch request | pass | not run | not run | 2026-11-27 |
| the edit quick task menu button opens the quick task editor | F-APP-19 | the General page button opens the quick task editor window | pass | not run | not run | 2026-12-23 |
| the image print settings button opens the print options window | F-APP-19 | the Print page button opens the print options window (no image) | pass | not run | not run | 2026-12-23 |

Flake root cause: debounced saves are kernel timers fired once per frame; an idle shell requested no repaint for the
next timer deadline, so a save waited for some other event. Fixed in `Shell::schedule_repaint`; 4 consecutive green runs.

## settings-task-hotkey  (Rust: apps/desktop/tests/e2e/settings_task_hotkey.rs · card R5-14 / B-17)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the navigation opens the hotkey settings window | S-SET-03, F-UI-19, F-HK-01 | window opens with the Add and Reset buttons | pass | not run | not run | 2026-12-23 |
| adding a hotkey lists a new row | S-SET-03, F-UI-19, F-HK-01 | Add draws the new row's job button | pass | not run | not run | 2026-12-23 |
| the navigation opens the task settings window | S-SET-02, F-UI-19, F-WF-04 | window opens with the page tree and its search box | pass | not run | not run | 2026-12-23 |
| the action editor saves a program after approval | S-SET-02a, F-UI-19, F-ACT-01 | empty save keeps the editor open; valid save asks for approval (RF-24); ApplicationConfig.json holds the program | pass | not run | not run | 2026-12-23 |

## editor-start  (Rust: apps/desktop/tests/e2e/editor_start.rs · card R6-04 · Rust-only: the $TS start cases live in editor-start-and-dialogs)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the editor job without a file shows the start screen | S-ED-01, F-ED-01 | the entries New, Open, Clipboard, URL and Exit are drawn; editor.close removes them | pass | not run | not run | 2026-12-23 |
| new image opens the size dialog | S-ED-03, F-ED-01 | clicking New draws the width field of the dialog | pass | not run | not run | 2026-12-23 |
| a text file is refused | F-ED-01 | editor.open on a .txt fails and no canvas is drawn | pass | not run | not run | 2026-12-23 |

## editor-toolbars  (Rust: apps/desktop/tests/e2e/editor_toolbars.rs · card R6-02 · Rust-only: the $TS toolbar cases live in editor-canvas)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a file opens the canvas with its bars | S-ED-02, F-ED-04 | the canvas, the File button and the bottom bar's Save are drawn | pass | not run | not run | 2026-12-23 |
| a tool button click keeps the editor responsive | S-ED-02, F-ED-05 | clicking the Rectangle button leaves the canvas drawn | pass | not run | not run | 2026-12-23 |

## ocr-packs  (Rust: apps/desktop/tests/e2e/ocr_packs.rs · card R9-01 · port of $TS ocr-packs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the first OCR in a language the engine does not read downloads its pack and a corrupt pack is refused | F-T-01, FS-15-01, S-TOOL-10, S-NEW-09 | Hebrew (not read by Vision, ADR 0014): the `heb` pack request reaches the mock host; the checksum failure reason is shown and nothing is kept | pass | not run | not run | 2026-12-17 |
| Manage languages lists every pack with its code, size and state, and the licence | F-T-01, FS-15-01, S-TOOL-10, S-NEW-09 | 27 rows, Installed/Not installed, Download or Remove, sizes, licence text | pass | not run | not run | 2026-12-17 |
| Download shows progress with the button disabled, then the refusal reason | F-T-01, FS-15-01, S-TOOL-10, S-NEW-09 | "Downloading…" with the button disabled, then the row's refusal and the button back | pass | not run | not run | 2026-12-17 |
| an HTTP error from the server is shown with its status | F-T-01, FS-15-01, S-TOOL-10, S-NEW-09 | 503 shows "could not be downloaded (HTTP 503)" | pass | not run | not run | 2026-12-17 |
| Remove deletes the pack from the Tessdata folder and brings Download back | F-T-01, FS-15-01, S-TOOL-10, S-NEW-09 | the file is gone and Download returns | pass | not run | not run | 2026-12-17 |

## tools-image-windows  (Rust: apps/desktop/tests/e2e/tools_image_windows.rs · card R9-02 · $TS: apps/desktop/e2e/tools-background-remover.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the remover opens empty with its actions disabled | S-TOOL-BGREMOVER | empty remover: Browse enabled, run/save disabled | pass | not run | not run | 2026-12-23 |
| browse loads the chosen picture | S-TOOL-BGREMOVER | Browse answered by the open dialog loads the picture | pass | not run | not run | 2026-12-23 |
| a picture handed over by the job loads at once | S-TOOL-BGREMOVER | job file shows in the remover | pass | not run | not run | 2026-12-23 |
| analyze opens empty and with a file | S-TOOL-ANALYZE | analyze window empty and with a job file | pass | not run | not run | 2026-12-23 |
| the options window opens and cancel closes it | S-TOOL-ANALYZE | options opens; Cancel (pinned footer) closes it | pass | not run | not run | 2026-12-23 |
| the removers device survives a restart | F-T-10 S-TOOL-09 S-SET-01 | fresh install: device is `Auto`; choosing `CPU` is saved as `ToolsSettings.BackgroundRemoverOptions.SelectedDevice`; a second launch over that file shows `CPU` | pass | pass | not run | 2026-12-23 |
| the analyze switches survive a restart | F-T-13 S-TOOL-13a S-SET-01 | fresh install: auto region and auto analyze on, auto copy off (`$TS` defaults); flipping copy on and region off is saved as `ToolsSettings.AIOptions.AutoCopyResult` / `AutoStartRegion`; a second launch shows the flipped switches and the untouched one on | pass | pass | not run | 2026-12-23 |

## tools-system-windows  (Rust: apps/desktop/tests/e2e/tools_system_windows.rs · card R9-13 · $TS: apps/desktop/e2e/w3-tools-b-window-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the inspect window picks a window and a control and copies them | F-T-25, FS-15-12, S-TOOL-23 | Pick window snaps to the window under the click, Copy all puts its details on the clipboard, Pick control picks the control and hides the window settings | pass | not run | not run | 2026-12-23 |
| the window settings are disabled where the platform refuses them | F-T-25, S-TOOL-23 | FR-11: with a platform that allows both, Always on top and Opacity are enabled and no reason is drawn; with one that refuses (macOS), both are disabled and the two `$TS` reasons are drawn word for word | pass | not run | not run | 2026-12-23 |
| the clipboard viewer lists text and an image and clears | F-T-28, FS-15-14, S-TOOL-26 | Text is listed and previewed, an image gets a picture preview, Clear empties it | pass | not run | not run | 2026-12-23 |
| the monitor test switches modes and closes | F-T-29, FS-15-14, S-TOOL-27 | The test starts in grayscale with its panel, a mode shows its controls, Close closes | pass | not run | not run | 2026-12-23 |
| the borderless window lists windows and saves its options | F-T-24, FS-15-11, S-TOOL-22 | The window list is shown, a chosen window fills the title and the options are saved | pass | not run | not run | 2026-12-23 |
| the network monitor shows events and writes the log | F-T-30, FS-15-14, S-TOOL-28 | A good line shows the tiles and a Connected event, a drop counts a disconnect, the log is written | pass | not run | not run | 2026-12-23 |

## tools-screen-windows  (Rust: apps/desktop/tests/e2e/tools_screen_windows.rs · card R9-03 · $TS: apps/desktop/e2e/tools-color-picker.test.ts, tools-ruler.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| colour picker hex to boxes | S-COM-06 | typed hex fills the RGB boxes | pass | not run | not run | 2026-11-29 |
| screen picker copies FFFFFF | S-CAP-02 | click on a white pixel copies FFFFFF | pass | not run | not run | 2026-11-29 |
| ruler measures the stripe and box | S-TOOL-24 | ruler reports stripe and box size | pass | not run | not run | 2026-11-29 |
| ruler drag, right-click remove and close | S-TOOL-24 | drag measures, right-click removes, Esc closes | pass | not run | not run | 2026-11-29 |
| the highlighter start follows the input monitoring grant | F-APP-12 S-TOOL-25 | The test reads the app's own `permission:input-monitoring` row, then: granted → Start shows "Stop highlighting", no failure line, Stop shows "Start highlighting" again; not granted → the line is exactly "Could not start mouse highlighting. permission denied: input-monitoring" and the button still says Start. One branch runs per machine. 2026-12-13 macOS: the granted branch ran and passed; the refusal branch is NOT VERIFIED (needs a run without the grant). Red check: with the reading flipped the case failed (`Timed out waiting for mh-error`) | pass | not run | not run | 2026-12-23 |
| the colour picker starts on red and hex fills the boxes | | | pass | not run | not run | 2026-12-23 |
| the ruler drag snaps and right click removes or closes | | | pass | not run | not run | 2026-12-23 |
| the ruler measures the stripe and the box | | | pass | not run | not run | 2026-12-23 |
| the screen picker copies the pixel under the pointer | | | pass | not run | not run | 2026-12-23 |
| the screen picker copies in the saved format | F-T-04 S-CAP-02 S-SET-01 | The app starts with `Format` `#$HEX` saved for the screen colour picker: Space on the white fixture pixel copies `#FFFFFF` to the clipboard (the saved format, not the default `0xFFFFFF`-style one) | pass | not run | not run | 2026-12-23 |
| the highlighter starts with the app when activate on startup is saved | F-T-27 S-TOOL-25 S-SET-01 | The app starts with `MouseHighlighterOptions.AutoActivate` saved: without a click the highlighter window offers "Stop highlighting", Stop returns it to "Start highlighting". Ends with a message when the Input Monitoring grant is missing (NOT VERIFIED there) | pass | not run | not run | 2026-12-23 |
| the highlighter window holds the form and an edit is saved where the highlighter reads | S-TOOL-25, UI-F-10-01, UI-F-10-02 | The window draws the fifteen controls of the old form (mode, three click switches with their colour and crosshairs, ripple size / intensity / duration, follow cursor, auto-activate) by id; typing 123 into Ripple size saves `RippleSize` 123 below `DefaultTaskSettings.ToolsSettings.MouseHighlighterOptions` of `ApplicationConfig.json` | pass | not run | not run | 2026-12-23 |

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
| the hash window compare adds the second file | | | pass | not run | not run | 2026-12-23 |
| the hash window hashes the job file and compares the target | | | pass | not run | not run | 2026-12-23 |
| the indexer window lists the folder and honours the depth | | | pass | not run | not run | 2026-12-23 |
| the indexer window saves the listing | | | pass | not run | not run | 2026-12-23 |
| the metadata window reads the job file | | | pass | not run | not run | 2026-12-23 |
| the metadata window starts empty and opens a file | | | pass | not run | not run | 2026-12-23 |
| the qr window saves a png and scans it back | | | pass | not run | not run | 2026-12-23 |
| the qr window starts empty and copies a typed code | | | pass | not run | not run | 2026-12-23 |
| the indexers format and depth survive a restart | F-T-08 S-TOOL-21 S-SET-01 | fresh install: HTML chosen; choosing text and depth 2 is saved as `ToolsSettings.IndexerSettings.Output` `Txt` and `MaxDepthLevel` 2; a second launch shows text chosen and depth 2 | pass | pass | not run | 2026-12-23 |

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
| the combiner needs two pictures | | | pass | not run | not run | 2026-12-23 |
| the comparer shows the similarity | | | pass | not run | not run | 2026-12-23 |
| the converter shows png options and converts | | | pass | not run | not run | 2026-12-23 |
| the icon converter saves an icon | | | pass | not run | not run | 2026-12-23 |
| the resizer removes the selected row | | | pass | not run | not run | 2026-12-23 |
| the resizer resizes the listed picture | | | pass | not run | not run | 2026-12-23 |
| the splitter splits into tiles | | | pass | not run | not run | 2026-12-23 |
| the thumbnailer writes a thumbnail | | | pass | not run | not run | 2026-12-23 |
| the watermark switches cards | | | pass | not run | not run | 2026-12-23 |
| the combiner layout is saved in the task settings and a new window starts from them | | | pass | not run | not run | 2026-12-23 |

## video-tools  (Rust: apps/desktop/tests/e2e/video_tools.rs · card R8-10 · $TS: cov-b-video-converter, cov-b-video-thumbnailer, cov-b-video-trimmer, cov-b-video-player, cov-b-gif-maker, cov-b-gif-trimmer; 6 of the $TS cases ported, the rest not run)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the thumbnailer creates files from a chosen video | S-TOOL-15 F-T-17 | Browse picks the video, Create ends with `Created N file(s).`, the sheet is below `<personal>/Screenshots` and not in the app's working folder | pass | not run | not run | 2026-12-23 |
| the trimmer saves a cut of a chosen video | S-TOOL-16 F-T-18 | open, save dialog answer, status `Saved: …`, file exists | pass | not run | not run | 2026-12-23 |
| the player opens on a video and loads its length | S-TOOL-17 F-T-25 | window opens on `video_player.open`, loading hint goes once FFmpeg reports the length | pass | not run | not run | 2026-12-23 |
| the gif maker creates a gif from two pictures | S-TOOL-18 F-T-19 | two pictures added, output via Browse, `Animated GIF created.`, file exists | pass | not run | not run | 2026-12-23 |
| the gif trimmer saves a cut of a chosen gif | S-TOOL-19 F-T-20 | open, save dialog answer, status `Saved: …`, file exists | pass | not run | not run | 2026-12-23 |
| the idle window asks for a video and a conversion reports its output | S-TOOL-14 F-T-16 | idle status, Browse picks the video, real FFmpeg writes the file, status `Conversion complete` | pass | not run | not run | 2026-12-23 |
| the thumbnailers options survive a restart | S-TOOL-15 F-T-17 S-SET-01 | fresh install: 9 thumbnails, random frame off; 5 and on are saved as `ToolsSettings.VideoThumbnailOptions.ThumbnailCount` / `RandomFrame`; a second launch shows them (the window re-reads the options each time it opens) | pass | pass | not run | 2026-12-23 |
| a video dropped on the player opens and loads it | F-T-21 S-TOOL-17 | With the player on a first video, a second video dropped on its window opens once (the open count moves by one, not more) and loads: the loading hint goes (real FFmpeg; skipped without it) | pass | not run | not run | 2026-12-23 |

## auto-capture  (Rust: apps/desktop/tests/e2e/auto_capture.rs · card R8-10 · $TS: cov-b-auto-capture; 4 cases, the rest not run)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the timing options lock while the run is active and unlock on stop | S-CAP-05 F-AUTO-02 | Ready status; repeat, minimize, wait disabled while running, enabled after Stop | pass | not run | not run | 2026-12-23 |
| auto capture shots follow the screenshots folder and name pattern | S-CAP-05 F-AUTO-02 | FR-23: a shot is an image task of the pipeline: the file is `shot.png` (the pattern's name) under the screenshots root of the settings, a 320 x 200 picture; no `AutoCapture-<time>.png` in a folder of the host's own | pass | not run | not run | 2026-12-23 |
| auto capture runs the after-capture tasks of the default task settings | S-CAP-05 F-AUTO-02 | FR-23: with the default tasks `CopyImageToClipboard` the clipboard holds the 320 x 200 shot and no file is saved | pass | not run | not run | 2026-12-23 |
| auto capture drops the annotation task of the default task settings | S-CAP-05 F-AUTO-02 | FR-23: a default `AnnotateImage, SaveImageToFile` still saves the shot (no editor in the way, `$TS` `flags.delete("AnnotateImage")`) | pass | not run | not run | 2026-12-23 |
| the options are saved and come back after a restart | | | pass | not run | not run | 2026-12-23 |

## scrolling  (Rust: apps/desktop/tests/e2e/scrolling.rs · card R8-10 · $TS: cov-b-scrolling; the fixture screen does not scroll, the stitching runs on the scripted page of `SHAREX_E2E_FAKE_SCROLL=1`; the options dialog case was red before plan v6 ui-parity: the saved settings file stays empty)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the scrolling job opens the window with capture and options | S-CAP-03 F-SCR-01 | window drawn with Capture, no preview before a capture | pass | not run | not run | 2026-12-23 |
| auto upload hands the result to the image pipeline | S-CAP-03 F-SCR-01 | FR-23 (D-7): a capture with Auto upload off saves nothing; with it on the result runs the default tasks (Save): `shot.png` in the screenshots folder (the real region overlay is dragged on the fixture screen) | pass | not run | not run | 2026-12-23 |
| the upload button hands the result to the image pipeline | S-CAP-03 F-SCR-01 | FR-23 (D-7): after a capture with Auto upload off, nothing is saved until Upload is pressed; then `shot.png` is saved by the pipeline | pass | not run | not run | 2026-12-23 |
| the options dialog saves the options and they come back after a restart | | | pass | not run | not run | 2026-12-23 |
| the scripted page is stitched taller than the region | UI-F-3-03 | `SHAREX_E2E_FAKE_SCROLL=1`: a capture of the 200 × 130 region ends with a picture 200 wide, taller than 130 and at most 240 (the scripted page), not the region's own size | pass | not run | not run | 2026-12-23 |
| stop brings a running capture back to ready | UI-F-13-04 | scripted page with a 5 s scroll delay (a run would end by itself only after about 25 s): after the region is picked the button reads Stop; Stop brings the window to rest within 10 s (Capture... again, Options usable, the bar no longer says Capturing...) | pass | not run | not run | 2026-12-23 |

## recording-bar  (Rust: apps/desktop/tests/e2e/recording_bar.rs · card R8-09 · $TS: apps/desktop/e2e/recording.test.ts)
- 7 cases pass, macOS, 2026-12-13 (R-21): `caffeinate -d cargo xtask e2e --suite recording_bar` = `7 passed; 0 failed; finished in 20.01s` (fake FFmpeg, unlocked screen). The 2 new cases fire the `ExitShareX` job during a recording: the abort question shows on the bar; No keeps the recording and the app, Yes aborts the recording, leaves no file, and the app still answers (it does not exit in that call). The tray's Exit row calls the same `request_exit`, but no E2E picks that row during a recording.
- 5 cases (stop, abort, controls/argv/pause-resume/concat, abort asks inline, restart): pass, macOS, 2026-11-29, `cargo test -p sharex-desktop --features e2e --test recording_bar -- --test-threads=1` = `5 passed; 0 failed` with the fake FFmpeg under the screen lock. A run beside another agent's load timed out once ("still busy: jobs"); the cases share one app and a failure cascades.
- FR-21 (2026-12-14, macOS): the new case `a finished recording follows the after capture flags of its run` runs on its own session with the one-display fixture as the screen (`SHAREX_E2E_FAKE_CAPTURE`): `cargo test --profile e2e -p sharex-desktop --features e2e --test recording_bar -- --test-threads=1 a_finished_recording_follows` = `1 passed`; with the recorder's `task_settings` set to `None` (the old behaviour) it fails with `the clipboard holds ""`. The other cases were NOT re-run today: the Mac session is locked (`CGSSessionScreenIsLocked = true`, `CGGetActiveDisplayList` returns 0 displays, so the recorder plans `EmptyRegion` and never starts FFmpeg); they need `caffeinate -d cargo xtask e2e --suite recording_bar` on an unlocked screen.
- Not ported: start delay/countdown, GIF, recorder tray (no separate recorder tray in Rust), recording-options, recorder-setup, cov-b-recorder, cov-c-ffmpeg-options, ffmpeg-missing, w3-tools-b-ffmpeg-download.
| abort asks inline cancel keeps recording abort ends it | | | fail | not run | not run | 2026-11-29 |
| abort removes the recording and closes the bar | | | fail | not run | not run | 2026-11-29 |
| controls argv pause resume and a joined file | | | pass | not run | not run | 2026-12-23 |
| restart records again from scratch | | | pass | not run | not run | 2026-12-23 |
| stop keeps the recorded file and closes the bar | | | pass | not run | not run | 2026-12-23 |
| abort asks inline cancel keeps recording abort ends it | | | pass | not run | not run | 2026-12-23 |
| abort removes the recording and closes the bar | | | pass | not run | not run | 2026-12-23 |
| a finished recording follows the after capture flags of its run | F-REC-22, F-PIPE-17 | G-1 (ADR 0023): a recording whose run only saves copies nothing, a recording whose run asks for CopyFilePathToClipboard puts the path of its own joined file on the clipboard | pass | not run | not run | 2026-12-23 |
| exit while recording and yes aborts the recording but the app stays | FS-01-05, S-REC-01 | ExitShareX during a recording asks on the bar; Yes aborts: the bar goes, no media file is left, and the app still answers `window.state` 1.5 s later | pass | not run | not run | 2026-12-23 |
| exit while recording asks and no keeps both running | FS-01-05, S-REC-01 | ExitShareX during a recording asks on the bar; No: the question goes, the bar still reads Recording, the app answers; Stop then ends the recording | pass | not run | not run | 2026-12-23 |
| a finished recording shows the after capture window and its answer decides the file | F-REC-22, S-PIPE-01 | R-09: a recording whose run has `ShowAfterCaptureWindow` shows the `after-capture` window on stop, with the recording's own name (`ScreenRecording-…`) while its file is on disk under that name; Continue with the name `Holiday` renames the file to `Holiday.mp4`; a second recording's Cancel leaves its file in place and adds no task row | pass | not run | not run | 2026-12-23 |
| a recording with the highlighter flag turns it on and off | F-T-27 S-TOOL-25 | A recording whose settings have `ScreenRecordMouseHighlighter`: while it records the highlighter window offers "Keep highlighting after recording"; after Stop it offers "Start highlighting" again. Ends with a message when the Input Monitoring grant is missing (NOT VERIFIED there) | pass | not run | not run | 2026-12-23 |

## remote-storage-window  (Rust: apps/desktop/tests/e2e/remote_storage_window.rs · card R7-15 · $TS: apps/desktop/e2e/remote-storage.test.ts; 3 cases: the empty browser, the controls and the reopen case on a real SFTP server (`sx_e2e_client::sftp_host`))

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the browser opens and says that no account is configured | S-DEST-07 F-T-31 | window drawn with Upload and the empty text | pass | not run | not run | 2026-12-23 |
| the browser controls provider location refresh upload drop and the row context menu work on the sftp account | S-DEST-07 F-T-31 | `$TS` cov-b-remote-storage.test.ts:35 on a real SFTP server (own app): the provider combo shows "SFTP: Mock SFTP" with one option and the location shows the account's folder; re-choosing lists `keep.txt` again; Refresh shows a file added on the server; the Upload prompt (a local path, no file chooser) sends `from-chooser.txt` and `via-input.txt` with their content; a dropped file lands on the server and no overlay stays; the row menu offers download, upload, create, rename, delete, view, openurl and copyurl once each, Download enabled and View disabled for a file that is not an image; a click elsewhere closes it. NOT VERIFIED: the drop overlay while files hover (the control channel only drops). | pass | not run | not run | 2026-12-23 |
| the browser opened again after an account is added lists the account | S-DEST-07 F-T-31 | Rust-only case found while porting cov-b: the browser opened with no account ("No remote storage account is configured."), closed, an SFTP account added, opened again: it lists the account's `keep.txt`. | pass | not run | not run | 2026-12-23 |

## update-feed  (Rust: apps/desktop/tests/e2e/update_feed.rs · plan v6 ui-parity F-3 · $TS: apps/desktop/e2e/cov-d-update.test.ts, update-flow.test.ts; the scripted feed, the opening of the window and the manual clock, not the download)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a scripted feed opens the update window with its version | S-COM-08, UI-F-3-01 | `SHAREX_E2E_FAKE_UPDATE={"latestVersion":"77.1.0"}` then `update.check`: the `update-message` window shows 77.1.0 | pass | not run | not run | 2026-12-23 |
| without the switch a check opens no update window | S-COM-08, UI-F-3-02 | a build with no feed repository: `update.check` opens no window | pass | not run | not run | 2026-12-23 |
| moving the clock without the switch is an explicit error | UI-F-3-07 | without `SHAREX_E2E_FAKE_CLOCK` the call `platform.fake.clock.advance` answers `unsupported…` | pass | not run | not run | 2026-12-23 |
| the manual clock brings the first automatic check only when moved | UI-F-3-06 | `SHAREX_E2E_FAKE_CLOCK=1`: no update window after 3 s of real time or 59 s of manual time; at 60 s it opens with the scripted version | pass | not run | not run | 2026-12-23 |

## integration-page  (Rust: apps/desktop/tests/e2e/integration_page.rs · plan v6 ui-parity F-9 · $TS: packages/ui-dom/src/settings/application/integrations-editor.tsx; runs on macOS with its own `HOME` so the manifest goes to a test folder)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the chrome store button follows the switch and opens the store page | S-SET-01, F-INT-05, UI-F-9-02, UI-F-9-05 | both store buttons are off at first; the Chrome switch writes the browser's manifest below `HOME` and turns its button on (Firefox stays off); the button puts the Chrome Web Store page of `$TS` in the launcher log | pass | not run | not run | 2026-12-23 |

## layout-parity  (Rust: apps/desktop/tests/e2e/layout_parity.rs · plan v3 Stage F, `docs/plan/v3/07-layout-audit.md` · no `$TS` counterpart)

Capture tool of the layout audit, not a check of how a screen looks: each row opens one Rust screen in the same state as the `$TS`
visual spec of the same id and photographs it in both themes into `target/parity/rust/` (never into a baseline folder). A row
passes when the screen opened and could be photographed (it fails on a locked screen). `cargo xtask parity` then measures the
pictures against the Electron baselines; the result per state is in `target/parity/report.json` and the sheet
`target/parity/sheet.html`. Needs an unlocked, awake display and screen-recording permission (`app.windowshot`).

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| every opened id is an electron state | | | pass | not run | not run | 2026-12-23 |
| s cap 01 | | | pass | not run | not run | 2026-12-23 |
| s cap 03 | | | pass | not run | not run | 2026-12-23 |
| s cap 05 | | | pass | not run | not run | 2026-12-23 |
| s com 06 | | | pass | not run | not run | 2026-12-23 |
| s cu 01 | | | pass | not run | not run | 2026-12-23 |
| s dest 01 | | | pass | not run | not run | 2026-12-23 |
| s ed 01 | | | pass | not run | not run | 2026-12-23 |
| s pin 01 | | | pass | not run | not run | 2026-12-23 |
| s pipe 01 | | | pass | not run | not run | 2026-12-23 |
| s pipe 02 | | | pass | not run | not run | 2026-12-23 |
| s pipe 03 | | | pass | not run | not run | 2026-12-23 |
| s set 01 | | | pass | not run | not run | 2026-12-23 |
| s set 01 advanced | | | pass | not run | not run | 2026-12-23 |
| s set 01 checklist | | | pass | not run | not run | 2026-12-23 |
| s set 01 clipboard formats | | | pass | not run | not run | 2026-12-23 |
| s set 01 history | | | pass | not run | not run | 2026-12-23 |
| s set 01 integration | | | pass | not run | not run | 2026-12-23 |
| s set 01 main window | | | pass | not run | not run | 2026-12-23 |
| s set 01 paths | | | pass | not run | not run | 2026-12-23 |
| s set 01 print | | | pass | not run | not run | 2026-12-23 |
| s set 01 proxy | | | pass | not run | not run | 2026-12-23 |
| s set 01 settings | | | pass | not run | not run | 2026-12-23 |
| s set 01 theme | | | pass | not run | not run | 2026-12-23 |
| s set 01 upload | | | pass | not run | not run | 2026-12-23 |
| s set 02 actions | | | pass | not run | not run | 2026-12-23 |
| s set 02 advanced | | | pass | not run | not run | 2026-12-23 |
| s set 02 capture | | | pass | not run | not run | 2026-12-23 |
| s set 02 capture ocr | | | pass | not run | not run | 2026-12-23 |
| s set 02 capture region | | | pass | not run | not run | 2026-12-23 |
| s set 02 capture screen recorder | | | pass | not run | not run | 2026-12-23 |
| s set 02 defaults | | | pass | not run | not run | 2026-12-23 |
| s set 02 general | | | pass | not run | not run | 2026-12-23 |
| s set 02 general notifications | | | pass | not run | not run | 2026-12-23 |
| s set 02 image | | | pass | not run | not run | 2026-12-23 |
| s set 02 image effects | | | pass | not run | not run | 2026-12-23 |
| s set 02 image thumbnail | | | pass | not run | not run | 2026-12-23 |
| s set 02 tools | | | pass | not run | not run | 2026-12-23 |
| s set 02 tools image editor | | | pass | not run | not run | 2026-12-23 |
| s set 02 tools mouse highlighter | | | pass | not run | not run | 2026-12-23 |
| s set 02 upload | | | pass | not run | not run | 2026-12-23 |
| s set 02 upload clipboard | | | pass | not run | not run | 2026-12-23 |
| s set 02 upload file naming | | | pass | not run | not run | 2026-12-23 |
| s set 02 upload filters | | | pass | not run | not run | 2026-12-23 |
| s set 02 watch folders | | | pass | not run | not run | 2026-12-23 |
| s shell 01 | | | pass | not run | not run | 2026-12-23 |
| s shell 06 | | | pass | not run | not run | 2026-12-23 |
| s shell 09 | | | pass | not run | not run | 2026-12-23 |
| s tool 01 | | | pass | not run | not run | 2026-12-23 |
| s tool 02 | | | pass | not run | not run | 2026-12-23 |
| s tool 03 | | | pass | not run | not run | 2026-12-23 |
| s tool 04 | | | pass | not run | not run | 2026-12-23 |
| s tool 05 | | | pass | not run | not run | 2026-12-23 |
| s tool 06 | | | pass | not run | not run | 2026-12-23 |
| s tool 07 | | | pass | not run | not run | 2026-12-23 |
| s tool 08 | | | pass | not run | not run | 2026-12-23 |
| s tool 09 | | | pass | not run | not run | 2026-12-23 |
| s tool 11 | | | pass | not run | not run | 2026-12-23 |
| s tool 12 | | | pass | not run | not run | 2026-12-23 |
| s tool 19 | | | pass | not run | not run | 2026-12-23 |
| s tool 20 | | | pass | not run | not run | 2026-12-23 |
| s tool 24 | | | pass | not run | not run | 2026-12-23 |
| s tool 25 | | | pass | not run | not run | 2026-12-23 |
| s tool 28 | | | pass | not run | not run | 2026-12-23 |
| s upl 04 | | | pass | not run | not run | 2026-12-23 |
| s hist 01 | | | pass | not run | not run | 2026-12-23 |
| s hist 02 | | | pass | not run | not run | 2026-12-23 |
| ui p 1 03 a screenshot reply states its display scale | | | pass | not run | not run | 2026-12-23 |
| ui p 2 01 a window picture is the window and only the window | | | pass | not run | not run | 2026-12-23 |
| ui p 2 02 a window covered by another app is photographed whole | | | pass | not run | not run | 2026-12-23 |
| ui p 2 03 an element picture is the size of the element | | | pass | not run | not run | 2026-12-23 |
| ui p 2 04 a window that is not open is an error | | | pass | not run | not run | 2026-12-23 |
| s com 10 | | | pass | not run | not run | 2026-12-23 |
| s dest 02 | | | pass | not run | not run | 2026-12-23 |
| s dest 05 | | | pass | not run | not run | 2026-12-23 |
| s dest 07 | | | pass | not run | not run | 2026-12-23 |
| s ed 07a | | | pass | not run | not run | 2026-12-23 |
| s fx 01 | | | pass | not run | not run | 2026-12-23 |
| s new 01 | | | pass | not run | not run | 2026-12-23 |
| s new 03 | | | pass | not run | not run | 2026-12-23 |
| s new 04 | | | pass | not run | not run | 2026-12-23 |
| s new 09 | | | pass | not run | not run | 2026-12-23 |
| s set 02 | | | pass | not run | not run | 2026-12-23 |
| s shell 08 | | | pass | not run | not run | 2026-12-23 |
| s tool 21 | | | pass | not run | not run | 2026-12-23 |
| ui p 3 01 the workflow task window opens on its task page | | | pass | not run | not run | 2026-12-23 |
| ui p 3 02 the strip has two entries and the toast is open | | | pass | not run | not run | 2026-12-23 |
| ui p 3 03 the openers reach the states of the old pictures | | | pass | not run | not run | 2026-12-23 |
| ui p 3 04 the listener waits and the remote listing has its two rows | | | pass | not run | not run | 2026-12-23 |
| ui p 3 05 the response window shows the link of the finished upload | | | pass | not run | not run | 2026-12-23 |
| s com 01 | | | pass | not run | not run | 2026-12-23 |
| s com 02 | | | pass | not run | not run | 2026-12-23 |
| s com 03 | | | pass | not run | not run | 2026-12-23 |
| s com 04 | | | pass | not run | not run | 2026-12-23 |
| s com 05 | | | pass | not run | not run | 2026-12-23 |
| s com 08 | | | pass | not run | not run | 2026-12-23 |
| s dest 03 | | | pass | not run | not run | 2026-12-23 |
| s dest 04 | | | pass | not run | not run | 2026-12-23 |
| s dest 06 | | | pass | not run | not run | 2026-12-23 |
| s new 06 | | | pass | not run | not run | 2026-12-23 |
| s new 10 | | | pass | not run | not run | 2026-12-23 |
| s pipe 04 | | | pass | not run | not run | 2026-12-23 |
| s pipe 05 | | | pass | not run | not run | 2026-12-23 |
| s pipe 06 | | | pass | not run | not run | 2026-12-23 |
| s upl 01 | | | pass | not run | not run | 2026-12-23 |
| s upl 02 | | | pass | not run | not run | 2026-12-23 |
| s upl 03 | | | pass | not run | not run | 2026-12-23 |
| ui f 1 01 the select dialog has a head and full width option buttons | | | pass | not run | not run | 2026-12-23 |
| ui p 5 01 the prompt hooks open the select and error dialogs and return the answer | | | pass | not run | not run | 2026-12-23 |
| s cap 02 | | | pass | not run | not run | 2026-12-23 |
| s cap 04 | | | pass | not run | not run | 2026-12-23 |
| s cu 01a | | | pass | not run | not run | 2026-12-23 |
| s ed 02 | | | pass | not run | not run | 2026-12-23 |
| s new 02 | | | pass | not run | not run | 2026-12-23 |
| s rec 01 | | | pass | not run | not run | 2026-12-23 |
| s rec 02 | | | pass | not run | not run | 2026-12-23 |
| s rec 03 | | | pass | not run | not run | 2026-12-23 |
| s set 01a | | | pass | not run | not run | 2026-12-23 |
| s set 02a | | | pass | not run | not run | 2026-12-23 |
| s set 02b | | | pass | not run | not run | 2026-12-23 |
| s set 02c | | | pass | not run | not run | 2026-12-23 |
| s set 02d | | | pass | not run | not run | 2026-12-23 |
| s set 03 | | | pass | not run | not run | 2026-12-23 |
| s shell 01a | | | pass | not run | not run | 2026-12-23 |
| s shell 02 | | | pass | not run | not run | 2026-12-23 |
| s shell 03 | | | pass | not run | not run | 2026-12-23 |
| s shell 05 | | | pass | not run | not run | 2026-12-23 |
| s shell 07 | | | pass | not run | not run | 2026-12-23 |
| s shell 10 | | | pass | not run | not run | 2026-12-23 |
| s shell 11 | | | pass | not run | not run | 2026-12-23 |
| s shell 12 | | | pass | not run | not run | 2026-12-23 |
| s shell 13 | | | pass | not run | not run | 2026-12-23 |
| s view 01 | | | pass | not run | not run | 2026-12-23 |
| s com 07 | | | pass | not run | not run | 2026-12-23 |
| s ed 03 | | | pass | not run | not run | 2026-12-23 |
| s ed 04 | | | pass | not run | not run | 2026-12-23 |
| s ed 05 | | | pass | not run | not run | 2026-12-23 |
| s ed 06 | | | pass | not run | not run | 2026-12-23 |
| s ed 07 | | | pass | not run | not run | 2026-12-23 |
| s ed 08 | | | pass | not run | not run | 2026-12-23 |
| s fx 02 | | | pass | not run | not run | 2026-12-23 |
| s fx 03 | | | pass | not run | not run | 2026-12-23 |
| s pin 02 | | | pass | not run | not run | 2026-12-23 |
| s pin 03 | | | pass | not run | not run | 2026-12-23 |
| s tool 10 | | | pass | not run | not run | 2026-12-23 |
| s tool 13 | | | pass | not run | not run | 2026-12-23 |
| s tool 14 | | | pass | not run | not run | 2026-12-23 |
| s tool 15 | | | pass | not run | not run | 2026-12-23 |
| s tool 16 | | | pass | not run | not run | 2026-12-23 |
| s tool 17 | | | pass | not run | not run | 2026-12-23 |
| s tool 18 | | | pass | not run | not run | 2026-12-23 |
| s tool 22 | | | pass | not run | not run | 2026-12-23 |
| s tool 23 | | | pass | not run | not run | 2026-12-23 |
| s tool 26 | | | pass | not run | not run | 2026-12-23 |
| s tool 27 | | | pass | not run | not run | 2026-12-23 |
## idle-frames  (Rust: apps/desktop/tests/e2e/idle_frames.rs · plan v6 card C2 (row E-19), gate T2c · no `$TS` counterpart)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| five seconds after start no frame is drawn | C2-5 T2c | Three seconds after the app is idle, five seconds draw 0 passes | pass | not run | not run | 2026-12-23 |
| a toast draws frames only while it fades | C2-2 C2-3 T2c | A toast of 6 s + 3 s fade: 0 passes while it only waits, about 60 frames in 2 s of the fade with a median gap of 28 to 38 ms (measured: 55 frames, median 37 ms), 0 passes in the 5 s after it closed | not run | not run | not run | 2026-12-20 |
| a window covered by another app draws no frames | G4 T2c | With another app's window over it the OS reports the main window occluded, and 5 s must draw 0 passes; they come back when the cover goes. **Known FAIL, parked (card U-05): 60 passes in 5 s, 20 of them the main window's, because the parked toast and dialog windows count as visible to eframe; `#[ignore]` until U-30 / U-21** | not run | not run | 2026-12-20 | 2026-12-20 |
| a task that waits for its upload draws no frames | RC1 R-01 T2c | A task whose upload is held shows a progress bar that does not move; the main window then draws 0 passes in 5 s (the determinate bar used to ask for a frame every second) | pass | not run | not run | 2026-12-23 |
| the idle auto capture window draws no frames | RC1 R-01 T2c | The Auto Capture window open and not running: 0 passes in 4 s once nothing has drawn for 2 s (it used to poll every 200 ms) | pass | not run | not run | 2026-12-23 |
| the idle gif trimmer draws no frames | RC1 R-01 T2c | The GIF trimmer window open with no video: 0 passes in 4 s once quiet (it used to poll every 200 ms) | pass | not run | not run | 2026-12-23 |
| the idle scrolling capture window draws no frames | RC1 R-01 T2c | The scrolling capture window after a finished run (preview shown, Options enabled): 0 passes in 4 s once quiet (it used to poll every 250 ms in two windows) | pass | not run | not run | 2026-12-23 |
| the idle video converter draws no frames | RC1 R-01 T2c | The video converter window open and idle: 0 passes in 4 s once quiet (it used to poll every 200 ms) | pass | not run | not run | 2026-12-23 |
| the idle video thumbnailer draws no frames | RC1 R-01 T2c | The video thumbnailer window open and idle: 0 passes in 4 s once quiet (it used to poll every 200 ms) | pass | not run | not run | 2026-12-23 |
| the idle video trimmer draws no frames | RC1 R-01 T2c | The video trimmer window open and idle: 0 passes in 4 s once quiet (it used to poll every 200 ms) | pass | not run | not run | 2026-12-23 |
| the paused network monitor draws no frames | RC1 R-01 T2c | The network monitor window after Pause: 0 passes in 4 s once quiet (it used to poll every second while open) | pass | not run | not run | 2026-12-23 |
The pass counter of `ui.inspect` (every viewport) stays still while nothing on screen moves; a toast draws a frame every 33 ms only while it fades.

## Own host runs  (`--host own`, plan v7 card C7-02)

Results of `cargo xtask e2e --host own`: the frame loop of this repository (`host-own`). *UI stack* says whether the stack was kept up (`SHAREX_E2E_UI=always`, the default for a suite that is not about the lifecycle) or ran its real lifecycle (`ui_lifecycle`, `flows_from_down`, or `--lifecycle`). The sections above are the eframe host and are not touched by these runs.

| Suite | Test | UI stack | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| app_lifecycle | a file named on the command line is uploaded when the app starts | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | a file named with auto close on the command line is uploaded then the app ends with code zero | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | a hotkey with the main window hidden reaches the kernel within 10 ms | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | a region capture writes the six capture marks in order | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | a second launch forwards to the first instance and exits with zero | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | a second launch with an uploader file over a hidden main window asks its question and the app keeps running | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | a second launch with arguments leaves a hidden main window hidden | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | a second launch without arguments puts the tray icon back and one with arguments does not | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | a second launch without arguments shows a hidden main window | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | a second launch writes launch received and the window first frame follows | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | a silent start writes the start marks in order | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | app counters answers after a silent start | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | auto close ends the app with code zero once the upload is done | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | auto close still ends the app when the upload fails | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | auto close with two uploads ends only after the second has reached the host | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | auto close without any task keeps the app running | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | both overlay windows of two displays are made while the screen is still being grabbed | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | exit saves the settings synchronously even though the debounced save has not run yet | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | main window broken settings give the default bounds and the app runs | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | main window ignores saved bounds when both remember settings are off and writes nothing | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | main window opens at the saved size and position | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | main window resize is written once at the end and the next start opens at that size | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | main window saved position on no display is dropped for the default position | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | main window saved width below the minimum is raised to 760 | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | main window with only the position remembered keeps the default size | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | main window with only the size remembered does not use the saved position | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | multi starts an independent instance next to a running one | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder cfg beside the exe beats the cfg in the default folder | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder cfg expands the mydocuments variable | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder cfg in the default folder names the folder | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder change is refused in the sandbox | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder change is refused with a portable file | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder change is refused with the personal path policy | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder change is refused with the portable flag | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder changed in settings is used after a restart and changing it back works | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder chosen in the folder dialog is stored and the dialog says to restart | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder default is documents sharex | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder empty cfg is ignored | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder named by the environment alone is still used over every rule | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder policy beats both cfg files | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder portable file uses the exe folder over policy and cfg | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder portable flag uses the exe folder over policy and cfg | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder relative cfg path resolves against the exe folder | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder sandbox wins over every other rule and creates nothing | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | personal folder that cannot be created falls back to the default with a notice | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | restart now relaunches with silent and leaves the running app | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | sandbox creates no files and nothing is written to the settings folder | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | silent with the tray icon off still shows the main window | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | the first instance runs the arguments of a second launch | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | the open buttons of the paths page open the personal and the screenshots folder | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | the overlay and the toast write their first frame marks | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | the overlay window is made while the screen is still being grabbed | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | the silent run setting keeps the main window closed at start | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | without auto close the app keeps running after the upload | lifecycle | pass | not run | not run | 2026-12-23 |
| app_lifecycle | without the perf variable nothing is written | lifecycle | pass | not run | not run | 2026-12-23 |
| common_dialogs | an unhandled exception opens the error window and continue keeps the app | lifecycle | pass | not run | not run | 2026-12-23 |
| common_dialogs | quit on the error window closes the app | lifecycle | pass | not run | not run | 2026-12-23 |
| common_windows | s com 02 o1 c01 c02 asks with the default value selected ok sends the typed value cancel ends the upload | lifecycle | pass | not run | not run | 2026-12-23 |
| common_windows | s com 02 the default value is selected so typing replaces it | lifecycle | pass | not run | not run | 2026-12-23 |
| common_windows | s com 03 c01 c02 shows the text read only copy all puts it on the clipboard | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | a reset cancels a waiting sign in closes its window and leaves no job running | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | an email upload asks for the address cancel sends nothing send hands the message to the smtp server | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | an ftp account without a name is listed by its host else by its position and its copy is named after that | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | configuration checks page status and the before upload list | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | each debug test entry sends its request to the chosen destination all are disabled while uploads are disabled | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | imgur pin the pin connects the account an upload refused for an invalid token refreshes once and is sent again | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | mega login with the two factor prompt error 26 opens the code prompt the code goes with the next login cancel closes it | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | oauth 1 verifier open asks for a request token and opens the authorize page the verification code is exchanged for the access token | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | oauth loopback cancel stops the waiting window and leaves the account as it was | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | oauth loopback the waiting window shows while the browser runs a wrong state fails without a token the right one stores it outside the json | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | opens from the main navigation with its title and size and every page opens with its status card | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | paste code open authorization page opens the provider a refused code is an error an accepted one connects the account | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | response window panels result is the default response info lists status and body and copies them response text formats xml | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | service cards pastebin logs in to a user key paste ee image shack and amazon s3 links open s3 shows the live preview url | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | the ftp account list adds duplicates and removes accounts in the saved file the empty list says so | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | the ftp account list rows read the name and duplicate saves name copy under the name key | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | the override index picks the second custom uploader and the second ftp account instead of the selected ones | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | the remote storage browser opens from the ftp page lists creates a folder filters sorts and goes up on the sftp account | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | the response window opens from the task menu the result buttons follow the values the response text formats as json | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | the server trust prompt shows host port and the new fingerprint cancel upload keeps the file trust and continue uploads and pins the key | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | token refresh a refreshed token outlives the upload and the settings reload | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | token refresh an expired token is refreshed before the upload goes out a refused refresh fails the task with the error | lifecycle | pass | not run | not run | 2026-12-23 |
| destinations | with show dialog on an upload asks for title description and visibility ok sends them cancel sends nothing | lifecycle | pass | not run | not run | 2026-12-23 |
| flows_from_down | a capture survives a teardown mid pipeline | lifecycle | pass | not run | not run | 2026-12-23 |
| idle_frames | a task that waits for its upload draws no frames | lifecycle | pass | not run | not run | 2026-12-23 |
| idle_frames | a toast draws frames only while it fades | lifecycle | not run | not run | not run | |
| idle_frames | a window covered by another app draws no frames | lifecycle | not run | not run | not run | |
| idle_frames | five seconds after start no frame is drawn | lifecycle | pass | not run | not run | 2026-12-23 |
| idle_frames | the idle auto capture window draws no frames | lifecycle | pass | not run | not run | 2026-12-23 |
| idle_frames | the idle gif trimmer draws no frames | lifecycle | pass | not run | not run | 2026-12-23 |
| idle_frames | the idle scrolling capture window draws no frames | lifecycle | pass | not run | not run | 2026-12-23 |
| idle_frames | the idle video converter draws no frames | lifecycle | pass | not run | not run | 2026-12-23 |
| idle_frames | the idle video thumbnailer draws no frames | lifecycle | pass | not run | not run | 2026-12-23 |
| idle_frames | the idle video trimmer draws no frames | lifecycle | pass | not run | not run | 2026-12-23 |
| idle_frames | the paused network monitor draws no frames | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | a capture asks before uploading prompt checked current host picture with size | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | a file above the threshold asks first cancel uploads nothing | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | a file upload asks too a non picture shows its name instead of a preview enter uploads | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | an image url lists the image formats and the user s custom formats a non image url lists o | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | cancel skips the upload and keeps the file the task ends without a url | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | changed ticks apply to this run only the next capture shows the settings again | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | close and esc close the window with the completion toast off the window does not open fs 0 | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | copy is enabled for a picture and copies it instead of saving | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | don t show this message again continue uploads and turns the warning off threshold 0 saved | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | don t show this message again upload sends every file and turns the warning off saved | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | enter continues esc cancels | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | enter uses the new name esc cancels the save | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | esc cancels enter uploads | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | esc cancels the radios form one named group | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | every control has a role and a name tab moves through them | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | fixed topmost window header existing path name field and the four cards with their files | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | more than 10 files ask first cancel uploads none | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | opens after a successful upload title names the file not topmost minimum 760 460 header sh | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | the actions open the link the file and its folder copy image copies the picture the previe | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | the after upload window closes by itself after a minute when the task asks | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | the after upload window stays open past a minute when the task does not ask | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | the destinations tab offers the configured hosts as radios the custom uploader by name the | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | the format rows follow the original order double click enter and cmd c copy the selected r | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | the name field is pre filled without extension enter continues with the new name esc cance | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | the preview shows the capture with its size badge its context menu copies the picture | lifecycle | pass | not run | not run | 2026-12-23 |
| pipeline_dialogs | three tabs the lists hold the flags of this run without the two that open windows | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_quick_windows | c01 c02 a click on a button runs its job the separator entry draws a divider | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_quick_windows | c02 c03 c04 c05 c06 add creates a named item move reorders remove deletes reset restores the defaults | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_quick_windows | c02 move down reorders and saves the list at once the strip follows | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_quick_windows | c03 c04 add offers every job in a menu and inserts the chosen one after the selection remove and delete take rows out | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_quick_windows | c03 the context menu has the lock stay on top run at start up edit and close entries | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_quick_windows | c07 the item dialog s cancel adds nothing | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_quick_windows | o1 c01 c02 lists the presets as buttons plus continue and cancel continue keeps the configured flags | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_quick_windows | o1 c01 c06 lists the quick tasks reset asks first and cancel keeps the list | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_quick_windows | o1 c01 lists one row per entry move up and move down are enabled only where they can act | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_toast | a toast window is gone after it expires | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_toast | each toast opens where its placement names | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_toast | ends by itself after the duration and the fade | lifecycle | pass | not run | not run | 2026-12-23 |
| shell_toast | the drop window opens where its settings name and esc closes it | lifecycle | pass | not run | not run | 2026-12-23 |
| task_completion | f task 04 a completed upload is appended to the history with its link | lifecycle | pass | not run | not run | 2026-12-23 |
| task_completion | f task 04 history check url skips a task that has no link | lifecycle | pass | not run | not run | 2026-12-23 |
| task_completion | f task 04 history save tasks off keeps the task out of the history | lifecycle | pass | not run | not run | 2026-12-23 |
| task_completion | f task 05 recent tasks max count caps the list newest first by default | lifecycle | pass | not run | not run | 2026-12-23 |
| task_completion | f task 08 the settings are saved once after a task only when save settings after task completed is on | lifecycle | pass | not run | not run | 2026-12-23 |
| task_completion | f task 10 a custom file replaces the built in sound | lifecycle | pass | not run | not run | 2026-12-23 |
| task_completion | f task 10 the task completed sound plays after an upload and play sound after upload off silences it | lifecycle | pass | not run | not run | 2026-12-23 |
| task_completion | fs 07 03 a failed upload shows an error toast with the first error and plays the error sound | lifecycle | pass | not run | not run | 2026-12-23 |
| task_completion | fs 07 08 the error sound is gated by play sound after upload | lifecycle | pass | not run | not run | 2026-12-23 |
| task_completion | fs 16 07 recent tasks save decides whether the list is kept in application config | lifecycle | pass | not run | not run | 2026-12-23 |
| task_completion | fs 16 07 recent tasks tray menu most recent first off lists the oldest first | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 07 the toast text is balloon tip content format applied to the result | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 11 an informational tip is a toast with the default title | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 13 close notification closes the toast | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 14 annotate image opens the file in the editor | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 15 copy image to clipboard puts the picture on the clipboard | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 16 copy file puts the file on the clipboard | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 17 copy file path copies the path as text | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 18 copy url copies the link | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 19 open file opens the file with the system | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 20 open folder reveals the file in its folder | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 21 open url opens the link in the browser | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 22 upload queues a new upload task for the file | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 23 pin to screen opens a pin window with the picture | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 24 delete file asks first and sends the file to the trash when confirmed | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | f task 24 no keeps the file | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | fs 16 01 toast window auto hide closes the toast when a new capture starts | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | fs 16 02 a second toast replaces the first and its buttons show on hover | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | fs 16 03 a non image file offers no image actions | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | fs 16 03 a text only tip offers only close | lifecycle | pass | not run | not run | 2026-12-23 |
| task_toast_actions | fs 16 04 the default buttons fit inside the toast window | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | a capture finishes while the ui is down | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | a recording keeps the ui up | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | a region capture from down shows the overlay and returns to down | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | a silent start leaves the lazy catalogs unparsed | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | a tray only app holds no ui object | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | a window content is built once per up and dropped at down | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | a window that needs a lazy catalog parses the pending ones | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | fifty open close cycles grow at most 2 mb | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | open then close ends in down after the linger | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | quit while warming exits cleanly | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | reopening in linger costs no gpu creation | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | ten cycles with a 4k editor open each time | lifecycle | pass | not run | not run | 2026-12-23 |
| ui_lifecycle | the footprint after down returns near the start | lifecycle | not run | not run | not run | |
