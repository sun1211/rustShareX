# 02 · Functionality

Back to [README](README.md). Measured on `rust_migrate` @ `7f71eb2b`, 2026-11-29. Ids and titles come from
`docs/review/sharex-functionality-inventory.md` (F), `docs/flow/*.md` (FS).

## 1. Confirmed gaps (checked in today's code)

These are things a user of the Electron app can do that the Rust app cannot. Each was read in the code.

| # | Gap | Effect for the user | Evidence |
|---|---|---|---|
| G1 | **No destination settings window and no custom uploader settings window** | cannot set up any upload service or custom uploader from the app | only `features/domain/upload/src/pages.rs` (page models); E2E ignored as "not built: B-29" |
| G2 | **No OAuth authorization screen** | cannot sign in to Imgur, Dropbox, Google Drive, OneDrive, Box, Flickr… | flows in `upload/src/providers.rs`; no UI anywhere |
| G3 | **Upload prompts have no window**: nothing implements `DialogHost` | email upload, YouTube options, FTPS/SFTP trust prompt and custom uploader `{input}`/`{select}` cannot be answered; the engine treats them as "unavailable" | `upload/src/prompts.rs:20`, `upload/src/engine.rs:5-6` |
| G4 | **5 jobs have no handler** | the hotkeys VideoConverter, VideoTrimmer, VideoThumbnailer, AnimatedGifTrimmer and DisableHotkeys do nothing (the video windows exist but these jobs do not open them) | `features/catalog/src/pending.rs` |
| G5 | **Platform capabilities never reach the jobs feature** (`jobs.configure` is never sent) | jobs the OS cannot run are not greyed out or refused the way `$TS` does | `apps/desktop/src/compose.rs:88` builds the table; no caller sends it; `apps/desktop/tests/e2e/jobs.rs:6` ignored for this |
| G6 | **OS integration is not installed in the desktop app** | no Explorer/Finder "Upload with ShareX", no "Run at startup", no `.sxcu`/`.sxie` file association, no browser extension host | `features/catalog/src/lib.rs:117` takes `Option<IntegrationService>`; `apps/desktop/src/compose.rs` passes none; platform `integration` is `Unsupported` |
| G7 | **No update check UI and no updater** | no "Update available" window; platform updater `Unsupported` | `features/domain/update/src` has no `ui`; `crates/platform/src/native/platform.rs:95` |
| G8 | "Upload" in the debug log window does nothing | | `apps/desktop/src/app_host.rs:134` `fn upload_log(&self, _text: &str) {}` |
| G9 | Customised editor toolbar is not saved | the toolbar resets on the next start | `features/domain/editor/src/ui/window.rs:75` keeps it in memory only |
| G10 | Settings controls are placeholders (see 01-screens §5) | no colour picker, no folder Browse, several task-setting editors "not available yet" | `features/core/settings/src/ui/render.rs:144-172`, `features/domain/workflows/src/ui/task_editors.rs:64` |
| G11 | macOS services still `Unsupported`: input hooks, OCR, ML, media devices, system audio | mouse-click-driven features, OCR, background removal, camera/mic and system-audio recording do not work natively | `crates/platform/src/native/platform.rs:95` |
| G13 | **"Show quick task menu" and "Show after capture window" never appear after a capture** | the two after-capture options do nothing; the windows exist (`features/domain/tasks/src/ui/window.rs:39-40`) but the pipeline never raises `AwaitKind::QuickTask`, and `AwaitKind::AfterCapture` only for the before-upload choice | the interactive steps in `libs/pipeline-plan/src/interactive.rs` (`apply_quick_task` …) have no caller in `features/` or `apps/`; 11 E2E cases ignored as "the pipeline does not ask the after-capture question yet" |
| G12 | Recorder: no hardware-encoder retry | a failing hardware encoder is not retried with software as `$TS` does | no match for a retry in `features/domain/recording/src` |

Gaps that older handoffs list but that are **fixed now** (do not plan them again): recorder host wiring
(`features/catalog/src/lib.rs:215`), remote storage FTP/S3 sessions (`apps/desktop/src/remote_host.rs:110`, `:210`),
recorder countdown, two-pass progress and first-frame deadline (`features/domain/recording/src`), last region
(`capture.last_region`).

