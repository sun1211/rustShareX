# Progress

What actually exists, written as work lands. In direct mode (README §9) every session appends a section.

## Format

```md
## 2026-MM-DD · <slice> · <agent>
- **Commits:** <first>..<last>
- **Cards done:** R2-05, R2-06 (STATUS rows updated with hashes)
- **Cards partial:** R2-02 — missing: Print and Proxy sections (Notes list them)
- **Evidence:** `cargo test -p sx-name-pattern` → 41 passed; oracle 512/512; `$TS` cases 41 → 41 (per-task table in
  the handoff, convention §17.2)
- **Full run:** build ok · `cargo xtask ci` ok · tests N passed / 0 failed / M ignored · trace green
- **NOT VERIFIED:** none | <task> — owner runs `<exact command>`
- **`$TS` vs original differences found:** …
- **Deviations / decisions:** …
- **Next:** …
```

## Log

### 2026-11-22 · Branch and plan · claude-cli

- Branch `rust_migrate` created from `main` @ `6f1119d1` (`$TS` v1.1.0).
- Removed the TypeScript/Electron project from this branch (apps, packages, tools, spikes, fixtures, JS tooling, CI,
  TS docs); it stays complete on `main`. Kept: `docs/reseach/` (without `shareX_old/`: `$ORIG` is read from `6f1119d1`), `docs/flow/`, `docs/design/`,
  `docs/review/sharex-functionality-inventory.md`, `docs/review/sharex-settings-reference.md`, `LICENSE`.
- Written: `docs/architect.md`, `docs/convention.md`, `docs/testing.md`, `docs/adr/`, `docs/plan/**` (152 cards),
  `CLAUDE.md`/`AGENTS.md` for Rust.
- No code. Next: owner review of [`00-migration-report.md`](00-migration-report.md) §8 decisions, then R0-01 and R0-02.

### 2026-11-26 · R0-01 workspace scaffold · copilot-cli

- **Cards partial:** R0-01 — missing: Windows/Linux runs (macOS arm64 verified).
- **Evidence:** `cargo xtask ci` exit 0; `cargo test -p xtask` 5 passed; `orig-check` pass + 3 failure paths shown (handoffs/R0-01.md).
- **NOT VERIFIED:** Windows/Linux — owner runs `cargo build --workspace && cargo test --workspace`.
- **Next:** R0-02 (ADRs), then R0-03..R0-06 (xtask checks), R1-01 (contracts).

### 2026-11-26 · R0-02, R0-04, R0-06, R0-03 · copilot-cli

- **Cards done:** R0-03, R0-04, R0-06. **Partial:** R0-02 (ADRs Proposed, owner acceptance pending).
- **Evidence:** `cargo xtask ci` exit 0; xtask tests 25 passed / 0 failed; each checker shown failing on a violation and passing on the workspace (handoffs R0-02/03/04/06).
- **NOT VERIFIED:** `cargo deny check advisories` (network).
- **Next:** R0-05 (trace/status/port-count), R0-07 (CI), then R1.

### 2026-11-26 · R0-05 trace checker · copilot-cli

- **Cards done:** R0-05 (`trace`, `status`, `port-count`, ADR 0018 Proposed, `docs/testing-matrix.md`).
- **Evidence:** `cargo xtask ci` exit 0; xtask tests 41 passed; `trace --check-ports` 217 `$TS` cards mapped or dropped.
- **Note:** F-id count 468 (ranges expanded) vs 410 in the plan text.
- **Next:** R0-07 (CI workflows), R0-08/09 (fixtures, oracle), then R1.

### 2026-11-26 · R0-07 CI workflows · copilot-cli

- **Cards partial:** R0-07 (workflows parse; `cargo xtask ci`, nextest 41 passed, `deny advisories` ok locally; GitHub runs NOT VERIFIED).
- **Next:** R0-08/R0-09 fixtures and oracle, then R1.

## R0-08 fixtures (partial)
Copied `$TS` fixtures, wrote manifests, `xtask fixtures` (check, gen, fetch, fake-ffmpeg). Gaps: originals, ts-install. See handoffs/R0-08.md.

