# 06 · Image task pipeline (after capture)

Sources: `$ORIG/ShareX/UploadManager.cs` (`RunImageTask`), `QuickTaskMenu.cs`, `QuickTaskInfo.cs`,
`Presentation/AfterCapture/AfterCaptureWindow*.cs`, `WorkerTask.cs`, `TaskHelpers.cs` (`PrepareImage`,
`SaveImageAsStream`, `GetFileName`, `GetScreenshotsFolder`, `HandleExistsFile`, `CreateThumbnail`,
`ApplyImageEffects`, `BeautifyImage`, `AnnotateImage`, `PrintImage`, `PinToScreen`), `TaskInfo.cs`.

## Sequence diagram

Verified against `packages/core/src/services/image-task-service.ts` (`runImageTask`, `register`),
`features/pipeline/{plan-task,plan-after-capture,plan-file-jobs,interactive,encoding,file-exists,completion}.ts`,
`services/image-pipeline-service.ts` and `services/task-service/task-service.ts`.

Creating the task (`ImageTaskService.runImageTask`):

```mermaid
sequenceDiagram
    autonumber
    participant Src as Capture / editor / clipboard
    participant ITS as ImageTaskService
    participant UI as TaskInteraction (windows)
    participant Up as UploadService
    participant TS as TaskService

    Src->>ITS: runImageTask(image, metadata, taskSettings)
    opt ShowQuickTaskMenu and not skipQuickTaskMenu
        ITS->>UI: chooseQuickTask(presets)
        alt Cancel
            ITS-->>Src: undefined (nothing happens)
        else preset
            ITS->>ITS: replace afterCapture and afterUpload sets for this run
        end
    end
    opt ShowAfterCaptureWindow and not skipped
        ITS->>Up: destinationChoices(image)
        ITS->>UI: reviewAfterCapture(preview, file name, flags, destinations)
        alt Cancel
            ITS-->>Src: undefined
        else Continue or Copy
            ITS->>ITS: apply flags, destination, custom file name
        end
    end
    ITS->>ITS: getFileName (name pattern) and update auto-increment counter
    ITS->>ITS: planTaskThread(after-capture steps, file jobs, ocr, rewind)
    opt isUploadJob (UploadImageToHost)
        ITS->>Up: planUploadSteps (flow 08)
    end
    ITS->>TS: add(job Job, steps, payload)
    TS-->>ITS: task id (starts per UploadLimit, flow 07)
```

Steps run by the task service, in plan order:

```mermaid
sequenceDiagram
    autonumber
    participant TS as TaskService
    participant X as Step executors (ImageTaskService)
    participant Ops as ImagePipelineOps
    participant UI as TaskInteraction
    participant FS as FileSystem
    participant Cl as ClipboardService

    TS->>X: clear-clipboard (AutoClearClipboard and upload job)
    opt BeautifyImage / AnnotateImage
        X->>UI: annotate(png, fromTask)
        UI-->>X: new image or undefined (cancel stops the task)
    end
    opt AddImageEffects
        X->>UI: chooseImageEffects (if ShowImageEffectsWindowAfterCapture)
        X->>Ops: applyImageEffects(random or selected preset)
        Note over X,Ops: empty result stops the task
    end
    X->>Cl: copy-image, then pin, print (optional providers)
    X->>Ops: encode (format, PNG options, auto JPEG)
    alt SaveImageToFile or AnalyzeImage
        X->>FS: save-file in screenshots folder, FileExistAction rule
    end
    opt SaveImageToFileWithDialog
        X->>UI: pickSavePath (last save directory)
    end
    opt SaveThumbnailImageToFile
        X->>Ops: makeThumbnail then save next to the file
    end
    opt upload or OCR or actions follow and nothing saved
        X->>FS: persist-recovery (recovery folder)
    end
    X->>X: file jobs on saved file (actions, copy file/path/folder, reveal, analyze, QR)
    X->>X: ocr, rewind-stream, then upload steps (flow 08)
    TS->>TS: complete task, completion hook (flow 07)
    Note over TS,FS: DeleteFile runs in the completion hook, only after every requested upload succeeded (X1)
```

## 1. `RunImageTask(metadata, taskSettings, skipQuickTaskMenu, skipAfterCaptureWindow)`

Entry for captures, editor results, beautifier, combiner, scrolling capture, auto capture, clipboard images, QR
uploads, drag-dropped bitmaps, native-messaging images.

1. `taskSettings ??= default`. Requires an image.
2. **Quick task menu** (`ShowQuickTaskMenu` and not skipped): a menu at the cursor lists the quick-task presets
   (`QuickTaskPresets`; each = name + after-capture set + after-upload set; separators allowed) plus "Continue"
   (run with current settings), "Edit this menu…" (opens the quick task menu editor) and "Cancel". Choosing a preset replaces `AfterCaptureJob`/`AfterUploadJob` for this
   run; then re-enter with `skipQuickTaskMenu = true`. Cancel → nothing.
