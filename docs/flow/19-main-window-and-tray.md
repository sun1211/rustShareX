# 19 · Main window, menus, tray, actions toolbar, drag-and-drop window

Sources: `$ORIG/ShareX/Presentation/MainWindow/*`, `Presentation/ActionsToolbar/*`, `Presentation/DragDropUpload/*`,
`Presentation/StartScreen/*`, `ApplicationConfig.cs` (main window, tray, actions toolbar, drop window fields).

## Sequence diagram

Rebuild main flow, verified in `packages/core/src/features/app-menu/{model,tray,main-window}.ts`,
`apps/desktop/src/main/{tray,menu-model,menu-actions,main-window,actions-toolbar,drop-window,index}.ts` and
`packages/ui-dom/src/{main-window,upload,actions-toolbar}/*`.

```mermaid
sequenceDiagram
    actor U as User
    participant T as AppTray (Electron Tray)
    participant TC as createTrayClicks
    participant JS as JobService
    participant MM as buildTrayMenu (menu-model)
    participant MA as runMenuAction
    U->>T: left click
    T->>TC: left()
    alt TrayLeftDoubleClickAction is None
        TC->>JS: execute(TrayLeftClickAction, default RectangleRegion)
    else first click
        TC->>TC: wait doubleClickMs (500 ms default)
        TC->>JS: execute(TrayLeftClickAction) when the timer ends
    else second click inside the interval
        TC->>JS: execute(TrayLeftDoubleClickAction, default OpenMainWindow)
    end
    U->>T: middle click
    T->>TC: middle()
    TC->>JS: execute(TrayMiddleClickAction)
    U->>T: right click
    T->>T: captureTargets() reads windows and monitors
    T->>MM: buildTrayNodes(settings, platform, elevated, targets)
    MM-->>T: menu nodes, items gated by uploadDisabled, HiddenTools, capabilities
    U->>T: picks an item
    T->>MA: dispatch(MenuAction)
    MA->>JS: execute(job) or open window, toggle setting, destination, recent item
```

```mermaid
sequenceDiagram
    participant TS as TaskService events
    participant MW as attachMainWindow (desktop)
    participant W as BrowserWindow (main)
    participant UI as MainWindow (ui-dom)
    participant UT as UploadTasks
    TS->>MW: taskAdded / taskProgress / taskStatusChanged / taskCompleted / taskRemoved
    MW->>W: setTitle(mainWindowTitle(average progress)) and setProgressBar when TaskbarProgressEnabled
    U->>W: close button
    MW->>MW: planMainWindowClose(showTray, firstTimeMinimizeToTray, exiting, trayAvailable)
    alt exiting or ShowTray off
        MW->>W: close for real
    else tray host missing (Linux)
        MW->>W: minimize, one-time no-tray hint
    else
        MW->>W: hide, one-time tray hint, clear FirstTimeMinimizeToTray
    end
    W->>MW: moved / resized
    MW->>MW: boundsToRemember, saveSoon(application)
    UI->>UI: drop files, picture or text on the window
    UI->>UT: uploads.drop -> dropUpload (service-map)
```

```mermaid
sequenceDiagram
    actor U as User
    participant JS as JobService
    participant AT as ActionsToolbar (desktop)
    participant ATW as actions toolbar window (ui-dom)
    participant DW as drop window (ui-dom)
    participant UT as UploadTasks
    participant S as SettingsService
    JS->>AT: ToggleActionsToolbar or ActionsToolbarRunAtStartup
    AT->>S: read ActionsToolbarList, position (must be on a display)
    AT->>ATW: open frameless strip, alwaysOnTop = StayTopMost
    U->>ATW: click a job button
    ATW->>AT: runJob(job)
    AT->>AT: lift always-on-top while the job runs
    AT->>JS: execute(job)
    AT->>AT: restore always-on-top (even on error)
    U->>ATW: drag the handle
    alt position not locked
        AT->>S: actionsToolbarPosition = x, y, saveSoon
    end
    JS->>DW: DragDropUpload opens the drop window (dropWindowBounds from DropSize, DropOffset, DropAlignment)
    U->>DW: drop files, picture or text
    DW->>UT: dropUpload(files | image | text)
```

## 1. Main window

