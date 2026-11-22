# 12 · Common dialogs

Generic windows used by many flows. Entry format as in [`01-app-shell.md`](01-app-shell.md). Source root:
`$ORIG/ShareX.HelpersLib/Presentation/` unless noted. In the rebuild each becomes one shared `@sharex/ui-dom` component
([`../components.md`](../components.md#6-dialogs)) driven by a typed request from core (`TaskInteraction` / `UiPrompt`).

---

## S-COM-01 · Message box

- **Original:** `MessageBox/MessageBox.axaml(.cs)` · catalog [`MessageBox`](../catalog/MessageBox.md)
- **Window:** title = caption ("ShareX" default), 480 wide (min 360), height to content, fixed, no taskbar entry, centred on owner.
- **Content:** optional icon tile — Error circle_x (#EF4444), Warning triangle_alert (#F59E0B), Question circle_question_mark
  and Information info (accent); selectable message text; button row from `MessageBoxButtons`: OK · OK/Cancel ·
  Abort/Retry/Ignore · Yes/No/Cancel · Yes/No · Retry/Cancel · Cancel/Try again/Continue; default button per
  `MessageBoxDefaultButton`; Esc = Cancel/No when present.
- **Used by:** confirmations across the app (reset settings, delete, clear custom uploaders, exit while recording, enable image
  effects after `.sxie` import, FFmpeg download prompt, errors in tools).
- **Links:** F-UI-20 · P3-05.

## S-COM-02 · Input box

- **Original:** `InputBox/InputBoxWindow.axaml(.cs)` · catalog [`InputBoxWindow`](../catalog/InputBoxWindow.md)
- **Window:** "ShareX - {title}" (default "Input"), 520 × 120 (min 384 × 120), resizable width, topmost, no taskbar entry.
- **Content:** one text box (pre-filled default value, selected), [OK] [Cancel] (labels overridable). Enter = OK, Esc = Cancel.
- **Used by:** custom uploader `{inputbox:title|default}`, remote browser create/rename, name prompts.
- **Links:** F-UI-20 · P3-05, P5-05.

## S-COM-03 · Output box

- **Original:** `OutputBox/OutputBoxWindow.axaml(.cs)` · catalog [`OutputBoxWindow`](../catalog/OutputBoxWindow.md)
- **Window:** "ShareX - {title}" (default "Output"), 900 × 650, min 520 × 360.
- **Content:** read-only multi-line mono text; [Copy all] [Close].
- **Used by:** custom uploader `{outputbox:title|text}`, long results.
- **Links:** F-UI-20 · P3-05, P5-05.

## S-COM-04 · Error window

- **Original:** `Error/ErrorWindow.axaml(.cs)` · catalog [`ErrorWindow`](../catalog/ErrorWindow.md)
- **Window:** "ShareX - Error", 760 × 560, min 620 × 440, topmost.
- **Content:** triangle_alert, "An error occurred", "Review the details below or use the available support options."; error title
  (message); read-only exception text (mono, scroll); buttons: [Send bug report] (when a bug-report path exists), [Open log
  file] (when the log exists), and either [Continue] + [Quit] (unhandled exception; Quit closes ShareX after logging
  "ShareX closing. Reason: Unhandled exception.") or [OK] (handled error).
- **Rebuild notes:** crash text passes through redaction (convention §13) before display and logging.
- **Links:** F-UI-20, F-APP-21 · P3-05, P1-04.

## S-COM-05 · Select box

- Same role as S-DEST-06 (`ParserSelectWindow`): list of options as buttons; returns the chosen one. One shared component.
- **Links:** F-UI-20 · P3-05, P5-05.

## S-COM-06 · Color picker

- **Original:** `$ORIG/ShareX.HelpersLib/Presentation/ColorPicker/{ColorPickerWindow.axaml(.cs),AdvancedColorPickerControl.cs}` · catalog [`ColorPickerWindow`](../catalog/ColorPickerWindow.md) (`AdvancedColorPickerControl` has no user-visible strings)
- **Opens from:** `ColorPicker` tool job (standalone: no OK/Cancel), colour fields that need the full picker (dialog: OK/Cancel visible), screen colour picker result.
- **Window:** "ShareX - Color picker", 790 wide (min 760), height to content, fixed.

```
┌ ShareX - Color picker ────────────────────────────────────────────────────────────────────┐
│ ┌──────────────────────┐ ┌─┐  Color mode [Hue ▾]      Color name [Red        ]           │
│ │  2D colour field     │ │▮│  Hex [FF0000]  Decimal [16711680]                           │
│ │  (mode-dependent)    │ │▮│  Red [255] Green [0] Blue [0] Alpha [255]                   │
│ │                      │ │▮│  Hue ° [0] Saturation % [100] Brightness % [100]            │
│ └──────────────────────┘ └─┘  Cyan % [0] Magenta % [100] Yellow % [100] Key % [0]         │
│ Current ▇▇  Previous ▇▇        [⧉ Copy ▾]                                                  │
│ ( ) Recent colors ( ) Standard colors   ▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢   [🖋 from screen] [📋 clipboard] │
│                                                               [OK] [Cancel] (dialog mode)  │
└────────────────────────────────────────────────────────────────────────────────────────────┘
```

| Control | Description |
|---|---|
| `AdvancedColorPickerControl` | 2D field + 1D slider; axes depend on "Color mode" (Hue, Saturation, Brightness, Red, Green, Blue) |
| Value boxes | Color name (read-only, nearest known name), Hex, Decimal 0–16777215, Red/Green/Blue/Alpha 0–255, Hue ° 0–360, Saturation/Brightness % 0–100, Cyan/Magenta/Yellow/Key % 0–100 — all linked |
| Preview | Current swatch; Previous swatch (dialog mode only) — checkered for alpha |
| Copy ▾ | Copy all details, Copy RGB, Copy hexadecimal, Copy HSB, Copy CMYK, Copy decimal |
| Palette | ( ) Recent colors / ( ) Standard colors + swatch grid (click selects) |
| Tools | Pick color from screen… (opens S-CAP-02, returns colour), Pick color from clipboard |
| Footer | OK / Cancel (dialog mode) |

- **Links:** F-T-03 · P7-04, P2-29.

## S-COM-07 · Print options

- **Original:** `Print/PrintWindow.axaml(.cs)`, `Print/PrintPreviewWindow.cs` · catalog [`PrintWindow`](../catalog/PrintWindow.md), [`PrintPreviewWindow`](../catalog/PrintPreviewWindow.md)
- **Opens from:** print after-capture task, editor Print, task "Print", application settings "Image print settings…" (settings-only mode).
- **Window:** "ShareX - Print options", 470 wide, height to content, fixed.
- **Content:** printer icon, "Print options", "Configure image placement and scaling."; "Margin:" 0–1000 px; ☐ Auto rotate
  image; ☐ Auto scale image; ☐ Allow image to enlarge; ☐ Center image position; [Preview…]; [Print] (settings-only mode:
  [OK]) [Cancel].
#### S-COM-07a · Print preview

Code-built window (`PrintPreviewWindow`), 850 × 900, min 400 × 300: rendered page image, Previous/Next page, [Print] [Close].
Shown before printing (rebuild P7-13 keeps it; printing itself goes through `webContents.print`).
- **Rebuild notes:** OS print dialog skipping and default printer override are per-OS; the web uses `window.print()` on a
  generated page.
- **Links:** P7-13 · flow 06.

## S-COM-08 · Update available

- **Original:** `UpdateChecker/UpdateMessageWindow.axaml(.cs)` · catalog [`UpdateMessageWindow`](../catalog/UpdateMessageWindow.md)
- **Window:** "Update is available", 400 wide, height to content, fixed.
- **Content:** download icon, "ShareX update is available", message with "Current version" / "Latest version" (+
  "(Pre-release)"), "Would you like to download and install it?" (portable: "Would you like to download it?"), link "View
  changelog"; [Yes] [No].
- **Links:** F-UPD-* · P7-19.

## S-COM-09 · File downloader

- **Original:** `UpdateChecker/DownloaderWindow.axaml(.cs)` · catalog [`DownloaderWindow`](../catalog/DownloaderWindow.md)
- **Window:** "ShareX - File downloader", 560 × 310, fixed.
- **Content:** download icon, "File downloader", "Download ShareX updates and other required files."; "Filename: {0}"; "Status:
  {0}" (Waiting..., Getting file size..., Downloading..., Download completed.); progress text "Progress: {n.n}% / Download speed:
  {x}/s / File size: {a} / {b}"; progress bar; action button Download → Cancel → Install. Invalid signature prompt: "Invalid
  digital signature" — "Windows could not verify a valid digital signature for the downloaded installer. The file may have
  been modified or may not be an official ShareX installer. Do you still want to run it?".
- **Used by:** updates, FFmpeg download, other required files.
- **Rebuild notes:** desktop auto-update uses the platform updater (P7-19); the window remains for FFmpeg/model downloads.
- **Links:** F-UPD-* · P7-19, P6-01.

## S-COM-10 · Notification (toast) window

- Documented as S-SHELL-08 in [`01-app-shell.md`](01-app-shell.md) (`NotificationWindow.cs`).
- **Links:** F-TASK-12 · P3-17.
