# Module map: `$TS` → Rust

Every folder of `$TS` (branch `main` @ `6f1119d1`) with its Rust home, the kind of port and the card that does it.
Sizes are `$TS` source lines (without tests) to help size cards.

## 1. Port kinds

| Kind | Meaning |
|---|---|
| **T** translate | Same algorithm and data, rewritten in idiomatic Rust; `$TS` tests translated 1:1 |
| **R** redesign | Same behaviour, new structure (service → kernel feature; React screen → egui; IPC → none) |
| **C** crate | Replaced by a Rust crate; only the `$TS` wrapper logic and tests are ported |
| **N** native | OS code rewritten against native APIs (`windows`, `objc2`, `x11rb`, `ashpd`) |
| **D** drop | Not needed in a single-process native app (reason given) |

## 2. Packages at a glance

| `$TS` package | Lines | Rust home | Kind |
|---|---|---|---|
| `packages/core` (domain, formats, pure features) | ~60k | `crates/contracts` + `libs/*` | T |
| `packages/core` (services, stores, wiring) | ~12k | `features/*` | R |
| `packages/core` (interfaces, testing) | ~3k | `crates/platform` traits + fakes + contract suites | R |
| `packages/node` | 2.0k | `crates/platform/src/native/**` | C / N |
| `packages/canvaskit` | 0.5k | `libs/raster` | C |
| `packages/protocol` | 1.7k | — | D (single process) |
| `packages/react` | 0.3k | — | D (read view + intents) |
| `packages/ui-dom` | 25.4k | feature `ui` modules, `crates/shell`, `crates/ui-kit` | R |
| `packages/tokens` | 0.1k | `crates/ui-kit/theme` (generated) | R |
| `packages/i18n` | 0.6k | kernel i18n + per-feature `.ftl` + `xtask i18n` | R |
| `apps/desktop/src/main` | ~10k | `apps/desktop`, `crates/platform/native`, features | R / N |
| `apps/desktop/src/{renderer,overlay,preload}` | ~1.5k | shell + feature UIs | R / D (preload) |
| `apps/desktop/src/imaging` | 0.6k | kernel CPU pool | D (utility process) |
| `apps/desktop/src/native-messaging-host` | 0.1k | `apps/native-host` | T |
| `apps/desktop/native/macos` (Swift) | — | `crates/platform/src/native/macos` | N (in process) |
| `apps/cli` | 1.5k | `apps/cli` | T |
| `tools/*.mjs`, `*.py` | — | `xtask` | T |

## 3. Detailed map

### 3.1 `packages/core/src/domain`, `errors`, `log`

| `$TS` path | Rust home | Kind | Card |
|---|---|---|---|
| `domain/jobs/` | `crates/contracts/src/jobs.rs` | T | R1-01 |
| `domain/flags/` | `crates/contracts/src/flags.rs` | T | R1-01 |
| `domain/models/` (ids, task, history, workflow types) | `crates/contracts` (shared) + owning libs | T | R1-01, R2-02 |
| `domain/models/` (geometry) | `libs/geometry` | T | R1-02 |
| `domain/models/` (settings types, 4.1k lines) | `libs/config` (generated) | T | R2-02..R2-04 |
| `domain/rules/` | `libs/name-pattern` (file names, X14), `libs/geometry`, `libs/ffmpeg` (even size) | T | R2-05 |
| `errors/` | per-crate `thiserror` + `crates/contracts/src/message.rs` | R | R1-12 |
| `log/` | kernel `observe` (tracing + redacting layer) | R | R1-08 |

### 3.2 `packages/core/src/formats`

| `$TS` path | Lines | Rust home | Kind | Card |
|---|---|---|---|---|
| `sharex-json/` | 0.3k | `libs/sharex-json` | T | R2-01 |
| `name-pattern/` | 0.5k | `libs/name-pattern` | T | R2-05 |
| `tokens/` | 0.4k | `libs/tokens` | T | R2-06 |
| `zip/`, `sxie/` | 0.2k | `libs/zip-safe` (`zip` crate) | C + T | R2-07 |
| `http/`, `crypto/`, `encoding/` | 0.7k | `libs/http-codec` (RustCrypto) | C + T | R2-08 |
| `history/` | 0.3k | `libs/history-format` (`quick-xml`) | C + T | R2-09 |
| `ffmpeg/` | 0.9k | `libs/ffmpeg` | T | R2-10, R2-11 |
| `metadata/` | 3.5k | `libs/metadata` | T | R2-12 |
| `image/` | 2.2k | `libs/codecs` (`image`, `png`, `gif`, own quantizers) | C + T | R3-03 |

