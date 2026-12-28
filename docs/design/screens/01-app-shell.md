# 01 · App shell: main window, menus, tray, start screen, about, debug log, toasts, toolbars

Behaviour is specified in [`../../flow/19-main-window-and-tray.md`](../../flow/19-main-window-and-tray.md),
[`16-notifications-and-task-actions.md`](../../flow/16-notifications-and-task-actions.md) and
[`01-app-lifecycle.md`](../../flow/01-app-lifecycle.md). This file describes **what each screen contains**. Control
outlines generated from the source are in [`../catalog/`](../catalog/README.md). Visual design will be refined later; the
original's look is recorded only so nothing gets lost.

Entry format: **Original** (files) · **Opens from** · **Window** (size, min size, resizable, topmost, taskbar) ·
**Purpose** · **Layout** · **Controls** · **Menus / popups** · **States** · **Keyboard** · **Rebuild notes** · **Links**.

---

## S-SHELL-01 · Main window

- **Original:** `$ORIG/ShareX/Presentation/MainWindow/{MainWindow.axaml(.cs),MainMenuBuilder.cs,MainMenuEntry.cs,MainFormCommand.cs,MainWindowIntegration.cs,ThumbnailItemViewModel.cs}` · catalog: [`MainWindow`](../catalog/MainWindow.md), [`MainMenuBuilder`](../catalog/MainMenuBuilder.md), [`MainWindowIntegration`](../catalog/MainWindowIntegration.md)
- **Opens from:** startup (unless silent with tray), tray double-click (`OpenMainWindow`), "Show ShareX" tray item, second launch, `OpenMainWindow` job.
- **Window:** 900 × 720, min width 760, centered, custom title bar (content extends into the title area), resizable; remembers position/size when enabled; close hides to tray (first time: toast "ShareX is minimized to the system tray.", 8 s).
- **Purpose:** launcher for every action (left navigation) and the gallery of task results (thumbnail grid).

**Layout**

```
┌ Title bar: [app icon] ShareX ─────────────── [☾/☀ theme] [📌 topmost] [– min] [□ max/restore] [✕ close] ┐
├ Left navigation (vertical buttons, icons + labels; separators) │ Thumbnail grid (wrap panel)             │
│  Capture ▸  Upload ▸  Workflows ▸  Tools ▸ (grid flyout)       │  ┌───────┐ ┌───────┐                   │
│  After capture tasks ▸  After upload tasks ▸  Destinations ▸   │  │ title │ │ title │  …                │
│  Application settings…  Task settings…  Hotkey settings…       │  │ thumb │ │ thumb │                   │
│  Destination settings…  Custom uploader settings…              │  └───────┘ └───────┘                   │
│  Screenshots folder…  History…  Image history…  Debug ▸        │  Empty state: hotkey tips              │
│  Donate…  X / Twitter…  Discord…  About…                       │  Drop overlay when dragging            │
└────────────────────────────────────────────────────────────────┴────────────────────────────────────────┘
```

**Controls**

| Control | Description |
|---|---|
| Title bar | App icon, title (shows `ShareX - 42.0%` while uploading), theme toggle (tooltip "Dark"/"Light" = target theme), always-on-top toggle (pin / pin-off icon), minimize, maximize/restore (square / copy icon), close |
| Navigation panel | Built in code from `MainMenuBuilder.BuildMainMenu` (entries in §S-SHELL-02); buttons open submenus (compact menu style) or run commands; entries disabled when uploads are disabled |
| Thumbnail grid | One tile per task (`ThumbnailItems`): title above or below (`ShowThumbnailTitle`, `ThumbnailTitleLocation`) with tooltip "details" (file name, URL, status, times); image thumbnail (size `ThumbnailSize`, default 200×150) or a placeholder icon by file type; play badge for videos; failed badge (triangle-alert); progress bar 0–100 while uploading; selection highlight; multi-select with Ctrl/Shift |
| Combine target overlay | Appears when a thumbnail is dragged onto another: "Combine images" with two drop zones "Horizontal" (columns icon) and "Vertical" (rows icon) |
| Empty state | Keyboard icon + "ShareX hotkeys", text "Use a hotkey to capture or upload. Your results will appear here as thumbnails.", list of configured hotkeys, each with a registered (circle-check) / failed (circle-x) icon, hotkey text and description |
| Drop overlay | Upload icon + "Release to upload files" / "Files dropped here will be uploaded by ShareX." (or "…text" variants) while dragging files/text over the window |

