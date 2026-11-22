# 03 · Settings: application settings, task settings, hotkey settings

Behaviour is specified in [`../../flow/02-settings-lifecycle.md`](../../flow/02-settings-lifecycle.md),
[`03-hotkeys-and-workflows.md`](../../flow/03-hotkeys-and-workflows.md) and the setting keys in
[`../../review/sharex-settings-reference.md`](../../review/sharex-settings-reference.md). This file describes **what each
settings screen contains**. Control outlines (every string, binding and range) are in
[`../catalog/`](../catalog/README.md). Entry format as in [`01-app-shell.md`](01-app-shell.md).

All three windows share one pattern, documented once in [`../components.md`](../components.md#settings-shell):
**settings shell** = left `SettingsNavigation` (tree of pages, icon + label, parent/child, search box) + right page host
(one scrolling page visible at a time) + optional status bar + **in-window editor overlays** (a dimmed scrim with a centred
card instead of a separate modal window). Pages are stacks of **cards** (section heading + rows). A row is
`label: control`; check boxes stand alone; hints are muted small text under the control.

---

## S-SET-01 · Application settings

- **Original:** `$ORIG/ShareX/Presentation/ApplicationSettings/{ApplicationSettingsWindow.axaml(.cs),ApplicationSettingsViewModel.cs}` · catalog: [`ApplicationSettingsWindow`](../catalog/ApplicationSettingsWindow.md), [`ApplicationSettingsViewModel`](../catalog/ApplicationSettingsViewModel.md)
- **Opens from:** main nav "Application settings…", tray menu, `OpenApplicationSettings`-style commands; singleton (re-activates if open).
- **Window:** title "ShareX - Application settings", 950 × 720, min 950 × 600, centred, resizable.
- **Purpose:** app-wide settings (`ApplicationConfig`), not per-task.

**Layout**

```
┌ ShareX - Application settings ─────────────────────────────────────────────────────────┐
│ [🔍 search]          │  <Page title with icon>                                           │
│ ⚙ General            │  ┌ Card heading ─────────────────────────────────────────────┐   │
│ 🎨 Theme             │  │ Label:            [control]                               │   │
│ 🔌 Integration       │  │ ☐ check box                                              │   │
│ 📁 Paths             │  └───────────────────────────────────────────────────────────┘   │
│ 🗄 Settings          │  ┌ Card … ┐                                                      │
│ 🖥 Main window       │                                                                   │
│ 📋 Clipboard formats │                                                                   │
│ ⬆ Upload             │                                                                   │
│ 🕘 History           │                                                                   │
│ 🖨 Print             │                                                                   │
│ 🌐 Proxy             │                                                                   │
│ 🎚 Advanced          │                                                                   │
├──────────────────────┴───────────────────────────────────────────────────────────────────┤
│ ↻ Restart ShareX to apply this change.  [Restart now]  (banner, only when needed)        │
│ [progress bar while busy]  status message                                                │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

**Pages** (navigation id → content). Icons are Lucide names.

| Page (id, icon) | Cards and controls |
|---|---|
| General (`general`, settings) | **Application:** Language combo (item = icon glyph or flag image + display name); ☐ Show tray icon; ☐ Minimize to tray on start (enabled only with tray); ☐ Show progress in tray icon; ☐ Show progress in taskbar button (enabled when the OS supports it); ☐ Use white ShareX icon; ☐ Remember main window position; ☐ Remember main window size. **Tray actions:** three combos of all jobs (`HotkeyType`) — "On tray icon double left click:", "On tray icon left click:", "On tray icon middle click:"; button "Edit quick task menu…" (opens S-SHELL-13). **Updates** (portable/store builds hide or disable): ☐ Automatically check for updates; "Update channel:" combo (Release/Pre-release/Dev); button "Install dev build…" (disabled while busy) |
| Theme (`theme`, palette) | **Application theme:** ☐ Follow system theme; "Theme:" combo (Dark/Light, hidden when following system). **Accent color:** ☐ Follow system accent color; "Accent color:" `ColorPickerDropdown` (hidden when following system) |
| Integration (`integration`, plug) | **Windows:** ☐ Start ShareX on Windows startup (text and enablement vary for Store/portable builds); ☐ Show "Upload with ShareX" button in Windows Explorer context menu; ☐ Show "Edit with ShareX" button in Windows Explorer context menu; ☐ Show ShareX in "Send to" menu (these three visible only on Windows). **Chrome extension:** ☐ Enable Chrome extension support; "Install ShareX Chrome extension…" (enabled when checked). **Firefox addon:** ☐ Enable Firefox addon support; "Install ShareX Firefox addon..." (enabled when checked). **Steam:** ☐ While ShareX is open, show "In-App" in Steam |
| Paths (`paths`, folder) | **ShareX personal folder:** text box + "Browse…" ("Choose ShareX personal folder path") + "Open…"; muted preview of the resolved path; hint "Changes to the personal folder are stored immediately and take effect after restart." **Screenshots folder:** ☐ Use custom screenshots folder; path text box + "Browse…"; "Sub folder pattern:" and "Sub folder pattern for window:" text boxes (right-click inserts name-pattern variables); resolved-path preview; "Open…" |
| Settings (`settings`, database_backup) | **Export and import:** warning text "Do not share an exported backup. It can contain private information such as account details and upload history."; ☐ Settings ☐ History (what to export); "Export…" (save picker "Export ShareX backup", `*.sxb`; disabled when nothing selected or busy), "Import…" (open picker), "Reset settings…" (confirm "Would you like to reset ShareX settings?"). **Automatic cleanup:** ☐ Automatically cleanup old backup files; ☐ Automatically cleanup old log files; "Number of files to keep:" 1–10000 |
| Main window (`main-window`, monitor) | **Thumbnail view:** ☐ Show title; "Title location:" combo (Top/Bottom); "Thumbnail size:" W × H (50–500 each) + "Reset"; "Thumbnail click action:" combo |
| Clipboard formats (`clipboard-formats`, clipboard_list) | Hint "These formats appear under the Copy submenu in the main window context menu."; list (two lines per item: description, format in mono/muted); "Add…", "Edit…", "Remove" (last two need a selection) → overlay **S-SET-01a** |
| Upload (`upload`, upload) | "Simultaneous upload limit:" 0–25 + hint "0 disables the limit"; "Buffer size:" combo (KiB powers of two); "Number of times to retry if upload fails:" 0–5 |
| History (`history`, history) | **History:** ☐ Save tasks to history; ☐ Only save if URL is not empty. **Recent tasks:** ☐ Save recent tasks; "Maximum number of tasks to save:" 1–10000; ☐ Show recent tasks in main window on startup; ☐ Show recent tasks in tray menu; ☐ In tray menu show most recent tasks first |
| Print (`print`, printer) | ☐ Don't show image print settings dialog; "Image print settings…" (opens S-COM print settings); ☐ Don't show Windows print dialog; "Default printer override:" text box (visible when the OS dialog is skipped) |
| Proxy (`proxy`, network) | "Proxy configuration:" combo (None/Manual/Automatic); "Username:", "Password:" (masked ●; enabled for Manual/Automatic); "Host:", "Port:" 0–65535 (enabled for Manual only) |
| Advanced (`advanced`, sliders_horizontal) | **Application:** ☐ Use binary units; ☐ Show the most recent task first; ☐ Show only customized workflows; ☐ Automatically expand the capture menu; "Browser path" text; ☐ Save settings after a task completes; ☐ Developer mode. **Hotkeys:** ☐ Disable hotkeys; ☐ Disable hotkeys in fullscreen applications; "Hotkey repeat interval (milliseconds)" ≥ 200. **Clipboard:** ☐ Show the clipboard content viewer; ☐ Fill the image background when copying; ☐ Use alternative image copying; ☐ Use alternative image retrieval. **Image:** ☐ Rotate images using EXIF orientation; ☐ Remove PNG color-space information. **Upload:** ☐ Disable uploads; ☐ Ignore emoji when URL encoding; ☐ Warn before uploading more than 10 files; "Large-file warning threshold (MB)" ≥ 0. **Paths:** ☐ Use a machine-specific uploaders configuration; "Custom uploaders configuration path"; "Custom hotkeys configuration path"; "Secondary screenshots path". **Drag and drop window:** "Drop window size" ≥ 1; "Drop window offset"; "Drop window position" combo (alignment); "Drop window opacity" 0–255; "Drop window hover opacity" 0–255 |

#### S-SET-01a · Clipboard format editor overlay

Scrim + card: icon clipboard_list, title "Add clipboard format" / "Edit
clipboard format", subtitle "Customize the text copied from completed uploads."; "Description" text box; "Format" multi-line
text box; hint "Right-click to insert a variable." (context menu: "Upload result" variables such as `$url`, `$shorturl`,
`$thumbnailurl`, `$deletionurl`, `$filepath`, `$filename`, plus name-pattern variables); muted line "Supported variables: {0}
and other variables such as {1} etc."; [Save] [Cancel].

- **States:** busy (export/import/dev-build check) shows the progress bar and disables Export/Import/Reset/Install dev build;
  status messages "Exporting backup…", "Backup exported to {0}", "Importing backup…", "Backup imported.", "Settings reset.";
  restart banner appears after changing language, personal folder, or other restart-only keys.
- **Keyboard:** standard tab order; Esc closes an open overlay (Cancel); Enter in single-line overlay fields = Save.
- **Rebuild notes:** keep page ids (deep links `settings://general` etc. used by other windows). Integration page becomes
  per-OS: Windows shell items / macOS Services + login item / Linux `.desktop` + autostart; Steam hidden everywhere (D11).
  **Integration toggles reflect OS state, not JSON keys**: each shows the live state (`Check*`) and changes it
  (`Create*`); they are not part of `.sxb` and the import report lists them as "re-apply on this machine".
  **Platform rule** (architect §4.5): a control whose feature is unsupported on this OS is **hidden**; one that is
  supported but unavailable right now is **disabled with a hint**. The rebuild adds "Import from an existing ShareX"
  (S-NEW-03) to the Settings page.
  Proxy password → `SecureStore` (X4). Backup export warns as today; secrets excluded unless opted in (X3).
- **Links:** flows 02, 19; inventory F-UI-18, F-SET-*, F-APP-*, F-THEME-*, F-INT-*, F-UPD-*; plan P3-19, P1-22, P7-15, P7-16, P7-19, P7-22.

---

## S-SET-02 · Task settings (default task and per-workflow)

- **Original:** `$ORIG/ShareX/Presentation/TaskSettings/{TaskSettingsWindow.axaml(.cs),TaskSettingsViewModel.cs,TaskSettingsPageBuilder.cs}`, `$ORIG/ShareX.Tools/Tools/MouseHighlighter/MouseHighlighterSettingsControl.cs` · catalog: [`TaskSettingsWindow`](../catalog/TaskSettingsWindow.md), [`TaskSettingsPageBuilder`](../catalog/TaskSettingsPageBuilder.md), [`TaskSettingsViewModel`](../catalog/TaskSettingsViewModel.md), [`MouseHighlighterSettingsControl`](../catalog/MouseHighlighterSettingsControl.md)
- **Opens from:** main nav "Task settings…" (default task settings), hotkey settings "Edit task…" / row pencil (workflow settings), workflow context menu, deep links from other screens (e.g. recorder bar → `capture-screen-recorder`, editor → `tools-image-editor`).
- **Window:** title "ShareX - Task settings" (default) or "ShareX - Task settings for {0}" (workflow name); 950 × 720, min 950 × 600, centred.
- **Purpose:** edit a `TaskSettings` object. For a workflow, each section (General, Image, Capture, Upload, Tools, Actions, Advanced) can be **overridden** or inherit from the default task settings.

**Navigation tree** (built in `TaskSettingsViewModel`):

```
Task (keyboard)                     ← only for workflows (not for default settings)
General (settings) ▸ Notifications (bell)
Image (image) ▸ Effects (wand_sparkles) · Thumbnail (images)
Capture (camera) ▸ Region capture (crop) · Screen recorder (video) · OCR (scan_text)
Upload (upload) ▸ File naming (file_pen) · Clipboard upload (clipboard) · Uploader filters (filter)
Tools (wrench) ▸ Image editor (image) · Mouse highlighter (mouse_pointer_click)
Actions (zap)
Watch folders (folder_search)
Advanced (sliders_horizontal)
```

**Override pattern.** For workflows, each parent page (General, Image, Capture, Upload, Tools, Actions, Advanced) starts
with an **override card**: check box "Override general settings" / "Override image settings" / … / "Override advanced
settings". Every following card on that page and its child pages is an `EnabledCard` — disabled (greyed) while the
override box is off, showing the inherited values. Default task settings hide the override cards. Watch folders has no
override (always per task).

**Pages**

| Page (id) | Cards and controls |
|---|---|
| Task (`task`) | **Task:** "Task:" task menu button (choose job from the categorised job menu); "Description:" text. **After capture tasks:** ☐ Override after capture tasks + flags menu button. **After upload tasks:** ☐ Override after upload tasks + flags menu button. **Destinations:** ☐ Override destinations + destinations menu button (image/text/file uploader, URL shortener, URL sharing service submenus). **Uploader accounts:** ☐ Override default FTP account + "FTP account:" combo; ☐ Override default custom uploader + "Custom uploader:" combo. **Screenshots folder:** ☐ Override screenshots folder + path box + "Browse…" |
| General (`general`) | Parent page: override card; **Upload result** destinations shortcut "Destinations…" |
| Notifications (`general-notifications`) | **Sounds:** ☐ Play sound after capture is made; ☐ Play sound after task is completed; ☐ Play sound after action is completed. **Toast notification:** ☐ Show toast notification after task is completed → options: "Duration (seconds):" 0–60 step 0.1; "Fade duration (seconds):" 0–10 step 0.1; "Placement:" combo (corners/edges); "Width:" 100–2000; "Height:" 50–2000; "Left/Right/Middle click action:" combos (`ToastClickAction`); "Notification button size:"; "Notification buttons:" "Configure…" → overlay **S-SET-02c**; ☐ Automatically hide on screen capture; ☐ Disable toast notifications on fullscreen. **Custom sounds:** four `SoundPath` rows (check + path + browse): Use custom capture sound / task completed sound / action completed sound / error sound |
| Image (`image`) | **Image quality:** "Image format:" combo (PNG/JPEG/GIF/BMP/TIFF); format-specific rows shown for the chosen format — "PNG bit depth:", "PNG compression level:", "PNG filter:"; "JPEG quality:" 0–100, "JPEG chroma subsampling:"; "GIF quality:"; "BMP bit depth:"; "If file exists:" combo (`FileExistAction`). **Automatic JPEG:** ☐ Use JPEG if image size is bigger than the specified size; "Size limit (kB):"; ☐ Adjust JPEG quality automatically to keep image size near the specified size |
| Effects (`image-effects`) | **Image effects:** ☐ Show image effects window after capture; ☐ Only apply effects to region capture; ☐ Use random image effect; "Image effects configuration…" (opens S-FX-01); hint "You can enable or disable image effects from After capture tasks → Add image effects." |
| Thumbnail (`image-thumbnail`) | **Thumbnail:** "Width:" / "Height:" 0–10000; "Thumbnail name:" text; "Preview:" live muted text `ImageName<suffix>.jpg` (default `ImageName-thumbnail.jpg`); ☐ Create thumbnail only if image is bigger than thumbnail size |
| Capture (`capture`) | **Screenshots:** ☐ Show cursor in screenshots; "Screenshot delay (seconds):" 0–60 step 0.1; ☐ Capture window with transparency; ☐ Capture window with shadow (enabled with transparency); "Shadow offset:"; ☐ Capture client area for window captures; ☐ Hide taskbar when it intersects a captured window; ☐ Automatically hide desktop icons; ☐ HDR screenshot color corrector. **Preconfigured region:** X/Y/W/H grid + "Select region…" (opens region overlay to pick). **Preconfigured window:** "Window title:" text |
| Region capture (`capture-region`) | **Selection:** ☐ Quick capture; ☐ Detect window regions; ☐ Also detect controls inside windows (enabled with detection); ☐ Restrict capture and cursor to the active monitor; "Background dim strength (%):" 0–100. **Mouse actions:** "Right click:", "Middle click:", "Mouse 4 click:", "Mouse 5 click:" combos (`RegionCaptureAction`). **Information and magnifier:** ☐ Show position and size info; ☐ Use custom info text + text box (right-click variables); ☐ Show magnifier near cursor; ☐ Use square magnifier; "Magnifier size:"; "Magnifier pixel count:"; ☐ Show center crosshair; ☐ Show screen-wide crosshair |
| Screen recorder (`capture-screen-recorder`) | **Built-in screen recorder:** ☐ Use built-in screen recorder. **Recording:** "Screen recording FPS:" 1–120; "GIF FPS:" 1–30 (60 in dev mode); ☐ Show cursor in recording; ☐ Automatically start mouse highlighter + "Mouse highlighter options…" (navigates to `tools-mouse-highlighter`); ☐ Show recording timer; ☐ Show recording toolbar button labels; ☐ Use start delay + "Start delay (seconds):"; ☐ Use fixed duration + "Duration (seconds):". **Encoding and capture:** ☐ Show recorder bar before recording; ☐ Require hardware video encoding; "Video bitrate (kbps):"; ☐ Record system audio + "System audio device:"; ☐ Record microphone + "Microphone:"; ☐ Record losslessly first, then apply encoding options; ☐ Ask for confirmation when aborting; "Screen recording options…" (FFmpeg window S-REC-03; shown when the built-in recorder is off). **Camera overlay:** ☐ Show camera overlay; "Camera:", "Capture resolution:", "Camera FPS:", "Placement:", "Width (% of recording):", "Shape:", "Margin (pixels):" |
| OCR (`capture-ocr`) | **Optical character recognition:** "Default language:" combo (placeholder "OCR languages are unavailable" when none); ☐ Process OCR silently; ☐ Automatically copy results to clipboard (enabled with silent); ☐ Close OCR window after opening service link; "OCR help…" (opens docs) |
| Upload (`upload`) | Parent page: override card |
| File naming (`upload-file-naming`) | **Name patterns:** "Capture or clipboard upload:" pattern box + "Preview:"; "Window capture:" pattern box + "Preview:" (right-click → variable menu); ☐ Use name pattern for file uploads; ☐ Replace URL-problematic characters with underscores; "Auto increment number:". **Time zone:** ☐ Use custom time zone + "Time zone:" combo. **URL replacement:** ☐ Replace result URL using a regular expression; "Pattern:"; "Replacement:" |
| Clipboard upload (`upload-clipboard`) | **Clipboard content:** ☐ If clipboard contains a file URL, download and upload it; ☐ If clipboard contains a URL, use URL shortener; ☐ If clipboard contains a URL, share it using URL sharing service; ☐ If clipboard contains a folder path, index and upload it |
| Uploader filters (`upload-filters`) | **Filters:** list of filters; "Uploader:" combo; "Extensions:" text; hint "Separate extensions with commas, for example: png, jpg, jpeg"; [Add] [Update] [Remove] |
| Tools (`tools`) | **Screen color picker:** "Format:", "Format (Ctrl + click):", "Info text:" (pixel-info pattern boxes with variable menu); ☐ Show magnifier |
| Image editor (`tools-image-editor`) | **General:** ☐ Remember window state; ☐ Show exit confirmation; ☐ Zoom to fit on open; ☐ Quick crop; ☐ Auto close editor on task; ☐ Auto copy image to clipboard; ☐ Show insert image dialog; ☐ Show notifications; "Customize toolbar…" → overlay **S-SET-02d** |
| Mouse highlighter (`tools-mouse-highlighter`) | **Mouse highlighter** (`MouseHighlighterSettingsControl`): "Highlight mode:" combo (Circle highlight / Ripple); color rows with enable check: "Primary button color:", "Secondary button color:", "Middle button color:"; Circle mode: "Always highlight color:" + hint "Use a transparent color to disable the persistent highlight.", "Radius (px):" 5–500, "Fade delay (ms):" 0–10000, "Fade duration (ms):" 0–10000; Ripple mode: "Ripple size (px):" 10–300, "Ripple intensity:" 0.15–1.35 step 0.05, "Ripple duration (ms):" 60–2000, ☐ Follow cursor while a button is held; ☐ Show crosshairs on primary / secondary / middle button release; ☐ Automatically activate when ShareX starts |
| Actions (`actions`) | **Actions:** list (check box per action = enabled, name); [Add…] [Edit…] [Duplicate] [Remove] → overlay **S-SET-02a**; hint "You can enable or disable actions from After capture tasks → Perform actions." |
| Watch folders (`watch-folders`) | **Watch folders:** ☐ Watch folders and upload newly created files; list (folder path, filter, subfolders flag); [Add…] [Edit…] [Remove] → overlay **S-SET-02b** |
| Advanced (`advanced`) | Reflection over `TaskSettingsAdvanced`, one `EnabledCard` per category; bool → check box, others → `label: editor` (text, number, list-of-strings editor). Categories and fields: **General** ProcessImagesDuringFileUpload, ProcessImagesDuringClipboardUpload, ProcessImagesDuringExtensionUpload, UseAfterCaptureTasksDuringFileUpload, TextTaskSaveAsFile, AutoClearClipboard · **Capture** RegionCaptureDisableAnnotation · **Upload** ImageExtensions, TextExtensions, EarlyCopyURL · **Upload text** TextFileExtension, TextFormat, TextCustom, TextCustomEncodeInput · **After upload** ResultForceHTTPS, ClipboardContentFormat, BalloonTipContentFormat, OpenURLFormat, AutoShortenURLLength, AutoCloseAfterUploadForm · **Name pattern** NamePatternMaxLength, NamePatternMaxTitleLength. Titles come from localized descriptions (see catalog) |

**Overlays** (all: scrim + centred card, icon + title + subtitle, close ✕ where shown, [Save] [Cancel]):

#### S-SET-02a · Action editor

Icon zap; "Add action" / "Edit action"; subtitle "Run an external program as part of a capture
  workflow."; "Name"; "File path" + folder button ("Choose program"); "Arguments" + hint "Right-click to insert an input or
  output file token." (menu inserts `$input`, `$output`); "Output file name extension (empty uses the same file name)";
  "Extension filter (example: jpg png mp4)"; ☐ Hidden window ☐ Delete input file; inline error text ("Name can't be empty.",
  "File path can't be empty.") focusing the offending box.
#### S-SET-02b · Watch folder editor

Icon folder_search; "Add watch folder" / "Edit watch folder"; subtitle "Upload files when
  they are created in this folder."; "Folder path" + browse ("Choose watch folder"); "Filter" + hint "Example: *.png";
  ☐ Include subdirectories; ☐ Move file to screenshots folder.
#### S-SET-02c · Notification buttons editor

Icon bell; "Notification buttons"; subtitle "Choose the actions shown at the bottom
  of after-capture notifications."; toolbar [＋ Add…] (menu of toast actions not yet added) [🗑 Remove] [▲] [▼]; list (icon +
  title); empty text "No buttons configured. The notification toolbar will be hidden."
