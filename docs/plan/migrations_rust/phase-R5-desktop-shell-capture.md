# Phase R5 · Desktop shell and capture

**Goal:** the real desktop app: native platform implementations, the UI kit and shell, the control channel and E2E
client, the composition root, tray and main window, every capture kind with the region overlay, the pipeline dialogs
and toasts, the settings windows, onboarding, and the E2E suites that correspond to `$TS` P3-27..P3-32.

**Gate:** E2E suites R5-16..R5-21 green on macOS, Windows and Linux X11 (Wayland: manual evidence): every capture job
and every non-upload after-capture task verified on disk and clipboard (except PinToScreen → R6-06, print → R9-07);
hotkey → overlay < 150 ms on the RS1 reference machines; every shell, capture, pipeline and settings screen passes its
control checklist with light/dark baselines per OS; `cargo xtask trace` enforce mode for the ids these cards own.

**Verification (every card, every task):** convention §17.2 — criteria → strongest method → real command and output →
edge cases → PASS / FAIL / NOT VERIFIED, then full build + `cargo xtask ci` + trace with counts; the table goes in the
handoff. A card with a FAIL is not done; NOT VERIFIED makes it `partial`.

**Waves:** 1 → R5-01..R5-05 · 2 → R5-06 · 3 → R5-07, R5-08 · 4 → R5-09, R5-10, R5-12, R5-13, R5-15 · 5 → R5-11,
R5-14 · 6 → R5-16..R5-21.

---

### R5-01 · Native platform A: files, paths, launcher, processes, sound, single instance, policies, dialogs, history DB
- **Lane:** PLAT · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R1-10, R1-11, R0-12 · **Unblocks:** R5-08 · **Parallel-safe with:** R5-02..R5-05
- **Ports:** P3-01 · **Also uses:** P3-03
- **Port from:** `$TS packages/node/src/{node-file-system,node-file-sources,node-process-launcher,node-clock,node-random,node-hasher,policy-source,sqlite-history-store,file-log-sink,parcel-file-watcher}.ts`, `$TS apps/desktop/src/main/{single-instance,adapters/sound-player,adapters/printer}.ts`
- **Creates / modifies:** `crates/platform/src/native/{common,windows,macos,linux}/…` for the listed traits
- **Covers:** —
- **Steps:**
  1. `FileSystem` (atomic replace per OS), `Paths` (Documents, app data, temp, exe dir), `FileWatcher` (`notify`).
  2. `ProcessRunner`: argv only, pipes, Windows Job Object / Unix process group kill-tree, timeouts.
  3. `Launcher` (open URL/path, reveal), `SoundPlayer` (`rodio`, built-in sounds from `assets/sounds`), `Dialogs`
     (`rfd`), `Printer` (per OS, minimal), `PolicySource` (registry / managed preferences / `/etc/sharex/policy.json`).
  4. `SingleInstance` (`interprocess` named pipe / Unix socket; macOS open-document events forwarded).
  5. `HistoryDb` (`rusqlite` bundled, original schema, WAL off as the original).
  6. Contract suites pass natively on each OS (`native.yml`).
- **Acceptance:** [ ] Native contract suites green on 3 OSes
- **Verify:** `cargo test -p sx-platform --features native-tests -- --ignored`
- **Out of scope:** capture, hotkeys, tray, keyring, network