## R0-09 oracle corpus (partial)
Exporters on `oracle/export` (0e6b80d1): 2112 naming, 336 ffmpeg argv, 914 effect goldens; reproducible. See handoffs/R0-09.md.

## R1-12 Error and message conventions (done)
contracts: 10 unit tests + 1 doctest green (all 18 TS redact cases, describe table, http mapping).

## R1-02 libs/geometry: coordinate spaces and conversions (done)
geometry: 10 tests green (7 ported, 1 rounding parity, 2 proptests).

## R1-01 Contracts: ids, origins, OS, capabilities, job catalog, flags, events, shared slices (done)
contracts: 19 unit tests green; xtask contracts ok (31 scanned); ci exit 0.

## R1-03 Kernel A: Command, registry, Feature, KernelBuilder (done)
R1-03 kernel A: commands, registry, features, builder; 13 tests.

## R1-04 Kernel B: store, slices, transactions, read view, documents, blobs (done)
R1-04 kernel B: store, documents, blobs; 9 tests plus a mutation check.

## R1-05 Kernel C: dispatcher pipeline, policy, queue, panic guard (done)
R1-05 dispatcher: 15-step pipeline, policy, queue, panic guard; 15 tests plus a mutation check.

## R1-06 Effects, jobs, inbox, scheduler (done)
R1-06 done: 15 tests, mutation check on accept failed 4 tests then restored.

## R1-07 Event bus, undo, contributions (done)
R1-07 done: 16 tests, mutation (redo not cleared) caught.

## R1-08 i18n, persist, observe (done)
R1-08 done: 18 tests, mutation (path allow-listed) caught, xtask i18n negative test caught 5 problems.

## R1-10 Platform traits A + fakes + contract suites: files, system, shell (partial)
R1-10 partial: 17 platform tests + FsWriter test pass; mutation (single-instance lock ignored) caught.

## R1-11, R2-01, R2-05, R2-08, R2-10, R2-11, R2-16
R1-11 partial (28 platform tests; hotkey fake bug found and fixed). R2-01 done (36+2 tests, 288 fixtures). R2-05 partial (oracle 2112/2112). R2-10/R2-11 done (oracle 336/336). R2-08, R2-16 partial. `cargo xtask ci` green, 457 tests.

## R0-01 Workspace scaffold (partial)
macOS arm64 verified; Windows+Linux NOT VERIFIED

## R0-02 ADRs 0001–0005, dependency register, docs index (partial)
ADR 0001,0002,0003,0005 written as Proposed: owner acceptance pending

## R0-03 `xtask` structural checks: layers, boundaries, contracts, duplicates, deny (done)
666dd0b8

## R0-04 Comment checker (convention §7.1) and its four enforcement points (done)
5b5b3412

## R0-05 Traceability checker `xtask trace` and the Ports rule (done)
a362ad87

## R0-06 UI rule checker (convention §8) (done)
65508071

## R0-07 CI workflows and PR template (partial)
Workflows written + local commands green; 3-OS runs NOT VERIFIED

## R0-10 Spike RS1: egui multi-viewport overlays and capture latency (partial)
macOS arm64; see handoffs/R0-10.md

## R0-11 Spike RS2: raster engine parity and performance (done)
macOS arm64; see handoffs/R0-11.md

## R0-12 Spike RS3: tray, global hotkeys, menus, single instance with eframe (partial)
macOS arm64; see handoffs/R0-12.md

## R0-13 Spike RS4: text, fonts, RTL and complex scripts in egui; Fluent (partial)
macOS arm64; see handoffs/R0-13.md

## R0-14 Spike RS5: control channel, AccessKit inspection, input injection, screenshots (partial)
macOS arm64; see handoffs/R0-14.md

## R0-15 Spike RS6: OCR engines and ONNX runtime (partial)
macOS arm64; see handoffs/R0-15.md

## R0-16 Spike RS7: network stack, cancellation and progress (partial)
macOS arm64; see handoffs/R0-16.md

## R0-17 Spike RS8: start-up, memory and size baseline vs `$TS` (partial)
macOS arm64; see handoffs/R0-17.md

