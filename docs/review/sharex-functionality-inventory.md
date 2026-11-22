# ShareX functionality inventory (migration checklist)

A complete list of what the original ShareX 21 does (`$ORIG` = `docs/reseach/shareX_old/`, HEAD `f9607b8f8f`), read
from the source, with an ID per function so the migration can tick every item. Behaviour details are in
[`../flow/`](../flow/README.md); every persisted setting is in [`sharex-settings-reference.md`](sharex-settings-reference.md).
Design (look and layout) is out of scope here and will be refined later.

**Columns:** **ID** (stable, cite it in PRs) · **Function** · **Flow** (spec file §) · **Card** (plan card that
delivers it, `docs/plan/01-master-parity/`) · **Notes** (platform limits, deviations). Tick status lives in
`STATUS.md` (cards) and in the parity audit (P7-23), which walks this file row by row.

**Tests (D20):** every F-ID needs a unit test tagged `[F-…]`; every F-ID also needs a desktop E2E test tagged `[F-…]`
unless it is an internal mechanism with no user-visible effect — those are F-SET-05, F-SET-07, F-SET-12, F-CU-05,
F-CU-07, F-L10N-02, F-HIST-12 (unit-only). Ranges such as `F-PIPE-04..25` count each named item as its own ID.
Platform availability per area: architect §4.5.

## 0. Summary

| Area | IDs | Area | IDs |
|---|---|---|---|
| App lifecycle, policies, logging | 22 | Recording | 25 |
| Settings and data files | 20 | Scrolling, auto capture, watch folders | 14 |
| Workflows and hotkeys | 14 | Editor | 30 |
| Jobs (dispatch) | 81 jobs | Image effects, beautifier, pin, viewer | 13 (+283 effect classes: 232 editor + 51 legacy) |
| Capture | 20 | Tools | 32 |
| Region overlay | 22 | Integration (CLI, native messaging, shell, installer) | 13 |
| After-capture pipeline | 32 | Main window, tray, toolbars | 21 |
| Upload and after-upload | 39 | Destinations | 78 (F-DST-001..078, §9) |
| Custom uploaders and OAuth | 20 | Localization, theme, updates | 12 |
| Task queue, notifications, task actions | 30 | History | 12 |

---

## 1. App lifecycle, system policies, logging

| ID | Function | Flow | Card | Notes |
|---|---|---|---|---|
| F-APP-01 | Startup sequence (diagnostics, CLI parse, policies, personal folder, single instance, folders, settings, language, cleanup) | 01 §1 | P3-03, P1-23 | |
| F-APP-02 | Single instance with argument forwarding over a pipe; `-multi` bypass | 01 §1.7, §4 | P3-03 | |
| F-APP-03 | Forwarded args wait for readiness (5 s timeout) and pause during settings reload | 01 §4 | P3-03 | |
| F-APP-04 | Re-launch with no args re-shows tray icon and activates main window | 01 §4 | P3-03 | |
| F-APP-05 | Personal folder: sandbox / portable flag / `Portable` file / policy / `PersonalPath.cfg` / Documents | 01 §2 | P1-22, P3-03 | |
| F-APP-06 | `PersonalPath.cfg` migration from LocalAppData; edit from settings | 01 §2 | P1-22, P3-19 | |
| F-APP-07 | Sandbox mode (nothing persisted, no history) | 01 §2 | P1-22, P1-23 | |
| F-APP-08 | System policies: DisableUpdateCheck, DisableUpload, DisableLogging, PersonalPath | 01 §3 | P1-22 (add), P7-19 | Deviation X5 (per-OS policy source) |
| F-APP-09 | Start screen (first run, "don't show again") | 19 §3 | P3-23 | |
| F-APP-10 | Hidden hotkey host + tray created before main window | 01 §1.9 | P3-06 | |
| F-APP-11 | Show main window unless silent + tray (never invisible without tray) | 01 §1.9 | P3-07 | |
| F-APP-12 | Mouse highlighter auto-activate at startup | 15 §13 | P7-06 | |
| F-APP-13 | Actions toolbar at startup | 19 §4 | P7-12 | |
| F-APP-14 | Apply runtime settings (proxy, clipboard options, EXIF rotate, browser path, dev mode, tray, updates) | 01 §5 | P3-03 | |
| F-APP-15 | Exit: stop tasks, close windows, save settings synchronously, close history | 01 §6 | P3-03 | |
| F-APP-16 | Exit while recording → ask to abort, do not exit | 01 §6 | P6-03 | |
| F-APP-17 | `-AutoClose` exits when queue idle | 07 §3 | P1-25, P7-18 | |
| F-APP-18 | OS session end: register restart `-silent`, run close sequence | 01 §6 | P3-03 | Windows Restart Manager; macOS/Linux equivalents best-effort |
| F-APP-19 | Restart / restart as administrator (tray) | 01 §6, 19 §2 | P3-06 | Elevation is Windows-only |
| F-APP-20 | Main window close hides to tray, first-time balloon | 01 §7 | P3-07 | |
| F-APP-21 | Monthly log file `Logs/ShareX-Log-yyyy-MM.txt`; debug log window (copy, upload with warning) | 02 §9 | P1-04, P3-23 | Redaction added |
| F-APP-22 | Settings save failure toast with antivirus/Controlled Folder Access hint | 02 §5 | P1-23 | |

## 2. Settings and data files

| ID | Function | Flow | Card | Notes |
|---|---|---|---|---|
| F-SET-01 | `ApplicationConfig.json` (every key) | 02, settings ref | P1-15 | |
| F-SET-02 | `HotkeysConfig.json` workflows | 03 | P1-17 | |
| F-SET-03 | `UploadersConfig.json` (+ machine-specific `UploadersConfig-<machine>.json` copy-on-first-use) | 02 §3 | P1-19 | Secrets → OS store (X4) |
| F-SET-04 | Custom folders for uploaders/hotkeys config (`CustomUploadersConfigPath`, `CustomHotkeysConfigPath`) | 02 §1 | P1-23 | |
| F-SET-05 | Background loading of uploaders/hotkeys config with wait handles | 02 §1 | P1-23 | |
| F-SET-06 | Load fallback chain: file → `.temp` → per-save backup → newest weekly backup → defaults | 02 §2 | P1-23 | |
| F-SET-07 | Tolerant deserialization (bad enum value → default per property) | 02 §2 | P1-07 | |
| F-SET-08 | First-run / upgrade detection by `ApplicationVersion` | 02 §2 | P1-15 | |
| F-SET-09 | Upgrade migrations (14.1.2, 15.0.1, 16.0.2) and policy-based stripping of upload | 02 §4 | P1-15, P1-17 | |
| F-SET-10 | Atomic save via temp + JSON verify + replace with per-save backup | 02 §5 | P1-23 | |
| F-SET-11 | Weekly backups `Backup/<name>-yyyy-Www.json` | 02 §5 | P1-22, P1-23 | |
| F-SET-12 | HotkeysConfig cleanup (store only overridden sections) | 02 §5 | P1-16 | |
| F-SET-13 | Save triggers: settings windows, after task when idle, recorder bar, highlighter, exit | 02 §5 | P1-23 | |
| F-SET-14 | Export `.sxb` (configs, optional History.db) | 02 §6 | P1-23, P7-22 | Deviation X3 (secrets opt-in, encrypted) |
| F-SET-15 | Import `.sxb` (json/xml entries only, 1 GB cap) + reload | 02 §6 | P1-23, P7-22 | Original skips History.db — decide in P1-23 |
| F-SET-16 | Reset settings (delete files, reload defaults) | 02 §7 | P7-22 | |
| F-SET-17 | Startup cleanup: temp folder, backups and logs keep-count | 02 §7 | P1-22, P7-22 | |
| F-SET-18 | `History.json` → `History.db` migration | 02 §8 | P5-18 | |
| F-SET-19 | DPAPI-encrypted secret fields | 02 §2 | P5-22 | Windows-only decrypt on import |
| F-SET-20 | Import an existing ShareX installation (rebuild feature) | — | P1-32, P5-22 | New |

## 3. Workflows and hotkeys