### R5-02 · Native platform B: displays, screen capture, cursor, wallpaper (incl. Wayland portal)
- **Lane:** PLAT · **Size:** L · **Fit:** local-mac and local-win and local-linux (+ Wayland)
- **Depends on:** R0-10 (ADR 0008), R1-11 · **Unblocks:** R5-10, R5-11 · **Parallel-safe with:** R5-01, R5-03
- **Ports:** P3-09, P3-26 · **Also uses:** P0-18
- **Port from:** `$TS apps/desktop/src/main/adapters/{screen-capturer,native-display-grabber,displays,cursor-source,wallpaper-reader}.ts`, `capture-warmup.ts`, `wallpaper-png.ts`, `native/macos/sharex-helper.swift` (`captureDisplays`, `cursor`, `warmCapture`), `adapters/windows-helper-script.ts`
- **Creates / modifies:** `crates/platform/src/native/*/{displays,capture,cursor,wallpaper}.rs`
- **Covers:** —
- **Steps:**
  1. Per ADR 0008: Windows (DXGI/WGC + GDI fallback), macOS (ScreenCaptureKit/CoreGraphics, TCC handling), X11
     (XShm), Wayland (xdg-desktop-portal Screenshot via `ashpd`, single overlay in-frame, D19).
  2. Display list with physical bounds + scale; change notifications into the inbox.
  3. Cursor image + hotspot; wallpaper per OS / desktop environment.
  4. Warm-up strategy measured by RS1 (the `$TS capture-warmup` lesson).
- **Acceptance:** [ ] Contract suite natively; pixel-exact crop on 2 mixed-DPI displays (manual evidence attached); grab timings in the handoff
- **Verify:** native contract tests per OS
- **Out of scope:** overlay UI

### R5-03 · Native platform C: windows, input, permissions, clipboard
- **Lane:** PLAT · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R1-11 · **Unblocks:** R5-10, R5-11, R8-05, R9-06 · **Parallel-safe with:** R5-01, R5-02
- **Ports:** P3-10, P3-16, P0-18 · **Also uses:** P3-22
- **Port from:** `$TS apps/desktop/src/main/adapters/{window-inspector,input-synthesizer,permission-inspector,electron-clipboard,native-helper}.ts`, `sharex-helper.swift` (`listWindows`, `activeWindow`, `elementAt`, `inspectWindow`, `activate`, `setCursor`, `scroll`, `key`, `mouseState`, `accessibility`), `windows-helper-script.ts`, `docs/reseach/spikes/s5-macos-platform.md`
- **Creates / modifies:** `crates/platform/src/native/*/{windows,input,permissions,clipboard}.rs`
- **Covers:** —
- **Steps:**
  1. `WindowInspector` / `WindowController` in-process (`windows` crate EnumWindows/DWM; `objc2` CGWindowList + AX;
     X11 `_NET_CLIENT_LIST_STACKING`) — no helper process (RD5).
  2. `InputSynthesizer` (SendInput / CGEvent / XTest) and `InputHooks` (low-level mouse hook / CGEventTap / XInput2).
  3. `PermissionInspector` (macOS TCC status + request + reset hint of issue 004; others report granted).
  4. `Clipboard`: `arboard` for text/image + native file lists (CF_HDROP, NSPasteboard file URLs, `text/uri-list`)
     and HTML.
- **Acceptance:** [ ] Native contract suites; window detection works on a browser window per OS (manual evidence)
- **Verify:** native contract tests per OS
- **Out of scope:** —

### R5-04 · Native platform D: global hotkeys, tray, secure store
- **Lane:** PLAT · **Size:** M · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R0-12, R1-10, R1-11 · **Unblocks:** R5-08, R5-09 · **Parallel-safe with:** R5-01..R5-03
- **Ports:** P3-08 · **Also uses:** P3-06
- **Port from:** `$TS apps/desktop/src/main/{adapters/electron-global-hotkeys,tray,tray-logo,electron-secure-store}.ts`, `packages/node/src/node-secrets-cipher.ts`
- **Creates / modifies:** `crates/platform/src/native/*/{hotkeys,tray,secure_store}.rs`
- **Covers:** —
- **Steps:** 1. `global-hotkey` (+ Wayland GlobalShortcuts portal) with per-binding status; 2. `tray-icon`/`muda` with the menu model fed by the shell, click kinds, macOS menu-bar mode; 3. `keyring` secure store (service name, account keys `uploaders.<path>`), contract suite.
- **Acceptance:** [ ] Native contract suites; hotkey "in use" reported per binding
- **Verify:** native contract tests per OS
- **Out of scope:** tray menu content (R5-09)

