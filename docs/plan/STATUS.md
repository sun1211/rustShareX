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
| R2-08 | `libs/http-codec`: multipart, query, SigV4, OAuth 1.0a, OAuth 2 + PKCE flows | UP | M | any | R1-12 | P1-11 | partial | copilot-cli | (handoffs/R2-08.md) |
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
| R3-11 | Effects: Filters batch 4 (31) | IMG | L | any | R3-04, R3-02 | P2-13 | partial | direct | batch 4 effects + 26 tests pass; goldens replay; review handoff |
| R3-12 | Effects: Filters batch 5 (29) | IMG | L | any | R3-04, R3-02 | P2-14 | partial | direct | batch 5: 22 tests; golden replay ignored: stained_glass_border, starfield_border, windows11_window(max) differ from oracle |
| R3-13 | Legacy `ImageEffectsLib` effects (51), 1:1 | IMG | L | any | R3-04, R3-02 | P2-15 | partial | direct | 51 legacy effects registered, 57 tests; parts 1-3 have no $ORIG goldens except Part 2 Outline; pixel parity NOT VERIFIED |
| R3-14 | `libs/beautify`: background panel, watermark, thumbnails | IMG | M | any | R3-01, R3-02 | P2-16 | done | copilot-cli | macOS arm64; see handoffs/R3-14.md |
| R3-15 | `libs/annotations`: 19 annotation models and renderers, insertion assets | IMG | L | any | R3-01, R3-02 | P2-17, P4-11 | done | copilot-cli | macOS arm64; see handoffs/R3-15.md |
| R3-16 | `libs/editor-core`: tools, interaction state machine, history, image operations | IMG | L | any | R3-15, R3-04 | P2-18 | partial | direct | editor-core core, geometry, options, toolbar: 78 tests; F-ED-29 trace gap |
| R3-17 | `libs/stitching` and `libs/tools-image` | IMG | L | any | R3-01, R3-03 | P2-19, P2-23, P2-24 | done | direct | 84 tests, 5 goldens; WebP lossless only (update dependencies.md) |
| R3-18 | Imaging benchmarks and budgets | IMG | S | local-any | R3-05..R3-16 | P2-28 | todo |  |  |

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
| R4-08 | `tasks` C: file and text jobs, completion, clipboard formats, delete rule | FEAT | M | any | R4-06, R4-03, R2-06 | — | partial | direct | 24 tests, I17; upload-then-delete needs R7-05 |
| R4-09 | `history` feature | FEAT | M | any | R1-09, R2-09 | P1-27 | done | copilot-cli | headless crate; native SQLite not verified (handoffs/R4-09.md) |
| R4-10 | `recovery` core feature: recovery folder and crash recovery | FEAT | S | any | R1-09 | — | done | copilot-cli | headless; see handoffs/R4-10.md |
| R4-11 | `actions` feature: external programs | FEAT | S | any | R1-09, R2-06 | P3-24 | done | copilot-cli | headless; see handoffs/R4-11.md |
| R4-12 | Headless composition and `sharex-cli` skeleton | APP | M | any | R4-05, R4-08 | — | todo |  |  |
| R4-13 | Composition and robustness tests; flow scenario sweep (unit side) | QA | M | any | R4-01..R4-11 | — | todo |  |  |
| R4-14 | `update` feature: update check logic | FEAT | S | any | R4-01 | — | done | direct | 24 tests; real feed NOT VERIFIED |

## R5 · [`phase-R5-desktop-shell-capture.md`](phase-R5-desktop-shell-capture.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R5-01 | Native platform A: files, paths, launcher, processes, sound, single instance, policies, dialogs, history DB | PLAT | L | local-mac and local-win and local-linux | R1-10, R1-11, R0-12 | P3-01 | partial | direct | macOS only: native shell, 30 tests with native-tests; Windows/Linux NOT VERIFIED |
| R5-02 | Native platform B: displays, screen capture, cursor, wallpaper (incl. Wayland portal) | PLAT | L | local-mac and local-win and local-linux (+ Wayland) | R0-10 (ADR 0008), R1-11 | P3-09, P3-26 | partial | direct | macOS only: displays, capture, cursor, wallpaper, windows, permissions, clipboard |
| R5-03 | Native platform C: windows, input, permissions, clipboard | PLAT | L | local-mac and local-win and local-linux | R1-11 | P3-10, P3-16, P0-18 | partial | direct | macOS only; InputHooks, control_at not implemented |
| R5-04 | Native platform D: global hotkeys, tray, secure store | PLAT | M | local-mac and local-win and local-linux | R0-12, R1-10, R1-11 | P3-08 | partial | direct | macOS only: desktop shell, single instance, tray, hotkey conflict |
| R5-05 | `crates/ui-kit`: theme tokens, fonts, icons, widgets, accessibility ids | UI | L | any | R0-13 (ADR 0013) | — | partial | direct | theme, fonts, icons, a11y ids, Button/Checkbox/Switch/ProgressBar; kit_tests.rs not wired yet |
| R5-06 | `crates/shell`: frame loop, viewports, intents, menus, toasts area, progress, prompts | UI | L | local-any | R5-05, R1-09, R0-10 (ADR 0004) | P3-02, P3-05 | todo |  |  |
| R5-07 | Control channel, E2E client and harness | QA | L | local-any | R0-14, R5-06 | P3-21 | todo |  |  |
| R5-08 | `apps/desktop` composition root and start-up sequence | APP | M | local-any | R5-01, R5-04, R5-06, R4-12 | P3-03 | todo |  |  |
| R5-09 | Tray, tray menu and main window | UI | L | local-any | R5-08, R2-18 | P3-06, P3-07 | todo |  |  |
| R5-10 | `capture` feature: every capture kind | FEAT | L | local-any | R5-02, R5-03, R4-05, R2-16 | P3-14 | todo |  |  |
| R5-11 | Region capture overlay (and annotations during capture) | UI | L | local-mac and local-win and local-linux | R5-10, R5-06, R3-15 | P3-11, P3-12, P3-13 | todo |  |  |
| R5-12 | Pipeline dialogs, toasts and sounds | UI | L | local-any | R5-06, R4-06, R4-03 | P3-17, P3-18 | todo |  |  |
| R5-13 | Application settings window | UI | L | local-any | R5-06, R4-01, R4-02 | P3-19, P7-22 | todo |  |  |
| R5-14 | Task settings, hotkey (workflow) settings, action editor | UI | L | local-any | R5-13, R4-04, R4-11 | P3-20 | todo |  |  |
| R5-15 | Onboarding and permissions checklist, start screen, about, debug log | UI | M | local-mac + local-any | R5-06, R4-03 | P3-22, P3-23 | todo |  |  |
| R5-16 | E2E: lifecycle, single instance, settings files, common dialogs | QA | L | local-mac and local-win and local-linux | R5-07, R5-08, R5-13, R5-15, R4-10 | P3-27 | todo |  |  |
| R5-17 | E2E: hotkeys, workflows and every job's entry path | QA | L | local-mac and local-win and local-linux | R5-07, R5-08, R5-14, R4-05 | P3-28 | todo |  |  |
| R5-18 | E2E: capture kinds and region overlay | QA | L | local-mac and local-win and local-linux | R5-07, R5-11 | P3-29 | todo |  |  |
| R5-19 | E2E: after-capture pipeline, queue, notifications, task actions | QA | L | local-mac and local-win and local-linux | R5-07, R5-12, R4-07, R4-08 | P3-30 | todo |  |  |
| R5-20 | E2E: main window, menus, tray (actions toolbar and drop window when they land) | QA | L | local-mac and local-win and local-linux | R5-07, R5-09 | P3-31 | todo |  |  |
| R5-21 | E2E: application, task and workflow settings windows | QA | L | local-mac and local-win and local-linux | R5-07, R5-13, R5-14 | P3-32 | todo |  |  |

