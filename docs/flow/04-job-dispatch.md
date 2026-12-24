# 04 · Job dispatch (`TaskHelpers.ExecuteJob`)

Every trigger (hotkey, workflow menu, tray/menu item, CLI `-<Job>`, actions toolbar, quick start) ends in
`TaskHelpers.ExecuteJob(taskSettings, job, filePath?)`:

1. `job == None` → nothing.
2. Log "Executing: <job>".
3. `safe = GetSafeTaskSettings(taskSettings)` (flow 03 §2).
4. Switch on the job (table). `filePath` comes from the CLI (`-ImageEditor "C:\a.png"`), from shell integration, or
   is `null`.

Legend for "Flow": the document that specifies the handler.

*Rebuild implementation (verified):* `packages/core/src/services/job-service.ts` (dispatch),
`packages/core/src/features/jobs/requirements.ts` (capability gate, `SHELL_JOBS`), `packages/core/src/domain/jobs/job-type.ts` (catalog),
handlers registered in `packages/core/src/services/{upload-tasks,capture,recording,pin,image-viewer,scrolling-capture,auto-capture}-service.ts`
and `apps/desktop/src/main/{index,tool-jobs,shell-jobs,intents,menu-actions}.ts`.

## Sequence diagram

```mermaid
sequenceDiagram
    autonumber
    participant T as Trigger (HotkeyService, menu-actions, executeCommands)
    participant J as JobService
    participant R as requirements (missingFeature)
    participant S as resolveEffectiveTaskSettings
    participant H as Registered handler
    T->>J: execute job with filePath and optional taskSettings
    alt job is None
        J-->>T: nothing happens
    else job not in catalog
        J-->>T: throws ValidationError
    else
        J->>R: missingFeature of job for desktop capabilities
        alt a required feature is missing
            R-->>J: feature name
            J-->>T: emits rejected and throws UnsupportedOnPlatformError
        else supported
            J->>S: task settings or app.defaultTaskSettings with defaults
            S-->>J: effective settings with job forced
            J->>J: log executing job and emit executing
            alt handler registered
                J->>H: handler with request
                H-->>J: done
            else no handler
                J-->>T: throws UnsupportedOnPlatformError job or job at card
            end
        end
    end
```

Shell jobs (`OpenMainWindow`, `OpenScreenshotsFolder`, `OpenHistory`, `OpenImageHistory`, `ToggleActionsToolbar`, `ToggleTrayMenu`, `ExitShareX`)
have a default handler that only emits a `shell` event; the desktop acts on it:

```mermaid
sequenceDiagram
    autonumber
    participant J as JobService
    participant M as Desktop main index.ts
    participant SJ as runShellJob
    participant H as ShellJobHost
    J->>M: shell event with job name
    M->>SJ: runShellJob job and host
    alt ExitShareX
        SJ->>H: requestExit
    else OpenHistory or OpenImageHistory
        SJ->>H: openHistory history or image-history
    else OpenMainWindow
        SJ->>H: showMainWindow
    else OpenScreenshotsFolder
        SJ->>H: openScreenshotsFolder
    else ToggleActionsToolbar
        SJ->>H: toggleActionsToolbar
    else ToggleTrayMenu
        SJ->>H: popUpTrayMenu
    end
```

*Verified differences from the steps above:*
- Step 1: `None` is a no-op in `JobService.execute`. Step 2: logged as "executing job" and an `executing` event is emitted.
- **Deviation:** before step 3 the rebuild refuses unknown jobs (`ValidationError`) and jobs whose platform feature is missing (`UnsupportedOnPlatformError`, event `rejected`); the original has no such gate (capability gating, architect §4.5).
- Step 3: `resolveEffectiveTaskSettings(options.taskSettings ?? app.defaultTaskSettings, defaults)` is the "safe settings" copy; `job` is forced to the executed job. A job with no handler throws `UnsupportedOnPlatformError` (`job.<name>`, or `job.<name>@<card>` when `markNotYetImplemented` named a card).
- **Deviation:** the CLI `-<Job>` path (`apps/desktop/src/main/intents.ts`) executes with no task settings, so default task settings apply. A named workflow executes its own effective settings plus `workflowIndex`.
- **Deviation:** every upload job except `StopUploads` first checks `disableUpload` and shows "Upload is disabled in the application settings." (`upload-tasks-service.ts`, FS-08-12).

## Upload (9)

