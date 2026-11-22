# 07 · Task queue and completion

Sources: `$ORIG/ShareX/{TaskManager,WorkerTask,TaskInfo,RecentTaskManager,RecentTask}.cs`, `TaskHelpers.cs`
(`PlayNotificationSoundAsync`, `ShowNotificationTip`), `Presentation/Notification/*`.

## Sequence diagram

Verified against `packages/core/src/services/task-service/task-service.ts`, `services/task-completion.ts`,
`features/pipeline/completion.ts`, `services/notification-service.ts`, `services/settings-service.ts` (`onQueueIdle`),
`apps/desktop/src/main/{pipeline,index,main-window,tray}.ts`.

Queue and start (`TaskService.add` / `pump`):

```mermaid
sequenceDiagram
    autonumber
    participant Creator as ImageTaskService / UploadTasks
    participant TS as TaskService
    participant Step as Step executors
    participant Win as MainWindow / Tray

    Creator->>TS: add(definition)
    TS->>TS: status InQueue, emit taskAdded
    TS->>TS: pump()
    loop each InQueue task, not stop-requested
        alt uploadLimit > 0 and working >= uploadLimit
            TS->>TS: leave InQueue (pump runs again when a task ends)
        else slot free
            TS->>TS: run(task): Preparing, then Working
            loop each plan step
                TS->>Step: execute(step)
                Step-->>TS: continue, or stop true
                Step-->>Win: taskProgress events (average in title, tray, taskbar)
            end
        end
    end
    Note over TS: stop(): InQueue completes at once as Stopped, running tasks are aborted and show Stopping
```

Completion (`TaskService.complete` then the hook of `registerTaskCompletion`):

```mermaid
sequenceDiagram
    autonumber
    participant TS as TaskService
    participant TC as TaskCompletion hook
    participant H as HistoryService / RecentTasksService
    participant N as NotificationService
    participant UW as After-upload window
    participant FS as FileSystem / Clipboard
    participant Set as SettingsService
    participant App as Desktop lifecycle

    TS->>TS: end time, status Stopped / Failed / Completed
    TS->>TC: onCompleted(info)
    TC->>TC: decideCompletion(status, result text, flags)
    opt historySaveTasks and result (and URL if historyCheckURL)
        TC->>H: history.record(info)
    end
    opt result text not empty
        TC->>H: recent.add + persist
    end
    alt Failed
        TC->>N: playSound(Error), toast with first error text
    else Completed, not ShareURL, result not empty
        TC->>N: playSound(TaskCompleted), toast with BalloonTipContentFormat
        opt toast shown and ShowAfterUploadWindow and upload job
            TC->>UW: showAfterUpload(taskId)
        end
    end
    TC->>FS: clear early copied URL, apply DeleteFile rule
    TS->>TS: emit taskCompleted, pump next tasks
    opt no task queued or running
        TS->>Set: queueIdle then onQueueIdle (saveSettingsAfterTaskCompleted)
        TS->>App: queueIdle then exit when -AutoClose
    end
```

## 1. Task states

`InQueue → Preparing → Working → (Stopping) → Stopped | Failed | Completed`; `History` = a row restored from recent
tasks (not runnable). `Info.Status` holds the localized status text ("Preparing", "Starting", "Uploading",
"Downloading", "Stopping", "Stopped", "Error", "Done").

## 2. Start (`TaskManager.Start(task)` → `StartTasks`)

1. Add to `Tasks`, subscribe to task events (status, image ready, upload started/progress/completed, completed,
   destination-settings requested), raise `TaskAdded`.
2. `StartTasks`: start `InQueue` tasks in order; **`UploadLimit` = 0 → all**, else only up to
   `UploadLimit − working` at a time. (`UploadLimit` counts all working tasks, not only uploads.)
