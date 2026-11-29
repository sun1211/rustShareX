# 03 · Tests: unit, E2E and visual

Back to [README](README.md). Measured on `rust_migrate` @ `7f71eb2b`, 2026-11-29.

## 1. Totals

| Kind | `$TS` | Rust | Command |
|---|---|---|---|
| Unit / integration | 407 `*.test.ts(x)` files (the plan counts 3,675 cases) | ≈ 4,150 `#[test]` functions outside E2E; 44 of 788 ids have no unit test | `cargo xtask trace` |
| E2E | 182 files, ≈ 1,016 cases (`test(`/`it(` in `apps/desktop/e2e/*.test.ts`) | 118 files: **≈ 326 tests that run**, 320 `#[ignore]`d, of which **308 are `panic!("not ported yet")` stubs** | scan of `apps/desktop/tests/e2e/*.rs` |
| Visual | 286 macOS baselines on 111 screens | 21 baselines on 19 screens, generated from the Rust app | `apps/desktop/tests/e2e/visual` |
| Can the suite run today? | yes | **no**: the `sharex-desktop` test build fails to compile (`apps/desktop/src/toolbar_host.rs:306-310`, missing `use` of `AfterCaptureTasks`/`AfterUploadTasks`), so `cargo test --workspace` stops with exit 101 and no test runs | `cargo test --workspace --no-fail-fast` |

## 2. The coverage numbers are inflated

`xtask trace` reads `/// Covers: [ID]` tags from the source and never looks at `#[ignore]` or the test body
(`xtask/src/trace/tags.rs`). So a stub such as

```rust
/// Covers: [FS-01-04][F-APP-02] -silent starts hidden with tray and hotkeys; a second launch forwards and quits
#[test]
#[ignore = "needs the tray and window state fakes, …"]
fn silent_starts_hidden_with_tray_and_hotkeys_a_second_launch_forwards_and_quits() {
    panic!("not ported yet: see the ignore reason");
}
```

counts as E2E coverage for both ids. **190 ids are "covered" only by such stubs.** Real E2E coverage is about 311 of
788 ids (≈ 40 %), not the 455 trace implies (58 %).

What to do: make `trace` ignore `#[ignore]`d tests (or report them as a separate column), delete the 308 stubs, and keep
the list of missing cases in `apps/desktop/tests/e2e/E2E-REPORT.md`, where it already is.

## 3. `$TS` E2E files with no Rust file

87 `$TS` files have no Rust file at the path `E2E-REPORT.md` gives them. A few of their cases are partly covered by
Rust files with other names: `history_windows.rs` (4 tests), `recording_setup.rs` (4), `tools_system_windows.rs` (5),
`capture_hotkey.rs` (1), `settings_window.rs` (7), `pin_to_screen_cases.rs` (7), `image_viewer_cases.rs` (5).