## R1-09 Kernel G: test kit and robustness harness (done)
see STATUS row

## R2-01 `libs/sharex-json`: Newtonsoft-compatible JSON conventions (done)
see STATUS row

## R2-02 `libs/config` A: ApplicationConfig schema, defaults, migrations (partial)
schema+normaliser+migrations done; typed serde structs missing

## R2-03 `libs/config` B: TaskSettings, effective settings, workflows, quick tasks (partial)
see handoffs/R2-03.md

## R2-04 `libs/config` C: UploadersConfig with secret split; personal folder and backup rules (partial)
see handoffs/R2-04.md

## R2-05 `libs/name-pattern` and file-name rules (partial)
see STATUS row

## R2-06 `libs/tokens` and `libs/color` (done)
see STATUS row

## R2-07 `libs/zip-safe`: `.sxb` and `.sxie` containers (partial)
see STATUS row

## R2-08 `libs/http-codec`: multipart, query, SigV4, OAuth 1.0a, OAuth 2 + PKCE flows (partial)
see STATUS row

## R2-09 `libs/history-format`: legacy history readers, row mapping, filters (done)
see STATUS row

## R2-10 `libs/ffmpeg` A: `ArgumentBuilder` and every argv (done)
see STATUS row

## R2-11 `libs/ffmpeg` B: progress, device-list and version parsers (done)
see STATUS row

## R2-12 `libs/metadata`: readers and stripper (done)
see STATUS row

## R2-13 `libs/cli-args` and `libs/native-message` (done)
see STATUS row

## R2-14 `libs/pipeline-plan`: pure task pipeline planning (done)
macOS arm64; see handoffs/R2-14.md

## R2-15 `libs/hotkeys-model`: key model, per-OS defaults, conflicts (done)
see STATUS row

## R2-16 `libs/capture-math` and `libs/recording-model` (partial)
see STATUS row

## R2-17 `libs/tools-data`: non-image tool logic (done)
12 modules; raster/ffmpeg/OCR engine not verified

## R2-18 `libs/menu-model`: main menu, tray menu, actions toolbar, quick task menu (done)
macOS arm64; see handoffs/R2-18.md

## R3-01 `libs/raster`: the drawing engine wrapper (done)
macOS arm64; see handoffs/R3-01.md

## R3-02 Golden-image harness in `crates/test-support` (done)
see STATUS row

## R3-03 `libs/codecs`: encode/decode, prepare image, GIF encoder and quantizers (done)
macOS arm64; see handoffs/R3-03.md

## R3-04 `libs/effects` framework: catalog, parameters, presets, `.sxie`, legacy model (done)
macOS arm64; see handoffs/R3-04.md

## R3-05 Effects: Adjustments (32) (done)
38 tests, goldens replayed

## R3-06 Effects: Manipulations (34) (done)
32 effects; 37 tests; $TS has 32 not 34

## R3-07 Effects: Drawings (13) and drawing helpers (done)
28 tests; snowflakes golden loose; text effects pass through (no typefaces)

## R3-08 Effects: Filters batch 1 (31) (done)
filters_1: 20 tests

## R3-09 Effects: Filters batch 2 (31) (done)
filters_2: 23 tests

## R3-10 Effects: Filters batch 3 (31) (done)
filters_3: 12 tests

## R3-11 Effects: Filters batch 4 (31) (partial)
batch 4 effects + 26 tests pass; goldens replay; handoffs/R3-11.md MISSING (review 2026-11-27)

## R3-12 Effects: Filters batch 5 (29) (partial)
batch 5: 22 tests; golden replay ignored: stained_glass_border, starfield_border, windows11_window(max) differ from oracle; handoffs/R3-12.md MISSING

## R3-13 Legacy `ImageEffectsLib` effects (51), 1:1 (partial)
51 legacy effects registered, 57 tests; parts 1-3 have no $ORIG goldens except Part 2 Outline; pixel parity NOT VERIFIED

## R3-14 `libs/beautify`: background panel, watermark, thumbnails (done)
macOS arm64; see handoffs/R3-14.md

