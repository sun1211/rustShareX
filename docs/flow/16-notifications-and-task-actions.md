# 16 · Notifications and task actions

Sources: `$ORIG/ShareX/Presentation/Notification/{NotificationWindow,NotificationWindowConfig,NotificationActionButton}.cs`,
`$ORIG/ShareX/UploadInfoManager.cs`, `$ORIG/ShareX/UploadInfoStatus.cs`, `$ORIG/ShareX/Presentation/AfterUpload/*`,
`$ORIG/ShareX/{RecentTaskManager,RecentTask}.cs`, `Presentation/MainWindow/{MainMenuBuilder,ThumbnailItemViewModel}.cs`.

## Sequence diagram

Verified against `packages/core/src/services/{notification,task-actions,recent-tasks,task-completion,upload-windows}-service.ts`,
`apps/desktop/src/main/{notifications,pipeline,index}.ts`.

Toast notification and click actions:

```mermaid
sequenceDiagram
    participant TC as TaskCompletion
    participant NS as NotificationService
    participant TN as ToastNotifier (desktop adapter)
    participant Win as Toast window
    participant H as ToastActionHandlers (host)
    TC->>NS: show(ctx, general, fullscreenActive)
    alt DisableNotificationsOnFullscreen and fullscreen app, or toast setting off
        NS-->>TC: undefined (suppressed)
    else
        NS->>NS: close the current toast (single window)
        NS->>NS: availableToastButtons (hide unavailable actions)
        NS->>TN: show(request)
        TN->>Win: frameless topmost inactive window on the display under the cursor
        Win-->>NS: onAction(action) for click or button
        NS->>NS: canExecuteToastAction
        alt action available
            NS->>H: one handler (annotate, copy, open, upload, pin, delete ...)
        else
            NS-->>Win: nothing happens
        end
    end
```

Task list actions and completion:

```mermaid
sequenceDiagram
    participant UI as Main window menu or thumbnail
    participant TA as TaskActionsService
    participant TS as TaskService
    participant FS as FileSystem
    participant L as ProcessLauncher
    participant CB as ClipboardService
    participant TC as TaskCompletion
    participant RT as RecentTasksService
    participant UW as UploadWindowsService
    UI->>TA: run(action, taskIds) or defaultOpen or thumbnailClick
    TA->>TS: get(ids)
    TA->>FS: exists(file, thumbnail) to build TaskItemStatus
    alt open actions
        TA->>L: open-url, open-path or reveal
    else copy actions
        TA->>CB: copyText(lines joined with CRLF)
        TA-->>UI: action-completed sound
    else hook actions (edit, beautify, effects, pin, trim, analyze, combine, upload)
        TA->>TA: host hook, only for the right file kind
    else delete-file
        TA->>UI: confirm, then fs.trash (the Trash / Recycle Bin)
    end
    TC->>RT: add(info, time) when URL, shortened URL or file exists
    TC->>UW: showAfterUpload(taskId) from the completion-toast branch
```

## 1. Toast notification window

- Config: duration (`ToastWindowDuration` s, default 3), fade duration (default 1 s), placement
  (`ToastWindowPlacement`, 9 positions, default bottom-right) on the active screen, size (default 400×300; rebuild: fixed 400×300 in `NotificationService`, not a setting), title,
  text (result or `BalloonTipContentFormat`), image thumbnail (capture) or file preview, URL, file path, action
  buttons (`ToastWindowButtons`, size `ToastWindowButtonSize`), click actions.
- Behaviour (`NotificationWindow.cs`):
  - Appears topmost without stealing focus, on the monitor **under the mouse cursor** (`:315-330`), at the placement
    offset.
  - **Single window:** a new toast closes the current one first (`:58,114-127`). Rebuild: `createNotificationService.open` (`services/notification-service.ts`).
  - Suppressed when `DisableNotificationsOnFullscreen` and a fullscreen app is active, or when toasts after task completion are off (unless a duration is forced, e.g. tips).
  - **Hover** reveals the action buttons and the caption and cancels the fade; leaving restarts the countdown
    (`:397-443`). After the duration it fades out.
  - Captures and recordings close the active toast first when `ToastWindowAutoHide` (`CloseActiveWindow`).
  - **Availability rules** (`CanExecute`, `:642-657`): Annotate, Copy image and Pin need an **image file**; Copy file,
    Copy file path, Open file, Open folder, Upload and Delete need a file; Copy URL and Open URL accept a URL or fall
    back to the file. A button whose action is unavailable is hidden; an unavailable click action does nothing.
  - Informational tips (`ShowNotificationTip`, flow 07 §7) reuse the default buttons, filtered by these rules, so a
    text-only tip shows no file buttons.
- **Click actions** (`ToastClickAction`) for left (default OpenUrl), right (default CloseNotification), middle
  (default AnnotateImage) clicks and for each button:

| Action | Behaviour |
|---|---|
| `CloseNotification` | close |
| `AnnotateImage` | open the file in the editor (image files only) |
| `CopyImageToClipboard` | copy the image from the file |
| `CopyFile` | file drop list |
| `CopyFilePath` | copy path text |
| `CopyUrl` | copy URL, else file path |
| `OpenFile` | open with the default app |
| `OpenFolder` | open folder selecting the file |
| `OpenUrl` | open URL in the browser (if any) |
| `Upload` | upload the file (default task settings) |
| `PinToScreen` | pin the file |
| `DeleteFile` | confirm, then **move the file to the Trash / Recycle Bin**, not delete it for good: original `NotificationWindow` `ToastClickAction.DeleteFile` calls `FileHelpers.DeleteFile(path, true)` (`FileSystem.DeleteFile(.., RecycleOption.SendToRecycleBin)`); a missing file is not an error. `$TS` deleted for good (`services.fs.rm`): a deviation that is not followed. When the Trash refuses, the file stays and the user is told with a tip (`notifications.show_tip`), never a permanent-delete fallback |

