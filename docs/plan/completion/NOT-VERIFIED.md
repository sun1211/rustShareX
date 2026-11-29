# NOT VERIFIED register

Points that were built but could not be proven on the machine that built them. Each row has the exact command or
manual step and an owner. Remove a row only after it is run and the result is recorded in the card's handoff and in
`apps/desktop/tests/e2e/E2E-REPORT.md` (when it is an e2e case). Source: `docs/plan/migrations_rust/handoffs/<card>.md`.

| Step / card | Point | How to verify | Owner |
|---|---|---|---|
| B-22 R6-01 | Manual visual comparison of the editor with `$TS` | `cargo run -p sharex-desktop`, run the ImageEditor job, screenshot, compare with the `$TS` editor | B-52 (visual parity sign-off, OI-B3) |
| B-22 R6-01 | Editor performance budget (issue 001) | write `benches/` then `cargo bench -p sx-feature-editor` | B-28 or a perf pass |
| B-23 R6-02 | Persisting the customised toolbar to settings | not wired (`EditorWindow::saved_toolbar()` only); add a persistence test | follow-up |
| B-23 R6-02 | Crop overlay drawing, shadow popup UI, colour-emoji pixels, host font list | manual in the editor, compare with `$TS` | B-52 |
| B-24 R6-03 | Operations/effects preview timing in a debug build | release number only (56 ms at 1080p): `cargo test -p sx-feature-editor --release` | B-28 |
| B-25 R6-04 | Annotate round trip in the running app | extend `cargo xtask e2e --suite pipeline_capture_flags` with an editor step (today only the catalog flow `fs14_editor` covers it) | B-28 |
| B-25 R6-04 | Native save / open dialogs, print, URL download over the network | manual on each OS | D lane (owner machines) |
| B-25 R6-04 | Upload from the editor (only logs: the upload feature has no "upload a picture" command) | implement after C-15, then an e2e case | C-15 / B-29 |
| B-25 R6-04 | Background panel live canvas preview, recent files persistence, after-capture beautify hook | manual / new tests | follow-up |
| B-26 R6-05 | Manual comparison of the effects window with `$TS` | `cargo run -p sharex-desktop`, run ImageEffects job, screenshot | B-52 |
| B-26 R6-05 | Preview runs on the UI thread after a 100 ms debounce; window size 1000x700 not 1180x760 | manual | B-52 |
| B-27 R6-06 | Real OS borderless / always-on-top / transparency / dragging of pin windows | `cargo xtask e2e --suite pin_to_screen` plus manual on each OS | D lane |
| B-27 R6-06 | Viewer wheel / zoom / focus-loss in e2e (only open and close are driven) | B-28 e2e cases | B-28 |
| B-27 R6-06 | Several simultaneous pin windows (newest only today); task-menu "pin" action and the two toast e2e cases (still `#[ignore]`) | after the toast in B-30 | B-30 |
| B-22..B-27 | Windows and Linux e2e runs | `cargo xtask e2e --suite <name>` on each OS | D lane |
| B-22..B-27 | Red phase not captured for: `bars_ui`, `pickers`, `options_bar`, `fs14_editor`, effects headless code, viewer UI, `pin_pipeline`, `ui_states`, `clipboard_menu` | cannot be recovered; the later cases keep their own red phase | note only |

## Visual parity with `$TS` (open, reported 2026-11-29)

- Cause: baselines were generated from this app, never compared with `$TS` (`git show 6f1119d1:apps/desktop/e2e/visual/mac/<id>.dark.png`).
- Fixed: the theme mode now overrides the OS preference (`Theme::apply`), so the app no longer paints light fills on a light-mode Mac.
- Still different: editor floating toolbar/options/bottom pills and dotted-grid canvas (S-ED-01); main window hotkeys page, nav icons, spacing (S-SHELL-01); other screens unchecked.
- Next: per-screen pass against the `$TS` PNGs, then a diff gate against them. Command: `cargo xtask e2e --suite visual_shell --suite visual_editor`.

### Design parity pass 1 (shell + editor chrome), 2026-11-29

- Done: shell title bar/nav/hotkeys panel and Tools popover; editor floating bars and dotted canvas. See `handoffs/design-parity.md`.
- NOT VERIFIED: the last full `cargo xtask ci` failed only in `visual_editor` (8 cases) because a macOS screen-recording permission prompt ("Visual Studio Code ... bypass the system private window picker") covered the app in the shots; `image_viewer_cases` passed on rerun. Dismiss the prompt yourself, then run `cargo xtask e2e --suite visual_editor --suite visual_shell` and `cargo xtask ci`.
- Still different from `$TS`: editor options-bar controls and status bar, S-ED-02..08, S-FX, S-PIN, S-VIEW (baselines regenerated, not compared); hotkey chips show D1..D5 vs `$TS` D0.

