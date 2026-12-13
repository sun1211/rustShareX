# v4 · 01 · What is still open after v3

Reviewed on `rust_migrate` @ `e03ed7dc`, macOS arm64, 2026-12-13. Source: [v3/06 §8](../v3/06-parity-map-and-next-steps.md#8-review-2026-12-13),
[v3/08 task cards](../v3/08-task-cards.md) and the three notes in `docs/issue/` (`f3.md`, `r03-r04-r08-r09-r10-r18.md`,
`r05-r06-r07-r17-r19.md`). Every item below was checked again in the code or the git history today; v3 claims were not copied
without a check.

**Method and evidence.**

- Read the code at the lines the v3 rows and the issue notes name, and `git log 343dfe8b..HEAD` (58 commits).
- Run today: `cargo xtask trace --side e2e` → `788 ids checked, 274 with gaps`; `cargo xtask trace` (unit) → `788 ids checked,
  36 with gaps`; `git merge-tree` of the unmerged branch (§2); `git grep` counts quoted in each row; `df -h /Users/tam/data` → 41 % used.
- **Not run today:** any E2E suite, `cargo xtask ci`, `cargo test --workspace`, `cargo xtask parity`, the app itself.
  So "open" below means "the code still shows the gap", not "seen failing today", unless a run is cited.

## 0. Bottom line

1. **`cargo xtask ci` is red, for known reasons.** Clippy fails on one test file (§1.1) before any E2E runs, and about 19 E2E tests
   fail (CI-3…CI-7, G-3). Fix §1 first: until `ci` is green no other "done" can be confirmed by the gate.
2. **One finished branch is not merged and now conflicts.** `impl/r14-r15-r16-r20` (R-14, R-15, R-16, R-20) conflicts with
   `e03ed7dc` in two history files (§2).
3. **Five real functional gaps remain**, three of them found by the last round (§3): a recording never uploads by its job's
   flags, launch arguments are not run at start, the Dock/tray label differs from `$TS`, an unexplained personal-folder
   failure, and the active-window/OCR/etc. behaviours were never tried by hand.
4. **The layout is not at parity.** 3 of 5 F3 screens and the 4 history pictures still differ from Electron; about 71 of
   143 states have no opener yet (§4, counted from the `"s-…"` ids in `layout_parity.rs`).
5. **Coverage:** 274 F-ids still have an E2E gap (was 284), 8 E2E tests are `#[ignore]`d (6 with an outdated reason),
   68 `$TS` E2E files have no Rust suite of the same name (§5).
6. Not started: E2 (one form kit), E7 (hover hints), Windows, Linux, release (§6, §8).

## 1. `cargo xtask ci` blockers (do first)

| Id | Problem | Evidence (today) | What to do |
|---|---|---|---|
| CI-1 | Clippy `-D warnings` fails: 5 `wildcard_enum_match_arm` errors | `features/domain/tray/tests/native_menus.rs` still has `_ =>` / `other =>` at lines 143, 178, 245, 257, 321; the lint is `deny` in `Cargo.toml:70`; `ci` runs clippy before everything else | Replace the 5 arms with the named `AppMenuEntry` variants (test file only) |
| CI-2 | Dock / tray label "Start/stop recording", `$TS` says "Start/Stop recording"; `native_menus` test `the_dock_menu_lists_the_five_spec_commands` is red | `features/domain/tray/i18n/en.ftl:13` unchanged; `$TS` `packages/i18n/src/en.ts:174` and E2E `S-NEW-05.m08` expect `Start/Stop` | Fix `en.ftl` (parity fix, not a test change), then re-run `shell_tray_menu` (same id feeds the tray row) |
| CI-3 (FU-2) | `tools_screen_windows::the_highlighter_window_opens_and_reports_a_refused_start` fails since D5 added a real mouse hook | test text unchanged (`tools_screen_windows.rs:289-293` still says "macOS has no global mouse hook") | Rewrite from the spec: with the Input Monitoring grant Start works and Stop returns; without it the refusal says `Permission`. Do not only flip the expected value |
| CI-4 (FU-3) | Fail on the base commit `d745293f` too, cause unknown: `main_window` double click (1), `ocr_packs` (5), `visual_capture` `s_cap_01` (1) | no commit has touched those suites since (`git log 5e81bad1..HEAD` on them is empty) | One TEST agent: reproduce each alone, report product vs test cause, then fix |
| CI-5 | `visual_editor` (8) need a display ≥ 1200 px; 4 visual tests (`s_cap_01`, `s_ed_07`, `s_pin_01`, `s_view_01`) compare Rust with Rust | known since A4 | Run on a wide display under `caffeinate -d`; move the Rust-vs-Rust cases to the parity tool (T-8) |
| CI-6 | Flaky in the full run, pass alone: `cov_d_pin_options`, `history_image`, `image_effects_operations` | that run had a full disk; disk is now 41 % used (FU-7 closed) | Re-run the full `cargo xtask e2e` once; if still flaky, file each |
| CI-7 | Two `app_lifecycle` tests red by design until launch intents exist (G-2 below) | see §3 | Keep them red; they close with G-2 |
| CI-8 (FU-6) | `E2E-REPORT.md` has no full-run result since 2026-12-11 (660 rows dated 12-11, 196 dated 12-13) | grep of dates in the file | After CI-1…CI-6, one full `cargo xtask e2e`, commit the report it writes |

## 2. Finished work not merged

| Branch | Content | Problem | What to do |
|---|---|---|---|
| `impl/r14-r15-r16-r20` (tip `763a8a57`, base `54b3e37c`) | R-14a pictures in video trimmer / GIF trimmer / GIF maker, R-14b player sound, R-15 history pictures, R-16 tool options kept, R-20 tool messages as toasts; red tests first for each (5 `test:` commits) | `git merge-tree rust_migrate impl/r14-r15-r16-r20` → **CONFLICT** in `features/domain/history/src/ui/render.rs` and `window.rs` (R-15 against the LAY-HIST layout of `e03ed7dc`). No issue note and no `E2E-REPORT.md` change on the branch | Merge `rust_migrate` into the branch again, resolve keeping both the pictures (R-15) and the new layout (LAY-HIST), re-run `layout_history` and the R-15 tests, write the open-points note in `docs/issue/`, then merge. Q3 (how the player plays sound) needs the owner's yes for R-14b |

## 3. Functional gaps still open

Merged but not complete. Ids: G-n are new here; R-n refer to v3/06 §8.3.

| Id | Gap | Evidence (today) | What to do |
|---|---|---|---|
| G-1 (R-09) | **A finished recording never follows its job's after-capture flags**: with the after-capture window off it is never uploaded; with it on, Continue starts from Copy + Save | `StartFileParams` (`features/domain/tasks/src/commands.rs:389`) has no flags field; the only writer of `PipelineSettings.after_capture` is the fixed Copy + Save in `apps/desktop/src/capture_bridge.rs:137`; nothing maps `DefaultTaskSettings.AfterCaptureJob`. The R-09 tests set the flags by `pipeline.configure`, so they pass | New card: pass the run's flags to `tasks.start_file` (or map `AfterCaptureJob`). Test sets the flag in the settings document, not by `configure`. R-09 stays "partial" until then |
| G-2 (R-05) | **Launch arguments are not run at start**: a file on the command line is not uploaded; `-AutoClose` with a file does not end the app | `apps/desktop/src/app.rs:1064` "the other launch intents stay deferred"; only `-CustomUploader` is handled. E2E `a_file_named_on_the_command_line_is_uploaded_when_the_app_starts` (`app_lifecycle.rs:757`) and its `-AutoClose` twin fail (owner's run). Spec: flow 01 §1 step 9, flow 18 §1; `$TS` `app-lifecycle.test.ts:226` | New card "launch intents at start". The two tests stay red until then |
| G-3 (R-06) | Personal folder chosen in the folder dialog: E2E times out waiting for "Restart ShareX to apply the change." **Cause unknown** | `app_lifecycle.rs:1322`/`:1352`; the round trip through `settings.backup.run` passes | TEST agent diagnoses first (log of the folder change), reports product or test fault |
| G-4 (R-18) | The hook that opens the settings page of an unset destination is checked only by one E2E case; its break-it (M30) was never run | `apps/desktop/src/lib.rs` `add_frame_hook(upload_host::settings_hook(..))`; integration tests build their own hook list | Delete that line, run `cargo xtask e2e --suite uploads`, see `an_upload_to_a_destination_that_is_not_set_up_opens_its_settings_page` fail, restore |
| G-5 (R-01, FU-4) | The background remover is proven only with `FakeMl`; no committed test runs the real ONNX Runtime | `git grep ORT_DYLIB_PATH` in `features/domain/tools-image/tests` and `apps/desktop/tests` finds nothing | Commit the real-runtime test with the `tiny-mask` fixture (skip with a message when `ORT_DYLIB_PATH` is unset); try one real model by hand, CPU vs GPU time |
| G-6 (R-21 edge) | `-ToggleTrayMenu` in the app's own start-up command line shows no menu (job runs before the icon exists) | v3 §8.3 R-21 | Decide with the owner: queue the job until the tray is ready, or label it a known difference |
| G-7 (R-07) | Window bounds not tried with a second display, mixed DPI, or the macOS y axis | issue note r05 item 6 | Hand trial; Q4 (saved position on a missing display) answered "use the default" |
| G-8 | Spec questions with no test: a destination chosen in the after-capture window for a **recording** (data type File); a typed recording name with `/` or `..` (code ignores it, spec silent) | issue note r03 item 5 | Owner answers, then one test each |
| G-9 | Behaviour changes to confirm: cancelled OCR region returns OK with no error; several failed destinations in one frame open only the last page; Cancel of a recording's after-capture window keeps the file and starts no task | issue note r03 item 6 (each tested) | Owner confirms or rejects |

**Hand trial never done** (NOT VERIFIED, `cargo run -p sharex-desktop`): region pick for OCR / QR / Analyze image (R-03),
Destinations tab of the after-capture window (R-04), record the active window (R-08), recording with the after-capture window
on (R-09), video converter and both trimmers from a job (R-10), upload to an unconfigured destination (R-18), the native menu
bar and Dock menu on screen (R-19).

**E2E of R-03/04/08/09/10/18 not re-run by the parent:** `w3_mac_jobs`, `uploads`, `recording_bar`, `pipeline_dialogs` were
green only in the TEST agent's run (another E2E session was running at the time).

**Red check not done:** the 60 new tests of R-05, R-06, R-07, R-17, R-19 (`app_lifecycle` 33, `cov_c_backup` 3,
`shell_tray_menu` 4, `backup_secrets_cipher` 6, `secrets_cipher` 4, `native_menus` 10).

`cargo xtask trace --card <id>` was not run for any R-card merged on 2026-12-13.

## 4. Layout (Stage F)

| Id | Screen / item | State today | What to do |
|---|---|---|---|
| L-1 (FU-1a) | S-PIPE-01 preview picture at the top left; Electron centres it (`sharex-design.html:465`) | `render.rs:186-190` (`129ef2ab`) puts the body in a centred layout, yet the parity picture taken after that commit still shows top left; no test pins the picture's position | First a test that pins the picture inside the preview frame (red), then fix |
| L-2 (FU-1b) | Selected radio shows a ring, no visible dot | `crates/ui-kit/src/widgets/look.rs:409-410` still paints the dot `theme.accent.foreground`; design `.radio.on .box::after` uses the accent colour (`sharex-design.html:331`) | Fix in `ui-kit`, re-capture every screen with radios |
| L-3 (FU-1c) | S-PIPE-03 rows 5–7 ("Linked Thumbnail for Forums / as HTML / for Wiki") run into the value column | no wrap in `features/domain/tasks/src/ui/after_upload.rs` | Wrap the name column |
| L-4 (FU-1d) | S-PIPE-02/03: subtitle names not bold, format badges filled (Electron outlined), focus ring on Upload; S-PIPE-01 list wording differs ("Annotate image" / "Open in image editor") | not investigated | Check each against `$TS` and the design; fix or label as a deliberate difference |
| L-5 | History and Image history (LAY-HIST, `e03ed7dc`) | commit says parity still "layout differs" on all 4 pictures; open: Stats label, Advanced and Import icons, list gutter, favourite star colour | Finish, re-measure; merge §2 first (same files) |
| L-6 (F2) | States with no opener | `layout_parity.rs` names 72 distinct state ids of the 143 in `v3/07-layout-audit.md` | Add one opener per missing state in audit order; a state the app cannot reach is a functional bug card |
| L-7 (F3) | Owner sign-off | 0 screens signed. Only S-UPL-04 and S-TOOL-28 measured "ok" | After L-1…L-6, fresh `cargo xtask e2e --suite layout_parity` + `cargo xtask parity`, side-by-side sheet for the owner |
| L-8 (A4 (c), (g)) | Minimum sizes and the ActionsToolbarEditor size | F1 merged (`a2c68799`) with default and minimum sizes | Confirm with a size test per kind that S-SHELL-10 is 620×570 |

## 5. Tests

| Id | Item | Today | What to do |
|---|---|---|---|
| T-1 | `#[ignore]`d E2E tests | **8**: `pipeline_flows:374` (reason "PerformActions not wired" is stale: `apps/desktop/src/image_host.rs:167` implements `run_actions`), `editor_start_and_dialogs:533` (B-30, uploads now exist), `:553` (print window now exists), `cov_d_image_effects:105` (B-30), `image_viewer_cases:237` (B-34 thumbnail click), `editor_tool_matrix:550` (toolbar entry point), `capture_overlay:857` (needs fake cursor: keep), `capture_kinds:170` (real screen: keep). `pin_to_screen` region case was enabled (`09d05b77`, 50 of 50) | Write each body from the spec and enable the 6; target: 2 left. A newly enabled test that fails is a bug card, not a re-ignore |
| T-1b | Non-E2E ignores with a real reason | 37 loopback/sshd socket tests, 7 real-FFmpeg tests, 1 effects golden (`libs/effects/tests/filters_5.rs:150`, R3-12) | R3-12 is a real open parity bug in three filters: give it a card |
| T-2…T-8 | `$TS` E2E files with no same-named Rust suite | **68 of 182** (list: v3/08 §9; same 68 today). Recording 46 cases, scrolling + auto capture 11, video tools 45, tools 107, capture + watch folders 38, update + integration 30, rest + visual 51 | Per file: mark each case *covered by <Rust test>* or port it; break the feature once per file |
| T-9 | Trace | E2E **274** F-ids with gaps (was 284), unit **36** (was 37) | Falls with T-1 … T-8 |
| T-10 | Screens built but with no E2E | S-SET-02d toolbar customisation in task settings, S-COM-08 update window (E2E `update-flow` not ported, T-7), plus the v3 §4.2 "built, no E2E" rows (S-SHELL-11, S-CAP-01/04, S-REC-02, S-PIPE-05/06, S-UPL-02, S-DEST-07, S-COM-01…05, S-COM-07/07a/09, S-NEW-01/03/04/05/06) | Fold into T-2…T-8 or the F2 openers |
| T-11 | BUG-16 real-app E2E (M-1) | done: `ed9c2fda` | — |

## 6. Clean-up not started

| Id | Item | Today | What to do |
|---|---|---|---|
| E2 | One form kit | 5 local kits still exist (1,053 lines: `actions-toolbar` 125, `print` 92, `tools-data` 270, `tools-image` 317, `tools-screen` 249); `git grep "struct Look"` → 11 files; no `crates/shell/src/form.rs` | v3/08 §9 E2, after F3 of the touched windows |
| E7 | Delayed hover hints (450 ms) | no hover-hint code in `crates/ui-kit`; egui `on_hover_text` only | v3/08 §9 E7 |

## 7. Owner decisions waiting

| Id | Decision | Blocks |
|---|---|---|
| D-1 | ADR 0020 (`ort` load-dynamic + CoreML, ScreenCaptureKit), **Proposed** | release must ship or find `libonnxruntime.dylib` (REL) |
| D-2 | ADR 0021 (backup cipher `aes-gcm` + `scrypt`), **Proposed**; key derivation runs on the command thread (≈ 100–300 ms, estimate, not measured) | R-17 sign-off |
| D-3 | ADR 0022 (app menus platform trait), **Proposed**; no Edit menu because a Cmd+C/Cmd+V menu may swallow the keys before egui (read from source, not run) | R-19 sign-off |
| D-4 | Q3: how the video player plays sound | R-14b merge (§2) |
| D-5 | G-6, G-8, G-9 above | — |
| D-6 | Upload test accounts (OI-C2), a Windows machine with ShareX 21 (OI-D2), Linux distribution and desktop (OI-D3) | LIVE, W-1, L-1 |
| D-7 | Commit wording: `2c78eccf` and `866585de` call the G-3 test a "BUG test that fails on purpose"; that is wrong (cause unknown). Amend only with the owner's OK (not pushed) | — |

## 8. Other systems and release (not started)

W-1 Windows, L-1 Linux, REL (signing, notarization, installers, update feed, soak), LIVE (one real upload per
destination). Unchanged from v3/08 §10; all wait on D-6.

## 9. Closed since v3/06 §8 (checked today)

| Item | Closed by | How it was checked |
|---|---|---|
| R-03, R-04, R-08, R-10, R-18 wiring | `2348b43d`, tests `883dd147`, merge `e7dde89e` | code and tests in tree; E2E and hand trial still open (§3) |
| R-05, R-06, R-07, R-17, R-19 | `bc0740da`, tests `2c78eccf`, merge `866585de` | partial: §1 CI-1/CI-2, §3 G-2, G-3, G-7 |
| Delete from a toast / task list goes to the Trash | `7677c53d`, `be506b9d` | merged `54b3e37c` |
| File watcher reports a created file once (A4 (f)) | `47499a61`, test `a4decb94` | merged `54b3e37c` |
| Start-up load of the recent-tasks list has a test | `6385bb21` | merged |
| `PinToScreenFromScreen` crash | `09d05b77`: 50 of 50 runs, panic not seen | not reproduced; no root cause found, so keep watching |
| `image_viewer_cases` fixed 1.5 s focus wait (A4 (d)) | `c46d849d`, `a8178446` | merged |
| v3 §4.2 "missing" screens (S-SET-02d, S-DEST-01…06, S-CU-01/01a, S-COM-08, S-NEW-10) | Stages C, E1, E3, E4 | each S-id is now in Rust `src`; E2E exists for all but S-SET-02d and S-COM-08 (T-10) |
| Disk full (FU-7) | space freed | `df -h /Users/tam/data`: 41 % used |
| BUG-16 real-app E2E (M-1) | `ed9c2fda` | in tree |

## 10. Suggested order

1. §1 CI-1, CI-2, CI-3 (small, unblock clippy and the tray tests), then CI-4 diagnosis.
2. §2 rebase-merge `impl/r14-r15-r16-r20` (conflict with LAY-HIST), with its issue note.
3. §3 G-1 (recording flags) and G-2 (launch intents) as new cards, each with a red test first; G-3 diagnosis; G-4 break-it.
4. One full `cargo xtask e2e` + `cargo xtask ci` + `cargo test --workspace` on an unlocked screen; commit `E2E-REPORT.md` (CI-8).
5. §5 T-1 (enable 6 ignored tests).
6. §4 L-1…L-5, then F2 openers, then owner sign-off (F3 before the Stage D ports, owner decision 2026-12-11).
7. §5 T-2…T-8 E2E ports.
8. §6 E2, E7.
9. §8 once D-6 is answered.

## 11. NOT VERIFIED, with the commands

Run with nothing else using the desktop, screen unlocked; build folder on the system volume (see the memory note on separate
target dirs per worktree):

```
export CARGO_TARGET_DIR=/private/tmp/<scratchpad>/target-e2e
export CARGO_INCREMENTAL=0
caffeinate -d cargo xtask ci
cargo test --workspace
caffeinate -d cargo xtask e2e --suite w3_mac_jobs --suite uploads --suite recording_bar --suite pipeline_dialogs
caffeinate -d cargo xtask e2e --suite app_lifecycle --suite cov_c_backup --suite shell_tray_menu
caffeinate -d cargo xtask e2e --suite main_window --suite ocr_packs --suite visual_capture --suite tools_screen_windows
caffeinate -d cargo xtask e2e --suite visual_editor            # needs a display >= 1200 px wide
cargo xtask trace --card R-03   # and R-04 R-05 R-06 R-07 R-08 R-09 R-10 R-17 R-18 R-19
cargo test --profile e2e -p sharex-desktop --features e2e --test layout_parity -- --test-threads=1
cargo xtask parity
cargo run -p sharex-desktop     # hand trial list in §3
```
