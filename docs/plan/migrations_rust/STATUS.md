# Status board (Rust migration)

One row per card. Change **only your row** (AGENT_PROTOCOL §6). Status values: `todo`, `in-progress`, `blocked`,
`in-review`, `done`, `partial` (direct mode, missing items in Notes), `dropped` (owner only).

Regenerate after adding or editing cards with `cargo xtask status` (card R0-05; until then this table was generated
from the phase files by a one-off script). **Ports** = `$TS` cards whose ids the card owns.

| Phase | Cards |
|---|---|
| R0 | 17 |
| R1 | 12 |
| R2 | 18 |
| R3 | 18 |
| R4 | 14 |
| R5 | 21 |
| R6 | 7 |
| R7 | 17 |
| R8 | 10 |
| R9 | 18 |
| **Total** | **152** |

## R0 · [`phase-R0-foundations.md`](phase-R0-foundations.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R0-01 | Workspace scaffold | INFRA | M | any | — | P0-01, P0-03, P0-06 | partial | copilot-cli | macOS arm64 verified; Windows+Linux NOT VERIFIED (handoffs/R0-01.md) |
| R0-02 | ADRs 0001–0005, dependency register, docs index | DOCS | M | any + human (acceptance) | — | P0-09, P3-25 | partial | copilot-cli | ADR 0001,0002,0003,0005 written as Proposed: owner acceptance pending |
| R0-03 | `xtask` structural checks: layers, boundaries, contracts, duplicates, deny | INFRA | M | any | R0-01, R0-02 | P0-05 | done | copilot-cli | 666dd0b8 |
| R0-04 | Comment checker (convention §7.1) and its four enforcement points | INFRA | M | any | R0-01 | — | done | copilot-cli | 5b5b3412 |
| R0-05 | Traceability checker `xtask trace` and the Ports rule | INFRA | L | any | R0-01 | P1-33 | done | copilot-cli | a362ad87 |
| R0-06 | UI rule checker (convention §8) | INFRA | S | any | R0-01 | P0-04 | done | copilot-cli | 65508071 |
| R0-07 | CI workflows and PR template | INFRA | M | any + local-any (runner checks) | R0-03, R0-04, R0-05, R0-06 | P0-02, P0-08 | partial | copilot-cli | Workflows written + local commands green; 3-OS runs NOT VERIFIED (handoffs/R0-07.md) |
| R0-08 | Fixtures: import from `$TS` and the original | DATA | L | any + local-win (original exports) | R0-01 | P0-10, P0-11 | partial | copilot-cli | Fixtures, generators, fake-ffmpeg, checks done; original exports and ts-install NOT VERIFIED (handoffs/R0-08.md) |
| R0-09 | `$TS` oracle corpus (differential expected values) | DATA | L | local-any (Node 22 + pnpm on a `$TS` worktree) | R0-01 | — | partial | copilot-cli | naming, ffmpeg argv, 914 effect goldens exported; other corpora NOT exported (handoffs/R0-09.md) |
| R0-10 | Spike RS1: egui multi-viewport overlays and capture latency | QA | L | local-mac and local-win and local-linux | R0-01 | P0-14 | partial | copilot-cli | macOS arm64; see handoffs/R0-10.md |
| R0-11 | Spike RS2: raster engine parity and performance | QA | L | local-any | R0-09 (goldens) | P0-15 | done | copilot-cli | macOS arm64; see handoffs/R0-11.md |
| R0-12 | Spike RS3: tray, global hotkeys, menus, single instance with eframe | QA | M | local-mac and local-win and local-linux | R0-01 | — | partial | copilot-cli | macOS arm64; see handoffs/R0-12.md |
| R0-13 | Spike RS4: text, fonts, RTL and complex scripts in egui; Fluent | QA | M | local-any | R0-01 | — | partial | copilot-cli | macOS arm64; see handoffs/R0-13.md |
| R0-14 | Spike RS5: control channel, AccessKit inspection, input injection, screenshots | QA | M | local-any | R0-01 | — | partial | copilot-cli | macOS arm64; see handoffs/R0-14.md |
| R0-15 | Spike RS6: OCR engines and ONNX runtime | QA | M | local-mac and local-win | R0-01 | — | partial | copilot-cli | macOS arm64; see handoffs/R0-15.md |
| R0-16 | Spike RS7: network stack, cancellation and progress | QA | M | local-any | R0-01 | — | partial | copilot-cli | macOS arm64; see handoffs/R0-16.md |
| R0-17 | Spike RS8: start-up, memory and size baseline vs `$TS` | QA | M | local-mac and local-win | R0-10, R0-11 (skeleton parts) | — | partial | copilot-cli | macOS arm64; see handoffs/R0-17.md |

## R1 · [`phase-R1-kernel-platform.md`](phase-R1-kernel-platform.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R1-01 | Contracts: ids, origins, OS, capabilities, job catalog, flags, events, shared slices | KERN | L | any | R0-01, R0-02 | P1-03, P1-02 | done | copilot-cli | 19 contracts tests; JobKind 82 (None + 81) generated from the TS catalog; flag bits checked against Enums.cs (handoffs/R1-01.md) (handoffs/R1-01.md) |
| R1-02 | `libs/geometry`: coordinate spaces and conversions | LIB | S | any | R0-01 | P1-01 | done | copilot-cli | 10 tests incl. 7 ported TS cases and 2 proptests (handoffs/R1-02.md) (handoffs/R1-02.md) |
| R1-03 | Kernel A: command contract, registry, errors, builder | KERN | M | any | R1-01 | — | done | copilot-cli | Command trait, type-erased registry (JSON params), Feature/Installer, KernelBuilder with dependency/cycle/order validation. (handoffs/R1-03.md) |
| R1-04 | Kernel B: store, slices, transactions, read view, documents, blobs | KERN | L | any | R1-03 | P1-29 | done | copilot-cli | Typed slice store, copy-on-write Txn (drop = rollback), ReadView snapshots with since(), documents with per-document slices, ref-counted blob table, state.inspect without bytes. (handoffs/R1-04.md) |
| R1-05 | Kernel C: dispatcher pipeline, policy, queue, panic guard | KERN | L | any | R1-04 | — | done | copilot-cli | Dispatcher runs the 15 steps: resolve, decode, policy, target, enabled, txn, guarded run, commit, post-commit hooks, observe, FIFO drain. Ctx now carries the Txn, feature and an Outbox. Installer/Kernel gained slice registration. (handoffs/R1-05.md) |
| R1-06 | Kernel D: effects, jobs, inbox, scheduler | KERN | L | any | R1-05 | P3-04 | done | copilot-cli | Runtime wiring: inbox, CPU(rayon)/IO pools, keyed+grouped jobs with generations, effect worker, fake-clock scheduler, Dispatcher::attach_runtime/pump. (handoffs/R1-06.md) |
| R1-07 | Kernel E: event bus, undo, contributions | KERN | M | any | R1-05 | — | done | copilot-cli | Events delivered after commit in install order as Origin::Event; undo diffs per-document slice entries by pointer with coalescing and 50/5 caps; contributions keyed by type+key with duplicate failure. (handoffs/R1-07.md) |
| R1-08 | Kernel F: i18n, persistence helpers, observability and redaction | KERN | M | any | R1-05, R1-12 | P1-04 | done | copilot-cli | Fluent catalogs per feature with live language switch and English then humanized-key fallback; versioned read with migration chain, atomic-write effect and debounce; tracing layer that redacts messages and drops non-allow-listed fields, log ring buffer and opt-in Perf; cargo xtask i18n checks keys against en.ftl. (handoffs/R1-08.md) |
| R1-09 | Kernel G: test kit and robustness harness | KERN | M | any | R1-06, R1-07, R1-10, R1-11 | — | done | copilot-cli | (handoffs/R1-09.md) |
| R1-10 | Platform traits A + fakes + contract suites: files, system, shell | PLAT | L | any | R1-01 | P1-05 | partial | copilot-cli | 13 trait groups (FileSystem, FileWatcher, Paths, Launcher, ProcessRunner, Tray, Dialogs, SoundPlayer, Printer, Integration, PolicySource, PermissionInspector, SingleInstance, Updater, Clock, Random) with typed PlatformError; in-memory fakes; generic contract suites run against every fake; Unsupported implements every fallible trait; kernel FsWriter backs persist AtomicWriter with the platform FileSystem. (handoffs/R1-10.md) |
| R1-11 | Platform traits B + fakes + contract suites: capture, input, media, network, data | PLAT | L | any | R1-01, R1-02 | — | partial | copilot-cli | (handoffs/R1-11.md) |
| R1-12 | Error and message conventions | KERN | S | any | R0-01 | — | done | copilot-cli | Message, SxError, describe, redact; 18 TS redact cases pass (handoffs/R1-12.md) |