### C-32 (R7-01 any-machine parts), 2026-11-29

- NOT VERIFIED: implicit FTPS (libunftp has no implicit mode) and runs against real FTP/SFTP/SMTP/OAuth providers. Run `SX_REAL_SERVERS=1 cargo test -p sx-platform --features native-tests -- --include-ignored net_` against your own servers, then try each provider in the app.
- NOT VERIFIED: `net_cancel_mid_upload_stops_the_body` (pre-existing) is flaky on fast loopback. `cargo test -p sx-platform --features native-tests -- --include-ignored net_cancel_mid_upload`.

### C-17 (R1-11 tail), 2026-11-29

- NOT VERIFIED: native OCR, ML runtime and input hooks are `Unsupported` on macOS, so their contract suites (`contract::ocr_engine`, `ml_runtime`, `input_hooks`) ran only against the fakes. Run `cargo test -p sx-platform --features native-tests` on Windows and Linux.
- NOT VERIFIED: `Process::next_line` and the process/hotkey contracts on Windows and Linux (macOS ran them for real). `cargo test -p sx-platform --features native-tests -- process_streaming next_line hotkeys`.

### C-18 / C-19 (FFmpeg live supervision, headless recorder), 2026-11-29

- Verified with the real `/opt/homebrew/bin/ffmpeg`: `cargo test -p sx-feature-recording --test ffmpeg_live -- --ignored` (progress live, stop < 2.7 s).
- NOT VERIFIED: FFmpeg download/update over the real network, avfoundation device listing and recording the real screen (macOS screen-recording permission). Run `cargo xtask e2e` with the permission granted.
- NOT VERIFIED: recorder pieces listed under "Remaining gaps" in `handoffs/C-19.md` (countdown, first-frame deadline, hardware retry, GIF/two-pass, kernel commands). Windows/Linux capture is out of scope here.

### B-12 (R5-11 region overlay, partial), 2026-11-30

- NOT VERIFIED: overlay latency <= 150 ms, annotation in the overlay, and the visual comparison with `$TS` `s-cap-01.dark.png`. `cargo xtask e2e --suite capture_overlay` and compare shots with `git show 6f1119d1:apps/desktop/e2e/visual/mac/s-cap-01.dark.png`.
- NOT VERIFIED: overlays on Windows and Linux (live mode). Run the capture e2e there.
- Open gates: `cargo xtask ui-rule` (4) and `cargo xtask comments` (~80 in the new capture files).

### C-24 (R2-02/03/04 typed config), 2026-11-30

- NOT VERIFIED: ui-dom settings tests (12, UI layer); original-ShareX exports (D-13); fuzz target. Run `cargo +nightly fuzz run config_decode`, `cargo xtask fixtures --check`, `cargo xtask ci`.

### C-26..C-30 (R9-08, R9-09, R9-11, R9-02, fuzz), 2026-11-30

- NOT VERIFIED: native registry, shortcuts, macOS login item and a real browser talking to `sharex-native-host`. Run on Windows/macOS/Linux with the lane D native adapters: `cargo test -p sx-feature-integration` plus a manual browser check.
- NOT VERIFIED: the `integration` feature is not registered in `features/catalog` (needs the OS environment); `cargo xtask ci` was not run (parent rule).
- NOT VERIFIED: installers and in-place updates (Inno/MSI/pkg/AppImage): lane D packaging, `cargo xtask package`.
- NOT VERIFIED: a real ONNX background removal and a real AI provider call: `cd spikes/rs6-ocr-ml && cargo run --release --bin bgremove_static models/u2netp.onnx fixtures/bg-subject.png coreml`; provider calls need a key and network.
- NOT VERIFIED: fuzz for 10 minutes per target: `cd fuzz && for t in zip_safe sxcu config_decode sharex_json history_format native_message; do ASAN_OPTIONS=quarantine_size_mb=16:detect_odr_violation=0 cargo +nightly fuzz run $t corpus/$t seeds/$t -- -max_total_time=600 -rss_limit_mb=256 -timeout=1; done`.
- Open gates not caused by these cards: `cargo xtask layers` (sx-feature-tools-data -> sx-shell/sx-ui-kit), `ui-rule` (4, capture).

