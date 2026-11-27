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
- **Ported:** see the sections below; a file that has real rows is ported (an `#[ignore]` row is listed and says
  "not run" until its fake exists).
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
| a second launch forwards to the first instance and exits with zero | | | pass | not run | not run | 2026-11-27 |
| arguments that arrive while the first instance is still starting run once it is ready exactly once | | | not run | not run | not run | |
| default personal path cfg policy portable file and portable pick the folder in that order of precedence | | | not run | not run | not run | |
| disable upload disable update check and disable logging policies | | | not run | not run | not run | |
| exit saves the settings synchronously even though the async save has not run yet | | | not run | not run | not run | |
| multi starts an independent instance next to a running one | | | pass | not run | not run | 2026-11-27 |
| restart now relaunches with silent and leaves the running app | | | not run | not run | not run | |
| sandbox creates no files and nothing is written to the settings folder | | | pass | not run | not run | 2026-11-27 |
| silent starts hidden with tray and hotkeys a second launch forwards and quits | | | not run | not run | not run | |
| silent with the tray icon off still shows the main window | | | not run | not run | not run | |
| the app leaves by itself once the queue of the file given on the command line is idle | | | not run | not run | not run | |
| the end of the os session runs the close sequence | | | not run | not run | not run | |
| the log goes to logs sharex log yyyy mm txt one file per month | | | not run | not run | not run | |