### 3.3 `packages/core/src/features`

| `$TS` path | Lines | Rust home | Kind | Card |
|---|---|---|---|---|
| `settings/` | 1.2k | `libs/config` + `features/core/settings` | T / R | R2-02, R2-04, R4-01 |
| `settings-ui/` | 1.4k | `features/core/settings` (page model) + `ui` | R | R4-01, R5-13 |
| `workflows/` | 0.2k | `libs/config` | T | R2-03 |
| `hotkeys/` | 0.3k | `libs/hotkeys-model` | T | R2-15 |
| `jobs/`, `pipeline/`, `task-actions/` | 1.0k | `libs/pipeline-plan` | T | R2-14 |
| `naming/` | 0.2k | `libs/name-pattern` | T | R2-05 |
| `cli/`, `native-messaging/` | 0.3k | `libs/cli-args`, `libs/native-message` | T | R2-13 |
| `app-menu/` | 0.7k | `libs/menu-model` | T | R2-18 |
| `capture/`, `pin/`, `imaging/` | 1.3k | `libs/capture-math` | T | R2-16 |
| `recording/` | 0.9k | `libs/recording-model` + `libs/ffmpeg` | T | R2-16, R2-10 |
| `color/` | 0.8k | `libs/color` (+ gradients/matrices in `libs/raster`) | T | R2-06, R3-01 |
| `history/` | 0.5k | `libs/history-format` | T | R2-09 |
| `oauth/` | 0.4k | `libs/http-codec` | T | R2-08 |
| `custom-uploader/` | 1.2k | `libs/sxcu` | T | R7-03 |
| `uploaders/` (framework + 33 destination modules) | 5.8k | `libs/uploaders` | T | R7-02, R7-06..R7-11 |
| `image-effects/` (232 + 51 legacy) | 18.2k | `libs/effects` | T | R3-04..R3-13 |
| `editor/` (core, annotations, render) | 5.9k | `libs/editor-core`, `libs/annotations` | T | R3-15, R3-16 |
| `beautifier/`, `watermark/`, `thumbnails/` | 0.8k | `libs/beautify` | T | R3-14 |
| `scrolling-capture/` | 0.2k | `libs/stitching` | T | R3-17 |
| `tools/image`, `image-comparer`, `icon-converter.ts`, `background-removal` | ~1.2k | `libs/tools-image` | T | R3-17 |
| `tools/` (hash, indexer, qr, color-picker, analyze-image, gif-*, video-*, network-monitor, monitor-test, ruler, mouse-highlighter, format.ts) | ~3.2k | `libs/tools-data` | T | R2-17 |
| `tools/actions-toolbar.ts` | — | `libs/menu-model` | T | R2-18 |
| `ocr/` | 0.1k | `libs/tools-data` (pack manifest) | T | R2-17 |
| `image-viewer/`, `print/`, `integration/`, `remote-storage/`, `watch-folders/` | 0.4k | the owning features | R | R6-06, R9-07, R9-09, R7-15 |

### 3.4 `packages/core/src/services` (68 files, 12.1k lines) → features