3. **After-capture window** (`ShowAfterCaptureWindow` and not skipped): preview, editable **file name** (default from
   the name pattern), toggle after-capture tasks (all except None / ShowQuickTaskMenu / ShowAfterCaptureWindow),
   after-upload tasks, and destination choice for this run; buttons **Continue** (apply choices), **Copy** (set
   after-capture to `CopyImageToClipboard` only), Cancel. Accepted → create the task with the custom file name.
4. Create `WorkerTask.CreateImageUploaderTask(metadata, settings, customFileName)`:
   job `Job`, data type Image, file name = custom name + `.bmp` or `GetFileName(settings, "bmp", metadata)` (the
   extension is replaced at encode time), keeps metadata and image. `TaskManager.Start(task)` → flow 07.
   Rebuild: the placeholder extension is `png` (`getFileName(..., "png", ...)`), replaced at encode time by
   `withEncodedExtension`; the name from the after-capture window is used only when it differs from the generated one;
   the auto-increment counter is written back to settings on every generated name. "Edit this menu…" and the Copy
   button are handled by the interaction windows (`interactive.ts` `applyAfterCaptureWindow` models Copy); the
   service itself only branches on preset / continue / cancel.

## 2. Worker thread (`WorkerTask.ThreadDoWork`)

1. Build `TaskReferenceHelper` (data type, FTP override index, custom uploader override index, text format).
2. `StopRequested = !DoThreadJob()` (§3).
3. `OnImageReady` (thumbnail for the main window list).
4. If not stopped: if it is an upload job (`IsUploadJob`) and upload is allowed (`IsUploadAllowed`: policy and
   `DisableUpload` setting, each with a message) → `DoUploadJob` (flow 08 §6); else `IsURLExpected = false`.
5. `finally` (§6): keep the image for the toast if toasts are on; dispose streams; clear an early-copied URL on
   failure; **DeleteFile** rule.
6. If not stopped and a URL was expected and no error: empty URL → error "URL is empty"; else `DoAfterUploadJobs`
   (flow 08 §7).

`IsUploadJob`: for `Job` tasks = `AfterCaptureJob` has `UploadImageToHost`; data/file/text/shorten/share/
download-upload tasks are always upload jobs.

## 3. `DoThreadJob`

1. Upload job and `AutoClearClipboard` → clear the clipboard.
2. `Download` / `DownloadUpload` tasks → download (flow 08 §4); failure stops; pure `Download` ends here.
3. `Job` task → `DoAfterCaptureJobs` (§4) then `DoFileJobs` (§7); either returning false stops the task.
4. `TextUpload` with text → `DoTextJobs` (flow 08 §3).
5. `FileUpload` with `UseAfterCaptureTasksDuringFileUpload` → `DoFileJobs`.
6. `DoOCR` flag → OCR the image (flow 15 §1) — **after** saving, so the `.txt` lands next to the file.
7. Rewind the upload stream.

Rebuild: the same order is produced as a flat plan by `planTaskThread` (`features/pipeline/plan-task.ts`) and run by
`TaskService.run` (a step returning `{ stop: true }` ends the plan as Stopped; a thrown error is added to the task
errors). `IsUploadAllowed`, "URL is empty" and the after-upload gate are steps of the upload plan (flow 08). Status
text is "Preparing" for `Job`/`TextUpload`, else "Starting". Status: not implemented yet (no card identified): step 5
`FileUpload` + `UseAfterCaptureTasksDuringFileUpload` → `DoFileJobs`: `createUploadTasks.stepsFor`
(`upload-tasks-service.ts`) keeps only the `download`, `text-jobs`, `clear-clipboard` and `rewind-stream` steps of the
thread plan, so file jobs and OCR never run for file uploads (only `runFileJob` for finished recordings runs file jobs).

## 4. After-capture tasks (`DoAfterCaptureJobs`) — order and conditions

No image → nothing. Then, in this order:

| # | Flag | Behaviour | Can stop the task |
|---|---|---|---|
| 1 | `BeautifyImage` | Opens the **image editor in task mode with the background (beautifier) panel**, the user confirms; result replaces the image | yes (cancel → null) |
| 2 | `AddImageEffects` | If `ShowImageEffectsWindowAfterCapture` → effects dialog (choose preset; selection saved). Then apply a random preset (`UseRandomImageEffect`) or the selected preset `SelectedImageEffectPreset` | yes (empty result) |
| 3 | `AnnotateImage` | Image editor in task mode; result replaces the image (skipped when already annotated in the overlay, flow 05 §1) | yes (cancel) |
| 4 | `CopyImageToClipboard` | Copy the image (`ClipboardHelpers.CopyImage(image, fileName)`) | no |
| 5 | `PinToScreen` | Pin a copy of the image (flow 14 §5) | no |
| 6 | `SendImageToPrinter` | Print (dialog unless `DontShowPrintSettingsDialog`) | no |
| — | (metadata) | `Info.Metadata.Image = image` | — |
| 7 | encode | If any of `SaveImageToFile`, `SaveImageToFileWithDialog`, `DoOCR`, `UploadImageToHost`, `AnalyzeImage`: `PrepareImage` (§9) → upload stream + final extension | — |
| 8 | `SaveImageToFile` (also when only `AnalyzeImage`) | Folder = `GetScreenshotsFolder` (§8); path via `HandleExistsFile` (§10); write; `Info.FilePath` set | no (empty path = skipped) |
| 9 | `SaveImageToFileWithDialog` | Save dialog starting at the last save directory (else screenshots folder), filter by extension; repeats until saved or cancelled; remembers the directory | no |
| 10 | `SaveThumbnailImageToFile` | Thumbnail next to the saved file (or in the screenshots folder) (§11) | no |

Remaining flags are file jobs (§7), upload (`ShowBeforeUploadWindow`, `UploadImageToHost`, flow 08), OCR (§3.6), and
`DeleteFile` (§6). `ShowQuickTaskMenu`/`ShowAfterCaptureWindow` run before the task (§1).

Rebuild differences (`image-task-service.ts`, `plan-after-capture.ts`, `plan-file-jobs.ts`):
- Rows 4–6 (copy, pin, print) and OCR/analyze/QR use the PNG made from the image (`pngOf`, cached), not the saved
  file; pin, print, OCR, analyze and QR are optional providers, and a host without one (CLI, web) logs "cannot run the
  after-capture step" and skips it instead of failing the task.
- Row 9: the save dialog is asked **once** (`interaction.pickSavePath`); cancel skips the save, there is no repeat loop.
  The dialog result is written without the file-exists rule.
- `AnalyzeImage` (§7.4) opens Analyze image with the PNG image, not the saved file; `ScanQRCode` (§7.5) uses the saved
  file when it exists.
- `PerformActions` only runs when at least one external program is active; the copy-file/path/folder choice is exactly
  one of the three, as in the original.
- Row 8 and every write use an exclusive create (`writeFileIfAbsent`) so a file another task created meanwhile is
  never overwritten (review RF-17); the file-exists rule is re-applied on a clash.

## 5. Persist-before-risk (rebuild rule, **Deviation X2**)

If nothing was saved (no `SaveImageToFile*`) and an upload, action, or OCR follows, write the encoded image to a
recovery folder first, so a failure never loses the capture.
Implemented as the `persist-recovery` step (`plan-after-capture.ts`, `image-task-service.ts`): planned when an upload,
OCR or active action follows and neither `SaveImageToFile` nor `AnalyzeImage` saves the file; skipped at run time when
a file path already exists or when there is no recovery folder (`<personal>/Recovery`, none in sandbox mode).

## 6. `finally` and `DeleteFile`

- `KeepImage = image != null && ShowToastNotificationAfterTaskCompleted`.
- If the URL was copied early and the task stopped / failed / has no URL, and the clipboard holds text → clear it.
- **DeleteFile** (original): for `Job` tasks (or `FileUpload` with `UseAfterCaptureTasksDuringFileUpload`) with
  the flag set and an existing `FilePath` → delete the file **regardless of upload success**.
  **Deviation X1:** delete only after every requested upload succeeded.
  Implemented in `features/pipeline/completion.ts` `shouldDeleteFile`, executed by the completion hook
  (`services/task-completion.ts`) after the task ended; a delete failure is logged and the file stays.

## 7. File jobs (`DoFileJobs`) — requires an existing `FilePath`

1. `PerformActions` (with external programs): for each active action (matching its `Extensions` filter) run it
   (flow 15 §14); if it produced a new file (`OutputExtension`), switch `FilePath` to it, dispose the old stream,
   delete the input when `DeleteInputFile`; a missing result file stops the task. If modified → file name extension
   updated, stream reloaded.
2. Exactly one of (first match): `CopyFileToClipboard` (file drop list), `CopyFilePathToClipboard`,
   `CopyFolderPathToClipboard`.
3. `ShowInExplorer` → open the folder selecting the file.
4. `AnalyzeImage` (image data) → analyze window with the file (flow 15 §6).
5. `ScanQRCode` (image data) → QR window decoding the file (flow 15 §2).

## 8. Screenshots folder (`GetScreenshotsFolder`)