**Menus / popups**

- **Thumbnail context menu** (right-click; actions apply to the selection):
  Show errors… · Stop upload · Open ▸ (URL, Shortened URL, Thumbnail URL, Deletion URL ─ File, Folder, Thumbnail file) ·
  Copy ▸ (URL, Shortened URL, Thumbnail URL, Deletion URL ─ File, Image, Image dimensions, Text, Thumbnail file,
  Thumbnail image ─ HTML link, HTML image, HTML linked image, Forum link, Forum image, Forum linked image, Markdown link,
  Markdown image, Markdown linked image ─ File path, File name, File name with extension, Folder ─ custom clipboard
  formats) · Upload selected file · Download selected URL · Edit image… · Resize image… · Trim video… · Trim animated GIF… ·
  Beautify image… · Add image effects… · Pin to screen · Run action ▸ (each configured external program) · Delete selected
  item · Delete selected file… (confirm "Do you really want to delete this file?") · Delete item remotely… (confirm
  "Do you really want to delete this item remotely?", result message) · Shorten selected URL ▸ (every shortener) ·
  Share selected URL ▸ (every sharing service) · Analyze image… · Search with Google Lens… · Search with Bing Visual
  Search… · Show QR code… · OCR image… · Combine images… ▸ (Horizontally, Vertically) · Show response… ─ Clear thumbnail view.
  Items appear only when applicable (URL exists, image file, video file, working task…).
- **Background context menu** (empty area): Clear thumbnail view.
- **Drag out:** dragging a thumbnail starts an OS file drag (copy) to other apps.

**States:** empty (hotkey tips) · tasks running (progress, title percent) · failed task tile · drag-over (drop overlay) · combine target.

**Keyboard** (`MainWindow.axaml.cs:1779-1800`; ⌘ for Ctrl on macOS):

| Keys | Action |
|---|---|
| Ctrl / Shift + click | multi-select |
| Enter | default open (`TryOpen`: short URL → URL → file) |
| Ctrl+Enter | open file |
| Shift+Enter | open folder |
| Ctrl+C | default copy (`TryCopy`: short URL → URL → path) |
| Shift+C | copy file |
| Alt+C | copy image |
| Ctrl+Shift+C | copy file path |
| Ctrl+V | clipboard upload |
| Ctrl+U | upload selected file |
| Ctrl+D | download selected URL |
| Ctrl+E | edit image |
| Ctrl+P | pin to screen |
| Delete | remove the selected items from the list |
| Shift+Delete | delete the selected files (confirm) |

**Rebuild notes:** thumbnail click action per `ThumbnailClickAction` (flow 16 §2); title shows progress ("ShareX - 42.0%") and the taskbar/Dock shows it too; platform tray behaviour (macOS menu-bar app, application menu and Dock menu: S-NEW-05). Context-menu items unavailable on a platform are **disabled**, not removed. There is no "retry" item (Upload re-uploads the file).

**Platforms:** desktop full · web: main screen without tray or hotkey hint (empty state shows "Capture" and "Paste or drop"), reduced context menu (no Run action, no file-system items) · mobile: Home (recent) list (S-NEW-08).

**Links:** F-UI-01..11, F-TASK-25..29 · cards P3-07, P3-06 · flow 19 §1.

---

## S-SHELL-02 · Main navigation menu and submenus

- **Original:** `MainMenuBuilder.BuildMainMenu`, `BuildCaptureMenu`, `BuildUploadMenu`, `BuildWorkflowsMenu`, `BuildToolCategories`, `BuildAfterCaptureMenu`, `BuildAfterUploadMenu`, `BuildDestinationsMenu`, `BuildDebugMenu` · catalog [`MainMenuBuilder`](../catalog/MainMenuBuilder.md)