## R2 · [`phase-R2-libraries.md`](phase-R2-libraries.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R2-01 | `libs/sharex-json`: Newtonsoft-compatible JSON conventions | LIB | M | any | R0-08, R1-12 | P1-07 | done | copilot-cli | (handoffs/R2-01.md) |
| R2-02 | `libs/config` A: ApplicationConfig schema, defaults, migrations | LIB | L | any | R2-01, R1-01 | P1-15 | partial | copilot-cli | schema+normaliser+migrations done; typed serde structs missing (handoffs/R2-02.md) |
| R2-03 | `libs/config` B: TaskSettings, effective settings, workflows, quick tasks | LIB | L | any | R2-02 | P1-16, P1-17 | partial | copilot-cli | see handoffs/R2-03.md |
| R2-04 | `libs/config` C: UploadersConfig with secret split; personal folder and backup rules | LIB | M | any | R2-02 | P1-19, P1-22 | partial | copilot-cli | see handoffs/R2-04.md |
| R2-05 | `libs/name-pattern` and file-name rules | LIB | M | any | R1-02 | P1-08, P1-06 | partial | copilot-cli | (handoffs/R2-05.md) |
| R2-06 | `libs/tokens` and `libs/color` | LIB | M | any | R2-01 | P1-09 | done | copilot-cli | (handoffs/R2-06.md) |
| R2-07 | `libs/zip-safe`: `.sxb` and `.sxie` containers | LIB | S | any | R0-08 | P1-10 | partial | copilot-cli | (handoffs/R2-07.md) |
| R2-08 | `libs/http-codec`: multipart, query, SigV4, OAuth 1.0a, OAuth 2 + PKCE flows | UP | M | any | R1-12 | P1-11 | done | copilot-cli | (handoffs/R2-08.md) |
| R2-09 | `libs/history-format`: legacy history readers, row mapping, filters | LIB | S | any | R2-01 | P1-12 | done | copilot-cli | (handoffs/R2-09.md) |
| R2-10 | `libs/ffmpeg` A: `ArgumentBuilder` and every argv | LIB | L | any | R1-01 | P1-13 | done | copilot-cli | (handoffs/R2-10.md) |
| R2-11 | `libs/ffmpeg` B: progress, device-list and version parsers | LIB | S | any | R0-08 | P1-14 | done | copilot-cli | (handoffs/R2-11.md) |
| R2-12 | `libs/metadata`: readers and stripper | LIB | L | any | R0-08 | P2-22 | done | copilot-cli |  (handoffs/R2-12.md) |
| R2-13 | `libs/cli-args` and `libs/native-message` | LIB | S | any | R1-01 | P1-21 | done | copilot-cli | (handoffs/R2-13.md) |
| R2-14 | `libs/pipeline-plan`: pure task pipeline planning | LIB | L | any | R2-03, R2-06 | P1-20 | done | copilot-cli | macOS arm64; see handoffs/R2-14.md |
| R2-15 | `libs/hotkeys-model`: key model, per-OS defaults, conflicts | LIB | S | any | R1-01 | P1-18 | done | copilot-cli | (handoffs/R2-15.md) |
| R2-16 | `libs/capture-math` and `libs/recording-model` | LIB | M | any | R1-02, R2-10 | P2-20 | partial | copilot-cli | (handoffs/R2-16.md) |
| R2-17 | `libs/tools-data`: non-image tool logic | LIB | L | any | R2-06, R2-08 | P2-21, P2-25, P2-27 | done | copilot-cli | 12 modules; raster/ffmpeg/OCR engine not verified (handoffs/R2-17.md) |
| R2-18 | `libs/menu-model`: main menu, tray menu, actions toolbar, quick task menu | LIB | S | any | R1-01, R2-03 | — | done | copilot-cli | macOS arm64; see handoffs/R2-18.md |

## R3 · [`phase-R3-imaging.md`](phase-R3-imaging.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R3-01 | `libs/raster`: the drawing engine wrapper | IMG | L | any | R0-11 (ADR 0006), R1-02 | P2-01, P2-02, P2-29 | done | copilot-cli | macOS arm64; see handoffs/R3-01.md |
| R3-02 | Golden-image harness in `crates/test-support` | IMG | S | any | R0-09 | P2-03 | done | copilot-cli | (handoffs/R3-02.md) |
| R3-03 | `libs/codecs`: encode/decode, prepare image, GIF encoder and quantizers | IMG | L | any | R3-01 | P2-04, P2-05 | done | copilot-cli | macOS arm64; see handoffs/R3-03.md |
| R3-04 | `libs/effects` framework: catalog, parameters, presets, `.sxie`, legacy model | IMG | M | any | R3-01, R2-01, R2-07 | P2-06 | done | copilot-cli | macOS arm64; see handoffs/R3-04.md |
| R3-05 | Effects: Adjustments (32) | IMG | L | any | R3-04, R3-02 | P2-07 | done | direct | 38 tests, goldens replayed |
| R3-06 | Effects: Manipulations (34) | IMG | L | any | R3-04, R3-02 | P2-08 | done | direct | 32 effects; 37 tests; $TS has 32 not 34 |
| R3-07 | Effects: Drawings (13) and drawing helpers | IMG | M | any | R3-04, R3-02 | P2-09 | done | direct | 28 tests; snowflakes golden loose; text effects pass through (no typefaces) |
| R3-08 | Effects: Filters batch 1 (31) | IMG | L | any | R3-04, R3-02 | P2-10 | done | direct | filters_1: 20 tests |
| R3-09 | Effects: Filters batch 2 (31) | IMG | L | any | R3-04, R3-02 | P2-11 | done | direct | filters_2: 23 tests |
| R3-10 | Effects: Filters batch 3 (31) | IMG | L | any | R3-04, R3-02 | P2-12 | done | direct | filters_3: 12 tests |
| R3-11 | Effects: Filters batch 4 (31) | IMG | L | any | R3-04, R3-02 | P2-13 | partial | direct | batch 4 effects + 26 tests pass; goldens replay; handoffs/R3-11.md |
| R3-12 | Effects: Filters batch 5 (29) | IMG | L | any | R3-04, R3-02 | P2-14 | partial | direct | batch 5: 22 tests; golden replay ignored: stained_glass_border, starfield_border, windows11_window(max) differ from oracle; handoffs/R3-12.md |
| R3-13 | Legacy `ImageEffectsLib` effects (51), 1:1 | IMG | L | any | R3-04, R3-02 | P2-15 | partial | direct | 51 legacy effects registered, 57 tests; parts 1-3 have no $ORIG goldens except Part 2 Outline; pixel parity NOT VERIFIED |
| R3-14 | `libs/beautify`: background panel, watermark, thumbnails | IMG | M | any | R3-01, R3-02 | P2-16 | done | copilot-cli | macOS arm64; see handoffs/R3-14.md |
| R3-15 | `libs/annotations`: 19 annotation models and renderers, insertion assets | IMG | L | any | R3-01, R3-02 | P2-17, P4-11 | done | copilot-cli | macOS arm64; see handoffs/R3-15.md |
| R3-16 | `libs/editor-core`: tools, interaction state machine, history, image operations | IMG | L | any | R3-15, R3-04 | P2-18 | done | copilot-cli | 0 trace gaps; port-count 80 ported + 4 deferred; see handoffs/R3-16.md |
| R3-17 | `libs/stitching` and `libs/tools-image` | IMG | L | any | R3-01, R3-03 | P2-19, P2-23, P2-24 | done | direct | 84 tests, 5 goldens; WebP lossless only (update dependencies.md) |
| R3-18 | Imaging benchmarks and budgets | IMG | S | local-any | R3-05..R3-16 | P2-28 | done | copilot-cli | macOS arm64; 286 budget rows; see handoffs/R3-18.md |