1. Workflow override (`OverrideScreenshotsFolder` + `ScreenshotsFolder`): name-pattern parse (file-path mode) → use.
2. Else parent = custom path (`UseCustomScreenshotsPath`: `CustomScreenshotsPath` if it exists or no fallback;
   else `CustomScreenshotsPath2` if it exists) or `<personal>/Screenshots`; subfolder pattern =
   `SaveImageSubFolderPatternWindow` when a window title is known and that pattern is set, else
   `SaveImageSubFolderPattern` (default `%y-%mo`); combine; absolute path.
3. Jobs `OpenScreenshotsFolder` open it (or the parent if not created yet).

## 9. Encoding (`PrepareImage` / `SaveImageAsStream`)

- Format = `ImageFormat` (PNG default; invalid values → PNG). PNG: bit depth (`ImagePNGBitDepth`: Default /
  Automatic / 32 / 24), filter (`ImagePNGFilter`), compression level 0–9; if `PNGStripColorSpaceInformation` strip
  color-space chunks. JPEG: background filled white, quality, subsampling. GIF: quantizer per `ImageGIFQuality`.
  BMP: 24/32 bit (`ImageBMPBitDepth`).
- **Auto JPEG:** when `ImageAutoUseJPEG` and the format is not JPEG: encode PNG with a size limit of
  `ImageAutoUseJPEGSize` × 1000 bytes; if exceeded → fill white and encode JPEG at `ImageJPEGQuality`, or with
  `ImageAutoJPEGQuality` search quality 70–100 (step 2) to fit the size; format becomes JPEG.
- File name extension is changed to the final format.

## 10. File exists (`HandleExistsFile`)

Only when the target exists: `FileExistAction` = Ask → file-exist window (use a new name typed by the user, enabled only when it differs; overwrite; use the unique
name `name (1).ext`; cancel — returns a path or empty), Overwrite → same path, UniqueName → `name (1).ext`…,
Cancel → empty (the save is skipped, the pipeline continues).

## 11. Thumbnail (`CreateThumbnail`)

When `ThumbnailWidth > 0 || ThumbnailHeight > 0` and (not `ThumbnailCheckSize` or the image is larger than both):
resize (0 = keep ratio), fill white, save as **JPEG quality 90** named `<name><ThumbnailName>.jpg` (default suffix
`-thumbnail`), with `HandleExistsFile`. Path stored in `Info.ThumbnailFilePath` (used by `$thumbnailfilename`).

## 12. File names (`GetFileName`)

Name parser (file-name mode) with the persisted auto-increment counter `NameParserAutoIncrementNumber`,
`NamePatternMaxLength`, `NamePatternMaxTitleLength`, custom time zone (`UseCustomTimeZone`); image size and window
title / process name from metadata; pattern = `NameFormatPatternActiveWindow` when a window title is known and the
pattern is set, else `NameFormatPattern` (default `%ra{10}`; window default `%pn_%ra{10}`); the counter is written back.

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-06-01 | Table-driven test over every flag of §4 and §7, verifying order and side effects (file, clipboard, pin, print stub). | P1-20, P2-04, P3-15 | P3-30 |
| FS-06-02 | Quick task preset changes tasks for one run only; after-capture window rename and Copy shortcut. | P1-20, P2-04, P3-15 | P3-30 |
| FS-06-03 | Auto JPEG at, below and above the threshold, with and without auto quality. | P1-20, P2-04, P3-15 | P3-30 |
| FS-06-04 | File exists: each action; Ask → cancel skips save but the task continues. | P1-20, P2-04, P3-15 | P3-30 |
| FS-06-05 | Thumbnail rules (`ThumbnailCheckSize`, ratio). | P1-20, P2-04, P3-15 | P3-30 |
| FS-06-06 | Subfolder pattern with/without window title; secondary custom path fallback. | P1-20, P2-04, P3-15 | P3-30 |
| FS-06-07 | DeleteFile with upload success/failure (rebuild deviation X1). | P1-20, P2-04, P3-15 | P3-30 |
| FS-06-08 | Actions producing a new file switch the uploaded file. | P1-20, P2-04, P3-15 | P3-30 |
| FS-06-09 | Quick task menu (S-SHELL-12) and after-capture window (S-PIPE-01): every control (E2E). | P1-20, P2-04, P3-15 | P3-30 |
| FS-06-10 | File exists window (S-PIPE-04): each of the four choices (E2E). | P1-20, P2-04, P3-15 | P3-30 |
| FS-06-11 | Encoding options: PNG bit depth/filter/compression/strip colour space, JPEG quality/subsampling/white fill, GIF quality, BMP depth (goldens). | P1-20, P2-04, P3-15 | P3-30 |