### R5-05 · `crates/ui-kit`: theme tokens, fonts, icons, widgets, accessibility ids
- **Lane:** UI · **Size:** L · **Fit:** any
- **Depends on:** R0-13 (ADR 0013) · **Unblocks:** all UI cards · **Parallel-safe with:** R5-01..R5-04
- **Ports:** —
- **Port from:** `docs/design/v2/sharex-design.html`, `docs/design/v2/icons/`, `docs/design/design-system.md`, `docs/design/components.md`, `$TS tools/{sync-design,sync-icons}.mjs`, `$TS packages/ui-dom/src/primitives/*`, `$TS packages/ui-dom/test/primitives.test.tsx`, `$TS packages/ui-dom/test/hover-hint.test.tsx`, `$TS packages/ui-dom/test/icon-map.test.tsx`, `$TS packages/ui-dom/test/theme.test.tsx`, `$TS packages/ui-dom/test/local-typefaces.test.tsx`
- **Creates / modifies:** `crates/ui-kit/**`, `xtask/src/gen_theme.rs`, `assets/{fonts,icons}/`
- **Covers:** component rows of `docs/design/components.md` (in-process tests)
- **Steps:**
  1. `xtask gen-theme`: parse the design HTML tokens (light/dark, accent derivation, spacing, radius, type scale,
     elevation, durations) → generated Rust; icons SVG → rasterized at build (`resvg`) or tessellated.
  2. Widgets matching the `$TS` primitives: Button/IconButton variants, TextField/TextArea/NumberField/Select/
     Checkbox/Radio/Switch/Slider/ProgressBar/Capsule/ColorInput/Dialog/Tabs/lists (virtualized), hover hints.
  3. `a11y` helpers: stable ids (`s-…`), labels, roles; every widget sets them.
  4. Fonts: bundled subsets + fallback chain from ADR 0013; OS hint (`win|mac|linux`) for small chrome differences.
- **Acceptance:** [ ] `egui_kittest` tests for every widget state and variant; generated files up to date
- **Verify:** `cargo test -p sx-ui-kit` · `cargo xtask gen-theme --check`
- **Out of scope:** screens

### R5-06 · `crates/shell`: frame loop, viewports, intents, menus, toasts area, progress, prompts
- **Lane:** UI · **Size:** L · **Fit:** local-any
- **Depends on:** R5-05, R1-09, R0-10 (ADR 0004) · **Unblocks:** R5-07..R5-15 · **Parallel-safe with:** —
- **Ports:** P3-02, P3-05
- **Port from:** `$TS apps/desktop/src/main/windows/{registry,defaults,event-routing}.ts`, `main/{dialog-window,lazy-window,idle-release,window-host-release}.ts` (lessons), `ui-dom/src/windows/registry.ts`, `renderer/{app,main,lazy-window}.tsx`, `$TS packages/ui-dom/test/dialogs.test.tsx`
- **Creates / modifies:** `crates/shell/**`
- **Covers:** —
- **Steps:**
  1. eframe app: logic phase (inbox, intents, control requests) → draw phase per visible viewport → sleep (I13).
  2. Viewport registry: declared viewports from features, open/close driven by slices, bounds remembered per id
     (persisted), kinds (normal, tool, overlay, toast), lazy creation and idle release (lessons of `$TS` DP-6/DP-7,
     issue 005).
  3. Generated menus/palette/shortcuts from command metadata; tray menu model to `Tray`; central notification area
     for command failures (§9.11); progress from cells; unsaved/running-tasks prompt (§9.12).
  4. Test-mode determinism (animations off, fixed scale, bundled fonts, fake clock) behind the `e2e` feature.
- **Acceptance:** [ ] Idle app does not repaint (frame counter flat for 10 s); hidden viewports never draw; in-process tests for menus generation
- **Verify:** `cargo test -p sx-shell`
- **Out of scope:** feature windows

