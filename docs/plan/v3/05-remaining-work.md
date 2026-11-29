# 05 · Remaining work, in order

Back to [README](README.md). Gap ids (G1…G13) are in [02-functionality.md](02-functionality.md) §1; screen states are
in [01-screens.md](01-screens.md) §4. The order goes by what a user notices first: a green build, then the core loop
(capture → save → history), then uploads, then the rest, then layout, then the other OSes.

Each phase ends with a check you can run. A phase is done only when its check passes **in the running app**; a unit
test or a trace tag alone does not close anything.

## Phase 0 · Make the numbers true (blocks everything)

| # | Work | Check |
|---|---|---|
| 0.1 | Fix the test build: import `AfterCaptureTasks`/`AfterUploadTasks` in the test module of `apps/desktop/src/toolbar_host.rs` | `cargo test --workspace --no-fail-fast` exit 0 |
| 0.2 | Clear the `ui-rule` (4) and `comments` (97) violations | `cargo xtask ui-rule`, `cargo xtask comments` exit 0 |
| 0.3 | Make `xtask trace` skip `#[ignore]`d tests; delete the 308 `panic!("not ported yet")` stubs, keeping their list in `E2E-REPORT.md` | `cargo xtask trace --side e2e` reports the real gap count (≈ 477) |
| 0.4 | One agent per branch or worktree; no `--no-verify` | `cargo xtask ci` exit 0 on every commit |

## Phase 1 · The core loop on macOS (milestone M3)

| # | Work | Covers | Check |
|---|---|---|---|
| 1.1 | Pipeline asks the quick task menu and the after-capture window (call the interactive steps of `libs/pipeline-plan/src/interactive.rs`) | G13, S-PIPE-01, S-SHELL-12 | the 11 ignored "after-capture question" cases pass |
| 1.2 | Before-upload, large-file and multi-file questions driven end to end | S-PIPE-02, S-PIPE-05, S-PIPE-06 | `pipeline_dialogs` and `pipeline_capture_flags` stubs replaced and green |
| 1.3 | Send the capability table to `jobs.configure` at start-up | G5 | `apps/desktop/tests/e2e/jobs.rs` un-ignored and green |
| 1.4 | Handlers for the 5 pending jobs | G4 | `features/catalog/src/pending.rs` empty; `jobs.status` 0 pending |
| 1.5 | History and image history proven: the 11 `$TS` files of R7-17 ported (history-actions 18, history-image 9, history-window 8, watch-folders 5, …) | §12, §14, S-HIST-01/02 | `cargo xtask e2e --suite history_*` green |
| 1.6 | Main window with real tasks and thumbnails; DisableUpload in menu data | R5-09 follow-ups (28 ignored) | `shell_main_window`, `shell_tray_menu` stubs replaced and green |
| 1.7 | Task queue, toasts and task actions proven | §11 (26 functions stub-only), FS-07, FS-16 | `task_toast_actions`, `task_completion`, `task_actions` green |

## Phase 2 · Uploads (milestone M5)

| # | Work | Covers | Check |
|---|---|---|---|
| 2.1 | Destination settings window with its service cards and accounts | G1, S-DEST-01 | the B-29 ignored cases pass |
| 2.2 | Custom uploader settings window and the Test URL syntax overlay | G1, S-CU-01, S-CU-01a | `custom-uploader` (16 `$TS` cases) ported and green |
| 2.3 | OAuth authorization screen (loopback, PIN and paste-code variants) | G2, S-DEST-02 | sign-in E2E against the mock host |
| 2.4 | Implement `DialogHost` over the shell prompts: input, select, email, YouTube options, server trust | G3, S-DEST-03/04/06, S-NEW-10 | the prompts open from a custom uploader and from the e-mail, YouTube and FTPS paths |
| 2.5 | The 17 `$TS` upload/destination E2E files (R7-16) against `SHAREX_E2E_UPLOAD_SERVER`, and the 60 B-33 cases | §8, §9, §10 (78 destinations, 0 real E2E today) | `cargo xtask e2e --suite upload_* --suite destinations*` green |
| 2.6 | Debug log "Upload" | G8 | the debug-log case passes |
| 2.7 | Live check per destination with real accounts | OI-C2 | owner run, recorded per destination |