## R4 · [`phase-R4-core-features.md`](phase-R4-core-features.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R4-01 | `features/core/settings`: load, save, backups, `.sxb`, reset, policies | FEAT | L | any | R1-09, R2-02, R2-03, R2-04, R2-07 | P1-23 | done | copilot-cli | macOS arm64; see handoffs/R4-01.md |
| R4-02 | Import an existing install (original ShareX and `$TS`) and secret migration | FEAT | L | any + local-win (DPAPI) + local-mac (Keychain) | R4-01 | P1-32, P5-22 | done | copilot-cli | macOS arm64; see handoffs/R4-02.md |
| R4-03 | Core features: notifications, recent, logs, appearance, permissions | FEAT | L | any | R1-09 | P1-28 | done | copilot-cli | see handoffs/R4-03.md |
| R4-04 | `workflows` and `hotkeys` features | FEAT | M | any | R4-01, R2-15 | P1-24 | done | copilot-cli | macOS arm64; see handoffs/R4-04.md |
| R4-05 | `jobs` feature: the job table and dispatch of the 81 jobs | FEAT | M | any | R4-04, R2-13 | P1-26 | partial | copilot-cli | macOS arm64; see handoffs/R4-05.md |
| R4-06 | `tasks` A: queue, states, interaction, stop, retry | FEAT | L | any | R2-14, R4-01 | P1-25 | done | copilot-cli | macOS arm64; see handoffs/R4-06.md |
| R4-07 | `tasks` B: image steps, encode, save, persist-before-risk, recovery folder | FEAT | L | any | R4-06, R3-03, R3-13, R3-14, R2-05 | P2-26, P3-15 | done | direct | 20 tests, I16; hooks for R3-13 behind PipelineHooks |
| R4-08 | `tasks` C: file and text jobs, completion, clipboard formats, delete rule | FEAT | M | any | R4-06, R4-03, R2-06 | — | done | direct | 24 tests, I17; upload-then-delete via R7-05 (scripted UploadPort) |
| R4-09 | `history` feature | FEAT | M | any | R1-09, R2-09 | P1-27 | done | copilot-cli | headless crate; native SQLite not verified (handoffs/R4-09.md) |
| R4-10 | `recovery` core feature: recovery folder and crash recovery | FEAT | S | any | R1-09 | — | done | copilot-cli | headless; see handoffs/R4-10.md |
| R4-11 | `actions` feature: external programs | FEAT | S | any | R1-09, R2-06 | P3-24 | done | copilot-cli | headless; see handoffs/R4-11.md |
| R4-12 | Headless composition and `sharex-cli` skeleton | APP | M | any | R4-05, R4-08 | — | partial | direct | 9eb0c8ad; PLAN B-1: sx-catalog and sharex-cli, 143 commands, ci green; handoff missing; remaining jobs listed in features/catalog/src/pending.rs |
| R4-13 | Composition and robustness tests; flow scenario sweep (unit side) | QA | M | any | R4-01..R4-11 | — | done | direct | 428fc251, 1967a186; PLAN C-1..C-4: 143 commands robust, 12 flows, 3 restart tests, 58 TS cases reconciled (handoffs/R4-13.md) |
| R4-14 | `update` feature: update check logic | FEAT | S | any | R4-01 | — | done | direct | 24 tests; real feed NOT VERIFIED |

## R5 · [`phase-R5-desktop-shell-capture.md`](phase-R5-desktop-shell-capture.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R5-01 | Native platform A: files, paths, launcher, processes, sound, single instance, policies, dialogs, history DB | PLAT | L | local-mac and local-win and local-linux | R1-10, R1-11, R0-12 | P3-01 | partial | direct | macOS only: native shell, 30 tests with native-tests; Windows/Linux NOT VERIFIED |
| R5-02 | Native platform B: displays, screen capture, cursor, wallpaper (incl. Wayland portal) | PLAT | L | local-mac and local-win and local-linux (+ Wayland) | R0-10 (ADR 0008), R1-11 | P3-09, P3-26 | partial | direct | macOS only: displays, capture, cursor, wallpaper, windows, permissions, clipboard |
| R5-03 | Native platform C: windows, input, permissions, clipboard | PLAT | L | local-mac and local-win and local-linux | R1-11 | P3-10, P3-16, P0-18 | partial | direct | macOS only; InputHooks, control_at not implemented |
| R5-04 | Native platform D: global hotkeys, tray, secure store | PLAT | M | local-mac and local-win and local-linux | R0-12, R1-10, R1-11 | P3-08 | partial | direct | macOS only: desktop shell, single instance, tray, hotkey conflict |
| R5-05 | `crates/ui-kit`: theme tokens, fonts, icons, widgets, accessibility ids | UI | L | any | R0-13 (ADR 0013) | — | partial | direct | theme, fonts, icons, a11y ids, Button/Checkbox/Switch/ProgressBar; kit_tests.rs not wired yet |
| R5-06 | `crates/shell`: frame loop, viewports, intents, menus, toasts area, progress, prompts | UI | L | local-any | R5-05, R1-09, R0-10 (ADR 0004) | P3-02, P3-05 | partial | direct | 9198b69e, a00bcfbe; PLAN B-3, B-8b; tray model, per-screen sizes and persisted bounds not built (handoffs/R5-06.md) |
| R5-07 | Control channel, E2E client and harness | QA | L | local-any | R0-14, R5-06 | P3-21 | partial | direct | dc07c880, 01ff8992; PLAN B-5, B-6: control channel, e2e-client, xtask e2e; 3 harness rows ignored, helpers missing; handoff missing |
| R5-08 | `apps/desktop` composition root and start-up sequence | APP | M | local-any | R5-01, R5-04, R5-06, R4-12 | P3-03 | partial | direct | ad7e4d23, 7b83392b; PLAN B-4: app runs on macOS; Windows and Linux NOT VERIFIED; handoff missing |
| R5-09 | Tray, tray menu and main window | UI | L | local-any | R5-08, R2-18 | P3-06, P3-07 | done | direct | 09c15dd3, 2a761a8d; unit scope done, gaps in handoffs/R5-09.md |
| R5-10 | `capture` feature: every capture kind | FEAT | L | local-any | R5-02, R5-03, R4-05, R2-16 | P3-14 | done | copilot-cli | headless; see handoffs/R5-10.md |
| R5-11 | Region capture overlay (and annotations during capture) | UI | L | local-mac and local-win and local-linux | R5-10, R5-06, R3-15 | P3-11, P3-12, P3-13 | blocked |  | PLAN B-12 waits on OI-B1 (mixed-DPI layout); the overlay selector cancels until then (features/domain/capture/src/ports.rs) |
| R5-12 | Pipeline dialogs, toasts and sounds | UI | L | local-any | R5-06, R4-06, R4-03 | P3-17, P3-18 | done | direct | 1123dadb; unit scope done, only the file-exists dialog opens end to end (handoffs/R5-12.md) |
| R5-13 | Application settings window | UI | L | local-any | R5-06, R4-01, R4-02 | P3-19, P7-22 | partial | direct | 6307f6de, fea8d7b3; 13 pages built; gaps: folders editor Open/Browse, password export, most runtime appliers (handoffs/R5-13.md) |
| R5-14 | Task settings, hotkey (workflow) settings, action editor | UI | L | local-any | R5-13, R4-04, R4-11 | P3-20 | done | direct | f8766d24, 8e5fa93f, 04839154; ci green; gaps (some pages show not built) in handoffs/R5-14.md |
| R5-15 | Onboarding and permissions checklist, start screen, about, debug log | UI | M | local-mac + local-any | R5-06, R4-03 | P3-22, P3-23 | done | direct | 95dd1417; ci green; no visual baselines yet (handoffs/R5-15.md) |
| R5-16 | E2E: lifecycle, single instance, settings files, common dialogs | QA | L | local-mac and local-win and local-linux | R5-07, R5-08, R5-13, R5-15, R4-10 | P3-27 | done | direct | 67763e85, c081ee7a; E2E ported, 22 files added: 10 pass, 81 ignored with owner steps (handoffs/R5-16.md) |
| R5-17 | E2E: hotkeys, workflows and every job's entry path | QA | L | local-mac and local-win and local-linux | R5-07, R5-08, R5-14, R4-05 | P3-28 | done | direct | 4f2e04e1; 28 E2E cases: 14 pass, 14 ignored with a reason (handoffs/R5-17.md) |
| R5-18 | E2E: capture kinds and region overlay | QA | L | local-mac and local-win and local-linux | R5-07, R5-11 | P3-29 | todo |  |  |
| R5-19 | E2E: after-capture pipeline, queue, notifications, task actions | QA | L | local-mac and local-win and local-linux | R5-07, R5-12, R4-07, R4-08 | P3-30 | done | direct | 2587ef02; 120 E2E cases: 18 pass, 102 ignored with owner steps (handoffs/R5-19.md) |
| R5-20 | E2E: main window, menus, tray (actions toolbar and drop window when they land) | QA | L | local-mac and local-win and local-linux | R5-07, R5-09 | P3-31 | partial | direct | dca3fb60; PLAN B-10: 13 pass, 74 ignored, 4 blocked on R7-13; handoff missing |
| R5-21 | E2E: application, task and workflow settings windows | QA | L | local-mac and local-win and local-linux | R5-07, R5-13, R5-14 | P3-32 | done | direct | 1443fd06; 82 cases (40 pass, 42 ignored with owner steps); ci exit 0 on macOS 2026-11-28 (handoffs/R5-21.md) |

