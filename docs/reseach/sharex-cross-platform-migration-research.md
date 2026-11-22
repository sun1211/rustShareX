# Research: migrating ShareX to a cross-platform monorepo (on the GitExt blueprint)

This report is the input for [`../architect.md`](../architect.md), [`../convention.md`](../convention.md) and the
plan in [`../plan/`](../plan/README.md). It answers three questions:

1. **What do we inherit?** How `gitextension/` (GitExt) is structured, tested and planned, and which parts carry
   over to a screen-capture app unchanged.
2. **What must we migrate?** A full inventory of the original ShareX at `docs/reseach/shareX_old/`: projects,
   features, data formats, platform dependencies.
3. **How does it map?** Which original area becomes which package, interface, and platform adapter, what each
   platform can and cannot do, and what is still undecided.

| Reference | Location | Version |
|---|---|---|
| Original ShareX (cited as **`$ORIG`**) | `docs/reseach/shareX_old/` (its own git clone) | HEAD **`f9607b8f8f`** (2026-10-18), product version **21.0.0** |
| Blueprint (cited as **`$GITEXT`**) | `/Users/tam/data/ai/gitextension/` | `docs/architect.md`, `docs/convention.md`, `docs/plan/01-master-parity/` |
| ShareX user docs (behaviour reference) | https://getsharex.com/docs | — |

Line numbers drift. Cite the original by type or member name (`WorkerTask.DoAfterCaptureJobs`).

---

## 1. Summary

- The original is **~242k lines of C# in 14 projects** (1,239 `.cs` + 121 `.axaml` files). It is already a
  modern rewrite: **Avalonia 12 + .NET 10 + SkiaSharp + CommunityToolkit.Mvvm**, but it ships **Windows only**
  (`net10.0-windows`, Win32 P/Invoke, Direct3D 11, Media Foundation, WASAPI, `Windows.Media.Ocr`, DPAPI,
  registry). The image editor is the exception: `ShareX.ImageEditor` already has macOS/Linux wallpaper services
  and a standalone app (`ShareX.ImageEditor.App`).
- **About 60% of the code is platform-neutral logic** (task pipeline, settings, name parser, uploaders, custom
  uploader engine, image effects, annotation model, GIF encoder, metadata readers, indexer, history, FFmpeg argument
  building). It ports into a platform-neutral `@sharex/core` the same way Git Extensions' logic went into
  `@gitext/core`.
- **The central problem is the opposite of GitExt's.** GitExt's hard part was "no `git` binary in a browser or on a
  phone". ShareX's hard part is that **capture itself is an OS privilege**: global hotkeys, frozen-screen region
  overlays across monitors, window enumeration, input hooks, screen recording. Those exist fully only on desktop.
  The answer is the same pattern: core never touches the OS; it calls **capability interfaces**
  (`ScreenCapturer`, `GlobalHotkeys`, `ScreenRecorder`, `WindowInspector`…), each platform implements what it can,
  and what each platform supports is **data** (a capability table), not `if (platform)` branches.
- **Image work maps cleanly to Skia everywhere.** The original draws and filters with SkiaSharp (`SKCanvas` in
  106 of the effect files). CanvasKit (Skia compiled to WASM) runs in Electron's renderer, in Node, and in browsers;
  `@shopify/react-native-skia` exposes a CanvasKit-compatible API on iOS/Android. So core can own all imaging logic
  against one injected **`Raster` interface** shaped like the CanvasKit API, and ports of SkiaSharp code stay
  close to line-for-line.
- **Recording maps to FFmpeg argv, like git.** The original already builds FFmpeg command lines
  (`ScreenRecordingOptions.GetFFmpegArgs`) and runs the FFmpeg CLI. Core builds argv with an `ArgumentBuilder`,
  an `FfmpegRunner` adapter executes it (desktop), exactly like `GitRunner`.
- **Uploaders are pure HTTP** (40+ destinations, 15 shorteners, 13 sharing services, the `.sxcu` custom uploader
  engine), so they work on every platform through an injected `HttpClient`. FTP/SFTP need raw sockets and are
  desktop-only (a capability), unless a later agent proxies them.
- **The original has no automated tests.** GitExt ported fixtures from Git Extensions' test suite; here every
  fixture must be **created**: settings files exported from a real run of the original, public `.sxcu` files,
  golden images for effects, recorded HTTP exchanges for uploaders.
- **Recommended order:** desktop (Windows, macOS, Linux) to full parity → web (PWA: editor, tools, upload,
  `getDisplayMedia` capture) → mobile (share-sheet upload/edit, history, OCR/QR, Android screen capture) → an
  optional headless CLI.

---

## 2. What we inherit from GitExt

GitExt (`$GITEXT`) rebuilt Git Extensions (WinForms, Windows-only) as one shared core plus desktop (Electron),
web, mobile and agent apps. Desktop reached parity; the repo has ~600 core unit tests and ~650 Playwright-Electron
E2E tests. Everything below is reused **as is** unless §2.4 says otherwise.

### 2.1 Structure

| Element | GitExt | Reuse for ShareX |
|---|---|---|
| Workspace | pnpm 10 workspaces (`node-linker=hoisted`), Turborepo, Node 22, TS `strict` + `noUncheckedIndexedAccess` + `exactOptionalPropertyTypes`, ESM everywhere, `tsconfig.base.json` | Same |
| Packages | `core` (all non-UI logic) · `protocol` (RPC, desktop IPC = future WebSocket) · `react` (hooks) · `ui-dom` (screens shared by desktop renderer + web) · `tokens` · `i18n` · `node` (Node adapters shared by desktop main and agent) | Same set, plus `canvaskit` (the `Raster` adapter, §8.2) |
| Apps | `apps/desktop` (Electron: main / preload / renderer), `apps/vscode`; planned web, mobile, server | desktop, web, mobile; `cli` instead of an agent server |
| Core layering | `domain → git → engines/features → services → stores`, `interfaces/errors/log` importable everywhere, `testing/` only from tests | `domain → formats → features → services → stores` (§8.3) |
| Core platform guard | `lib: ["ES2022"]`, `types: []`, one `ambient.d.ts` declaring only `AbortController`, `TextEncoder/Decoder`, timers, `queueMicrotask`, `Uint8Array` | Same, plus `crypto.getRandomValues` declared (random name tokens) |
| Boundaries | dependency-cruiser rules: no platform imports in core, layer rules, apps never import apps, react/ui-dom never import Electron/Node | Same rules, renamed scope |
| Composition root | `apps/desktop/src/main/create-services.ts` builds adapters and services; `service-map.ts` maps protocol methods → services | Same |
| Preload | Exposes only `send/onMessage` of plain `RpcMessage`s (no Node APIs) | Same |
| Protocol | `RpcRequest/RpcResponse/RpcEvent` frames over a `Transport`; `serveServices`, `createRemoteServices`, `in-process` | Same, plus binary frames for image bytes (§8.6) |