## 2. Functions by area (468 F-ids)

"Unit-tagged" means a unit or kittest carries the id; it does not prove the function works in the app. "Real E2E"
means an E2E test that runs drives it in the real binary.

| § | Area | F ids | Unit-tagged | Real E2E | E2E stub only | No E2E at all |
|---|---|---|---|---|---|---|
| 1 | App lifecycle, system policies, logging | 22 | 15 | 7 | 14 | 1 |
| 2 | Settings and data files | 20 | 20 | 8 | 8 | 4 |
| 3 | Workflows and hotkeys | 14 | 14 | 6 | 7 | 1 |
| 5 | Capture | 20 | 19 | 5 | 0 | 15 |
| 6 | Region capture overlay | 22 | 22 | 20 | 1 | 1 |
| 7 | After-capture pipeline (image tasks) | 32 | 32 | 19 | 12 | 1 |
| 8 | Upload and after-upload | 39 | 34 | 10 | 6 | 23 |
| 9 | Destinations (78) | 78 | 78 | 0 | 6 | 72 |
| 10 | Custom uploaders and OAuth | 20 | 20 | 0 | 1 | 19 |
| 11 | Task queue, notifications, task actions | 30 | 30 | 4 | 26 | 0 |
| 12 | History | 12 | 12 | 2 | 0 | 10 |
| 13 | Screen recording | 25 | 24 | 5 | 1 | 19 |
| 14 | Scrolling capture, auto capture, watch folders | 14 | 14 | 3 | 0 | 11 |
| 15 | Image editor | 30 | 30 | 30 | 0 | 0 |
| 16 | Image effects, beautifier, pin to screen, image viewer | 13 | 13 | 13 | 0 | 0 |
| 17 | Tools (32) | 32 | 32 | 25 | 0 | 7 |
| 18 | Integration | 13 | 11 | 1 | 3 | 9 |
| 19 | Main window, tray, toolbars | 21 | 21 | 15 | 4 | 2 |
| 20 | Localization, theme, updates | 11 | 11 | 1 | 2 | 8 |
| | **Total** | **468** | **452** | **174** | **91** | **203** |

Reading the table: the editor, effects, pin, viewer, region overlay and tools are in good shape. **Upload,
destinations, custom uploaders, history, recording, scrolling/auto-capture/watch folders, integration and updates are
the areas that are not proven in the app.** The task queue (§11) has 26 functions covered only by E2E stubs.

## 3. Jobs (81)

76 of 81 jobs have a handler. The 5 without one are G4. `jobs.status` reports them as "not yet ported"
(`features/catalog/src/pending.rs`).

## 4. Destinations (78)

All 78 destination keys of the inventory (`image:Imgur` … ) exist in `libs/uploaders/src/destinations/`
(image 6, text 11, files 12, cloud 9, services 6 modules; checked key by key). What is left for each of them:

1. The settings page in the destination settings window (G1) and its sign-in (G2).
2. An E2E case against the mock upload host (`SHAREX_E2E_UPLOAD_SERVER`): **0 of 78 today**; the `$TS` files
   `destinations.test.ts` (18), `destination-sharing` (8) and the six `destination-*-hosts` files have no Rust port.
3. A live check with real accounts (open issue OI-C2: no test accounts yet).

## 5. Flow scenarios (205 FS-ids)

