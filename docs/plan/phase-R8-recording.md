# Phase R8 · Recording and advanced capture

**Goal:** FFmpeg management, devices and system audio per OS, the screen recorder (video, GIF, audio-only), the
recorder UI, scrolling capture, auto capture and the video tools.

**Gate:** a 30 s 1080p30 recording and a GIF on three OSes in CI (lavfi source, real FFmpeg) and on hardware (manual
evidence); system audio captured on each OS where available; pause/stop/abort semantics as flow 11; R8-09 and R8-10
green; trace enforce for owned ids.

**Verification (every card, every task):** convention §17.2 — criteria → strongest method → real command and output →
edge cases → PASS / FAIL / NOT VERIFIED, then full build + `cargo xtask ci` + trace with counts; the table goes in the
handoff. A card with a FAIL is not done; NOT VERIFIED makes it `partial`.

**Waves:** 1 → R8-01, R8-02 · 2 → R8-03, R8-05, R8-06, R8-07 · 3 → R8-04, R8-08 · 4 → R8-09, R8-10.

---

### R8-01 · FFmpeg management: discovery, download, verify, update, custom path; process supervision
- **Lane:** FEAT · **Size:** M · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R2-10, R2-11, R7-01, R5-01 · **Unblocks:** R8-03, R8-07, R8-08 · **Parallel-safe with:** R8-02
- **Ports:** P6-01
- **Port from:** `$TS packages/core/src/services/ffmpeg-service.ts`, `packages/node/src/{ffmpeg-installer,node-ffmpeg-runner}.ts`, `apps/desktop/src/main/adapters/ffmpeg-ui.ts`, E2E `ffmpeg-missing`, `w3-tools-b-ffmpeg-download`; `docs/reseach/spikes/S3-ffmpeg.md`; D14, X10
- **Creates / modifies:** `features/domain/recording/src/ffmpeg/**`
- **Covers:** F-REC-* (FFmpeg rows), FS-11-* (setup) unit side
- **Steps:** 1. Discovery order (custom path, app data, PATH), version check, download per OS source with SHA-256 and size limit, extraction (`libs/zip-safe` / tar.xz), update check; 2. supervision job: spawn via `ProcessRunner`, parse progress into a cell, cancel = kill tree.
- **Acceptance:** [ ] `$TS` tests ported; download verified against a local mirror in tests
- **Verify:** `cargo test -p sx-feature-recording -- ffmpeg`
- **Out of scope:** —

### R8-02 · Media devices and system audio per OS
- **Lane:** PLAT · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R1-11, R2-11 · **Unblocks:** R8-03 · **Parallel-safe with:** R8-01
- **Ports:** P6-02, P6-06a
- **Port from:** `$TS packages/node/src/{media-device-sources,system-audio-source}.ts`, `packages/core/src/services/media-device-service.ts`, `apps/desktop/native/macos/sharex-audio.swift`
- **Creates / modifies:** `crates/platform/src/native/*/{media,system_audio}.rs`
- **Covers:** —
- **Steps:** 1. Device lists (DirectShow/WASAPI names on Windows, AVFoundation on macOS, PulseAudio/PipeWire on Linux), FFmpeg device-list parsing as fallback; 2. system audio: WASAPI loopback (Windows), ScreenCaptureKit audio (macOS 13+, in process via `objc2`, replacing `sharex-audio.swift`), PulseAudio/PipeWire monitor (Linux), fed to FFmpeg through a pipe.
- **Acceptance:** [ ] Native contract tests; manual evidence of system audio per OS
- **Verify:** native tests per OS
- **Out of scope:** —