### 2.2 Rules (from `$GITEXT/docs/convention.md`)

These carry over unchanged in wording, with the domain swapped:

1. All non-UI functionality lives in core; apps compose it.
2. The OS is reached only through core-owned interfaces (GitExt: "git runs only through core").
3. Never lose user work (GitExt: auto-stash, force-with-lease) → **never lose a capture** (§9.3).
4. One-way dependencies: `core ← protocol/react ← ui-dom ← apps/*`.
5. **No inline conditions in JSX** (no ternary/`&&`/`||`/`??`/IIFE), enforced by ESLint `no-restricted-syntax`
   and `pnpm lint:render`.
6. Inline step comments on every non-trivial step (`// 1.`, `// Why:`, `// Original:`, `// WORKAROUND:`).
7. Secrets and user content never in logs; a `redact` function runs before every sink.
8. `undefined` never `null`; no TS `enum` (use `as const` + union); no default exports; explicit `.js` on
   relative imports; `AbortSignal` last on async reads; data is `readonly`.

### 2.3 Testing (from `$GITEXT/docs/testing/`)

| Layer | GitExt tool | Pattern worth copying |
|---|---|---|
| Core pure logic | Vitest on Node + `test:browser` (Vitest browser mode, Chromium) | Proves core has no hidden Node dependency |
| Services | Vitest with fakes in `core/src/testing/fakes.ts` (`FakeGitRunner` replays scripted bytes) | One fake per interface; contract suites per interface |
| Real git | Integration tests in temp repos, isolated `HOME` | → real FFmpeg, real local HTTP/FTP/SFTP servers |
| Shared UI | Vitest + Testing Library (jsdom) | Same |
| E2E | Vitest + Playwright `_electron` launching the **built** app with a temp `--user-data-dir`, `--use-mock-keychain` | `harness.ts` (`launchApp`, `callBridge`, OS stubs via `app.evaluate`) |
| Visual | pixelmatch baselines in `e2e/visual`, run alone | Editor and overlay rendering |
| Audits | `check-e2e-coverage.mjs`: every `data-testid` is used by an E2E test or allow-listed with a reason | Same |

Two GitExt habits matter most: results are **verified against the real system** (GitExt checks with `git log`;
ShareX checks the file on disk, the clipboard, and what the mock upload server received), and the app exposes
**test-only switches through environment variables** (`GITEXT_INTERFACE_STYLE`, `GITEXT_NO_QUIT_PROMPT`).

### 2.4 Planning process (from `$GITEXT/docs/plan/01-master-parity/`)

- Phases with **gates**, waves of parallel cards inside a phase, lanes that own paths, hot-file rules.
- One card format (`Lane · Size · Agent fit · Depends on · Read first · Creates/modifies · Steps · Acceptance ·
  Verify · Out of scope`), `STATUS.md` regenerated by a script, `AGENT_PROTOCOL.md` (claim = draft PR, handoff notes).

**Lessons from how GitExt actually went** (`PROGRESS.md`, `STATUS.md` notes):

| What happened in GitExt | Consequence for this plan |
|---|---|
| Desktop parity was built in a single direct-to-`main` pass that bypassed the claim/PR process, so `STATUS.md` rows stayed `todo` and a separate `PROGRESS.md` had to explain reality | The plan supports **both modes**: card-by-card PRs, or a direct pass that must tick card rows and record evidence in `PROGRESS.md` as it goes |
| The settings schema shipped "reduced" (~30 of ~316 keys); stores (zustand) and per-method zod schemas were deferred | Cards say explicitly what "complete" means (every key of `ApplicationConfig`/`TaskSettings` round-trips) so a reduced version can't be mistaken for done |
| UI was rebuilt later to follow the original layout, needing a 2,954-line layout reference and a gap analysis | **Phase 0 writes the UI inventory first** (every window, page, menu of the original) so UI cards cite it from day one |
| Many E2E flakes came from timing and shared state; fixed by isolated user-data dirs, retries around `index.lock`, `maxForks: 3` | Copy the harness conventions from the start; design test hooks (fake capture source) into the app in Phase 3, not after |

---

## 3. The original ShareX: projects

| Project | Kind | Target | Files | Lines | Responsibility |
|---|---|---|---|---|---|
| `ShareX` | WinExe | `net10.0-windows10.0.22621.0` | 127 cs · 25 axaml | 37,861 | App: lifecycle, tray, main window, `TaskHelpers` (job dispatch), `WorkerTask` (pipeline), `TaskManager` (queue), settings, hotkeys, workflows, watch folders, CLI, capture helpers, recording manager, upload manager, remote storage providers, all app windows |
| `ShareX.HelpersLib` | Library | `net10.0-windows` | 175 · 8 | 36,183 | Shared helpers: name parser, settings base (JSON, backups, DPAPI), clipboard, input/hotkeys (Win32), native methods, window info, colors, GIF encoder + quantizers, FFmpeg CLI manager/downloader, update checkers, hashing, zip, print, proxy, external programs, image viewer/color picker/input box windows |
| `ShareX.ImageEditor` | Library | `net10.0` (**cross-platform**) | 431 · 29 | 75,287 | Annotation editor: `EditorCore` (state machine), 23 annotation types, undo history (memento), **≈225 image effects**, editor views/view-models, emoji, wallpaper services for Windows/macOS/Linux |
| `ShareX.Tools` | Library | `net10.0-windows` | 150 · 33 | 35,724 | 30 tools (§5.6) |
| `ShareX.UploadersLib` | Library | `net10.0-windows` | 185 · 7 | 27,130 | Uploader framework, 40+ destinations, URL shorteners, sharing services, custom uploader engine, OAuth 1/2 (loopback listener, PKCE), destination settings UI |
| `ShareX.ScreenCaptureLib` | Library | `net10.0-windows` | 32 · 5 | 8,787 | Screenshot (GDI/transparent/HDR), region capture window (overlay, magnifier, window detection), scrolling capture, FFmpeg options + recorder, recording window |
| `ShareX.ImageEffectsLib` | Library | `net10.0-windows` | 69 · 5 | 7,087 | Legacy effect presets (50 effects) used by task settings "Image effects", `.sxie` packager |
| `ShareX.Avalonia` | Library | `net10.0-windows` | 16 · 6 | 5,126 | Theme (Fluent + ShareX styles), 2,042-line Lucide icon map, message box, settings navigation/search, screen color picker window |
| `ShareX.HistoryLib` | Library | `net10.0-windows` | 18 · 2 | 4,620 | History (SQLite; legacy JSON/XML importers), history + image history windows |
| `ShareX.ScreenRecordingLib` | Library | `net10.0-windows10…` | 27 · 0 | 3,286 | Native recorder: Windows.Graphics.Capture, D3D11, Media Foundation H.264 writer, WASAPI loopback + mic mixer, camera overlay |
| `ShareX.Steam` | Exe | `net48` | 5 | 592 | Steam launcher |
| `ShareX.Setup` | Exe | — | 1 | 424 | Build/installer script |
| `ShareX.ImageEditor.App` | WinExe | `net10.0` | 2 · 1 | 169 | Standalone editor host |
| `ShareX.NativeMessagingHost` | Exe | — | 1 | 71 | Browser-extension bridge: writes the message to a temp JSON, launches `ShareX.exe -NativeMessagingInput <file>` |