| Flow file | Scenarios | Unit-tagged | Real E2E | E2E stub only | No test at all |
|---|---|---|---|---|---|
| `01-app-lifecycle.md` | 13 | 5 | 4 | 6 | 8 |
| `02-settings-lifecycle.md` | 14 | 14 | 7 | 7 | 0 |
| `03-hotkeys-and-workflows.md` | 10 | 10 | 4 | 6 | 0 |
| `04-job-dispatch.md` | 3 | 3 | 0 | 3 | 0 |
| `05-capture.md` | 14 | 7 | 8 | 1 | 4 |
| `06-image-task-pipeline.md` | 11 | 11 | 6 | 5 | 0 |
| `07-task-queue-and-completion.md` | 10 | 10 | 1 | 8 | 0 |
| `08-upload.md` | 12 | 7 | 1 | 6 | 5 |
| `09-custom-uploader.md` | 13 | 10 | 0 | 0 | 3 |
| `10-destinations-and-oauth.md` | 12 | 11 | 0 | 1 | 1 |
| `11-screen-recording.md` | 12 | 9 | 2 | 0 | 2 |
| `12-scrolling-and-auto-capture.md` | 5 | 2 | 0 | 0 | 3 |
| `13-watch-folders.md` | 7 | 3 | 0 | 0 | 4 |
| `14-editor-and-image-flows.md` | 14 | 14 | 13 | 1 | 0 |
| `15-tools-flows.md` | 14 | 13 | 8 | 0 | 0 |
| `16-notifications-and-task-actions.md` | 7 | 7 | 0 | 7 | 0 |
| `17-history.md` | 10 | 10 | 0 | 0 | 0 |
| `18-cli-native-messaging-integration.md` | 12 | 8 | 1 | 3 | 4 |
| `19-main-window-and-tray.md` | 12 | 12 | 1 | 11 | 0 |

The flows with no real E2E at all: job dispatch (04), custom uploaders (09), destinations and OAuth (10),
scrolling and auto capture (12), watch folders (13), notifications and task actions (16), history (17).

## 6. Every function without a real E2E test

Grouped by inventory section. "Unit-tagged = yes" means the logic has a test, so the remaining work is usually the
wiring and the E2E case; "—" means neither exists.

### §1 App lifecycle, system policies, logging — 15 of 22 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-APP-03 | Forwarded args wait for readiness (5 s timeout) and pause during settings reload | — | stub only |
| F-APP-04 | Re-launch with no args re-shows tray icon and activates main window | — | stub only |
| F-APP-05 | Personal folder: sandbox / portable flag / `Portable` file / policy / `PersonalPath.cfg` / Documents | yes | stub only |
| F-APP-06 | `PersonalPath.cfg` migration from LocalAppData; edit from settings | yes | stub only |
| F-APP-08 | System policies: DisableUpdateCheck, DisableUpload, DisableLogging, PersonalPath | yes | stub only |
| F-APP-10 | Hidden hotkey host + tray created before main window | — | stub only |
| F-APP-11 | Show main window unless silent + tray (never invisible without tray) | — | stub only |
| F-APP-13 | Actions toolbar at startup | yes | stub only |
| F-APP-14 | Apply runtime settings (proxy, clipboard options, EXIF rotate, browser path, dev mode, tray, updates) | yes | stub only |
| F-APP-15 | Exit: stop tasks, close windows, save settings synchronously, close history | — | stub only |
| F-APP-16 | Exit while recording → ask to abort, do not exit | yes | — |
| F-APP-17 | `-AutoClose` exits when queue idle | yes | stub only |
| F-APP-18 | OS session end: register restart `-silent`, run close sequence | — | stub only |
| F-APP-20 | Main window close hides to tray, first-time balloon | yes | stub only |
| F-APP-22 | Settings save failure toast with antivirus/Controlled Folder Access hint | yes | stub only |

### §2 Settings and data files — 12 of 20 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-SET-02 | `HotkeysConfig.json` workflows | yes | stub only |
| F-SET-03 | `UploadersConfig.json` (+ machine-specific `UploadersConfig-<machine>.json` copy-on-first-use) | yes | stub only |
| F-SET-04 | Custom folders for uploaders/hotkeys config (`CustomUploadersConfigPath`, `CustomHotkeysConfigPath`) | yes | stub only |
| F-SET-05 | Background loading of uploaders/hotkeys config with wait handles | yes | — |
| F-SET-07 | Tolerant deserialization (bad enum value → default per property) | yes | — |
| F-SET-09 | Upgrade migrations (14.1.2, 15.0.1, 16.0.2) and policy-based stripping of upload | yes | stub only |
| F-SET-10 | Atomic save via temp + JSON verify + replace with per-save backup | yes | stub only |
| F-SET-11 | Weekly backups `Backup/<name>-yyyy-Www.json` | yes | stub only |
| F-SET-12 | HotkeysConfig cleanup (store only overridden sections) | yes | — |
| F-SET-17 | Startup cleanup: temp folder, backups and logs keep-count | yes | stub only |
| F-SET-18 | `History.json` → `History.db` migration | yes | — |
| F-SET-19 | DPAPI-encrypted secret fields | yes | stub only |