## R6 · [`phase-R6-editor.md`](phase-R6-editor.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R6-01 | Editor viewport host: canvas, render cache, interaction, document lifecycle | UI | L | local-any | R3-16, R5-06, R5-08 | P4-01, P4-03 | done |  |  |
| R6-02 | Editor toolbars, tool options, pickers, context menu, toolbar customisation | UI | L | local-any | R6-01 | P4-02 | done |  |  |
| R6-03 | Editor image operations and effects in the editor | UI | M | local-any | R6-01, R3-05..R3-12 | P4-04, P4-05 | done |  |  |
| R6-04 | Editor windows and entry points; Background panel | UI | M | local-any | R6-01, R3-14, R4-07 | P4-06, P4-08 | done |  |  |
| R6-05 | Image effects window and packager | UI | M | local-any | R3-04, R3-13, R5-06 | P4-07 | done |  |  |
| R6-06 | Pin to screen and image viewer | UI | M | local-any | R5-06, R2-16 | P4-09, P4-10 | done |  |  |
| R6-07 | E2E: editor, effects window, pin, viewer | QA | L | local-mac and local-win and local-linux | R6-01..R6-06, R5-07 | P4-12 | done | direct | handoffs/R6-07.md; trace 0 gaps; NOT-VERIFIED.md |

## R7 · [`phase-R7-uploaders.md`](phase-R7-uploaders.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R7-01 | Native network clients: HTTP, FTP/FTPS, SFTP, SMTP, OAuth loopback, trust store | PLAT | L | local-any | R0-16 (ADR 0007), R1-11 | P5-03 | partial | direct | native HTTP (ureq+rustls) and ftp/sftp/smtp/oauth modules compile; see handoff for verified parts |
| R7-02 | `libs/uploaders` framework: registry, types, filters, validation, errors | UP | M | any | R2-08, R2-04 | P5-01 | partial | copilot-cli | macOS arm64; see handoffs/R7-02.md |
| R7-03 | `libs/sxcu`: custom uploader engine | UP | L | any | R2-08, R2-01 | P5-05 | partial | copilot-cli | see handoffs/R7-03.md |
| R7-04 | `upload` feature A: uploader config, accounts, OAuth flavours | UP | L | any + human (app registrations) | R7-01, R7-02, R4-01 | P5-04, P5-04b | partial | copilot-cli | macOS arm64; see handoffs/R7-04.md |
| R7-05 | `tasks` D: upload step and after-upload tasks | FEAT | L | any | R4-06, R4-08, R7-02, R7-03, R7-04 | P5-02 | done | direct | handoffs/R7-05.md; trace 0 gaps; NOT-VERIFIED.md |
| R7-06 | Destinations: image uploaders | UP | L | any | R7-02 | P5-06 | done | direct | handoffs/R7-06.md; trace 0 gaps; NOT-VERIFIED.md |
| R7-07 | Destinations: text uploaders | UP | M | any | R7-02 | P5-07 | done | direct | handoffs/R7-07.md; trace 0 gaps; NOT-VERIFIED.md |
| R7-08 | Destinations: cloud A (Dropbox, OneDrive, Google Drive, Box) | UP | M | any | R7-02 | P5-08 | done | direct | handoffs/R7-08.md; trace 0 gaps; NOT-VERIFIED.md |
| R7-09 | Destinations: cloud B (S3 and compatible, GCS, Azure, Backblaze B2) | UP | M | any | R7-02 | P5-09 | done | direct | handoffs/R7-09.md; trace 0 gaps; NOT-VERIFIED.md |
| R7-10 | Destinations: self-hosted, simple and account-based file hosts | UP | L | any | R7-02 | P5-10a, P5-10b | done | direct | handoffs/R7-10.md; trace 0 gaps; NOT-VERIFIED.md |
| R7-11 | Destinations: FTP, email, shared folder, YouTube; URL shorteners; sharing services | UP | L | any | R7-02 | P5-11, P5-12, P5-13, P5-14 | done | direct | handoffs/R7-11.md; trace 0 gaps; NOT-VERIFIED.md |
| R7-12 | Destination settings window and custom uploader settings window | UI | L | local-any | R7-04, R7-03, R5-13 | P5-15, P5-16 | todo |  |  |
| R7-13 | Upload windows and entry points | UI | L | local-any | R7-05, R5-12 | P5-17 | todo |  |  |
| R7-14 | History window and image history window | UI | M | local-any | R4-09, R5-06 | P5-18 | todo |  |  |
| R7-15 | Watch folders and remote storage browser | FEAT | M | local-any | R7-01, R7-05, R5-14 | P5-19, P5-20 | todo |  |  |
| R7-16 | E2E: uploads, destinations, OAuth, custom uploaders | QA | L | local-mac and local-win and local-linux | R7-05, R7-12, R7-13, R5-07 | P5-21 | todo |  |  |
| R7-17 | E2E: history, image history, watch folders | QA | M | local-mac and local-win and local-linux | R7-14, R7-15, R5-07 | P5-23 | todo |  |  |

## R8 · [`phase-R8-recording.md`](phase-R8-recording.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R8-01 | FFmpeg management: discovery, download, verify, update, custom path; process supervision | FEAT | M | local-mac and local-win and local-linux | R2-10, R2-11, R7-01, R5-01 | P6-01 | partial | copilot-cli | headless slice; see handoffs/R8-01.md |
| R8-02 | Media devices and system audio per OS | PLAT | L | local-mac and local-win and local-linux | R1-11, R2-11 | P6-02, P6-06a | partial | copilot-cli | headless slice; see handoffs/R8-02.md |
| R8-03 | `recording` feature: recorder state machine, GIF, audio/mic/camera, Wayland backend | FEAT | L | local-mac and local-win and local-linux | R8-01, R8-02, R2-16, R5-11 | P6-03, P6-06, P6-07 | todo |  |  |
| R8-04 | Recorder UI: recorder bar, region border, countdown, setup bar, FFmpeg options window | UI | L | local-any | R8-03, R5-06 | P6-04, P6-05 | todo |  |  |
| R8-05 | Scrolling capture | FEAT | L | local-mac and local-win and local-linux | R3-17, R5-03, R5-11 | P6-08 | todo |  |  |
| R8-06 | Auto capture | FEAT | S | local-any | R5-10 | P6-09 | partial | copilot-cli | headless slice; see handoffs/R8-06.md |
| R8-07 | Video tools A: video converter and video thumbnailer | FEAT | M | local-any | R8-01, R2-17 | P6-10, P6-12 | partial | copilot-cli | headless slice; see handoffs/R8-07.md |
| R8-08 | Video tools B: video trimmer, video player, GIF maker, GIF trimmer | FEAT | L | local-any | R8-01, R3-03, R2-17 | P6-11, P6-13 | partial | copilot-cli | headless slice; see handoffs/R8-08.md |
| R8-09 | E2E: screen recording | QA | L | local-mac and local-win and local-linux | R8-03, R8-04, R5-07 | P6-14 | todo |  |  |
| R8-10 | E2E: scrolling capture, auto capture, video tools | QA | L | local-mac and local-win and local-linux | R8-05..R8-08, R5-07 | P6-15 | todo |  |  |