| Entry (icon) | Kind | Content |
|---|---|---|
| Capture (camera) | submenu | Fullscreen · Window ▸ (visible windows with app icons, titles truncated to 50 chars, "No windows found") · Monitor ▸ (each monitor "n. W×H") · Region · Last region · Screen recording · Screen recording (GIF) · Scrolling capture… · Auto capture… ─ ☑ Show cursor · Screenshot delay ▸ (radio 0 s…5 s) |
| Upload (upload) | submenu, disabled when uploads disabled | Upload file… · Upload folder… · Upload from clipboard… · Upload text… · Upload from URL… · Drag and drop upload… · Shorten URL… |
| Workflows (list-checks) | submenu | Each workflow with a job (description + hotkey); empty → "Add workflows from hotkey settings…"; honours `WorkflowsOnlyShowEdited` |
| Tools (wrench) | **grid flyout** (S-SHELL-03) | Tool buttons by category |
| After capture tasks (image-up) | submenu of checkboxes | Every `AfterCaptureTasks` flag (upload-related ones hidden when uploads disabled); "Add image effects" has a preset submenu ("No image effect presets" when empty) |
| After upload tasks (cloud-upload) | submenu of checkboxes | Every `AfterUploadTasks` flag |
| Destinations (server) | submenu of radio lists | Image uploaders ▸, Text uploaders ▸, File uploaders ▸, URL shorteners ▸, URL sharing services ▸ (custom uploaders listed inside) |
| Application settings… (settings) | command | S-SET-01 |
| Task settings… (sliders) | command | S-SET-02 (default task settings) |
| Hotkey settings… (keyboard) | command | S-SET-03 |
| Destination settings… (cloud-cog) | command | S-DEST-01 |
| Custom uploader settings… (cloud) | command | S-CU-01 |
| Screenshots folder… (folder-open) | command | open folder |
| History… (history), Image history… (images) | command | S-HIST-01/02 |
| Debug ▸ (bug) | submenu | Show debug log… · Test image upload · Test text upload · Test file upload · Test URL shortener · Test URL sharing |
| Donate… (heart), Follow ShareX / X (external-link), Discord (message-circle), About… (info) | command | links / S-SHELL-06 |

- **Upload disabled** (setting or policy `DisableUpload`): **Upload**, **After upload tasks**, **Destinations**, **Destination settings…** and **Custom uploader settings…** are disabled (`MainMenuBuilder.cs:59-79`); upload-related after-capture flags are hidden.
- **Links:** F-UI-01..07 · P3-07, P3-06 (tray shares the menu model) · flow 19.

---

## S-SHELL-03 · Tools grid flyout

- **Original:** `MainWindow.BuildGridMenu`, `PopulateGridMenuCategories`, `MainMenuBuilder.BuildToolCategories`.
- **Opens from:** "Tools" navigation button (and tray Tools submenu as categories).
- **Layout:** flyout with category headers and a grid of icon + label buttons: **Screen** (Color picker, Mouse highlighter, Pin to screen…, Ruler, Screen color picker) · **Images** (Background remover, Icon converter, Image beautifier, Image combiner, Image comparer, Image converter, Image editor, Image effects, Image resizer, Image splitter, Image thumbnailer, Image viewer, Image watermark) · **Video** (Animated GIF maker, Animated GIF trimmer, Video converter, Video player, Video thumbnailer, Video trimmer) · **Data** (Analyze image, Hash checker, Index folder, Metadata, OCR, QR code, Remote storage browser) · **System** (Borderless window, Clipboard viewer, Inspect window, Monitor test, Network monitor).
- **Edit mode:** header button "Edit tools" (pencil) ↔ "Finish editing" (check); in edit mode every tool shows a visibility switch; hidden tools are stored in `HiddenTools` and disappear from menus.
- **Links:** F-UI-04 · P3-07.

---

## S-SHELL-04 · Tray icon and tray menu