**NuGet dependencies:** Avalonia 12.1.4 (+ColorPicker, Desktop, Fonts.Inter, Themes.Fluent), CommunityToolkit.Mvvm,
SkiaSharp 3.119, Newtonsoft.Json, Microsoft.Data.Sqlite, FluentFTP, SSH.NET, ZXing.Net,
Microsoft.ML.OnnxRuntime.DirectML, Vortice (Direct2D1, Direct3D11, DXGI, MediaFoundation).

**Builds:** Release, Debug, Steam, MicrosoftStore; x64 + ARM64.

**Localization:** 264 `.resx` files = 9 resource sets × 29 languages (+ English). Scripts in `$ORIG/Scripts/`
validate and format translations (`ValidateTranslations.ps1`, `TranslationEnglishAllowlist.txt`).

---

## 4. Runtime architecture of the original

### 4.1 The task pipeline (the heart of ShareX)

Every action is a **job** (`HotkeyType`, 81 values) run with a **`TaskSettings`** (per workflow, falling back to
the default task settings section by section). The flow:

```
Hotkey / tray / menu / CLI / watch folder / drag-drop / native messaging
        │
        ▼
TaskHelpers.ExecuteJob(taskSettings, job)        ← 81-way switch on HotkeyType
        │  capture jobs → CaptureBase subclasses (Fullscreen, Region, ActiveWindow, …)
        │      delay → hide main window/desktop icons → Execute → TaskMetadata{Image, WindowTitle, ProcessName}
        │      AfterCapture: play sound, drop AnnotateImage if not allowed, ImageEffectOnlyRegionCapture rule
        ▼
UploadManager.RunImageTask / UploadFile / UploadText / ShortenURL / ShareURL / Download
        ▼
WorkerTask (one per job) queued in TaskManager   ← UploadLimit concurrent workers
        │
        ├─ DoThreadJob
        │    ├─ AutoClearClipboard
        │    ├─ Download (Download / DownloadUpload)
        │    ├─ DoAfterCaptureJobs  (image jobs): BeautifyImage → AddImageEffects → AnnotateImage →
        │    │     CopyImageToClipboard → PinToScreen → SendImageToPrinter →
        │    │     PrepareImage (encode: PNG/JPEG/GIF/BMP/TIFF/WebP, auto-JPEG over N KB) →
        │    │     SaveImageToFile (subfolder pattern, FileExistAction) / SaveWithDialog / SaveThumbnail
        │    ├─ DoFileJobs: PerformActions (ExternalProgram chain, may change file) → CopyFile/Path/Folder →
        │    │     ShowInExplorer → ScanQRCode → AnalyzeImage
        │    ├─ DoTextJobs (TextUpload: save-as-file, text format)
        │    └─ DoOCR
        ├─ DoUploadJob: large-file warning → ShowBeforeUploadWindow → uploader filters →
        │     destination by data type → Upload (retry MaxUploadFailRetry) → UploadResult{URL, ThumbnailURL, DeletionURL}
        ├─ finally: DeleteFile (if after-capture flag), clear early-copied URL on failure
        └─ DoAfterUploadJobs: URL regex replace → force HTTPS → shorten (flag, ShortenURL job, or URL longer than N)
              → ShareURL → CopyURLToClipboard (ClipboardContentFormat with $tokens) → OpenURL → ShowQRCode
        ▼
OnTaskCompleted: history entry (SQLite), recent tasks, toast notification (click actions), sounds, tray/taskbar progress
```

Interactive steps inside the pipeline (they block the worker until the user answers): quick task menu, after-capture
window, annotate (editor), before-upload window, file-exists prompt, save-as dialog, large-file warning,
multi-upload confirmation, custom uploader `{inputbox:…}` prompts and `{outputbox:…}`.

### 4.2 Settings model

| File (in the personal folder) | Class | Contents |
|---|---|---|
| `ApplicationConfig.json` | `ApplicationConfig : SettingsBase` | Default `TaskSettings`, language, tray, theme, paths and subfolder patterns, backups, main window/thumbnails, clipboard formats, upload limits, history, print, proxy, advanced flags, auto-capture, actions toolbar, recent colors, quick task presets |
| `UploadersConfig.json` (or `UploadersConfig-<machine>.json`) | `UploadersConfig` | Account/config per destination (~60 regions), custom uploaders list, selected indexes; **25 fields `[JsonEncrypt]`** (DPAPI on Windows) |
| `HotkeysConfig.json` | `HotkeysConfig` | `List<HotkeySettings>` = workflows: `HotkeyInfo{Hotkey: InputKey flags, Win}` + full `TaskSettings` + description |
| `History.db` | SQLite | One table `History(Id, FileName, FilePath, DateTime, Type, Host, URL, ThumbnailURL, DeletionURL, ShortenedURL, Tags)`; older `History.json` / `History.xml` are migrated |
| `Backup/` | — | Per-save `.bak` + weekly backups (`SettingsBase.CreateBackup`, `CreateWeeklyBackup`) |
| `ImageEffects/`, `Models/`, `Logs/` | — | User effect presets, ONNX models (background removal), logs |

`TaskSettings` sections (each with a `UseDefault…` flag): after-capture flags, after-upload flags, destinations,
FTP/custom-uploader overrides, screenshots folder override, **General** (notifications, toasts, sounds),
**Image** (format/quality, effects presets, thumbnail), **Capture** (cursor, delay, shadow, region-capture options,
screen recorder incl. FFmpeg options/audio/camera, scrolling capture, OCR), **Upload** (name patterns, time zone,
URL regex, clipboard upload, uploader filters), **Actions** (`ExternalProgram` list), **Tools** (12 tool option
objects), **Advanced** (~25 flags and formats), watch folders.

Personal folder: `Documents/ShareX` by default, `ShareX/` next to the executable in portable mode, none in sandbox
mode; a custom path can be set (`PersonalPathManager`).

### 4.3 Threading and UI

Avalonia windows with view-models; `*Integration` static classes open windows from worker code; the worker runs on
a background thread and marshals to the UI thread. There is no service layer separating logic from windows:
`TaskHelpers` (2,759 lines) mixes job logic and window opening. **This is the main refactoring the port does:**
split each `TaskHelpers`/`*Integration` member into a pure core function, a core service method, and a UI request
through an interaction interface.

---

## 5. Feature inventory