### R8-03 · `recording` feature: recorder state machine, GIF, audio/mic/camera, Wayland backend
- **Lane:** FEAT · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R8-01, R8-02, R2-16, R5-11 · **Unblocks:** R8-04, R8-09 · **Parallel-safe with:** R8-05..R8-07
- **Ports:** P6-03, P6-06, P6-07
- **Port from:** `$TS packages/core/src/services/recording-service.ts`, `features/recording/`, `apps/desktop/src/main/{recorder-windows,recorder-setup-host}.ts`, tests `recording/`; `docs/flow/11-screen-recording.md` (incl. §7 losses/substitutes table, X7)
- **Creates / modifies:** `features/domain/recording/src/{state,commands,jobs}.rs`
- **Covers:** F-REC-*, FS-11-* unit side
- **Steps:** 1. Start (region via overlay in record mode, active window, custom region), countdown, start delay, fixed duration, pause (segment + concat), stop, abort (confirm, delete partial only on abort), restart; 2. GIF two-pass; audio-only; mic, system audio, camera overlay; 3. **Wayland backend** replacing the `$TS` MediaRecorder fallback (P6-07): portal ScreenCast + PipeWire stream into FFmpeg (or GStreamer if FFmpeg lacks a PipeWire source on the target distro) — record the choice in the handoff with evidence; 4. `FileCaptured` → normal pipeline.
- **Acceptance:** [ ] `$TS` recording-service tests ported; FS-11 tagged; lavfi recording test in CI
- **Verify:** `cargo test -p sx-feature-recording`
- **Out of scope:** UI

### R8-04 · Recorder UI: recorder bar, region border, countdown, setup bar, FFmpeg options window
- **Lane:** UI · **Size:** L · **Fit:** local-any · **Depends on:** R8-03, R5-06 · **Parallel-safe with:** R8-08
- **Ports:** P6-04, P6-05
- **Port from:** `$TS ui-dom/src/recording/*`, `ui-dom/src/settings/ffmpeg/*`; screens S-REC-01..03
- **Creates / modifies:** `features/domain/recording/src/ui/**`
- **Covers:** S-REC-01..03
- **Steps:** 1. Recorder bar (timer, pause, stop, abort), region border viewport, countdown, setup bar; 2. FFmpeg options window (sources, codecs, presets, custom command, test). Viewports created on first recording and released after 10 idle minutes (`$TS` DP-6 b).
- **Acceptance:** [ ] In-process tests per state
- **Verify:** `cargo test -p sx-feature-recording --features ui`
- **Out of scope:** —

### R8-05 · Scrolling capture
- **Lane:** FEAT · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R3-17, R5-03, R5-11 · **Unblocks:** R8-10 · **Parallel-safe with:** R8-03
- **Ports:** P6-08
- **Port from:** `$TS packages/core/src/services/scrolling-capture-service.ts`, `apps/desktop/src/main/{scrolling-host,adapters/fake-scroll}.ts`, `ui-dom/src/capture/scrolling/*`; screens S-CAP-03, S-CAP-04; `docs/flow/12-scrolling-and-auto-capture.md`
- **Creates / modifies:** `features/domain/scrolling/**`
- **Covers:** F-SCR-*, FS-12-* (scrolling), S-CAP-03, S-CAP-04
- **Steps:** 1. Window selection, scroll loop as one cancellable I/O job with progress, stop conditions, stitch on the CPU pool; 2. window + region border UI.
- **Acceptance:** [ ] `$TS` tests ported; FS-12 tagged
- **Verify:** `cargo test -p sx-feature-scrolling`
- **Out of scope:** —

### R8-06 · Auto capture
- **Lane:** FEAT · **Size:** S · **Fit:** local-any · **Depends on:** R5-10 · **Parallel-safe with:** R8-05
- **Ports:** P6-09
- **Port from:** `$TS packages/core/src/services/auto-capture-service.ts`, `ui-dom/src/capture/auto-capture/*`; screen S-CAP-05
- **Creates / modifies:** `features/domain/auto-capture/**`
- **Covers:** F-AUTO-*, FS-12-* (auto), S-CAP-05
- **Steps:** 1. Timer via the scheduler (origin `Timer`), repeat time, duration limit, region, start/stop UI.
- **Acceptance:** [ ] `$TS` tests ported (fake clock)
- **Verify:** `cargo test -p sx-feature-auto-capture`
- **Out of scope:** —

