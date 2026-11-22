# 15 · Tools

Sources: `$ORIG/ShareX/TaskHelpers.cs` (tool openers), `$ORIG/ShareX.Tools/Tools/*`, `$ORIG/ShareX.Tools/Integration/ToolsIntegration.cs`,
`$ORIG/ShareX.HelpersLib/{ExternalProgram.cs,Cryptographic/*,Presentation/ColorPicker/*}`, `$ORIG/ShareX.Avalonia/Windows/ScreenColorPicker*`.

Most tools end with the **action-completed sound** (flow 07 §6). "Image task" = `UploadManager.RunImageTask` (full
after-capture pipeline). Tools that need FFmpeg run `CheckFFmpeg` first (missing → message, tool not opened).

## Sequence diagram

Verified against `apps/desktop/src/main/tool-jobs.ts` (job registration), `packages/core/src/services/{ocr,indexer,actions,image-task}-service.ts`.

Tool jobs (hotkey, menu, drop) and the OCR / index folder / strip metadata flows:

```mermaid
sequenceDiagram
    participant Src as Hotkey, menu or CLI
    participant Jobs as JobService
    participant TJ as registerToolJobs (desktop tool-jobs.ts)
    participant Host as OCR host (ocr-host.ts)
    participant Ocr as OcrService
    participant Idx as IndexerService
    participant Up as UploadTasks
    Src->>Jobs: run(job, filePath?)
    Jobs->>TJ: handler of the job type
    alt window job (ColorPicker, HashCheck, Metadata, ImageCombiner ...)
        TJ->>TJ: openWindow(tool, filePath)
    else OCR
        TJ->>Host: startFromFile(path) or startFromRegion()
        alt OCROptions.Silent
            Host->>Ocr: runSilent(png, filePath)
            Note over Ocr: text to clipboard and file name.txt, no text clears the clipboard, then sound
        else window
            Host->>Ocr: recognize(overrides), service links, close writes name.txt
        end
    else IndexFolder
        TJ->>Idx: generate(folder from job or dialog)
        Idx-->>TJ: text and extension, or a message
        TJ->>Idx: upload(text, extension)
        Idx->>Up: uploadText
    else StripMetadata
        TJ->>TJ: metadata.strip(file in place), message with the result
    end
```

Actions (after-capture `PerformActions`, step `run-actions`):

```mermaid
sequenceDiagram
    participant IT as ImageTaskService (run-actions step)
    participant AS as ActionsService
    participant FS as FileSystem
    participant PL as ProcessLauncher
    IT->>AS: runAll(externalPrograms, file)
    loop each active program in list order
        AS->>FS: exists(expanded program path)
        alt program missing, empty input or extension filter fails
            AS-->>AS: skipped, file unchanged
        else
            AS->>PL: launch(run-program, argv, hidden, wait true)
            alt program could not start
                AS-->>AS: logged, file unchanged
            else output file exists
                AS->>FS: rm(old input) when DeleteInputFile and paths differ
                AS-->>AS: continue with the output path
            else no output
                AS-->>AS: continue with the input path
            end
        end
    end
    AS-->>IT: filePath and changed
```

## 1. OCR (`OCR` job, `DoOCR` after-capture task, task "OCR")

1. Source: region overlay (job without file), a file (job/CLI with file), or the task image (after-capture).
2. Not supported on this OS version → error (Windows 10+ OCR API). **Deviation X8:** pluggable engines.
3. `OCROptions.Silent` → recognize with `Language`, `ScaleFactor`, `SingleLine`; result → clipboard; empty → clear
   clipboard; if a file path is known → write `<file>.txt` (UTF-8); sound.
   Rebuild: `OcrService.runSilent` (`services/ocr-service.ts`); the `.txt` is written only for non-empty text and takes the file's base name with the
   extension replaced (`shot.png` → `shot.txt`).
4. Otherwise OCR window: image, language list (installed OCR languages), scale factor, single line, re-run, select a
   new region or image, **copy all**, `AutoCopy`, **service links** (search/translate URL templates, editable list:
   new / remove / reset / open, `CloseWindowAfterOpeningServiceLink`), help. On close with text and a file path →
   write `<file>.txt`.
5. `Language` is a BCP-47 tag (default "en") chosen from the OS recognizer languages
   (`OcrEngine.AvailableRecognizerLanguages`); there is no download in the original. The rebuild maps it to engine
   codes (Tesseract "eng", …) and downloads Tesseract language packs on demand (X8, P7-01).