## app-windows  (Rust: apps/desktop/tests/e2e/app_windows.rs · card R5-16 · $TS: apps/desktop/e2e/app-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| a fullscreen capture saves the exact pixels of the fixture and adds a task | F-CAP-01 FS-05-01 | `capture.fullscreen` via control with the one-display fixture: one PNG in Screenshots with the fixture's exact pixels and the file named in the state (task) | pass | not run | not run | 2026-11-27 |
| a monitor capture and a second fullscreen each save a file | F-CAP-02 FS-05-02 | `capture.monitor` index 0 then `capture.fullscreen`: two distinct files | pass | not run | not run | 2026-11-27 |
| a real fullscreen capture saves a file or reports the missing permission | F-CAP-01 FS-05-01 | Real macOS capture, no fake: a file is saved (Screen Recording granted) or the permission toast shows. Ignored by default: `cargo test -p sharex-desktop --features e2e --test capture_kinds -- --ignored --nocapture`. Run here: GRANTED, a JPG was saved | not run | not run | not run | 2026-11-27 |
| the tray capture menu lists the monitors and has every capture row | F-CAP-03 FS-05-04 | `tray.menu` has `1. 320x200`, Window submenu, PrintScreen, Region and Last region rows (windows are the real desktop's) | pass | not run | not run | 2026-11-27 |

## capture-overlay  (Rust: apps/desktop/tests/e2e/capture_overlay.rs · card R5-18 · $TS: apps/desktop/e2e/capture-overlay.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

## common-dialogs  (Rust: apps/desktop/tests/e2e/common_dialogs.rs · card R5-16 · $TS: apps/desktop/e2e/common-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## common-windows  (Rust: apps/desktop/tests/e2e/common_windows.rs · card R5-16 · $TS: apps/desktop/e2e/common-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-backup  (Rust: apps/desktop/tests/e2e/cov_c_backup.rs · card R5-16 · $TS: apps/desktop/e2e/cov-c-backup.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-import-integrations  (Rust: apps/desktop/tests/e2e/cov_c_import_integrations.rs · card R9-14 · $TS: apps/desktop/e2e/cov-c-import-integrations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-onboarding  (Rust: apps/desktop/tests/e2e/cov_c_onboarding.rs · card R5-16 · $TS: apps/desktop/e2e/cov-c-onboarding.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-pipeline  (Rust: apps/desktop/tests/e2e/cov_c_pipeline.rs · card R5-19 · $TS: apps/desktop/e2e/cov-c-pipeline.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-service-cards  (Rust: apps/desktop/tests/e2e/cov_c_service_cards.rs · card R5-21 · $TS: apps/desktop/e2e/cov-c-service-cards.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-task-editors  (Rust: apps/desktop/tests/e2e/cov_c_task_editors.rs · card R5-21 · $TS: apps/desktop/e2e/cov-c-task-editors.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-c-toolbar  (Rust: apps/desktop/tests/e2e/cov_c_toolbar.rs · card R5-20 · $TS: apps/desktop/e2e/cov-c-toolbar.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| lists one row per job of the toolbar in a list | S-SHELL-10, F-UI-15 | The toolbar editor lists one row per job. Ignored: editor not built (R9-07) | not run | not run | not run | |
| shows drop to upload while something is dragged over the strip and hides it when the drag leaves | S-SHELL-09, F-UI-15 | "Drop to upload" shows during a drag and hides on leave. Ignored: toolbar not built (R9-07), no OS drag from the channel | not run | not run | not run | |
| the list shows the quick tasks the dialog offers the upload tasks and close closes the window | S-SHELL-13, F-PIPE-01 | The quick task list, the add dialog and Close. Ignored: editor not built (R9-07) | not run | not run | not run | |

## cov-d-dialogs  (Rust: apps/desktop/tests/e2e/cov_d_dialogs.rs · card R5-16 · $TS: apps/desktop/e2e/cov-d-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

## cov-d-main-window  (Rust: apps/desktop/tests/e2e/cov_d_main_window.rs · card R5-20 · $TS: apps/desktop/e2e/cov-d-main-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a running upload s tile has a progress bar that goes away when the task completes | S-SHELL-01, F-UI-01 | Progress bar while uploading, gone on completion. Ignored: needs capture fake (R5-10) and upload (R7-13) | not run | not run | not run | |
| a video file s tile has the play badge and its right click opens the task menu | S-SHELL-01, F-UI-01 | Play badge and tile menu. Ignored: needs a video task (R5-10) and the tile menu (R5-09 follow-up) | not run | not run | not run | |
| shows the title bar with the app name and with no tasks the configured hotkeys as tips | S-SHELL-01, F-UI-01 | Title "ShareX", empty state with its hint, no grid. PARTIAL: per-hotkey tip rows wait for default hotkeys (B-18) | pass | not run | not run | 2026-11-27 |

## cov-d-pin-options  (Rust: apps/desktop/tests/e2e/cov_d_pin_options.rs · card R6-07 · $TS: apps/desktop/e2e/cov-d-pin-options.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

## cov-d-toast-viewer  (Rust: apps/desktop/tests/e2e/cov_d_toast_viewer.rs · card R5-19 · $TS: apps/desktop/e2e/cov-d-toast-viewer.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-d-update  (Rust: apps/desktop/tests/e2e/cov_d_update.rs · card R9-14 · $TS: apps/desktop/e2e/cov-d-update.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-e-editor-canvas  (Rust: apps/desktop/tests/e2e/cov_e_editor_canvas.rs · card R6-07 · $TS: apps/desktop/e2e/cov-e-editor-canvas.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-e-editor-panels  (Rust: apps/desktop/tests/e2e/cov_e_editor_panels.rs · card R6-07 · $TS: apps/desktop/e2e/cov-e-editor-panels.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-e-navigation  (Rust: apps/desktop/tests/e2e/cov_e_navigation.rs · card R5-20 · $TS: apps/desktop/e2e/cov-e-navigation.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a submenu s flyout lists its items opening another row replaces it escape closes | S-SHELL-02, F-UI-08 | Capture flyout lists its items; another row replaces it; Escape closes | pass | not run | not run | 2026-11-27 |
| s shell 03 the tools grid has a cell per tool with its button clicking outside closes the grid | S-SHELL-03 | Tools grid cells with their buttons; an outside press closes it. PARTIAL: edit mode pending (R5-09 follow-up) | pass | not run | not run | 2026-11-27 |
| with capture open hovering tools closes it and opens the tools grid hovering a plain row closes the popup | S-SHELL-02, F-UI-08 | Hover switches popups (`ui.hoverId`); a plain row closes the popup | pass | not run | not run | 2026-11-27 |
| without an open popup hovering opens nothing the window blur closes an open popup | S-SHELL-02, F-UI-08 | Hover alone opens nothing; `ui.blur` closes an open popup | pass | not run | not run | 2026-11-27 |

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
| (not ported) | | | not ported | not ported | not ported | |

## editor-background  (Rust: apps/desktop/tests/e2e/editor_background.rs · card R6-07 · $TS: apps/desktop/e2e/editor-background.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## editor-canvas  (Rust: apps/desktop/tests/e2e/editor_canvas.rs · card R6-07 · $TS: apps/desktop/e2e/editor-canvas.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## editor-effects  (Rust: apps/desktop/tests/e2e/editor_effects.rs · card R6-07 · $TS: apps/desktop/e2e/editor-effects.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## editor-operations  (Rust: apps/desktop/tests/e2e/editor_operations.rs · card R6-07 · $TS: apps/desktop/e2e/editor-operations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## editor-pickers  (Rust: apps/desktop/tests/e2e/editor_pickers.rs · card R6-07 · $TS: apps/desktop/e2e/editor-pickers.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## editor-save-as  (Rust: apps/desktop/tests/e2e/editor_save_as.rs · card R6-07 · $TS: apps/desktop/e2e/editor-save-as.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## editor-start-and-dialogs  (Rust: apps/desktop/tests/e2e/editor_start_and_dialogs.rs · card R6-07 · $TS: apps/desktop/e2e/editor-start-and-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## editor-tool-matrix  (Rust: apps/desktop/tests/e2e/editor_tool_matrix.rs · card R6-07 · $TS: apps/desktop/e2e/editor-tool-matrix.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## editor-tools  (Rust: apps/desktop/tests/e2e/editor_tools.rs · card R6-07 · $TS: apps/desktop/e2e/editor-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## editor-window  (Rust: apps/desktop/tests/e2e/editor_window.rs · card R6-07 · $TS: apps/desktop/e2e/editor-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| reset() empties the clipboard and the logs | F-APP-01 | clipboard text and the toast, sound and shell logs are empty after a reset | not run | not run | not run | |
| starts each test from a reset app | F-APP-01 | the clipboard is empty at the start of the next test | not run | not run | not run | |
| reset() closes extra windows but keeps the main one | F-APP-01 | after a reset only the main window is left | not run | not run | not run | |
| records requests, answers from the script and resets | F-APP-01 | scripted route answers, unscripted falls back to 200 {}, reset forgets both | pass | not run | not run | 2026-11-27 |
| starts the app connects and resets between tests | F-APP-01 | Rust-only: `ui.inspect` finds `s-main-root`, engine lists more than 100 commands, reset keeps the app reachable | pass | not run | not run | 2026-11-27 |

## history-actions  (Rust: apps/desktop/tests/e2e/history_actions.rs · card R7-17 · $TS: apps/desktop/e2e/history-actions.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## history-append  (Rust: apps/desktop/tests/e2e/history_append.rs · card R7-17 · $TS: apps/desktop/e2e/history-append.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## history-image  (Rust: apps/desktop/tests/e2e/history_image.rs · card R7-17 · $TS: apps/desktop/e2e/history-image.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## history-no-os-thumbnails  (Rust: apps/desktop/tests/e2e/history_no_os_thumbnails.rs · card R7-17 · $TS: apps/desktop/e2e/history-no-os-thumbnails.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## history-window  (Rust: apps/desktop/tests/e2e/history_window.rs · card R7-17 · $TS: apps/desktop/e2e/history-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## host-impls  (Rust: apps/desktop/tests/e2e/host_impls.rs · card R9-14 · $TS: apps/desktop/e2e/host-impls.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## hotkeys-startup  (Rust: apps/desktop/tests/e2e/hotkeys_startup.rs · card R5-17 · $TS: apps/desktop/e2e/hotkeys-startup.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## idle-release  (Rust: apps/desktop/tests/e2e/idle_release.rs · card R5-16 · $TS: apps/desktop/e2e/idle-release.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## image-effects-operations  (Rust: apps/desktop/tests/e2e/image_effects_operations.rs · card R6-07 · $TS: apps/desktop/e2e/image-effects-operations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## image-effects-window  (Rust: apps/desktop/tests/e2e/image_effects_window.rs · card R6-07 · $TS: apps/desktop/e2e/image-effects-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## image-tools  (Rust: apps/desktop/tests/e2e/image_tools.rs · card R9-13 · $TS: apps/desktop/e2e/image-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## image-viewer  (Rust: apps/desktop/tests/e2e/image_viewer.rs · card R6-07 · $TS: apps/desktop/e2e/image-viewer.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## import-wizard  (Rust: apps/desktop/tests/e2e/import_wizard.rs · card R5-16 · $TS: apps/desktop/e2e/import-wizard.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## integration-cli  (Rust: apps/desktop/tests/e2e/integration_cli.rs · card R9-14 · $TS: apps/desktop/e2e/integration-cli.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## interaction-dialogs  (Rust: apps/desktop/tests/e2e/interaction_dialogs.rs · card R5-16 · $TS: apps/desktop/e2e/interaction-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## jobs  (Rust: apps/desktop/tests/e2e/jobs.rs · card R5-17 · $TS: apps/desktop/e2e/jobs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## log-file  (Rust: apps/desktop/tests/e2e/log_file.rs · card R5-16 · $TS: apps/desktop/e2e/log-file.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| the line of an uncaught exception is in the file while its window is still open | | | not run | not run | not run | |
| the lines the app logs at start up reach the monthly file by themselves | | | pass | not run | not run | 2026-11-27 |

## login-launch  (Rust: apps/desktop/tests/e2e/login_launch.rs · card R5-16 · $TS: apps/desktop/e2e/login-launch.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## main-window  (Rust: apps/desktop/tests/e2e/main_window.rs · card R5-20 · $TS: apps/desktop/e2e/main-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a capture appears as a tile double click the context menu and shortcuts act on its file | F-UI-01 | Tile appears and acts. Ignored: needs capture fake (R5-10) and tile menu (R5-09 follow-up) | not run | not run | not run | |
| opens with the navigation the hotkey tips and no tiles | F-UI-01 | Nav order capture…destinations, hint text, empty state, no tiles. PARTIAL: hotkey tip rows wait for B-18 | pass | not run | not run | 2026-11-27 |
| the capture submenu offers the cursor toggle and the delay radios choosing a delay is saved and marked | F-UI-08 | Cursor toggle and delay radios saved and marked. Ignored: radios not driven yet (R5-09 follow-up) | not run | not run | not run | |

## ocr  (Rust: apps/desktop/tests/e2e/ocr.rs · card R9-13 · $TS: apps/desktop/e2e/ocr.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## ocr-packs  (Rust: apps/desktop/tests/e2e/ocr_packs.rs · card R9-13 · $TS: apps/desktop/e2e/ocr-packs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## onboarding  (Rust: apps/desktop/tests/e2e/onboarding.rs · card R5-16 · $TS: apps/desktop/e2e/onboarding.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## overlay-crash-recovery  (Rust: apps/desktop/tests/e2e/overlay_crash_recovery.rs · card R5-16 · $TS: apps/desktop/e2e/overlay-crash-recovery.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## overlay-lazy-annotation  (Rust: apps/desktop/tests/e2e/overlay_lazy_annotation.rs · card R5-18 · $TS: apps/desktop/e2e/overlay-lazy-annotation.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## permission-toast  (Rust: apps/desktop/tests/e2e/permission_toast.rs · card R5-16 · $TS: apps/desktop/e2e/permission-toast.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## picture-size  (Rust: apps/desktop/tests/e2e/picture_size.rs · card R5-19 · $TS: apps/desktop/e2e/picture-size.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## pin-to-screen  (Rust: apps/desktop/tests/e2e/pin_to_screen.rs · card R6-07 · $TS: apps/desktop/e2e/pin-to-screen.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## pipeline-capture-flags  (Rust: apps/desktop/tests/e2e/pipeline_capture_flags.rs · card R5-19 · $TS: apps/desktop/e2e/pipeline-capture-flags.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## pipeline-dialogs  (Rust: apps/desktop/tests/e2e/pipeline_dialogs.rs · card R5-19 · $TS: apps/desktop/e2e/pipeline-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## pipeline-windows  (Rust: apps/desktop/tests/e2e/pipeline_windows.rs · card R5-12 · $TS: none, Rust-only cases for the toast window and the pipeline dialogs)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a notification opens the toast window which repaints until it closes | F-TASK-10, S-SHELL-08, S-COM-10 | `notifications.show` opens the toast viewport (the app stays busy while it counts down); closing it lets the app settle | pass | not run | not run | 2026-11-27 |
| no pipeline dialog is open while no task waits | S-SHELL-12, F-PIPE-01, S-PIPE-01, S-PIPE-04 | An idle app has no dialog open and settles | pass | not run | not run | 2026-11-27 |
| the toast window shows the title and the text of the notification | S-SHELL-08 | Ignored: the bridge records one tree for all immediate viewports | not run | not run | not run | |
| a waiting quick task question opens the menu and continue answers it | S-SHELL-12, F-PIPE-01, FS-06-09 | Ignored: nothing asks the quick task question yet; display fake is R5-13 | not run | not run | not run | |

## pipeline-flows  (Rust: apps/desktop/tests/e2e/pipeline_flows.rs · card R5-19 · $TS: apps/desktop/e2e/pipeline-flows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

## settings-appearance  (Rust: apps/desktop/tests/e2e/settings_appearance.rs · card R5-21 · $TS: apps/desktop/e2e/settings-appearance.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## settings-application  (Rust: apps/desktop/tests/e2e/settings_application.rs · card R5-21 · $TS: apps/desktop/e2e/settings-application.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## settings-application-sweep  (Rust: apps/desktop/tests/e2e/settings_application_sweep.rs · card R5-21 · $TS: apps/desktop/e2e/settings-application-sweep.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## settings-fanout  (Rust: apps/desktop/tests/e2e/settings_fanout.rs · card R5-21 · $TS: apps/desktop/e2e/settings-fanout.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## settings-hotkeys  (Rust: apps/desktop/tests/e2e/settings_hotkeys.rs · card R5-17 · $TS: apps/desktop/e2e/settings-hotkeys.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## settings-lifecycle  (Rust: apps/desktop/tests/e2e/settings_lifecycle.rs · card R5-16 · $TS: apps/desktop/e2e/settings-lifecycle.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## settings-secrets  (Rust: apps/desktop/tests/e2e/settings_secrets.rs · card R5-16 · $TS: apps/desktop/e2e/settings-secrets.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## settings-task  (Rust: apps/desktop/tests/e2e/settings_task.rs · card R5-21 · $TS: apps/desktop/e2e/settings-task.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## settings-task-sweep  (Rust: apps/desktop/tests/e2e/settings_task_sweep.rs · card R5-21 · $TS: apps/desktop/e2e/settings-task-sweep.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## settings-workflows  (Rust: apps/desktop/tests/e2e/settings_workflows.rs · card R5-17 · $TS: apps/desktop/e2e/settings-workflows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## shell-app-windows  (Rust: apps/desktop/tests/e2e/shell_app_windows.rs · card R5-20 · $TS: apps/desktop/e2e/shell-app-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| s new 02 o1 s new 02 c01 s new 02 p1 permission ffmpeg and hotkey rows open system settings opens the pane | S-NEW-02, F-NEW-02 | Permission rows and the Open System Settings URL (macOS). Ignored: checklist page not built (R5-15) | not run | not run | not run | |
| s shell 06 a1 every link is a named button reachable with tab | S-SHELL-06 | Links are named buttons reachable by Tab. Ignored: About not built (R5-15) | not run | not run | not run | |
| s shell 06 c02 s shell 06 c04 team and links sections each link goes to its page | S-SHELL-06 | Skipped in `$TS` too. Ignored: About not built (R5-15) | not run | not run | not run | |
| s shell 06 c03 the update panel ends in one of the designed states with its text | S-SHELL-06 | Update panel final state. Ignored: About not built (R5-15) | not run | not run | not run | |
| s shell 06 o1 s shell 06 w1 s shell 06 c01 opens from the navigation 920 540 min 650 500 brand panel with version and copyright | S-SHELL-06 | Opens at 920×540 (min 650×500) with brand panel. Ignored: About not built (R5-15) | not run | not run | not run | |
| s shell 07 a1 esc on the confirmation cancels without uploading | S-SHELL-07 | Esc cancels the upload confirmation. Ignored: debug log not built (R5-15) | not run | not run | not run | |
| s shell 07 c01 s shell 07 c02 loaded components appends the runtime versions copy all puts the whole log on the clipboard | S-SHELL-07 | Versions appended; Copy all fills the clipboard. Ignored: debug log (R5-15) and clipboard fake not built | not run | not run | not run | |
| s shell 07 c03 s shell 07 c06 open log file opens the log the startup path link reveals the app | S-SHELL-07 | Open log file and Startup path link. Ignored: debug log (R5-15) and opener fake not built | not run | not run | not run | |
| s shell 07 c04 s shell 07 c07 upload log asks first upload sends the log as a text task | S-SHELL-07 | Confirmation, then a text upload. Ignored: debug log (R5-15) and text upload (R7-13) | not run | not run | not run | |
| s shell 07 o1 s shell 07 w1 s shell 07 c05 opens from debug show debug log 850 600 min 600 420 new lines arrive live | S-SHELL-07 | Opens at 850×600 (min 600×420), live lines. Ignored: debug log not built (R5-15) | not run | not run | not run | |

## shell-main-window  (Rust: apps/desktop/tests/e2e/shell_main_window.rs · card R5-20 · $TS: apps/desktop/e2e/shell-main-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| f app 20 fs 19 11 s shell 01 w1 closing hides to the tray the first time with the toast | F-APP-20, FS-19-11, S-SHELL-01 | Close hides to tray, first-time toast. Ignored: native window state and toast log not observable (R5-09 follow-up, R5-12) | not run | not run | not run | |
| fs 19 02 fs 19 10 s shell 03 o1 s shell 03 c01 tools opens the grid by category edit mode hides a tool and finish editing keeps it hidden | FS-19-02, FS-19-10, S-SHELL-03 | Edit mode hides a tool. Ignored: Tools edit mode missing (R5-09 follow-up); the grid itself is in cov-e-navigation | not run | not run | not run | |
| fs 19 02 s shell 02 c02 s shell 01 c04 with uploads disabled the upload entry is disabled not removed | FS-19-02, S-SHELL-02 | Upload entry disabled. Ignored: no DisableUpload in the menu data (R5-09 follow-up) | not run | not run | not run | |
| fs 19 09 upload disabled gates upload after upload tasks destinations destination settings and custom uploader settings the rest stays enabled | FS-19-09 | Upload-related entries gated. Ignored: no DisableUpload in the menu data (R5-09 follow-up) | not run | not run | not run | |
| s shell 01 c01 the theme toggle switches the theme the pin toggles always on top on the native window | S-SHELL-01 | Theme and pin. Ignored: BUG found: theme toggle's settings.set never reaches appearance (fixed dark theme); pin state not observable (R5-09 follow-up) | not run | not run | not run | |
| s shell 01 c05 c11 s shell 01 k01 tiles have title picture and selection ctrl and shift click select | S-SHELL-01 | Tiles and selection. Ignored: needs capture fake (R5-10) and thumbnails (R5-09 follow-up) | not run | not run | not run | |
| s shell 01 c12 s shell 01 s05 s shell 01 m25 dropping one image tile on another s vertical zone combines both into a new task | S-SHELL-01 | Tile drop combines. Ignored: needs capture fake (R5-10) and combine pipeline (R5-09 follow-up) | not run | not run | not run | |
| s shell 01 c13 s shell 01 s01 the empty state lists the configured hotkeys with their status | S-SHELL-01 | Hotkey rows with status. Ignored: default hotkeys not registered (B-18); the empty state itself is in main-window | not run | not run | not run | |
| s shell 01 c14 s shell 01 s04 dragging files over the window shows the drop overlay | S-SHELL-01 | Drop overlay while dragging. Ignored: channel cannot start an OS drag-enter (R5-07 follow-up) | not run | not run | not run | |
| s shell 01 k02 k15 enter copy and command shortcuts act on the selection | S-SHELL-01 | Shortcuts on the selection. Ignored: needs capture fake (R5-10), clipboard and opener fakes | not run | not run | not run | |
| s shell 01 m01 m28 the context menu of an image file lists the applicable entries in order the background menu clears | S-SHELL-01 | Tile menu order. Ignored: needs capture fake (R5-10) and thumbnails (R5-09 follow-up) | not run | not run | not run | |
| s shell 01 m29 dragging a tile starts an os file drag of its file | S-SHELL-01 | OS file drag. Ignored: needs capture fake (R5-10) and an OS drag observation | not run | not run | not run | |
| s shell 01 o1 s shell 01 w1 opens 900 720 at least 760 wide resizable titled sharex | S-SHELL-01 | Title "ShareX", content ≈892×712 (900×720 window). PARTIAL: the native min width 760 and resizability are not observable | pass | not run | not run | 2026-11-27 |
| s shell 02 c07 an after capture checkbox is saved to the default task settings | S-SHELL-02 | Checkbox saved. Ignored: no intent writing default task settings (R5-09 follow-up) | not run | not run | not run | |
| s shell 02 c16 s shell 02 c18 history opens s hist 01 about opens s shell 06 | S-SHELL-02 | History and About windows open. Ignored: windows not registered (R7-14, R5-15) | not run | not run | not run | |
| s shell 02 o1 s shell 02 c01 c18 the navigation lists every entry submenus open with their items | S-SHELL-02 | Entries in order, entry ids, Capture items, Debug submenu opens (entries enabled: capabilities fix) | pass | not run | not run | 2026-11-27 |

## shell-quick-windows  (Rust: apps/desktop/tests/e2e/shell_quick_windows.rs · card R5-20 · $TS: apps/desktop/e2e/shell-quick-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| c01 c02 a click on a button runs its job the separator entry draws a divider | S-SHELL-09 | Button runs its job; divider. Ignored: toolbar not built (R9-07) | not run | not run | not run | |
| c01 text dropped on the window is uploaded as text | S-SHELL-11 | BLOCKED: waits for R7-13 (drop window) | not run | not run | not run | |
| c02 an empty drop uploads nothing | S-SHELL-11 | BLOCKED: waits for R7-13 (drop window) | not run | not run | not run | |
| c02 c03 c04 c05 c06 add creates a named item move reorders remove deletes reset restores the defaults | S-SHELL-13 | Item add/move/remove/reset. Ignored: editor not built (R9-07) | not run | not run | not run | |
| c02 move down reorders and saves the list at once the strip follows | S-SHELL-10 | Move down saves at once. Ignored: toolbar editor not built (R9-07) | not run | not run | not run | |
| c03 c04 add offers every job in a menu and inserts the chosen one after the selection remove and delete take rows out | S-SHELL-10 | Add menu, insert, remove, delete. Ignored: toolbar editor not built (R9-07) | not run | not run | not run | |
| c03 the context menu has the lock stay on top run at start up edit and close entries | S-SHELL-09 | Context menu entries. Ignored: toolbar not built (R9-07) | not run | not run | not run | |
| c05 close closes the editor window | S-SHELL-10 | Close closes the editor. Ignored: toolbar editor not built (R9-07) | not run | not run | not run | |
| c07 the item dialog s cancel adds nothing | S-SHELL-13 | Cancel adds nothing. Ignored: editor not built (R9-07) | not run | not run | not run | |
| o1 c01 c02 lists the presets as buttons plus continue and cancel continue keeps the configured flags | S-SHELL-12 | Preset buttons, Continue, Cancel. Ignored: quick task menu not built (R5-12) | not run | not run | not run | |
| o1 c01 c06 lists the quick tasks reset asks first and cancel keeps the list | S-SHELL-13 | Reset asks first. Ignored: editor not built (R9-07) | not run | not run | not run | |
| o1 c01 lists one row per entry move up and move down are enabled only where they can act | S-SHELL-10 | Row per entry, move buttons enabled where they can act. Ignored: toolbar editor not built (R9-07) | not run | not run | not run | |

## shell-toast  (Rust: apps/desktop/tests/e2e/shell_toast.rs · card R5-19 · $TS: apps/desktop/e2e/shell-toast.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| f ui 06 s shell 04 m05 s shell 04 m07 a checkbox and a destination radio change the default task settings | F-UI-06, S-SHELL-04 | Tray checkbox/radio saved. Ignored: no intent writing default task settings (R5-09 follow-up) | not run | not run | not run | |
| f ui 12 fs 19 08 f task 09 fs 07 06 s shell 04 c01 s shell 04 s02 the icon shows with tooltip sharex the white variant follows the setting progress shows while a task runs | F-UI-12, S-SHELL-04 | Tray icon state. Ignored: no tray-state observation method (R5-09 follow-up) | not run | not run | not run | |
| f ui 13 s shell 04 c02 left click runs trayleftclickaction middle click traymiddleclickaction | F-UI-13, S-SHELL-04 | Click actions. Ignored: no middle click, TrayLeftClickAction unread (R5-09 follow-up) | not run | not run | not run | |
| f ui 14 f ui 02 f ui 03 f ui 06 f hk 11 s shell 04 o1 s shell 04 n1 s shell 04 m01 m21 the tray menu lists every entry of the design in order | F-UI-14, S-SHELL-04 | Top-level order and the Capture/delay/Upload/Tools submenus via `tray.menu`. PARTIAL: no Recent items, no separators, wording differs, no monitor names | pass | not run | not run | 2026-11-27 |
| fs 19 02 s shell 04 s01 with uploads disabled the upload entries are disabled not removed | FS-19-02, S-SHELL-04 | Upload rows disabled. Ignored: no DisableUpload in the menu data (R5-09 follow-up) | not run | not run | not run | |
| s new 05 c01 a dock icon click activate shows the hidden main window | S-NEW-05 | Activate shows the window. Ignored: channel cannot send an activate event (R5-09 follow-up) | not run | not run | not run | |
| s new 05 m01 s new 05 m07 about sharex opens the about window help items open the web pages | S-NEW-05 | macOS app menu About/Help. Ignored: menu model not installed on NSMenu (R5-09 follow-up), About R5-15 | not run | not run | not run | |
| s new 05 m08 the dock menu offers the quick commands open history opens the history window | S-NEW-05 | Dock menu. Ignored: model only, not installed on the Dock (R5-09 follow-up) | not run | not run | not run | |
| s new 05 o1 s new 05 m01 m07 s new 05 n1 the menu bar has sharex file edit capture tools window and help | S-NEW-05 | macOS menu bar. Ignored: model only, not installed on the NSMenu (R5-09 follow-up) | not run | not run | not run | |
| s shell 04 m08 m16 s shell 04 m19 s shell 04 m20 commands open their windows the folder and the toolbar | S-SHELL-04 | Tray commands open windows. Ignored: windows not registered (R5-13, R5-14, R7-14, R9-07) | not run | not run | not run | |
| s shell 04 m11 s shell 04 s03 disable hotkeys turns into enable hotkeys and back | S-SHELL-04 | Label toggles. Ignored: no intent, tray not rebuilt on hotkey state change (B-18) | not run | not run | not run | |
| s shell 04 m18 recent items lists the last task with copy and open | S-SHELL-04 | Recent items. Ignored: no Recent items entry, no task (R5-10, R5-09 follow-up) | not run | not run | not run | |
| s shell 04 m21 show sharex keeps the main window reachable | S-SHELL-04 | ADDITION (not a `$TS` case wording): `tray.pick show-sharex` keeps the main window drawn; tests the `tray.pick` hook | pass | not run | not run | 2026-11-27 |
| s shell 04 p1 showtray off removes the icon the main window stays reachable | S-SHELL-04 | Icon removed. Ignored: no tray visibility observation (R5-09 follow-up) | not run | not run | not run | |

## smoke  (Rust: apps/desktop/tests/e2e/smoke.rs · card R5-16 · $TS: apps/desktop/e2e/smoke.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| a drag on the overlay saves exactly the selected rectangle and the rectangle is remembered | | | not run | not run | not run | |
| escape cancels the capture no task no file | | | not run | not run | not run | |
| pressing a registered accelerator runs its workflow | | | not run | not run | not run | |
| printscreen on one display saves the exact pixels of the fixture | | | not run | not run | not run | |
| starts with an empty personal folder and shows the main window | | | pass | not run | not run | 2026-11-27 |
| two displays with different scale factors are stitched into one virtual screen | | | not run | not run | not run | |

## startup-features  (Rust: apps/desktop/tests/e2e/startup_features.rs · card R5-16 · $TS: apps/desktop/e2e/startup-features.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## system-tools  (Rust: apps/desktop/tests/e2e/system_tools.rs · card R9-13 · $TS: apps/desktop/e2e/system-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## task-actions  (Rust: apps/desktop/tests/e2e/task_actions.rs · card R5-19 · $TS: apps/desktop/e2e/task-actions.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## task-completion  (Rust: apps/desktop/tests/e2e/task_completion.rs · card R5-19 · $TS: apps/desktop/e2e/task-completion.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## task-drop-remove  (Rust: apps/desktop/tests/e2e/task_drop_remove.rs · card R5-19 · $TS: apps/desktop/e2e/task-drop-remove.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## task-grid-pictures  (Rust: apps/desktop/tests/e2e/task_grid_pictures.rs · card R5-19 · $TS: apps/desktop/e2e/task-grid-pictures.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## task-tiles  (Rust: apps/desktop/tests/e2e/task_tiles.rs · card R5-19 · $TS: apps/desktop/e2e/task-tiles.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## task-toast-actions  (Rust: apps/desktop/tests/e2e/task_toast_actions.rs · card R5-19 · $TS: apps/desktop/e2e/task-toast-actions.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

## visual-capture  (Rust: apps/desktop/tests/e2e/visual_capture.rs · card R5-18 · $TS: apps/desktop/e2e/visual-capture.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## visual-common  (Rust: apps/desktop/tests/e2e/visual_common.rs · card R5-16 · $TS: apps/desktop/e2e/visual-common.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## visual-destinations  (Rust: apps/desktop/tests/e2e/visual_destinations.rs · card R7-16 · $TS: apps/desktop/e2e/visual-destinations.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## visual-editor  (Rust: apps/desktop/tests/e2e/visual_editor.rs · card R6-07 · $TS: apps/desktop/e2e/visual-editor.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## visual-history  (Rust: apps/desktop/tests/e2e/visual_history.rs · card R7-17 · $TS: apps/desktop/e2e/visual-history.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## visual-pipeline  (Rust: apps/desktop/tests/e2e/visual_pipeline.rs · card R5-19 · $TS: apps/desktop/e2e/visual-pipeline.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## visual-settings  (Rust: apps/desktop/tests/e2e/visual_settings.rs · card R5-21 · $TS: apps/desktop/e2e/visual-settings.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## visual-shell  (Rust: apps/desktop/tests/e2e/visual_shell.rs · card R5-20 · $TS: apps/desktop/e2e/visual-shell.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| s shell 01 main window with its hotkey empty state | D20, S-SHELL-01 | Screenshot equals the dark baseline (light waits for theme follow-setting) | pass | not run | not run | 2026-11-27 |
| s shell 01a main window with thumbnails | D20, S-SHELL-01a | Ignored: needs capture fake (R5-10) | not run | not run | not run | |
| s shell 02 navigation rail | D20, S-SHELL-02 | Screenshot equals the dark baseline | pass | not run | not run | 2026-11-27 |
| s shell 03 tools flyout | D20, S-SHELL-03 | Screenshot with the Tools grid open equals the dark baseline | pass | not run | not run | 2026-11-27 |
| s shell 05 start screen | D20, S-SHELL-05 | Ignored: start screen not built (R5-15) | not run | not run | not run | |
| s shell 06 about | D20, S-SHELL-06 | Ignored: About not built (R5-15) | not run | not run | not run | |
| s shell 07 debug log | D20, S-SHELL-07 | Ignored: debug log not built (R5-15) | not run | not run | not run | |
| s shell 08 s com 10 toast notification | D20, S-SHELL-08, S-COM-10 | Ignored: toast window not built (R5-12) | not run | not run | not run | |
| s shell 09 actions toolbar | D20, S-SHELL-09 | Ignored: toolbar not built (R9-07) | not run | not run | not run | |
| s shell 10 actions toolbar editor | D20, S-SHELL-10 | Ignored: toolbar editor not built (R9-07) | not run | not run | not run | |
| s shell 11 drop window | D20, S-SHELL-11 | BLOCKED: waits for R7-13 (drop window) | not run | not run | not run | |
| s shell 12 quick task menu | D20, S-SHELL-12 | Ignored: quick task menu not built (R5-12) | not run | not run | not run | |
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
| (not ported) | | | not ported | not ported | not ported | |

## w3-int-integration  (Rust: apps/desktop/tests/e2e/w3_int_integration.rs · card R9-14 · $TS: apps/desktop/e2e/w3-int-integration.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-int-launch  (Rust: apps/desktop/tests/e2e/w3_int_launch.rs · card R5-16 · $TS: apps/desktop/e2e/w3-int-launch.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-int-settings  (Rust: apps/desktop/tests/e2e/w3_int_settings.rs · card R5-21 · $TS: apps/desktop/e2e/w3-int-settings.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-mac-frozen-tools  (Rust: apps/desktop/tests/e2e/w3_mac_frozen_tools.rs · card R9-13 · $TS: apps/desktop/e2e/w3-mac-frozen-tools.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-mac-integration  (Rust: apps/desktop/tests/e2e/w3_mac_integration.rs · card R9-14 · $TS: apps/desktop/e2e/w3-mac-integration.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-mac-jobs  (Rust: apps/desktop/tests/e2e/w3_mac_jobs.rs · card R5-17 · $TS: apps/desktop/e2e/w3-mac-jobs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## w3-mac-permissions  (Rust: apps/desktop/tests/e2e/w3_mac_permissions.rs · card R5-16 · $TS: apps/desktop/e2e/w3-mac-permissions.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

## Leak fix: the app ends with its launcher  (Rust: apps/desktop/tests/control.rs `the_app_ends_when_its_launcher_exits_without_closing_it` + unit `orphan_watch_fires_when_the_parent_changes`)

`Session` passes `SHAREX_E2E_PARENT_PID`; the app polls its parent every 500 ms and exits when it changes. macOS: pass (red without the env var). Windows: not implemented (unix only), NOT VERIFIED.