### §3 Workflows and hotkeys — 8 of 14 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-HK-02 | Effective ("safe") task settings per section `UseDefault*` | yes | stub only |
| F-HK-03 | Register all hotkeys; status Registered / Failed / NotConfigured | yes | stub only |
| F-HK-04 | Failed hotkeys message (suppressed by `-NoHotkeys`) | yes | stub only |
| F-HK-05 | Disable/enable all hotkeys (keeps the DisableHotkeys workflow) + toast | yes | stub only |
| F-HK-06 | Ignore hotkeys while active window is fullscreen | yes | stub only |
| F-HK-12 | Run workflow from CLI `-workflow` | yes | stub only |
| F-HK-13 | Use workflow settings for CLI uploads `-task <workflow description>` (exact, case-sensitive; bare paths/URLs only) | yes | stub only |
| F-HK-14 | Workflows can own watch folders | yes | — |

### §5 Capture — 15 of 20 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-CAP-04 | Hide main window during capture from main window menus | yes | — |
| F-CAP-05 | Capture sound | yes | — |
| F-CAP-07 | Monitor by index (menu) | yes | — |
| F-CAP-08 | Active monitor | yes | — |
| F-CAP-09 | Window from list (restore/activate) | yes | — |
| F-CAP-10 | Active window | yes | — |
| F-CAP-11 | Custom window by title | yes | — |
| F-CAP-12 | Custom region rectangle | yes | — |
| F-CAP-14 | Show cursor in capture | yes | — |
| F-CAP-15 | Client-area window capture | yes | — |
| F-CAP-16 | Transparent window capture (white/black alpha reconstruction) + shadow | yes | — |
| F-CAP-17 | Auto-hide taskbar when it intersects the window | yes | — |
| F-CAP-18 | HDR → SDR color correction | — | — |
| F-CAP-19 | Metadata: window title, process name (name patterns, tags) | yes | — |
| F-CAP-20 | `ImageEffectOnlyRegionCapture`, skip annotate after overlay annotation | yes | — |

### §6 Region capture overlay — 2 of 22 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-RGN-02 | Cursor layer when ShowCursor | yes | stub only |
| F-RGN-22 | Overlay reused for OCR / QR / analyze / pin / recorder / scrolling selection | yes | — |

### §7 After-capture pipeline (image tasks) — 13 of 32 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-PIPE-02 | After-capture window (preview, file name, tasks, destination, Continue / Copy / Cancel) | yes | stub only |
| F-PIPE-05 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, AnnotateImage, CopyImageToC | yes | stub only |
| F-PIPE-11 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, AnnotateImage, CopyImageToC | yes | — |
| F-PIPE-13 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, AnnotateImage, CopyImageToC | yes | stub only |
| F-PIPE-15 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, AnnotateImage, CopyImageToC | yes | stub only |
| F-PIPE-20 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, AnnotateImage, CopyImageToC | yes | stub only |
| F-PIPE-21 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, AnnotateImage, CopyImageToC | yes | stub only |
| F-PIPE-22 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, AnnotateImage, CopyImageToC | yes | stub only |
| F-PIPE-23 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, AnnotateImage, CopyImageToC | yes | stub only |
| F-PIPE-24 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, AnnotateImage, CopyImageToC | yes | stub only |
| F-PIPE-25 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, AnnotateImage, CopyImageToC | yes | stub only |
| F-PIPE-31 | Name pattern with persisted auto-increment, max lengths, time zone, window pattern | yes | stub only |
| F-PIPE-32 | Persist-before-risk (new) and DeleteFile-after-success (deviation) | yes | stub only |

