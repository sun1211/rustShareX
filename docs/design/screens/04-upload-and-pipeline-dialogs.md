# 04 · Pipeline and upload dialogs

Dialogs that interrupt or feed the task pipeline: after capture, before upload, after upload, file exists, large-file and
multi-file warnings, and the manual upload entry windows (clipboard, URL, text, shorten URL). Behaviour:
[`../../flow/06-image-task-pipeline.md`](../../flow/06-image-task-pipeline.md),
[`07-task-queue-and-completion.md`](../../flow/07-task-queue-and-completion.md),
[`08-upload.md`](../../flow/08-upload.md). The drag-and-drop window is S-SHELL-11 in [`01-app-shell.md`](01-app-shell.md).

Shared look: **pipeline dialog** = header (Lucide icon in an accent tile + title + muted subtitle), body, footer with
secondary [Cancel] on the left of the primary action. Preview panes use the **preview surface** component (checkered
background for images, empty-state icon + text, image-size badge `W × H` in a corner, context menu "Copy preview image").
Pipeline dialogs are `Topmost` so they appear over full-screen apps; the pipeline waits for their result
(`TaskInteraction`). See [`../components.md`](../components.md#pipeline-dialog).

---

## S-PIPE-01 · After capture

- **Original:** `$ORIG/ShareX/Presentation/AfterCapture/AfterCaptureWindow.axaml(.cs)` · catalog [`AfterCaptureWindow`](../catalog/AfterCaptureWindow.md)
- **Opens from:** pipeline, when after-capture flag `ShowAfterCaptureWindow` is set.
- **Window:** title "ShareX - After capture", 1040 × 680, min 820 × 540, topmost, centred.
- **Purpose:** review the capture and change, for this task only, the after-capture tasks, destination and after-upload tasks.

```
┌ [🖼] After capture — Review the captured content and choose what happens next. ─────────────────┐
│ ( After capture | Destinations | After upload )  ← segmented tabs   │                           │
│ ☑ Add image effects                                                 │      preview surface      │
│ ☐ Open in image editor                                              │   (checkered, fit)        │
│ ☑ Copy image to clipboard   …  (one check per AfterCaptureTasks)   │              [1920 × 1080]│
│                                                                     │                           │
│ File name [______________________] [⧉]                             │                           │
│                                              [Cancel] [Continue]    │                           │
└─────────────────────────────────────────────────────────────────────┴───────────────────────────┘
```

| Control | Description |
|---|---|
| Section tabs | Segmented list "After capture" (image icon), "Destinations" (upload), "After upload" (clipboard_list); switches the left list |
| After capture list | Check box per `AfterCaptureTasks` flag (localized labels, same order as the main menu "After capture tasks" submenu); `ShowAfterCaptureWindow` itself excluded |
| Destinations list | Radio per image destination (+ "Custom [{0}]" label for the custom uploader in use; file/text destinations when relevant) |
| After upload list | Check box per `AfterUploadTasks` flag |
| File name | Editable file name (without extension) pre-filled from the name pattern |
| Copy button | Copy image (tooltip "Copy image") |
| Footer | [Cancel] (task cancelled, nothing saved) · [Continue] (apply choices, continue pipeline) |
| Preview | Image or empty state (file_video icon + "No image preview available") + size badge; context "Copy preview image" |

- **Keyboard:** Enter = Continue, Esc = Cancel.
- **Rebuild notes:** the window's choices change only this task (not defaults). Topmost with focus steal is OS-dependent.
- **Links:** F-PIPE-02 · P3-18 · flow 06.

---

## S-PIPE-02 · Before upload

- **Original:** `$ORIG/ShareX/Presentation/BeforeUpload/BeforeUploadWindow.axaml(.cs)` · catalog [`BeforeUploadWindow`](../catalog/BeforeUploadWindow.md)
- **Opens from:** upload step when `ShowBeforeUploadWindow` is on.
- **Window:** title "ShareX - Before upload", 900 × 560, min 720 × 460, topmost.
- **Purpose:** confirm or change the destination just before uploading.

| Control | Description |
|---|---|
| Header | upload icon, "Before upload", prompt "{0} is about to be uploaded to {1}. You may choose a different destination." or "Please choose a destination." |
| Destination list | Card titled "Destination" with radio per destination of the data type (image/text/file); "Custom [{0}]" for custom uploaders |
| Preview | image, or file_text icon + file name / "No preview available"; size badge; "Copy preview image" |
| Footer | [Cancel] (skip upload; file kept) · [Upload] |

- **Links:** F-UP-21 · P3-18, P5-17 · flow 08.

---

## S-PIPE-03 · After upload (upload complete)

- **Original:** `$ORIG/ShareX/Presentation/AfterUpload/AfterUploadWindow.axaml(.cs)` · catalog [`AfterUploadWindow`](../catalog/AfterUploadWindow.md)
- **Opens from:** after-upload task `ShowAfterUploadWindow`; history "Show after upload window"-style actions.
- **Window:** title "ShareX - After upload - {display name}", 940 × 580, min 760 × 460, not topmost; when `AutoCloseAfterUploadForm` (advanced) is on it closes by itself 60 s after opening (`_closeTimer`).
- **Purpose:** pick a link format and copy/open the result.

```
┌ [✓] Upload complete — https://i.example.com/abc.png ─────────────────────────────────────┐
│ 🔗 Clipboard formats                          │                                             │
│  Links   URL              https://…/abc.png  │            preview surface                  │
│  Links   Short URL        https://sho.rt/x   │                                             │
│  Links   Thumbnail URL    …                  │                                             │
│  Forums  Forum image      [img]…[/img]       │                                             │
│  HTML    HTML image       <img src=…>        │                                             │
│  Local   File path        C:\…\abc.png       │                                             │
│  Custom  <description>    <parsed format>    │                                             │
│ [🖼 copy image] [⧉ copy] [↗ open link] [📄 open file] [📁 open folder]          [Close]     │
└───────────────────────────────────────────────┴─────────────────────────────────────────────┘
```

| Control | Description |
|---|---|
| Header | circle_check icon (success colour), "Upload complete", result text (URL, else the file name; selectable) |
| Format list | Rows: group ("Links", "Forums", "HTML", "Wiki", "Local", "Custom"), description, value (ellipsized, tooltip = full). Items in `LinkFormatEnum` order with its descriptions: Full URL, Full Image for Forums, Full Image as HTML, Full Image for Wiki, Shortened URL, Linked Thumbnail for Forums / as HTML / for Wiki, Thumbnail, Local File path, Local File path as URI (only when the file exists). The image formats and the user clipboard formats (S-SET-01a, group "Custom") appear only for an image URL; rows with no text are skipped |
| Action buttons | "Copy image", "Copy selected format", "Open link", "Open file", "Open containing folder" (each disabled when not applicable) |
| Preview | image or link icon + "No image preview available"; size badge |
| Footer | [Close] |

- **Keyboard:** double-click / Enter on a row copies it; Ctrl+C copies selection.
- **Links:** F-TASK-30, F-UP-38 · P5-17 · flow 16.

---

## S-PIPE-04 · File exists ("How should the file be saved?")

- **Original:** `$ORIG/ShareX/Presentation/FileExist/FileExistWindow.axaml(.cs)` · catalog [`FileExistWindow`](../catalog/FileExistWindow.md)
- **Opens from:** saving when `FileExistAction = Ask` and the target exists.
- **Window:** title "ShareX - How should the file be saved?", 580 wide, height to content, fixed size, topmost.

| Control | Description |
|---|---|
| Header | triangle_alert (warning), "A file with this name already exists", "Choose a new file name or select how ShareX should continue." |
| Existing path | file icon + full existing path (mono, wraps) |
| New file name | text box pre-filled with the name (without extension); updates the first option's preview |
| Option buttons (large, icon + title + resulting file name) | **Use new name** (pencil; file = new name + ext; disabled when empty or also exists) · **Overwrite** (file; existing name) · **Use unique name** (copy_plus; `name (1).ext` style) · **Cancel** (x; do not save) |

- **Keyboard:** Enter = Use new name, Esc = Cancel.
- **Rebuild notes:** decision is made in core policy (convention §11.4); the dialog only returns a choice.
- **Links:** F-PIPE-29 · P3-18 · flow 06.

---

## S-PIPE-05 · Large file upload warning

- **Original:** `$ORIG/ShareX/Presentation/UploadConfirmation/LargeFileUploadWarningWindow.axaml(.cs)` · catalog [`LargeFileUploadWarningWindow`](../catalog/LargeFileUploadWarningWindow.md)
- **Opens from:** upload when the file exceeds "Large-file warning threshold (MB)" (> 0).
- **Window:** "ShareX - Large file upload", 440 wide, min 360, height to content, fixed, topmost, no taskbar entry.
- **Content:** triangle_alert icon, "You are attempting to upload a large file." (+ size/limit line), ☐ "Don't show this message again." (sets threshold 0), [Continue] [Cancel].
- **Links:** F-UP-20 · P5-17.

## S-PIPE-06 · Multi-file upload confirmation

- **Original:** `$ORIG/ShareX/Presentation/UploadConfirmation/MultiUploadConfirmationWindow.axaml(.cs)` · catalog [`MultiUploadConfirmationWindow`](../catalog/MultiUploadConfirmationWindow.md)
- **Opens from:** uploading more than 10 files with "Warn before uploading more than 10 files" on.
- **Window:** "ShareX - Upload files", 440 wide, height to content, fixed, topmost, no taskbar entry.
- **Content:** files icon, "Are you sure you want to upload {0} files?", ☐ "Don't show this message again.", [Upload] [Cancel].
- **Links:** F-UP-03 · P5-17.

---

## S-UPL-01 · Clipboard upload (clipboard content viewer)

- **Original:** `$ORIG/ShareX/Presentation/ClipboardUpload/ClipboardUploadWindow.axaml(.cs)` · catalog [`ClipboardUploadWindow`](../catalog/ClipboardUploadWindow.md)
- **Opens from:** `ClipboardUpload` / `ClipboardUploadWithContentViewer` jobs when "Show the clipboard content viewer" is on.
- **Window:** "ShareX - Clipboard upload", 620 × 500, min 480 × 380, centred.

| Control | Description |
|---|---|
| Header | clipboard icon, "Clipboard upload", summary: "Clipboard content: Image, Size: {0} × {1}" / "Clipboard content: Text, Length: {0}" / "Clipboard content: Files, Count: {0}" / "Clipboard is empty or contains unsupported data." |
| Preview (one visible) | image preview (checkered), read-only multi-line text, file list, or empty text |
| ☐ Don't show this window again | turns off the content viewer setting |
| Footer | [Cancel] · [Upload] (disabled when empty/unsupported) |

- **Links:** F-UP-07, F-UP-11 · P5-17 · flow 08.

## S-UPL-02 · URL upload

- **Original:** `$ORIG/ShareX/Presentation/URLUpload/URLUploadWindow.axaml(.cs)` · catalog [`URLUploadWindow`](../catalog/URLUploadWindow.md)
- **Window:** "ShareX - URL upload", 620 wide, height to content, fixed.
- **Content:** link icon, "URL upload", prompt "URL to download and upload"; "URL" box (placeholder `https://example.com/file`, pre-filled from clipboard when it holds a URL); validation "Enter a valid HTTP, HTTPS, or FTP URL." (error colour, shown on invalid submit); [Cancel] [Upload].
- **Links:** F-UP-15 · P5-17.

## S-UPL-03 · Shorten URL

- **Original:** `$ORIG/ShareX/Presentation/ShortenURL/ShortenURLWindow.axaml(.cs)` · catalog [`ShortenURLWindow`](../catalog/ShortenURLWindow.md)
- **Window:** "ShareX - Shorten URL", 620 wide, height to content, fixed.
- **Content:** link_2 icon, "Shorten URL", "URL" box (placeholder `https://example.com/long-url`), same validation text, [Cancel] [Shorten].
- **Links:** F-UP-17 · P5-17, P5-13.

## S-UPL-04 · Text upload

- **Original:** `$ORIG/ShareX.UploadersLib/Presentation/TextUpload/TextUploadWindow.axaml(.cs)` · catalog [`TextUploadWindow`](../catalog/TextUploadWindow.md)
- **Window:** "ShareX - Text upload", 680 × 560, min 480 × 380.
- **Content:** file_text icon, "Text upload", "Enter or paste the text you want to upload."; multi-line text box (pre-filled from clipboard text); counter "{0:N0} character(s)"; [Cancel] [Upload] (disabled when empty).
- **Links:** F-UP-13 · P5-17.

---

**Rebuild notes (all):** every dialog returns a typed result to core (`TaskInteraction`) and never performs the action itself.
Mobile shows these as sheets; the web as modal dialogs (no topmost). "Don't show again" check boxes map to setting keys
listed in the settings reference.