### 5.1 Jobs (`HotkeyType`, the Contract names used in `HotkeysConfig.json` and on the command line)

| Category | Jobs |
|---|---|
| Upload (9) | FileUpload, FolderUpload, ClipboardUpload, ClipboardUploadWithContentViewer, UploadText, UploadURL, DragDropUpload, ShortenURL, StopUploads |
| Screen capture (11) | PrintScreen, ActiveWindow, CustomWindow, ActiveMonitor, RectangleRegion, CustomRegion, LastRegion, ScrollingCapture, AutoCapture, StartAutoCapture, StopAutoCapture |
| Screen record (12) | ScreenRecorder, ScreenRecorderActiveWindow, ScreenRecorderCustomRegion, StartScreenRecorder, ScreenRecorderGIF, ScreenRecorderGIFActiveWindow, ScreenRecorderGIFCustomRegion, StartScreenRecorderGIF, StopScreenRecording, PauseScreenRecording, AbortScreenRecording |
| Tools (41) | ColorPicker, ScreenColorPicker, Ruler, MouseHighlighter, PinToScreen, PinToScreenFromScreen, PinToScreenFromClipboard, PinToScreenFromFile, PinToScreenCloseAll, ImageEditor, ImageBeautifier, ImageEffects, ImageViewer, BackgroundRemover, ImageComparer, IconConverter, ImageCombiner, ImageSplitter, ImageResizer, ImageConverter, ImageWatermark, ImageThumbnailer, VideoConverter, VideoTrimmer, VideoThumbnailer, AnalyzeImage, OCR, QRCode, QRCodeDecodeFromScreen, QRCodeScanRegion, HashCheck, Metadata, StripMetadata, IndexFolder, ClipboardViewer, BorderlessWindow, ActiveWindowBorderless, ActiveWindowTopMost, InspectWindow, NetworkMonitor, MonitorTest, AnimatedGifTrimmer |
| Other (8) | DisableHotkeys, OpenMainWindow, OpenScreenshotsFolder, OpenHistory, OpenImageHistory, ToggleActionsToolbar, ToggleTrayMenu, ExitShareX |

Default hotkeys (Windows): Ctrl+PrtSc region, PrtSc fullscreen, Alt+PrtSc active window, Shift+PrtSc recorder,
Ctrl+Shift+PrtSc GIF recorder. **macOS has no PrtSc key and reserves Cmd+Shift+3/4/5**, so defaults must be
per-OS data.

### 5.2 After-capture (22 flags) and after-upload (6 flags) tasks

After capture: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, AnnotateImage,
CopyImageToClipboard, PinToScreen, SendImageToPrinter, SaveImageToFile, SaveImageToFileWithDialog,
SaveThumbnailImageToFile, PerformActions, CopyFileToClipboard, CopyFilePathToClipboard, CopyFolderPathToClipboard,
ShowInExplorer, AnalyzeImage, ScanQRCode, DoOCR, ShowBeforeUploadWindow, UploadImageToHost, DeleteFile.
Default: CopyImageToClipboard | SaveImageToFile.

After upload: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode.
Default: CopyURLToClipboard.

### 5.3 Destinations

| Kind | Destinations |
|---|---|
| Image (6 + custom + "file uploader") | Imgur, ImageShack, Flickr, Photobucket, Chevereto, vgy.me |
| Text (10 + custom + file) | Pastebin, Paste2, Slexy, Paste.ee, GitHub Gist, uPaste, Hastebin, OneTimeSecret, Pastie, PrivateBin |
| File (31 + custom) | Dropbox, FTP/FTPS/SFTP, OneDrive, Google Drive, puush, Box, MEGA, Amazon S3 (+ S3-compatible: R2, MinIO…), Google Cloud Storage, Azure Storage, Backblaze B2, ownCloud/Nextcloud, Immich, MediaFire, Pushbullet, SendSpace, Hostr, Lambda, img.fish, Pomf, Uguu, Seafile, Streamable, s-ul, LobFile, transfer.sh, Plik, YouTube, Email (SMTP), shared folder |
| URL shorteners (13 + custom) | bit.ly, is.gd, v.gd, tinyurl, turl.ca, YOURLS, qr.net, vurl, 2.gp, Polr, Firebase Dynamic Links, Kutt, Zero Width Shortener |
| URL sharing (13) | Email, Facebook, Reddit, Pinterest, Tumblr, LinkedIn, StumbleUpon, Delicious, VK, Pushbullet, Google Lens, Bing Visual Search, custom |

Several are dead services (StumbleUpon, Delicious, Photobucket API, Firebase Dynamic Links shut down 2025,
ImageShack, Slexy, Paste2…). The port keeps their **settings keys** (so imports stay lossless) but a decision
(D-list in the plan) marks each as *port*, *port-later* or *drop-as-dead*.

**Custom uploader (`.sxcu`) engine:** request (method, URL, parameters, headers, body = None / MultipartFormData /
FormURLEncoded / JSON / XML / Binary, arguments, file form name, data), response mapping (URL, ThumbnailURL,
DeletionURL, ErrorMessage) with the syntax parser functions `{json:…}`, `{xml:…}`, `{regex:…}`, `{response}`,
`{responseurl}`, `{header:…}`, `{random:…}`, `{select:…}`, `{inputbox:…}` (alias `{prompt:…}`), `{outputbox:…}`,
`{base64:…}`, `{filename}`, `{input}`, plus name-parser tokens. Destination types: image, text, file, URL
shortener, URL sharing service. Thousands of public `.sxcu` files exist (the `ShareX/CustomUploaders` GitHub
repository) and are a ready-made fixture corpus.

**OAuth:** OAuth 1.0a (Flickr, Photobucket), OAuth 2 with a loopback `HttpListener` on `127.0.0.1:<port>` and PKCE
(`OAuth2ProofKey`), Google OAuth 2 (Drive, YouTube, GCS), API keys in `APIKeys.cs`.

### 5.4 Capture

| Feature | Original implementation | Notes for the port |
|---|---|---|
| Fullscreen / monitor / active monitor | GDI `BitBlt` of the virtual screen (`Screenshot.cs`), HDR path via DXGI (`HDRScreenCapture.cs`, 836 lines) | Needs per-display DPI and HDR → SDR handling |
| Active window / custom window / window list | `GetForegroundWindow`, `EnumWindows`, DWM extended frame bounds, transparent capture with shadow (`Screenshot_Transparent.cs`: captures on white and black backgrounds and computes alpha) | Window enumeration with bounds is not in Electron → native helper |
| Region (rectangle) | `RegionCaptureWindow` (1,732 lines): frozen screenshot overlay on all monitors, dimmed background, window/control detection, magnifier pixel grid, crosshair, info text (`$x $y $r $g $b $hex`), keyboard nudge, right/middle/X-button actions, annotations during capture | Overlay = one transparent always-on-top window per display |
| Custom region / last region | Stored rectangle | Pure |
| Scrolling capture | Selects a window, synthesizes scrolling (mouse wheel, down arrow, page down, `WM_VSCROLL`), captures frames, **stitches by comparing rows** (`ScrollingCaptureManager.CombineImages`, unsafe row compare) | Stitching is a pure algorithm on pixel buffers; input synthesis is native |
| Auto capture | Repeating timer capture of a region | Pure scheduling over `ScreenCapturer` |
| Capture options | cursor, delay, transparent, shadow, client area, auto-hide taskbar/desktop icons, HDR color correction | Taskbar/desktop-icon hiding is Windows-only |