## 2. QR code (`QRCode`, `QRCodeDecodeFromScreen`, `QRCodeScanRegion`, after-capture `ScanQRCode`, after-upload `ShowQRCode`)

- Window with **encode** (text box; initial text = given text, or clipboard text if ≤ 2952 UTF-8 bytes; live preview at
  a size; copy image, save image (PNG/… or **SVG**), upload image (image task)) and **decode** (scan image file, scan
  fullscreen, scan region; shows all decoded texts; multiple codes; tries harder + inverted + auto-rotate; formats:
  all barcode types unless QR-only).
- QR generation: pure barcode, margin 1, UTF-8, black on white.

## 3. Color picker and screen color picker

- **Color picker** (`ColorPicker`): advanced color dialog (RGB/HSB/CMYK/hex, alpha, recent colors `RecentColors`,
  `RecentColorsSelected` list), eyedropper using the screen color picker.
- **Screen color picker** (`ScreenColorPicker`): frozen-screen picker with magnifier (`ShowMagnifier`) and live info
  text (`InfoText`); click picks; **Ctrl+click** uses `FormatCtrl` instead of `Format`; the format is parsed with
  pixel tokens (`$r $g $b $hex $x $y …`) and copied; sound; toast "Copied to clipboard: …".

## 4. Hash checker (`HashCheck`)

First file (+ optional second file or expected hash text to compare), algorithm (CRC32, MD5, SHA-1, SHA-256, SHA-384,
SHA-512), progress, stop, result match indicator; sound.

## 5. Metadata (`Metadata`, `StripMetadata`)

- Window: browse/open file → read metadata (EXIF/XMP/IPTC/ICC, PNG chunks, TIFF, RIFF, MP4/MOV/HEIC, MKV/WebM, ASF),
  grouped list, copy all, open URLs found (e.g. GPS map link), **strip** with confirmation (creates a stripped file per
  the service rules).
- `StripMetadata` job: file (given or browsed) stripped **in place**; sound; error → message.

## 6. Analyze image (AI) (`AnalyzeImage`, after-capture `AnalyzeImage`, task/history "Analyze image")

Window: image (file / browse / select region), provider (OpenAI, OpenAI legacy, Gemini, OpenRouter), model list
(load models), custom OpenAI-compatible URL, reasoning effort, verbosity, input prompt (preset prompts), analyze
(the result is shown when the request completes; **no streaming**), cancel, copy result (no save command), options
window (API keys per provider, test connection, open API key page), `AutoStartRegion` (true), `AutoStartAnalyze`
(true), `AutoCopyResult` (false). The image is sent as a JPEG data URI. Sound when done. Default model ids
(`gpt-5-mini`, `gemini-1.5-flash-latest`, `google/gemini-flash-1.5`) are retired upstream; the rebuild validates its
defaults at release and keeps an imported user choice unchanged (P7-03).
   Status: the generated settings defaults in `domain/models/generated/settings.ts` still hold the original ids (`gpt-5-mini`, `gemini-1.5-flash-latest`); the
   release validation of P7-03 is not visible in code.

## 7. Directory indexer

- **Window** (main menu "Index folder"): folder, output (HTML / TXT / XML / JSON), skip hidden folders/files, skip
  files, max depth, show size info, footer, indentation text, empty line after folders, custom CSS file (HTML), display
  path (limited), XML attributes, parseable JSON, binary units; index → preview; save as; **upload** (text task with
  the output extension).
