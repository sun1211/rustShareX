# 11 · Window and system tools

Behaviour: [`../../flow/15-tools-flows.md`](../../flow/15-tools-flows.md) §11–13. Entry format as in
[`01-app-shell.md`](01-app-shell.md). Source root: `$ORIG/ShareX.Tools/Tools/<Tool>/`. Most of these tools are
Windows-specific in the original; the rebuild exposes them per OS through the capability table (X5).

---

## S-TOOL-22 · Borderless window

- **Original:** `BorderlessWindow/…` · catalog [`BorderlessWindowWindow`](../catalog/BorderlessWindowWindow.md)
- **Window:** "ShareX - Borderless Window", 580 wide, height to content, fixed.
- **Content:** **Window** — "Window list" combo (app icon or app_window + title; placeholder "Select window"), "Window title"
  (placeholder "Enter a window title manually"), error ("Unable to find a window with the specified title.", "Unable to
  toggle the selected window. {0}"); **Options** — Remember window title, Close after toggling, Keep taskbar visible; hint
  "Toggle again to restore the original border and window size."; [Toggle borderless] (maximize_2).
- **Links:** F-T-24 · P7-10.

## S-TOOL-23 · Inspect window (+ picker overlay)

- **Original:** `InspectWindow/{InspectWindowWindow.axaml(.cs),InspectWindowViewModel.cs,InspectWindowPickerOverlay.axaml(.cs)}` · catalog [`InspectWindowWindow`](../catalog/InspectWindowWindow.md), [`InspectWindowViewModel`](../catalog/InspectWindowViewModel.md), [`InspectWindowPickerOverlay`](../catalog/InspectWindowPickerOverlay.md)
- **Window:** "ShareX - Inspect Window", 940 × 650, min 800 × 540.
- **Content:** [Pick window] (scan) [Pick control] (mouse_pointer_2); window combo ("Select window"); selection header (icon,
  title "No target selected" / "Untitled window", subtitle "Pick a window or control to inspect its properties", type badge
  "Window" / "Control"); **Window settings** (top-level windows): Always on top toggle, Opacity 10–100; **Window
  information** — [Copy all] [Refresh]; rows name + read-only value: Window handle, Window title, Class name, Process name,
  Process file name, Process identifier, Window rectangle, Client rectangle ("X: … Y: … / Width: … Height: …"), Window styles,
  Extended window styles (multi-line); empty "Pick a target to inspect its window properties".
- **Picker overlay:** full-screen, topmost, 10 % black tint, highlight rectangle under the cursor, instruction pill with
  crosshair icon "Click a window to inspect / Esc to cancel" or "Click a control to inspect / Esc to cancel".
- **Links:** F-T-25 · P7-10, P0-18.

## S-TOOL-24 · Ruler

- **Original:** `Ruler/{RulerWindow.axaml(.cs),RulerOverlayControl.cs}` · catalog [`RulerWindow`](../catalog/RulerWindow.md), [`RulerOverlayControl`](../catalog/RulerOverlayControl.md)
- **Window:** "ShareX - Ruler", transparent full-screen overlay (all monitors of the current screen), no taskbar entry.
- **Content (drawn):** frozen screen; hover shows a live **line measurement** along the current axis (pixel run of similar
  colour from the cursor, length label); **drag** draws a rectangle that snaps to content bounds (W × H label); placed
  measurements stay on screen; status pill "Tolerance: {n}%".
- **Input:** left click adds the hover line; left drag adds a snapped rectangle; right click removes the measurement under
  the cursor; wheel changes colour tolerance 0–100 %; arrows nudge 1 px (Shift 10 px); H horizontal axis, V vertical axis,
  Space toggles axis; Delete clears all; Ctrl+C copies the measurement; Esc closes.
- **Note:** flow 15 §12 summarises the ruler as "width, height, diagonal, angle" — the current source measures colour runs and
  snapped rectangles as above; the flow spec has been corrected to match.
- **Links:** F-T-26 · P7-05, P2-20.

## S-TOOL-25 · Mouse highlighter

- **Original:** `MouseHighlighter/{MouseHighlighterWindow.cs,MouseHighlighterSettingsControl.cs}` (code-built) · catalog [`MouseHighlighterWindow`](../catalog/MouseHighlighterWindow.md), [`MouseHighlighterSettingsControl`](../catalog/MouseHighlighterSettingsControl.md)
- **Window:** "ShareX - Mouse highlighter" (code-built).
- **Content:** the settings control (same as task settings → Mouse highlighter, S-SET-02); toggle button "Start highlighting" /
  "Stop highlighting" (during a recording: "Keep highlighting after recording" / "Stop highlighting when recording stops");
  hint "To highlight clicks in recordings, enable the mouse highlighter option in Task settings → Capture → Screen recorder.";
  error message box "Could not start mouse highlighting. {0}".
- **Overlay (while active):** click-through transparent window drawing circles/ripples and release crosshairs at the cursor.
- **Links:** F-T-27 · P7-06.

## S-TOOL-26 · Clipboard viewer

- **Original:** `ClipboardViewer/…` · catalog [`ClipboardViewerWindow`](../catalog/ClipboardViewerWindow.md), [`ClipboardViewerViewModel`](../catalog/ClipboardViewerViewModel.md)
- **Window:** "ShareX - Clipboard Viewer", 900 × 580, min 720 × 460.
- **Content:** left **Formats** list ("{n} formats"; empty clipboard_x + "No formats"); right header (format name or "Clipboard
  content", details "Image / {W} × {H} px", "Text / {n} characters", "Preview unavailable", "Select a format to inspect its
  contents") + [Refresh] [Clear]; preview = read-only text or image (comparison slider host) or empty message ("The clipboard is
  empty", "This format contains no previewable content", "Unable to read the clipboard\n{0}").
- **Links:** F-T-28 · P7-11.

## S-TOOL-27 · Monitor test

- **Original:** `MonitorTest/…` (+ `MonitorTestPatternControl`) · catalog [`MonitorTestWindow`](../catalog/MonitorTestWindow.md)
- **Window:** "ShareX - Monitor Test", full screen on the chosen monitor, topmost, no taskbar entry.
- **Content:** full-screen pattern surface + floating control panel ("Monitor test", "Choose a test pattern and adjust its
  properties", close ✕): mode buttons Grayscale (contrast), RGB (palette), Gradient (blend), Pattern (grid_2x2), Motion
  (move_horizontal); per mode — Grayscale: Brightness 0–255; RGB: Color flyout + Red/Green/Blue 0–255; Gradient: Direction +
  two colour flyouts; Pattern: Pattern combo + Cell size 1–100; Motion: Direction + Speed 100–2000. Panel hides when idle; Esc
  closes.
- **Links:** F-T-29 · P7-11.

## S-TOOL-28 · Network monitor

- **Original:** `NetworkMonitor/…` (+ `NetworkMonitorChart`) · catalog [`NetworkMonitorWindow`](../catalog/NetworkMonitorWindow.md), [`NetworkMonitorViewModel`](../catalog/NetworkMonitorViewModel.md)
- **Window:** "ShareX - Network Monitor", 1080 × 760, min 840 × 620.
- **Content:** status ("Checking...", "Connected.", "Disconnected.", "Paused"); "Target" combo ("Automatic (recommended)" =
  Cloudflare/Google/Quad9 rotation, or single hosts); "Check every" interval; [Start] / [Pause]; stat tiles: Current latency,
  Average latency ("{n} ms"), Availability ("{n.n}%"), Disconnects; **Latency history** chart (chart_spline) with "Range"
  (Last 5 minutes, Last 15 minutes, Last hour, Last 6 hours, Session); **Connection events** — [Copy all] [Clear log] [Open
  log…]; columns Date / Status; empty "No connection changes recorded yet.".
- **Links:** F-T-30 · P7-11.

## Other tool screens documented elsewhere

| Tool | Screen |
|---|---|
| Screen color picker | S-CAP-02 ([`02-capture-and-recording.md`](02-capture-and-recording.md)) |
| Color picker | S-COM-06 ([`12-common-dialogs.md`](12-common-dialogs.md)) |
| Remote storage browser | S-DEST-07 ([`05-destinations-and-custom-uploaders.md`](05-destinations-and-custom-uploaders.md)) |
| Actions (external programs) | S-SET-02a ([`03-settings.md`](03-settings.md)) |
| Image effects, beautifier | S-FX-01, S-ED-01 |
| OCR, QR, metadata, analyze image, image tools, pin, viewer | [`09-image-tools.md`](09-image-tools.md) |