#### S-SET-02d · Image editor toolbar editor

Hosts the editor's `ToolbarCustomizationDialogView` (S-ED-… in
  [`06-image-editor.md`](06-image-editor.md)); saving writes `ImageEditorOptions.ToolbarItems`.

- **States:** workflow vs default (Task page + override cards only for workflows); disabled cards while not overridden;
  format-dependent rows; device lists empty → combos disabled with placeholder.
- **Rebuild notes:** keep page ids for deep links. Mouse 4/5, taskbar, desktop icons are per-OS capabilities (hidden when
  unsupported, disabled with a hint when unavailable; architect §4.5). **D11 controls hidden on every platform** with their
  keys kept: "Use built-in screen recorder" (`ScreenRecordUseNative`, read and ignored: the FFmpeg recorder with the same
  setup bar is used, flow 11 §7) and "HDR screenshot color corrector". OCR language list comes from the pluggable OCR provider (X8). Built-in recorder vs FFmpeg
  options merge into one recorder page on desktop (X7) but keep every option.
- **Links:** flows 02, 03, 05, 06, 11, 13, 16; inventory F-UI-19, F-TASK-*, F-CAP-*, F-RGN-*, F-REC-*; plan P3-20, P1-16, P3-24, P5-19, P7-06.

---

## S-SET-03 · Hotkey settings