### 5.5 Recording

| Feature | Original | Notes |
|---|---|---|
| FFmpeg recorder | `ScreenRecorder` + `FFmpegOptions` (14 video codecs incl. NVENC/AMF/QSV, 4 audio codecs, presets/tunes, GIF palettegen/paletteuse dithering), sources `gdigrab`, `ddagrab`, dshow audio/video devices, custom command template with `$fps$ $area_x$ $area_y$ $area_width$ $area_height$ $cursor$ $duration$ $output$` | FFmpeg runs on all three desktop OSes; sources differ (`avfoundation` macOS, `x11grab`/PipeWire Linux) |
| Native recorder | `ScreenRecordingLib`: Windows.Graphics.Capture → D3D11 → Media Foundation H.264, WASAPI loopback + mic mixing with gain, webcam overlay (circle shader), hardware encoder requirement | Windows-only; cross-platform equivalent is ScreenCaptureKit (macOS) / `getDisplayMedia` + MediaRecorder |
| GIF recording | Frames → FFmpeg palette or `AnimatedGifCreator` + octree/palette quantizers | Quantizers/encoder are pure → core |
| Recorder bar | Start delay, fixed duration, timer, pause/resume, abort with confirmation, button labels | UI |
| FFmpeg management | `FFmpegDownloader` / `FFmpegGitHubDownloader` (BtbN builds), update checker, custom CLI path | Per-OS download sources (BtbN = Windows/Linux; macOS needs evermeet.cx or Homebrew) |

### 5.6 Tools (30 in `ShareX.Tools` + helpers)