### B-35 (R8-03 recording wiring), 2026-11-29

- NOT VERIFIED: a real screen recording through `recording.*` (needs the macOS screen-recording permission and the recorder UI of B-36): `cargo xtask e2e` once B-36/B-40 land; manual: run the app, hotkey `ScreenRecorder`, pick a region, stop, check the file in `~/Documents/ShareX/Screenshots`.
- NOT VERIFIED: the app does not yet pass a `RecorderHost` (region overlay, abort question, after-capture window): `Recording::new` uses `HeadlessHost` (picks nothing) until B-36 calls `Recording::with_host` in `features/catalog`.

### B-12 update
- Not built: last-region memory, cursor warp, parked overlay windows, 150 ms latency measurement. Command to measure once built: `SHAREX_PERF=1 cargo xtask e2e --suite capture_overlay`.
- Not run: the visual comparison with `$TS` `s-cap-01.dark.png`.

### C-31 / macOS adapters / tools-image
- `launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/com.getsharex.sharex.plist` (the plist is only checked on the file system); a real Chrome/Firefox reading the native-messaging manifests.
- Windows/Linux integration adapters (registry, shortcuts, autostart `.desktop`): TODO.
- Model download from the real internet (tests use a local HTTP server and a fake client for the job); the `AnalyzeHost` window flow (pickers, window, clipboard, sound) needs the shell's `AnalyzeEnv`.
- Oracle corpora not exported: annotations, settings round-trips, per-destination upload request shapes, converter argv (pipeline, beautifier, metadata, uploader registry/helpers done). Needs the `oracle/export` worktree: `git worktree add .ts-oracle-wt oracle/export`, then write the exporter and a replay test per area.
- `parse_background_type`: Rust now follows the `$TS` (no trim); the C# original trims. Decide which wins.
- `cargo xtask ci` not run (per-scope checks only); `cargo xtask comments` still reports other crates' files (recording `ffmpeg_options`).

### B-42 / R9-01 OCR
- Real Tesseract recognition (`$TS ocr.test.ts`): `SHAREX_OCR_PACKS=<folder with eng.traineddata> cargo test -p sharex-desktop --features e2e --test ocr` (case not written: no engine on macOS yet, ADR 0014).
- Native macOS Vision engine, region selection hook, silent-mode toast: not built (listed in `handoffs/R9-01.md`).
- `ocr_packs` on Windows/Linux: `cargo test -p sharex-desktop --features e2e --test ocr_packs -- --test-threads=1`.

### B-13 (R5-18 capture e2e), 2026-11-29
- NOT VERIFIED: the active-monitor overlay case (ignored, no controllable cursor): add `platform.fake.cursor.set`, then `cargo test --profile e2e -p sharex-desktop --features e2e --test capture_overlay -- --test-threads=1`.
- NOT VERIFIED: job-level `NameFormatPatternActiveWindow` reaching the pipeline (settings -> `capture_bridge::pipeline_settings` is static).
- NOT VERIFIED: 20x repeat: `for i in $(seq 20); do cargo test --profile e2e -p sharex-desktop --features e2e --test capture_overlay -- --test-threads=1 || break; done`.
- NOT VERIFIED: gates on the new files: `cargo clippy -p sx-feature-capture -p sx-feature-tasks -p sharex-desktop --all-targets`, `cargo xtask comments`, `cargo xtask trace --card R5-18 --side e2e --verbose`.

### B-36 (R8-04 recorder UI), 2026-11-29
- NOT VERIFIED: real screen recording with the bar (needs macOS Screen Recording permission): `cargo run -p sharex-desktop` then start a region recording; no `$TS` visual comparison: `cargo xtask e2e --suite recording_bar` plus screenshots against `git show 6f1119d1:apps/desktop/e2e/visual/mac/<id>.dark.png`.
- NOT VERIFIED: setup bar, FFmpeg options window and downloader as real windows (not registered yet).
- NOT STARTED: B-37, B-38, B-39 (OI-B2: FFmpeg frame extraction through the process seam), B-40, B-41.

### B-43 (R9-02 background remover and analyze image windows), 2026-11-29
- NOT VERIFIED: a real ONNX background removal (the ML runtime is not wired; `PlatformProcess` always errors): `sx tools_image.remover.run` with a model installed.
- NOT VERIFIED: a real provider call from Analyze: `cargo run -p sharex-desktop`, store a key, press Analyze.
- NOT VERIFIED: option persistence (behaviour switches and AI options are in memory only).
- NOT VERIFIED: the region hook (`NoRegion` in `apps/desktop/src/image_tools_host.rs`), so auto-region does nothing.
- NOT VERIFIED: the options window at its real 480x360 size (kittest uses 480x720; the e2e checks the pinned footer).