## R9 · [`phase-R9-tools-release.md`](phase-R9-tools-release.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R9-01 | OCR | FEAT | M | local-mac and local-win and local-linux | R0-15 (ADR 0014), R2-17, R5-06 | P7-01 | todo |  |  |
| R9-02 | Background remover and Analyze image (AI providers) | FEAT | M | local-any | R0-15, R3-17, R2-17, R7-01 | P7-02, P7-03 | todo |  |  |
| R9-03 | Colour picker, screen colour picker, ruler, mouse highlighter | UI | L | local-mac and local-win and local-linux | R5-11, R5-03, R2-06, R2-17 | P7-04, P7-05, P7-06 | todo |  |  |
| R9-04 | QR code tool, hash checker, metadata viewer, directory indexer windows | UI | M | local-any | R2-12, R2-17, R5-06 | P7-07, P7-08 | todo |  |  |
| R9-05 | Image tools windows | UI | L | local-any | R3-17, R5-06 | P7-09 | todo |  |  |
| R9-06 | Window tools, clipboard viewer, monitor test, network monitor | UI | M | local-mac and local-win and local-linux | R5-03, R2-17, R5-06 | P7-10, P7-11 | todo |  |  |
| R9-07 | Actions toolbar, quick task menu editor, print | UI | M | local-any | R2-18, R5-09, R5-01 | P7-12, P7-13 | todo |  |  |
| R9-08 | Translations and theme options | DATA | L | any | R0-13 (ADR 0012/0013), R1-08 | P7-14, P7-15, P0-19 | todo |  |  |
| R9-09 | OS integration and native messaging host | APP | L | local-mac and local-win and local-linux | R5-01, R2-13, R4-05 | P7-16, P7-17 | todo |  |  |
| R9-10 | Command-line parity: desktop flags and `sharex-cli` | APP | L | local-any | R4-12, R7-05, R7-03, R3-04, R2-17 | P7-18, P10-01, P10-02 | todo |  |  |
| R9-11 | Update checker, auto-update, installers and packaging tests | APP | L | local-mac and local-win and local-linux | R4-14, R7-01 | P7-19, P7-20 | todo |  |  |
| R9-12 | Signing and notarization | APP | S | human | R9-11 | P7-21 | todo |  |  |
| R9-13 | E2E: tool windows and common dialogs | QA | L | local-mac and local-win and local-linux | R9-01..R9-07, R5-07 | P7-24 | todo |  |  |
| R9-14 | E2E: OS integration, desktop CLI, native messaging, updates, translations, themes | QA | L | local-mac and local-win and local-linux | R9-08..R9-11, R5-07 | P7-25 | todo |  |  |
| R9-15 | Visual parity review | QA | M | local-any + human | all E2E suites | P7-26, P0-12b | todo |  |  |
| R9-16 | Performance soak and budgets vs `$TS` | QA | M | local-mac and local-win | R5–R8 gates | — | todo |  |  |
| R9-17 | Parity audit, release verification, user guide | DOCS | L | any + human | R9-13..R9-16 | P7-23 | todo |  |  |
| R9-18 | Cut-over: v2.0.0 release and merge into `main` | APP | M | human + local-any | R9-17, R9-12 | — | todo |  |  |

---

# Review 2026-11-27: migration completeness (branch `rust_migrate` @ `029beaaf`)

**The detailed completion plan (every card, every screen, integration, E2E, unit, bench, fuzz) is in
[`../completion/PLAN.md`](../completion/PLAN.md).** This section is the summary.

Reviewer: Claude (owner-requested review). Checked the source tree, every handoff, the phase files and the `$TS` tree at
`6f1119d1`. All numbers come from commands run on macOS arm64 that day. They are reproducible with the commands shown.
Tables in this section do not start with a card id, so `cargo xtask status` leaves them alone.

## 1. Verdict

**Not fully migrated.** The headless half is far along, and the tests for it are real and green. The user-facing half
has not started:

- no application can be launched;
- no screen or window exists;
- no E2E or visual test exists;
- no benchmark exists;
- nothing has run on Windows or Linux.

What a user of `$TS` can do today with the Rust branch: nothing directly. There is no `sharex` binary and no
`sharex-cli` binary. What exists is the logic under every screen, ready to be composed.

| Area | `$TS` (Electron, `main` @ `6f1119d1`) | Rust today | Migrated? |
|---|---|---|---|
| Unit / integration test cases | 3,675 (`packages` 3,157, `apps/desktop/test` 466, `apps/cli/test` 52) | 2,342 tests pass, 0 fail, 1 ignored | logic: mostly |
| Traced ids, unit side | 788 ids (468 F, 205 FS, 115 S) | 490 covered, **298 gaps** (F 209, FS 89) | 62 % |
| E2E cases | 1,019 `test(` calls in 182 files (1,199 entries) | **0** | 0 % |
| Traced ids, E2E side | 788 | **770 gaps** (S screens: 111 of 115 missing E2E + visual) | 2 % |
| Visual baselines | 348 PNGs (`e2e/visual/mac`) | 0 | 0 % |
| Benchmarks | `canvaskit/bench` baseline + 11 `apps/desktop/bench` files | 0 (no `benches/`, no criterion, no `xtask/budgets`) | 0 % |
| Fuzz targets | — (plan asks for them) | 0 (`fuzz/` does not exist; `fuzz.yml` has nothing to run) | 0 % |
| Apps | `apps/desktop`, `apps/cli`, native-messaging host | none (`apps/` does not exist) | 0 % |
| Screens / windows | ≈ 115 S-ids, 235 `ui-dom` source files | 0 (only `crates/ui-kit` with 3 widgets) | 0 % |
| OS backends | macOS, Windows, Linux | macOS only (R5-01..R5-04, R7-01 partial) | ⅓ |

Card states: **49 done, 40 partial, 63 todo** (of 152).

## 2. Evidence (commands run)

| Check | Command | Result |
|---|---|---|
| Full gate | `cargo xtask ci` | exit 0 in 33 s (warm cache). fmt, clippy `-D warnings`, orig-check, layers (52), boundaries (52), contracts (31), duplicates, comments (853 files, 0 exceptions), ui-rule (19 files), i18n (17 keys), deny: all pass |
| Tests | same run | **2,342 passed, 0 failed, 1 ignored** (`every_effect_matches_the_oracle_goldens`: R3-12 open) |
| Trace, unit | `cargo xtask trace --verbose` | 788 ids, 298 with gaps |
| Trace, E2E | `cargo xtask trace --side e2e --verbose` | 788 ids, 770 with gaps |
| Plan parsers | `cargo xtask status --check`, `cargo xtask trace --check-ports` | up to date; 217 `$TS` cards, 188 owned, 29 dropped |
| `$TS` counts | `git grep -hE '^[[:space:]]*(it\|test)(\.each.*)?\(' 6f1119d1 -- <dir> \| wc -l` | values in the table above |
| `cargo deny` | inside `xtask ci` | passes, with warnings: 4 unused licence allowances (GPL-3.0-or-later, LGPL-3.0-only, LGPL-3.0-or-later, MPL-2.0) and duplicate `base64` 0.22/0.23 |

NOT VERIFIED (cannot be run from this Mac):

- every Windows and Linux leg;
- `cargo test -p sx-platform --features native-tests` (it touches the real pasteboard, so the owner should run it);
- the GitHub Actions workflows.

## 3. What exists, layer by layer

| Layer | Planned (architect §3, module-map) | Exists | Missing |
|---|---|---|---|
| L0 contracts | `crates/contracts` | done (R1-01) | — |
| L1 platform | traits, fakes, contract suites, native backends per OS | trait groups of R1-10 and R1-11, fakes, contract suites; native **macOS**: fs/paths/launcher/process/sound/single-instance/dialogs/history DB, displays/capture/cursor/wallpaper, windows/input/permissions/clipboard, hotkeys/tray/secure store, HTTP (ureq + rustls) | Windows and Linux backends (all); macOS `InputHooks`, `control_at`, ScreenCaptureKit window capture; FTP/FTPS/SFTP/SMTP/OAuth loopback/`NetworkStats` (R7-01); **streaming `Process` API** (live FFmpeg progress and kill, needed by R8-01/07/08) |
| L1 libs | every lib in module-map | all 29 present (none missing), most of the 2,342 tests | tails listed in §5 |
| L2 kernel | `crates/kernel` | done (R1-03..R1-09), test kit and robustness harness | — |
| L3 features | every feature crate in module-map | 17: appearance, logs, notifications, permissions, recent, recovery, settings, actions, auto-capture, history, hotkeys, jobs, recording, tasks, tools-video, update, workflows | **17 of the 27 domain features in architect A.7:** capture, upload, editor, effects, pin, viewer, scrolling, watch-folders, tools-image, tools-data, tools-screen, remote-storage, integration, main-window, tray, actions-toolbar, print; plus `features/catalog` |
| L4 UI | `crates/ui-kit`, `crates/shell`, `crates/control`, `crates/e2e-client` | `ui-kit` partial: theme, fonts, icons, a11y ids, `button`, `toggle`, `progress_bar`; `kit_tests.rs` (38 tests) not compiled | `shell`, `control`, `e2e-client` (none exist) |
| L5 apps | `apps/desktop`, `apps/cli`, `apps/native-host` | none | all three |

## 4. Screens, components and layout vs `$TS`