### R8-07 · Video tools A: video converter and video thumbnailer
- **Lane:** FEAT · **Size:** M · **Fit:** local-any · **Depends on:** R8-01, R2-17 · **Parallel-safe with:** R8-08
- **Ports:** P6-10, P6-12
- **Port from:** `$TS packages/core/src/services/{video-tools-service,video-thumbnailer-service}.ts`, `ui-dom/src/tools/{video-converter,video-thumbnailer}/*`, `apps/desktop/src/main/{video-tools-host,video-tools-windows}.ts`; screens S-TOOL-14, S-TOOL-16
- **Creates / modifies:** `features/domain/tools-video/src/{converter,thumbnailer}/**`
- **Covers:** F-T-* (video converter/thumbnailer), S-TOOL-14, S-TOOL-16
- **Steps:** 1. Option models → argv (`libs/ffmpeg`), progress, output handling, after-task upload; 2. windows.
- **Acceptance:** [ ] `$TS` tests ported; in-process UI tests
- **Verify:** `cargo test -p sx-feature-tools-video -- converter thumbnailer`
- **Out of scope:** —

### R8-08 · Video tools B: video trimmer, video player, GIF maker, GIF trimmer
- **Lane:** FEAT · **Size:** L · **Fit:** local-any · **Depends on:** R8-01, R3-03, R2-17 · **Parallel-safe with:** R8-07
- **Ports:** P6-11, P6-13
- **Port from:** `$TS packages/core/src/services/gif-tools-service.ts`, `features/tools/{video-trimmer,gif-maker,gif-trimmer}/`, `ui-dom/src/tools/{video-trimmer,video-player,gif-maker,gif-trimmer}/*`, `apps/desktop/src/main/media-protocol.ts`; screens S-TOOL-15, S-TOOL-17..19
- **Creates / modifies:** `features/domain/tools-video/src/{trimmer,player,gif}/**`
- **Covers:** F-T-* (trimmer, player, GIF tools), S-TOOL-15, S-TOOL-17..19
- **Steps:** 1. **Video playback without a browser**: frames decoded by FFmpeg (`rawvideo` pipe, keyed and cancellable) into textures with A/V sync, audio through `rodio` — or `$ORIG`'s behaviour re-checked: if the original player is a thin wrapper, match its feature set only; record the choice in an ADR; 2. trimmer (frame-accurate preview, cut), GIF maker (frames → palette → GIF), lossless GIF trimmer.
- **Acceptance:** [ ] `$TS` tests ported; playback smooth at 1080p30 on reference machines
- **Verify:** `cargo test -p sx-feature-tools-video -- trimmer player gif`
- **Out of scope:** —

### R8-09 · E2E: screen recording
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R8-03, R8-04, R5-07 · **Unblocks:** R8 gate · **Parallel-safe with:** R8-10
- **Ports:** P6-14
- **Port from:** `$TS apps/desktop/e2e/{recording,recording-options,recorder-setup,cov-b-recorder,cov-c-ffmpeg-options,ffmpeg-missing,w3-tools-b-ffmpeg-download}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/recording/*.rs`
- **Covers:** FS-11-*, S-REC-01..03 (E2E side)
- **Steps / Acceptance / Verify:** as R5-16 (`--filter recording`), with real FFmpeg (lavfi) and the fake FFmpeg for error paths
- **Out of scope:** —

### R8-10 · E2E: scrolling capture, auto capture, video tools
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R8-05..R8-08, R5-07 · **Parallel-safe with:** R8-09
- **Ports:** P6-15
- **Port from:** `$TS apps/desktop/e2e/{capture-scrolling,auto-capture-timing,cov-b-auto-capture,cov-b-scrolling,cov-b-gif-maker,cov-b-gif-trimmer,cov-b-video-*,tools-video,w3-tools-a-video,w3-tools-b-video}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/{scrolling,video_tools}/*.rs`
- **Covers:** FS-12-*, FS-15-* (video §10), S-CAP-03..05, S-TOOL-14..19 (E2E side)
- **Steps / Acceptance / Verify:** as R5-16 (`--filter scrolling video`)
- **Out of scope:** —
