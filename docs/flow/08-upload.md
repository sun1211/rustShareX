# 08 · Upload

Sources: `$ORIG/ShareX/{UploadManager,WorkerTask,TaskInfo,UploadInfoParser}.cs`, `Presentation/{ClipboardUpload,URLUpload,ShortenURL,DragDropUpload,BeforeUpload,AfterUpload,UploadConfirmation}/*`,
`$ORIG/ShareX.UploadersLib/{UploaderFactory,UploaderFilter,UploadResult,BaseUploaders/*,Helpers/*}.cs`.

## Sequence diagram

Verified against `packages/core/src/services/upload-tasks-service.ts` (`createUploadTasks`),
`services/upload-service.ts` (`createUploadService`, `registerUploadSteps`, `planUploadSteps`),
`features/pipeline/{plan-upload,plan-after-upload}.ts` and `features/uploaders/filters.ts`.

Task creators (entry points):

```mermaid
sequenceDiagram
    autonumber
    participant In as Job / drop / clipboard
    participant UT as UploadTasks
    participant UI as TaskInteraction
    participant ITS as ImageTaskService
    participant TS as TaskService

    In->>UT: uploadFile(path) or uploadFiles(paths)
    alt path is a folder
        UT->>UT: walk all files recursively (no zip)
        UT->>UT: uploadFiles(files)
    end
    opt more than 10 files and ShowMultiUploadWarning
        UT->>UI: confirmUpload(multi-upload)
        Note over UT,UI: Cancel uploads none, dont-show-again clears the setting
    end
    loop each file
        alt ProcessImagesDuringFileUpload and image
            UT->>ITS: runImageFile (full after-capture pipeline)
        else
            UT->>TS: add(FileUpload, steps: thread steps + upload steps)
        end
    end
    In->>UT: clipboardUpload()
    alt image
        UT->>ITS: runClipboardImage (only UploadImageToHost unless ProcessImagesDuringClipboardUpload)
    else text
        UT->>UT: processText: URL contents, else shorten, else share, else folder index, else UploadText
    else files
        UT->>UT: uploadFiles(files)
    end
```

Upload step and after-upload steps (`registerUploadSteps`):

```mermaid
sequenceDiagram
    autonumber
    participant TS as TaskService
    participant US as UploadService
    participant UI as TaskInteraction
    participant Reg as UploaderRegistry / uploader
    participant Cl as ClipboardService
    participant L as ProcessLauncher

    TS->>US: step upload
    alt policy or setting disables upload
        US-->>TS: urlExpected false, message shown
    else allowed
        opt size over ShowLargeFileSizeWarning (MB or MiB)
            US->>UI: confirmUpload(large-file)
            Note over US,UI: Cancel stops the task
        end
        opt ShowBeforeUploadWindow
            US->>UI: confirmBeforeUpload(valid destinations)
            Note over US,UI: Cancel completes without a URL
        end
        loop 1 + MaxUploadFailRetry attempts, 1 s apart
            US->>Reg: filters then destination, checkConfig
            alt config invalid
                US-->>US: error and requestDestinationSettings(id)
            else
                US->>Reg: uploader.upload(stream, cleaned file name)
                Reg-->>Cl: early URL (EarlyCopyURL and CopyURLToClipboard)
            end
        end
    end
    TS->>US: after-upload-gate (URL expected, no error, URL not empty)
    TS->>US: url-regex-replace, force-https, shorten, share
    TS->>Cl: copy-url (ClipboardContentFormat)
    TS->>L: open-url (OpenURLFormat, BrowserPath)
    TS->>US: show-qr-code
```

## 1. File and folder upload

- `UploadFile(path)`: existing file → `CreateFileUploaderTask` → start. Existing **directory** → all files
  recursively (`*.*`, all subfolders) → `UploadFile(files[])`.
- `UploadFile(files[])`: more than **10** files → multi-upload confirmation when `ShowMultiUploadWarning` (window
  with "don't show again", which clears the setting); confirmed or ≤10 → one task per file.
- `UploadFile()` (no path): open-files dialog (multi-select) starting in `FileUploadDefaultDirectory` (else Desktop);
  remembers the folder of the first file.
- `UploadFolder()`: browse folder (same remembered folder) → `UploadFile(folder)` (every file, not a zip).
- **File uploader task** (`CreateFileUploaderTask`): data type from extension lists (`ImageExtensions`,
  `TextExtensions`, else File); file name = name pattern when `FileUploadUseNamePattern` (extension kept), else the
  file's name; if `ProcessImagesDuringFileUpload` and the file is an image → becomes a `Job` task with the loaded
  image (full after-capture pipeline); else `FileUpload` task with a read stream (open failure → error, no task).
  Rebuild: the data type and `FileUploadUseNamePattern` rules are as described; the `FileUpload` task keeps the path and
  the bytes are read when the upload step runs (`sourceOf`), so an unreadable file ends as a task with no URL
  ("nothing to upload") instead of "no task". A path that does not exist creates nothing. Status: not implemented yet
  (no card identified): `UseAfterCaptureTasksDuringFileUpload` for file uploads (see flow 06 §3.5).