### R5-07 · Control channel, E2E client and harness
- **Lane:** QA · **Size:** L · **Fit:** local-any
- **Depends on:** R0-14, R5-06 · **Unblocks:** R5-16..R5-21 and every E2E card · **Parallel-safe with:** R5-08
- **Ports:** P3-21
- **Port from:** `$TS apps/desktop/src/main/{test-api,test-hooks,e2e-dialogs,e2e-http,e2e-logs,test-uploads}.ts`, `$TS apps/desktop/e2e/{support/*,harness.test.ts}` (harness, session, pipeline, mock-server, settings-sweep, visual, recording, png), `$TS apps/desktop/e2e/E2E-REPORT.md`
- **Creates / modifies:** `crates/control/**`, `crates/e2e-client/**`, `crates/test-support/src/servers/**` (mock
  upload, FTP, SFTP servers; re-exported by `e2e-client`), `xtask/src/e2e.rs` (`cargo xtask e2e [--filter <suite>]
  [--visual] [--audit]`), `docs/control-protocol.md`, `apps/desktop/tests/e2e/{main.rs,support/}`,
  `apps/desktop/tests/e2e/E2E-REPORT.md` (new, Rust)
- **Covers:** —
- **Steps:**
  1. Control server per architect §7.13: auth, limits, bridge to the UI thread, `engine.*`, `state.inspect`,
     `ui.inspect` (AccessKit), input injection, screenshots, `platform.fake.*`, `app.quit`.
  2. E2E client API of testing.md §4, mock upload server (Imgur-like, S3-like, `.sxcu` endpoints; records requests),
     local FTP (`libunftp`) and SFTP test servers, fake displays helper, failure capture.
  3. Port the `$TS` harness helpers one by one (settings sweep, pipeline helpers, PNG helpers) and write the Rust
     `E2E-REPORT.md` skeleton (one section per suite, same format as `$TS`).
- **Acceptance:** [ ] A smoke E2E (`$TS smoke.test.ts` equivalent) passes on 3 OSes in CI
- **Verify:** `cargo xtask e2e --filter smoke`
- **Out of scope:** the suites

### R5-08 · `apps/desktop` composition root and start-up sequence
- **Lane:** APP · **Size:** M · **Fit:** local-any
- **Depends on:** R5-01, R5-04, R5-06, R4-12 · **Unblocks:** R5-09..R5-21 · **Parallel-safe with:** R5-07
- **Ports:** P3-03
- **Port from:** `$TS apps/desktop/src/main/{index,startup,create-services,deferred-start,intents,intent-handlers,service-map,session-end,login-item,error-reporter,perf-trace}.ts`; `docs/flow/01-app-lifecycle.md`
- **Creates / modifies:** `apps/desktop/src/{main,compose,config,logging,launch,e2e_fakes}.rs`
- **Covers:** F-APP-*, FS-01-* (start-up rows) unit side
- **Steps:**
  1. Start-up sequence of architect §9.1 (flags, single instance, personal folder, policies, platform, kernel,
     features, settings, recovery, hotkeys, watchers, shell, control, launch intents, deferred work X15/X16).
  2. e2e build: choose fakes from `SHAREX_E2E_*` exactly as `$TS test-hooks.ts`. Release build: native traits whose
     card has not landed stay on the R1-10/R1-11 `Unsupported` stubs and their capabilities report `None`.
  3. Logging sinks (rotating file in `Logs/`, debug-log ring), crash log + "Report issue" (D13), `SHAREX_PERF` marks.
  4. OS session end and quit (§9.12).
- **Acceptance:** [ ] `-silent`, `-portable`, `-sandbox`, `-multi` behave as `$TS` (checked in R5-16); start → tray within budget on the reference machines
- **Verify:** `cargo run -p sharex -- -silent` · `cargo xtask e2e --filter lifecycle`
- **Out of scope:** —