## B-37 scrolling capture (update)
- Real scrolling capture on macOS (screen-recording permission, scroll injection): not implemented/not run. Command once built: `cargo xtask e2e --suite scrolling_capture`.
- Visual comparison with `$TS` shots, S-CAP-04 border window: not done.

## B-36 (update)
- Setup, FFmpeg options and downloader windows are now registered (`apps/desktop/src/recorder_host.rs`) but have no kittests for their `WindowContent` wrappers; the options window starts from defaults and downloader progress is indeterminate.

## B-38 (R8-06 auto capture window)
- Real shots through `FileShotSink` and the tray hide hook need the Screen Recording permission and a display:
  `cargo run -p sharex-desktop` then open Auto capture and Start. Visual comparison against `$TS` not done.

## B-30 (R7-13) partial
See handoffs/R7-13.md. e2e gaps: F-UP-11, F-UP-17, F-TASK-27 (`cargo xtask trace --card R7-13 --side e2e --verbose`). Not built: server trust prompt (S-NEW-10), email/YouTube windows, drop-window e2e (needs a drop injection hook), OAuth token write-back, `$TS` shot comparison of the new windows, image-clipboard preview e2e (fake clipboard has no files/image-by-bytes hook). `cargo clippy -p sharex-desktop --features e2e --all-targets -- -D warnings` fails only on `image_host.rs` (too many arguments, another lane).

## B-44 (R9-03)
See handoffs/R9-03.md. Mouse highlighter success path and overlay click-through (macOS has no global mouse hook): `cargo run -p sharex-desktop` on Windows. Real Screen Recording permission and Retina scale for the screen picker/ruler: manual run. Colour persistence (in-memory settings) and the highlighter options from settings: not wired.

## B-39 (R8-07/R8-08) video tool windows
- Real playback, trimming and GIF export with the real windows and FFmpeg: `cargo run -p sharex-desktop`, open Video player / Video trimmer / GIF maker. Needs a display and a video file; not run.
- e2e for the six windows (owned by B-41): `cargo xtask e2e --suite video_tools` (suite not written yet).
- Visual comparison against the `$TS` shots: not done.

## B-39 follow-up (e2e)

- E2E for thumbnailer, trimmer, player, GIF maker/trimmer, scrolling and auto-capture windows: not written. Command once written: `cargo xtask e2e --suite video_tools`.
- Real screen capture (recording, scrolling) needs the macOS screen-recording permission: `cargo xtask e2e --suite recording_bar` with a real capture source.

## C-31 remainder (R0-09)
Request shapes are replayed against a recording fake, not the real services: no destination was called over the network. Flickr (OAuth nonce/signature) and the random-dependent bodies of PrivateBin and Immich are not compared byte for byte. Command: `cargo test -p sx-uploaders --test oracle_requests`; live checks need each service's credentials.

## B-39 update 2

- Cancel / failure paths of the six video windows in e2e; run once written: `cargo xtask e2e --suite video_tools`.
- Visual comparison of the six windows vs `$TS` shots: `cargo xtask e2e --suite video_tools` plus a manual diff.

## B-45 (R9-04) QR, hash, metadata, indexer
- QR screen and region scan on a real display: the region overlay is not wired (no region picker given to the tools), scan-screen reads the first display only. Command: `cargo run -p sharex-desktop`, Tools > QR code > Scan screen.
- macOS screen-recording permission and Retina scale for QR scan: manual run on a real Mac.
- Strip metadata on real JPEG/PNG with Exif from a camera: only fixture files were stripped. Command: `cargo test -p sx-feature-tools-data --test metadata_ui`, then a manual strip of a camera photo.
- Windows and Linux e2e runs of `tools_data_windows`: `cargo test -p sharex-desktop --features e2e --test tools_data_windows`.