| `$TS` service(s) | Rust feature | Card |
|---|---|---|
| `settings-service`, `settings-editor`, `task-settings-editor`, `backup-service` | `features/core/settings` | R4-01 |
| `import-service`, `history-migration` | `features/core/settings` (import) | R4-02 |
| `notification-service`, `hotkey-notices` | `features/core/notifications` | R4-03 |
| `recent-tasks-service` | `features/core/recent` | R4-03 |
| `permission-service` | `features/core/permissions` | R4-03 |
| `workflow-service`, `hotkey-service` | `features/domain/{workflows,hotkeys}` | R4-04 |
| `job-service` | `features/domain/jobs` | R4-05 |
| `task-service/`, `upload-tasks-service`, `task-actions-service` | `features/domain/tasks` (queue) | R4-06 |
| `image-pipeline-service`, `image-task-service`, `image-effects-service` | `features/domain/tasks` (image steps) | R4-07 |
| `task-completion`, `clipboard-service`, `destination-actions` | `features/domain/tasks` (completion) | R4-08 |
| `history-service`, `history-actions-service` | `features/domain/history` | R4-09 |
| `actions-service` | `features/domain/actions` | R4-11 |
| `update-service` | `features/domain/update` | R4-14 |
| `app-service` | `apps/desktop` composition + `settings` | R5-08 |
| `capture-service`, `screen-color-picker-service` | `features/domain/capture`, `tools-screen` | R5-10, R9-03 |
| `event-bus` | kernel event bus | R1-07 |
| `uploader-config-service`, `account-service`, `custom-uploader-service` | `features/domain/upload` | R7-04 |
| `upload-service`, `upload-windows-service`, `upload-windows` | `features/domain/tasks` (upload) + `upload` UI | R7-05, R7-13 |
| `watch-folder-service`, `remote-storage-service` | `features/domain/{watch-folders,remote-storage}` | R7-15 |
| `ffmpeg-service`, `media-device-service` | `features/domain/recording` | R8-01, R8-02 |
| `recording-service` | `features/domain/recording` | R8-03 |
| `scrolling-capture-service`, `auto-capture-service` | `features/domain/{scrolling,auto-capture}` | R8-05, R8-06 |
| `video-tools-service`, `video-thumbnailer-service`, `gif-tools-service` | `features/domain/tools-video` | R8-07, R8-08 |
| `ocr-service`, `ocr-packs-service` | `features/domain/tools-data` | R9-01 |
| `background-remover-service`, `image-analysis-service` | `features/domain/tools-data` | R9-02 |
| `color-picker-service`, `ruler-service`, `mouse-highlighter-service` | `features/domain/tools-screen` | R9-03 |
| `qr-tool-service`, `metadata-service`, `indexer-service` | `features/domain/tools-data` | R9-04 |
| `image-tools-service` | `features/domain/tools-image` | R9-05 |
| `window-tools-service`, `clipboard-viewer-service`, `network-monitor-service` | `features/domain/tools-screen` | R9-06 |
| `pin-service`, `image-viewer-service` | `features/domain/{pin,viewer}` | R6-06 |
| `print-service` | `features/domain/print` | R9-07 |
| `integration-service`, `native-messaging-service` | `features/domain/integration` | R9-09 |

`stores/` and `wiring/` → kernel store and read view (R1-04). `interfaces/` → platform traits (R1-10, R1-11).
`testing/` → fakes, contract suites, `crates/test-support` (R1-09..R1-11, R3-02).

### 3.5 `packages/node/src` → `crates/platform/src/native`

| `$TS` adapter | Rust | Kind | Card |
|---|---|---|---|
| `node-file-system`, `node-file-sources`, `parcel-file-watcher` | `fs.rs` (std), `notify` | C | R5-01 |
| `node-process-launcher`, `node-ffmpeg-runner` | `process.rs` (std + Job Objects / process groups) | N | R5-01, R8-01 |
| `node-clock`, `node-random`, `node-hasher` | `time.rs`, `getrandom`, RustCrypto | C | R5-01 |
| `policy-source` | `policy.rs` (registry / CFPreferences / file) | N | R5-01 |
| `sqlite-history-store` (`node-sqlite3-wasm`) | `history_db.rs` (`rusqlite` bundled) | C | R5-01 |
| `file-log-sink` | kernel observe + rolling file | C | R5-08 |
| `node-http-client`, `ftp-client`, `sftp-client`, `smtp-client`, `loopback-oauth-receiver`, `remote-storage`, `ping` | `net/**` (ADR 0007 crates) | C | R7-01 |
| `ffmpeg-installer` | `features/domain/recording` (download job) | T | R8-01 |
| `media-device-sources`, `system-audio-source` | `media.rs`, `system_audio.rs` | N | R8-02 |
| `onnx-ml-runtime` | `ml.rs` (`ort`) | C | R9-02 |
| `node-cipher`, `node-secrets-cipher` | `secure_store.rs` (`keyring`) + `oscrypt.rs` import | C / N | R5-04, R4-02 |
| `node-regex-runner` | `libs/sxcu` (`fancy-regex`) | C | R7-03 |
| `node-key-value-store` | `FileSystem` + feature persistence | D | — |
| `interop.ts` | — | D (no JS interop) | — |