### R5-09 · Tray, tray menu and main window
- **Lane:** UI · **Size:** L · **Fit:** local-any
- **Depends on:** R5-08, R2-18 · **Unblocks:** R5-20 · **Parallel-safe with:** R5-10..R5-15
- **Ports:** P3-06, P3-07
- **Port from:** `$TS ui-dom/src/main-window/*`, `$TS packages/ui-dom/test/main-window.test.tsx`, `$TS packages/ui-dom/test/menu-view-submenus.test.tsx`, `$TS packages/ui-dom/test/thumbnail-grid.test.tsx`, `apps/desktop/src/main/{tray-menu,menu-model,menu-actions,mac-menus,win-menus,app-menu-mac,app-menu-win,main-window,task-thumbnail,picture-size,picture-scaler-electron}.ts`; `docs/design/screens/01-app-shell.md` S-SHELL-01..04; `docs/flow/19-main-window-and-tray.md`
- **Creates / modifies:** `features/domain/{main-window,tray}/**`
- **Covers:** S-SHELL-01..04, F-UI-*, FS-19-*; explicit ids: S-SHELL-04, S-NEW-05
- **Steps:**
  1. Main window: title bar, navigation, task list + thumbnail grid (virtualized, thumbnails by key, released when far
     off-screen), tools grid flyout, menus, empty states, keyboard shortcuts, selection.
  2. Tray icon and menu (left/double/middle click actions per settings), macOS app menu and Dock menu, Windows jump
     list equivalent where supported.
  3. In-process UI tests for every state.
- **Acceptance:** [ ] Control checklists of S-SHELL-01..04 drawn; ids present; tests per state
- **Verify:** `cargo test -p sx-feature-main-window -p sx-feature-tray`
- **Out of scope:** actions toolbar (R9-07), drop window (R7-13)

### R5-10 · `capture` feature: every capture kind
- **Lane:** FEAT · **Size:** L · **Fit:** local-any
- **Depends on:** R5-02, R5-03, R4-05, R2-16 · **Unblocks:** R5-11, R5-18 · **Parallel-safe with:** R5-09
- **Ports:** P3-14
- **Port from:** `$TS packages/core/src/services/{capture-service,screen-color-picker-service}.ts` (capture part), `apps/desktop/src/main/{capture-targets-cache,frozen-tool-windows}.ts`, tests (`$TS packages/core/test/services/capture-service.test.ts`, `$TS packages/core/test/services/capture-desktop-icons.test.ts`, `$TS packages/core/test/services/capture-live-region.test.ts`, `$TS packages/core/test/services/capture-no-window-detection.test.ts`, `$TS apps/desktop/test/capturer.test.ts`, `$TS apps/desktop/test/capture-targets-cache.test.ts`, `$TS apps/desktop/test/capture-warmup.test.ts`); `docs/flow/05-capture.md`
- **Creates / modifies:** `features/domain/capture/**` (behaviour)
- **Covers:** F-CAP-*, FS-05-* (non-overlay) unit side
- **Steps:** 1. Fullscreen, monitor, active monitor, window, active window, custom region, last region, delay (scheduler), hide main window, metadata, cursor; 2. job handlers for the capture jobs; 3. `ImageCaptured` events; 4. transparent window capture where supported.
- **Acceptance:** [ ] `$TS` capture-service tests ported
- **Verify:** `cargo test -p sx-feature-capture`
- **Out of scope:** overlay UI (R5-11)