## B-31 (R7-14) history windows
- Job to window: FIXED. History subscribes to the `ShellJob` event (moved to `sx-contracts`) and enqueues `history.open_window`; e2e `history_windows` (4 cases, job and command paths) passes. A manual tray > History run is still NOT VERIFIED.
- Real thumbnails (placeholders drawn), import / edit-item / image-settings overlays, drag-out, title-bar count, search suggestion popup (logic is tested), image batch paging: not built.
- Visual comparison with `$TS` s-hist-01 / s-hist-02 shots: not done. Command: `cargo xtask e2e --suite history_windows` then view against `git show 6f1119d1:apps/desktop/e2e/visual/mac/s-hist-01.dark.png`.
- The new `hist-*` keys exist only in `en.ftl`; other 28 locales untouched (run the i18n parity check).
- `cargo xtask trace --card R7-14 --side e2e --verbose` still lists F-HIST e2e ids as missing: those cases belong to B-34 (R7-17 history e2e). Command: `cargo xtask trace --card R7-14 --side e2e --verbose`.

## B-40 / B-41

- B-40 e2e (7 files, 43 cases) not written: `cargo xtask e2e --suite <recording suites>` once ported; real recording needs the macOS screen-recording permission.
- B-41 remainder (~45 of 55 cases), scroll loop with real window (Accessibility + Screen Recording): `cargo xtask e2e --suite scrolling`.
- E2E-REPORT.md rows for the Rust suite names `auto_capture`, `scrolling`: run `cargo xtask e2e --suite auto_capture` / `scrolling` (the report names `auto_capture_timing.rs` etc. are not created).

## B-48 (R9-07) actions toolbar, quick task editor, print

- Real OS printing: the desktop uses `UnavailablePrinter` (every print reports "not available"); `DevicePrinter` is tested over a fake `PrintDevice`. Command on each OS once a device exists: `cargo test -p sx-feature-print` plus a manual print to a PDF printer.
- `SendImageToPrinter` of the tasks pipeline still uses the platform `Printer`; the options window is not wired into it. Command: `cargo test -p sx-feature-tasks`, then a manual capture with that after-capture task.
- Toolbar and quick task settings are in memory on the desktop (no persistence into the settings document; `ActionsToolbarPosition` is not stored). Command: `cargo test -p sharex-desktop --lib toolbar_host`, then change a flag, restart and check.
- Real strip window behaviour (drag, always on top, saved position, OS file drop, the menu in the 480x64 viewport): only kittest-verified. Command: `cargo xtask e2e --suite shell_quick_windows` after the 20 R9-07 `#[ignore]` cases (`cov_c_toolbar`, `shell_quick_windows`, `shell_toolbar_drop`, `visual_shell`, `shell_tray_menu`) are ported to the channel; their ignore reasons and E2E-REPORT rows were updated to say so.
- Strip job run and dropped-file upload reach the kernel as `jobs.run` through the shell inbox: not run end to end. Command: manual click on a strip button in the desktop app.
- `cargo test -p sx-catalog --test desktop_ports` fails `runs_a_job_command_with_the_default_settings_and_an_existing_file` (`tasks.job_file` vs `job.FileUpload@R7-04`): not caused by B-48 (no toolbar or print feature is in that kernel), owned by whoever changed the FileUpload job handler.
- The other 28 locales have no `toolbar-*`, `quick-*`, `print-*` keys (en only): run the i18n parity check when they are added.
- Icons `LayoutDashboard` and `ClipboardCheck` are missing from the icon set and map to `AppWindow` and `ClipboardPaste`.
- B-32 (R7-15): remote storage browser window, commands and the FTP/SFTP/S3 sessions are not built (model and service only); watch folders are not run on real files end to end (B-34). Details and commands: `docs/plan/migrations_rust/handoffs/R7-15.md`.

- B-40 (2026-11-29): recorder setup bar, FFmpeg options window and FFmpeg-missing prompt have no e2e. Finding: `RecorderSetupWindow` and `FfmpegOptionsWindow` (features/domain/recording/src/ui/window.rs) define no `wants_open`, and no code path opens them (the recording job does not route through the setup bar when `ScreenRecordShowBar` is on), so a real e2e cannot reach them until an opener is wired. Command once wired: `cargo xtask e2e --suite recording_setup`.
- B-40/B-41 flakiness (2026-11-29): one run of `cargo xtask e2e --suite video_tools` (gif maker) and `--suite recording_bar` (all 5) failed while other agents were rebuilding; reruns passed 6/6 and 5/5. Cause not diagnosed (artifacts in target/e2e/failures were empty of log text).

- B-46 (R9-05, 2026-11-29): image batch tool e2e ran on macOS only. Windows/Linux: `cargo test -p sharex-desktop --features e2e --test tools_image_batch_windows -- --test-threads=1`. The combined picture's hand-over to the real after-capture workflow is only checked by the window message (FileCaptured emitted); the before/after preview slider of the comparer is not built (result-only preview).