- **Original:** `TrayIconService.cs`, `MainMenuBuilder.BuildTrayMenu`, `TaskManager.UpdateTrayIcon`.
- **Icon:** ShareX icon (or white variant `UseWhiteShareXIcon`), progress ring (#1074C1) while tasks run, tooltip "ShareX".
- **Clicks:** left = `TrayLeftClickAction`; with a double-click action set, single click waits for the double-click time; middle = `TrayMiddleClickAction`; right = menu.
- **Menu:** Capture ▸ · Upload ▸ · Workflows ▸ · Tools ▸ (categories as submenus) ─ After capture tasks ▸ · After upload tasks ▸ · Destinations ▸ ─ Application settings… · Task settings… · Hotkey settings… · Disable/Enable hotkeys ─ Destination settings… · Custom uploader settings… ─ Screenshots folder… · History… · Image history… ─ Restart as administrator (Windows) · Recent items ▸ (each: Copy / Open; order per settings) · Actions toolbar · Show ShareX ─ Exit.
- **States:** upload disabled → the same five items as S-SHELL-02 disabled; tasks running → progress ring; hotkeys disabled → "Enable hotkeys".
- **Platforms:** Windows/X11 tray; macOS menu-bar icon (template image); Linux without a StatusNotifier host → no tray, window stays reachable (S-NEW-05); web/mobile: none.
- **Links:** F-UI-12..14 · P3-06 · flow 19 §2.

---

## S-SHELL-05 · Start screen (welcome)

- **Original:** `$ORIG/ShareX/Presentation/StartScreen/*` · catalog [`StartScreenWindow`](../catalog/StartScreenWindow.md), [`StartScreenViewModel`](../catalog/StartScreenViewModel.md)
- **Opens from:** startup when `ShowStartScreen`.
- **Window:** 1000 × 720 (min 840 × 580), resizable, centered.
- **Layout:** left hero panel (decorative ellipses; "Welcome to ShareX"; "Capture, edit and share anything your way."; three feature chips: Capture (camera), Workflows (wand), Tools (zap); note "Open source • Built for Windows") · right panel "Make ShareX yours" / "Choose how the app should look and feel." with settings rows.
- **Controls:** Language (combo with flag and native name; changes UI language immediately) · Run ShareX when Windows starts (toggle; disabled with text "Startup has been disabled in Task Manager" / "…by your organization" / "enabled by your organization") · Follow system theme (toggle) · Theme (Dark / Light; disabled when following system) · Follow system accent color (toggle) · Accent color (color dropdown; disabled when following system) · note "You can change these options anytime in Application settings." · **Get started →** (closes).
- **Rebuild notes:** "Built for Windows" and "when Windows starts" texts become per-OS.
- **Links:** F-APP-09 · P3-23.

---

## S-SHELL-06 · About

- **Original:** `$ORIG/ShareX/Presentation/About/*`, `EasterEggs/ShareXClicker/*` · catalog [`AboutWindow`](../catalog/AboutWindow.md)
- **Window:** "ShareX - About", 480 × 360 (min 360 × 320), centered. (Original: 920 × 540, min 650 × 500, with the Team and
  Links sections on the right; owner review 2026-12-28 #9 left them out.)
- **Layout:** one panel (logo, "ShareX", product name + version, build badge "Steam build"/"Microsoft Store build", update panel, copyright "Copyright © 2007–2026 ShareX Team").
- **Controls:** update status ("Checking for updates…", "Update check failed.", "ShareX is up to date.", link "A newer version of ShareX is available" → update dialog) with progress bar.
- **Easter egg:** clicking the logo starts "ShareX Clicker" (particle overlay, click game) — out of scope by decision D11.
- **Links:** F-UI-17 · P3-23.

---

## S-SHELL-07 · Debug log

- **Original:** `$ORIG/ShareX/Presentation/DebugLog/*` · catalog [`DebugLogWindow`](../catalog/DebugLogWindow.md)
- **Window:** "ShareX - Debug log", 850 × 600 (min 600 × 420).
- **Controls:** toolbar buttons Loaded assemblies (shows assembly list in the log box) · Copy all · Open log file… · Upload log… · read-only multi-line log text (live) · footer "Startup path:" with a link opening the app folder.
- **Popup:** upload confirmation overlay "Upload debug log?" with warning text (log may contain private information), Cancel / Upload (uploads as text task).
- **Links:** F-APP-21 · P3-23.

---

## S-SHELL-08 · Toast notification

- **Original:** `$ORIG/ShareX/Presentation/Notification/{NotificationWindow.cs,NotificationWindow.axaml,NotificationWindowConfig.cs,NotificationActionButton.cs}` · catalog [`NotificationWindow`](../catalog/NotificationWindow.md)
- **Window:** borderless, transparent, topmost, no taskbar, auto-sized up to `ToastWindowSize` (default 400 × 300; the message wraps and is never cut, a longer one scrolls), placed by `ToastWindowPlacement` on the monitor **under the mouse cursor**.
- **Layout (card):** preview image (capture/file) or text content (icon, title, body); caption over the image (title, body); action button strip (`ToastWindowButtons`, button size `ToastWindowButtonSize`).
- **Behaviour:** duration + fade; hover reveals the buttons and caption and cancels the fade; one toast at a time (a new one replaces the old); left/right/middle click actions; buttons hidden when their action is unavailable (Annotate/Copy image/Pin need an image file; file actions need a file); delete action asks "Do you really want to delete this file?".
- **Variants:** task completed (image + URL), error (title from first error, 5 s), informational tips.
- **Links:** F-TASK-12..24 · P3-17 · flow 16 §1.

---

## S-SHELL-09 · Actions toolbar

- **Original:** `$ORIG/ShareX/Presentation/ActionsToolbar/ActionsToolbarWindow.*` · catalog [`ActionsToolbarWindow`](../catalog/ActionsToolbarWindow.md)
- **Window:** "ShareX - Actions toolbar", borderless, auto-sized, not in taskbar, topmost per `ActionsToolbarStayTopMost`.
- **Layout:** horizontal strip: title handle "ShareX" (tooltip "Drag to move; right-click for menu") + one icon button per job in `ActionsToolbarList` (tooltips = job names; `None` = separator).
- **Menu (title handle right-click):** Close · ☑ Lock position · ☑ Stay on top · ☑ Open at ShareX startup · Edit… (S-SHELL-10).
- **Drop:** dropping files shows "Drop to upload" overlay and uploads them.
- **Links:** F-UI-15 · P7-12.

## S-SHELL-10 · Actions toolbar editor

- **Window:** "ShareX - Edit actions toolbar", 620 × 570 (min 520 × 430). **Controls:** Add… (menu of all jobs + Separator) · Remove · Move up / Move down · list (icon + job title; "Separator" rows) · Close. Delete key removes.
- **Links:** F-UI-15 · P7-12 · catalog [`ActionsToolbarEditorWindow`](../catalog/ActionsToolbarEditorWindow.md).

---

## S-SHELL-11 · Drag-and-drop upload window

- **Original:** `$ORIG/ShareX/Presentation/DragDropUpload/*` · catalog [`DragDropUploadWindow`](../catalog/DragDropUploadWindow.md)
- **Window:** "ShareX - Drag and drop upload", square `DropSize` (default 150), transparent, topmost, no taskbar, placed `DropOffset` from corner `DropAlignment`; opacity `DropOpacity`/255, hover `DropHoverOpacity`/255.
- **Content:** upload icon + "Drop here". Accepts files, images, text; draggable; closes with Esc / its context.
- **Links:** F-UI-16 · P5-17.

---

## S-SHELL-12 · Quick task menu (popup)

- **Original:** `$ORIG/ShareX/QuickTaskMenu.cs` · catalog [`QuickTaskMenu`](../catalog/QuickTaskMenu.md)
- **Opens:** after capture when `ShowQuickTaskMenu`, at the cursor.
- **Items:** Continue (play icon) ─ each quick-task preset (name or generated summary; presets without after-capture tasks are separators) ─ Edit this menu… ─ Cancel.
- **Links:** F-PIPE-01 · P3-18 · flow 06 §1.

## S-SHELL-13 · Quick task menu editor

- **Original:** `$ORIG/ShareX/Presentation/QuickTaskMenuEditor/*` · catalog [`QuickTaskMenuEditorWindow`](../catalog/QuickTaskMenuEditorWindow.md)
- **Window:** "ShareX - Quick task menu editor", 760 × 640 (min 620 × 500).
- **Controls:** Add… · Edit… · Remove · Move up/down · Reset… · list (title + summary "capture tasks • After upload: …", separators) · hint "A task with no after-capture actions appears as a separator in the Quick Task menu." · Close.
- **Popups:** item editor overlay ("Add quick task"/"Edit quick task", "Choose the actions that this Quick Task menu item should run.", Menu text box with hint "Leave empty to generate the menu text from the selected actions.", After capture tasks checkboxes, After upload tasks checkboxes, Save / Cancel) · reset confirmation ("Reset Quick Tasks?", "Reset all Quick Tasks to their defaults? This cannot be undone.", Reset / Cancel).
- **Links:** F-PIPE-01 · P7-12.