- **Left navigation menu** (`MainMenuBuilder.BuildMainMenu`): Capture ▸, Upload ▸ (disabled when uploads disabled),
  Workflows ▸, Tools ▸ (categories, hidden tools removed per `HiddenTools`), After capture tasks ▸, After upload
  tasks ▸, Destinations ▸, Application settings, Task settings, Hotkey settings, Destination settings, Custom uploader
  settings, Screenshots folder, History, Image history, Debug ▸ (debug log, test uploads), Donate, Follow (X), Discord,
  About.
  Deviation: Donate, Follow and Discord are hidden for now because they point at the old project
  (`buildMainMenu`, `packages/core/src/features/app-menu/model.ts`); the tray menu and the main window share the same submenu
  builders. Workflows ▸ ends with "Add workflows from Hotkey settings..." in the main window only.
- **Capture ▸:** Fullscreen, Window ▸ (visible windows with icons, titles truncated to 50 chars; "No windows found"),
  Monitor ▸ (each monitor with bounds), Region, Last region, Screen recording, Screen recording (GIF), Scrolling
  capture, Auto capture, toggle **Show cursor**, **Screenshot delay** ▸ (0, 1, 2, 3, 4, 5 s).
- **Upload ▸:** Upload file, Upload folder, Upload from clipboard, Upload text, Upload from URL, Drag and drop upload,
  Shorten URL.
- **Tools ▸ categories:** Screen (color picker, mouse highlighter, pin to screen, ruler, screen color picker), Images
  (background remover, icon converter, image beautifier, combiner, comparer, converter, editor, effects, resizer,
  splitter, thumbnailer, viewer, watermark), Video (GIF maker, GIF trimmer, video converter, player, thumbnailer,
  trimmer), Data (analyze image, hash checker, index folder, metadata, OCR, QR code, remote storage browser), System
  (borderless window, clipboard viewer, inspect window, monitor test, network monitor).
- **After capture tasks ▸:** checkable flags (Add image effects has a nested preset picker; upload-related flags hidden
  when uploads are disabled); **After upload tasks ▸:** checkable flags; **Destinations ▸:** radio lists (flow 10 §2).
- **Task area:** list view (per task: status icon, file name, status/progress, URL, host, times) and **thumbnail
  view** (size `ThumbnailSize`, title on/off and top/bottom, click action `ThumbnailClickAction`, Ctrl/Shift
  multi-select, drag thumbnails **out** to other apps, drag a thumbnail **onto another** to combine images
  (horizontal/vertical)); context menu = task actions (flow 16 §2); empty state shows the configured hotkeys
  ("ShareX hotkeys") as a hint.
  Status: not implemented yet for the **list view**: `packages/ui-dom/src/main-window/main-window.tsx` renders only the
  thumbnail grid (`thumbnail-grid.tsx`) or the hotkey tips (`empty-state.tsx`); no card identified.
- **Window chrome:** theme toggle (light/dark), always-on-top toggle, minimize, maximize/restore, close (hides to tray).
  Rebuild: the native frame provides minimize/maximize/close; the theme and always-on-top buttons are in a strip inside the
  content (`ui-dom/src/main-window/title-bar.tsx`). Close hides to the tray and shows a one-time hint (`FirstTimeMinimizeToTray`);
  with `ShowTray` off, or while exiting, it really closes; on Linux without a tray host it only minimizes (S-NEW-05);
  on macOS the Dock icon hides with the window (`planMainWindowClose`, `apps/desktop/src/main/main-window.ts`). Position and
  size are stored only when `RememberMainFormPosition` / `RememberMainFormSize` are on; defaults 900 × 720, minimum width 760.
- **Drop target:** files → upload; text → upload text; overlay text "Release to upload files/text".
- Title shows average progress while uploading (flow 07 §5): `ShareX - 42.0%` from the working tasks' average
  (`mainWindowTitle`); the taskbar/Dock progress bar follows it while `TaskbarProgressEnabled` is on.

## 2. Tray icon and menu

- Icon: normal / white variant (`UseWhiteShareXIcon`), progress ring while tasks run; hidden when `ShowTray` false.
- Rebuild: the menu is rebuilt on every right click from the live settings, after the open windows and monitors are read
  (`apps/desktop/src/main/tray.ts`). Recent items ▸ appears only when the recent-items setting is on; Restart as administrator
  only on Windows and only when not already elevated. The icon on macOS is the logo (progress ring only while tasks run
  and `TrayIconProgressEnabled` is on); the ring redraws only when the average percentage changes.
- **Clicks:** left = `TrayLeftClickAction` (default `RectangleRegion`); if a double-click action is set
  (`TrayLeftDoubleClickAction`, default `OpenMainWindow`) a single click waits for the double-click interval first;
  middle = `TrayMiddleClickAction` (default `ClipboardUploadWithContentViewer`); right = menu.
  Deviation: Electron has no OS double-click interval, so the wait is a fixed 500 ms (`doubleClickMs` in
  `apps/desktop/src/main/tray.ts`). The double-click rule is "action is not `None`" (`createTrayClicks`).