## R6 · [`phase-R6-editor.md`](phase-R6-editor.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R6-01 | Editor viewport host: canvas, render cache, interaction, document lifecycle | UI | L | local-any | R3-16, R5-06, R5-08 | P4-01, P4-03 | todo |  |  |
| R6-02 | Editor toolbars, tool options, pickers, context menu, toolbar customisation | UI | L | local-any | R6-01 | P4-02 | todo |  |  |
| R6-03 | Editor image operations and effects in the editor | UI | M | local-any | R6-01, R3-05..R3-12 | P4-04, P4-05 | todo |  |  |
| R6-04 | Editor windows and entry points; Background panel | UI | M | local-any | R6-01, R3-14, R4-07 | P4-06, P4-08 | todo |  |  |
| R6-05 | Image effects window and packager | UI | M | local-any | R3-04, R3-13, R5-06 | P4-07 | todo |  |  |
| R6-06 | Pin to screen and image viewer | UI | M | local-any | R5-06, R2-16 | P4-09, P4-10 | todo |  |  |
| R6-07 | E2E: editor, effects window, pin, viewer | QA | L | local-mac and local-win and local-linux | R6-01..R6-06, R5-07 | P4-12 | todo |  |  |

## R7 · [`phase-R7-uploaders.md`](phase-R7-uploaders.md)

| ID | Title | Lane | Size | Fit | Depends on | Ports | Status | Owner | Notes |
|---|---|---|---|---|---|---|---|---|---|
| R7-01 | Native network clients: HTTP, FTP/FTPS, SFTP, SMTP, OAuth loopback, trust store | PLAT | L | local-any | R0-16 (ADR 0007), R1-11 | P5-03 | partial | direct | native HTTP (ureq+rustls) and ftp/sftp/smtp/oauth modules compile; see handoff for verified parts |
| R7-02 | `libs/uploaders` framework: registry, types, filters, validation, errors | UP | M | any | R2-08, R2-04 | P5-01 | partial | copilot-cli | macOS arm64; see handoffs/R7-02.md |
| R7-03 | `libs/sxcu`: custom uploader engine | UP | L | any | R2-08, R2-01 | P5-05 | partial | copilot-cli | see handoffs/R7-03.md |
| R7-04 | `upload` feature A: uploader config, accounts, OAuth flavours | UP | L | any + human (app registrations) | R7-01, R7-02, R4-01 | P5-04, P5-04b | todo |  |  |
| R7-05 | `tasks` D: upload step and after-upload tasks | FEAT | L | any | R4-06, R4-08, R7-02, R7-03, R7-04 | P5-02 | todo |  |  |
| R7-06 | Destinations: image uploaders | UP | L | any | R7-02 | P5-06 | todo |  |  |
| R7-07 | Destinations: text uploaders | UP | M | any | R7-02 | P5-07 | todo |  |  |
| R7-08 | Destinations: cloud A (Dropbox, OneDrive, Google Drive, Box) | UP | M | any | R7-02 | P5-08 | todo |  |  |
| R7-09 | Destinations: cloud B (S3 and compatible, GCS, Azure, Backblaze B2) | UP | M | any | R7-02 | P5-09 | todo |  |  |
| R7-10 | Destinations: self-hosted, simple and account-based file hosts | UP | L | any | R7-02 | P5-10a, P5-10b | todo |  |  |
| R7-11 | Destinations: FTP, email, shared folder, YouTube; URL shorteners; sharing services | UP | L | any | R7-02 | P5-11, P5-12, P5-13, P5-14 | todo |  |  |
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