| ID | Function | Flow | Card |
|---|---|---|---|
| F-HK-01 | Workflow = job + hotkey + task settings + description | 03 §1 | P1-17 |
| F-HK-02 | Effective ("safe") task settings per section `UseDefault*` | 03 §2 | P1-16 |
| F-HK-03 | Register all hotkeys; status Registered / Failed / NotConfigured | 03 §3 | P1-24, P3-08 |
| F-HK-04 | Failed hotkeys message (suppressed by `-NoHotkeys`) | 03 §3 | P1-24 |
| F-HK-05 | Disable/enable all hotkeys (keeps the DisableHotkeys workflow) + toast | 03 §3 | P1-24 |
| F-HK-06 | Ignore hotkeys while active window is fullscreen | 03 §3 | P1-24 |
| F-HK-07 | Hotkey repeat limit (`HotkeyRepeatLimit` ms, ≥ 200) | 03 §3 | P3-08, P1-15 |
| F-HK-08 | Ignore hotkeys while recording a new hotkey | 03 §3 | P3-20 |
| F-HK-09 | Hotkey settings window: add, remove, duplicate, move, change job, edit task settings, record, clear, reset | 03 §4 | P3-20 |
| F-HK-10 | Default workflows (PrtSc family) | 03 §5 | P1-18 (per-OS, X6) |
| F-HK-11 | Workflows menu (main + tray), only-show-edited option, "add workflows" entry | 03 §6 | P3-06, P3-07 |
| F-HK-12 | Run workflow from CLI `-workflow` | 18 §1 | P7-18 |
| F-HK-13 | Use workflow settings for CLI uploads `-task <workflow description>` (exact, case-sensitive; bare paths/URLs only) | 18 §1 | P7-18 |
| F-HK-14 | Workflows can own watch folders | 13 | P5-19 |

## 4. Jobs (81)

Every job and its handler are listed in [`../flow/04-job-dispatch.md`](../flow/04-job-dispatch.md). Card mapping:

| Job group | Jobs | Card(s) |
|---|---|---|
| Dispatch + capability gating | all | P1-26 |
| Upload (9) | FileUpload, FolderUpload, ClipboardUpload, ClipboardUploadWithContentViewer, UploadText, UploadURL, DragDropUpload, ShortenURL, StopUploads | P5-02, P5-17, P7-12 (drop window) |
| Capture (7) | PrintScreen, ActiveWindow, CustomWindow, ActiveMonitor, RectangleRegion, CustomRegion, LastRegion | P3-14 |
| Scrolling / auto (4) | ScrollingCapture, AutoCapture, StartAutoCapture, StopAutoCapture | P6-08, P6-09 |
| Record (11) | ScreenRecorder*, StartScreenRecorder*, Stop/Pause/AbortScreenRecording | P6-03, P6-04 |
| Screen tools | ColorPicker, ScreenColorPicker, Ruler, MouseHighlighter | P7-04, P7-05, P7-06 |
| Pin (5) | PinToScreen, PinToScreenFromScreen, PinToScreenFromClipboard, PinToScreenFromFile, PinToScreenCloseAll | P4-09 |
| Image (13) | ImageEditor, ImageBeautifier, ImageEffects, ImageViewer, BackgroundRemover, ImageComparer, IconConverter, ImageCombiner, ImageSplitter, ImageResizer, ImageConverter, ImageWatermark, ImageThumbnailer | P4-06, P4-07, P4-08, P4-10, P7-02, P7-09 |
| Video (4) | VideoConverter, VideoTrimmer, VideoThumbnailer, AnimatedGifTrimmer (the GIF maker and video player are menu-only tools, F-T-21/22) | P6-10..13 |
| Data (9) | AnalyzeImage, OCR, QRCode, QRCodeDecodeFromScreen, QRCodeScanRegion, HashCheck, Metadata, StripMetadata, IndexFolder | P7-01, P7-03, P7-07, P7-08 |
| System (7) | ClipboardViewer, BorderlessWindow, ActiveWindowBorderless, ActiveWindowTopMost, InspectWindow, NetworkMonitor, MonitorTest | P7-10, P7-11 |
| Other (8) | DisableHotkeys, OpenMainWindow, OpenScreenshotsFolder, OpenHistory, OpenImageHistory, ToggleActionsToolbar, ToggleTrayMenu, ExitShareX | P1-26, P3-06, P5-18, P7-12 |

## 5. Capture

| ID | Function | Flow | Card | Notes |
|---|---|---|---|---|
| F-CAP-01 | Screenshot delay (0–5 s presets, decimal setting) | 05 §1 | P3-14, P3-06 (menu) | |
| F-CAP-02 | Close active toast before capture (`ToastWindowAutoHide`) | 05 §1 | P3-14 | |
| F-CAP-03 | Hide desktop icons during capture | 05 §1 | P3-14 | Windows-only |
| F-CAP-04 | Hide main window during capture from main window menus | 05 §1 | P3-14 | |
| F-CAP-05 | Capture sound | 05 §1, 07 §6 | P3-17 | |
| F-CAP-06 | Fullscreen (virtual screen) | 05 §3 | P3-09, P3-14 | |
| F-CAP-07 | Monitor by index (menu) | 05 §3 | P3-14, P3-07 | |
| F-CAP-08 | Active monitor | 05 §3 | P3-14 | |
| F-CAP-09 | Window from list (restore/activate) | 05 §3 | P3-10, P3-14 | |
| F-CAP-10 | Active window | 05 §3 | P3-14 | |
| F-CAP-11 | Custom window by title | 05 §3 | P3-14 | |
| F-CAP-12 | Custom region rectangle | 05 §3 | P3-14 | |
| F-CAP-13 | Last region (in memory; overlay when none) | 05 §5 | P3-14 | |
| F-CAP-14 | Show cursor in capture | 05 §2 | P3-09 | |
| F-CAP-15 | Client-area window capture | 05 §2 | P3-10 | |
| F-CAP-16 | Transparent window capture (white/black alpha reconstruction) + shadow | 05 §3 | P2-20, P3-09 | Windows; macOS has native window alpha |
| F-CAP-17 | Auto-hide taskbar when it intersects the window | 05 §2 | P3-09 | Windows-only |
| F-CAP-18 | HDR → SDR color correction | 05 §2 | — | D11 (post-v1) |
| F-CAP-19 | Metadata: window title, process name (name patterns, tags) | 05 §7 | P3-10, P3-14 | |
| F-CAP-20 | `ImageEffectOnlyRegionCapture`, skip annotate after overlay annotation | 05 §1 | P1-20, P3-14 | |

## 6. Region capture overlay

| ID | Function | Flow | Card |
|---|---|---|---|
| F-RGN-01 | Frozen screenshot across all monitors (or active monitor mode) | 05 §4 | P3-11, P3-12 |
| F-RGN-02 | Cursor layer when ShowCursor | 05 §4 | P3-12 |
| F-RGN-03 | Window and control detection with hover highlight | 05 §4.1 | P3-10, P3-12 |
| F-RGN-04 | Drag to create; Shift = square; Ctrl = move while creating | 05 §4.1 | P3-12 |
| F-RGN-05 | Quick capture vs adjust mode with resize nodes, move | 05 §4.1 | P3-12 |
| F-RGN-06 | Double-click inside to confirm; Enter confirms | 05 §4.1 | P3-12 |
| F-RGN-07 | Space = fullscreen; `~` = monitor under cursor | 05 §4.1 | P3-12 |
| F-RGN-08 | Arrow keys move the mouse cursor (Shift ×10) | 05 §4.1 | P3-12 |
| F-RGN-09 | Delete clears selection; Esc order (annotation → selection → cancel) | 05 §4.1 | P3-12 |
| F-RGN-10 | Tab returns to region tool; Ctrl+H toggles toolbar | 05 §4.1 | P3-12, P3-13 |
| F-RGN-11 | Right-click action (default remove shape or cancel) | 05 §4.1 | P3-12 |
| F-RGN-12 | Middle-click action (default swap tool type) | 05 §4.1 | P3-12 |
| F-RGN-13 | X1/X2 actions (default fullscreen / active monitor) | 05 §4.1 | P3-12 |
| F-RGN-14 | Action CaptureLastRegion | 05 §5 | P3-12 |
| F-RGN-15 | Magnifier square/circle, size, pixel count, wheel adjusts | 05 §4.1 | P2-20, P3-12 |
| F-RGN-16 | Center / screen crosshair | 05 §4.1 | P3-12 |
| F-RGN-17 | Info text (custom format with color tokens) | 05 §4.1 | P1-09, P3-12 |
| F-RGN-18 | Background dim strength | 05 §4.1 | P3-12 |
| F-RGN-19 | Annotation toolbar in the overlay (editor tools) | 05 §4.1 | P3-13 |
| F-RGN-20 | Selection info label (size/position) | 05 §4.1 | P3-12 |
| F-RGN-21 | Result includes window info of the selection | 05 §4.1 | P3-12 |
| F-RGN-22 | Overlay reused for OCR / QR / analyze / pin / recorder / scrolling selection | 05 §6 | P3-11 |