- Default buttons: Copy image, Annotate, Pin to screen, Upload. Each button: action, label, icon, "dismiss
  notification" flag.

## 2. Task list actions (`UploadInfoManager`) — main window context menu and toolbar

Work on the selected tasks (multi-select where it makes sense):

| Group | Actions |
|---|---|
| Open | URL, shortened URL, thumbnail URL, deletion URL, file, thumbnail file, folder; **default open** (`TryOpen`: short URL → URL → file) |
| Copy | URL, shortened URL, thumbnail URL, deletion URL, file (drop list), image, image dimensions (`W x H`), text (file contents), thumbnail file, thumbnail image, HTML link/image/linked image, forum (BBCode) link/image/linked image, Markdown link/image/linked image, file path, file name, file name with extension, folder, custom formats (`ClipboardContentFormats`); **default copy** (`TryCopy`: short URL → URL → path) |
| Other | show image preview, show errors, stop upload, upload (file again), download (URL to file), edit image, trim video, trim animated GIF, beautify image, add image effects, pin to screen, delete file(s) (confirm; to the Trash / Recycle Bin, see below), shorten URL with a chosen shortener, share URL with a chosen service, Google Lens search, Bing visual search, show QR code, analyze image, OCR, resize images, combine images (vertical/horizontal), show response, clear from list |

Thumbnail view click (`ThumbnailClickAction`): Default (opens on a click: an image in the viewer, any other file with the system), Select (only selects; a double click opens the file, with any other rule a double click does nothing), open image
viewer, open file, open folder, open URL, edit image.
Deviation: `TaskActionsService.thumbnailClick` (`services/task-actions-service.ts`) makes **Default** act on a single click (an image opens the viewer on all shown
images, any other file opens), **Select** only selects, and `thumbnailDoubleClick` opens the file only for `Select`. Option `ShowMostRecentTaskFirst` orders the list.

Status: `TaskActionsService.run` has no handler yet for download, resize images, shorten URL, share URL, Google Lens search, Bing visual search, show QR code
and OCR: they are listed in `PENDING_ACTIONS` and answer `not-available-yet` (card not identified). Upload, edit/beautify image, add effects, pin, trim video/GIF,
analyze image, combine images and show response run only when the host provides the hook (the desktop wires them in `apps/desktop/src/main/index.ts`).
Multi-select copy joins one entry per line with CRLF; delete file asks for confirmation, keeps the list entry and moves the file to the Trash / Recycle Bin, not away for good (original `UploadInfoManager.DeleteFiles` calls `FileHelpers.DeleteFile(filePath, true)`; `$TS` deleted for good, a deviation that is not followed; the history window's "delete file and history item" stays a permanent delete, as in the original); the default copy (`TryCopy`) and open (`TryOpen`) follow the original order.

## 3. After-upload window (`ShowAfterUploadWindow`)

Preview (image), list of link formats grouped (URL, shortened URL, thumbnail URL, forum/HTML/wiki image and linked
image — image formats only for image URLs — plus custom `ClipboardContentFormats`), copy selected format
(double-click copies), copy image, open link, open file, open folder, close; `AutoCloseAfterUploadForm` closes it
after an action. It opens only from the completion-toast branch (flow 07 §3): no toast → no window.

## 4. Recent tasks

- On completion with a non-empty result: add `{FilePath, URL, ThumbnailURL, DeletionURL, ShortenedURL, Time}`;
  queue capped by `RecentTasksMaxCount` (1–100, default 10; `RecentTasksService.add`, entry recorded when shortened URL, URL or file path is non-empty); saved to `ApplicationConfig.RecentTasks` only when
  `RecentTasksSave`.
- Tray **Recent items** submenu (`RecentTasksShowInTrayMenu`, order `RecentTasksTrayMenuMostRecentFirst`): each item
  → Copy / Open.
- Main window: when `RecentTasksSave` and `RecentTasksShowInMainWindow` and the list is empty at startup, recent tasks
  are shown as `History` rows.

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-16-01 | Each click action and button; one-toast-at-a-time; hover pause; fullscreen suppression; auto-hide on capture. | P1-28, P3-17 | P3-30 |
| FS-16-02 | Second toast replaces the first; hovering keeps it open and shows buttons; toast shown on the monitor under the cursor. | P1-28, P3-17 | P3-30 |
| FS-16-03 | Availability: text-only tip shows no file buttons; Annotate on a non-image file does nothing. | P1-28, P3-17 | P3-30 |
| FS-16-04 | Thumbnail view: each `ThumbnailClickAction`; `ShowMostRecentTaskFirst` ordering. | P1-28, P3-17 | P3-30 |
| FS-16-05 | Every task action (E2E on a completed task with URL + file + thumbnail), multi-select copy joins lines. | P1-28, P3-17 | P3-30 |
| FS-16-06 | After-upload window formats for image vs non-image URLs; custom formats. | P1-28, P3-17 | P3-30 |
| FS-16-07 | Recent tasks cap, persistence switch, tray order. | P1-28, P3-17 | P3-30 |