### 3.6 `apps/desktop/src/main` (~120 files)

| `$TS` files | Rust home | Kind | Card |
|---|---|---|---|
| `index`, `startup`, `create-services`, `deferred-start`, `intents`, `intent-handlers`, `service-map`, `session-end`, `error-reporter`, `perf-trace`, `responsive-pids` | `apps/desktop/src/{main,compose,launch,logging}.rs` | R | R5-08 |
| `single-instance` | platform `SingleInstance` | N | R5-01 |
| `ipc-transport`, `media-protocol`, `test-api` (IPC parts) | — | D | — |
| `test-api`, `test-hooks`, `e2e-*`, `fake-*`, `test-uploads` | `crates/control`, `apps/desktop/src/e2e_fakes.rs` | R | R5-07, R5-08 |
| `windows/{registry,defaults,event-routing}`, `dialog-window`, `lazy-window`, `idle-release`, `window-host-release` | `crates/shell` (viewports) | R | R5-06 |
| `overlays/*`, `capture-warmup`, `capture-targets-cache`, `frozen-tool-windows` | `features/domain/capture` (+ ui) | R | R5-10, R5-11 |
| `tray`, `tray-menu`, `tray-logo`, `menu-model`, `menu-actions`, `mac-menus`, `win-menus`, `app-menu-mac`, `app-menu-win`, `main-window`, `task-thumbnail`, `picture-size`, `picture-scaler-electron` | `features/domain/{tray,main-window}`, platform `Tray` | R | R5-09, R5-04 |
| `pipeline`, `notifications`, `upload-windows`, `drop-window`, `open-file`, `cloud-folder`, `file-head` | `features/domain/{tasks,upload}` | R | R5-12, R7-13 |
| `editor-host`, `editor-sessions`, `editor-transcode`, `editor-window-size`, `effects-windows` | `features/domain/{editor,effects}` | R | R6-01, R6-05 |
| `pin-windows`, `viewer-windows` | `features/domain/{pin,viewer}` | R | R6-06 |
| `history`, `history-host`, `history-worker`, `history-store-worker` | `features/domain/history` (jobs) | R | R4-09, R7-14 |
| `recorder-windows`, `recorder-setup-host` | `features/domain/recording` | R | R8-03, R8-04 |
| `scrolling-host` | `features/domain/scrolling` | R | R8-05 |
| `video-tools-host`, `video-tools-windows` | `features/domain/tools-video` | R | R8-07, R8-08 |
| `ocr-host`, `analyze-host`, `mouse-highlighter-host`, `tool-jobs`, `shell-jobs` | tool features | R | R9-01..R9-06 |
| `actions-toolbar`, `default-actions`, `program-confirm` | `features/domain/{actions-toolbar,actions}` | R | R9-07, R4-11 |
| `os-integration`, `login-item` | platform `Integration`, `features/domain/integration` | N | R9-09 |
| `updater`, `update-host`, `fake-update-port` | `features/domain/update`, platform `Updater` | R / N | R4-14, R9-11 |
| `install-import`, `electron-secure-store`, `crash-recovery` | `features/core/{settings,recovery}`, platform | R | R4-02, R4-10 |
| `runtime-settings-host`, `settings-window-host` | `features/core/settings` ui | R | R5-13 |
| `external-url`, `e2e-http` | platform `Launcher`, net e2e hook | N | R5-01, R7-01 |
| `wallpaper-png` | platform `WallpaperReader` | N | R5-02 |
| `adapters/*` (27 files) | `crates/platform/src/native/**` | N | R5-01..R5-04, R8-02, R9-01 |

### 3.7 `packages/ui-dom/src` → feature `ui` modules