## 2. Clipboard upload

- `ClipboardUpload()`: image → `ProcessImageUpload` (alternative getter when `UseAlternativeClipboardGetImage`);
  text → `ProcessTextUpload`; file drop list → `UploadFile(files)`. Clipboard access errors → "retry?" dialog.
- `ProcessImageUpload`: unless `ProcessImagesDuringClipboardUpload`, after-capture tasks become **only**
  `UploadImageToHost` → `RunImageTask` (flow 06).
- `ProcessTextUpload(text)`: if the trimmed text is a valid URL: `ClipboardUploadURLContents` → download + upload;
  else `ClipboardUploadShortenURL` → shorten task; else `ClipboardUploadShareURL` → share task. Else if
  `ClipboardUploadAutoIndexFolder` and the text is an existing folder path (≤260 chars) → index the folder and upload
  the index (flow 15 §7a). Else → `UploadText(text, allowCustomText: true)`.
- Main window "Upload from clipboard": if `ShowClipboardContentViewer` → clipboard content window (preview of
  image/text/files, Upload / Cancel, "don't show again" clears the setting); else upload directly.
  `ClipboardUploadWithContentViewer` job always shows the window.
  Rebuild: the clipboard is read in the order image → text → files (`clipboard-viewer` view kind `empty` never uploads).
  The viewer is used by the main window/tray job (`request.mainWindow`); hotkey/CLI `ClipboardUpload` uploads directly.
  The retry dialog text is `CLIPBOARD_RETRY_TEXT`; "Yes" re-runs the whole clipboard upload.
  Folder indexing needs the optional `indexFolder` provider (flow 15 §7a); when absent the text is uploaded as plain text.

## 3. Text upload

- `UploadText(text, allowCustomText)`: when allowed and `TextCustom` is set → wrap: `TextCustom.Replace("%input",
  text)` with the input HTML-encoded when `TextCustomEncodeInput`. Create `TextUpload` task: file name =
  `GetFileName(settings, TextFileExtension)` (default `txt`).
  Rebuild: empty text creates no task; `%input` is replaced with a plain `split/join` (every occurrence).
- Text job (`DoTextJobs`): if `TextTaskSaveAsFile` → save as UTF-8 into the screenshots folder (file-exists rule);
  upload stream = UTF-8 bytes.
- `UploadText` job → text upload dialog (multi-line editor) → `UploadText(content)`.

## 4. URL upload / download

- `UploadURL` job: dialog prefilled with the clipboard text when it is a valid URL → `DownloadAndUploadFile(url)`.
- `CreateDownloadTask(url, upload)`: file name from the URL (decoded, last path segment, sanitized); name pattern
  when `FileUploadUseNamePattern`; data type from the name; result URL holds the source URL temporarily.
- `DownloadFromURL`: without name pattern, ask the server for a file name (Content-Disposition); target = screenshots
  folder + file-exists rule; download; reopen the stream for upload. Failure → message box, task stops.
  Rebuild (`registerSteps` `download`): a failed download (non-2xx or network error) adds the task error
  "Download failed: …" and stops the task, shown through the task result/toast, not a message box. The server name from
  `Content-Disposition` (`filename*` before `filename`) is sanitized. The source URL stays in the task payload; only
  shorten/share tasks put it into `Result.URL` (`seed-url`). Status text is "Downloading" with download progress.

## 5. Shorten / share URL

- `ShortenURL(url[, shortener])` → task `ShortenURL` (data type URL, title "Shorten URL (<service>)"); the shortening
  happens in after-upload (§7).
- `ShareURL(url[, service])` → task `ShareURL`; sharing happens in after-upload; share jobs show no completion toast.
- `ShortenURL` job → dialog prefilled from clipboard URL.

## 6. Upload step (`WorkerTask.DoUploadJob`)

1. **Large file warning:** if `ShowLargeFileSizeWarning` > 0 (MB) and the data is bigger (`BinaryUnits` → MiB, else
   MB) → window (continue / cancel, "don't show again" sets it to 0); cancel → stop.
2. Wait until UploadersConfig is loaded. Status `Working`, "Uploading", taskbar progress normal.
3. **Before-upload window** (`ShowBeforeUploadWindow`): preview + list of **valid** destinations for the data type
   (image hosts and file hosts for images, etc.; invalid configs hidden); choosing one changes the task's destination;
   cancel → `IsURLExpected = false` (no upload, task completes).
4. `DoUpload(data, fileName)` (§6.1); on error retry up to `MaxUploadFailRetry` times with 1 s pause.
5. Success → upload-completed event (log URL + duration).

### 6.1 `DoUpload`

1. **Uploader filters** (`UploaderFilters`): the first filter whose extension list contains the file's extension
   selects that service (by service identifier) and uploads with it.
2. Else by `Info.UploadDestination`: Image → `ImageDestination` service; Text → `TextDestination` service; File →
   file destination by data type (`ImageFileDestination` / `TextFileDestination` / `FileDestination`).
   `UploadDestination` is File when the image/text destination is "File uploader".