| Card | `$TS` files with no Rust file (cases) | Files | Cases |
|---|---|---|---|
| R5-18 | `capture-effect-presets` (3), `capture-flags` (5), `capture-warmup` (1), `capture-windows` (7), `overlay-lazy-annotation` (3), `region-capture-annotate` (3), `w3-int-capture` (2), `w3-tools-b-capture` (2) | 8 | 26 |
| R6-07 | `editor-window-fit` (1) | 1 | 1 |
| R7-16 | `cov-c-custom-uploader` (4), `cov-c-destination-editors` (4), `cov-d-response` (1), `custom-uploader` (16), `destination-account-files` (1), `destination-cloud-files` (1), `destination-file-hosts` (1), `destination-hosted-files` (1), `destination-image-hosts` (1), `destination-sharing` (8), `destination-shorteners` (1), `destination-text-hosts` (1), `destinations` (18), `upload-after-flags` (8), `upload-entries` (13), `upload-entry-windows` (11), `visual-destinations` (9) | 17 | 99 |
| R7-17 | `cov-b-remote-storage` (1), `cov-d-history` (3), `history-actions` (18), `history-append` (3), `history-image` (9), `history-no-os-thumbnails` (1), `history-window` (8), `visual-history` (2), `watch-folders` (5), `watch-folders-settings` (2), `watch-folders-timing` (4) | 11 | 56 |
| R8-09 | `cov-b-recorder` (1), `cov-c-ffmpeg-options` (11), `ffmpeg-missing` (3), `recorder-setup` (2), `recording` (7), `recording-options` (17), `w3-tools-b-ffmpeg-download` (2) | 7 | 43 |
| R8-10 | `auto-capture-timing` (3), `capture-scrolling` (6), `cov-b-auto-capture` (1), `cov-b-gif-maker` (2), `cov-b-gif-trimmer` (5), `cov-b-scrolling` (1), `cov-b-video-converter` (3), `cov-b-video-player` (1), `cov-b-video-thumbnailer` (3), `cov-b-video-trimmer` (4), `tools-video` (8), `w3-tools-a-video` (8), `w3-tools-b-video` (10) | 13 | 55 |
| R9-13 | `cov-a-analyze` (3), `cov-a-color-picker` (6), `cov-a-data-tools` (9), `cov-a-image-tools` (5), `cov-a-system-tools` (10), `cov-d-print` (3), `image-tools` (9), `ocr` (1), `system-tools` (9), `tool-windows` (7), `tools-background-remover` (3), `tools-data` (9), `tools-scenarios` (3), `visual-tools` (27), `visual-w3-tools-b` (3), `w3-mac-frozen-tools` (2), `w3-tools-a-analyze-indexer` (5), `w3-tools-a-image-tools` (9), `w3-tools-a-ocr-color-metadata` (5), `w3-tools-b-actions` (4), `w3-tools-b-ruler` (2), `w3-tools-b-window-tools` (5) | 22 | 139 |
| R9-14 | `cov-c-import-integrations` (3), `cov-d-update` (3), `host-impls` (1), `integration-cli` (6), `update-flow` (8), `update-real-updater` (1), `w3-int-integration` (7), `w3-mac-integration` (2) | 8 | 31 |
| | **Total** | **87** | **450** |

## 4. Ported files that are mostly stubs

Rust files that exist but where the `$TS` cases are still `panic!` stubs. Counts are per Rust file; a Rust file that
ports several `$TS` files is listed once per `$TS` file.