| `$TS` area | Rust feature `ui` | Card |
|---|---|---|
| `primitives/`, `theme/`, `windows/registry.ts` | `crates/ui-kit`, `crates/shell` | R5-05, R5-06 |
| `main-window/` | `main-window` | R5-09 |
| `capture/region-overlay` | `capture` | R5-11 |
| `capture/scrolling`, `capture/auto-capture` | `scrolling`, `auto-capture` | R8-05, R8-06 |
| `pipeline/`, `notification/`, `dialogs/` | `tasks`, `notifications`, shell prompts | R5-12 |
| `settings/{application,kit,import-report}` | `settings` | R5-13 |
| `settings/{task,workflows}` | `workflows`, `hotkeys` | R5-14 |
| `settings/{destinations,custom-uploaders}` | `upload` | R7-12 |
| `settings/ffmpeg`, `recording/` | `recording` | R8-04 |
| `onboarding/`, `app-windows/` | `permissions`, `logs`, `main-window` | R5-15 |
| `editor/` | `editor` | R6-01..R6-04 |
| `image-effects/` | `effects` | R6-05 |
| `pin/`, `image-viewer/` | `pin`, `viewer` | R6-06 |
| `upload/` | `upload` | R7-13 |
| `history/` | `history` | R7-14 |
| `tools/remote-storage` | `remote-storage` | R7-15 |
| `tools/{video-*,gif-*}` | `tools-video` | R8-07, R8-08 |
| `tools/{ocr,analyze-image,background-remover,qr-code,hash-checker,metadata,directory-indexer}` | `tools-data` | R9-01, R9-02, R9-04 |
| `tools/image-tools` | `tools-image` | R9-05 |
| `tools/{color-picker,ruler,mouse-highlighter,window-tools,clipboard-viewer,monitor-test,network-monitor}` | `tools-screen` | R9-03, R9-06 |
| `actions-toolbar/`, `print/` | `actions-toolbar`, `print` | R9-07 |
| `update/` | `update` | R9-11 |

### 3.8 Tools and checks

| `$TS` tool | Rust | Card |
|---|---|---|
| `check-comments.mjs`, `comment-baseline.json`, `.githooks/pre-commit` | `xtask comments` | R0-04 |
| `check-trace.mjs`, `trace/`, `trace-exemptions.json`, `gen_trace.py` | `xtask trace` | R0-05 |
| `eslint.render.config.js`, `lint-fixtures/` | `xtask ui-rule` | R0-06 |
| `.dependency-cruiser.cjs` | `xtask layers`, `boundaries` | R0-03 |
| `gen_schemas.py` | `xtask gen-config` | R2-02 |
| `sync-design.mjs`, `sync-icons.mjs` | `xtask gen-theme` | R5-05 |
| `validate-translations.mjs` | `xtask i18n` | R9-08 |
| `gen-display-fixtures.mjs`, `fetch-sxcu-corpus.mjs` | `xtask fixtures` | R0-08 |
| `bench-compare.mjs`, `apps/desktop/bench/*` | `xtask budget`, `apps/desktop/benches` | R3-18, R9-16 |
| `check-e2e-coverage.mjs`, `check-e2e-skips.mjs` | `xtask e2e --audit` (AccessKit ids used by E2E; no skipped tests without a card) | R5-07 |
| `clean.mjs`, `setup.mjs`, `e2e-locked.sh` | `cargo clean`, `xtask setup` | R0-01 |
| `docs/plan/01-master-parity/tools/gen_status.py` | `xtask status` (regenerates `STATUS.md` from phase files) | R0-05 |

## 4. `$TS` cards not ported

| `$TS` card(s) | Reason |
|---|---|
| P0-07 | Browser/Hermes runs of core: no JS runtimes in the Rust app |
| P0-12, P0-13 | UI inventory and flow specs: delivered as docs (`docs/design`, `docs/flow`), kept unchanged |
| P0-16 | Spike S3 done in `$TS`; its report (`docs/reseach/spikes/S3-ffmpeg.md`) is reused by R2-10 and R8-01 |
| P0-17 | Mobile spike (RD1) |
| P1-30, P1-31 | Protocol and React hooks: no IPC, no React (single process) |
| P8-00 … P8-09 | Web app (RD1) |
| P9-00 … P9-11 | Mobile app (RD1) |