### R5-11 · Region capture overlay (and annotations during capture)
- **Lane:** UI · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R5-10, R5-06, R3-15 · **Unblocks:** R5-18, R8-03, R8-05, R9-03 · **Parallel-safe with:** R5-12
- **Ports:** P3-11, P3-12, P3-13
- **Port from:** `$TS apps/desktop/src/main/overlays/*`, `ui-dom/src/capture/region-overlay/*`, `apps/desktop/src/overlay/main.tsx`; `docs/design/screens/02-capture-and-recording.md` S-CAP-01; `docs/flow/05` §overlay
- **Creates / modifies:** `features/domain/capture/src/ui/{overlay,magnifier,info_text,annotate}.rs`
- **Covers:** S-CAP-01, F-RGN-*, FS-05-* (overlay rows)
- **Steps:**
  1. Pre-created hidden overlay viewport per display; frames as textures; show within budget; hide and release
     textures after `OVERLAY_RELEASE_MS` idle.
  2. Selection, resize handles, window/control detection from the grab-time window list, magnifier, crosshair, info
     text, keyboard (arrows nudge, Enter, Esc, Space = full frame, …), multi-monitor and mixed DPI.
  3. Capture-time annotations (P3-13) with `libs/annotations`, flattened by the crop job.
  4. Wayland: single in-frame overlay (D19).
- **Acceptance:** [ ] In-process tests for every state; hotkey → overlay < 150 ms measured per OS
- **Verify:** `cargo test -p sx-feature-capture --features ui` · perf mark `SHAREX_PERF=1`
- **Out of scope:** screen colour picker overlay (R9-03)

### R5-12 · Pipeline dialogs, toasts and sounds
- **Lane:** UI · **Size:** L · **Fit:** local-any
- **Depends on:** R5-06, R4-06, R4-03 · **Unblocks:** R5-19 · **Parallel-safe with:** R5-11
- **Ports:** P3-17, P3-18
- **Port from:** `$TS ui-dom/src/pipeline/*`, `ui-dom/src/notification/toast.tsx`, `apps/desktop/src/main/{notifications,adapters/toast-notifier,adapters/task-interaction,adapters/status-notifier}.ts`, `renderer/{toast-window,sound-host}.tsx`; screens S-SHELL-08, S-SHELL-12, S-PIPE-01, S-PIPE-04, S-COM-10
- **Creates / modifies:** `features/domain/tasks/src/ui/**`, `features/core/notifications/src/ui/**`
- **Covers:** S-SHELL-08, S-SHELL-12, S-PIPE-01, S-PIPE-04, S-COM-10, F-TASK-* (UI)
- **Steps:** 1. Dialogs drawn because a task is `AwaitingUser{…}`: quick task menu, after capture, file exists, upload confirm, image effects choice, save path; answers → `tasks.answer`; 2. toast viewport (placement, size, auto-hide, click actions, buttons), sound effects.
- **Acceptance:** [ ] In-process tests for every dialog state
- **Verify:** `cargo test -p sx-feature-tasks --features ui`
- **Out of scope:** upload dialogs (R7-13)

### R5-13 · Application settings window
- **Lane:** UI · **Size:** L · **Fit:** local-any
- **Depends on:** R5-06, R4-01, R4-02 · **Unblocks:** R5-21 · **Parallel-safe with:** R5-14
- **Ports:** P3-19, P7-22
- **Port from:** `$TS ui-dom/src/settings/{application,kit,import-report}/*`, `renderer/settings-window.tsx`, `apps/desktop/src/main/{settings-window-host,runtime-settings-host}.ts`; screens S-SET-01, S-SET-01a
- **Creates / modifies:** `features/core/settings/src/ui/application/**`, settings page contributions
- **Covers:** S-SET-01, S-SET-01a, F-SET-* (UI); explicit ids: S-NEW-04
- **Steps:** 1. Every page and control of S-SET-01 (general, theme, integration, paths, settings, upload, history, print, proxy, advanced…), search, clipboard format editor overlay, backups/import/export UI (P7-22), import report.
- **Acceptance:** [ ] Every control bound to its key; in-process tests per page
- **Verify:** `cargo test -p sx-feature-settings --features ui`
- **Out of scope:** destinations window (R7-12)