| `$TS` file | Rust file | Card | `$TS` cases | Rust real | Rust stubs |
|---|---|---|---|---|---|
| `pipeline-dialogs.test.ts` | `pipeline_dialogs.rs` | R5-19 | 25 | 4 | 20 |
| `task-toast-actions.test.ts` | `task_toast_actions.rs` | R5-19 | 17 | 0 | 17 |
| `shell-main-window.test.ts` | `shell_main_window.rs` | R5-20 | 16 | 2 | 14 |
| `shell-tray-menu.test.ts` | `shell_tray_menu.rs` | R5-20 | 13 | 2 | 12 |
| `common-windows.test.ts` | `common_windows.rs` | R5-16 | 11 | 0 | 11 |
| `task-completion.test.ts` | `task_completion.rs` | R5-19 | 11 | 0 | 11 |
| `cov-d-dialogs.test.ts` | `cov_d_dialogs.rs` | R5-16 | 10 | 0 | 10 |
| `visual-common.test.ts` | `visual_common.rs` | R5-16 | 10 | 0 | 10 |
| `visual-pipeline.test.ts` | `visual_pipeline.rs` | R5-19 | 10 | 0 | 10 |
| `visual-shell.test.ts` | `visual_shell.rs` | R5-20 | 13 | 3 | 10 |
| `app-lifecycle.test.ts` | `app_lifecycle.rs` | R5-16 | 12 | 4 | 9 |
| `cov-c-service-cards.test.ts` | `cov_c_service_cards.rs` | R5-21 | 9 | 0 | 9 |
| `cov-d-empty-states.test.ts` | `cov_d_empty_states.rs` | R5-20 | 9 | 0 | 9 |
| `task-actions.test.ts` | `task_actions.rs` | R5-19 | 9 | 0 | 9 |
| `visual-settings.test.ts` | `visual_settings.rs` | R5-21 | 9 | 0 | 9 |
| `pipeline-flows.test.ts` | `pipeline_flows.rs` | R5-19 | 8 | 0 | 8 |
| `pipeline-capture-flags.test.ts` | `pipeline_capture_flags.rs` | R5-19 | 22 | 16 | 6 |
| `settings-lifecycle.test.ts` | `settings_lifecycle.rs` | R5-16 | 12 | 6 | 6 |
| `cov-c-onboarding.test.ts` | `cov_c_onboarding.rs` | R5-16 | 5 | 0 | 5 |
| `idle-release.test.ts` | `idle_release.rs` | R5-16 | 5 | 0 | 5 |
| `smoke.test.ts` | `smoke.rs` | R5-16 | 6 | 1 | 5 |
| `cov-c-pipeline.test.ts` | `cov_c_pipeline.rs` | R5-19 | 4 | 0 | 4 |
| `hotkeys-startup.test.ts` | `hotkeys_startup.rs` | R5-17 | 5 | 1 | 4 |
| `interaction-dialogs.test.ts` | `interaction_dialogs.rs` | R5-16 | 4 | 0 | 4 |
| `runtime-settings.test.ts` | `runtime_settings.rs` | R5-21 | 4 | 0 | 4 |
| `settings-hotkeys.test.ts` | `settings_hotkeys.rs` | R5-17 | 12 | 8 | 4 |
| `settings-task-sweep.test.ts` | `settings_task_sweep.rs` | R5-21 | 5 | 1 | 4 |
| `shell-quick-windows.test.ts` | `shell_quick_windows.rs` | R5-20 | 12 | 8 | 4 |
| `shell-toolbar-drop.test.ts` | `shell_toolbar_drop.rs` | R5-20 | 4 | 0 | 4 |
| `cov-c-backup.test.ts` | `cov_c_backup.rs` | R5-16 | 3 | 0 | 3 |
| `cov-c-task-editors.test.ts` | `cov_c_task_editors.rs` | R5-21 | 6 | 3 | 3 |
| `cov-c-toolbar.test.ts` | `cov_c_toolbar.rs` | R5-20 | 3 | 0 | 3 |
| `import-wizard.test.ts` | `import_wizard.rs` | R5-16 | 3 | 0 | 3 |
| `login-launch.test.ts` | `login_launch.rs` | R5-16 | 3 | 0 | 3 |
| `onboarding.test.ts` | `onboarding.rs` | R5-16 | 3 | 0 | 3 |
| `permission-toast.test.ts` | `permission_toast.rs` | R5-16 | 3 | 0 | 3 |
| `shell-toast.test.ts` | `shell_toast.rs` | R5-19 | 4 | 1 | 3 |
| `task-drop-remove.test.ts` | `task_drop_remove.rs` | R5-19 | 3 | 0 | 3 |
| `task-tiles.test.ts` | `task_tiles.rs` | R5-19 | 3 | 0 | 3 |
| `w3-mac-jobs.test.ts` | `w3_mac_jobs.rs` | R5-17 | 2 | 0 | 3 |
| `w3-mac-permissions.test.ts` | `w3_mac_permissions.rs` | R5-16 | 3 | 0 | 3 |
| `checklist-page.test.ts` | `checklist_page.rs` | R5-16 | 2 | 0 | 2 |
| `common-dialogs.test.ts` | `common_dialogs.rs` | R5-16 | 2 | 0 | 2 |
| `cov-d-main-window.test.ts` | `cov_d_main_window.rs` | R5-20 | 3 | 1 | 2 |
| `harness.test.ts` | `harness.rs` | R5-16 | 4 | 3 | 2 |
| `main-window.test.ts` | `main_window.rs` | R5-20 | 3 | 1 | 2 |
| `none, Rust-only cases for the toast window and the pipeline dialogs` | `pipeline_windows.rs` | R5-12 | 0 | 2 | 2 |
| `settings-appearance.test.ts` | `settings_appearance.rs` | R5-21 | 2 | 0 | 2 |
| `startup-features.test.ts` | `startup_features.rs` | R5-16 | 2 | 0 | 2 |
| `w3-int-hotkeys.test.ts` | `w3_int_hotkeys.rs` | R5-17 | 2 | 0 | 2 |
| `app-windows.test.ts` | `app_windows.rs` | R5-16 | 3 | 2 | 1 |
| `cov-c-application-settings.test.ts` | `cov_c_application_settings.rs` | R5-21 | 2 | 1 | 1 |
| `cov-d-start-screen.test.ts` | `cov_d_start_screen.rs` | R5-16 | 3 | 2 | 1 |
| `cov-d-toast-viewer.test.ts` | `cov_d_toast_viewer.rs` | R5-19 | 2 | 1 | 1 |
| `jobs.test.ts` | `jobs.rs` | R5-17 | 1 | 0 | 1 |
| `log-file.test.ts` | `log_file.rs` | R5-16 | 2 | 1 | 1 |
| `overlay-crash-recovery.test.ts` | `overlay_crash_recovery.rs` | R5-16 | 1 | 0 | 1 |
| `settings-application.test.ts` | `settings_application.rs` | R5-21 | 5 | 4 | 1 |
| `settings-application-sweep.test.ts` | `settings_application_sweep.rs` | R5-21 | 4 | 3 | 1 |
| `settings-fanout.test.ts` | `settings_fanout.rs` | R5-21 | 0 | 0 | 1 |
| `settings-secrets.test.ts` | `settings_secrets.rs` | R5-16 | 1 | 0 | 1 |
| `settings-task.test.ts` | `settings_task.rs` | R5-21 | 2 | 1 | 1 |
| `shell-app-windows.test.ts` | `shell_app_windows.rs` | R5-20 | 9 | 9 | 1 |
| `task-grid-pictures.test.ts` | `task_grid_pictures.rs` | R5-19 | 1 | 0 | 1 |
| `w3-int-launch.test.ts` | `w3_int_launch.rs` | R5-16 | 1 | 0 | 1 |
| `w3-int-settings.test.ts` | `w3_int_settings.rs` | R5-21 | 1 | 0 | 1 |
| `window-host-release.test.ts` | `window_host_release.rs` | R5-16 | 1 | 0 | 1 |