- **Original:** `$ORIG/ShareX/Presentation/HotkeySettings/{HotkeySettingsWindow.axaml(.cs),HotkeySettingsViewModel.cs,HotkeySettingsModels.cs}` · catalog: [`HotkeySettingsWindow`](../catalog/HotkeySettingsWindow.md)
- **Opens from:** main nav "Hotkey settings…", tray menu, start screen, toast/hotkey failure notice.
- **Window:** title "ShareX - Hotkey settings", 680 × 600, min 620 × 480, centred.
- **Purpose:** manage workflows = (job + optional custom task settings + hotkey).

**Layout**

```
┌ ShareX - Hotkey settings ────────────────────────────────────────────────┐
│ [＋ Add] [🗑 Remove] [⚙ Edit task...] [⧉ Duplicate] [▲] [▼]   [↻ Reset...] │
│ ⚠ Global hotkeys are currently disabled.            [Enable hotkeys]     │  ← only when disabled
│ TASK                                          HOTKEY                     │
│ [🖼 Capture region ✎ ▾]  [✎]   [ Ctrl + Print Screen ]   ✓               │
│ [▭ Capture entire screen ▾] [✎] [ Print Screen ]        ✓               │
│ [⧉ Capture active window ▾] [✎] [ None ]                ◌               │
│ …                                                                        │
│            (empty) ⌨ Add a hotkey to create a workflow                   │
└──────────────────────────────────────────────────────────────────────────┘
```