| Job | With file path | Without | Flow |
|---|---|---|---|
| `FileUpload` | upload that file (or all files of a folder, recursively; `uploadFile` walks directories) | open-files dialog (multi-select, last folder remembered) → upload | 08 §1 |
| `FolderUpload` | — | browse folder → upload every file recursively | 08 §1 |
| `ClipboardUpload` | — | upload clipboard (image / text / file list); from the main-window or tray menu (`request.mainWindow`) it asks first while the content viewer is on, a hotkey uploads directly | 08 §2 |
| `ClipboardUploadWithContentViewer` | — | clipboard content viewer window → upload | 08 §2 |
| `UploadText` | — | text upload dialog → upload text | 08 §3 |
| `UploadURL` | — | URL dialog (prefilled from clipboard URL) → download + upload | 08 §4 |
| `DragDropUpload` | — | open the drag-and-drop window | 19 §5 |
| `ShortenURL` | — | shorten-URL dialog (prefilled) → shortener task | 08 §5 |
| `StopUploads` | — | stop all tasks (`tasks.stopAll`, not gated by `disableUpload`) | 07 §4 |

## Screen capture (11)

| Job | Handler | Flow |
|---|---|---|
| `PrintScreen` | `CaptureFullscreen` (all capture jobs: `CaptureService.capture(kind, taskSettings, { autoHideForm: false })`, `JOB_KINDS` in `capture-service.ts`) | 05 §3 |
| `ActiveWindow` | `CaptureActiveWindow` | 05 §3 |
| `ActiveMonitor` | `CaptureActiveMonitor` | 05 §3 |
| `RectangleRegion` | `CaptureRegion` (region overlay) | 05 §4 |
| `CustomRegion` | `CaptureCustomRegion` (`CaptureCustomRegion` rectangle) | 05 §3 |
| `CustomWindow` | `CaptureCustomWindow` (window title search) | 05 §3 |
| `LastRegion` | `CaptureLastRegion` (overlay if no last region yet) | 05 §5 |
| `ScrollingCapture` | open/start-stop scrolling capture window (`openWindow` then `startStop`) | 12 §1 |
| `AutoCapture` | open auto-capture window | 12 §2 |
| `StartAutoCapture` | start auto capture (window hidden logic) | 12 §2 |
| `StopAutoCapture` | stop auto capture | 12 §2 |

## Screen record (11)

| Job | Output | Start method | Flow |
|---|---|---|---|
| `ScreenRecorder` | video (FFmpeg/native) | region | 11 |
| `ScreenRecorderActiveWindow` | video | active window | 11 |
| `ScreenRecorderCustomRegion` | video | custom region | 11 |
| `StartScreenRecorder` | video | last region (`ScreenRecordRegion`) | 11 |
| `ScreenRecorderGIF` | GIF | region | 11 |
| `ScreenRecorderGIFActiveWindow` | GIF | active window | 11 |
| `ScreenRecorderGIFCustomRegion` | GIF | custom region | 11 |
| `StartScreenRecorderGIF` | GIF | last region | 11 |
| `StopScreenRecording` | stop | — | 11 §5 |
| `PauseScreenRecording` | pause/resume | — | 11 §5 |
| `AbortScreenRecording` | abort | — | 11 §5 |
| `StudioRecording` (addition, deviation X19) | raw tracks, then the Studio editor | region | plan v8 K-08 |

A recording job while recording is active acts as start/stop toggle (flow 11 §1). *Verified:* `recording-service.ts` `START_JOBS` -> `toggle`; a start problem or failure is shown in an output box. `PauseScreenRecording` toggles pause/resume by the current state.

## Tools (42)