Every `$TS` screen area, with the Rust logic that will drive it and the UI state. "Logic" means the library or feature
crate is in place. "UI" means an egui window exists. No row has UI.

| `$TS` area (`packages/ui-dom/src/…`) | Screen ids | Rust logic in place | UI | Owner cards |
|---|---|---|---|---|
| App shell: `main-window/*` (title bar, navigation, thumbnail grid, flyout, empty state, tiles, shortcuts), tray, app menus | S-SHELL ×13 | `menu-model`, `tasks` (queue rows), `recent`, `notifications` | ✗ | R5-06, R5-08, R5-09 |
| Primitives (`primitives/*`: button, icon-button, fields, switch, collections, dialog, surfaces, hover-hint, misc) and `theme/*` | — | theme tokens, fonts, icons, a11y | 3 of ≈ 20 widgets | R5-05 |
| Capture: `capture/region-overlay/*` (7 files), auto capture, scrolling | S-CAP ×5 | `capture-math`, `auto-capture` (headless), `stitching` | ✗ | R5-10, R5-11, R8-05, R8-06 |
| Recording: `recording/recorder-bar`, `recorder-setup`, FFmpeg options | S-REC ×3 | `recording-model`, `ffmpeg`, `recording` feature (manager and devices, headless) | ✗ | R8-03, R8-04 |
| Settings: `settings/{application,task,workflows,ffmpeg,import-report,kit}` | S-SET ×8 | `config`, `settings`, `workflows`, `hotkeys` features | ✗ | R5-13, R5-14 |
| Destinations and custom uploaders: `settings/{destinations,custom-uploaders}` | S-DEST ×7, S-CU ×2 | `uploaders` framework (registry only), `sxcu` | ✗ | R7-04, R7-12 |
| Pipeline dialogs: `pipeline/*` (after capture, before upload, file exists, quick task menu, upload confirm) | S-PIPE ×6 | `pipeline-plan`, `tasks` | ✗ | R5-12 |
| Upload windows: `upload/*` (drop window, after upload, response, server trust) | S-UPL ×4 | — (no `upload` feature) | ✗ | R7-05, R7-13 |
| Editor: `editor/{canvas,interactions,operations,options,pickers,session,toolbar,background,effects}` | S-ED ×8 | `annotations` done, `editor-core` partial | ✗ | R6-01..R6-04 |
| Image effects window and packager | S-FX ×3 | `effects` (≈ 250 effects; batch 4/5 and legacy parity open) | ✗ | R6-05 |
| History and image history | S-HIST ×2 | `history-format`, `history` feature | ✗ | R7-14 |
| Pin, image viewer | S-PIN ×3, S-VIEW ×1 | `capture-math` (pin geometry not ported) | ✗ | R6-06 |
| Tools: `tools/*` (24 tool folders) | S-TOOL ×29 | `tools-data`, `tools-image`, `tools-video` feature | ✗ | R8-07, R8-08, R9-01..R9-07 |
| Common dialogs: `dialogs/*`, `app-windows/*` (about, debug log, start screen), onboarding, update message, print | S-COM ×11 | `logs`, `permissions`, `update` | ✗ | R5-15, R9-07, R9-11 |
| Rebuild-only screens | S-NEW ×10 | — | ✗ | per `docs/design/screens/13-rebuild-only.md` |

Layout parity cannot be judged yet, because nothing is drawn. The plan check is R9-15 (visual parity review against the
348 `$TS` baselines). Before then, each screen card must port its `visual-*` cases (§7).

## 5. What remains in the cards already started (partial)

From the handoffs. The full list for each card is in `handoffs/<id>.md`.