- **Tray menu** (`BuildTrayMenu`): Capture ▸ (auto-expanded when `TrayAutoExpandCaptureMenu`), Upload ▸, Workflows ▸,
  Tools ▸ (categories), After capture ▸, After upload ▸, Destinations ▸, Application/Task/Hotkey settings,
  Enable/Disable hotkeys, Destination settings, Custom uploader settings, Screenshots folder, History, Image history,
  Restart as administrator, Recent items ▸ (flow 16 §4), Actions toolbar, Show ShareX, Exit.
- `ToggleTrayMenu` job opens this menu at the cursor.

## 3. Start screen

When `ShowStartScreen` (default true): welcome window shown before the main window on startup; "Get started" closes
it; "don't show again" sets `ShowStartScreen = false`. Rebuild: opened right after the main window; E2E runs skip it
unless a test asks for it (`apps/desktop/src/main/index.ts`).

## 4. Actions toolbar

Floating window listing jobs from `ActionsToolbarList` (default: RectangleRegion, PrintScreen, ScreenRecorder,
separator (`None`), FileUpload, ClipboardUploadWithContentViewer) as icon buttons; click → `ExecuteJob(job)` (topmost is lifted while the job runs, then restored); drag the title handle
to move; position remembered (`ActionsToolbarPosition`, clamped to screens); context menu: edit (actions toolbar editor:
add/remove/reorder jobs, separators), lock position (`ActionsToolbarLockPosition`), stay topmost
(`ActionsToolbarStayTopMost`), close. `ActionsToolbarRunAtStartup` opens it at startup; `ToggleActionsToolbar` job.
Rebuild (`apps/desktop/src/main/actions-toolbar.ts`, `ui-dom/src/actions-toolbar/*`): a saved position is used only while it is on
a display; a locked toolbar is neither dragged nor re-saved; the context menu is on the title handle (Close, Lock, Stay on
top, Edit...).

## 5. Drag-and-drop upload window

Small always-on-top square (size `DropSize`, offset `DropOffset` from the screen corner `DropAlignment`), opacity
`DropOpacity`, hover opacity `DropHoverOpacity`; dropping files / image / text → `UploadManager.DragDropUpload` with the
given task settings; draggable; close button.
Rebuild: the `DragDropUpload` job opens a frameless transparent always-on-top window (`dropWindowBounds` on the primary
display work area); the drop goes to `UploadTasks.dropUpload` (files by path, else a picture, else text) with the **default**
task settings. Deviation: the page has no close button and no drag handle; Esc closes it
(`packages/ui-dom/src/upload/drop-window.tsx`) — the window is not movable (reason: not specified in code).
Status: not implemented yet for the close button, dragging and the per-workflow task settings (no card identified).

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-19-01 | Every menu entry runs its job/command (table-driven, main window and tray). | P3-06, P3-07, P7-12 | P3-31 |
| FS-19-02 | Hidden tools removed from menus; upload menus disabled when uploads are disabled. | P3-06, P3-07, P7-12 | P3-31 |
| FS-19-03 | Tray single vs double click timing; middle click action. | P3-06, P3-07, P7-12 | P3-31 |
| FS-19-04 | Thumbnail click actions, drag-out, drag-onto-combine; drop files/text. | P3-06, P3-07, P7-12 | P3-31 |
| FS-19-05 | Actions toolbar run/lock/topmost/position persistence; editor changes. | P3-06, P3-07, P7-12 | P3-31 |
| FS-19-06 | Drop window placement and opacity; drop types. | P3-06, P3-07, P7-12 | P3-31 |
| FS-19-07 | Main window keyboard shortcuts (every gesture of S-SHELL-01) and the full task context menu (every item, items disabled by capability rather than removed). | P3-06, P3-07, P7-12 | P3-31 |
| FS-19-08 | Title shows average progress; taskbar/Dock progress while tasks run. | P3-06, P3-07, P7-12 | P3-31 |
| FS-19-09 | Upload disabled gates Upload, After upload tasks, Destinations, Destination settings, Custom uploader settings. | P3-06, P3-07, P7-12 | P3-31 |
| FS-19-10 | Tools grid flyout (S-SHELL-03) opens every tool. | P3-06, P3-07, P7-12 | P3-31 |
| FS-19-11 | Window position/size remembered; close hides to tray with the first-time balloon. | P3-06, P3-07, P7-12 | P3-31 |
| FS-19-12 | macOS application menu and Dock menu; Linux tray fallback when no StatusNotifier host (rebuild-only screens S-NEW-*). | P7-16 | P7-25 |