3. `UploadData(service)`: `CheckConfig` fails → result with error "<service> configuration is invalid or missing.
   Please check destination settings" **and** open the destination settings window at that service. Else create the
   uploader with the task reference (FTP index / custom uploader index overrides); buffer size =
   2^`BufferSizePower` KB; progress events; **early URL copy** (`EarlyCopyURL` + `CopyURLToClipboard`: uploaders that
   know the URL before finishing — S3, Azure, GCS, FTP, SFTP — copy it immediately); file name: remove bidi control
   characters; `FileUploadReplaceProblematicCharacters` → replace reserved URL characters with `_`; time the upload.
   Rebuild: Status: not implemented yet (no card identified): `BufferSizePower` (not present in core). Early copy goes
   through `clipboard.copyEarlyUrl`; the destination is chosen by `uploaderFilters` first, then image/text/file destination.
4. Exceptions (unless stopping) become errors; uploader errors merged; `IsError` decides retry.

## 7. After-upload tasks (`DoAfterUploadJobs`) — order and conditions

1. `URLRegexReplace` → `Regex.Replace(URL, URLRegexReplacePattern, URLRegexReplaceReplacement)` (default
   `^https?://(.+)$` → `https://$1`).
2. `ResultForceHTTPS` → rewrite URL schemes to https.
3. **Shorten** when (not a share job) and (`UseURLShortener` flag, or the job is `ShortenURL`, or
   `AutoShortenURLLength > 0` and the URL is longer) → shortener service (`URLShortenerDestination`); invalid config →
   error + open settings; result `ShortenedURL`.
4. **Share** when (not a shorten job) and (`ShareURL` flag or the job is `ShareURL`) → sharing service with
   `Result.ToString()` (short URL if any); for share jobs `IsURLExpected = false`.
5. `CopyURLToClipboard` → text = `ClipboardContentFormat` parsed with upload-info tokens, else `Result.ToString()`.
6. `OpenURL` → `OpenURLFormat` parsed, else result; open in the browser (`BrowserPath` if set).
7. `ShowQRCode` → QR window with the result.
8. `ShowAfterUploadWindow` → shown at completion (flow 07 §3, flow 16 §3).

Errors are caught and added to the result.

## 8. Upload-info tokens (`UploadInfoParser`)

`$result $url $shorturl $thumbnailurl $deletionurl $filepath $filename $filenamenoext $folderpath $foldername
$thumbnailfilename $thumbnailfilenamenoext $uploadtime` + name-pattern tokens. Predefined formats:
HTML link `<a href="$url">$url</a>`, HTML image `<img src="$url">`, HTML linked image, forum (BBCode) link/image/linked
image, Markdown link `[$url]($url)`, image `![]($url)`, linked image `[![]($thumbnailurl)]($url)`. Custom formats:
`ClipboardContentFormats` (description + format) appear in the after-upload window and task copy menu.

## 9. Upload result

`URL`, `ThumbnailURL`, `DeletionURL`, `ShortenedURL`, `IsURLExpected`, `Errors` (list of `{title, text}`),
`Response` + `ResponseInfo` (status, headers, text, response URL) shown in the "Show response" window.

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-08-01 | Folder recursion; >10 files confirmation; dialog remembers folder. | P5-02, P5-03 | P5-21 |
| FS-08-02 | `ProcessImagesDuringFileUpload` / `ProcessImagesDuringClipboardUpload` switches. | P5-02, P5-03 | P5-21 |
| FS-08-03 | Clipboard text: URL → contents/shorten/share precedence; folder path → index; custom text wrapper with encoding. | P5-02, P5-03 | P5-21 |
| FS-08-04 | Download with Content-Disposition name; name pattern; failure stops task. | P5-02, P5-03 | P5-21 |
| FS-08-05 | Large-file warning thresholds (MB vs MiB); before-upload destination change; cancel → no URL expected. | P5-02, P5-03 | P5-21 |
| FS-08-06 | Filters pick the right service; invalid config error opens settings; retry count; early URL copied and cleared on failure; problematic characters replaced. | P5-02, P5-03 | P5-21 |
| FS-08-07 | After-upload: each step's condition and order, including auto-shorten by length and share precedence. | P5-02, P5-03 | P5-21 |
| FS-08-08 | Folder upload uploads every file recursively (no zip). | P5-02, P5-03 | P5-21 |
| FS-08-09 | `FileUploadUseNamePattern` renames uploads; `ProcessImagesDuringFileUpload` runs the image pipeline. | P5-02, P5-03 | P5-21 |
| FS-08-10 | Imported `UploaderFilter.Uploader` strings resolve to generic file/image/text services only (ids namespaced by kind, e.g. `file:Email`). | P5-02, P5-03 | P5-21 |
| FS-08-11 | Upload windows (E2E): clipboard upload (S-UPL-01), URL upload (S-UPL-02), shorten URL (S-UPL-03), text upload (S-UPL-04), before-upload (S-PIPE-02), large file warning (S-PIPE-05), multi-upload confirmation (S-PIPE-06), drop window (S-SHELL-11). | P5-02, P5-03 | P5-21 |
| FS-08-12 | Upload disabled (setting or policy): every upload entry point refuses with the message. | P5-02, P5-03 | P5-21 |