### §8 Upload and after-upload — 29 of 39 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-UP-04 | Data type by extension lists | yes | — |
| F-UP-05 | File name pattern for uploads (`FileUploadUseNamePattern`) | yes | — |
| F-UP-06 | Process images during file upload (full pipeline) | yes | stub only |
| F-UP-08 | Process images during clipboard upload switch | — | stub only |
| F-UP-09 | Clipboard URL → upload contents / shorten / share | — | — |
| F-UP-12 | Custom text wrapper (`TextCustom`, HTML-encode input) | yes | — |
| F-UP-14 | Save text task as file | yes | — |
| F-UP-16 | Download task: server file name, file-exists rule | yes | — |
| F-UP-18 | Share URL task (silent completion) | yes | — |
| F-UP-19 | Drag-and-drop on main window (files, image, text) | yes | stub only |
| F-UP-20 | Large file warning (MB/MiB, don't show again) | yes | stub only |
| F-UP-21 | Before-upload window (valid destinations for the data type) | yes | stub only |
| F-UP-22 | Uploader filters by extension | yes | — |
| F-UP-23 | Destination by data type incl. "File uploader" redirect | yes | — |
| F-UP-24 | Invalid config → error + open destination settings at that service | — | — |
| F-UP-25 | FTP / custom uploader index overrides | — | — |
| F-UP-26 | Buffer size (`BufferSizePower`), progress | yes | — |
| F-UP-27 | Early URL copy (S3, Azure, GCS, FTP, SFTP) and clear on failure | yes | — |
| F-UP-28 | Remove bidi characters; replace problematic characters | — | — |
| F-UP-29 | Retry `MaxUploadFailRetry` with 1 s pause | yes | — |
| F-UP-30 | Auto-clear clipboard before upload jobs | yes | — |
| F-UP-32 | After-upload flags: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode | yes | — |
| F-UP-33 | After-upload flags: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode | yes | — |
| F-UP-34 | After-upload flags: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode | yes | — |
| F-UP-35 | After-upload flags: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode | yes | — |
| F-UP-36 | After-upload flags: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode | yes | — |
| F-UP-37 | URL regex replace; force HTTPS; auto-shorten by length | yes | — |
| F-UP-38 | Clipboard / open-URL / toast content formats with upload-info tokens | yes | — |
| F-UP-39 | Upload disabled (setting or policy) messages | yes | stub only |

### §9 Destinations (78) — 78 of 78 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-DST-001 | Image | yes | — |
| F-DST-002 | Image | yes | stub only |
| F-DST-003 | Image | yes | — |
| F-DST-004 | Image | yes | — |
| F-DST-005 | Image | yes | — |
| F-DST-006 | Image | yes | — |
| F-DST-007 | Image | yes | — |
| F-DST-008 | Image | yes | — |
| F-DST-009 | Text | yes | stub only |
| F-DST-010 | Text | yes | — |
| F-DST-011 | Text | yes | — |
| F-DST-012 | Text | yes | — |
| F-DST-013 | Text | yes | — |
| F-DST-014 | Text | yes | — |
| F-DST-015 | Text | yes | — |
| F-DST-016 | Text | yes | — |
| F-DST-017 | Text | yes | — |
| F-DST-018 | Text | yes | — |
| F-DST-019 | Text | yes | — |
| F-DST-020 | Text | yes | stub only |
| F-DST-021 | File | yes | — |
| F-DST-022 | File | yes | stub only |
| F-DST-023 | File | yes | — |
| F-DST-024 | File | yes | — |
| F-DST-025 | File | yes | — |
| F-DST-026 | File | yes | — |
| F-DST-027 | File | yes | stub only |
| F-DST-028 | File | yes | stub only |
| F-DST-029 | File | yes | — |
| F-DST-030 | File | yes | — |
| F-DST-031 | File | yes | — |
| F-DST-032 | File | yes | — |
| F-DST-033 | File | yes | — |
| F-DST-034 | File | yes | — |
| F-DST-035 | File | yes | — |
| F-DST-036 | File | yes | — |
| F-DST-037 | File | yes | — |
| F-DST-038 | File | yes | — |
| F-DST-039 | File | yes | — |
| F-DST-040 | File | yes | — |
| F-DST-041 | File | yes | — |
| F-DST-042 | File | yes | — |
| F-DST-043 | File | yes | — |
| F-DST-044 | File | yes | — |
| F-DST-045 | File | yes | — |
| F-DST-046 | File | yes | — |
| F-DST-047 | File | yes | — |
| F-DST-048 | File | yes | — |
| F-DST-049 | File | yes | — |
| F-DST-050 | File | yes | — |
| F-DST-051 | File | yes | — |
| F-DST-052 | Shortener | yes | — |
| F-DST-053 | Shortener | yes | — |
| F-DST-054 | Shortener | yes | — |
| F-DST-055 | Shortener | yes | — |
| F-DST-056 | Shortener | yes | — |
| F-DST-057 | Shortener | yes | — |
| F-DST-058 | Shortener | yes | — |
| F-DST-059 | Shortener | yes | — |
| F-DST-060 | Shortener | yes | — |
| F-DST-061 | Shortener | yes | — |
| F-DST-062 | Shortener | yes | — |
| F-DST-063 | Shortener | yes | — |
| F-DST-064 | Shortener | yes | — |
| F-DST-065 | Shortener | yes | — |
| F-DST-066 | Sharing | yes | — |
| F-DST-067 | Sharing | yes | — |
| F-DST-068 | Sharing | yes | — |
| F-DST-069 | Sharing | yes | — |
| F-DST-070 | Sharing | yes | — |
| F-DST-071 | Sharing | yes | — |
| F-DST-072 | Sharing | yes | — |
| F-DST-073 | Sharing | yes | — |
| F-DST-074 | Sharing | yes | — |
| F-DST-075 | Sharing | yes | — |
| F-DST-076 | Sharing | yes | — |
| F-DST-077 | Sharing | yes | — |
| F-DST-078 | Sharing | yes | — |

### §10 Custom uploaders and OAuth — 20 of 20 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-CU-01 | `.sxcu` model, all fields, conditional serialization | yes | — |
| F-CU-02 | Import with add/activate confirmations, default destination switch | yes | — |
| F-CU-03 | Import sources: file open/association, CLI `-CustomUploader`, drag-drop, clipboard, URL | yes | — |
| F-CU-04 | Body types multipart / form / JSON / XML / binary / none | yes | — |
| F-CU-05 | Syntax parser (nesting, escapes, params) | yes | — |
| F-CU-06 | Functions: response, responseurl, header, json, xml, regex, filename, input, random, select, inputbox/prompt, outputbox, base64 | yes | stub only |
| F-CU-07 | Name-parser tokens in templates (no file read for params/headers/args) | yes | — |
| F-CU-08 | Response mapping URL / thumbnail / deletion / error message; `{output:` optional URL | yes | — |
| F-CU-09 | Invalid JSON / parse error messages | yes | — |
| F-CU-10 | Backward compatibility (≤12.3.1 rejected, ≤13.7.1 syntax migration) | yes | — |
| F-CU-11 | Custom uploader settings window (list ops, editor, test per type, export) | yes | — |
| F-CU-12 | OAuth 2 loopback with state + PKCE, success page (Google Drive, YouTube, GCS) | yes | — |
| F-CU-13 | Token refresh before upload | yes | — |
| F-CU-14 | OAuth 1.0a with verifier paste (Flickr, Photobucket) | yes | — |
| F-CU-15 | Google OAuth (Drive, YouTube, GCS) | yes | — |
| F-CU-16 | Destination settings window (pages, accounts, tests) | yes | — |
| F-CU-17 | Config validation hides invalid destinations | yes | — |
| F-CU-18 | Debug test uploads (image, text, file, shortener, sharing) | yes | — |
| F-CU-19 | OAuth 2 paste-code via the callback page (OneDrive with PKCE, Box, Dropbox, Gist, bit.ly; refresh or not per provider) | yes | — |
| F-CU-20 | OAuth 2 PIN grant (Imgur), refresh and retry on invalid token | yes | — |

### §11 Task queue, notifications, task actions — 26 of 30 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-TASK-01 | Task states and status texts | yes | stub only |
| F-TASK-02 | Concurrency `UploadLimit` (counts all working tasks) | yes | stub only |
| F-TASK-03 | Stop task / stop all / remove | yes | stub only |
| F-TASK-04 | History append on completion (`HistorySaveTasks`, `HistoryCheckURL`) | yes | stub only |
| F-TASK-05 | Recent tasks (cap, persistence, main window rows, tray submenu) | yes | stub only |
| F-TASK-06 | Error toast with first error; error sound | yes | stub only |
| F-TASK-07 | Completion toast with `BalloonTipContentFormat`, fullscreen suppression | yes | stub only |
| F-TASK-08 | Save settings after task when idle | yes | stub only |
| F-TASK-09 | Progress in window title, tray ring, taskbar | yes | stub only |
| F-TASK-11 | Info toasts for tools/toggles | yes | stub only |
| F-TASK-13 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, D | yes | stub only |
| F-TASK-14 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, D | yes | stub only |
| F-TASK-15 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, D | yes | stub only |
| F-TASK-16 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, D | yes | stub only |
| F-TASK-17 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, D | yes | stub only |
| F-TASK-18 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, D | yes | stub only |
| F-TASK-19 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, D | yes | stub only |
| F-TASK-20 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, D | yes | stub only |
| F-TASK-21 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, D | yes | stub only |
| F-TASK-22 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, D | yes | stub only |
| F-TASK-23 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, D | yes | stub only |
| F-TASK-24 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, D | yes | stub only |
| F-TASK-25 | Task open actions (URL variants, file, thumbnail, folder, default open) | yes | stub only |
| F-TASK-26 | Task copy actions (URLs, file, image, dimensions, text, thumbnail, HTML/forum/Markdown, path/name/folder, custom formats, default copy) | yes | stub only |
| F-TASK-28 | Thumbnail view (size, title, click actions, multi-select) | yes | stub only |
| F-TASK-29 | Drag thumbnails out to other apps; drag onto another to combine | yes | stub only |

### §12 History — 10 of 12 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-HIST-03 | History window list, columns, preview | yes | — |
| F-HIST-04 | Search (incl. tags), filters (date, type, host, favorites, max count), advanced, reset | yes | — |
| F-HIST-05 | Item actions (open/copy variants, upload, edit, trim, pin, analyze, view) | yes | — |
| F-HIST-06 | Rename file, edit item, edit tag, toggle favorite | yes | — |
| F-HIST-07 | Delete items and/or files with confirmation | yes | — |
| F-HIST-08 | Statistics (types, years, extensions, hosts) | yes | — |
| F-HIST-09 | Import folder into history | yes | — |
| F-HIST-10 | Remember search / window state | yes | — |
| F-HIST-11 | Image history grid, auto load more, missing-file filter, images only | yes | — |
| F-HIST-12 | Legacy JSON/XML readers | yes | — |

### §13 Screen recording — 20 of 25 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-REC-02 | Video vs GIF output, FPS vs GIF FPS | yes | — |
| F-REC-03 | Even-size rule; screen intersection | yes | stub only |
| F-REC-05 | Recording window: border, timer, buttons, labels, tray menu | yes | — |
| F-REC-06 | Start delay countdown | yes | — |
| F-REC-07 | Fixed duration | yes | — |
| F-REC-11 | Two-pass encoding (lossless intermediate), forced for animated codecs | yes | — |
| F-REC-12 | GIF palettegen/paletteuse (stats mode, dither, bayer scale) | yes | — |
| F-REC-13 | FFmpeg options (14 video codecs, 4 audio codecs, presets/tunes/bitrates/CRF/qscale) | yes | — |
| F-REC-14 | Sources (screen grab, devices), user args | yes | — |
| F-REC-15 | Custom FFmpeg command template with tokens | yes | — |
| F-REC-16 | Cursor in recording | yes | — |
| F-REC-17 | Mouse highlighter during recording | — | — |
| F-REC-18 | System audio (default ON) + mic with gains | yes | — |
| F-REC-19 | Camera overlay (device, resolution, FPS, position, shape, width %, margin) | yes | — |
| F-REC-20 | Video bitrate, hardware encoder requirement | yes | — |
| F-REC-21 | Setup bar before recording (native path in the original; every backend in the rebuild, X7) | yes | — |
| F-REC-22 | After recording: after-capture window → file task | yes | — |
| F-REC-23 | FFmpeg check (missing, 32-bit, both sources None) | yes | — |
| F-REC-24 | FFmpeg download/update — **rebuild-only** (X10): the original only reports a missing FFmpeg | yes | — |
| F-REC-25 | Audio-only recording (video source None + audio → m4a/opus/ogg/mp3) | yes | — |

### §14 Scrolling capture, auto capture, watch folders — 11 of 14 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-SCR-02 | Start delay, auto scroll to top | yes | — |
| F-SCR-03 | Scroll methods wheel / down arrow / page down / scroll message, amount, delay | yes | — |
| F-SCR-04 | End on identical frames; stitching with ignore-bottom-edge | yes | — |
| F-SCR-05 | Region border during capture | yes | — |
| F-SCR-06 | Result preview, Upload / Copy, auto upload, options, help | yes | — |
| F-AUTO-01 | Auto capture window (region, repeat, minimize, wait uploads) | yes | — |
| F-AUTO-03 | Annotate removed from auto captures | yes | — |
| F-WF-01 | Watch folders per default/workflow settings | yes | — |
| F-WF-02 | Created-event only, filter, subdirectories | yes | — |
| F-WF-03 | Duplicate suppression 1 s; file-ready detection | yes | — |
| F-WF-05 | Live update on settings change | yes | — |

### §17 Tools (32) — 7 of 32 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-T-03 | Color picker | yes | — |
| F-T-07 | Analyze image | yes | — |
| F-T-21 | Video player | yes | — |
| F-T-22 | Animated GIF maker | yes | — |
| F-T-23 | Animated GIF trimmer | yes | — |
| F-T-27 | Mouse highlighter | yes | — |
| F-T-32 | Actions (external programs) | yes | — |

### §18 Integration — 12 of 13 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-INT-01 | Startup-only flags (silent/s, multi/m, portable/p, sandbox, NoHotkeys, AutoClose; `-uninstall` is Steam-only, D11) | yes | stub only |
| F-INT-02 | Runtime commands (-CustomUploader, -ImageEffect, -<Job> [file], -workflow, -task, -NativeMessagingInput, bare paths/URLs) | yes | stub only |
| F-INT-03 | Native messaging host + 5 actions + default (data URL images) | yes | — |
| F-INT-04 | Chrome / Firefox host registration | yes | — |
| F-INT-06 | "Edit with ShareX" for images | yes | — |
| F-INT-07 | Send To shortcut | yes | — |
| F-INT-08 | Run at startup (states incl. policy and user-disabled) | yes | stub only |
| F-INT-09 | `.sxcu` / `.sxie` associations (+ re-register missing at startup, except portable) | yes | — |
| F-INT-10 | Uninstall cleanup (installer-driven; X13) | yes | — |
| F-INT-13 | Installer tasks: desktop shortcut, context menu, Send To, startup, browser support, "Disable Print Screen key for Snipping Tool"; update mod | yes | — |
| F-INT-11 | Steam launcher / show in app | — | — |
| F-INT-12 | Microsoft Store build (startup task API) | — | — |

### §19 Main window, tray, toolbars — 6 of 21 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-UI-11 | Remember position/size | yes | — |
| F-UI-12 | Tray icon (white variant, progress), visibility | yes | stub only |
| F-UI-13 | Tray left/double/middle click actions with timing | yes | stub only |
| F-UI-16 | Drag-and-drop window (size, offset, alignment, opacities) | yes | stub only |
| F-UI-20 | Generic dialogs: message box, input box, output box, select box, error window with log link, print preview | yes | stub only |
| F-UI-21 | ShareX Clicker and shader easter eggs | yes | — |

### §20 Localization, theme, updates — 10 of 11 without a real E2E test

| F-id | Function | Unit-tagged | E2E |
|---|---|---|---|
| F-L10N-01 | 29 languages + automatic; live switch (deviation X11: the original needs a restart) | yes | stub only |
| F-L10N-02 | Translation validation scripts (English allow-list) | yes | — |
| F-THEME-01 | Theme options (system/light/dark, accent, system accent) | yes | stub only |
| F-UPD-01 | Update check with channels Release / PreRelease / Dev (flow 01 §8) | yes | — |
| F-UPD-02 | Auto update allowed unless policy | yes | — |
| F-UPD-03 | Update message window + downloader | yes | — |
| F-UPD-05 | FFmpeg update checker (dead code in the original; rebuild-only, X10) | yes | — |
| F-UPD-06 | Portable mode updates (open the release page) | yes | — |
| F-UPD-07 | Hourly auto-check from start; "No" stops checks for the session; no check while the update window is open (flow 01 §8) | yes | — |
| F-UPD-08 | Downloaded installer signature verified before running; silent install (`/UPDATE /SILENT`) (flow 01 §8) | yes | — |