| # | Card(s) | What remains |
|---|---|---|
| 1 | R0-01, R0-07 | 3-OS CI runs (workflows exist, never run on GitHub) |
| 2 | R0-02 | owner acceptance of ADRs; ADRs **0010, 0015, 0017 do not exist** (0017 is needed by R7-01) |
| 3 | R0-08, R0-09 | original ShareX exports (Windows); oracle corpora other than naming / FFmpeg argv / effects |
| 4 | R0-10, R0-12..R0-17 (spikes) | Windows and Linux legs; RS5 auth token + env gate and headless runner (needed by R5-07) |
| 5 | R1-10, R1-11 | native implementations on Windows/Linux; contract suites for the remaining fakes |
| 6 | R2-02..R2-04 | typed serde structs over the schema; fuzz `config_decode`; original fixture round trips; `ImageEffectPreset` default |
| 7 | R2-05 | screenshot-folder functions |
| 8 | R2-07 | fuzz `zip_safe`; real `.sxb`/`.sxie` re-write check |
| 9 | R2-08 | AES (MEGA), OAuth registrations table, **Requester + fake-HTTP layer** (blocks every destination test) |
| 10 | R2-16 | `recording/options-model`, `setup-bar`, `windows`, `mac-screen`, `recorder-tray`, `backend`, pin geometry, `capture/with-cursor` |
| 11 | R3-11, R3-12, R3-13 | handoffs missing for R3-11/12; three goldens differ (stained_glass_border, starfield_border, windows11_window max); legacy effects pixel parity unverified |
| 12 | R3-16 | tool state machine, tool options (14 cases), image operations, `EditorCore` (49 cases), effect browser, F-ED-29 |
| 13 | R4-05 | composition wiring (`HandlerTable::fill_from`, `jobs.configure`), invariant I12 (unhandled list = 0) |
| 14 | R4-08 | upload-then-delete (after R7-05) |
| 15 | R5-01..R5-04 | Windows/Linux; macOS `InputHooks`, `control_at`, top-most/borderless/opacity; real hotkey press and tray (need the app's main thread) |
| 16 | R5-05 | ≈ 15 widgets (IconButton, Radio, TextField, NumberField, Select, Slider, Tabs, Menu, Dialog, AutoComplete, ColorInput, virtual list, …); `kit_tests.rs`; `gen-theme`; OFL text for fonts; pixel tests |
| 17 | R7-01 | FTP/FTPS, SFTP, SMTP, OAuth loopback, `NetworkStats`, E2E rewrite hook, proxy, trust store on Win/Linux |
| 18 | R7-02, R7-03 | Requester/stream/progress cases; fuzz `sxcu`; E2E cases |
| 19 | R8-01, R8-02, R8-06..R8-08 | streaming `Process`; real FFmpeg runs (fake-ffmpeg exists); GIF raster via R3-03; player decode; their windows |

Unit trace gaps by owner (first owner, top items):

- **F-DST** ×78 (R7-06..R7-11)
- F-UP ×26 (R7-05)
- F-RGN ×17 (R5-11)
- F-APP ×12 (R5-08/R5-09)
- F-CU ×11 (R7-03/R7-12)
- F-CAP ×10 (R5-10)
- F-REC ×9 (R8-03)
- F-TASK ×8
- F-INT ×7 (R9-09)
- FS flows ×89

## 6. Integration testing: review and next steps

**State today.** All feature tests run on the real kernel (`TestKernel`) with the fake platform. That is good
integration *inside* one feature. But:

1. **No test composes two real features.** Every test is `KernelBuilder::new().add(<one feature>).add(<probe/stub>)`
   (checked: no feature crate has another feature as a dependency, as designed). Event, slice and command contracts
   *between* features are therefore untested. For example:
   - tasks → history append;
   - settings change → hotkeys re-register;
   - settings → jobs table;
   - recovery → tasks persist-before-risk;
   - workflows → jobs → tasks.
2. There is no headless composition root (R4-12 `todo`) and no flow sweep (R4-13 `todo`). So invariant I12 (every job
   has a handler) and the 89 FS flow gaps cannot be closed.
3. The `$TS` main-process integration tests in `apps/desktop/test` (466 cases) have no Rust port yet. Examples:
   `startup-order`, `startup`, `deferred-start`, `event-routing`, `intents`, `intent-handlers`, `shell-jobs`,
   `tool-jobs`, `pipeline-steps`, `crash-recovery`, `session-end`. So do `packages/core/test/stores/stores-wiring` and
   `services/hotkey-workflow-services`. They belong to R4-12/R4-13/R5-08.
4. Platform contract suites run on the fakes and macOS native only.
5. The oracle covers only naming (2,112), FFmpeg argv (336) and effects (914 goldens).
6. No HTTP exchange fixtures exist. The destination logic has nothing to replay.

**Do next, in this order.** Each item is one PR. All of them fit `any` unless noted.

| # | Card | Do | Done when |
|---|---|---|---|
| I1 | R4-12 | Create `features/catalog` (per the R4-12 phase entry; `all()` in install order) that adds all 17 existing features in install order, plus `HandlerTable::fill_from` and `jobs.configure` from settings. Skeleton `apps/cli` binary: `sharex-cli --version`, `config get/set`. | `features/catalog/tests/build.rs`: builds; 0 contribution conflicts; the unhandled-job list equals an explicit allow-list in `features/catalog/tests/i12_allow.txt` (jobs owned by features not yet written). The list may only shrink; a test fails if it grows. |
| I2 | R4-13 | `features/catalog/tests/robustness.rs`: `robustness::run` on the full composition (every command × every origin × junk). | 0 violations; `dispatched == commands × origins × junk` |
| I3 | R4-13 | Cross-feature flow tests, one file per FS group, `/// Covers: [FS-…]`: `fs01_settings_lifecycle.rs` (FS-01-04..11: load → change → backup → restart → same state), `fs06_after_capture.rs` (FS-06-06/09), `fs16_notifications.rs` (FS-16-04/06), `fs17_history.rs` (FS-17-07/09/10). | `cargo xtask trace --card R4-13` green for these ids |
| I4 | R4-13 | Restart round trip: start on `MemoryFileSystem`, change settings, history and recovery, drop the kernel, start again on the same fs. Assert `state.inspect()` is equal apart from volatile slices. Port the logic half of `$TS` `settings-lifecycle`, `history-append` and `overlay-crash-recovery`. | 3 tests green; mutation check: skip the debounced write and the test fails |
| I5 | R4-13 | Port `$TS` `apps/desktop/test/{startup-order,deferred-start,event-routing,intents,intent-handlers,shell-jobs,tool-jobs,pipeline-steps,crash-recovery,session-end}.test.ts` and `packages/core/test/stores/stores-wiring.test.ts` to `features/catalog/tests/` (same test names). | `cargo xtask port-count --card R4-13` equals the `$TS` count; anything left out is listed in the handoff with its reason |
| I6 | R2-08 + R7-02 | Requester on the existing `ReplayHttpClient` + `Exchange` (`crates/platform/src/fake/net.rs`). Add `fixtures/http/<destination>/<case>.json` (request matcher + canned response), copied from the inline exchanges in `$TS` `packages/core/test/uploaders/destinations/*.test.ts` and `helpers.ts`, with one MANIFEST row each. | the first destination (Imgur) passes from fixtures; this unblocks the 78 F-DST ids (R7-06..R7-11), which are pure work any machine can run |
| I7 | R1-11 + platform | `Process` already has `spawn`, `write_stdin`, `wait`, `kill_tree`; add `next_line(timeout)` so output is read while the process runs (fake + macOS native). Contract: lines arrive before `wait` returns; `kill_tree` ends it within 2 s. | the R8-07 converter test sees progress `[25,50,100]` *before* exit against `fixtures` fake-ffmpeg |
| I8 | R0-09 (local-any, Node 22) | Export the remaining oracle corpora on a `$TS` worktree: settings normalise/migrate, pipeline-plan, sxcu parse/run, http-codec (multipart/SigV4/OAuth1 signatures), hotkey defaults, tools-data (hash, indexer, QR). | each corpus has a replay test; `fixtures/MANIFEST.md` rows |
| I9 | new `fuzz/` crate | `cargo fuzz` targets `zip_safe`, `sxcu`, `config_decode`, `sharex_json`, `history_format`, `native_message`. `fuzz.yml` runs each for 60 s. | `cargo +nightly fuzz run <t> -- -runs=100000` clean; closes the fuzz items in R2-02/R2-07/R7-03 |
| I10 | R5-01..R5-04 (local-win, local-linux) | Run the existing contract suites on native Windows and Linux: `cargo test -p sx-platform --features native-tests`. | results in each handoff |

## 7. E2E testing: review and next steps

**State today.** No E2E exists:

- `crates/control`, `crates/e2e-client`, `crates/shell` and `apps/desktop` do not exist.
- `cargo xtask e2e` is a stub, and it names the wrong card (R5-16; it should be R5-07).
- `.github/workflows/e2e.yml` skips itself until `apps/desktop/Cargo.toml` exists.
- `apps/desktop/tests/e2e/E2E-REPORT.md`, which CLAUDE.md rule 10 requires, does not exist.
- Spike RS5 (R0-14) proved the method on a real macOS window: inspect, click, type, settle and screenshot through a
  control channel. Medians: ping 0.14 ms, inspect 0.5 ms, click 50 ms, screenshot 67 ms.
- RS5 has no auth token, no env gate and no headless runner.

**Critical path:** R5-05 (enough widgets) → R5-06 shell → R5-07 control + harness → R5-08 desktop root → R5-16 smoke.
Nothing E2E can start before R5-07.

| # | Card | Do | Done when |
|---|---|---|---|
| E1 | R5-06 | `crates/shell`: eframe frame loop, viewport registry (one per window kind), intents, toast area, prompts. All decisions in `render_*` (convention §8). | an `egui_kittest` test opens the main viewport and finds `main.root` in the AccessKit tree |
| E2 | R5-07 | `crates/control` (in-app, compiled only with feature `e2e`): promote `spikes/rs5-control`. Gate (architect §7.13): `SHAREX_CONTROL_PORT` **and** `SHAREX_CONTROL_TOKEN` must both be set, and the first request must be `auth`; without them there is no listener. Methods: `inspect`, `click(id)`, `type(id,text)`, `key(chord)`, `settle`, `screenshot(viewport)`, `state.inspect`, `dispatch(cmd,json)`, `clock.advance(ms)`, `http.route(match,response)`, `fs.seed(path,bytes)`, `reset`. | a negative test: without the token the port is closed; with a wrong token every call is refused |
| E3 | R5-07 | `crates/e2e-client`: `Session::start()` (one app per test file, `reset` before each test, the same as `$TS` `useSession`). Port the `$TS` `e2e/support/*` helpers: `session.ts` → `session.rs`, `pipeline.ts` → `pipeline.rs`, `mock-server.ts` → `mock_http.rs` (via `http.route`), `settings-sweep.ts` → `settings_sweep.rs`, `visual.ts` → `visual.rs` (pixel diff with the R3-02 golden harness), `recording.ts`, `png.ts`. | `harness.test.ts` ported (proves the helpers themselves) |
| E4 | R5-07 | Implement `cargo xtask e2e [--suite <file>] [--visual]`: build `--profile e2e`, run `apps/desktop/tests/e2e/*.rs` one file at a time, write `target/e2e/results.json`, then rewrite the result columns of `E2E-REPORT.md` (pass/fail, OS, date). Fix the stub's card number. | running it twice gives the same report; a failing case turns its row red |
| E5 | R5-07 | Create `apps/desktop/tests/e2e/E2E-REPORT.md` now, with one row per `$TS` file (182) and its owning card from the table below, status "not ported". | `cargo xtask trace --side e2e` and the report agree on counts |
| E6 | R5-08 + R5-16 | First vertical slice: `smoke`, `app-lifecycle`, `harness` and `log-file` on macOS, then `xvfb-run` on Linux CI. | `e2e.yml` green on `macos-14` and `ubuntu-22.04` |
| E7 | every UI card | Write screen tests in the same PR as the screen. Each one ports its `visual-*` case with a Rust baseline under `apps/desktop/tests/e2e/visual/<os>/`; the `$TS` PNG is kept beside it for the R9-15 review. | the card's `trace --card <id> --side e2e` is green |

**Port map: `$TS` E2E files → Rust E2E cards.** The table covers all 182 files and 1,019 cases (computed from
`git ls-tree 6f1119d1 apps/desktop/e2e`):

| Rust card | Files | Cases | `$TS` files (`apps/desktop/e2e/<name>.test.ts`) |
|---|---|---|---|
| R5-16 lifecycle, dialogs, onboarding | 26 | 115 | smoke, harness, app-lifecycle, app-windows, checklist-page, common-dialogs, common-windows, cov-c-backup, cov-c-onboarding, cov-d-dialogs, cov-d-start-screen, idle-release, import-wizard, interaction-dialogs, log-file, login-launch, onboarding, overlay-crash-recovery, permission-toast, settings-lifecycle, settings-secrets, startup-features, visual-common, w3-int-launch, w3-mac-permissions, window-host-release |
| R5-17 hotkeys, workflows, jobs | 7 | 28 | cov-c-hotkeys, hotkeys-startup, jobs, settings-hotkeys, settings-workflows, w3-int-hotkeys, w3-mac-jobs |
| R5-18 capture, overlay | 11 | 79 | capture-effect-presets, capture-flags, capture-kinds, capture-overlay, capture-warmup, capture-windows, overlay-lazy-annotation, region-capture-annotate, visual-capture, w3-int-capture, w3-tools-b-capture |
| R5-19 pipeline, tasks, toasts | 14 | 120 | cov-c-pipeline, cov-d-toast-viewer, picture-size, pipeline-capture-flags, pipeline-dialogs, pipeline-flows, shell-toast, task-actions, task-completion, task-drop-remove, task-grid-pictures, task-tiles, task-toast-actions, visual-pipeline |
| R5-20 main window, tray, menus | 11 | 88 | cov-c-toolbar, cov-d-empty-states, cov-d-main-window, cov-e-navigation, main-window, shell-app-windows, shell-main-window, shell-quick-windows, shell-toolbar-drop, shell-tray-menu, visual-shell |
| R5-21 settings windows | 12 | 51 | cov-c-application-settings, cov-c-service-cards, cov-c-task-editors, runtime-settings, settings-appearance, settings-application(-sweep), settings-fanout, settings-task(-sweep), visual-settings, w3-int-settings |
| R6-07 editor, effects, pin, viewer | 21 | 104 | editor-* (12), cov-e-editor-canvas, cov-e-editor-panels, cov-d-image-effects, image-effects-operations, image-effects-window, cov-d-pin-options, pin-to-screen, image-viewer, visual-editor |
| R7-16 uploads, destinations | 18 | 105 | uploads, upload-after-flags, upload-entries, upload-entry-windows, destinations, destination-* (8), custom-uploader, cov-c-custom-uploader, cov-c-destination-editors, cov-d-response, visual-destinations |
| R7-17 history, watch folders | 11 | 56 | history-actions, history-append, history-image, history-no-os-thumbnails, history-window, cov-d-history, watch-folders(-settings, -timing), cov-b-remote-storage, visual-history |
| R8-09 recording | 7 | 43 | recording, recording-options, recorder-setup, cov-b-recorder, cov-c-ffmpeg-options, ffmpeg-missing, w3-tools-b-ffmpeg-download |
| R8-10 scrolling, auto capture, video tools | 13 | 55 | capture-scrolling, cov-b-scrolling, auto-capture-timing, cov-b-auto-capture, tools-video, cov-b-video-{converter,player,thumbnailer,trimmer}, cov-b-gif-{maker,trimmer}, w3-tools-a-video, w3-tools-b-video |
| R9-13 tool windows | 23 | 144 | tool-windows, tools-data, tools-scenarios, tools-background-remover, image-tools, system-tools, ocr, ocr-packs, cov-a-{analyze,color-picker,data-tools,image-tools,system-tools}, cov-d-print, visual-tools, visual-w3-tools-b, w3-mac-frozen-tools, w3-tools-a-{analyze-indexer,image-tools,ocr-color-metadata}, w3-tools-b-{actions,ruler,window-tools} |
| R9-14 OS integration, CLI, updates | 8 | 31 | integration-cli, w3-int-integration, w3-mac-integration, cov-c-import-integrations, update-flow, update-real-updater, cov-d-update, host-impls |

E2E rules carried over from `$TS` (see `IMPLEMENTATION_GUIDE.md` §4.9):

- use fakes for the clock, HTTP, the capturer and the file chooser, never real network;
- keep one app instance per file;
- `settle` after every action, never `sleep`;
- record the `$TS` "weak tests" listed in the `$TS` `E2E-REPORT.md` as weak, rather than copying their gaps.

## 8. Benchmarks and performance

None exist. R3-18 can start **now**, because the libraries it measures are done:

- `libs/codecs/benches/encode.rs`: PNG 4K (`$TS` 1,512.85 ms), JPEG 4K q90 (530.85 ms), GIF 100 frames (9,676.75 ms).
- `libs/editor-core/benches/render.rs` or `libs/annotations`: editor 4K with 50 annotations (565.08 ms).
- `libs/effects/benches/catalog.rs`: one run per effect group on 1080p.
- `xtask/budgets/imaging.toml` holds the limits. Implement `cargo xtask budget` and fix its card number (R3-18, not
  R9-15). The rules: fail when more than 20 % slower than the last Rust baseline, or more than 2× slower than `$TS`.

R9-16 (soak, start-up, memory vs `$TS` `apps/desktop/bench/*`) has to wait for `apps/desktop`. RS8 (R0-17) already has
the macOS start-up and memory baseline to compare against.

## 9. Housekeeping found by this review

| Problem | Fix |
|---|---|
| `PROGRESS.md` stops at R1/R2: no entries for R2-02..R8, and duplicate entries (R1-06, R1-08, R1-10 ×3) | add one entry per card closed since then; remove the duplicates |
| `handoffs/R3-11.md` and `R3-12.md` missing | write them from the code and tests (the rows above now say MISSING) |
| ADRs 0010, 0015 and 0017 are listed in `docs/adr/README.md` but have no files | write 0017 before R7-01 continues; 0010 with R4-02; 0015 with R7-04 |
| Commits `8dfa8e40` and `029beaaf` bundle 20+ cards each | one card per commit from now on (AGENT_PROTOCOL), so each can be reviewed and reverted |
| `cargo deny` warnings (unused licence allowances, duplicate `base64`) | drop the unused allowances; the `base64` duplicate comes from `usvg` and is acceptable, record it in `docs/dependencies.md` |
| `IMPLEMENTATION_GUIDE.md` §1 and §3 predate the spike and R3–R8 commits | refresh §1.1 counts and the §3 queue from this review |

## 10. What next: the ordered queue

Two lanes can run at the same time.

**Lane UI (critical path, local-mac first).** This is what turns the branch into an app:

1. **R5-05 finish:** the ≈ 15 missing widgets, compile `kit_tests.rs`, `gen-theme --check`.
2. **R4-12:** headless composition and `sharex-cli` skeleton (I1). R5-08 needs it.
3. **R5-06:** shell (E1).
4. **R5-07:** control channel, e2e-client, `xtask e2e`, `E2E-REPORT.md` (E2–E5).
5. **R5-08 + R5-16:** desktop composition root and the first E2E slice (E6). Turn `e2e.yml` on.
6. **R5-09 → R5-20:** main window, tray, menus.
7. **R5-10 + R5-11 → R5-18:** capture and overlay.
8. **R5-12 → R5-19, R5-13/R5-14 → R5-21, R5-15:** the remaining R5 screens.
9. **R6-01..R6-06 → R6-07:** the editor. First finish **R3-16** (EditorCore 49 cases, tool state machine).
10. **R7-12..R7-15, R8-03/04/05, R9-01..R9-07:** then their E2E cards.

**Lane headless (any machine, no display).** Keep agents busy while the UI lane is serial:

1. **R4-13:** I2–I5 (composition robustness, FS flows, restart round trips, `$TS` desktop-test ports).
2. **I6 then R7-04, R7-05, R7-06..R7-11:** Requester and fake HTTP, then the 78 F-DST ids. This is the biggest pure
   block left (≈ 26 % of all unit gaps).
3. **R3-18:** benchmarks and budgets (§8).
4. **I7:** streaming `Process`. Then close R8-01/R8-07/R8-08 live progress, and R8-03 recording feature (headless).
5. **R3-11/12/13:** write the missing handoffs, fix or record the three golden diffs, legacy parity.
6. **R2 tails:** typed config structs (R2-02), `recording/options-model` and the other R2-16 gaps, AES (R2-08).
7. **I8 + I9:** oracle corpora and the fuzz crate.
8. **§9 housekeeping.**

**Lane OS (owner machines).** Windows and Linux runs of R0-01/R0-07 CI, R0-10..R0-17 spike legs and R5-01..R5-04
native backends (I10). Start them early. Every R5+ E2E card says "local-mac and local-win and local-linux", and none can
close on macOS alone.

**Milestones to track here.** Re-run the commands in §2 and update the numbers.

| Milestone | Measure | Today |
|---|---|---|
| M1: headless app | `sharex-cli` runs; composition robustness 0 violations; I12 allow-list | none |
| M2: first window | `cargo run -p sharex-desktop` opens the main window; `xtask e2e --suite smoke` green | none |
| M3: E2E harness | E2E trace gaps < 700 of 788 | 770 |
| M4: capture to history | capture → save → history row, E2E on mac + linux | none |
| M5: unit parity | unit trace gaps 0 (today 298) | 298 |
| M6: 3-OS | `ci.yml`, `native.yml` and `e2e.yml` green on all three OSes | not run |
