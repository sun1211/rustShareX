# 06 · Electron vs Rust: core, layout, components, and the next steps

Back to [README](README.md). Measured on `rust_migrate` @ `7f71eb2b` against `$TS` = `main` @ `6f1119d1`,
2026-11-29. One place that lists, side by side, the core functionality, the screen layout, the shared components and
the screen-specific components of both apps, then the step-by-step work to make the Rust app fully usable on macOS.

**Latest status: [section 8, review 2026-12-13](#8-review-2026-12-13).** Sections 1–6 describe 2026-11-29.

## 1. At a glance

| | Electron (`$TS`) | Rust | Gap |
|---|---|---|---|
| Core logic | `packages/core`: 60 services, 33 feature folders (352 files), 14 format folders (86 files) | 7 core + 27 domain features, 30 libs, kernel, contracts | 13 confirmed functional gaps (02 §1) |
| OS adapters | `packages/node` (28 files) + `apps/desktop/src/main/adapters` | `crates/platform` (traits, macOS native, fakes) | Windows, Linux; 7 macOS services `Unsupported` |
| Screens | 113 in scope, drawn by 123 `.tsx` files in `packages/ui-dom/src` | 77 built with real E2E, 25 built without, **10 missing**, 1 unclear | §4 |
| Shared components | 37 primitives in `packages/ui-dom/src/primitives` (10 files) | ≈ 45 widgets in `crates/ui-kit/src/widgets` (50 public functions, 5 of them size/geometry helpers) | 1 not built (delayed hover hint), §5 |
| Area kits | `settings/kit`, `tools/kit`, `image-tools/batch-kit`, `editor/options/pickers` | 5 copies of the same form helpers in 5 features (≈ 1,000 lines) | merge into one kit, §6 |
| Reuse discipline | n/a | 739 `ui-kit` calls vs 3 raw egui controls in all feature UIs | good |

## 2. Architecture side by side

| Layer | Electron | Rust |
|---|---|---|
| Types and ids | `packages/core/src/domain` (enums, flags, ids, jobs, models, rules) | `crates/contracts` |
| Orchestration | `packages/core/src/services/event-bus.ts`, `stores/*` (settings, tasks, workflows, recording, hotkey status), `wiring/` | `crates/kernel` (dispatcher, store slices, event bus, jobs, effects) |
| Behaviour | `packages/core/src/services/*-service.ts` + `packages/core/src/features/*` | `features/core/*`, `features/domain/*` (one crate per feature, installed by `features/catalog`) |
| Pure algorithms and formats | `packages/core/src/formats/*`, `features/imaging`, `features/image-effects`, `packages/canvaskit` | `libs/*` (raster, codecs, effects, annotations, editor-core, config, sharex-json, ffmpeg, uploaders, …) |
| OS access | `packages/node/src/*` (file system, HTTP, FTP/SFTP/SMTP, SQLite history, FFmpeg runner, ONNX, OAuth loopback, policy) + Electron APIs in `apps/desktop/src/main/adapters` | `crates/platform` traits + `native/macos`, `native/common` |
| UI process boundary | `packages/protocol` (IPC frames, schemas), `packages/react` (mirror store, hooks) | none needed: egui draws from the kernel's read view in-process (`crates/shell`) |
| UI | `packages/ui-dom` (React), `packages/tokens` (design tokens), `packages/i18n` (English) | `crates/ui-kit` (widgets, theme tokens, icons, fonts), `crates/shell` (windows, menus, prompts, toasts), feature `ui` modules, Fluent `i18n/` (29 languages) |
| Apps | `apps/desktop` (Electron main + renderer), `apps/cli` | `apps/desktop` (`sharex`), `apps/cli` (`sharex-cli`), `apps/native-host` |
| Test control | Playwright + test hooks | `crates/control` (TCP control channel, e2e build only) + `crates/e2e-client` |

## 3. Core functionality, domain by domain

"Unit" and "Real E2E" are the F-ids of the inventory section that have a tagged unit test or an E2E test that runs
(02 §2). Gap ids refer to 02 §1.

| # | Domain | Electron | Rust | F-ids · unit · real E2E | Open gaps |
|---|---|---|---|---|---|
| 1 | App lifecycle, single instance, policies, logging | `app-service.ts`, `apps/desktop/src/main/index.ts`, `log/`, node `policy-source.ts`, `file-log-sink.ts` | `apps/desktop/src/{startup,logging}.rs`, `features/core/logs`, platform `policy`, `single_instance` | 22 · 15 · 7 | desktop flags (`-AutoClose` …), PersonalPath.cfg/Portable order |
| 2 | Settings, backup, import | `settings-service.ts`, `settings-editor.ts`, `task-settings-editor.ts`, `backup-service.ts`, `import-service.ts`, `features/settings`, `features/settings-ui`, `formats/{sharex-json,zip}` | `features/core/settings`, `libs/{config,settings-model,sharex-json,zip-safe}` | 20 · 20 · 8 | G10 placeholders |
| 3 | Workflows and hotkeys | `workflow-service.ts`, `hotkey-service.ts`, `hotkey-notices.ts`, `features/{workflows,hotkeys}` | `features/domain/{workflows,hotkeys}`, `libs/hotkeys-model` | 14 · 14 · 6 | — |
| 4 | Job dispatch (81 jobs) | `job-service.ts`, `features/jobs`, `domain/jobs` | `features/domain/jobs`, `features/catalog` | (FS-04: 3 · 3 · 0) | G4, G5 |
| 5 | Capture and region overlay | `capture-service.ts`, `features/{capture,imaging}` | `features/domain/capture`, `libs/capture-math`, platform `capture`, `displays`, `windows` | 42 · 41 · 25 | — |
| 6 | After-capture pipeline and task queue | `image-pipeline-service.ts`, `image-task-service.ts`, `task-service/`, `task-completion.ts`, `task-actions-service.ts`, `recent-tasks-service.ts`, `features/{pipeline,task-actions,naming,thumbnails}` | `features/domain/tasks`, `features/core/recent`, `libs/{pipeline-plan,name-pattern}` | 62 · 62 · 23 | **G13** |
| 7 | Upload, destinations, custom uploaders, OAuth | `upload-service.ts`, `upload-tasks-service.ts`, `upload-windows-service.ts`, `uploader-config-service.ts`, `account-service.ts`, `destination-actions.ts`, `custom-uploader-service.ts`, `features/{uploaders,custom-uploader,oauth}`, `formats/{http,crypto}` | `features/domain/upload`, `libs/{uploaders,http-codec,sxcu}`, platform `http`, `ftp`, `sftp`, `smtp`, `oauth`, `secure_store` | 137 · 132 · 10 | **G1, G2, G3**, G8 |
| 8 | Notifications and toasts | `notification-service.ts` | `features/core/notifications`, `crates/shell/src/toasts.rs` | (in §11 below) | — |
| 9 | History | `history-service.ts`, `history-actions-service.ts`, `history-migration.ts`, `formats/history`, node `sqlite-history-store.ts` | `features/domain/history`, `libs/history-format`, platform `history_db` | 12 · 12 · 2 | E2E |
| 10 | Screen recording | `recording-service.ts`, `ffmpeg-service.ts`, `media-device-service.ts`, `features/recording`, `formats/ffmpeg`, node `ffmpeg-installer`, `node-ffmpeg-runner`, `media-device-sources`, `system-audio-source` | `features/domain/recording`, `libs/{ffmpeg,recording-model}`, platform `process` | 25 · 24 · 5 | G11 (devices, system audio), G12 |
| 11 | Scrolling, auto capture, watch folders | `scrolling-capture-service.ts`, `auto-capture-service.ts`, `watch-folder-service.ts` | `features/domain/{scrolling,auto-capture,watch-folders}`, `libs/stitching`, platform `watcher` | 14 · 14 · 3 | E2E |
| 12 | Image editor | `features/editor` (34 files), `packages/canvaskit` | `features/domain/editor`, `libs/{editor-core,annotations,raster,codecs}` | 30 · 30 · 30 | G9 |
| 13 | Effects, beautifier, pin, viewer | `image-effects-service.ts`, `pin-service.ts`, `image-viewer-service.ts`, `features/{image-effects,beautifier,pin,image-viewer,watermark}`, `formats/sxie` | `features/domain/{effects,pin,viewer}`, `libs/{effects,beautify}` | 13 · 13 · 13 | — |
| 14 | Tools (32) | `image-tools-service.ts`, `background-remover-service.ts`, `image-analysis-service.ts`, `ocr-service.ts`, `ocr-packs-service.ts`, `qr-tool-service.ts`, `metadata-service.ts`, `indexer-service.ts`, `video-tools-service.ts`, `video-thumbnailer-service.ts`, `gif-tools-service.ts`, `color-picker-service.ts`, `screen-color-picker-service.ts`, `ruler-service.ts`, `mouse-highlighter-service.ts`, `clipboard-viewer-service.ts`, `window-tools-service.ts`, `network-monitor-service.ts`, `features/tools` | `features/domain/{tools-image,tools-data,tools-video,tools-screen}`, `libs/{tools-image,tools-data,metadata,stitching}` | 32 · 32 · 25 | G4 (video jobs), G11 (OCR, ML, hooks) |
| 15 | Remote storage | `remote-storage-service.ts`, node `remote-storage.ts` | `features/domain/remote-storage`, `apps/desktop/src/remote_host.rs` | (in §8) | E2E |
| 16 | Integration, CLI, native messaging | `integration-service.ts`, `native-messaging-service.ts`, `features/{cli,integration,native-messaging}`, `packages/protocol` | `features/domain/integration` (not installed), `libs/{cli-args,native-message}`, `apps/cli`, `apps/native-host` | 13 · 11 · 1 | G6, CLI verbs |
| 17 | Main window, tray, toolbars, actions, print | `features/app-menu`, `actions-service.ts`, `clipboard-service.ts`, `print-service.ts` | `features/domain/{main-window,tray,actions,actions-toolbar,print}`, `libs/menu-model` | 21 · 21 · 15 | — |
| 18 | Permissions and onboarding | `permission-service.ts` | `features/core/permissions` | (in §1, §19) | — |
| 19 | Localization, theme, updates | `packages/i18n`, `packages/tokens`, `update-service.ts` | `libs/{l10n,tokens,color}`, `crates/ui-kit/src/theme`, `features/core/appearance`, `features/domain/update` | 11 · 11 · 1 | G7 |

## 4. Screen layout

### 4.1 Window frames every screen uses

| Frame | Electron | Rust | Note |
|---|---|---|---|
| Window shell (title, frame, close) | `primitives/dialog.tsx` `WindowFrame` | `ui-kit` `window_frame`, `crates/shell/src/viewports.rs` | |
| Modal dialog | `primitives/dialog.tsx` `Dialog` | `ui-kit` `dialog`, `message_dialog` | |
| Settings shell (left navigation + page) | `settings/kit/settings-shell.tsx` `SettingsShell`, `kit/control-view.tsx` `ControlView` | `ui-kit` `settings_navigation` + `features/core/settings/src/ui/render.rs` (one `render_*` per control kind) | workflows task settings repeats the same in `workflows/src/ui/task_render.rs` |
| Tool window (rows, browse field, segmented control) | `tools/kit/tool-kit.tsx` `ToolRow`, `Seg`, `BrowseField` | the 5 local kits (§6) | no shared tool kit |
| Batch image tool (file list, output card, comparison slider) | `tools/image-tools/batch-kit.tsx` `FileListPanel`, `OutputCard`, `ComparisonSlider` | `tools-image/src/ui/tool_render.rs` (comparison) | file list and output card drawn inline |
| Window size | per kind in `apps/desktop/src/main/*.ts` `windows.open({… width, height})` | one size per kind in `crates/shell/src/kinds.rs` | 17 of 20 measured differ (01 §3); no per-mode sizes, no remembered bounds |

### 4.2 Every screen: spec, Electron component, Rust component

The layout of each screen (regions, controls, menus, states, keys) is specified once in `docs/design/screens/*.md`
under its S-id; both apps implement that spec. "Spec size" is the `Window:` line of the spec; "Rust size" is the
default in `crates/shell/src/kinds.rs`. Screens drawn inside another window have no size of their own.

| S-id | Screen | Spec size | Electron component (`packages/ui-dom/src/…`) | Rust component | Rust size | Rust state |
|---|---|---|---|---|---|---|
| S-SHELL-01 | Main window | 900×720 | `main-window/empty-state.tsx`<br>`main-window/main-window.tsx` | `domain/main-window/ui/window.rs` | 1000×700 | built, E2E |
| S-SHELL-02 | Main navigation menu and submenus | — | `main-window/menu-view.tsx`<br>`main-window/navigation.tsx` | `domain/main-window/ui/popups.rs` | inside parent | built, E2E |
| S-SHELL-03 | Tools grid flyout | — | `main-window/navigation.tsx` | `domain/main-window/ui/tools.rs` | 520×420 | built, E2E |
| S-SHELL-04 | Tray icon and tray menu | — | — | `domain/tray/menu.rs` | inside parent | built, E2E |
| S-SHELL-05 | Start screen (welcome) | 1000×720 | `app-windows/start-screen.tsx` | `shell/app_windows/start_screen.rs` | 720×520 | built, E2E |
| S-SHELL-06 | About | 920×540 | `app-windows/about.tsx` | `shell/app_windows/about.rs` | 520×420 | built, E2E |
| S-SHELL-07 | Debug log | 850×600 | `app-windows/debug-log.tsx` | `core/logs/ui/window.rs` | 800×500 | built, E2E |
| S-SHELL-08 | Toast notification | 400×300 | `notification/toast.tsx` | `core/notifications/ui/window.rs` | 320×96 | built, E2E |
| S-SHELL-09 | Actions toolbar | see spec | `actions-toolbar/actions-toolbar-window.tsx` | `domain/actions-toolbar/controller.rs` | 480×64 | built, E2E |
| S-SHELL-10 | Actions toolbar editor | 620×570 | `actions-toolbar/actions-toolbar-editor.tsx` | `domain/actions-toolbar/ui/window.rs` | 640×480 | built, E2E |
| S-SHELL-11 | Drag-and-drop upload window | see spec | `upload/drop-window.tsx` | `domain/tasks/ui/upload_shell.rs` | 256×256 | built, no E2E |
| S-SHELL-12 | Quick task menu (popup) | — | `pipeline/quick-task-menu.tsx` | — | 320×360 | built, E2E |
| S-SHELL-13 | Quick task menu editor | 760×640 | `actions-toolbar/quick-task-editor.tsx` | `domain/actions-toolbar/ui/window.rs` | 640×480 | built, E2E |
| S-CAP-01 | Region capture overlay | see spec | `capture/region-overlay/annotation-toolbar.tsx`<br>`capture/region-overlay/region-overlay.tsx` | `domain/capture/ui/overlay.rs` | inside parent | built, no E2E |
| S-CAP-02 | Screen color picker overlay | see spec | `tools/color-picker/screen-color-picker-window.tsx` | `domain/tools-screen/ui/window.rs` | 800×600 | built, E2E |
| S-CAP-03 | Scrolling capture window | 900×650 | `capture/scrolling/scrolling-capture-window.tsx` | `domain/scrolling/ui/window.rs` | 520×620 | built, E2E |
| S-CAP-04 | Scrolling capture region border | — | — | `domain/scrolling/ui/window.rs` | 800×600 | built, no E2E |
| S-CAP-05 | Auto capture window | 460×430 | `capture/auto-capture/auto-capture-window.tsx` | `domain/auto-capture/ui/window.rs` | 520×420 | built, E2E |
| S-REC-01 | Screen recording window (recorder bar during recording) | see spec | `recording/recorder-bar.tsx` | `domain/recording/ui/window.rs` | 420×64 | built, E2E |
| S-REC-02 | Recorder setup bar (built-in recorder) | see spec | `recording/recorder-setup.tsx` | `domain/recording/ui/window.rs` | 800×140 | built, no E2E |
| S-REC-03 | Screen recording options (FFmpeg) | 940×720 | `settings/ffmpeg/ffmpeg-options-window.tsx` | `domain/recording/ui/window.rs` | 940×720 | built, E2E |
| S-SET-01 | Application settings | 950×720 | `onboarding/checklist-list.tsx`<br>`settings/application/application-settings.tsx` | `core/settings/ui/window.rs` | 1000×700 | built, E2E |
| S-SET-01a | Clipboard format editor overlay | — | `settings/application/clipboard-formats-editor.tsx` | `core/settings/ui/render_editors.rs` | inside parent | built, E2E |
| S-SET-02 | Task settings (default task and per-workflow) | 950×720 | `settings/kit/settings-shell.tsx`<br>`settings/task/editors.tsx` | `domain/workflows/ui/task_window.rs` | 950×720 | built, E2E |
| S-SET-02a | Action editor | — | `settings/task/editors.tsx` | `domain/workflows/ui/task_editors.rs` | inside parent | built, E2E |
| S-SET-02b | Watch folder editor | — | `settings/task/editors.tsx` | `domain/workflows/ui/task_editors.rs` | inside parent | built, E2E |
| S-SET-02c | Notification buttons editor | — | `settings/task/editors.tsx` | `domain/workflows/ui/task_editors.rs` | inside parent | built, E2E |
| S-SET-02d | Image editor toolbar editor | — | `editor/toolbar/toolbar-customization.tsx` | — | inside parent | **missing** |
| S-SET-03 | Hotkey settings | 680×600 | `settings/workflows/hotkey-settings.tsx` | `domain/workflows/ui/hotkey_window.rs` | 950×600 | built, E2E |
| S-PIPE-01 | After capture | 1040×680 | `pipeline/after-capture.tsx`<br>`pipeline/preview-surface.tsx` | — | 1040×680 | built, E2E |
| S-PIPE-02 | Before upload | 900×560 | `pipeline/before-upload.tsx` | `domain/tasks/ui/render.rs` | 900×560 | built, no E2E |
| S-PIPE-03 | After upload (upload complete) | 940×580 | `upload/after-upload-window.tsx` | `domain/tasks/ui/after_upload.rs` | 560×420 | built, E2E |
| S-PIPE-04 | File exists ("How should the file be saved?") | see spec | `pipeline/file-exists.tsx` | `domain/tasks/ui/window.rs` | 580×320 | built, E2E |
| S-PIPE-05 | Large file upload warning | see spec | `pipeline/upload-confirm.tsx` | `domain/tasks/ui/window.rs` | 440×200 | built, no E2E |
| S-PIPE-06 | Multi-file upload confirmation | see spec | `pipeline/upload-confirm.tsx` | `domain/tasks/ui/render.rs` | inside parent | built, no E2E |
| S-UPL-01 | Clipboard upload (clipboard content viewer) | 620×500 | `upload/entry-windows.tsx` | `domain/tasks/ui/upload_shell.rs` | 620×500 | built, E2E |
| S-UPL-02 | URL upload | see spec | `upload/entry-windows.tsx` | `domain/tasks/ui/upload_shell.rs` | 620×260 | built, no E2E |
| S-UPL-03 | Shorten URL | see spec | `upload/entry-windows.tsx` | `domain/tasks/ui/upload_windows.rs` | inside parent | built, E2E |
| S-UPL-04 | Text upload | 680×560 | `upload/entry-windows.tsx` | `domain/tasks/ui/upload_shell.rs` | 680×560 | built, no E2E |
| S-DEST-01 | Destination settings | 1100×760 | `settings/destinations/destination-settings.tsx`<br>`settings/destinations/editors.tsx` | — | inside parent | **missing** |
| S-DEST-02 | OAuth authorization (loopback listener) | see spec | `settings/destinations/editors.tsx` | — | inside parent | **missing** |
| S-DEST-03 | Send email | 620×480 | `upload/option-windows.tsx` | — | inside parent | **missing** |
| S-DEST-04 | YouTube video options | 600×460 | `upload/option-windows.tsx` | — | inside parent | **missing** |
| S-DEST-05 | Upload response | 820×600 | `upload/response-window.tsx` | `domain/tasks/ui/upload_shell.rs` | 820×600 | built, E2E |
| S-DEST-06 | Select (custom uploader `{select:…}` prompt) | see spec | `dialogs/parser-select.tsx` | — | inside parent | **missing** |
| S-DEST-07 | Remote storage browser | 1000×650 | `tools/remote-storage/remote-storage-browser.tsx` | `domain/remote-storage/ui/window.rs` | 1000×650 | built, no E2E |
| S-CU-01 | Custom uploader settings | 1120×760 | `settings/custom-uploaders/custom-uploader-settings.tsx`<br>`settings/custom-uploaders/variable-field.tsx` | — | inside parent | **missing** |
| S-CU-01a | Test URL syntax overlay | — | `settings/custom-uploaders/custom-uploader-settings.tsx` | — | inside parent | **missing** |
| S-ED-01 | Editor window and editor view | see spec | `editor/background/background-panel.tsx`<br>`editor/canvas/editor-canvas.tsx` | — | 1200×800 | built, E2E |
| S-ED-02 | Start screen (editor) | — | `editor/session/dialogs.tsx` | `domain/editor/ui/start.rs` | inside parent | built, E2E |
| S-ED-03 | New image | — | `editor/session/dialogs.tsx` | `domain/editor/ui/start.rs` | inside parent | built, E2E |
| S-ED-04 | Exit confirmation | — | `editor/session/dialogs.tsx` | `domain/editor/ui/panels.rs` | inside parent | built, E2E |
| S-ED-05 | Insert image | — | `editor/pickers/insert-image.tsx` | `domain/editor/ui/panels.rs` | inside parent | built, E2E |
| S-ED-06 | Emoji picker | — | `editor/pickers/emoji-picker.tsx` | `domain/editor/ui/panels.rs` | inside parent | built, E2E |
| S-ED-07 | Effect browser panel and effect parameter dialog | — | `editor/effects/effect-parameters.tsx`<br>`editor/effects/effects-browser.tsx` | `domain/editor/ui/panels.rs` | inside parent | built, E2E |
| S-ED-08 | Customize toolbar | — | `editor/toolbar/toolbar-customization.tsx` | `domain/editor/ui/bars.rs` | inside parent | built, E2E |
| S-FX-01 | Image effects | 1180×760 | `image-effects/image-effects-window.tsx`<br>`image-effects/param-editors.tsx` | — | 1000×700 | built, E2E |
| S-FX-02 | Package image effect | see spec | `image-effects/packager-dialog.tsx` | `domain/effects/ui/render.rs` | inside parent | built, E2E |
| S-FX-03 | Confirmation (image effects) | see spec | `image-effects/packager-dialog.tsx` | `domain/effects/ui/render.rs` | inside parent | built, E2E |
| S-HIST-01 | History | 1300×700 | `history/history-window.tsx`<br>`history/modals.tsx` | `domain/history/ui/window.rs` | 1000×700 | built, no E2E |
| S-HIST-02 | Image history | 1100×720 | `history/image-history-window.tsx`<br>`history/modals.tsx` | `domain/history/ui/window.rs` | 1000×700 | built, no E2E |
| S-TOOL-01 | Image combiner | 980×650 | `tools/image-tools/batch-tool-window.tsx`<br>`tools/image-tools/image-batch-windows.tsx` | `domain/tools-image/ui/window.rs` | 760×640 | built, E2E |
| S-TOOL-02 | Image splitter | see spec | `tools/image-tools/image-single-windows.tsx` | `domain/tools-image/ui/window.rs` | 760×640 | built, E2E |
| S-TOOL-03 | Image resizer | 1180×650 | `tools/image-tools/image-batch-windows.tsx` | `domain/tools-image/ui/window.rs` | 760×640 | built, E2E |
| S-TOOL-04 | Image converter | 1180×650 | `tools/image-tools/image-batch-windows.tsx` | `domain/tools-image/ui/window.rs` | 760×640 | built, E2E |
| S-TOOL-05 | Image watermark | 1220×700 | `tools/image-tools/image-batch-windows.tsx` | `domain/tools-image/ui/window.rs` | 760×640 | built, E2E |
| S-TOOL-06 | Image thumbnailer | 900×590 | `tools/image-tools/image-batch-windows.tsx` | `domain/tools-image/ui/window.rs` | 760×640 | built, E2E |
| S-TOOL-07 | Image comparer | 1180×760 | `tools/image-tools/image-single-windows.tsx` | `domain/tools-image/ui/window.rs` | 900×640 | built, E2E |
| S-TOOL-08 | Icon converter | 860×570 | `tools/image-tools/image-single-windows.tsx` | `domain/tools-image/ui/window.rs` | 640×480 | built, E2E |
| S-TOOL-09 | Background remover | 1080×720 | `tools/background-remover/background-remover-window.tsx` | `domain/tools-image/ui/window.rs` | 900×640 | built, E2E |
| S-TOOL-10 | OCR | 940×600 | `tools/ocr/ocr-window.tsx` | `domain/tools-data/ocr/ui/window.rs` | 900×640 | built, E2E |
| S-TOOL-11 | QR code | 940×610 | `tools/qr-code/qr-code-window.tsx` | `domain/tools-data/qr/ui/window.rs` | 760×560 | built, E2E |
| S-TOOL-12 | Metadata | 900×650 | `tools/metadata/metadata-window.tsx` | `domain/tools-data/metadata/ui/window.rs` | 760×560 | built, E2E |
| S-TOOL-13 | Analyze image | 1000×650 | `tools/analyze-image/analyze-image-windows.tsx` | `domain/tools-image/ui/window.rs` | 900×640 | built, E2E |
| S-TOOL-13a | Analyze image options | — | `tools/analyze-image/analyze-image-windows.tsx` | `domain/tools-image/ui/analyze_render.rs` | 480×360 | built, E2E |
| S-PIN-01 | Pin to screen — startup | see spec | `pin/pin-startup.tsx` | `domain/pin/ui/window.rs` | 480×320 | built, E2E |
| S-PIN-02 | Pinned image window | see spec | `pin/pinned-window.tsx` | `domain/pin/ui/window.rs` | 400×300 | built, E2E |
| S-PIN-03 | Pin to screen options | 760×560 | `pin/pin-options.tsx` | `domain/pin/ui/window.rs` | 480×960 | built, E2E |
| S-VIEW-01 | Image viewer | see spec | `image-viewer/image-viewer-window.tsx` | `domain/viewer/ui/window.rs` | 900×700 | built, E2E |
| S-TOOL-14 | Video converter | 850×475 | `tools/video-converter/video-converter-window.tsx` | `domain/tools-video/ui/converter.rs` | 760×640 | built, E2E |
| S-TOOL-15 | Video trimmer | 900×720 | `tools/video-trimmer/video-trimmer-window.tsx` | `domain/tools-video/ui/trimmer.rs` | 900×640 | built, E2E |
| S-TOOL-16 | Video thumbnailer | 900×650 | `tools/video-thumbnailer/video-thumbnailer-window.tsx` | `domain/tools-video/ui/thumbnailer.rs` | 760×640 | built, E2E |
| S-TOOL-17 | Video player | 960×600 | `tools/video-player/video-player-window.tsx` | `domain/tools-video/ui/player.rs` | 900×600 | built, E2E |
| S-TOOL-18 | Animated GIF maker | 1120×650 | `tools/gif-maker/gif-maker-window.tsx` | `domain/tools-video/ui/gif_maker.rs` | 760×640 | built, E2E |
| S-TOOL-19 | Animated GIF trimmer | 900×720 | `tools/gif-trimmer/gif-trimmer-window.tsx` | `domain/tools-video/ui/gif_trimmer.rs` | 900×640 | built, E2E |
| S-TOOL-20 | Hash checker | see spec | `tools/hash-checker/hash-checker-window.tsx` | `domain/tools-data/hash/ui/window.rs` | 760×560 | built, E2E |
| S-TOOL-21 | Directory indexer | 980×680 | `tools/directory-indexer/directory-indexer-window.tsx` | `domain/tools-data/indexer/ui/window.rs` | 760×560 | built, E2E |
| S-TOOL-22 | Borderless window | see spec | `tools/window-tools/window-tools-windows.tsx` | `domain/tools-screen/ui/system_window.rs` | 640×480 | built, E2E |
| S-TOOL-23 | Inspect window (+ picker overlay) | 940×650 | `tools/window-tools/window-tools-windows.tsx` | `domain/tools-screen/ui/system_window.rs` | 760×560 | built, E2E |
| S-TOOL-24 | Ruler | see spec | `tools/ruler/ruler-window.tsx` | `domain/tools-screen/ui/window.rs` | 600×100 | built, E2E |
| S-TOOL-25 | Mouse highlighter | see spec | `tools/mouse-highlighter/mouse-highlighter-windows.tsx` | `domain/tools-screen/ui/window.rs` | 480×320 | built, E2E |
| S-TOOL-26 | Clipboard viewer | 900×580 | `tools/clipboard-viewer/clipboard-viewer-window.tsx` | `domain/tools-screen/ui/system_window.rs` | 760×560 | built, E2E |
| S-TOOL-27 | Monitor test | see spec | `tools/monitor-test/monitor-test-window.tsx` | `domain/tools-screen/ui/system_window.rs` | 640×480 | built, E2E |
| S-TOOL-28 | Network monitor | 1080×760 | `tools/network-monitor/network-monitor-window.tsx` | `domain/tools-screen/ui/system_window.rs` | 760×520 | built, E2E |
| S-COM-01 | Message box | see spec | `dialogs/message-box.tsx` | `shell/prompts_view.rs` | 480×180 | built, no E2E |
| S-COM-02 | Input box | 520×120 | `dialogs/input-box.tsx` | `shell/prompts_view.rs` | inside parent | built, no E2E |
| S-COM-03 | Output box | 900×650 | `dialogs/output-box.tsx` | `shell/prompts_view.rs` | inside parent | built, no E2E |
| S-COM-04 | Error window | 760×560 | `dialogs/error-window.tsx` | `shell/prompts_view.rs` | inside parent | built, no E2E |
| S-COM-05 | Select box | — | `dialogs/select-box.tsx` | `shell/prompts_view.rs` | inside parent | built, no E2E |
| S-COM-06 | Color picker | see spec | `tools/color-picker/color-picker-window.tsx` | `domain/tools-screen/ui/window.rs` | 790×520 | built, E2E |
| S-COM-07 | Print options | see spec | `print/print-windows.tsx` | `domain/print/ui/window.rs` | 470×360 | built, no E2E |
| S-COM-07a | Print preview | — | `print/print-windows.tsx` | `domain/print/ui/preview_render.rs` | 850×900 | built, no E2E |
| S-COM-08 | Update available | see spec | `update/update-message-window.tsx` | — | 400×240 | **missing** |
| S-COM-09 | File downloader | 560×310 | `tools/ffmpeg/ffmpeg-windows.tsx` | `domain/recording/ui/window.rs` | 560×310 | built, no E2E |
| S-COM-10 | Notification (toast) window | — | `notification/toast.tsx` | `core/notifications/ui/render.rs` | inside parent | unclear (toast?) |
| S-NEW-01 | Permissions onboarding (first run) | — | `onboarding/checklist.tsx`<br>`onboarding/onboarding.tsx` | `core/permissions/ui/window.rs` | 720×560 | built, no E2E |
| S-NEW-02 | Checklist page (application settings) | — | `onboarding/checklist-page.tsx`<br>`onboarding/checklist.tsx` | `core/permissions/ui/checklist.rs` | 520×360 | built, E2E |
| S-NEW-03 | Import from an existing ShareX | — | `settings/import-report/import-wizard.tsx` | `core/settings/ui/windows.rs` | 640×520 | built, no E2E |
| S-NEW-04 | Import report | — | `settings/import-report/import-report.tsx`<br>`settings/import-report/import-wizard.tsx` | `core/settings/ui/windows.rs` | 640×700 | built, no E2E |
| S-NEW-05 | macOS application menu, Dock menu; Linux tray fallback | — | — | `domain/tray/app_menu.rs` | inside parent | built, no E2E |
| S-NEW-06 | FFmpeg missing prompt | — | `tools/ffmpeg/ffmpeg-windows.tsx` | `domain/recording/ui/ffmpeg_prompt.rs` | inside parent | built, no E2E |
| S-NEW-09 | OCR language packs | — | `tools/ocr/ocr-packs-window.tsx` | `domain/tools-data/ocr/ui/window.rs` | 640×480 | built, E2E |
| S-NEW-10 | Server trust prompt (FTPS / SFTP) | — | `upload/server-trust-prompt.tsx` | — | inside parent | **missing** |

## 5. Shared (reusable) components

### 5.1 Electron primitives → Rust `ui-kit`

| Electron (`packages/ui-dom/src/primitives`) | Rust (`crates/ui-kit/src/widgets`) | State |
|---|---|---|
| `button.tsx` `Button` | `mod.rs` `button` (`ButtonVariant`) | ✓ |
| `icon-button.tsx` `IconButton` | `surfaces.rs` `icon_button`, `icon_button_sized` | ✓ |
| `icon.tsx` `Icon` (+ `generated/icon-paths.ts`, `lucide-icon-paths.ts`) | `crates/ui-kit/src/icons` | ✓ |
| `collections.tsx` `Tabs` | `collections.rs` `tabs` | ✓ |
| `collections.tsx` `ListBox` | `collections.rs` `list_box`, `virtual_list` | ✓ |
| `collections.tsx` `Tree` | `collections.rs` `tree` | ✓ |
| `collections.tsx` `Toolbar` | `collections.rs` `toolbar` | ✓ |
| `collections.tsx` `Menu` | `collections.rs` `menu_list`, `context_menu`; `pickers.rs` `click_menu` | ✓ |
| `collections.tsx` `SettingsNavigation` | `collections.rs` `settings_navigation` | ✓ |
| `dialog.tsx` `WindowFrame`, `Dialog` | `dialog.rs` `window_frame`, `dialog`, `message_dialog` | ✓ |
| `fields.tsx` `TextField`, `TextArea`, `NumberField`, `Select` | `fields.rs` `text_field`, `text_area`, `number_field`, `select` | ✓ |
| `fields.tsx` `Checkbox` | `mod.rs` `toggle` (`ToggleKind`) | ✓ |
| `fields.tsx` `Radio` | `surfaces.rs` `radio`, `radio_group` | ✓ |
| `switch.tsx` `Switch`, `LabeledSwitchRow` | `mod.rs` `toggle`; `surfaces.rs` `labeled_switch_row` | ✓ |
| `misc.tsx` `Separator`, `Capsule`, `ProgressBar`, `Slider`, `ColorInput` | `surfaces.rs` `separator`, `capsule`; `mod.rs` `progress_bar`; `fields.rs` `slider`, `color_input` | ✓ |
| `surfaces.tsx` `Tile`, `Card`, `PanelHead`, `StatusBar`, `StatusIcon`, `EmptyBlock`, `Kbd` | `surfaces.rs` `tile`, `card`, `panel_head`, `status_bar`, `status_icon`, `empty_block`, `kbd` | ✓ |
| `surfaces.tsx` `HeadContent` | probably `surfaces.rs` `heading_block` | check against the `$TS` component |
| `hover-hint.tsx` `HoverHints` (delayed custom hint overlay) | egui `on_hover_text` only | **not built** (`handoffs/R5-05.md` hover-hint#3, #4) |
| `packages/tokens` (colours, spacing, radius, type) | `crates/ui-kit/src/theme` (generated by `cargo xtask gen-theme`) | ✓ (23 generated tokens are not used yet) |

Rust-only widgets, which Electron drew inside screens: `autocomplete`, `virtual_list`, `choice_grid`, `swatch_row`,
`color_panel` (editor pickers), `image_canvas` (editor, viewer, pin), `floating_bar` (editor bars), `icon_tile`,
`logo_badge`, `rule`.

### 5.2 Area kits

| Electron kit | Components | Rust | State |
|---|---|---|---|
| `settings/kit/` | `SettingsShell`, `ControlView`, `CardAction`, `CardActionSlot` | `settings/src/ui/render.rs`, `render_editors.rs`; `workflows/src/ui/task_render.rs`, `task_editors.rs` | two renderers for the same control model; `CardAction` (service cards) **missing** with the destination settings |
| `tools/kit/tool-kit.tsx` | `ToolRow`, `Seg`, `BrowseField` | `actions-toolbar/src/ui/widgets.rs`, `print/src/ui/widgets.rs`, `tools-data/src/data_tools/ui/kit.rs`, `tools-image/src/ui/widgets.rs`, `tools-screen/src/ui/widgets.rs` | **duplicated 5 times**: the same `render_text`, `render_button`, `render_check`, `render_select`, `render_field`, `render_number`, `render_radio` wrappers (92–317 lines each) |
| `tools/image-tools/batch-kit.tsx` | `FileListPanel`, `OutputCard`, `ComparisonSlider` | `tools-image/src/ui/tool_render.rs` | inline, not a kit |
| `editor/options/pickers.tsx` | `ChoicePicker`, `ToggleButton`, `StrengthSlider` | `ui-kit` `choice_grid`; editor `bars_render.rs` | ✓ |

## 6. Screen-specific components, area by area

| Electron `packages/ui-dom/src/…` (`.tsx` files) | Rust UI (files, lines) | Missing in Rust |
|---|---|---|
| `main-window/` (7): `main-window`, `navigation`, `menu-view`, `flyout`, `thumbnail-grid`, `title-bar`, `empty-state` | `main-window/src/ui` (11, 2,892): `window`, `grid`, `popups`, `tools`, `render`, … | real thumbnails, DisableUpload menu data |
| `app-windows/` (3): `about`, `debug-log`, `start-screen` | `crates/shell/src/app_windows/{about,start_screen}.rs`; `logs/src/ui` (3, 317) | — |
| `notification/` (1): `toast` | `notifications/src/ui` (5, 468), `crates/shell/src/toasts.rs` | toast click actions in E2E |
| `onboarding/` (4): `onboarding`, `checklist`, `checklist-list`, `checklist-page` | `permissions/src/ui` (6, 866) | — |
| `dialogs/` (6): `message-box`, `input-box`, `output-box`, `error-window`, `select-box`, `parser-select` | `crates/shell/src/prompts_view.rs` (416) | the upload feature's `DialogHost` (G3) |
| `capture/` (4): `region-overlay`, `annotation-toolbar`, `auto-capture-window`, `scrolling-capture-window` | `capture/src/ui` (6, 1,677), `auto-capture/src/ui` (4, 442), `scrolling/src/ui` (4, 647) | — |
| `pipeline/` (7): `after-capture`, `before-upload`, `file-exists`, `quick-task-menu`, `upload-confirm`, `image-effects-choice`, `preview-surface` | `tasks/src/ui` (10, 3,338) | the pipeline never opens quick task / after capture (G13) |
| `upload/` (6): `after-upload-window`, `drop-window`, `entry-windows`, `option-windows`, `response-window`, `server-trust-prompt` | `tasks/src/ui/{after_upload,upload_shell,upload_windows}.rs` | `option-windows` (email, YouTube) and `server-trust-prompt` (G3) |
| `settings/` (21): application, backup, import, task, hotkeys, ffmpeg options, **destinations (3)**, **custom-uploaders (3)** | `settings/src/ui` (11, 2,848), `workflows/src/ui` (11, 3,035), `recording/src/ui/ffmpeg_options.rs` | **`destinations/{destination-settings,editors,service-cards}`, `custom-uploaders/{custom-uploader-settings,key-value-editor,variable-field}`** (G1) |
| `editor/` (20) | `editor/src/ui` (17, 5,766) | colour eyedropper; toolbar customisation saved (G9) |
| `image-effects/` (3), `image-viewer/` (1), `pin/` (3) | `effects/src/ui` (4, 2,075), `viewer/src/ui` (5, 562), `pin/src/ui` (5, 1,107) | — |
| `history/` (4): `history-window`, `image-history-window`, `modals`, `use-history-actions` | `history/src/ui` (4, 1,919) | E2E |
| `recording/` (2): `recorder-bar`, `recorder-setup` | `recording/src/ui` (7, 3,068) | — |
| `print/` (1) | `print/src/ui` (7, 819) | — |
| `actions-toolbar/` (3) | `actions-toolbar/src/ui` (9, 1,681) | — |
| `tools/` (29) | `tools-image/src/ui` (11, 5,063), `tools-data/src/*/ui` (4,122), `tools-screen/src/ui` (22, 4,485), `tools-video/src/ui` (8, 2,959), `remote-storage/src/ui` (4, 993) | inspect picker replaced (deviation) |
| `update/` (1): `update-message-window` | — | **the whole window** (G7) |
| `theme/` (1) | `crates/ui-kit/src/theme` | — |

## 7. Step by step: what to implement next to make the app fully usable (macOS)

Rules for every step: port the `$TS` tests of the step first and show them fail; reuse `ui-kit` widgets (add a
widget there first if one is missing, never inside the screen); keep `render_*` functions free of decisions; one
commit per step with `cargo xtask ci` green (convention §17.2). "Port from" names the `$TS` source on `6f1119d1`.

### 7.0 The whole picture

Legend used in every diagram below: `✓` works today · `~` built but not proven end to end · `✗` broken ·
`[B1]` built or proven in that step.

**Where each stage lands in the app** (top: what the user sees; bottom: the code layers under it):

```
                             ShareX (Rust) on macOS · where each stage lands
┌─ WHAT THE USER SEES ───────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                        │
│ ┌ Menu bar / tray / Dock ──┐   ┌ Main window ────────────────────────────────────────────────────────┐ │
│ │ tray menu            ✓   │   │ nav: Capture ▸ Upload ▸ Workflows ▸ Tools ▸  ✓   thumbnails  [B4]   │ │
│ │ disable hotkeys    [B3]  │   │ History… [B5]   Destination settings… [C1]   toasts      [B6]       │ │
│ └──────────────────────────┘   └─────────────────────────────────────────────────────────────────────┘ │
│                                                                                                        │
│ ┌ Capture ───────────────┐    ┌ After capture ──────────┐    ┌ Upload ───────────────────────────────┐ │
│ │ region overlay      ✓  │ ─► │ quick task menu    [B1] │ ─► │ destination settings          [C1]    │ │
│ │ hotkey → job      [B2] │    │ after-capture win  [B1] │    │ custom uploader settings      [C2]    │ │
│ │ scrolling / auto  [D3] │    │ file exists         ✓   │    │ OAuth sign-in                 [C3]    │ │
│ │ screen recording  [D1] │    │ editor/effects/pin  ✓   │    │ prompts: input/email/YT/trust [C4]    │ │
│ └────────────────────────┘    └─────────────────────────┘    │ 78 destinations: code ✓, E2E  [C5]    │ │
│                                                              └───────────────────────────────────────┘ │
│                                                                                                        │
│ ┌ History ────────────┐   ┌ Tools (32) ──────────────────┐   ┌ Settings ────────────────────────────┐  │
│ │ history        [B5] │   │ image ✓   data ✓   screen ✓  │   │ application     ~   editors [E1]     │  │
│ │ image history  [B5] │   │ video windows ✓, jobs  [B3]  │   │ task settings   ~   editors [E1]     │  │
│ └─────────────────────┘   │ OCR / bg remover       [D5]  │   │ hotkeys ✓       update window [E4]   │  │
│                           │ all tools E2E          [D4]  │   └──────────────────────────────────────┘  │
│                           └──────────────────────────────┘                                             │
│                                                                                                        │
├─ CORE: features + kernel ──────────────────────────────────────────────────────────────────────────────┤
│ jobs + capabilities [B2,B3]    task pipeline [B1]    upload engine ✓ + DialogHost [C4]                 │
│ OS integration [E5]            CLI verbs [E6]        shared form kit [E2]                              │
├─ PLATFORM: crates/platform (macOS) ────────────────────────────────────────────────────────────────────┤
│ capture ✓ hotkeys ✓ tray ✓ keychain ✓ http/ftp/sftp/smtp/oauth ✓  │ OCR ML hooks camera audio  [D5]    │
│                                                                    │ updater [E4]  integration [E5]    │
├─ QUALITY GATE ─────────────────────────────────────────────────────────────────────────────────────────┤
│ [A] it compiles, gates green, coverage honest        [F] it looks like Electron: sizes + pixels        │
└────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

**The road to release** (A–F are this section; 6 and 7 are the phases in [05](05-remaining-work.md)):

```
 TODAY
   │
   ├─[A] Baseline ──────── build compiles, gates green, honest numbers        (nothing new for the user)
   │
   ├─[B] Core loop ─────── hotkey → capture → ask → save → thumbnail → history   ══► milestone M3
   │                                                       ── usable for local screenshots from here
   ├─[C] Uploads ───────── set up a destination, sign in, upload, copy the URL   ══► milestone M5
   │                                                       ── usable for daily ShareX work from here
   ├─[D] Media + tools ─── recording, scrolling capture, video tools, OCR        ══► milestone M6
   │
   ├─[E] Complete ──────── settings editors, update, Finder integration, CLI     ══► feature-complete on macOS
   │
   ├─[F] Same look ─────── window sizes + pixel diff vs 286 Electron screenshots  ══► macOS parity (M7, R9-15)
   │
   ├─[6] Windows + Linux ─ backends, every E2E suite on 3 OSes                   ══► milestone M8
   │
   └─[7] Release ───────── installers, signing + notarization, soak, audit       ══► v2.0.0, merge to main
```

### Stage A · A trustworthy baseline (do first, ½ day)

Status 2026-12-13: see [section 8](#8-review-2026-12-13). The two entries below are kept as history.

Status 2026-12-05: A1–A4 done (A4: 8 visual tests not verified), B1–B6 done; C–F not started.

Status 2026-12-11: C1–C6 done (`cargo xtask ci`: every gate green; E2E 747 results, the only failures are 4 visual
tests that compare against Rust's own baselines on this display: `s_cap_01`, `s_ed_07`, `s_pin_01`, `s_view_01`).
Owner decision: Stage F (layout matches Electron / `docs/design/v2/sharex-design.html`, judged by window size and
region placement plus an owner-signed side-by-side sheet, not the 0.2 % pixel rule) runs next, before Stage D.

Stage A touches the developer pipeline, not the app:

```
┌──────┐    ┌ cargo test ────────────┐    ┌ xtask gates ────────────┐    ┌ xtask trace ──────────────┐
│ code │ ─► │ ✗ toolbar_host.rs:306  │ ─► │ ✗ ui-rule      4        │ ─► │ ✗ counts 308 panic! stubs │
└──────┘    │   missing import  [A1] │    │ ✗ comments    97   [A2] │    │   as coverage        [A3] │
            └────────────────────────┘    └─────────────────────────┘    └───────────────────────────┘
                                                                                      └──► numbers you can trust
```

| Step | Do | Port from / where | Done when | Result (2026-11-29, macOS) |
|---|---|---|---|---|
| A1 | Add the missing `use sx_contracts::flags::{AfterCaptureTasks, AfterUploadTasks};` to the test module | `apps/desktop/src/toolbar_host.rs:293` | `cargo test --workspace --no-fail-fast` exit 0 | **Done.** Exit 0: 509 test binaries, 4,072 passed, 0 failed, 8 ignored |
| A2 | Fix the 4 `ui-rule` and 97 `comments` violations. `cargo xtask ci` runs `fmt` and `clippy` first, so also fix what they report: `cargo fmt --check` (103 files) and 8 clippy errors in 6 files | files listed by `cargo xtask ui-rule`, `comments`, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (also with `-p sharex-desktop --features e2e`) | all four exit 0 | **Done.** `ui-rule` 0 (228 files), `comments` 0 (1,757 files, 0 baseline), `fmt` 0, clippy 0 on both builds. Formatting added 10 more comment findings, fixed too |
| A3 | `trace` gives no coverage to `#[ignore]`d tests (`xtask/src/trace/tags.rs`, with tests); delete the `panic!` placeholders (their rows stay in `E2E-REPORT.md`); regenerate `docs/testing-matrix.md` | `xtask/src/trace/tags.rs`; `apps/desktop/tests/e2e/*.rs` | `cargo xtask trace --side e2e` shows the true number | **Done, but the number is 523 gaps, not ≈ 477** (was 333). 316 placeholders removed, not 308 (311 functions + a macro that made 5). Unit gaps 44 → 45 (`F-UP-26`, whose only tests are the loopback-socket suites run with `--ignored`); `trace --enforce` still 0. The committed matrix dated from 2026-11-26 and said 0 everywhere |
| A4 | The E2E step of `cargo xtask ci` is red: triage or fix the 43 failing tests in 12 suites (list in `E2E-REPORT.md` "Known failures"). They fail the same way on a clean `7f71eb2b`, so they come from the commits of 2026-11-29 (one is a real bug: `-sandbox` creates a `Models` folder) | `apps/desktop/tests/e2e/E2E-REPORT.md` | `cargo xtask ci` exit 0 | **Done except 8 visual tests (NOT VERIFIED, needs a display ≥ 1200 px wide).** The 43 failures had grown to 100 by 2026-12-04; the final run (2026-12-05) has 549 E2E results: 533 passed, 8 failed (all `visual_editor`), 8 ignored. 92 of the 100 are fixed, 0 new failures. Every `ci` step before E2E passes. `cargo test --workspace` 4,125 passed, 0 failed, 8 ignored; I14 (no `sx-control` in a normal build) holds (count 0). `cargo xtask ci` is still red at its E2E step until those 8 are verified. Details: "Stage A4 result" below |

How A2 and A3 were checked: `ui-rule` and `comments` were run before and after; the new `trace` rule has 6 unit tests (3 failed
first); the +190 E2E gaps were reproduced by a second, independent script; the E2E failures were compared test by test with a
clean `7f71eb2b` worktree (43 identical, 6 were a missing `cargo xtask fixtures build-fake-ffmpeg`, 8 were focus-dependent
flakes that pass when their suite is re-run alone).

#### Stage A4 result (2026-12-05, macOS arm64)

##### Final report

| Sub-task | Roles / agents | Verdict | Rounds | Evidence (command) | Notes |
|---|---|---|---|---|---|
| A4-1 capture + editor | IMPL (Sonnet 5.5) | PASS (5 tests) | 1 | `cargo xtask e2e --suite editor_tool_matrix --suite editor_background --suite editor_effects`, re-run by the parent | editor re-read the HEIC wallpaper every frame (531 ms per call, 3 ms after); the other 25 were test-side or environment |
| A4-2 settings sweeps, quick windows, runner, sandbox | IMPL | PASS (test-side items passed on) | 1 | parent re-run: `settings_application_sweep` 16/16, `settings_task_sweep` 15/15 | the 28 sweep failures were the locked screen |
| A4-3 control bridge, toast, click scroll | IMPL | PASS | 2 (stopped once by the screen lock) | its 8-suite run green except `visual_editor` | toast while hidden, stale-frame clicks |
| A4-4 test-side fixes | TEST | PASS (2 cases passed to IMPL) | 1 | 7-suite run + red check per item | tests do what the `$TS` tests do; no expected value relaxed |
| A4-5 network monitor size, fake window controller | IMPL | PASS | 1 | `cargo xtask e2e --suite tools_system_windows` 5/5, break-it per fix | |
| A4-6 `contracts` + `i18n` gates | IMPL (+2 test call sites, parent's decision) | PASS | 2 | `cargo xtask contracts`, `cargo xtask i18n` exit 0 | 172 translations kept as `taskMenu-*` |
| A4-DOC | DOC | PASS | 1 | parent read the diff | this file and the `E2E-REPORT.md` notes |

- Integration vs baseline: E2E 441 passed / 100 failed (2026-12-04, `a94b2981`) → 533 passed / 8 failed / 8 ignored
  (2026-12-05, `cargo xtask ci`); 92 fixed, 0 new; `cargo test --workspace` 4,125 passed, 0 failed; I14 `sx-control`
  count 0. `cargo xtask ci` still exits 1 at its E2E step because of the 8 `visual_editor` tests.
- Surviving mutants: none known. Every fix was reverted once and its test turned red; no mutation tool was run.
- Assumption: the 28 settings-sweep failures, the lock-screen screenshots and some focus failures came from the
  environment (lock-screen captures; passing re-runs on an unlocked screen).
- Committed as `b5db4cf7` (`Refs: A4`).

**Method.** The parent ran the baseline and every final run itself. Six Sonnet 5.5 agents (A4-1 … A4-6) made the fixes.
Each fix was reverted once on purpose to show that its test goes red (break-it check), then restored.

**Baseline** (2026-12-04, HEAD `a94b2981`, `cargo xtask e2e`, 1 h 05 min): 549 results, 441 passed, 100 failed, 8 ignored,
in 22 suites (plus 2 helper files that the runner ran as suites by mistake). The old note said 43 failures in 12 suites
(2026-11-29). The number grew because of the commits `e57aa6a7` and `a94b2981` and the environment problems below.

**Final** (2026-12-05, `cargo xtask ci`, 34 min):

- Every step before E2E passes: fmt, clippy (workspace and `--features e2e`), orig-check, layers, boundaries, contracts
  (32 scanned), duplicates, comments (1,778 files, 0 exceptions), ui-rule (230 files), i18n (2 crates, 32 keys), deny,
  `trace --check-ports`, `trace --enforce` (788 ids, 0 gaps), status, fixtures, `fixtures --check-oracle`.
- E2E: 549 results, 533 passed, 8 failed, 8 ignored. 92 of the 100 baseline failures are fixed, 0 new failures.
- `ci` stops at the E2E step, so its last two steps did not run inside `ci`. They were run separately:
  `cargo test --workspace` 4,125 passed, 0 failed, 8 ignored; I14
  `cargo tree -p sharex-desktop -e normal --prefix none | grep -c sx-control` = 0.

**Still failing (8, all `visual_editor`), NOT VERIFIED.** Only one display was online (DELL P2319H, 1080×1920 portrait).
Five tests (`s-ed-01` … `s-ed-08`) fail with "wrong data size, expected 2763216 got 2764800": the 1200 pt editor window
is wider than the display. Three differ from their baselines: `s-fx-01` 19.26 %, `s-pin-01` 53.96 %, `s-view-01` 100 %.
To verify: connect a display at least 1200 px wide, keep the screen unlocked, then run
`caffeinate -d cargo xtask e2e --suite visual_editor --suite visual_capture --suite capture_overlay`.
`s-fx-01` now starts with an empty preset list (the reset added in A4-4), so its baseline may need a look.

**Root causes fixed** (the first 10 are app or runner bugs, 11 and 12 are `ci` gates):

| # | Cause | Fix | Where | Tests it fixed |
|---|---|---|---|---|
| 1 | The editor re-read the macOS wallpaper (HEIC re-encode, about 0.5 s) on every frame | Ask once per editor session | `features/domain/editor/src/ui/window_host.rs` | `editor_tool_matrix` 3, `editor_background` 1, `editor_effects` 1 |
| 2 | The runner ran helper modules as suites and did not build the fake FFmpeg | Run only `[[test]]` targets; build `target/fake-ffmpeg` before the suites that use it | `xtask/src/e2e.rs` | `history_support`, `task_support`, `recording_bar` 5 |
| 3 | `-sandbox` created a `Models` folder | The sandboxed models folder returns none | `features/domain/tools-image/src/real.rs`, `apps/desktop/src/{image_tools_host.rs,compose.rs}` | `app_lifecycle` 1 |
| 4 | Toolbar windows had no control-channel name; the quick task editor was 640×480 instead of the spec 760×640; the strip menu was clipped in the 48 pt strip (the strip now grows to 240 pt while the menu is open, owner decided 2026-12-05: keep the 240 pt grow); the editor showed the default list instead of the saved one | Give the windows control-channel names; use the spec size; grow the strip while the menu is open; load the saved list | `apps/desktop/src/e2e.rs`, `crates/shell/src/kinds.rs`, `features/domain/actions-toolbar/src/ui/window.rs` | `shell_quick_windows` 8 |
| 5 | Record and Cancel on the recorder setup bar, and Cancel in the downloader, sent `null` to `NoParams` commands (the click did nothing) | Send `{}` | `features/domain/recording/src/ui/window.rs` | `recording_setup` |
| 6 | The control bridge answered clicks and inspect from a tree one frame old; `engine.execute` replied before the window effects ran; `ui.blur` failed when the window closed on blur; root shown/hidden was not reported | Wait for a stable pass, wait for the command effects, treat "closed" as success, report visibility | `crates/control/src/{bridge.rs,router.rs}`, `apps/desktop/src/{app.rs,e2e.rs}` | `recording_bar` (failed about 1 run in 3), `shell_main_window`, `image_viewer_cases` |
| 7 | A toast opened while the main window was hidden to the tray ended the app (eframe cannot create a window while the root is hidden; egui panic at `context.rs:4714`) | Toast windows are created once, parked invisible, and only shown or hidden later | `crates/shell/src/lib.rs` | `shell_main_window` toast case |
| 8 | Rows below the fold could not be clicked; the toolbar editor's Add menu was drawn at full height | `ui.clickId` scrolls the node into view (AccessKit ScrollIntoView); the Add menu gets a max height and scrolls (owner menu policy) | `crates/control/src/bridge.rs`, `features/domain/actions-toolbar/src/ui/editor_render.rs` | `shell_quick_windows` c03_c04 |
| 9 | Borderless options were never saved (wrong settings path `BorderlessWindowSettings.*` instead of `DefaultTaskSettings.ToolsSettings.BorderlessWindowSettings.*`, error swallowed); the e2e build used the real macOS window controller with fake window ids | Correct path; the e2e composition uses the scripted fake for `window_controller` | `apps/desktop/src/{window_tool_settings.rs,lib.rs}` | `tools_system_windows` borderless |
| 10 | Network monitor window was 760×520 and its buttons were below the window | Spec size 1080×760 (`11-system-tools.md:82`) | `crates/shell/src/kinds.rs` | `tools_system_windows` network monitor |
| 11 | `cargo xtask contracts`: `TaskRow::new` was not a `const fn` | `const fn new(.., name: String, ..)` | `crates/contracts/src/shared/task_list.rs` (and 2 test call sites) | `ci` gate |
| 12 | `cargo xtask i18n`: 172 problems. 7 `main-menu-*` keys were removed from `en.ftl` in `e57aa6a7` but kept in 28 locales | The translations are kept under their `taskMenu-*` twin keys | `features/domain/main-window/i18n/*.ftl` | `ci` gate |

**Test-side fixes.** The tests now do what the `$TS` test does; no expected value was relaxed.

- Image effects presets are reset before each test (`$TS` `cov-d-image-effects.test.ts:22`): `cov_d_image_effects` 8,
  `image_effects_operations` 5, `image_effects_window_cases` 1.
- Tools jobs are started with `jobs.run`, and the borderless case clicks Toggle before it checks the saved title (as `$TS`
  and the original do): `tools_system_windows` 5.
- The recorder setup waits for "Recording" before Stop: `recording_setup` 3.
- The `recording_bar` restart test waited for nothing and passed with Restart removed. It now counts the real recording
  runs.
- The actions-toolbar unit test scrolls to the row before it clicks.
- Files: `crates/e2e-client/src/effects.rs`, `apps/desktop/tests/e2e/{tools_system_windows,recording_setup,recording_bar}.rs`,
  `features/domain/actions-toolbar/tests/ui.rs`.

**Environment findings.**

- A sleeping or locked screen breaks every real-window test. The 28 failures in the settings sweeps and the 100 %-diff
  screenshots were the lock screen. Run E2E under `caffeinate -d` with the screen unlocked.
- A person using the Mac during a run makes the focus and pointer tests fail.
- The "suites fail only after other suites" problem of `a94b2981` did not reproduce after fix 6: `shell_main_window`
  11/11 and `uploads` 8/8, run after `task_toast_actions` and `history_actions`.

**Open, not fixed.**

- (a) The 8 `visual_editor` tests above.
- (b) Toolbar strip menu: the strip grows to 240 pt, or the menu moves to a separate popup. Owner decided 2026-12-05: keep the 240 pt grow.
- (c) Minimum window sizes (for example network monitor min 840×620) are not supported by `ViewportSpec`: Stage F (F1).
- (d) `image_viewer_cases` still waits a fixed 1.5 s for OS focus. It needs a bring-to-front control command (`$TS` uses
  `page.bringToFront()`).
- (e) Closed 2026-12-13, not a gap: the importer maps by English text, and all 53 `taskMenu-*` messages (also the 6 that
  fix 12 renamed) have the same English text in the original, so a re-import writes the same lines (R-11). A re-import
  does change 4 catalogs because their `en.ftl` is newer than the last import: `main-window` (`menu-enableHotkeys`),
  `remote-storage` (`rs-title`) and `tasks` (`resp-title`) get 1 line each in 28 languages, `update` gets 28 new files.
  This holds only while each of the 53 English texts still equals an original string (see the R-11 row). To check an import
  in the tree: `git diff -- features | grep -c '^-[a-zA-Z]'` must print 0, and `git status --short -- features` lists 112 files
  (84 modified, 28 new). The pathspec `'features/**/i18n'` matches no file, so a check with it passes whatever changed.
- (f) Flaky unit test `sx-platform native::shell::tests::file_watcher_recursive_on_real_events`: it saw `Created` twice
  once and passed in the full runs.
- (g) ActionsToolbarEditor is 640×480, spec S-SHELL-10 says 620×570: Stage F.
- (h) Two existing `#[ignore]` tests: `cov_d_image_effects` B-30 upload pipeline, and the `image_viewer_cases` thumbnail
  click.
- (i) The downloader Cancel button fix has no E2E case.
- (j) Nothing is committed yet.

### Stage B · Capture → save → history works like Electron

What happens after the user presses a capture hotkey, and the main window at the end of stage B:

```
 hotkey ──► jobs ─────────────► capture ─────► ask the user ─────────────► save ──► main window ──► history
            capabilities [B2]   region ✓       quick task menu      [B1]    ✓       thumbnail [B4]  windows [B5]
            5 pending jobs [B3] overlay        after-capture window [B1]                │
                                                                                        └──► toast + task actions [B6]

┌ ShareX · main window (S-SHELL-01) after stage B ───────────────────────────────────────┐
│ Capture ▸             │ ┌───────┐ ┌───────┐ ┌───────┐                                  │
│ Upload ▸              │ │ thumb │ │ thumb │ │ thumb │   ← real task thumbnails [B4]    │
│ Workflows ▸           │ └───────┘ └───────┘ └───────┘                                  │
│ Tools ▸               │   right-click: open · copy · edit · pin · upload …  ✓          │
│ History…        [B5]  │                                                                │
│ Image history…  [B5]  │                                    ┌ toast ─────────────┐      │
│ …                     │                                    │ ✓ Saved   [Open]   │ [B6] │
│                       │                                    └────────────────────┘      │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

| Step | Do | Port from | Rust target | Reuse | Done when |
|---|---|---|---|---|---|
| B1 | Ask the quick task menu and the after-capture window before the task runs (G13) | `packages/core/src/services/image-pipeline-service.ts`, `features/pipeline` | `features/domain/tasks/src/pipeline/image_steps.rs` raising `AwaitKind::QuickTask` / `AfterCapture` through `libs/pipeline-plan/src/interactive.rs` | existing `tasks/src/ui/window.rs` | the 11 "after-capture question" E2E cases pass |
| B2 | Send the capability table to `jobs.configure` at start-up (G5) | `apps/desktop/src/main/create-services.ts:274` (`createJobService({ settings, capabilities, log })`), `index.ts:1540` (`missingFeature`) | `apps/desktop/src/compose.rs` → `startup.rs` | `catalog::capabilities` | `apps/desktop/tests/e2e/jobs.rs` green |
| B3 | Open the video windows from their jobs; DisableHotkeys (G4) | `video-tools-service.ts`, `gif-tools-service.ts`, `hotkey-service.ts` | job handlers in `features/domain/tools-video/src/{video_tools,trimmer,gif}/mod.rs` (the crate's `Feature` impls), `hotkeys/src/commands.rs`; empty `features/catalog/src/pending.rs` | — | `jobs.status` reports 0 pending |
| B4 | Main window: real task thumbnails, DisableUpload in menu data | `main-window/thumbnail-grid.tsx`, `features/thumbnails` | `main-window/src/ui/grid.rs` | `tile`, `image_canvas` | the 28 R5-09 ignored cases pass |
| B5 | History and image history proven | `history-window.tsx`, `image-history-window.tsx`, `history-actions-service.ts`; `$TS` E2E `history-actions` (18), `history-image` (9), `history-window` (8), `history-append` (3) | `history/src/ui/*`; new `apps/desktop/tests/e2e/history_*.rs` | `list_box`, `virtual_list`, `context_menu` | `cargo xtask e2e --suite history_*` green |
| B6 | Task queue, toasts and task actions proven | `task-actions-service.ts`, `task-completion.ts`, `notification/toast.tsx`; E2E `task-toast-actions` (17), `task-completion` (11), `task-actions` (9) | `tasks`, `notifications`; add a control hook to click a toast | — | those suites green |

#### Status of Stages A and B (written 2026-11-29 when work stopped, updated 2026-12-05, macOS arm64)

On 2026-11-29 work was stopped on the owner's request in the middle of B4. It was resumed and B4–B6 were finished in
commit `a94b2981` (B1–B3 are in `e57aa6a7`). Each step was done by a Sonnet 5.5 agent and then re-checked by the
parent: every command below was run again by the parent, not taken from the agent's report.

| Step | State | Evidence (parent's own run) |
|---|---|---|
| A1–A3 | **Done, verified** | fmt, clippy (both builds), `ui-rule`, `comments` exit 0; `cargo test --workspace` 0 failed; trace counts no ignored test |
| A4 | **Done except 8 visual tests (NOT VERIFIED, needs a display ≥ 1200 px wide)** | final run 2026-12-05: 549 E2E results, 533 passed, 8 failed (all `visual_editor`), 8 ignored; 92 of the 100 baseline failures fixed, 0 new; every `ci` step before E2E passes; `cargo test --workspace` 4,125 passed, 0 failed, 8 ignored. See "Stage A4 result" |
| B2 | **Done, verified** (`e57aa6a7`; test audit in `a94b2981`) | start-up sends the capability table to `jobs.configure` first; `jobs` E2E 2/2 (2/2 again in the 2026-12-05 run) |
| B3 | **Done, verified** (`e57aa6a7`; test audit in `a94b2981`) | `PENDING` empty, `jobs.status` 81 handled; `w3_mac_jobs` 65/65 (66 now: `open screenshots folder` was added in B4). Also fixed: `StopUploads` now cancels the request in flight (15 s hold, stop lands in ≈ 0.1 s; was 15 s); `uploads` 8/8 (8/8 again in the 2026-12-05 run) |
| B1 | **Done, verified** (`e57aa6a7`; test audit in `a94b2981`) | quick task menu and after-capture window asked once per capture, choices apply to this run only, Cancel removes the task (as `$TS` `interactive.ts`); `cov_c_pipeline` 1/1, `interaction_dialogs` 3/3, `pipeline_dialogs` 10/10, `pipeline_windows` 3/3, `pipeline_capture_flags` 16/16 (same counts, all pass, in the 2026-12-05 run) |
| B4 | **Done, verified (commit `a94b2981`)** | was "Partial, NOT verified" on 2026-11-29. Finished: thumbnail click actions, DisableUpload gate, tray theme follow, `OpenScreenshotsFolder` job (it had no handler), popup widths made level. E2E at the commit: `main_window` 4/4, `shell_tray_menu` 9/9, `shell_main_window` 10/11 (the one failure was the toast-while-hidden bug, fixed in A4 fix 7; 11/11 in the 2026-12-05 run). Gates at the commit: fmt, both clippy builds, `ui-rule`, `comments`, `layers` exit 0 |
| B5 | **Done, verified (commit `a94b2981`)** | 49 E2E tests ported from the Electron history tests (`history_window` 9, `history_actions` 27, `history_image` 10, `history_append` 3); 7 bugs fixed test-first: a failed import was reported as success, Browse never answered, Remember search off kept the text, suggestions did not reopen, a dropdown in a dialog ignored the choice, scroll was kept on reopen, windows had no ids. `history_actions` 27/27 at the commit; all 53 tests of the 5 `history_*` suites pass in the 2026-12-05 run |
| B6 | **Done, verified (commit `a94b2981`)** | completion settings reach the toast and the sounds; ten `toast.*` control commands; DeleteFile asks first through the shell Yes/No box; toast buttons share the 320 px width; menus and submenus are capped at the window height and scroll; the recent-tasks list follows the RecentTasks settings and is stored through `recent.persist`; open-result-url, copy-image-dimensions and edit-image actions; ShowMostRecentTaskFirst. E2E at the commit: `task_toast_actions` 20/20, `task_actions` 10/10, `task_completion` 11/11 (same, all pass, in the 2026-12-05 run) |

Numbers after B1–B3 (before the B4 edits): `cargo test --workspace` 4,107 passed, 0 failed, 8 ignored; trace gaps unit
45, E2E 516 (was 523 after Stage A).

Numbers at `a94b2981` (B4–B6 done, 2026-12-04, from its commit message): `cargo test --workspace` 4,125 passed, 0 failed,
8 ignored; `trace` e2e 788 ids, 458 with gaps.

**Test rule from the owner (applies from B4 on):** a test exists to prove the feature works, not to raise a count.
Write the fewest tests that drive the real behaviour (E2E in the running app when the user can see it); unit tests only
for logic with real branches; no `$TS` port just to tick a report row; every new test must be shown to **fail when the
feature is broken** (bypass the implementation, run, see red, restore).

**Found while doing B1–B3, not fixed:**
- the video and GIF tool jobs ignore the job's file (`$TS` opens the window with it); trim-video / trim-gif task actions are still in `PENDING_ACTIONS`. Still open after B4–B6; belongs to Stage D
- DisableHotkeys is not saved to the settings, so it does not survive a restart
- `jobs.configure` never gets `defaultTaskSettings`: a job without task settings uses the schema defaults
- about 17 jobs have no E2E check (no effect in the Rust app, or no fake): listed in `E2E-REPORT.md` `w3-mac-jobs`
- `PinToScreenFromScreen` crashes the app now and then ("the user callback was never called"), also before these changes
- the `%i` file-name counter starts at 2 instead of 1 (`file_name_at` increments twice)
- the before-upload question uses `AwaitKind::AfterCapture`, so it would open the after-capture window instead of its own
- the after-capture window's Destinations tab lists no hosts (`list_destination_choices` has no caller). Still open after B4–B6; C1 needs it
- the quick task menu is a 320×460 window, not a popup at the cursor as S-SHELL-12 says (Stage F)

**Found while doing B4–B6** (from the `a94b2981` message; the A4 changes do not touch the first three):

- Still open: no test covers the start-up load of the recent-tasks list.
- Still open: the toast button labels were not seen on a real screenshot.
- Still open: Delete from a toast deletes the file for good (no Recycle Bin).
- Closed by A4: "a toast raised while the main window is hidden in the tray quits the app" (A4 fix 7, `shell_main_window` 11/11).
- Not reproduced after A4: "`shell_main_window` and `uploads` fail when run after other suites" (after A4 fix 6 they pass:
  11/11 and 8/8).

**Next, in order:**
1. ~~Check B4 before going on.~~ Done in `a94b2981`.
2. ~~Break-it audit of the B1–B3 tests.~~ Done in `a94b2981` (test audit).
3. ~~A4: fix the E2E failures.~~ Done except the 8 visual tests (see "Stage A4 result"); verify those on a display of at least 1200 px.
4. ~~B5 (history), then B6 (toasts, task actions).~~ Done in `a94b2981`.
5. Stage C (uploads). The owner decides when to start it.
6. Then D, E and F.

### Stage C · Uploads work like Electron

The two settings windows to build (layouts from `docs/design/screens/05-destinations-and-custom-uploaders.md`) and the
upload path with the prompts it can raise:

```
main nav "Destination settings…" ──► settings window, destination mode · S-DEST-01 · 1100×760        [C1]
┌ ShareX - Destination settings ────────────────────────────────────────────────────────────────────┐
│ Image uploaders    │ ┌ Account ─────────────────────────────────────────────────┐                 │
│   Imgur  ◄         │ │ Status: Not configured     [Open authorization page]     │   ─► OAuth [C3] │
│   Flickr           │ │ Authorization code: [______]  [Complete authorization]   │                 │
│   …                │ └──────────────────────────────────────────────────────────┘                 │
│ Text uploaders     │ ┌ Albums ───────────┐ ┌ Settings (UploadersConfig members) ───┐              │
│ File uploaders     │ │ Upload to album ▾ │ │ ☐ option  ☐ option  [text]  [combo ▾] │              │
│ URL shorteners     │ └───────────────────┘ └───────────────────────────────────────┘              │
│                    │                                                                              │
└───────────────────────────────────────────────────────────────────────────────────────────────────┘

main nav "Custom uploader settings…" ──► S-CU-01 · 1120×760                                         [C2]
┌ Uploader library · 12 uploaders      {} My host · i.example.com ─────────────────────────────────┐
│ [search uploaders     ]            │ Overview │ Request │ Body │ Response │ Test                 │
│ [+ New]  [Import…]                 │   section content       Test URL syntax overlay  [C2]       │
│ {} My host   i.example.com         │                                                             │
│ [copy] [up] [delete] [Export all…] │                                                             │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘

 task ──► upload engine ✓ ──► destination code ✓ (78) ──► needs an answer? ──► prompt window          [C4]
                                    │                      input · select · email · YouTube · server trust
                                    └──► proven against the mock upload host (E2E)                     [C5]
 debug log window: "Upload" button                                                                     [C6]
```

| Step | Do | Port from | Rust target | Reuse | Done when |
|---|---|---|---|---|---|
| C1 | Destination settings window: open the settings window in `destination-settings` mode at 1100×760 (min 880×620), as `$TS` does | `settings/destinations/{destination-settings,editors,service-cards}.tsx`, `uploader-config-service.ts`, `account-service.ts`; `apps/desktop/src/main/index.ts:175-182` | `features/domain/upload/src/ui/` (new: `window.rs`, `render.rs`) over the page specs in `upload/src/pages.rs`; a `DestinationSettings` kind or mode in `crates/shell/src/kinds.rs` | `settings_navigation`, the settings control renderer, **a new `ui-kit` `card_action` widget** (Electron `CardAction`) | the B-29 ignored cases pass |
| C2 | Custom uploader settings window at 1120×760 (min 900×620) with the key-value editor, variable field and the Test URL syntax overlay | `settings/custom-uploaders/{custom-uploader-settings,key-value-editor,variable-field}.tsx`, `custom-uploader-service.ts` | `features/domain/upload/src/ui/custom.rs` over `upload/src/custom.rs` | `list_box`, `text_area`, `autocomplete` | `$TS` `custom-uploader.test.ts` (16) ported and green |
| C3 | OAuth sign-in screen (loopback, PIN, paste code) | `features/oauth`, node `loopback-oauth-receiver.ts`, `destination-actions.ts` | `features/domain/upload/src/ui/oauth.rs`; platform `oauth` already native | `dialog`, `text_field` | sign-in E2E against the mock host |
| C4 | Implement `DialogHost` over the shell prompts; add the email and YouTube option windows and the server-trust prompt | `upload/option-windows.tsx`, `upload/server-trust-prompt.tsx`, `dialogs/*` | `apps/desktop/src/upload_host.rs` (impl `DialogHost`), `crates/shell/src/prompts_view.rs` | `dialog`, `select`, `text_field` | prompts open from a custom uploader, e-mail, YouTube and FTPS |
| C5 | Upload E2E against `SHAREX_E2E_UPLOAD_SERVER`: the 17 R7-16 files and the 60 B-33 cases | `$TS` `destinations` (18), `upload-entries` (13), `upload-entry-windows` (11), `destination-sharing` (8), `upload-after-flags` (8), … | `apps/desktop/tests/e2e/upload_*.rs`, `destinations*.rs` | `crates/e2e-client` | suites green; 78 destinations have a real E2E row |
| C6 | Debug log "Upload" (G8) | `app-windows/debug-log.tsx` | `apps/desktop/src/app_host.rs:134` → `upload` text upload | — | debug-log upload case green |

### Stage D · Recording, scrolling, video, tools

The windows exist; stage D proves them end to end and adds the native macOS services they depend on:

```
┌ Recording ────────────┐ ┌ Scrolling / auto ────┐ ┌ Video tools ────────────┐ ┌ Tool windows (32) ───┐
│ recorder bar+border ~ │ │ scrolling window   ~ │ │ converter · trimmer   ~ │ │ image ✓   data ✓     │
│ FFmpeg options      ~ │ │ auto capture       ~ │ │ thumbnailer · player  ~ │ │ screen ✓             │
│ E2E (7 files)   [D1]  │ │ E2E (13 files) [D3]  │ │ GIF maker · trimmer   ~ │ │ E2E (22 files) [D4]  │
│ hw → sw encoder [D2]  │ └──────────────────────┘ │ E2E (13 files)  [D3]    │ └──────────────────────┘
└───────────────────────┘                          └─────────────────────────┘
          │ needs                                           │ needs
          ▼                                                 ▼
┌ crates/platform/src/native/macos ────────────────────────────────────────────────────────────────────┐
│ camera · microphone · system audio  [D5]      OCR (Vision) · ML (Core ML / ONNX) · input hooks  [D5] │
└──────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

| Step | Do | Port from | Rust target | Done when |
|---|---|---|---|---|
| D1 | Recording E2E (R8-09: `recording-options` 17, `cov-c-ffmpeg-options` 11, `recording` 7, `ffmpeg-missing` 3, …) | `$TS` E2E files | `apps/desktop/tests/e2e/recording*.rs` | green with the screen-recording permission |
| D2 | Hardware encoder falls back to software (G12) | `recording-service.ts` retry | `features/domain/recording/src/ffmpeg/supervise.rs` (where the first-frame failure is detected) | the `recording-service` retry case |
| D3 | Scrolling, auto capture and video E2E (R8-10, 13 files) | `$TS` E2E files | `apps/desktop/tests/e2e/{scrolling,auto_capture,video}*.rs` | green |
| D4 | Tool windows E2E (R9-13, 22 files) | `$TS` E2E files | `apps/desktop/tests/e2e/tools*.rs` | green |
| D5 | macOS native OCR (Vision), ML (Core ML / ONNX), input hooks, media devices, system audio (G11) | node `onnx-ml-runtime.ts`, `media-device-sources.ts`, `system-audio-source.ts`; `spikes/rs6-ocr-ml` in git history | `crates/platform/src/native/macos/` | contract suites pass natively (`cargo test -p sx-platform --features native-tests`) |

### Stage E · Settings, integration, updates, CLI

The remaining pieces, spread over the app:

```
┌ Settings window ───────────────────────┐ ┌ Update ────────────────┐ ┌ macOS integration ───────────┐
│ colour text box → colour picker  [E1]  │ │ "Update available"     │ │ Finder "Upload with ShareX"  │
│ folder text box → [Browse…]      [E1]  │ │ window + updater  [E4] │ │ run at login · .sxcu files   │
│ task settings: toolbar, destinations,  │ └────────────────────────┘ │ browser extension host  [E5] │
│ image effects, OCR help editors  [E1]  │                            └──────────────────────────────┘
└────────────────────────────────────────┘
┌ Editor ───────────────────┐ ┌ Tool · print · toolbar windows ──────┐ ┌ Terminal ───────────────────────────┐
│ customised toolbar kept   │ │ one shared form kit (sx_shell::form) │ │ sharex-cli upload / ocr / qr / hash │
│ across restarts      [E3] │ │ instead of 5 copies           [E2]   │ │ … 14 verbs + desktop flags  [E6]    │
└───────────────────────────┘ └──────────────────────────────────────┘ └─────────────────────────────────────┘
 delayed hover hints on every icon button (ui-kit)                                               [E7]
```

| Step | Do | Port from | Rust target | Done when |
|---|---|---|---|---|
| E1 | Colour picker and folder Browse in application settings; the missing task-setting editors (toolbar, destinations, image effects, OCR help) (G10) | `settings/application/folder-editors.tsx`, `settings/task/editors.tsx` | `settings/src/ui/render.rs:144`, `workflows/src/ui/task_editors.rs:64` | no "not available yet" note on any page |
| E2 | One shared form kit: move `Look` and the helpers of the 5 local `widgets.rs`/`kit.rs` into one module (Electron `tools/kit`: `ToolRow`, `Seg`, `BrowseField`) | `tools/kit/tool-kit.tsx` | `crates/shell/src/form.rs` (`sx_shell::form`; shell already depends on `sx-kernel` for `I18n`, and 22 features use shell) | 5 local kits and 10 `Look` copies deleted, kittests green |
| E3 | Persist the customised editor toolbar (G9) | `editor/toolbar/toolbar-customization.tsx` | `editor/src/ui/window.rs:75` → settings | restart keeps it |
| E4 | Update available window + updater (G7) | `update/update-message-window.tsx`, `update-service.ts` | `features/domain/update/src/ui/` (new); platform `updater` | `update-flow` (8) green |
| E5 | Install the integration feature in the desktop app (G6) | `integration-service.ts`, `native-messaging-service.ts` | `apps/desktop/src/compose.rs` passes an `IntegrationService`; macOS login item, file types | `integration-cli`, `w3-int-integration` green |
| E6 | The 14 `$TS` CLI verbs and the remaining desktop flags | `apps/cli/src/commands/*.ts` | `apps/cli/src/lib.rs` | the 52 `apps/cli/test` cases ported and green |
| E7 | Delayed hover-hint overlay | `primitives/hover-hint.tsx` | `crates/ui-kit` | the deferred R5-05 cases |

### Stage F · Same layout as Electron

The same check repeated for every screen state that has an Electron baseline:

```
 Electron baseline (main @ 6f1119d1)    Rust screenshot, same state
┌ s-shell-01.dark.png ───────┐     ┌ target/run/s-shell-01.png ──┐     ┌ diff ──────────┐
│ ▒▒▒▒  ▒▒▒▒▒▒  ▒▒▒▒▒▒▒▒▒▒▒▒ │ ──► │ ▒▒▒▒  ▒▒▒▒▒▒  ▒▒▒▒▒▒▒▒▒▒▒   │ ──► │ ≤ 0.2 % pixels │
│ ▒▒                  ▒▒▒▒▒  │     │ ▒▒                  ▒▒▒▒    │     │ threshold 8    │
└────────────────────────────┘     └─────────────────────────────┘     └────────────────┘
                                                                        ├─ pass → regenerate the Rust baseline
                                                                        └─ fail → fix ui-kit first, then render_*  [F3]

 window size: spec 900×720, min width 760 ──► Rust kinds.rs 1000×700 ──► align, remember bounds   [F1]
 286 baselines (dark + light) across 111 screens                                                  [F2]
```

| Step | Do | Done when |
|---|---|---|
| F1 | Per-kind default and minimum sizes from §4.2 "Spec size"; settings modes (hotkeys 680×600, destinations 1100×760, custom uploaders 1120×760); remembered bounds | a size test per kind |
| F2 | For every screen state with a `$TS` baseline (286), screenshot the Rust screen and diff against `git show 6f1119d1:apps/desktop/e2e/visual/mac/<s-id>.<theme>.png` | ≤ 0.2 % different pixels at threshold 8 (OI-B3) |
| F3 | Fix differences in `ui-kit` first (shared look), then the screen's `render_*` | visual suites green; owner sign-off (R9-15) |

After stage F the app does on macOS what the Electron app does. Windows and Linux (lane D) and the release
(installers, signing, soak) follow in 05 phases 6 and 7.

## 8. Review 2026-12-13

Reviewed on `rust_migrate` @ `343dfe8b`, macOS. This section replaces the older status lines above; sections 1–6 still
describe 2026-11-29.

**Method.** Read the code, the git history and the agent branches, and compared the desktop wiring with `$TS`. Checked twice: the
second pass searched for hosts and hooks that do nothing and added R-12 to R-20; writing the task cards added R-21. Run today: `cargo test --workspace`
(558 test binaries, 4,529 passed, 0 failed, 8 ignored), `cargo xtask trace` (E2E and unit), `cargo xtask ui-rule` (ok, 261 files),
`cargo xtask comments` (ok). **Not run at that time:** any E2E suite, `cargo xtask parity`, the app itself (the E2E suites for R-12, R-13 and R-21 and a hand trial of `ToggleTrayMenu` were run later the same day, see 8.4 and R-21). After the three fixes: `cargo test --workspace` 562 test binaries, 4,550 passed, 0 failed, 8 ignored; fmt, clippy (also the e2e build), every checker, `trace`, `status`, `fixtures` and the I14 check pass. The full `cargo xtask ci` is **not** green yet: its E2E stage ran with the screen locked and 7 suites timed out (not a code result; re-run with the screen unlocked). "Done" below means the code and its
tests are merged and the workspace tests pass, not that the step was seen working in the running app today.

**Summary.**

- Stages A to C, D2, E1, E3, E6 (CLI verbs) and F0 are merged. D1, D3, D4, D5, E4, E5, F1, F2 and F3 are partial. E2 and E7 are
  not started. Windows, Linux and the release are not started.
- 17 of the 21 functional gaps are open (8.3); R-12, R-13 and R-21 were fixed later on 2026-12-13 (`ce21bbf5`, `91b50c6e`, `6d095053`), and R-11 was checked the same day and is not a gap. Most are missing connections in the desktop app (`apps/desktop/src`), not missing logic. The
  workspace tests pass in spite of them because they mostly check each feature alone.
- The gaps come from reading the code and comparing it with `$TS`. **NOT VERIFIED** in the running app: reproduce each one there
  (its failing test does that) before fixing it.

### 8.1 Status by step

| Step | State | What is left |
|---|---|---|
| A1–A4 | Done | 4 visual tests compare against Rust's own baselines (`s_cap_01`, `s_ed_07`, `s_pin_01`, `s_view_01`) |
| B1–B6 | Done as planned | gaps found since: R-04 (pipeline, B1), R-15 (history pictures, B5); R-12 (pipeline) and R-13 (menus) are fixed |
| C1–C6 | Done as planned (`3577ec26`, `8cf480ed`) | gap found since: R-18; live accounts (OI-C2) |
| D1 | Partial | `recording_bar`, `recording_setup` exist; `recording-options` (17), `cov-c-ffmpeg-options` (11), `ffmpeg-missing` (6) and others not fully ported |
| D2 | Done (`79abb6db`) | — |
| D3 | Partial | 6 video, 1 scrolling and 1 auto-capture case; the rest not ported |
| D4 | Partial | the windows are driven by `tools_*_windows` suites; most `$TS` tool files not ported |
| D5 | Merged 2026-12-13 (`e54c3191`), open points in 8.6 | OCR (`833be03d`), mouse hooks, media devices, system audio (ScreenCaptureKit) and the ONNX runtime (`ort`); ADR 0020 is still Proposed; a real model and the GPU path not tried |
| E1 | Done (`e7f89440`) | — |
| E2 | Not started | 5 local kits, 1,019 lines |
| E3 | Done (`c554a1b9`) | — |
| E4 | Partial (`0abf5fb8`) | window, feed rules, updater and automatic checks done; the `update-flow` behaviour is covered by feature and app tests (`features/domain/update/tests/update_flow.rs`, `apps/desktop/tests/update_*.rs`), not by E2E |
| E5 | Partial (`85c4fb42`) | login item and browser manifests installed; `integration-cli` (6) and `w3-int-integration` (7) not ported; Finder and file types not proven |
| E6 | Done for the CLI verbs (`dcf4b950`) | desktop flags, see R-05 and R-06 |
| E7 | Not started | egui `on_hover_text` only |
| F0 | Done (`ad99d927`) | — |
| F1 | Partial (`a2c68799`) | default and minimum sizes done; remembered bounds not wired (R-07) |
| F2 | Partial | 64 of 143 states can be captured, 79 cannot |
| F3 | Partial (`ffcf1c39`, `e54c3191`) | shared controls done; of the 5 red-test screens 2 match Electron (S-UPL-04, S-TOOL-28) and 3 do not (S-PIPE-01, S-PIPE-02, S-PIPE-03), see 8.6 |

Bugs BUG-01 to BUG-16 are fixed and merged. BUG-16 (the combiner window and the task menu share the saved options) was merged on
2026-12-13 as `6bbf25a6`; the real-app E2E case for it is still open (see 08, M-1).

### 8.2 Work on branches, not merged

| Branch | Content | Next |
|---|---|---|
| `worktree-agent-aa768dccea40a31f5` | D5: macOS mouse hooks, media device listing; red tests for system audio and ML | **Merged** 2026-12-13 through `impl/d5-r01-f3` (`e54c3191`); open points in 8.6 |
| `worktree-agent-a5b9668615e5c4b91` | F3: red layout tests for S-PIPE-01, S-PIPE-02, S-PIPE-03, S-UPL-04, S-TOOL-28 | **Merged** 2026-12-13 through `impl/d5-r01-f3` (`e54c3191`); 3 of the 5 screens still differ from Electron, see 8.6 |

### 8.3 Functional gaps found in the code

| Id | Gap | Where |
|---|---|---|
| R-01 | **Fixed 2026-12-13 (`79c83d52`, merged `e54c3191`)**: the remover runs on the platform ML runtime (`remove_process` 4 tests; a temporary test on the real ONNX Runtime 1.31.0 with the `tiny-mask` fixture gave alpha 0 and 255 on CPU, Auto and GPU). Not tried with a real model; the committed tests use `FakeMl`, see 8.6. Was: background removal always failed with "This build cannot run ONNX models yet." | `features/domain/tools-image/src/real.rs` |
| R-02 | **Fixed 2026-12-13 (`736312ed` hooks and media, `fe9c4d82` ML and system audio, merged `e54c3191`)**: mouse hooks, media devices, system audio and the ML runtime are native on macOS (`native_macos_ml` 8, `native_macos_system_audio` 6, `native_macos_hooks` 4, `native_macos_media` 6 pass; a 440 Hz tone played on the Mac came through the capture at 0.125 amplitude, silence before and after). Needs `ORT_DYLIB_PATH` and the Screen Recording grant. Was: all answered `Unsupported` | `crates/platform/src/native/platform.rs` |
| R-03 | OCR, QR and Analyze image cannot pick a screen region (`NoRegion`), so their region jobs do nothing | `apps/desktop/src/compose.rs:333`, `:342`, `image_tools_host.rs:110` |
| R-04 | The after-capture window always gets an empty destination list, so its Destinations tab offers nothing (the before-upload window does get its list) | `features/domain/tasks/src/pipeline/interactive_steps.rs:224` |
| R-05 | `-AutoClose` is parsed, nothing acts on it | `libs/cli-args/src/intents.rs:33` |
| R-06 | `PersonalPath.cfg`, the `PersonalPath` policy and the `Portable` file are not read at start-up, so a folder changed in the settings (which writes `PersonalPath.cfg`) has no effect | `apps/desktop/src/config.rs:32` |
| R-07 | Window bounds are not remembered: `remember_bounds`, `export_bounds` and `import_bounds` have no caller in the app, so the two "remember main window" settings do nothing | `crates/shell/src/viewports.rs:140` |
| R-08 | Recording the active window (video and GIF) gets no window area, so it ends as cancelled and records nothing | `apps/desktop/src/recorder_host.rs:69` |
| R-09 | The after-capture window is never asked for a finished recording (`$TS` asks when `ShowAfterCaptureWindow` is on) | `features/domain/recording/src/hub.rs:223` |
| R-10 | The video converter, video trimmer and GIF trimmer jobs open the window without the job's file (the task menu actions do load it) | `features/domain/tools-video/src/trimmer/mod.rs:161` |
| R-11 | **Not a gap, verified 2026-12-13** by a scratch import and again by an independent `.resx` parse: a full `i18n-import` into a scratch copy of the tree loses or changes 0 of the 1,443 `taskMenu-*` lines in 28 languages (every one maps by its English text), and the 41 missing pairs all equal English in the original. **Holds only while** each of the 53 English texts equals an original string: changing `Open` to `Open this item` made the import drop its 28 translations, and `cargo xtask i18n` and `cargo xtask ci` did not notice (`i18n-import --check` is not in ci); read the removed lines of every import diff. Claimed: `i18n-import` does not know the `taskMenu-*` names, so the next import undoes A4 fix 12 | `xtask/src/i18n_import.rs` |
| R-12 | **Fixed 2026-12-13 (`91b50c6e`)**: the desktop hooks now run OCR, Analyze image and Scan QR code (`wiring_after_capture_tools`, 6 tests). Was: the after-capture tasks Analyze image, Scan QR code and Recognize text (OCR) are skipped: the desktop hooks implement only effects, pin, print and actions | `apps/desktop/src/image_host.rs:122`, defaults in `features/domain/tasks/src/pipeline/store.rs:28` |
| R-13 | **Fixed 2026-12-13 (`ce21bbf5`)**: the three entries open their windows (`menu_entries` unit tests; E2E `shell_tray_menu` 2 cases pass on macOS). Was: the Tools entries Animated GIF maker and Video player and the tray entry Actions toolbar do nothing | `features/domain/main-window/src/ui/events.rs:297`, `:302` |
| R-14 | The video trimmer, GIF trimmer and GIF maker draw no preview picture; the video player has no sound | headers of `features/domain/tools-video/src/ui/{trimmer,gif_trimmer,gif_maker,player}.rs` |
| R-15 | History and Image history show an icon where `$TS` shows the picture | `features/domain/history/src/ui/render.rs:693`, `:882` |
| R-16 | Options are lost at exit, `$TS` saves them: OCR, background remover, Analyze image, recent colours, video thumbnailer | `tools-data/src/ocr/real.rs:275`, `tools-image/src/real.rs:92`, `:171`, `tools-screen/src/real.rs:205`, `apps/desktop/src/video_host.rs:490` |
| R-17 | Settings export and import with a password (secrets) are refused: no cipher | `apps/desktop/src/compose.rs:227` |
| R-18 | An upload to a destination that is not set up fails without opening its settings page | `features/domain/tasks/src/pipeline/upload/mod.rs:152` (no desktop override) |
| R-19 | The macOS application menu and Dock menu are built but never installed (S-NEW-05) | `features/domain/tray/src/app_menu.rs:35`, `dock.rs:29` |
| R-20 | Messages of silent OCR, the data tools and the screen colour picker are dropped, `$TS` shows a toast | `apps/desktop/src/compose.rs:335`, `:344`, `:354` |
| R-21 | **Fixed 2026-12-13 (`6d095053`)**: the three jobs reach the app (`wiring_shell_jobs`, `app_shell_jobs`; E2E `w3_mac_jobs` and `recording_bar` pass on macOS; `ToggleTrayMenu` tried by hand on macOS: the real menu pops up from a second launch, with the window shown or hidden). **Open edge:** a `-ToggleTrayMenu` in the app's own start-up command line shows no menu (the job runs on the first frame, before the icon can show one); one second launch at about 20 s also showed none and did not repeat in 3 tries. Was: the jobs `OpenMainWindow`, `ToggleTrayMenu` and `ExitShareX` do nothing (no subscriber), and Exit never asks while a recording runs | `features/domain/jobs/src/state.rs:137`; `NOT_PORTED` list in `apps/desktop/tests/e2e/w3_mac_jobs.rs` |

Closed since the "Found while doing B1–B3" list: DisableHotkeys is saved, `%i` starts at 1, `jobs.configure` gets the default
task settings, the before-upload question has its own `AwaitKind`, and `trim-video` / `trim-gif` run from the task menu.
Not re-checked: the `PinToScreenFromScreen` crash.

### 8.4 Test and layout numbers

| Measure | 2026-12-13 | Before |
|---|---|---|
| `trace --side e2e`: ids with gaps (of 788) | 284 (76 of them miss only the visual test) | 458 (2026-12-04) |
| `trace` unit: ids with gaps | 37 | 45 |
| `$TS` E2E files with no same-named Rust suite (of 182) | 68, some partly ported under another name | — |
| Last full E2E run | 747 results, 4 visual failures (2026-12-11) | 549 results |
| E2E run of 3 suites for R-12, R-13 and R-21 (`w3_mac_jobs`, `recording_bar`, `shell_tray_menu`) | 87 results, 0 failed, 0 ignored (macOS, 2026-12-13) | — |
| Layout states that pass | 0 of 64 captured, measured 2026-12-12 **before** the F1 and F3 merges | — |

Some `#[ignore]` reasons are out of date (editor and effects upload, perform actions, thumbnail click, print window, toolbar
entry point, region overlay). Those cases can now be written or enabled.

### 8.5 Next, in order

How to do, test and accept each task: [08-task-cards.md](08-task-cards.md).

1. D5, R-01, R-02 and the first F3 layouts are merged (2026-12-13). Close the follow-up points in 8.6 first: they
   decide whether `cargo xtask ci` is green again.
2. R-12, R-13 and R-21 are fixed (see 8.3; done 2026-12-13). Next: R-03 to R-10 and R-14 to R-20, each with a
   test that fails first. R-11 is not a gap: `cargo xtask i18n-import` may run (see 8.3).
3. Enable the `#[ignore]`d cases whose reason is gone.
4. Re-run `cargo xtask e2e --suite layout_parity` and `cargo xtask parity` for a fresh baseline; write the 79 missing
   openers (F2); fix the screens (F3), starting with S-PIPE-01, S-PIPE-02 and S-PIPE-03 (8.6, point 1). Owner signs the sheet.
   Stage F comes before the Stage D tests (owner decision 2026-12-11).
5. Port the E2E groups: recording (D1), scrolling, auto capture and video (D3), tools (D4), watch folders, then
   `update-flow` and integration (E4, E5).
6. E2 (one form kit) and E7 (hover hints).
7. Windows and Linux, then the release (05, phases 6 and 7).

**Needed from the owner:** upload test accounts (OI-C2), a Windows machine with ShareX 21 (OI-D2), the Linux distribution
and desktop (OI-D3).

### 8.6 Follow-up after the D5, R-01 and F3 merge (2026-12-13, macOS arm64)

`impl/d5-r01-f3` was merged into `rust_migrate` as `e54c3191` and the merged workspace type-checks (`cargo check --workspace
--all-targets`, 0 errors, 0 warnings). It was verified before the merge by running things, not by reading: the numbers are in
8.3 (R-01, R-02) and below. **`cargo xtask ci` was not green at the merge** (FU-3), and F3 is not finished (FU-1). Close these first.

| Id | Open point | What was seen | Do next |
|---|---|---|---|
| FU-1 | **F3 against Electron: FAIL for 3 of 5 screens.** S-PIPE-01, S-PIPE-02 and S-PIPE-03 do not match the Electron pictures; S-UPL-04 and S-TOOL-28 do | `cargo xtask parity` on the 5 states, 10 pictures: 4 "size ok, layout ok", 6 "size ok, layout differs". Boundary precision / recall (dark; light is within 0.01): S-PIPE-01 0.38 / 0.37 (265 differences), S-PIPE-02 0.39 / 0.38 (199), S-PIPE-03 0.51 / 0.52 (130), S-UPL-04 0.95 / 0.95 (0), S-TOOL-28 0.96 / 0.94 (0). The 14 + 5 coordinate tests of F3 are green: they measure the frame, badge and control positions, so they did not see the four defects below | Fix the four defects below, re-run the capture and `cargo xtask parity`, then ask the owner to sign S-PIPE-01/02/03 |
| FU-1a | The preview picture sits at the top left of its frame; Electron centres it | `render.rs:209` adds `egui::Image::new(..).max_size(..)` into a top-left layout; the design CSS is `.preview { display: grid; place-items: center }` (`sharex-design.html:465`) | Centre the picture. First add a test that pins where the picture is inside the preview (no F3 test does) |
| FU-1b | The selected radio in S-PIPE-02 shows a ring and no visible dot | `get_radio_look` (`look.rs:389`) gives the dot `theme.accent.foreground`; the kit CSS paints it in the accent colour (`.radio.on .box::after`, `sharex-design.html:331`). The kit code is older than F3, but F3 puts it on a new screen | Fix in `ui-kit` first (shared look), then check every radio screen |
| FU-1c | S-PIPE-03 rows 5 to 7 ("Linked Thumbnail for Forums / as HTML / for Wiki") run into the value column; Electron wraps the name onto two lines | seen in `target/parity/rust/s-pipe-03.dark.png` against `s-pipe-03.dark.png` of `$TS` | Wrap the name column in `after_upload.rs` |
| FU-1d | Smaller differences, S-PIPE-02 and S-PIPE-03: the file name and destination in the Before upload subtitle are not bold; the format badges are filled where Electron outlines them; the Upload button shows a focus ring. S-PIPE-01 list texts differ ("Annotate image" against "Open in image editor", "Show in file manager" against "Show file in explorer"); not investigated, they may be the intended macOS wording | same pictures | Check each against `$TS` and the design, then fix or label as a deliberate difference |
| FU-2 | The E2E test `the_highlighter_window_opens_and_reports_a_refused_start` (`apps/desktop/tests/e2e/tools_screen_windows.rs:291`) now fails: it expects the refusal "macOS has no global mouse hook". D5 added a real hook, and in the running app Start turns into "Stop highlighting" with no `mh-error` | passes on `d745293f` (5 of 5), fails on the merged branch (4 of 5); the result depends on whether the machine has the Input Monitoring grant (`native_macos_hooks` handles both cases) | Rewrite the case from the spec: with the grant, Start works and Stop returns; without it, the refusal says `Permission`. Never change the expected value only to pass |
| FU-3 | `cargo xtask ci` ends with exit 1 on 8 E2E suites. The other steps pass: fmt, clippy `-D warnings`, layers, boundaries, contracts, duplicates, comments, ui-rule, i18n, `cargo deny` (bans, licenses, sources) | **Caused by D5:** `tools_screen_windows` (FU-2). **Same failure on `d745293f` without this change:** `main_window` double click (1), `ocr_packs` (5), `visual_capture` `s_cap_01` (1). **Listed as known display failures, not re-run on base:** `visual_editor` (8). **Failed in the full run, pass alone:** `cov_d_pin_options` (1 of 1), `history_image` (10 of 10), `image_effects_operations` (5 of 5); the data volume was nearly full during that run | Fix FU-2; re-run the three flaky suites in a full `cargo xtask e2e` with free disk; find why `main_window`, `ocr_packs` and `s_cap_01` fail on `d745293f` (not caused by D5, R-01 or F3) |
| FU-4 | Not verified: a real background-removal model (only the 139-byte `tiny-mask` fixture ran); whether an explicit GPU request really runs on the GPU or falls back to the CPU inside CoreML (it reported "GPU"); `cargo test --workspace` (not part of `xtask ci`, and the disk was full) | the temporary real-runtime R-01 test was deleted; the committed R-01 tests use `FakeMl` | Commit a real-runtime R-01 test with the `tiny-mask` fixture (skips with a message when `ORT_DYLIB_PATH` is unset). Run a real model by hand and time CPU against GPU. Run `cargo test --workspace` |
| FU-5 | ADR 0020 (`ort` with `load-dynamic` and CoreML, ScreenCaptureKit crates) is still **Proposed**; the dependencies are listed in `docs/dependencies.md` | `cargo deny` passes | Owner accepts or rejects. The release build must ship or find `libonnxruntime.dylib` and set `ORT_DYLIB_PATH` (card REL) |
| FU-6 | `apps/desktop/tests/e2e/E2E-REPORT.md` was not updated for this work (CLAUDE.md rule 10). `cargo xtask ci` rewrote it with 15 rows `pass` to `fail`; that output was not kept because 3 suites of it are flaky (FU-3) and it was made on a nearly full disk | the raw run is not in the repo | After FU-2 and FU-3, run `cargo xtask e2e` once with free disk and commit the report it writes |
| FU-7 | The volume holding the repo (`/Users/tam/data`, 93 GiB) was at 99% during the verification; builds failed with "No space left on device" until space was freed | `target/` of the main checkout is 31 GB, of the merged branch's worktree 19 GB | Free space (`cargo clean` or `target/debug/incremental`, which is regenerable) before the next full run, and remove the worktree `.claude/worktrees/impl-d5-r01-f3` and its branch when no longer needed |

To reproduce FU-1: `cargo test --profile e2e -p sharex-desktop --features e2e --test layout_parity -- s_pipe_01 s_pipe_02
s_pipe_03 s_upl_04 s_tool_28 --test-threads=1`, then `cargo xtask parity --ids s-pipe-01,s-pipe-02,s-pipe-03,s-upl-04,s-tool-28`.