3. `WorkerTask.Start`: only when `InQueue` and not stop-requested; set start time; `Prepare` (status `Preparing`,
   text "Preparing" for job/text tasks else "Starting"); run `ThreadDoWork` on a background STA thread.
   Rebuild: `TaskService.run` sets `Preparing` with that text and immediately `Working`, then awaits the plan steps
   asynchronously (no thread). Events are `taskAdded/taskStatusChanged/taskProgress/taskCompleted/taskRemoved/queueIdle`;
   the "destination settings requested" event is replaced by `UploadServiceDeps.requestDestinationSettings` (flow 08).
   Status texts are keys the UI translates. `History` exists in `TASK_STATUSES` and is used for restored rows.

## 3. Completion (`OnTaskCompleted` → `TaskManager.Task_TaskCompleted`)

1. Task side: end time; status = `Stopped` if stop requested, `Failed` if the result has errors, else `Completed`.
2. Manager side (`try`):
   1. `RequestSettingUpdate` → refresh menus.
   2. `result = info.ToString()` = URL text (`UploadResult.ToString()`: shortened URL first, else URL) or the file
      path when there is no URL.
   3. If `result` is non-empty:
      - **History:** if `HistorySaveTasks` and (not `HistoryCheckURL` or a URL/short URL exists) → append a history
        item asynchronously (file name, path, end time, data type, host, URL, thumbnail URL, deletion URL, short URL,
        tags `WindowTitle`/`ProcessName`).
      - **Recent tasks:** add (flow 16 §4).
   4. `Stopped` → nothing more.
   5. `Failed` → error sound; toast (5 s) with the first error's title and text, when toasts are enabled and not
      suppressed by fullscreen (`DisableNotificationsOnFullscreen`).
      Deviation: the rebuild's failed toast is titled "Task failed", shows the first error's **text**, and uses the
      normal `ToastWindowDuration` instead of 5 s (`task-completion.ts`, `notification-service.ts`).
   6. `Completed` (not stopped, not a share-URL job, non-empty result) → task-completed sound; text =
      `BalloonTipContentFormat` parsed with upload-info tokens, else the result; toast (when enabled and not
      fullscreen-suppressed) with duration, fade, placement, size, click actions, buttons, file path, image, title
      "ShareX - Task completed", text, URL; `KeepImage = true` for the toast thumbnail. **Inside that toast branch**
      (`TaskManager.cs:259-287`): if `ShowAfterUploadWindow` and it is an upload job → after-upload window
      (flow 16 §3). So with toasts disabled, or suppressed by fullscreen, the after-upload window does **not** open.
      The rebuild keeps this coupling (parity).
      Rebuild details: the toast title is "Upload completed" for upload jobs, else "Task completed" (not "ShareX - Task
      completed"); the toast size is fixed at 400 × 300; `BalloonTipContentFormat` is parsed with name-pattern tokens
      first, then upload-info tokens. History/recent/sound do not depend on the toast. Status: not implemented yet (no
      card identified): fullscreen suppression on desktop, because `registerTaskCompletion` is wired with
      `fullscreenActive: () => false` in `apps/desktop/src/main/pipeline.ts`.
3. `finally`: raise `TaskChanged`; if the queue is idle and `-AutoClose` → exit the app; else start next queued
   tasks, update progress UI, and if `SaveSettingsAfterTaskCompleted` and idle → save all settings (async).
   Rebuild: the idle moment is the `queueIdle` event of `TaskService`; two independent listeners react to it —
   `SettingsService.onQueueIdle` (saves all settings when `saveSettingsAfterTaskCompleted`) and the desktop main
   process (`apps/desktop/src/main/index.ts`, `shouldAutoClose` → `lifecycle.exit()`). Next queued tasks start in
   `pump()` before `queueIdle`. The completion hooks run one at a time before the next task starts; a failing hook is
   logged and added to the task errors without blocking the queue.

## 4. Stop and remove

- `Stop()`: `InQueue` → complete immediately as stopped; `Preparing`/`Working` → ask the uploader to stop, status
  `Stopping`. `StopAllTasks()` (job `StopUploads`, exit) stops every task.
- `Remove(task)` (main window "clear/remove"): stop, remove, dispose.
  Rebuild: `TaskService.remove` stops the task, forgets it and emits `taskRemoved`; "clear" in
  `task-actions-service.ts` removes every task that is not queued/running. Finalizing a task releases its payload
  (pixels, bytes) so a listed row keeps only its info.

## 5. Progress UI (`UpdateProgressUI`)

When tasks are `Working`: average progress of tasks with progress → main window title `ShareX - 42.0%`, tray icon
with a progress ring (when `TrayIconProgressEnabled` and `ShowTray`, color #1074C1, updated only on change), taskbar
progress (Windows, `TaskbarProgressEnabled`). Idle → plain title, normal tray icon, no taskbar progress.
Rebuild: implemented in `apps/desktop/src/main/main-window.ts` (title via `mainWindowTitle`, `setProgressBar` when
`taskbarProgressEnabled`) and
`tray.ts` (`averageProgress` over `Working` tasks, ring only with `trayIconProgressEnabled`, redrawn on change).

## 6. Sounds (`PlayNotificationSoundAsync`)

| Sound | Enabled by | Custom file setting |
|---|---|---|
| Capture | `PlaySoundAfterCapture` | `UseCustomCaptureSound` + `CustomCaptureSoundPath` |
| Task completed | `PlaySoundAfterUpload` | `UseCustomTaskCompletedSound` + path |
| Action completed (tools, OCR, pin, recording stop, etc.) | `PlaySoundAfterAction` | `UseCustomActionCompletedSound` + path |
| Error | `PlaySoundAfterUpload` | `UseCustomErrorSound` + path |

Built-in sounds play synchronously; custom files asynchronously.
Rebuild: `soundPlan` in `notification-service.ts` implements this table; the host `SoundPlayer` decides how a built-in
or `{ path }` sound plays (no sync/async distinction in core). The Capture sound is played by `CaptureService`
directly (flow 05 §1.5), without the custom-file setting. The task-completed and error sounds are chosen by
`decideCompletion` and played regardless of whether a toast is shown.

## 7. Informational toasts (`ShowNotificationTip`)

Used by tools and toggles (e.g. "Hotkeys disabled", "Copied to clipboard: …"): default task settings' toast duration,
fade, placement, size, buttons; title defaults to "ShareX".
Rebuild: `NotificationService.showTip` (`notification-service.ts`) builds the toast from the general settings it is
given (title default "ShareX", duration `ToastWindowDuration`); it is not gated by `showToastNotificationAfterTaskCompleted`
or fullscreen. Callers pass the default task settings (e.g. the capture "window not found" message in `pipeline.ts`).

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-07-01 | `UploadLimit` 0/1/2 with 5 queued tasks; next task starts when one completes. | P1-25, P1-27, P1-28 | P3-30 |
| FS-07-02 | Stop in each state; stop-all. | P1-25, P1-27, P1-28 | P3-30 |
| FS-07-03 | Completion: history only when `HistorySaveTasks` (+ `HistoryCheckURL` rule); recent tasks; failed → error toast with first error; completed → toast with `BalloonTipContentFormat`; fullscreen suppression; share-URL job silent. | P1-25, P1-27, P1-28 | P3-30 |
| FS-07-04 | `-AutoClose` exits when the last task completes. | P1-25, P1-27, P1-28 | P3-30 |
| FS-07-05 | `SaveSettingsAfterTaskCompleted` saves once when idle. | P1-25, P1-27, P1-28 | P3-30 |
| FS-07-06 | Progress title/tray/taskbar averaging. | P1-25, P1-27, P1-28 | P3-30 |
| FS-07-07 | After-upload window opens only when the completion toast is shown (toast disabled → no window). | P1-25, P1-27, P1-28 | P3-30 |
| FS-07-08 | Sounds: each of the four sounds plays when enabled; custom sound files used when set; error sound gated by `PlaySoundAfterUpload`. | P1-25, P1-27, P1-28 | P3-30 |
| FS-07-09 | Informational toast after a tool action (e.g. hotkeys disabled) uses the default toast settings. | P1-25, P1-27, P1-28 | P3-30 |
| FS-07-10 | Remove a task from the list stops and disposes it. | P1-25, P1-27, P1-28 | P3-30 |