## R3-15 `libs/annotations`: 19 annotation models and renderers, insertion assets (done)
macOS arm64; see handoffs/R3-15.md

## R3-16 `libs/editor-core`: tools, interaction state machine, history, image operations (partial)
editor-core core, geometry, options, toolbar: 78 tests; F-ED-29 trace gap

## R3-17 `libs/stitching` and `libs/tools-image` (done)
84 tests, 5 goldens; WebP lossless only (update dependencies.md)

## R3-18 Imaging benchmarks and budgets (done)
286 criterion rows (codecs, 281 effects, annotations) held by `cargo xtask budget`; Rust is 2.6x-27x faster than `$TS`; see handoffs/R3-18.md

## R4-01 `features/core/settings`: load, save, backups, `.sxb`, reset, policies (done)
macOS arm64; see handoffs/R4-01.md

## R4-02 Import an existing install (original ShareX and `$TS`) and secret migration (done)
macOS arm64; see handoffs/R4-02.md

## R4-03 Core features: notifications, recent, logs, appearance, permissions (done)
see handoffs/R4-03.md

## R4-04 `workflows` and `hotkeys` features (done)
macOS arm64; see handoffs/R4-04.md

## R4-05 `jobs` feature: the job table and dispatch of the 81 jobs (partial)
macOS arm64; see handoffs/R4-05.md

## R4-06 `tasks` A: queue, states, interaction, stop, retry (done)
macOS arm64; see handoffs/R4-06.md

## R4-07 `tasks` B: image steps, encode, save, persist-before-risk, recovery folder (done)
20 tests, I16; hooks for R3-13 behind PipelineHooks

## R4-08 `tasks` C: file and text jobs, completion, clipboard formats, delete rule (partial)
24 tests, I17; upload-then-delete needs R7-05

## R4-09 `history` feature (done)
headless crate; native SQLite not verified

## R4-10 `recovery` core feature: recovery folder and crash recovery (done)
headless; see handoffs/R4-10.md

## R4-11 `actions` feature: external programs (done)
headless; see handoffs/R4-11.md

## R4-14 `update` feature: update check logic (done)
24 tests; real feed NOT VERIFIED

## R5-01 Native platform A: files, paths, launcher, processes, sound, single instance, policies, dialogs, history DB (partial)
macOS only: native shell, 30 tests with native-tests; Windows/Linux NOT VERIFIED

## R5-02 Native platform B: displays, screen capture, cursor, wallpaper (incl. Wayland portal) (partial)
macOS only: displays, capture, cursor, wallpaper, windows, permissions, clipboard

## R5-03 Native platform C: windows, input, permissions, clipboard (partial)
macOS only; InputHooks, control_at not implemented

## R5-04 Native platform D: global hotkeys, tray, secure store (partial)
macOS only: desktop shell, single instance, tray, hotkey conflict

## R5-05 `crates/ui-kit`: theme tokens, fonts, icons, widgets, accessibility ids (partial)
theme, fonts, icons, a11y ids, Button/Checkbox/Switch/ProgressBar; kit_tests.rs not wired yet

## R7-01 Native network clients: HTTP, FTP/FTPS, SFTP, SMTP, OAuth loopback, trust store (partial)
native HTTP (ureq+rustls) and ftp/sftp/smtp/oauth modules compile; see handoff for verified parts

## R7-02 `libs/uploaders` framework: registry, types, filters, validation, errors (partial)
macOS arm64; see handoffs/R7-02.md

## R7-03 `libs/sxcu`: custom uploader engine (partial)
see handoffs/R7-03.md

## R8-01 FFmpeg management: discovery, download, verify, update, custom path; process supervision (partial)
headless slice; see handoffs/R8-01.md

## R8-02 Media devices and system audio per OS (partial)
headless slice; see handoffs/R8-02.md

## R8-06 Auto capture (partial)
headless slice; see handoffs/R8-06.md

## R8-07 Video tools A: video converter and video thumbnailer (partial)
headless slice; see handoffs/R8-07.md

## R8-08 Video tools B: video trimmer, video player, GIF maker, GIF trimmer (partial)
headless slice; see handoffs/R8-08.md
