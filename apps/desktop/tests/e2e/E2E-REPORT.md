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
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

## cov-d-dialogs  (Rust: apps/desktop/tests/e2e/cov_d_dialogs.rs · card R5-16 · $TS: apps/desktop/e2e/cov-d-dialogs.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## cov-d-empty-states  (Rust: apps/desktop/tests/e2e/cov_d_empty_states.rs · card R5-20 · $TS: apps/desktop/e2e/cov-d-empty-states.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

## shell-main-window  (Rust: apps/desktop/tests/e2e/shell_main_window.rs · card R5-20 · $TS: apps/desktop/e2e/shell-main-window.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## shell-quick-windows  (Rust: apps/desktop/tests/e2e/shell_quick_windows.rs · card R5-20 · $TS: apps/desktop/e2e/shell-quick-windows.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## shell-toast  (Rust: apps/desktop/tests/e2e/shell_toast.rs · card R5-19 · $TS: apps/desktop/e2e/shell-toast.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## shell-toolbar-drop  (Rust: apps/desktop/tests/e2e/shell_toolbar_drop.rs · card R5-20 · $TS: apps/desktop/e2e/shell-toolbar-drop.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

## shell-tray-menu  (Rust: apps/desktop/tests/e2e/shell_tray_menu.rs · card R5-20 · $TS: apps/desktop/e2e/shell-tray-menu.test.ts)

| Test | Ids | Expectation | macOS | Windows | Linux | Last run |
|---|---|---|---|---|---|---|
| (not ported) | | | not ported | not ported | not ported | |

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
| (not ported) | | | not ported | not ported | not ported | |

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