| Job | With file path | Without | Flow |
|---|---|---|---|
| `ColorPicker` | — | color picker dialog (window job, `WINDOW_JOBS` in `tool-jobs.ts`; all plain "window" rows below hand the job's file over when it has one) | 15 §3 |
| `ScreenColorPicker` | — | pick a screen pixel → copy formatted text (screen frozen first, same failure message) | 15 §3 |
| `Ruler` | — | ruler window (the screen is frozen first; a failed capture shows "The screen could not be captured.") | 15 §12 |
| `MouseHighlighter` | — | toggle mouse highlighter | 15 §13 |
| `PinToScreen` | pin that file | pin-to-screen startup window (screen/clipboard/file) | 14 §5 |
| `PinToScreenFromScreen` | — | region selection → pin at the region's location | 14 §5 |
| `PinToScreenFromClipboard` | — | pin clipboard image (message if none) | 14 §5 |
| `PinToScreenFromFile` | pin that file | open-image dialog → pin | 14 §5 |
| `PinToScreenCloseAll` | — | close all pinned windows + sound (`service.closeAll`; sound not verified) | 14 §5 |
| `ImageEditor` | open file in editor (message if missing; *Status unverified:* `openStandaloneEditor` in `index.ts` reads the file with `fs.readFile` and no explicit missing-file message was found) | empty editor | 14 §2 |
| `ImageBeautifier` | open file in editor with background panel | open-image dialog → same (cancel ends it) | 14 §3 |
| `ImageEffects` | effects tool window on that image | open-image dialog → same | 14 §4 |
| `ImageViewer` | view that file | empty viewer | 14 §6 |
| `BackgroundRemover` | — | background remover window | 15 §9 |
| `ImageComparer` | — | window | 15 §8 |
| `IconConverter` | — | window | 15 §8 |
| `ImageCombiner` | — | window (preview, then image task) | 15 §8 |
| `ImageSplitter` | — | window | 15 §8 |
| `ImageResizer` | — | window | 15 §8 |
| `ImageConverter` | — | window | 15 §8 |
| `ImageWatermark` | — | window | 15 §8 |
| `ImageThumbnailer` | — | window | 15 §8 |
| `VideoConverter` | window with input (after FFmpeg check) | window (after FFmpeg check) | 15 §10 |
| `VideoTrimmer` | window with input | window | 15 §10 |
| `VideoThumbnailer` | — | window (after FFmpeg check) | 15 §10 |
| `AnimatedGifTrimmer` | window with input | window | 15 §10 |
| `AnalyzeImage` | analyze that file (rebuild addition used by task and history actions) | analyze window that captures a region itself | 15 §6 |
| `OCR` | OCR that file (`ocr.startFromFile`) | region selection → OCR (`startFromRegion`) | 15 §1 |
| `QRCode` | QR window decoding that image | QR window (prefilled with clipboard text if it fits) | 15 §2 |
| `QRCodeDecodeFromScreen` | — | QR window in screen-scan mode (`scan:screen`) | 15 §2 |
| `QRCodeScanRegion` | — | QR window in region-scan mode | 15 §2 |
| `HashCheck` | window with file | window | 15 §4 |
| `Metadata` | window with file | window | 15 §5 |
| `StripMetadata` | strip that file in place | browse file → strip (a message tells the result; cancel does nothing) | 15 §5 |
| `IndexFolder` | folder given by the job (rebuild: `request.filePath`) | **browse folder → index silently → upload as text** (not the window); an unindexable folder shows a message | 15 §7 |
| `ClipboardViewer` | — | window | 15 §13 |
| `BorderlessWindow` | — | window | 15 §11 |
| `ActiveWindowBorderless` | — | toggle borderless on the foreground window | 15 §11 |
| `ActiveWindowTopMost` | — | toggle topmost on the foreground window | 15 §11 |
| `InspectWindow` | — | window | 15 §11 |
| `NetworkMonitor` | — | window | 15 §13 |
| `MonitorTest` | — | window | 15 §13 |

Tools reachable only from menus (no job): Video player, Animated GIF maker, Remote storage browser, Directory
indexer window ("Index folder" menu item opens the window, unlike the job).

## Other (8)

| Job | Handler | Flow |
|---|---|---|
| `DisableHotkeys` | toggle hotkeys (`hotkeys.toggleDisabled` with the workflow's general settings; registered in `index.ts`) | 03 §3 |
| `OpenMainWindow` | activate main window (shell event → `showMainWindow`) | 19 |
| `OpenScreenshotsFolder` | open the current screenshots folder (or its parent if it does not exist yet) | 06 §8 |
| `OpenHistory` | history window | 17 |
| `OpenImageHistory` | image history window | 17 |
| `ToggleActionsToolbar` | show/hide actions toolbar | 19 §4 |
| `ToggleTrayMenu` | open the tray menu at the cursor | 19 §2 |
| `ExitShareX` | force close (recording check) (shell event → `lifecycle.requestExit`) | 01 §6 |

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-04-01 | One dispatch test per job (81) asserting the handler and the safe-settings copy passed to it. | P1-26 | P3-28 |
| FS-04-02 | File-path variants for every job that accepts one; missing file → message (ImageEditor) or no-op. | P1-26 | P3-28 |
| FS-04-03 | E2E: every job reachable from its hotkey, menu, tray or CLI path reaches its handler (table-driven over the 81 jobs, capability-gated jobs assert their "not supported" message). | P1-26 | P3-28 |