## 7. After-capture pipeline (image tasks)

| ID | Function | Flow | Card |
|---|---|---|---|
| F-PIPE-01 | Quick task menu (presets, continue, edit menu, cancel) | 06 §1 | P3-18, P7-12 (editor) |
| F-PIPE-02 | After-capture window (preview, file name, tasks, destination, Continue / Copy / Cancel) | 06 §1 | P3-18 |
| F-PIPE-03 | Image task creation (file name from pattern) | 06 §1 | P3-15 |
| F-PIPE-04..25 | One row per `AfterCaptureTasks` flag: ShowQuickTaskMenu, ShowAfterCaptureWindow, BeautifyImage, AddImageEffects, AnnotateImage, CopyImageToClipboard, PinToScreen, SendImageToPrinter, SaveImageToFile, SaveImageToFileWithDialog, SaveThumbnailImageToFile, PerformActions, CopyFileToClipboard, CopyFilePathToClipboard, CopyFolderPathToClipboard, ShowInExplorer, AnalyzeImage, ScanQRCode, DoOCR, ShowBeforeUploadWindow, UploadImageToHost, DeleteFile | 06 §4, §7, §6 | P1-20, P3-15, P4-06, P4-08, P4-09, P5-02, P7-01, P7-03, P7-07, P7-13, P3-24 |
| F-PIPE-26 | Encoding: PNG (bit depth, filter, compression, strip color space), JPEG (quality, subsampling, white fill), GIF (quality), BMP (bit depth) | 06 §9 | P2-04, P2-05 |
| F-PIPE-27 | Auto-JPEG over size limit, auto quality search | 06 §9 | P2-04 |
| F-PIPE-28 | Screenshots folder: override, custom + secondary path, subfolder patterns (window variant) | 06 §8 | P1-22, P3-15 |
| F-PIPE-29 | File exists actions (Ask window, overwrite, unique, cancel) | 06 §10 | P3-15, P3-18 |
| F-PIPE-30 | Thumbnails (size, check size, suffix, JPEG 90) | 06 §11 | P2-16, P3-15 |
| F-PIPE-31 | Name pattern with persisted auto-increment, max lengths, time zone, window pattern | 06 §12 | P1-08 |
| F-PIPE-32 | Persist-before-risk (new) and DeleteFile-after-success (deviation) | 06 §5, §6 | P1-20 |

## 8. Upload and after-upload