### R5-14 · Task settings, hotkey (workflow) settings, action editor
- **Lane:** UI · **Size:** L · **Fit:** local-any
- **Depends on:** R5-13, R4-04, R4-11 · **Unblocks:** R5-21 · **Parallel-safe with:** R5-13 (after shared kit)
- **Ports:** P3-20
- **Port from:** `$TS ui-dom/src/settings/{task,workflows}/*`; screens S-SET-02, S-SET-02a..d, S-SET-03
- **Creates / modifies:** `features/domain/workflows/src/ui/**`, `features/domain/hotkeys/src/ui/**`, task settings pages
- **Covers:** S-SET-02, S-SET-02a..d, S-SET-03
- **Steps:** 1. Task settings (default and per workflow, `UseDefault*` toggles), every section; 2. hotkey settings list (record a hotkey, status, reorder, duplicate); 3. action editor overlay.
- **Acceptance:** [ ] In-process tests per section
- **Verify:** `cargo test -p sx-feature-workflows -p sx-feature-hotkeys --features ui`
- **Out of scope:** watch folder settings (R7-15)

### R5-15 · Onboarding and permissions checklist, start screen, about, debug log
- **Lane:** UI · **Size:** M · **Fit:** local-mac + local-any
- **Depends on:** R5-06, R4-03 · **Unblocks:** R5-16 · **Parallel-safe with:** R5-13
- **Ports:** P3-22, P3-23
- **Port from:** `$TS ui-dom/src/{onboarding,app-windows}/*`, `renderer/onboarding-window.tsx`; screens S-SHELL-05..07, S-NEW-01, S-NEW-02 (`docs/design/screens/13-rebuild-only.md`); `docs/issue/004` (macOS permission reset guidance)
- **Creates / modifies:** `features/core/{permissions,logs}/src/ui/**`, start screen + about in `main-window`
- **Covers:** S-SHELL-05..07, S-NEW-01, S-NEW-02
- **Steps:** 1. Checklist rows with status and fix actions; macOS TCC guidance; 2. start screen, about, debug log window (ring buffer, copy, filter).
- **Acceptance:** [ ] In-process tests per state
- **Verify:** `cargo test -p sx-feature-permissions --features ui`
- **Out of scope:** —

### R5-16 · E2E: lifecycle, single instance, settings files, common dialogs
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R5-07, R5-08, R5-13, R5-15, R4-10 · **Unblocks:** R5 gate · **Parallel-safe with:** R5-17..R5-21
- **Ports:** P3-27
- **Port from:** `$TS apps/desktop/e2e/{app-lifecycle,smoke,startup-features,log-file,login-launch,settings-lifecycle,settings-secrets,import-wizard,overlay-crash-recovery,common-dialogs,common-windows,cov-c-backup,cov-c-import-integrations,cov-d-dialogs,w3-int-launch}.test.ts` and their E2E-REPORT sections; see test-migration.md §3
- **Creates / modifies:** `apps/desktop/tests/e2e/lifecycle/*.rs`, E2E-REPORT sections
- **Covers:** FS-01-*, FS-02-*, S-SHELL-05..07, S-COM-01..05 (E2E side)
- **Steps:** 1. Port every case listed for this suite in test-migration.md with its tags and expected outputs; 2. fix the "weak tests" noted in the `$TS` report while porting (assert what the name says); 3. light/dark baselines for the owned S-IDs per OS.
- **Acceptance:** [ ] Case count ≥ the `$TS` count for these files; green on 3 OSes; trace enforce for owned ids
- **Verify:** `cargo xtask e2e --filter lifecycle`
- **Out of scope:** —

### R5-17 · E2E: hotkeys, workflows and every job's entry path
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R5-07, R5-08, R5-14, R4-05 · **Parallel-safe with:** R5-16, R5-18..R5-21
- **Ports:** P3-28
- **Port from:** `$TS apps/desktop/e2e/{jobs,hotkeys-startup,settings-hotkeys,settings-workflows,cov-c-hotkeys,w3-int-hotkeys,w3-mac-jobs}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/hotkeys/*.rs`
- **Covers:** FS-03-*, FS-04-*, S-SET-03 (E2E side)
- **Steps / Acceptance / Verify:** as R5-16 (`--filter hotkeys`); jobs whose handlers arrive in later phases are tagged `pending(R?-??)` in the suite and re-enabled by that card
- **Out of scope:** —

