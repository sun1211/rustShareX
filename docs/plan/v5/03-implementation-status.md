# v5 · 03 · Implementation status and what remains

Written on `rust_migrate` after commit `f9aa30b3`, macOS arm64, 2026-12-15. It answers `01-function-comparison.md` §1 (42 functions that were not DONE) and `02-e2e-comparison.md`. Every number below comes from a command that was run in this work; what was not run is listed in §5.

## 0. Answer

| Result | Count | Items |
|---|---|---|
| DONE (test written, run, and shown to fail when the feature is switched off) | 13 | F-APP-17, F-HK-13, F-INT-02, F-INT-03, F-FX-05, F-APP-06, F-APP-15, F-APP-04, F-AUTO-01, F-PIPE-28, F-REC-14, F-THEME-01 (hex accent only), F-TASK-27 |
| Partly verified | 2 | F-UP-26 (unit only), F-APP-03 (unit only) |
| OPEN, needs an owner decision | 1 | F-HIST-11 (two sources disagree, §3) |
| BLOCKED | 26 | F-SCR-06 (3 failed attempts), F-APP-18, F-TASK-29, F-INT-05, F-INT-06, F-INT-09, F-CU-03, F-UI-08, F-T-17, and the 17 OAuth items |
| **Total** | **42** | |

Not started: one E2E test per item, action, button and layout (`02`: 302 not-ported cases in 63 files, 222 NOT RUN rows, 43 rows with no test) and the design parity of toast, dialog, sub-menu and sub-dialog layouts. Only the main-window popup menus were brought to `sharex-design.html` (§4).

## 1. Per function

Evidence is the test name; "break-it" means the feature was switched off and the test failed.

| Id | Function | Now | Evidence | What remains |
|---|---|---|---|---|
| F-APP-17 | `-AutoClose` exits when queue idle | DONE | `app_lifecycle` (the two tests that were red pass) | — |
| F-HK-13 | `-task <workflow>` uses the workflow settings | DONE | `hotkeys_startup` 3 passed; `workflows` `trigger` 4 passed | — |
| F-INT-02 | Runtime commands (`-UploadFile`, `-UploadUrl`, bare file) | DONE | `integration_cli` 9 passed | The `-ImageEditor` and `-<Job> <file>` forms have no test of their own |
| F-INT-03 | Native messaging host | DONE | `integration_cli` | — |
| F-FX-05 | `.sxie` import from the command line | DONE | `integration_cli` | Double-click needs F-INT-09 |
| F-APP-06 | `PersonalPath.cfg` migration and edit | DONE | `app_lifecycle` | — |
| F-APP-15 | Exit saves settings synchronously | DONE | `exit_saves_the_settings_synchronously_even_though_the_debounced_save_has_not_run_yet`; red first: `left: Null right: 650` | — |
| F-APP-04 | Second launch without arguments re-shows the tray icon | DONE | `a_second_launch_without_arguments_puts_the_tray_icon_back_and_one_with_arguments_does_not`; break-it | The real OS icon was not looked at |
| F-AUTO-01 | Auto capture options come back after a restart | DONE | `auto_capture` `the_options_are_saved_and_come_back_after_a_restart`; break-it | — |
| F-PIPE-28 | Screenshots folder with `%Variables%` or relative path | DONE | 4 tests in `pipeline_capture_flags`; with `resolve_folder` disabled all 4 fail (2 more fail through the shared session) | — |
| F-REC-14 | Custom FFmpeg path reaches the device list | DONE | `the_device_list_uses_the_custom_ffmpeg_path_of_the_settings`; break-it | — |
| F-THEME-01 | Theme accent colour | DONE (hex only) | `the_accent_colour_of_the_theme_options_colours_the_title_bar_logo`; break-it; unit `the_accent_colour_is_six_hex_digits_and_anything_else_is_the_default` | `UseSystemAccentColor`: no platform call reads the OS accent |
| F-TASK-27 | Run action submenu | DONE | `the_run_action_submenu_lists_the_actions_and_runs_the_chosen_program_on_the_file`; break-it; unit `the_shared_view_carries_the_actions_as_labels_without_paths_or_arguments` | — |
| F-UP-26 | Upload buffer size | Partly verified | `net_upload_chunk_size_limits_every_progress_step` and `the_upload_buffer_is_two_to_the_power_kib_within_the_pages_range` pass | No E2E shows the setting reaching a real upload |
| F-APP-03 | Forwarded args wait for readiness (5 s) | Partly verified | `apps/desktop/tests/launch_router.rs` 5 passed | No E2E of the wiring in `app.rs`; the "pause during settings reload" has no runtime trigger yet |
| F-HIST-11 | Image history tile size | OPEN | see §3 | Owner decision |
| F-SCR-06 | Scrolling capture options persist | BLOCKED | `the_options_dialog_saves_the_options_and_they_come_back_after_a_restart` fails: `Timed out waiting for the options in the saved settings; saved options Err(EOF while parsing a value); log ""` | The Save button probably never reaches `scrolling_host::save_options`. Trace the options dialog's Save path. |
| F-APP-18 | OS session end | BLOCKED | — | Needs an OS API behind a `crates/platform` trait, or a new dependency |
| F-TASK-29 | Drag thumbnails out and combine | BLOCKED | — | Needs an ADR |
| F-INT-05, F-INT-06, F-INT-09, F-CU-03 | Finder verbs and file associations | BLOCKED | — | Need the macOS app bundle and `Info.plist` (owner) |
| F-UI-08 | Task list view | BLOCKED | — | `$TS` has no list view either |
| F-T-17 | Background remover with a real model | BLOCKED | — | Needs an ONNX model |
| F-CU-12, 13, 14, 15, 19, 20; F-DST-001, 003, 004, 013, 021, 023, 024, 026, 029, 048, 052 | OAuth flows and their destinations | BLOCKED | `libs/http-codec/src/registrations.rs`: every row is `ClientRegistration::empty()` | Real client registrations (ADR 0015: owner action) |