- **7a. Job `IndexFolder` / clipboard folder path:** browse folder (or given path) → index on a background thread with
  the task's indexer settings → text task with file extension = output type → upload.
  Deviation: the rebuild's `IndexerService.generate(folder)` uses the saved indexer settings and `upload` passes no task settings (`uploadText(text, extension,
  undefined)`, i.e. the default task settings), not the triggering workflow's (`tool-jobs.ts`, `services/indexer-service.ts`).

## 8. Image tools (windows, output to files)

| Tool | Inputs and options | Output |
|---|---|---|
| Image combiner | image list (add / remove / reorder), orientation (vertical/horizontal), alignment, space, wrap after N, auto-fill background, live preview | image task (combined image) |
| Image splitter | image, rows, columns, output folder | tile files |
| Image resizer | images, width, height, mode (Fill / Fit / Stretch), background color, quality, output format (PNG/JPEG), output folder, file name pattern | files |
| Image converter | images, format (PNG/JPEG/WebP/GIF/BMP), quality, PNG compression + filter, JPEG subsampling, GIF quality, background color, output folder/name, size preview | files |
| Image watermark | images, text (size, color) or image (scale), position, margin, opacity, rotation, background, quality, output folder/name, preview | files |
| Image thumbnailer | images, width, height, quality, output folder/name | files |
| Image comparer | two images, **Slider** or **DiffView** mode (`ImageComparerMode`; no side-by-side), similarity % | view only |
| Icon converter | image → ICO with sizes 16/32/48/64/128/256 (check boxes), 8-bit or 32-bit, details, preview | file |

Task context menu also offers "Resize images" (opens the resizer with the selected files) and "Combine images"
(vertical/horizontal combine directly into an image task).

## 9. Background remover (`BackgroundRemover`)

Image (browse / opened), model selection from user-supplied `.onnx` files in `Models/` (refresh, open models folder,
guide link `getsharex.com/docs/background-remover`; no catalog and no download in the original), device **Auto** /
GPU / CPU (`BackgroundRemovalDevice`; GPU = DirectML on the adapter with the most VRAM, Auto tries GPU then CPU),
remove background (ONNX inference) → preview with notifications, save / save as.
Pre/post-processing contract (`BackgroundRemovalService.cs`): input resized to 1024 × 1024, normalized with ImageNet
mean/std, model output mask min-max normalized to 0–1, resized back and used as the alpha channel.

## 10. Video tools (FFmpeg)

| Tool | Behaviour |
|---|---|
| Video converter | input (browse or given), output folder + name, codec (x264, x265, H.264/HEVC NVENC, AMF, Quick Sync, VP8, VP9, AV1, Xvid, GIF, WebP, APNG — `ConverterVideoCodecs`), quality or bitrate, custom arguments, animation-only input detection, start/stop with progress (FFmpeg encode progress), **auto open folder** on success, last FFmpeg error line on failure |
| Video trimmer | input, playback timeline, set start/end (here / exact times), step frames, play/pause, export (lossless stream copy or re-encode), open output, reset; sound |
| Video thumbnailer | video, count, random frames, max width, combine into one sheet (padding, spacing, columns, video info header, timestamps, shadow, border), image format, output location (default/parent/custom), filename suffix, keep individual screenshots, open directory, **upload thumbnails** (each file uploaded with the task settings when `UploadThumbnails`) |
| Video player | open (Ctrl+O, drag-drop), play/pause (Space), seek ±5 s (←/→), volume ±5 % (↑/↓) and volume slider, mute (M), step, fullscreen (F11 or Alt+Enter; Esc leaves fullscreen), Tab shows the controls; decoding via Windows Media Foundation in the original (rebuild: Chromium `<video>`, FFmpeg preview transcode for unsupported codecs) |
| Animated GIF maker | images (add, remove, reorder), **one global frame delay** (10–60000 ms), loop and repeat count (0–65535), preview, create, open output; no per-frame delay and no quality setting |
| Animated GIF trimmer | input GIF, frame timeline, set start/end here, step, play, export **Lossless** (`GifLosslessTrimmer`, frames copied) or **Re-encode** (with the "lossless trim not possible" message when lossless cannot apply), open output, reset; sound |

## 11. Window tools

- **Borderless window** (`BorderlessWindow`): pick a window by title (remember title), toggle borderless, exclude
  taskbar area, auto-close the tool after toggling; sound.
- `ActiveWindowBorderless`: toggle borderless on the foreground window (exclude-taskbar option); sound.
- `ActiveWindowTopMost`: toggle topmost on the foreground window; sound. Rebuild: `WindowToolsService`; a platform refusal (e.g. opacity unsupported) is shown
  as a message (`tool-jobs.ts`).
- **Inspect window** (`InspectWindow`): window list (refresh), pick window / pick control with an overlay picker,
  details (handle, class, title, process, rectangle, styles, topmost, opacity…), copy; the tool window itself has
  **Always on top** and **Opacity** settings (`InspectWindowViewModel.cs:72,138-147`).

## 12. Ruler (`Ruler`)

Transparent overlay over a frozen screen. Hover shows a live line measurement along the current axis (run of similar
colour from the cursor); left click keeps it; left drag measures a rectangle snapped to content bounds; right click removes
the measurement under the cursor; wheel changes colour tolerance 0–100 %; arrows nudge 1 px (Shift 10 px); H / V / Space set
or toggle the axis; Delete clears; Ctrl+C copies the measurement; Esc closes (verified against `RulerWindow.axaml.cs` and
`RulerOverlayControl.cs`; screen description S-TOOL-24).

## 13. Screen and system tools

- **Mouse highlighter** (`MouseHighlighter` toggles): global mouse hook; mode; highlight primary/secondary/middle
  clicks, release crosshairs, always-on color circle, radius, fade delay/duration, ripple size/intensity/duration,
  follow cursor while held; `AutoActivate` at startup; also enabled during recordings
  (`ScreenRecordMouseHighlighter`); settings window saves ApplicationConfig.
- **Clipboard viewer**: formats present, preview (text/image/files), details, refresh, clear clipboard.
- **Monitor test**: full-screen patterns (solid RGB colors, grayscale, gradient, pattern, motion / screen tearing test
  with vertical or horizontal lines), close.
- **Network monitor**: target host, interval, start/stop ping probes, current/average latency, availability %,
  disconnect count, chart, event log (copy all, clear, open log file `Logs/NetworkMonitor.log`).
- **Remote storage browser** (menu): providers = S3 (if valid) + each valid FTP/FTPS/SFTP account; none → message
  "remote storage not configured"; browse folders (up, refresh), sort by name/size/modified, view, open URL, copy URL,
  download, upload (disabled when uploads disabled), create folder, rename, delete.

## 14. Actions (external programs) — after-capture `PerformActions`

`ExternalProgram { IsActive, Name, Path, Args, OutputExtension, Extensions (filter, e.g. `png jpg`), HiddenWindow,
DeleteInputFile }`.

1. Skip when `Extensions` is set and the input's extension is not listed. Rebuild order (`services/actions-service.ts`): the expanded program path
   must exist and the input must be non-empty first, then the extension filter; any of them failing skips the program.
2. Program path variables expanded; must exist. Empty `Args` → the quoted input path; else `%input` → input path and
   `%output` → output path (= input folder + name + `OutputExtension` when set, else the input path) via
   `CodeMenuEntryActions.Parse`.
3. Run and **wait** for exit (hidden window when `HiddenWindow`).
4. If the output path exists → return it (the pipeline continues with it; the input is deleted after the switch when
   `DeleteInputFile` and paths differ); else return the input path; a missing program or an exception returns nothing
   and the pipeline continues with the original file (it stops only if the resulting file does not exist, flow 06 §7).
5. Defaults added on first run (Windows): Paint, Paint.NET, Photoshop, IrfanView, XnView when found in the registry.
   Deviation: `addDefaultActions` resolves candidate executables per OS instead of the registry and also offers macOS (Preview, GIMP) and Linux (GIMP, Pinta,
   Krita) defaults; entries are appended inactive with args `"%input"` and an existing name is never touched.

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-15-01 | One scenario per tool action listed above (window-level E2E), plus: OCR silent writes `.txt` and copies; QR SVG save; screen color picker Ctrl format; IndexFolder job uploads text with the right extension; combiner → image task; thumbnails upload; StripMetadata in place; borderless/topmost toggles; remote storage provider list rules; actions chain with output extension and delete-input. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
| FS-15-02 | OCR: window re-run with language/scale/single line; service links new/remove/reset/open; close writes `.txt`. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
| FS-15-03 | QR: encode clipboard prefill ≤ 2952 bytes; decode from file, screen and region with multiple codes. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
| FS-15-04 | Color picker: RGB/HSB/CMYK/hex round-trip, alpha, recent colors; eyedropper. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
| FS-15-05 | Hash checker: each algorithm on a fixture; compare two files; compare with a target hash; stop. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
| FS-15-06 | Metadata: read a fixture per container; copy all; strip with confirmation. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
| FS-15-07 | Analyze image: each provider request shape (recorded); test connection; load models; auto start/copy flags. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
| FS-15-08 | Directory indexer: each output format and option; save; upload with the right extension. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
| FS-15-09 | Each image tool (combiner, splitter, resizer, converter, watermark, thumbnailer, comparer Slider/DiffView, icon converter sizes): output files match goldens. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
| FS-15-10 | Background remover: Auto/GPU/CPU device choice; preprocessing golden; save/save as. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
| FS-15-11 | Video converter per codec family (argv); trimmer lossless and re-encode; thumbnailer options incl. upload thumbnails and parent location; player shortcuts; GIF maker global delay and repeat; GIF trimmer lossless and re-encode. | P2-27, P6-10..P6-13 | P6-15 |
| FS-15-12 | Inspect window pick window/control, copy, always on top, opacity. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
| FS-15-13 | Ruler: hover run length on a fixture stripe; drag snaps to a fixture box; tolerance wheel; H/V/Space axis; right-click remove; Delete; Ctrl+C. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
| FS-15-14 | Mouse highlighter each mode and option; clipboard viewer formats; monitor test patterns; network monitor stats, log file. | P2-21..P2-25, P7-01..P7-11 | P7-24 |