The ignore reasons name what blocks them. The most common blockers, by count of tests:

| Owner step named in the reason | Tests | Most common reasons (verbatim) |
|---|---|---|
| B-33 | 60 | "needs uploads: B-33 (mock host)", "needs uploaded tasks: B-33 (mock host)" |
| B-30 | 44 | "the toast click cannot be driven over the control channel", "the upload windows are not built yet" |
| B-19 | 31 | "needs a control hook that opens a prompt with a payload (`ui.askPrompt`)", "needs the onboarding opened at start-up while a permission is missing" |
| R5-09 | 28 | "the DisableUpload setting is not part of the main window's menu data yet", "needs captured tasks … and real thumbnails" |
| B-14 | 25 | "the pipeline does not ask the after-capture question yet … (window exists, nothing opens it)" (gap G13) |
| B-52 | 23 | "the settings baselines are produced by the visual comparison sheet", "needs a prompt hook … and the baseline images" |

## 5. Visual tests

1. The 21 Rust PNGs are self-baselines: they were produced by the Rust app and have never been diffed against the
   `$TS` PNGs. They prove nothing about parity.
2. About 92 screens that have a `$TS` baseline have no Rust visual test (111 screens with a `$TS` baseline, 19 with a Rust one).
3. The last `visual_editor` run failed because a macOS screen-recording permission prompt covered the app
   (`docs/plan/completion/NOT-VERIFIED.md`); it needs a clean GUI session.

## 6. Other test kinds the plan requires

| Kind | State |
|---|---|
| Benchmarks | 286 budget rows (`cargo xtask budget`); Rust faster than `$TS` on every row above 1 ms; no app-level benches |
| Fuzz | 6 targets in `fuzz/fuzz_targets`; the 10-minute runs are NOT VERIFIED |
| Soak / long idle / 20× flake runs | not done since 2026-11-27 (B-7 slice only) |
| Windows and Linux runs | none (lane D) |