## 2. Results of the runs

| Run | Result |
|---|---|
| `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy -p sharex-desktop --all-targets --features e2e -- -D warnings` | clean |
| `cargo xtask comments`, `ui-rule`, `settings-readers` | ok (2008 files; 270 files; 261 paths, 6 allowed) |
| `cargo xtask trace` (unit report) | 788 ids checked, 32 with gaps (no earlier number to compare) |
| `cargo xtask ci`, last full run | The gates above pass. 3 desktop test targets: 40 passed. E2E: 139 suites, 921 passed, 17 failed (946 results in the report). |
| `cargo test --workspace --no-fail-fast`, before the F-HIST-11 revert | 614 targets, 4933 passed, 2 failed, 8 ignored. Both failures were `layout_history` (§3). After the revert `cargo test -p sx-feature-history`: all targets ok, `layout_history` 18 passed. The whole workspace was not run again. |
| Break-it, 6 features switched off | Tray refresh, auto capture options, accent, run action and custom FFmpeg path: their tests fail as expected. The folder resolver switched off at the custom-path check was not caught by any test, so I added two `%MyDocuments%` tests; with the resolver switched off at its source the 4 F-PIPE-28 tests fail. |
| One flake | `control::the_running_app_answers_auth_inspect_and_quits_with_code_zero` failed once inside a CI run, then passed 6 times alone and in the next CI run. |

The 17 E2E failures of the last CI run:

| Test | Cause |
|---|---|
| `main_window_opens_at_the_saved_size_and_position`, `custom_uploader` (1080 vs 1120), `history_windows` (1080 vs 1300), `layout_parity` `s_ed_01`, 8 `visual_editor` | This machine's display is 1080 px wide (also failing before this work) |
| `visual_capture` `s_cap_01` | Baseline unresolved before this work |
| `visual_shell` `s_shell_01/02/03` (4.40 / 4.40 / 2.75 %) | The design-kit font change of 2026-12-14; baselines wait for the owner's `--update-baselines` |
| `scrolling` options test | F-SCR-06 (mine, BLOCKED) |

## 3. F-HIST-11: two sources disagree

My first fix made the image-history picture 250 px wide by widening the tile to 252 px. That turned the two E2E cases green but broke `layout_history` (`image_history_tiles_match_the_electron_picture`: tile 3 left 800, Electron 794; `image_history_badges_match_the_electron_picture`: 662 vs 657), which compare against measurements of the real Electron window (S-HIST-02: tile 250 x 184 including the 1 px border, picture 248 x 150 at (9, 88)).

The `$TS` case `history-image.test.ts:123` reads `style.width` of `.sx-history-tile-picture` (the value `250px`), not the laid-out size. The Rust port reads the laid-out node and so sees 248.

The change is reverted in the working tree (uncommitted; commit `f9aa30b3` still contains it and its message still says F-HIST-11 is fixed). The two E2E cases are red again: `tiles_have_a_header_on_top_a_play_badge_a_star_and_a_placeholder_for_a_missing_file` (left `248`, right `250`) and `thumbnail_size_and_header_position_change_the_tiles_and_are_stored` (timeout waiting for the new tile size).

Decision for the owner: (A) keep the Electron layout and change the expected picture width in those two ported cases to 248, with the tile at 250; or (B) keep 250 for the picture and change the two `layout_history` expectations. Rule 9 forbids changing a test to pass without that decision. I recommend A, because the Electron pixels are the evidence.

## 4. Design parity (what was done)

Main-window popup menus now follow `.menu` / `.mi` of `docs/design/v2/sharex-design.html:417-423`: 200 px minimum width, 30 px rows, 1 px gap, 4 px padding, strong border, medium radius and shadow, accent gradient with the accent foreground on hover, separator 9 px high with a 6 px inset. Test `popup_rows_are_30_high_200_wide_and_one_pixel_apart` failed with the old values (rows 26 px, width 120 px) and passes. It checks sizes only; no screenshot of an open popup was compared.

Not done: toast, dialog, sub-dialog and the other layouts of the "common issues" (cut text, overlapping text, missing padding, wrong font size). `cargo xtask e2e --suite layout_parity` and `cargo xtask parity` were not run for new numbers.

## 5. NOT VERIFIED, with commands

| What | Command or action |
|---|---|
| The whole workspace after the revert | `cargo test --workspace --no-fail-fast` |
| Tray icon on a second launch (the real OS icon) | Look at the menu bar on macOS |
| F-THEME-01 OS accent | No platform call exists |
| F-UP-26 through a real upload | An E2E that reads the slice sizes of a request body |
| Popup look against the design | `cargo xtask e2e --suite layout_parity` and `cargo xtask parity` |
| Wide-window tests | On a display of at least 1300 px: `cargo xtask e2e --suite custom_uploader --suite history_windows --suite visual_editor --suite layout_parity --suite app_lifecycle` |
| `visual_shell` baselines | After review: `cargo xtask e2e --suite visual_shell --update-baselines` |

## 6. Next steps in order

1. Decide F-HIST-11 (A or B in §3), then commit the revert and fix the commit message.
2. Trace F-SCR-06: does the options dialog's Save reach `scrolling_host::save_options`?
3. Owner actions: OAuth client registrations (17 items), macOS bundle (4 items), ADR for drag-out, ONNX model.
4. E2E coverage per item, action, button and layout, from the lists of `02-e2e-comparison.md`.
5. Design parity of toast, dialog, sub-menu and sub-dialog against `sharex-design.html`, one `render_*` per branch (convention §8).