## Phase 3 · Recording, scrolling, auto capture, video

| # | Work | Covers | Check |
|---|---|---|---|
| 3.1 | Recording E2E: the 7 `$TS` files of R8-09 (recording-options 17, cov-c-ffmpeg-options 11, recording 7, …) | §13 (19 functions with no E2E) | `cargo xtask e2e --suite recording*` green with the screen-recording permission granted |
| 3.2 | Hardware-encoder retry | G12 | the `recording-service` retry case |
| 3.3 | Scrolling, auto capture and video tools E2E: the 13 `$TS` files of R8-10 | §14, S-CAP-03/04/05, S-TOOL-14..19 | `cargo xtask e2e --suite scrolling* --suite video*` green |
| 3.4 | Native media devices and system audio on macOS | G11 | camera, microphone and system-audio recording in the app |

## Phase 4 · Tools, settings, integration, updates, CLI

| # | Work | Covers | Check |
|---|---|---|---|
| 4.1 | Tool windows E2E: the 22 `$TS` files of R9-13 | §17, S-TOOL-* | `cargo xtask e2e --suite tools*` green |
| 4.2 | Native OCR and ML on macOS | G11, S-TOOL-09/10/13 | OCR and background removal on a real picture |
| 4.3 | Settings editors: colour picker, folder Browse, the missing task-setting editors (toolbar, destinations, image effects config, OCR help) | G10, S-SET-02d | no "not available yet" note on any page |
| 4.4 | Persist the customised editor toolbar | G9 | restart keeps the toolbar |
| 4.5 | Update available window and updater | G7, S-COM-08 | `update-flow` (8 `$TS` cases) green |
| 4.6 | Install the integration feature in the desktop app; native integration backend | G6, §18 | `integration-cli`, `w3-int-integration` green |
| 4.7 | The 14 `$TS` CLI verbs and the remaining desktop flags | R9-10, F-INT | the 52 `apps/cli/test` cases ported and green |
| 4.8 | Decide S-COM-10 (separate notification window or the toast) and the inspect-picker deviation (D-entry) | 01-screens §2, note 7 | design index updated |

## Phase 5 · Same layout as the Electron app

| # | Work | Check |
|---|---|---|
| 5.1 | Default and minimum window sizes as in `$TS` (17 of 20 measured differ), remembered bounds | a size test per window kind |
| 5.2 | Screenshot every screen state of the 286 `$TS` macOS baselines and diff against `git show 6f1119d1:apps/desktop/e2e/visual/mac/<s-id>.<theme>.png` | ≤ 0.2 % different pixels at threshold 8 per screen (OI-B3 to confirm the bar) |
| 5.3 | Fix the differences in `crates/ui-kit` and the screens' `render_*` functions; then regenerate the Rust baselines from the matching screens | `cargo xtask e2e --suite visual_*` green |
| 5.4 | Owner sign-off | R9-15 |

## Phase 6 · Windows and Linux (lane D)

Backends for every row of [04-platform-and-release.md](04-platform-and-release.md) §1, then every E2E suite green on
all three OSes (D-1..D-15). Needs OI-D2 and OI-D3 answered and machines for each OS.

## Phase 7 · Release

Installers (R9-11), signing and notarization (R9-12), performance soak vs `$TS` (R9-16), parity audit and user guide
(R9-17), cut-over (R9-18).

## Owner decisions needed

| Id | Question | Blocks |
|---|---|---|
| OI-B3 | Who signs off visual parity, and is ≤ 0.2 % the bar? | 5.2–5.4 |
| OI-C2 | Test accounts for live destination checks | 2.7 |
| OI-D2 | A Windows machine with the original ShareX 21 | Phase 6 |
| OI-D3 | Which Linux distribution and desktop | Phase 6 |
| OI-B2 | Video player decoder: the code already decided "FFmpeg, one PNG frame at a time" (`apps/desktop/src/video_host.rs:5`); record it in the plan's open-issue table | — |
| new | Accept the inspect-picker replacement as a deviation | 4.8 |
| new | Is S-COM-10 its own window? | 4.8 |