| ID | Function | Flow | Card |
|---|---|---|---|
| F-UP-01 | Upload file(s) with dialog and remembered folder | 08 §1 | P5-17 |
| F-UP-02 | Upload folder (all files recursively) | 08 §1 | P5-17 |
| F-UP-03 | >10 files confirmation (`ShowMultiUploadWarning`) | 08 §1 | P5-02 |
| F-UP-04 | Data type by extension lists | 08 §1 | P1-20 |
| F-UP-05 | File name pattern for uploads (`FileUploadUseNamePattern`) | 08 §1 | P5-02 |
| F-UP-06 | Process images during file upload (full pipeline) | 08 §1 | P5-02 |
| F-UP-07 | Clipboard upload (image / text / files) with retry dialog | 08 §2 | P5-17 |
| F-UP-08 | Process images during clipboard upload switch | 08 §2 | P5-02 |
| F-UP-09 | Clipboard URL → upload contents / shorten / share | 08 §2 | P5-02 |
| F-UP-10 | Clipboard folder path → index and upload | 08 §2 | P5-02, P7-08 |
| F-UP-11 | Clipboard content viewer window (+ don't show again) | 08 §2 | P5-17 |
| F-UP-12 | Custom text wrapper (`TextCustom`, HTML-encode input) | 08 §3 | P5-02 |
| F-UP-13 | Text upload dialog | 08 §3 | P5-17 |
| F-UP-14 | Save text task as file | 08 §3 | P5-02 |
| F-UP-15 | URL upload dialog (clipboard prefill) → download + upload | 08 §4 | P5-17 |
| F-UP-16 | Download task: server file name, file-exists rule | 08 §4 | P5-02 |
| F-UP-17 | Shorten URL dialog / task | 08 §5 | P5-17, P5-13 |
| F-UP-18 | Share URL task (silent completion) | 08 §5 | P5-14 |
| F-UP-19 | Drag-and-drop on main window (files, image, text) | 08, 19 §1 | P3-07, P5-17 |
| F-UP-20 | Large file warning (MB/MiB, don't show again) | 08 §6 | P5-02 |
| F-UP-21 | Before-upload window (valid destinations for the data type) | 08 §6 | P5-17 |
| F-UP-22 | Uploader filters by extension | 08 §6.1 | P5-01 |
| F-UP-23 | Destination by data type incl. "File uploader" redirect | 08 §6.1 | P5-02 |
| F-UP-24 | Invalid config → error + open destination settings at that service | 08 §6.1 | P5-02, P5-15 |
| F-UP-25 | FTP / custom uploader index overrides | 10 §2 | P5-02 |
| F-UP-26 | Buffer size (`BufferSizePower`), progress | 08 §6.1 | P5-03 |
| F-UP-27 | Early URL copy (S3, Azure, GCS, FTP, SFTP) and clear on failure | 08 §6.1, 06 §6 | P5-02 |
| F-UP-28 | Remove bidi characters; replace problematic characters | 08 §6.1 | P5-02 |
| F-UP-29 | Retry `MaxUploadFailRetry` with 1 s pause | 08 §6 | P5-02 |
| F-UP-30 | Auto-clear clipboard before upload jobs | 06 §3 | P5-02 |
| F-UP-31..36 | After-upload flags: ShowAfterUploadWindow, UseURLShortener, ShareURL, CopyURLToClipboard, OpenURL, ShowQRCode | 08 §7 | P5-02, P5-17, P7-07 |
| F-UP-37 | URL regex replace; force HTTPS; auto-shorten by length | 08 §7 | P5-02 |
| F-UP-38 | Clipboard / open-URL / toast content formats with upload-info tokens | 08 §8 | P1-09 |
| F-UP-39 | Upload disabled (setting or policy) messages | 06 §2 | P5-02 |

## 9. Destinations (78)

One row per original enum value (`ImageDestination` 8, `TextDestination` 12, `FileDestination` 31, `UrlShortenerType` 14,
`URLSharingServices` 13). The registry id is namespaced by kind because enum names collide across kinds (P5-01).
Status "verify" / "probe" = to be confirmed in the P5-01 audit (D9), which also records per-row platforms (W/M/C),
`needs`, `corsSafe`, HTTPS and fallback. Every destination keeps its settings keys for lossless import. Must-match
behaviours per service are listed in the owning card. Out of scope: the 11 orphan legacy classes with no enum value
(D11). The remote storage browser over S3 / FTP / SFTP accounts is F-T-31 (P5-20).

| ID | Kind | Registry id | Original class | Flow | Card | Status |
|---|---|---|---|---|---|---|
| F-DST-001 | Image | `image:Imgur` | `Imgur` | 10 §4, 08 §6.1 | P5-06 | live (verify); PIN OAuth |
| F-DST-002 | Image | `image:ImageShack` | `ImageShackUploader` | 10 §4, 08 §6.1 | P5-06 | D9 candidate |
| F-DST-003 | Image | `image:Flickr` | `FlickrUploader` | 10 §4, 08 §6.1 | P5-06 | live (verify); OAuth 1 |
| F-DST-004 | Image | `image:Photobucket` | `Photobucket` | 10 §4, 08 §6.1 | P5-06 | D9 candidate; OAuth 1 |
| F-DST-005 | Image | `image:Chevereto` | `CheveretoUploader` | 10 §4, 08 §6.1 | P5-06 | live (self-hosted) |
| F-DST-006 | Image | `image:Vgyme` | `VgymeUploader` | 10 §4, 08 §6.1 | P5-06 | live (verify) |
| F-DST-007 | Image | `image:CustomImageUploader` | `CustomImageUploader` | 10 §4, 08 §6.1 | P5-05 | live |
| F-DST-008 | Image | `image:FileUploader` | `(redirect to the file destination)` | 10 §4, 08 §6.1 | P5-02 | n/a |
| F-DST-009 | Text | `text:Pastebin` | `Pastebin` | 10 §4, 08 §6.1 | P5-07 | live (verify) |
| F-DST-010 | Text | `text:Paste2` | `Paste2` | 10 §4, 08 §6.1 | P5-07 | D9 candidate |
| F-DST-011 | Text | `text:Slexy` | `Slexy` | 10 §4, 08 §6.1 | P5-07 | D9 candidate |
| F-DST-012 | Text | `text:Paste_ee` | `Paste_ee` | 10 §4, 08 §6.1 | P5-07 | live (verify) |
| F-DST-013 | Text | `text:Gist` | `GitHubGist` | 10 §4, 08 §6.1 | P5-07 | live (verify); paste-code OAuth |
| F-DST-014 | Text | `text:Upaste` | `Upaste` | 10 §4, 08 §6.1 | P5-07 | D9 candidate |
| F-DST-015 | Text | `text:Hastebin` | `Hastebin` | 10 §4, 08 §6.1 | P5-07 | probe (token now required on hastebin.com) |
| F-DST-016 | Text | `text:OneTimeSecret` | `OneTimeSecret` | 10 §4, 08 §6.1 | P5-07 | live (verify) |
| F-DST-017 | Text | `text:Pastie` | `Pastie` | 10 §4, 08 §6.1 | P5-07 | D9 candidate |
| F-DST-018 | Text | `text:PrivateBin` | `PrivateBin` | 10 §4, 08 §6.1 | P5-07 | live (self-hosted) |
| F-DST-019 | Text | `text:CustomTextUploader` | `CustomTextUploader` | 10 §4, 08 §6.1 | P5-05 | live |
| F-DST-020 | Text | `text:FileUploader` | `(redirect to the file destination)` | 10 §4, 08 §6.1 | P5-02 | n/a |
| F-DST-021 | File | `file:Dropbox` | `Dropbox` | 10 §4, 08 §6.1 | P5-08 | live (verify); paste-code OAuth |
| F-DST-022 | File | `file:FTP` | `FTP / SFTP` | 10 §4, 08 §6.1 | P5-11 | live (user server); desktop/CLI |
| F-DST-023 | File | `file:OneDrive` | `OneDrive` | 10 §4, 08 §6.1 | P5-08 | live (verify); paste-code + PKCE |
| F-DST-024 | File | `file:GoogleDrive` | `GoogleDrive` | 10 §4, 08 §6.1 | P5-08 | live (verify); loopback OAuth |
| F-DST-025 | File | `file:Puush` | `Puush` | 10 §4, 08 §6.1 | P5-10b | probe |
| F-DST-026 | File | `file:Box` | `Box` | 10 §4, 08 §6.1 | P5-08 | live (verify); paste-code OAuth |
| F-DST-027 | File | `file:Mega` | `Mega` | 10 §4, 08 §6.1 | P5-10b | live (verify); 2FA |
| F-DST-028 | File | `file:AmazonS3` | `AmazonS3` | 10 §4, 08 §6.1 | P5-09 | live |
| F-DST-029 | File | `file:GoogleCloudStorage` | `GoogleCloudStorage` | 10 §4, 08 §6.1 | P5-09 | live (verify); loopback OAuth |
| F-DST-030 | File | `file:AzureStorage` | `AzureStorage` | 10 §4, 08 §6.1 | P5-09 | live |
| F-DST-031 | File | `file:BackblazeB2` | `BackblazeB2` | 10 §4, 08 §6.1 | P5-09 | live |
| F-DST-032 | File | `file:OwnCloud` | `OwnCloud` | 10 §4, 08 §6.1 | P5-10a | live (self-hosted) |
| F-DST-033 | File | `file:Immich` | `Immich` | 10 §4, 08 §6.1 | P5-10a | live (self-hosted) |
| F-DST-034 | File | `file:MediaFire` | `MediaFire` | 10 §4, 08 §6.1 | P5-10b | probe |
| F-DST-035 | File | `file:Pushbullet` | `Pushbullet` | 10 §4, 08 §6.1 | P5-10b | live (verify) |
| F-DST-036 | File | `file:SendSpace` | `SendSpace` | 10 §4, 08 §6.1 | P5-10b | probe |
| F-DST-037 | File | `file:Localhostr` | `Hostr` | 10 §4, 08 §6.1 | P5-10b | D9 candidate |
| F-DST-038 | File | `file:Lambda` | `Lambda` | 10 §4, 08 §6.1 | P5-10a | probe |
| F-DST-039 | File | `file:ImgFish` | `ImgFish` | 10 §4, 08 §6.1 | P5-10a | probe |
| F-DST-040 | File | `file:Pomf` | `PomfUploader` | 10 §4, 08 §6.1 | P5-10a | live (user host) |
| F-DST-041 | File | `file:Uguu` | `Uguu` | 10 §4, 08 §6.1 | P5-10a | probe |
| F-DST-042 | File | `file:Seafile` | `Seafile` | 10 §4, 08 §6.1 | P5-10a | live (self-hosted) |
| F-DST-043 | File | `file:Streamable` | `Streamable` | 10 §4, 08 §6.1 | P5-10a | probe |
| F-DST-044 | File | `file:Sul` | `SulUploader` | 10 §4, 08 §6.1 | P5-10a | live (verify) |
| F-DST-045 | File | `file:Lithiio` | `LobFile` | 10 §4, 08 §6.1 | P5-10a | probe |
| F-DST-046 | File | `file:Transfersh` | `Transfersh` | 10 §4, 08 §6.1 | P5-10a | probe |
| F-DST-047 | File | `file:Plik` | `Plik` | 10 §4, 08 §6.1 | P5-10a | live (self-hosted) |
| F-DST-048 | File | `file:YouTube` | `YouTube` | 10 §4, 08 §6.1 | P5-12 | live (verify); loopback OAuth |
| F-DST-049 | File | `file:SharedFolder` | `SharedFolderUploader` | 10 §4, 08 §6.1 | P5-12 | live; desktop/CLI (`fs.write-path`) |
| F-DST-050 | File | `file:Email` | `Email` | 10 §4, 08 §6.1 | P5-12 | live; SMTP, desktop/CLI |
| F-DST-051 | File | `file:CustomFileUploader` | `CustomFileUploader` | 10 §4, 08 §6.1 | P5-05 | live |
| F-DST-052 | Shortener | `shortener:BITLY` | `BitlyURLShortener` | 10 §4, 08 §6.1 | P5-13 | live (verify); paste-code OAuth |
| F-DST-053 | Shortener | `shortener:ISGD` | `IsgdURLShortener` | 10 §4, 08 §6.1 | P5-13 | live (verify) |
| F-DST-054 | Shortener | `shortener:VGD` | `VgdURLShortener` | 10 §4, 08 §6.1 | P5-13 | live (verify) |
| F-DST-055 | Shortener | `shortener:TINYURL` | `TinyURLShortener` | 10 §4, 08 §6.1 | P5-13 | live (verify) |
| F-DST-056 | Shortener | `shortener:TURL` | `TurlURLShortener` | 10 §4, 08 §6.1 | P5-13 | D9 candidate |
| F-DST-057 | Shortener | `shortener:YOURLS` | `YourlsURLShortener` | 10 §4, 08 §6.1 | P5-13 | live (self-hosted) |
| F-DST-058 | Shortener | `shortener:QRnet` | `QRnetURLShortener` | 10 §4, 08 §6.1 | P5-13 | D9 candidate |
| F-DST-059 | Shortener | `shortener:VURL` | `VURLShortener` | 10 §4, 08 §6.1 | P5-13 | D9 candidate |
| F-DST-060 | Shortener | `shortener:TwoGP` | `TwoGPURLShortener` | 10 §4, 08 §6.1 | P5-13 | D9 candidate |
| F-DST-061 | Shortener | `shortener:Polr` | `PolrURLShortener` | 10 §4, 08 §6.1 | P5-13 | live (self-hosted) |
| F-DST-062 | Shortener | `shortener:FirebaseDynamicLinks` | `FirebaseDynamicLinksURLShortener` | 10 §4, 08 §6.1 | P5-13 | D9 (service shut down) |
| F-DST-063 | Shortener | `shortener:Kutt` | `KuttURLShortener` | 10 §4, 08 §6.1 | P5-13 | live (self-hosted) |
| F-DST-064 | Shortener | `shortener:ZeroWidthShortener` | `ZeroWidthURLShortener` | 10 §4, 08 §6.1 | P5-13 | live (verify) |
| F-DST-065 | Shortener | `shortener:CustomURLShortener` | `CustomURLShortener` | 10 §4, 08 §6.1 | P5-05 | live |
| F-DST-066 | Sharing | `sharing:Email` | `EmailSharingService` | 10 §4, 08 §6.1 | P5-14 | live; SMTP (mailto on web/mobile) |
| F-DST-067 | Sharing | `sharing:Facebook` | `FacebookSharingService` | 10 §4, 08 §6.1 | P5-14 | live (verify) |
| F-DST-068 | Sharing | `sharing:Reddit` | `RedditSharingService` | 10 §4, 08 §6.1 | P5-14 | live (verify) |
| F-DST-069 | Sharing | `sharing:Pinterest` | `PinterestSharingService` | 10 §4, 08 §6.1 | P5-14 | live (verify) |
| F-DST-070 | Sharing | `sharing:Tumblr` | `TumblrSharingService` | 10 §4, 08 §6.1 | P5-14 | live (verify) |
| F-DST-071 | Sharing | `sharing:LinkedIn` | `LinkedInSharingService` | 10 §4, 08 §6.1 | P5-14 | live (verify) |
| F-DST-072 | Sharing | `sharing:StumbleUpon` | `StumbleUponSharingService` | 10 §4, 08 §6.1 | P5-14 | D9 (dead) |
| F-DST-073 | Sharing | `sharing:Delicious` | `DeliciousSharingService` | 10 §4, 08 §6.1 | P5-14 | D9 (dead) |
| F-DST-074 | Sharing | `sharing:VK` | `VkSharingService` | 10 §4, 08 §6.1 | P5-14 | live (verify) |
| F-DST-075 | Sharing | `sharing:Pushbullet` | `PushbulletSharingService` | 10 §4, 08 §6.1 | P5-14 | live (verify) |
| F-DST-076 | Sharing | `sharing:GoogleImageSearch` | `GoogleLensSharingService` | 10 §4, 08 §6.1 | P5-14 | live (verify) |
| F-DST-077 | Sharing | `sharing:BingVisualSearch` | `BingVisualSearchSharingService` | 10 §4, 08 §6.1 | P5-14 | live (verify) |
| F-DST-078 | Sharing | `sharing:CustomURLSharingService` | `CustomURLSharingService` | 10 §4, 08 §6.1 | P5-05 | live |

## 10. Custom uploaders and OAuth

| ID | Function | Flow | Card |
|---|---|---|---|
| F-CU-01 | `.sxcu` model, all fields, conditional serialization | 09 §1 | P5-05 |
| F-CU-02 | Import with add/activate confirmations, default destination switch | 09 §2 | P5-16 |
| F-CU-03 | Import sources: file open/association, CLI `-CustomUploader`, drag-drop, clipboard, URL | 09 §2, §8 | P5-16, P7-16 |
| F-CU-04 | Body types multipart / form / JSON / XML / binary / none | 09 §3 | P5-05 |
| F-CU-05 | Syntax parser (nesting, escapes, params) | 09 §4 | P5-05 |
| F-CU-06 | Functions: response, responseurl, header, json, xml, regex, filename, input, random, select, inputbox/prompt, outputbox, base64 | 09 §5 | P5-05 |
| F-CU-07 | Name-parser tokens in templates (no file read for params/headers/args) | 09 §4 | P5-05 |
| F-CU-08 | Response mapping URL / thumbnail / deletion / error message; `{output:` optional URL | 09 §6 | P5-05 |
| F-CU-09 | Invalid JSON / parse error messages | 09 §6 | P5-05 |
| F-CU-10 | Backward compatibility (≤12.3.1 rejected, ≤13.7.1 syntax migration) | 09 §7 | P5-05 |
| F-CU-11 | Custom uploader settings window (list ops, editor, test per type, export) | 09 §8 | P5-16 |
| F-CU-12 | OAuth 2 loopback with state + PKCE, success page (Google Drive, YouTube, GCS) | 10 §4a | P5-04 |
| F-CU-13 | Token refresh before upload | 10 §4 | P5-04 |
| F-CU-14 | OAuth 1.0a with verifier paste (Flickr, Photobucket) | 10 §4d | P5-04 |
| F-CU-15 | Google OAuth (Drive, YouTube, GCS) | 10 §4 | P5-04 |
| F-CU-16 | Destination settings window (pages, accounts, tests) | 10 §3 | P5-15 |
| F-CU-17 | Config validation hides invalid destinations | 10 §1 | P5-01 |
| F-CU-18 | Debug test uploads (image, text, file, shortener, sharing) | 10 §5 | P3-23 (add) |
| F-CU-19 | OAuth 2 paste-code via the callback page (OneDrive with PKCE, Box, Dropbox, Gist, bit.ly; refresh or not per provider) | 10 §4b | P5-04, P5-04b |
| F-CU-20 | OAuth 2 PIN grant (Imgur), refresh and retry on invalid token | 10 §4c | P5-04 |

## 11. Task queue, notifications, task actions

| ID | Function | Flow | Card |
|---|---|---|---|
| F-TASK-01 | Task states and status texts | 07 §1 | P1-25 |
| F-TASK-02 | Concurrency `UploadLimit` (counts all working tasks) | 07 §2 | P1-25 |
| F-TASK-03 | Stop task / stop all / remove | 07 §4 | P1-25, P3-07 |
| F-TASK-04 | History append on completion (`HistorySaveTasks`, `HistoryCheckURL`) | 07 §3 | P1-27 |
| F-TASK-05 | Recent tasks (cap, persistence, main window rows, tray submenu) | 16 §4 | P1-27, P3-06 |
| F-TASK-06 | Error toast with first error; error sound | 07 §3 | P1-28, P3-17 |
| F-TASK-07 | Completion toast with `BalloonTipContentFormat`, fullscreen suppression | 07 §3 | P1-28, P3-17 |
| F-TASK-08 | Save settings after task when idle | 07 §3 | P1-23 |
| F-TASK-09 | Progress in window title, tray ring, taskbar | 07 §5 | P3-06, P3-07 |
| F-TASK-10 | Four sounds with custom files | 07 §6 | P3-17 |
| F-TASK-11 | Info toasts for tools/toggles | 07 §7 | P3-17 |
| F-TASK-12 | Toast: placement, size, duration, fade, hover pause, single active, buttons | 16 §1 | P3-17 |
| F-TASK-13..24 | Toast click actions (12): Close, Annotate, CopyImage, CopyFile, CopyFilePath, CopyUrl, OpenFile, OpenFolder, OpenUrl, Upload, PinToScreen, DeleteFile | 16 §1 | P3-17 |
| F-TASK-25 | Task open actions (URL variants, file, thumbnail, folder, default open) | 16 §2 | P3-07 |
| F-TASK-26 | Task copy actions (URLs, file, image, dimensions, text, thumbnail, HTML/forum/Markdown, path/name/folder, custom formats, default copy) | 16 §2 | P3-07 |
| F-TASK-27 | Task other actions (preview, errors, stop, re-upload, download, edit, trim video/GIF, beautify, effects, pin, delete files, shorten/share with chosen service, Google Lens, Bing, QR, analyze, OCR, resize, combine, show response, clear) | 16 §2 | P3-07, P5-17 |
| F-TASK-28 | Thumbnail view (size, title, click actions, multi-select) | 16 §2, 19 §1 | P3-07 |
| F-TASK-29 | Drag thumbnails out to other apps; drag onto another to combine | 19 §1 | P3-07 (add) |
| F-TASK-30 | After-upload window (formats, copy, open) | 16 §3 | P5-17 |

## 12. History

| ID | Function | Flow | Card |
|---|---|---|---|
| F-HIST-01 | SQLite store, original schema, async append | 17 §1 | P5-18 |
| F-HIST-02 | Tags (window title, process name, favorite, custom tag) | 17 §1 | P5-18 |
| F-HIST-03 | History window list, columns, preview | 17 §2 | P5-18 |
| F-HIST-04 | Search (incl. tags), filters (date, type, host, favorites, max count), advanced, reset | 17 §2 | P1-27, P5-18 |
| F-HIST-05 | Item actions (open/copy variants, upload, edit, trim, pin, analyze, view) | 17 §2 | P5-18 |
| F-HIST-06 | Rename file, edit item, edit tag, toggle favorite | 17 §2 | P5-18 |
| F-HIST-07 | Delete items and/or files with confirmation | 17 §2 | P5-18 |
| F-HIST-08 | Statistics (types, years, extensions, hosts) | 17 §2 | P5-18 (add) |
| F-HIST-09 | Import folder into history | 17 §2 | P5-18 (add) |
| F-HIST-10 | Remember search / window state | 17 §2 | P5-18 |
| F-HIST-11 | Image history grid, auto load more, missing-file filter, images only | 17 §3 | P5-18 |
| F-HIST-12 | Legacy JSON/XML readers | 17 §1 | P1-12 |

## 13. Screen recording

| ID | Function | Flow | Card |
|---|---|---|---|
| F-REC-01 | Start methods region / active window / custom region / last region | 11 §2 | P6-03 |
| F-REC-02 | Video vs GIF output, FPS vs GIF FPS | 11 §2 | P6-03 |
| F-REC-03 | Even-size rule; screen intersection | 11 §2 | P6-03 |
| F-REC-04 | Toggle start/stop by repeating the job | 11 §1 | P6-03 |
| F-REC-05 | Recording window: border, timer, buttons, labels, tray menu | 11 §5 | P6-04 |
| F-REC-06 | Start delay countdown | 11 §3 | P6-03, P6-04 |
| F-REC-07 | Fixed duration | 11 §3 | P6-03 |
| F-REC-08 | Pause/resume (segments + concat) | 11 §3 | P6-03 |
| F-REC-09 | Restart recording | 11 §5 | P6-03 |
| F-REC-10 | Abort with confirmation, output deleted | 11 §5 | P6-03 |
| F-REC-11 | Two-pass encoding (lossless intermediate), forced for animated codecs | 11 §3 | P6-03 |
| F-REC-12 | GIF palettegen/paletteuse (stats mode, dither, bayer scale) | 11 §3 | P1-13 |
| F-REC-13 | FFmpeg options (14 video codecs, 4 audio codecs, presets/tunes/bitrates/CRF/qscale) | 11 §3.1 | P1-13, P6-05 |
| F-REC-14 | Sources (screen grab, devices), user args | 11 §3.1 | P6-02, P6-05 |
| F-REC-15 | Custom FFmpeg command template with tokens | 11 §3.1 | P1-13, P6-05 |
| F-REC-16 | Cursor in recording | 11 §3 | P6-03 |
| F-REC-17 | Mouse highlighter during recording | 11 §3 | P6-03, P7-06 |
| F-REC-18 | System audio (default ON) + mic with gains | 11 §4, §7 | P6-06, P6-06a |
| F-REC-19 | Camera overlay (device, resolution, FPS, position, shape, width %, margin) | 11 §4, §7 | P6-06 |
| F-REC-20 | Video bitrate, hardware encoder requirement | 11 §7 | P6-06 |
| F-REC-21 | Setup bar before recording (native path in the original; every backend in the rebuild, X7) | 11 §4 | P6-04 |
| F-REC-22 | After recording: after-capture window → file task | 11 §6 | P6-03 |
| F-REC-23 | FFmpeg check (missing, 32-bit, both sources None) | 11 §2 | P6-01 |
| F-REC-24 | FFmpeg download/update — **rebuild-only** (X10): the original only reports a missing FFmpeg | 11 §2 | P6-01 |
| F-REC-25 | Audio-only recording (video source None + audio → m4a/opus/ogg/mp3) | 11 §3.1 | P6-03, P1-13 |

## 14. Scrolling capture, auto capture, watch folders

| ID | Function | Flow | Card |
|---|---|---|---|
| F-SCR-01 | Select window/region for scrolling | 12 §1 | P6-08 |
| F-SCR-02 | Start delay, auto scroll to top | 12 §1 | P6-08 |
| F-SCR-03 | Scroll methods wheel / down arrow / page down / scroll message, amount, delay | 12 §1 | P6-08 |
| F-SCR-04 | End on identical frames; stitching with ignore-bottom-edge | 12 §1 | P2-19 |
| F-SCR-05 | Region border during capture | 12 §1 | P6-08 |
| F-SCR-06 | Result preview, Upload / Copy, auto upload, options, help | 12 §1 | P6-08 |
| F-AUTO-01 | Auto capture window (region, repeat, minimize, wait uploads) | 12 §2 | P6-09 |
| F-AUTO-02 | Start/stop jobs without window | 12 §2 | P6-09 |
| F-AUTO-03 | Annotate removed from auto captures | 12 §2 | P6-09 |
| F-WF-01 | Watch folders per default/workflow settings | 13 §1–2 | P5-19 |
| F-WF-02 | Created-event only, filter, subdirectories | 13 §3 | P5-19 |
| F-WF-03 | Duplicate suppression 1 s; file-ready detection | 13 §3 | P5-19 |
| F-WF-04 | Move to screenshots folder | 13 §4 | P5-19 |
| F-WF-05 | Live update on settings change | 13 §2 | P5-19 |

## 15. Image editor

| ID | Function | Flow | Card |
|---|---|---|---|
| F-ED-01 | Modes: task annotate, task beautify, standalone (empty/file), beautifier tool | 14 §1 | P4-06 |
| F-ED-02 | Editor start screen (new, open, recent, paste) | 14 §1 | P4-06 |
| F-ED-03 | Host callbacks copy/save/save as/print/pin/upload/continue | 14 §2 | P4-06 |
| F-ED-04 | Exit confirmation when dirty; auto-close after task action; auto-copy | 14 §2 | P4-06 |
| F-ED-05..24 | Tools: select, rectangle, ellipse, line, arrow, freehand, text, speech balloon, step, emoji, image, cursor, crop, cut out, smart eraser, blur, pixelate, highlight, magnify, spotlight | 14 §3 | P2-17, P4-02, P4-03, P4-11 |
| F-ED-25 | Annotation commands (copy/cut/paste, duplicate, delete, z-order, clear, number counter) | 14 §3 | P2-18, P4-03 |
| F-ED-26 | Image commands (new, open, recent, paste, crop, cut out, auto crop, resize image/canvas, rotate 90/180/custom, flip, flatten) | 14 §3 | P2-18, P4-04 |
| F-ED-27 | Quick effects and full effects panel with live preview | 14 §3 | P4-05 |
| F-ED-28 | Zoom/pan/fit, toolbars/settings/effects panels, toolbar customization | 14 §3 | P4-01, P4-02 |
| F-ED-29 | Undo/redo history (50 mementos, 5 canvas snapshots) | 14 §3 | P2-18 |
| F-ED-30 | Keyboard shortcuts (verified list) and per-tool hotkeys | 14 §3 | P4-02, P4-03 |

## 16. Image effects, beautifier, pin to screen, image viewer

| ID | Function | Flow | Card |
|---|---|---|---|
| F-FX-01 | Editor effect catalog: 232 (adjustments 32, manipulations 34, drawings 13, filters 153) | 14 §3 | P2-07..P2-14 |
| F-FX-02 | Legacy `ImageEffectsLib` effects (51) ported 1:1 with every parameter; presets round-trip in the `$type` form (property-level fidelity, D15) | 14 §4 | P2-06, P2-15 |
| F-FX-03 | Presets (list, selected, random), dialog after capture | 14 §4 | P2-06, P4-07 |
| F-FX-04 | Effects tool window (source from file/clipboard, preview, save, upload) | 14 §4 | P4-07 |
| F-FX-05 | `.sxie` import (extract assets, open preset window, offer enabling effects) with the path, size and content guards of flow 14 §4 | 14 §4 | P2-06, P4-07 |
| F-FX-06 | `.sxie` packager | 14 §4 | P4-07 |
| F-BEA-01 | Beautifier = the editor's Background panel (type Gradient/Color/Transparent/Image/Wallpaper, gradient presets, margin, padding, smart padding, corner radius, shadow, output ratio; wallpaper **read**) | 14 §1, §3 | P2-16, P4-08 |
| F-PIN-01 | Pin startup window (screen region / clipboard / file) | 14 §5 | P4-09 |
| F-PIN-02 | Pin jobs (from screen at region location, clipboard, file, close all) | 14 §5 | P4-09 |
| F-PIN-03 | Pinned window: topmost, scale, opacity, HQ scaling, placement/offset, keep center, background, shadow, border | 14 §5 | P4-09 |
| F-PIN-04 | Interactions: drag, double-click minimize, wheel zoom, Ctrl+wheel opacity, middle reset, right close, arrows, Ctrl+C, +/- | 14 §5 | P4-09 |
| F-PIN-05 | Pin options window | 14 §5 | P4-09 |
| F-VIEW-01 | Image viewer (single, list with index, open; Ctrl+wheel zoom at the pointer, wheel/arrow navigation, Esc/Enter/Space close, close on focus loss) | 14 §6 | P4-10 |

## 17. Tools (32)

| ID | Tool | Functions | Flow | Card |
|---|---|---|---|---|
| F-T-01 | OCR | region/file/task sources, silent mode, `.txt` sidecar, languages, scale, single line, auto copy, service links editor | 15 §1 | P7-01 |
| F-T-02 | QR code | encode (preview, copy, save PNG/SVG, upload), decode (file, screen, region, multiple) | 15 §2 | P2-21, P7-07 |
| F-T-03 | Color picker | models, alpha, recent colors, eyedropper | 15 §3 | P7-04 |
| F-T-04 | Screen color picker | magnifier, info text, Format/FormatCtrl copy, toast | 15 §3 | P7-04 |
| F-T-05 | Hash checker | 6 algorithms, compare files/hash, progress, stop | 15 §4 | P2-25, P7-08 |
| F-T-06 | Metadata | read many containers, copy all, open URLs, strip with confirm; strip job in place | 15 §5 | P2-22, P7-08 |
| F-T-07 | Analyze image | 4 providers, models, custom URL, reasoning/verbosity, prompt presets, region/file, copy, auto start/copy, API keys, test (no streaming, no save) | 15 §6 | P7-03 |
| F-T-08 | Directory indexer | window (4 outputs, options, CSS, save, upload) and silent job | 15 §7 | P2-25, P7-08 |
| F-T-09 | Image combiner | list ops, orientation, alignment, space, wrap, autofill, preview → image task | 15 §8 | P2-23, P7-09 |
| F-T-10 | Image splitter | rows, columns, output folder | 15 §8 | P2-23, P7-09 |
| F-T-11 | Image resizer | Fill/Fit/Stretch, size, background, quality, PNG/JPEG, folder, name | 15 §8 | P2-23, P7-09 |
| F-T-12 | Image converter | PNG/JPEG/WebP/GIF/BMP with quality/compression/filter/subsampling/GIF quality, size preview | 15 §8 | P2-23, P7-09 |
| F-T-13 | Image watermark | text/image, size, color, scale, position, margin, opacity, rotation, preview | 15 §8 | P2-16, P7-09 |
| F-T-14 | Image thumbnailer | size, quality, folder, name | 15 §8 | P2-23, P7-09 |
| F-T-15 | Image comparer | Slider or DiffView mode, similarity | 15 §8 | P2-24, P7-09 |
| F-T-16 | Icon converter | ICO sizes 16–256, 8/32-bit, details, preview | 15 §8 | P2-24, P7-09 |
| F-T-17 | Background remover | user-supplied models folder, refresh, guide, device Auto/GPU/CPU, remove, save/save as | 15 §9 | P2-24, P7-02 |
| F-T-18 | Video converter | 15 codecs, quality/bitrate, custom args, progress, stop, auto open folder, error line | 15 §10 | P6-10 |
| F-T-19 | Video trimmer | timeline, start/end, step, play, export lossless/re-encode, reset | 15 §10 | P6-11 |
| F-T-20 | Video thumbnailer | count, random, sheet options, output location, upload thumbnails | 15 §10 | P6-12 |
| F-T-21 | Video player | open (Ctrl+O, drop), play/pause, seek ±5 s, volume, mute, step, fullscreen (F11/Alt+Enter) | 15 §10 | P6-11 |
| F-T-22 | Animated GIF maker | images, one global delay, loop/repeat, preview, create | 15 §10 | P6-13 |
| F-T-23 | Animated GIF trimmer | frames, start/end, step, play, export Lossless or Re-encode | 15 §10 | P6-13 |
| F-T-24 | Borderless window | pick window, remember title, exclude taskbar, auto close; active-window toggles | 15 §11 | P7-10 |
| F-T-25 | Inspect window | list, pick window/control, details, copy, always on top, opacity | 15 §11 | P7-10 |
| F-T-26 | Ruler | colour-run line measure, snapped rectangle, tolerance wheel, axis keys, remove/clear, copy | 15 §12 | P7-05 |
| F-T-27 | Mouse highlighter | hooks, modes, clicks, ripples, fade, auto activate | 15 §13 | P7-06 |
| F-T-28 | Clipboard viewer | formats, preview, refresh, clear | 15 §13 | P7-11 |
| F-T-29 | Monitor test | RGB, grayscale, gradient, pattern, motion/tearing | 15 §13 | P7-11 |
| F-T-30 | Network monitor | target, interval, latency stats, chart, event log, log file | 15 §13 | P7-11 |
| F-T-31 | Remote storage browser | providers, browse, sort, view, URLs, download, upload, folder, rename, delete | 15 §13 | P5-20 |
| F-T-32 | Actions (external programs) | filter, args tokens, output extension, hidden window, delete input, defaults | 15 §14 | P3-24 |

## 18. Integration

| ID | Function | Flow | Card | Notes |
|---|---|---|---|---|
| F-INT-01 | Startup-only flags (silent/s, multi/m, portable/p, sandbox, NoHotkeys, AutoClose; `-uninstall` is Steam-only, D11) | 18 §1 | P1-21, P7-18 | |
| F-INT-02 | Runtime commands (-CustomUploader, -ImageEffect, -<Job> [file], -workflow, -task, -NativeMessagingInput, bare paths/URLs) | 18 §1 | P1-21, P7-18 | |
| F-INT-03 | Native messaging host + 5 actions + default (data URL images) | 18 §2 | P7-17 | |
| F-INT-04 | Chrome / Firefox host registration | 18 §2 | P7-17 | |
| F-INT-05 | Explorer "Upload with ShareX" (files, folders) | 18 §3 | P7-16 | macOS/Linux equivalents |
| F-INT-06 | "Edit with ShareX" for images | 18 §3 | P7-16 | |
| F-INT-07 | Send To shortcut | 18 §3 | P7-16 | Windows-only |
| F-INT-08 | Run at startup (states incl. policy and user-disabled) | 18 §4 | P7-16 | |
| F-INT-09 | `.sxcu` / `.sxie` associations (+ re-register missing at startup, except portable) | 18 §5 | P7-16 | `.sxb` added by rebuild |
| F-INT-10 | Uninstall cleanup (installer-driven; X13) | 18 §6 | P7-20 | |
| F-INT-13 | Installer tasks: desktop shortcut, context menu, Send To, startup, browser support, "Disable Print Screen key for Snipping Tool"; update mode (`/UPDATE` skips tasks) and `/NORUN` | 03 §5, 18 §6 | P7-20 | Windows; per-OS equivalents |
| F-INT-11 | Steam launcher / show in app | 18 §7 | — | D11 out of scope |
| F-INT-12 | Microsoft Store build (startup task API) | 18 §4 | — | D11 out of scope |

## 19. Main window, tray, toolbars

| ID | Function | Flow | Card |
|---|---|---|---|
| F-UI-01 | Main navigation menu (all entries) | 19 §1 | P3-07 |
| F-UI-02 | Capture submenu incl. window list with icons, monitor list, show cursor toggle, delay presets | 19 §1 | P3-07 |
| F-UI-03 | Upload submenu | 19 §1 | P3-07, P5-17 |
| F-UI-04 | Tools submenu by category; hidden tools (`HiddenTools`) | 19 §1 | P3-07 (add HiddenTools) |
| F-UI-05 | After capture / after upload checkable menus (preset submenu) | 19 §1 | P3-07 |
| F-UI-06 | Destinations radio menus | 19 §1, 10 §2 | P5-15 |
| F-UI-07 | Debug menu, donate, social links, about | 19 §1 | P3-23 |
| F-UI-08 | Task list view and thumbnail view | 19 §1 | P3-07 |
| F-UI-09 | Hotkey hint when empty | 19 §1 | P3-07 |
| F-UI-10 | Theme toggle, always on top, window chrome | 19 §1 | P3-07, P7-15 |
| F-UI-11 | Remember position/size | 01 §7 | P3-07 |
| F-UI-12 | Tray icon (white variant, progress), visibility | 19 §2 | P3-06 |
| F-UI-13 | Tray left/double/middle click actions with timing | 19 §2 | P3-06 |
| F-UI-14 | Tray menu (all entries, auto-expand capture) | 19 §2 | P3-06 |
| F-UI-15 | Actions toolbar (jobs, move, lock, topmost, position, editor, run at startup) | 19 §4 | P7-12 |
| F-UI-16 | Drag-and-drop window (size, offset, alignment, opacities) | 19 §5 | P5-17 |
| F-UI-17 | About window (versions, licenses, links) | — | P3-23 |
| F-UI-18 | Application settings window (all pages + search) | settings ref | P3-19 |
| F-UI-19 | Task settings window (all pages, UseDefault toggles) | settings ref | P3-20 |
| F-UI-20 | Generic dialogs: message box, input box, output box, select box, error window with log link, print preview | — | P3-05, P3-18 |
| F-UI-21 | ShareX Clicker and shader easter eggs | — | — (D11) |

## 20. Localization, theme, updates

| ID | Function | Flow | Card |
|---|---|---|---|
| F-L10N-01 | 29 languages + automatic; live switch (deviation X11: the original needs a restart) | — | P0-19, P7-14 |
| F-L10N-02 | Translation validation scripts (English allow-list) | — | P0-19 |
| F-THEME-01 | Theme options (system/light/dark, accent, system accent) | — | P7-15 |
| F-UPD-01 | Update check with channels Release / PreRelease / Dev (flow 01 §8) | 01 §8 | P7-19 |
| F-UPD-02 | Auto update allowed unless policy | 01 §8 | P7-19 |
| F-UPD-03 | Update message window + downloader | 01 §8 | P7-19 |
| F-UPD-04 | Download dev build / AppVeyor build (debug) | 01 §8.9 | P7-19 (optional) |
| F-UPD-05 | FFmpeg update checker (dead code in the original; rebuild-only, X10) | 11 §2 | P6-01 |
| F-UPD-06 | Portable mode updates (open the release page) | 01 §8 | P7-19 |
| F-UPD-07 | Hourly auto-check from start; "No" stops checks for the session; no check while the update window is open (flow 01 §8) | 01 §8 | P7-19 |
| F-UPD-08 | Downloaded installer signature verified before running; silent install (`/UPDATE /SILENT`) (flow 01 §8) | 01 §8 | P7-19 |

## 21. Windows-specific behaviour and the rebuild's answer

| Original (Windows) | Rebuild |
|---|---|
| Registry policies | Per-OS policy source (X5) |
| DPAPI secrets | OS secret store; DPAPI import on Windows (X4) |
| Win32 hotkeys incl. PrtSc | `globalShortcut`, per-OS defaults (X6) |
| GDI/DXGI capture, HDR | Capture adapter per ADR 0016; HDR post-v1 |
| DWM frame bounds, EnumWindows, child controls | Native helper (ADR 0017) |
| Transparent capture via white/black backdrop | Same algorithm (P2-20) on Windows; native alpha on macOS where available |
| Taskbar auto-hide, desktop icons hide | Windows-only capabilities |
| Windows.Graphics.Capture + MF + WASAPI recorder | FFmpeg + MediaRecorder (X7) |
| Windows.Media.Ocr | Tesseract + native engines (X8) |
| ONNX DirectML | onnxruntime CPU/GPU EPs |
| Explorer verbs, Send To, file associations, StartupApproved | Installer verbs / macOS Services / Linux `.desktop` |
| Restart Manager | Best-effort per OS |
| Run as administrator | Windows-only menu item |

## 22. Original behaviours to decide on (found during this review)

| # | Behaviour in the original | Proposed handling | Where |
|---|---|---|---|
| Q1 | `DeleteFile` deletes even when the upload failed | Deviation X1 | P1-20 |
| Q2 | `.sxb` export contains secrets in plain text | Deviation X3 | P1-23 |
| Q3 | `.sxb` import ignores `History.db` although export can include it | Restore history on import when present (owner to confirm) | P1-23 |
| Q4 | Last region is kept only in memory (lost on restart), recorder region persists | Keep original; optionally persist (owner) | P3-14 |
| Q5 | `CaptureShadow` only affects transparent window capture | Keep original semantics | P3-09 |
| Q6 | `IndexFolder` job indexes silently and uploads, the menu item opens the indexer window | Keep both paths | P7-08 |
| Q7 | Folder upload uploads every file recursively (no zip) | Keep original (P5-02 step 4 fixed by review R7-10) | P5-02 |
| Q8 | `UploadLimit` limits all working tasks, not only uploads | Keep original | P1-25 |
| Q9 | Error sound is enabled by `PlaySoundAfterUpload` | Keep original | P3-17 |
| Q10 | A failed action (external program) is ignored unless the output file is missing | Keep original | P3-24 |
| Q11 | Thumbnails are always JPEG 90 with white background | Keep original | P2-16 |
| Q12 | Multi-upload threshold is fixed at 10 files | Keep original | P5-02 |
| Q13 | Native messaging writes the message to a temp file and relaunches the exe | Rebuild may pass it over IPC; keep the CLI flag for compatibility | P7-17 |
| Q14 | The after-upload window opens only inside the completion-toast branch (no toast → no window) | Keep original | P5-17 |
| Q15 | A custom uploader older than 12.3.1 stays unchanged in the list | Keep original; list it in the import report | P5-05 |

## 23. Plan updates required by this review

These items were missing or implicit in the plan and have been added to the cards (see the cards' **Steps**):

| Item | Card |
|---|---|
| System policies (DisableUpdateCheck/DisableUpload/DisableLogging/PersonalPath) with per-OS source | P1-22 |
| Debug test uploads (image/text/file/shortener/sharing) in the Debug menu | P3-23 |
| Main window: drag thumbnails out, drag-onto-combine, hidden tools, hotkey hint, screenshot-delay and show-cursor menus | P3-07 |
| History statistics and import-folder | P5-18 |
| `.sxb` import restores history decision (Q3) | P1-23 |
| Flow specs now live in `docs/flow/` (P0-13 delivered by this review; cards cite them) | P0-13 |