### R5-18 · E2E: capture kinds and region overlay
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R5-07, R5-11 · **Parallel-safe with:** other R5 E2E cards
- **Ports:** P3-29
- **Port from:** `$TS apps/desktop/e2e/{capture-kinds,capture-overlay,capture-windows,capture-warmup,capture-flags,capture-effect-presets,region-capture-annotate,overlay-lazy-annotation,picture-size,w3-int-capture,visual-capture}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/capture/*.rs`, `visual/<os>/s-cap-01.*`
- **Covers:** FS-05-*, S-CAP-01 (E2E side)
- **Steps / Acceptance / Verify:** as R5-16 (`--filter capture`) + overlay latency assertion
- **Out of scope:** S-CAP-02 (R9-13)

### R5-19 · E2E: after-capture pipeline, queue, notifications, task actions
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R5-07, R5-12, R4-07, R4-08 · **Parallel-safe with:** other R5 E2E cards
- **Ports:** P3-30
- **Port from:** `$TS apps/desktop/e2e/{pipeline-flows,pipeline-dialogs,pipeline-capture-flags,interaction-dialogs,task-actions,task-completion,task-drop-remove,task-grid-pictures,task-tiles,task-toast-actions,shell-toast,cov-c-pipeline,cov-d-toast-viewer,permission-toast,visual-pipeline}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/pipeline/*.rs`
- **Covers:** FS-06-*, FS-07-*, FS-16-*, S-PIPE-01, S-PIPE-04, S-SHELL-08, S-SHELL-12, S-COM-10 (E2E side)
- **Steps / Acceptance / Verify:** as R5-16 (`--filter pipeline`); upload-dependent cases `pending(R7-16)`
- **Out of scope:** —

### R5-20 · E2E: main window, menus, tray (actions toolbar and drop window when they land)
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R5-07, R5-09 · **Parallel-safe with:** other R5 E2E cards
- **Ports:** P3-31
- **Port from:** `$TS apps/desktop/e2e/{main-window,shell-main-window,shell-tray-menu,shell-app-windows,shell-quick-windows,shell-toolbar-drop,app-windows,cov-d-main-window,cov-d-empty-states,cov-d-start-screen,cov-e-navigation,cov-c-toolbar,visual-shell}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/shell/*.rs`
- **Covers:** FS-19-*, S-SHELL-01..04, S-SHELL-09..13 (E2E side; 09/10/13 `pending(R9-07)`, 11 `pending(R7-13)`)
- **Steps / Acceptance / Verify:** as R5-16 (`--filter shell`)
- **Out of scope:** —

### R5-21 · E2E: application, task and workflow settings windows
- **Lane:** QA · **Size:** L · **Fit:** local-mac and local-win and local-linux
- **Depends on:** R5-07, R5-13, R5-14 · **Parallel-safe with:** other R5 E2E cards
- **Ports:** P3-32
- **Port from:** `$TS apps/desktop/e2e/{settings-application,settings-application-sweep,settings-task,settings-task-sweep,settings-fanout,settings-appearance,runtime-settings,cov-c-application-settings,cov-c-task-editors,cov-c-onboarding,onboarding,checklist-page,w3-int-settings,w3-mac-permissions,visual-settings}.test.ts`
- **Creates / modifies:** `apps/desktop/tests/e2e/settings/*.rs`
- **Covers:** S-SET-01, S-SET-01a, S-SET-02, S-SET-02a..d, S-NEW-01, S-NEW-02, settings keys with UI controls (E2E side)
- **Steps / Acceptance / Verify:** as R5-16 (`--filter settings`); the settings sweep (change → restart → kept → behaviour) runs over every key with a control
- **Out of scope:** —