**Controls**

| Control | Description |
|---|---|
| Toolbar | Add (new row, job = first/none, starts hotkey capture), Remove, "Edit task…" (opens S-SET-02 for the selected workflow), Duplicate, Move up / Move down (tooltips), "Reset…" (shows confirmation). Remove/Edit/Duplicate need a selection; move needs a selection and >1 row |
| Disabled banner | Warning icon + "Global hotkeys are currently disabled." + [Enable hotkeys] (clears `DisableHotkeys`) |
| Column headers | "TASK", "HOTKEY" (small caps style) |
| Row: task button | Job icon + job name + pencil marker (tooltip "This task has custom settings") when the workflow overrides settings + chevron; click opens the categorised job menu (same structure as main menu Capture/Upload/Tools/… categories) |
| Row: edit button | Pencil, tooltip "Edit task settings…" |
| Row: hotkey button | Shows the gesture ("None" when empty); click → capturing mode ("Press a key…"); key down records Ctrl/Shift/Alt/Win + key; Windows key alone records modifier only; Esc clears and stops capture; focus loss stops capture |
| Row: status icon | circle_check = "Registered", circle_x = "Registration failed" (key taken), circle_dashed = "Not configured"; tooltip = status text |
| Empty state | keyboard icon + "Add a hotkey to create a workflow" |
| Reset confirmation (in-window) | icon rotate_ccw, "Reset hotkeys?", "All hotkeys and their custom task settings will be replaced with the ShareX defaults.", [Cancel] [Reset] |

- **States:** capturing (row highlighted, global hotkeys suspended while recording), registered/failed/not configured,
  disabled banner, empty list, reset confirmation.
- **Keyboard:** Esc in capture clears; Delete removes selected row (not in original — optional); arrow keys move selection.
- **Rebuild notes:** gestures are per-OS (X6): ⌘/⌥/⌃ display on macOS, Wayland portal limits on Linux (status "Not supported
  on this desktop"); registration status comes from `GlobalHotkeys`. Default workflow list per OS (capability table).
- **Links:** flow 03; inventory F-HK-09, F-HK-03, F-HK-05, F-WF-*; plan P3-20, P1-17, P1-18, P1-24, P3-08.