| Group | Tools | Portability |
|---|---|---|
| Image | Image editor, beautifier, effects, viewer, combiner, splitter, resizer, converter, watermark, thumbnailer, comparer, icon converter, background remover (ONNX) | Logic pure over `Raster`; ONNX via `MlRuntime` interface |
| Video | Video converter, trimmer, thumbnailer, player, animated GIF maker, animated GIF trimmer (incl. lossless `GifLosslessTrimmer`) | FFmpeg (desktop); GIF trimming pure |
| Data & text | Analyze image (OpenAI, OpenAI legacy, Gemini, OpenRouter providers), hash checker, directory indexer (HTML/TXT/XML/JSON), metadata viewer + stripper (pure readers for JPEG/PNG/TIFF/RIFF/ISO-BMFF/Matroska/ASF), OCR (`Windows.Media.Ocr`), QR code (ZXing encode/decode), remote storage browser (S3/FTP/SFTP) | Mostly pure; OCR needs an `OcrEngine` adapter per platform |
| Screen & system | Color picker, screen color picker, ruler, mouse highlighter (global mouse hook), pin to screen, borderless window, inspect window, clipboard viewer, monitor test, network monitor (ping probes) | Desktop-only (overlays, hooks, other apps' windows); network monitor needs ICMP (native or TCP fallback) |

### 5.7 App surfaces (UI inventory seed)

Main window (task list / thumbnail grid, menus from `MainMenuBuilder`), tray menu, start screen, application
settings (General, Theme, Paths, Settings/backups, Main window, Clipboard formats, Upload, History, Print, Proxy,
Advanced), task settings (General, Image, Effects, Thumbnail, Capture, Region capture, Screen recorder, Scrolling
capture, OCR, Upload, File naming, Clipboard upload, Uploader filters, Actions, Watch folders, Tools, Advanced),
hotkey settings (workflows), destination settings, custom uploader settings, after-capture / after-upload /
before-upload windows, clipboard upload, URL upload, drag-and-drop upload window, shorten URL, file-exists,
large-file and multi-upload warnings, auto capture, notification toasts (configurable buttons and click actions),
quick task menu + editor, actions toolbar + editor, recorder bar, history and image history windows, debug log,
about, update dialogs, ShareX Clicker easter egg. Phase 0 card P0-12 expands this into a per-control reference.

---

## 6. Compatibility contracts (must read, and where sensible write, identically)

| Contract | Original source | Port owner (proposed) |
|---|---|---|
| `ApplicationConfig.json` keys and nesting (incl. default `TaskSettings`) | `ApplicationConfig.cs`, `TaskSettings.cs` | `core/features/settings` |
| `HotkeysConfig.json` (workflows; `HotkeyType` names as strings; `InputKey` flags) | `HotkeysConfig.cs`, `HotkeySettings.cs`, `HotkeyInfo.cs`, `InputKey.cs` | `core/features/workflows`, `core/features/hotkeys` |
| `UploadersConfig.json` (+ machine-specific file name rule) | `UploadersConfig.cs`, `SettingManager.GetUploadersConfigFileName` | `core/features/uploaders/config` |
| JSON conventions: Newtonsoft, enums as strings with safe fallback, `$type` for effect objects (`KnownTypesSerializationBinder`), writable properties only, DPAPI-encrypted fields (`[JsonEncrypt]`) | `HelpersLib/Settings/*` | `core/formats/sharex-json` |
| Backup archive `.sxb` (zip of the three configs, optionally history) | `SettingManager.Export/Import` | `core/features/backup` |
| Custom uploader `.sxcu` (all versions) + syntax functions | `CustomUploaderItem`, `ShareXCustomUploaderSyntaxParser`, `CustomUploader/Functions/*` | `core/features/custom-uploader` |
| Image effect package `.sxie` and legacy preset JSON | `ImageEffectPackager`, `ImageEffectPreset`, `ImageEffectsSerializationBinder` | `core/features/image-effects` |
| History: SQLite schema, legacy `History.json`, `History.xml` | `HistoryManagerSQLite/JSON/XML` | `core/features/history` (+ `HistoryStore` adapters) |
| File-name pattern tokens: `%y %yy %mo %mon %mon2 %d %h %mi %s %ms %pm %unix %w %w2 %wy %i %ia %iAa %ib %ix %rn %ra %rna %rx %rf %guid %radjective %ranimal %remoji %width %height %un %uln %cn %n %t %pn` (with `{n}` arguments) | `NameParser`, `CodeMenuEntryFilename` | `core/features/name-parser` |
| Clipboard/open-URL format tokens: `$result $url $shorturl $thumbnailurl $deletionurl $filepath $filename $filenamenoext $folderpath $foldername $thumbnailfilename $thumbnailfilenamenoext $uploadtime` | `UploadInfoParser` | `core/features/upload-info` |
| Action (external program) tokens `%input %output` | `ExternalProgram`, `CodeMenuEntryActions` | `core/features/actions` |
| Color/pixel tokens (`$r $g $b $hex $HEX $x $y $n`, `%r255 %c100 %name`…) | `RegionCaptureOptions.CustomInfoText`, `CodeMenuEntryPixelInfo`, `ScreenColorPickerTextFormatter` | `core/features/color` |
| FFmpeg custom command tokens | `ScreenRecordingOptions.GetFFmpegCommands` | `core/features/recording` |
| Command line: `-silent`/`-s`, `-multi`, `-portable`, `-sandbox`, `-NoHotkeys`, `-AutoClose`, `-task <file>`, `-workflow <name>`, `-uninstall`, `-<HotkeyType>`, `-NativeMessagingInput <file>`, plus file/URL arguments to upload | `ShareXCLIManager`, `CLIManager`, `ApplicationCommandLine` | `core/features/cli` |
| Native messaging message `{Action, URL, Text}` | `NativeMessageInput.cs` | `core/features/native-messaging` |
| Translations: `.resx` × 29 languages | `*/Localization/Strings*.resx`, `Properties/Resources*.resx` | `@sharex/i18n` + `tools/import-resx` |

**Rules (inherited):** readers accept every known version; writers emit the current one; unknown keys are
preserved on round-trip; Windows-only keys are kept but inert elsewhere; fixtures are committed.

**DPAPI:** encrypted fields can only be decrypted on Windows by the same user. The importer decrypts them on
Windows (desktop adapter) and moves them into the OS secret store; on macOS/Linux it imports everything else and
reports which secrets need re-entry.

---

## 7. Platform dependency analysis

### 7.1 Windows API → cross-platform replacement

| Original dependency | Used for | Desktop (Electron, Win/macOS/Linux) | Web | Mobile |
|---|---|---|---|---|
| GDI `BitBlt`, DXGI duplication, HDR | Screenshots | `desktopCapturer` at native resolution (spike S1) or a native helper (`node-screenshots`/xcap, ScreenCaptureKit helper on macOS) | `getDisplayMedia` (user picks each time) | Android `MediaProjection`; iOS: none for other apps (ReplayKit broadcast only for recording) |
| `EnumWindows`, DWM bounds, `GetForegroundWindow`, process names | Window capture, region window detection, `%t`/`%pn` tokens | Native helper (`get-windows` / CGWindowList / X11 `_NET_CLIENT_LIST`; Wayland: not available) | — | — |
| `RegisterHotKey` | Global hotkeys | Electron `globalShortcut` (macOS/Win/X11; Wayland via portal only) | — (in-page shortcuts) | — |
| Low-level mouse/keyboard hooks, `SendInput`, `WM_VSCROLL` | Mouse highlighter, scrolling capture | `uiohook-napi` (hooks), `@nut-tree-fork/nut-js` or native helper (synthesis); macOS needs Accessibility permission | — | — |
| Layered topmost windows | Region overlay, pin to screen, ruler, recorder border, toasts | Transparent frameless always-on-top `BrowserWindow`s (one per display for overlays) | In-page only | In-app only |
| Windows.Graphics.Capture + D3D11 + Media Foundation + WASAPI | Native recording | FFmpeg (`gdigrab`/`ddagrab`, `avfoundation`, `x11grab`) + `getDisplayMedia`/MediaRecorder fallback; system audio on macOS needs ScreenCaptureKit (macOS 13+) | `getDisplayMedia` + MediaRecorder (WebM), optional ffmpeg.wasm for GIF/MP4 | Android MediaProjection + MediaRecorder; iOS ReplayKit (in-app or broadcast extension) |
| `Windows.Media.Ocr` | OCR | Tesseract (WASM, all OSes) + optional native (Windows OCR via WinRT helper, macOS Vision helper) | Tesseract WASM | ML Kit (Android) / Vision (iOS) |
| ONNX Runtime DirectML | Background removal | `onnxruntime-node` (CPU; DirectML/CoreML execution providers optional) | `onnxruntime-web` (WASM/WebGPU) | `onnxruntime-react-native` |
| ZXing.Net | QR encode/decode | Pure JS (`qrcode` generator, `zxing-wasm`/`jsQR` decoder) in core | Same | Same + camera scanner |
| SkiaSharp | All drawing and effects | CanvasKit (renderer WebGL; Node CPU in a utility process) | CanvasKit | react-native-skia |
| Clipboard (Win32 formats, image + file drop list) | Copy image/file/path/text, clipboard upload | Electron `clipboard` (image, text, HTML; file lists need per-OS formats: `public.file-url` macOS, `CF_HDROP` Windows → native helper) | Async Clipboard API (images: PNG only) | `expo-clipboard` / native |
| Tray icon, taskbar progress, jump list | Tray menu, progress | Electron `Tray`, `setProgressBar`, `app.setJumpList` (Win), Dock menu/badge (macOS) | — | — |
| Registry, shell context menu, file associations, startup | Explorer "Upload with ShareX", `.sxcu`/`.sxie` association, run at startup | Installer verbs (NSIS), macOS Services/Share extension + `open-file`, `app.setLoginItemSettings`, Linux `.desktop` MIME | Web Share Target, File Handling API | Share extension (iOS), share intent (Android) |
| DPAPI | Secret fields | `safeStorage` (Keychain / DPAPI / libsecret) | Web Crypto non-extractable key + IndexedDB | Keychain / Keystore |
| SQLite (`Microsoft.Data.Sqlite`) | History | `better-sqlite3` (native, Electron rebuild) or `node:sqlite` when Electron's Node supports it | IndexedDB | `op-sqlite` / `expo-sqlite` |
| FluentFTP, SSH.NET | FTP/FTPS/SFTP uploads, remote storage browser | `basic-ftp`, `ssh2` (Node) | — (needs a proxy) | — (needs a proxy) |
| SMTP (Email uploader) | Email destination | `nodemailer` | — (`mailto:` only) | Native mail composer |
| Printing | Send to printer | `webContents.print` | `window.print` | `expo-print` |
| Sounds | Capture/task/error sounds | `<audio>` in a hidden window or main-process player | `<audio>` | `expo-av` |
| ICMP ping | Network monitor | Native (`ping` process via adapter) | — | — |

### 7.2 Capability table (proposed; spikes confirm)

| Capability | Windows | macOS | Linux X11 | Linux Wayland | Web | Android | iOS |
|---|---|---|---|---|---|---|---|
| Fullscreen/monitor capture | full | full (permission) | full | portal (prompt) | prompt per capture | MediaProjection (prompt) | none |
| Region capture with frozen overlay | full | full | full | partial (portal screenshot then overlay) | within captured frame | within captured frame | on imported image only |
| Window capture + detection | full | full | full | none | none | none | none |
| Scrolling capture | full | full (Accessibility) | partial | none | none | none | none |
| Global hotkeys | full | full | full | partial (portal) | none | none | none |
| Screen recording (video) | full | full | full | portal/WebRTC | WebM | full | ReplayKit (in-app/broadcast) |
| GIF recording | full | full | full | partial | via ffmpeg.wasm | full | partial |
| System audio in recordings | full | macOS 13+ | PulseAudio/PipeWire | PipeWire | tab audio only | Android 10+ | broadcast only |
| Pin to screen, ruler, mouse highlighter, screen color picker | full | full | full | partial | none | none | none |
| Image editor, effects, beautifier, image tools | full | full | full | full | full | full | full |
| HTTP uploaders, shorteners, custom uploaders | full | full | full | full | full (CORS permitting) | full | full |
| FTP/SFTP/SMTP | full | full | full | full | none | none | none |
| OCR | full | full | full | full | full (WASM) | full | full |
| Background removal | full | full | full | full | full (WASM/WebGPU) | partial (model size) | partial |
| History | full | full | full | full | full (IndexedDB) | full | full |
| Share-sheet / Explorer integration | Explorer verbs | Services + Share extension | `.desktop` | `.desktop` | Share Target | share intent | share extension |

### 7.3 Electron vs alternatives for desktop

| Option | For | Against | Verdict |
|---|---|---|---|
| **Electron** | Same stack as GitExt (reuse harness, protocol, build, signing knowledge); CanvasKit WebGL in renderer; `desktopCapturer`, `globalShortcut`, `Tray`, `safeStorage` built in; Playwright `_electron` E2E | ~150 MB install; overlay windows per display need care (Linux compositors) | **Chosen** (consistent with GitExt; ADR 0003) |
| Tauri 2 | Small binaries, Rust access to native capture | Different stack from GitExt; WebKitGTK/WKWebView differences hurt canvas parity; E2E tooling weaker | Rejected for v1 |
| Keep Avalonia (.NET) | Code already exists | Not the requested stack; no shared TS core with web/mobile | Rejected |

---

## 8. Mapping to the new structure

### 8.1 Packages and apps

| Original | New home |
|---|---|
| `ShareX` logic (`TaskSettings`, `WorkerTask`, `TaskManager`, `TaskHelpers` job logic, `UploadManager`, `HotkeyManager` model, `WatchFolder*`, `RecentTaskManager`, `CleanupManager`, `ShareXCLIManager`, `UploadInfoParser`, `QuickTaskInfo`) | `@sharex/core` (`domain`, `features`, `services`) |
| `ShareX` windows and integrations | `@sharex/ui-dom` screens + `apps/desktop` shell |
| `ShareX.HelpersLib` pure parts (name parser, colors, GIF, hashing, URL helpers, MIME, zip model, settings base) | `@sharex/core` (`formats`, `features`) |
| `ShareX.HelpersLib` platform parts (clipboard, input, native methods, print, DPAPI, registry, single instance, FFmpeg CLI process) | Interfaces in core + adapters in `@sharex/node` / `apps/desktop` |
| `ShareX.UploadersLib` (all uploaders, custom uploader engine, OAuth logic) | `@sharex/core/features/uploaders` over `HttpClient`, `FtpClient`, `SftpClient`, `SmtpClient`, `OAuthRedirectReceiver` |
| `ShareX.ImageEditor` core (`EditorCore`, annotations, history, effects) | `@sharex/core/features/editor` + `features/image-effects` over `Raster` |
| `ShareX.ImageEditor` presentation | `@sharex/ui-dom/editor` (DOM) and `apps/mobile/src/editor` (native) |
| `ShareX.ImageEffectsLib` | `@sharex/core/features/image-effects/legacy` (preset compatibility) |
| `ShareX.ScreenCaptureLib` logic (region options, window rectangle list, scrolling stitch, FFmpeg options/args) | `@sharex/core/features/{capture,scrolling-capture,recording}` |
| `ShareX.ScreenCaptureLib` windows | `@sharex/ui-dom/capture` (overlay renders inside desktop overlay windows) |
| `ShareX.ScreenRecordingLib` | Replaced by `ScreenRecorder` adapters (FFmpeg on desktop; MediaRecorder; MediaProjection) |
| `ShareX.Tools` logic | `@sharex/core/features/tools/*` |
| `ShareX.Tools` windows | `@sharex/ui-dom/tools/*` |
| `ShareX.HistoryLib` | `@sharex/core/features/history` + `HistoryStore` adapters; windows in `ui-dom` |
| `ShareX.Avalonia` theme, icons | `@sharex/tokens` + Lucide (`lucide-react`, already the original's icon set) |
| `ShareX.NativeMessagingHost` | `apps/desktop` native-messaging host entry (Node script registered with browsers) |
| `ShareX.Steam`, `ShareX.Setup` | Out of scope (electron-builder replaces Setup; Steam later by decision) |

### 8.2 The `Raster` interface (Skia-shaped)

Core never imports CanvasKit or react-native-skia. It receives a `Raster` object exposing the subset of the
CanvasKit API the effects, annotations, encoders and editor need (surfaces, images from/to RGBA and encoded bytes,
canvas draw calls, paints, paths, shaders, image filters, color filters, fonts/text). `@sharex/canvaskit`
implements it with CanvasKit (Node + browser); `apps/mobile` implements it with react-native-skia (whose JS API
mirrors CanvasKit, so the adapter is thin). Pure per-pixel effects (most "Adjustments", many "Filters") operate on
`RgbaImage { width, height, data: Uint8ClampedArray }` and need no backend at all, which also makes them easy to
golden-test.

### 8.3 Core layers (adapted from GitExt)

```
stores/ (+ wiring/)  →  services/  →  features/  →  formats/  →  domain/
                     interfaces/, errors/, log/   ← importable from every layer
                     testing/                      ← importable only from tests
```

`formats/` replaces GitExt's `git/`: pure codecs and argv builders (ShareX JSON conventions, `.sxcu`, `.sxie`,
`.sxb`, history JSON/XML, name-pattern grammar, FFmpeg `ArgumentBuilder`, image container metadata readers, GIF
encoder, multipart/form encoding, AWS SigV4, OAuth 1 signatures).

### 8.4 Desktop process model

- **Main (Node):** composition root, services, task queue, hotkeys, tray, OS integration, adapters (`@sharex/node`).
- **Imaging utility process:** CanvasKit CPU backend for pipeline imaging (effects, beautify, watermark, encode,
  thumbnails, GIF), so heavy pixel work never blocks main. Same `Raster` interface.
- **Renderer (React, sandboxed):** main window, settings, editor (CanvasKit WebGL), tools.
- **Overlay windows:** one transparent, frameless, always-on-top window per display for region capture, screen
  color picker, ruler, pin-to-screen; they render `ui-dom` overlay screens and return results through the protocol.
- **Helpers:** FFmpeg (downloaded on demand like the original), optional native helper for window enumeration,
  input synthesis, file-list clipboard and DPAPI.

### 8.5 Interactive steps

Pipeline steps that need the user (§4.1) call a core `TaskInteraction` interface (the counterpart of GitExt's
`CredentialPrompter`): `chooseQuickTask`, `reviewAfterCapture`, `annotate`, `confirmBeforeUpload`,
`resolveFileExists`, `pickSavePath`, `confirmLargeFile`, `promptInput`, `showOutput`. Desktop answers through
renderer windows; web and mobile through in-app sheets; the CLI answers from flags or fails with a clear error.

### 8.6 Images across the protocol

Captures are large (a 5K display ≈ 60 MB RGBA). Frames cross processes as **encoded PNG bytes or shared
`ArrayBuffer`s by handle**, never JSON arrays. The protocol adds a binary frame kind (GitExt only had JSON frames).

---

## 9. Quality attributes and safety policies (ShareX-specific)

### 9.1 Priorities

1. **Never lose a capture** (§9.3).
2. **Privacy:** nothing is uploaded unless a workflow says so; secrets live in the OS store; logs are redacted.
3. **Functional parity** on desktop with the original.
4. **Capture latency:** hotkey → overlay visible < 150 ms; fullscreen capture → clipboard < 300 ms (1080p).
5. **Reuse across platforms** (core everywhere).
6. **Compatibility:** import existing ShareX settings, workflows, uploaders, history, `.sxcu`, `.sxie`.
7. **Native feel:** per-OS hotkeys, menus, permissions onboarding.

### 9.2 Performance budgets (proposed, verified in spikes)

| Budget | Target |
|---|---|
| Hotkey → region overlay painted (all displays) | < 150 ms (overlay windows pre-created and kept hidden) |
| Fullscreen 4K capture → PNG on clipboard | < 500 ms |
| Editor: 60 fps pan/zoom/draw on a 4K image | WebGL CanvasKit |
| Effect preview on a 1080p image | < 100 ms for adjustments, < 500 ms for heavy filters (worker) |
| Startup to tray | < 1.5 s |

### 9.3 Safety policies (counterpart of GitExt's "never lose user work")

| Situation | Policy (in core, never bypassed by UI) |
|---|---|
| Capture taken, later step fails (upload, editor crash, action error) | The encoded image is written to the screenshots folder (or a recovery folder if saving is off) **before** any upload or external action; the history entry keeps the local path |
| Upload fails | Retry per `MaxUploadFailRetry`; the task keeps the file and offers retry/upload-to-another-destination |
| `DeleteFile` after-capture flag | Runs only after every other step finished; if an upload was requested and failed, the file is kept (documented deviation from the original, which deleted regardless) |
| File exists | `FileExistAction` (Ask/Overwrite/UniqueName/Cancel); never silent overwrite when `Ask` |
| Uploads disabled / multi-upload / large file | `DisableUpload`, `ShowMultiUploadWarning`, `ShowLargeFileSizeWarning` enforced in the service |
| Early URL copy | If the upload then fails, the early-copied URL is removed from the clipboard (original behaviour) |
| Abort recording | Confirmation when `ScreenRecordAskConfirmationOnAbort`; partial file deleted only on abort |
| Settings write | Atomic write (temp + rename) + per-save backup + weekly backup (original `SettingsBase` semantics) |

---

## 10. Risks

| Risk | Impact | Likelihood | Mitigation |
|---|---|---|---|
| Overlay windows across multiple monitors with mixed DPI behave differently per OS (Linux compositors, macOS Spaces/full-screen apps) | Region capture unusable | High | Spike S1 first; one window per display; pre-created hidden windows; per-OS E2E with fake displays |
| Wayland blocks global hotkeys, window lists and silent capture | Linux degraded | Certain | Capability data; portal-based fallback; X11 session recommended in docs |
| macOS permissions (Screen Recording, Accessibility, Input Monitoring) | Features silently fail | High | Permission checklist service (like GitExt's checklist), onboarding screen, `systemPreferences` checks |
| CanvasKit effect output differs from SkiaSharp (filters, text) | Effects look different | Medium | Golden images generated from the original app (tool in Phase 0); tolerance thresholds; port per-pixel code directly |
| ≈225 effects is a large port | Schedule | High | Batches by category; per-pixel effects are mechanical; agent-friendly cards |
| Native modules (`better-sqlite3`, `uiohook-napi`, `ssh2` crypto) and Electron rebuilds | Build friction | Medium | `@electron/rebuild` in CI; prefer pure-JS or N-API prebuilt modules; keep natives in `@sharex/node` |
| Dead upload services | Wasted work | High | Decision table D9; port the framework + live services first |
| Trademark/branding: "ShareX" is the upstream project name | Distribution conflict | Medium | GPL-3.0 allows the port; the product name is a decision (D2); scope `@sharex/*` is a working name |
| No original tests | Hidden behaviour differences | High | Fixture-capture tool in Phase 0 (run the original on Windows, export configs/history/outputs); behaviour tables in cards |

---

## 11. Decisions this research recommends (for the owner)

| # | Decision | Recommendation |
|---|---|---|
| R1 | License | GPL-3.0 (derivative of ShareX, GPL-3.0); keep license headers' attribution in `NOTICE` |
| R2 | Product name / package scope | Working name "ShareX" with scope `@sharex/*`; rename once if distributed publicly |
| R3 | Desktop stack | Electron (same as GitExt) |
| R4 | Imaging backend | CanvasKit + react-native-skia behind core's `Raster` interface |
| R5 | Order | Desktop (Win+macOS, Linux X11 best-effort) → web → mobile → CLI |
| R6 | Recording | FFmpeg CLI as the primary recorder on all desktops (argv built in core); MediaRecorder fallback; native recorders later |
| R7 | Secrets | Never in JSON; OS secret store; DPAPI import on Windows |
| R8 | History store | `better-sqlite3` on desktop with the original schema (import `History.db` by copying) |
| R9 | Dead destinations | Keep settings keys, implement only live services in v1 (list in plan D9) |
| R10 | Mobile toolchain | Expo (prebuild + config plugins) — share extensions, MediaProjection and Skia all have Expo paths |

## 12. Open questions

1. Is Linux an official target for v1 or best-effort (X11 only)?
2. Should the web app ship in v1 at all, or only after mobile?
3. Is a cloud/self-hosted "agent" needed (e.g. FTP/SFTP from web/mobile)? This research says no for v1.
4. Steam and Microsoft Store builds: in scope?
5. AI image analysis: keep all four providers, and which models by default?
6. Which effect set is canonical when the legacy `ImageEffectsLib` and the new editor effects overlap (e.g. both
   have Pixelate)? Recommendation: one implementation, legacy preset names mapped to it.
