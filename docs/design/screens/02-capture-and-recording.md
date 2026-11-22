# 02 · Capture and recording screens

Behaviour: [`../../flow/05-capture.md`](../../flow/05-capture.md), [`11-screen-recording.md`](../../flow/11-screen-recording.md),
[`12-scrolling-and-auto-capture.md`](../../flow/12-scrolling-and-auto-capture.md). Outlines: [`../catalog/`](../catalog/README.md).

---

## S-CAP-01 · Region capture overlay

- **Original:** `$ORIG/ShareX.ScreenCaptureLib/Presentation/RegionCapture/{RegionCaptureWindow.axaml(.cs),RegionSelectionOverlay.cs,MagnifierPixelGrid.cs,RegionCaptureIntegration.cs,AvaloniaRegionCaptureRequest.cs,AvaloniaRegionCaptureResult.cs}` · catalog [`RegionCaptureWindow`](../catalog/RegionCaptureWindow.md)
- **Opens from:** `RectangleRegion`, `LastRegion` (when none), menus; reused (rectangle/image-only modes) by OCR, QR scan region, analyze image, pin from screen, screen recorder region, scrolling capture selection.
- **Window:** borderless, black background, not in taskbar, covers the whole virtual screen (or the active monitor in active-monitor mode); window title "Region capture".
- **Purpose:** select an area of the frozen screen (optionally annotate it) and return the crop.

**Layers (bottom → top)**

| Layer | Content |
|---|---|
| Editor workspace (`EditorView`) | The frozen screenshot rendered as an editor canvas, so annotation tools draw directly on it |
| Region input surface | `RegionSelectionOverlay`: dims everything outside the selection (`BackgroundDimStrength` %), draws the selection rectangle, the hovered window/control rectangle, crosshair lines (center / full-screen) |
| Resize nodes | 8 handles around the selection (only when `QuickCapture` is off) |
| HUD | Magnifier panel near the pointer (circle or square frame, zoomed pixels + pixel grid), pointer info text (`$x $y`, `R G B`, `#hex`, or custom format), selection info panel (position and size) |
| Capture toolbar | `AnnotationToolbar` (same tools as the editor, see S-ED-01; shadow button with tooltip "Toggle shadow Shadow options (Right click)" (two lines: "Toggle shadow" / "Shadow options (Right click)") and its "Shadow color" picker) with a leading **Rectangle region** button (scan icon, tooltip "Rectangle region (Tab)"); hidden/shown with Ctrl+H; positioned near the selection/pointer |

**Interactions** — see flow 05 §4.1 (drag, Shift square, Ctrl move while creating, double-click/Enter confirm, Space fullscreen, `~` active monitor, arrows move the OS cursor 1/10 px, Delete, Esc, Tab, Ctrl+H, right/middle/X1/X2 actions, mouse wheel = magnifier pixel count) and its **fine rules** (500 ms input delay, 5 px minimum with hover-window fallback, 4 px drag threshold on a hovered window, right-press cancels creation, toolbar follows the monitor under the cursor). There are no F/M shortcuts.

**Modes:** one selection rectangle per capture. **No multi-region, no snapping, no region-size presets** (absent in ShareX 21; non-goals). `ActiveMonitorMode` shows the overlay on the monitor under the cursor only.

**States:** hover-detecting (no selection) · creating · selected (quick capture → completes on release; adjust mode → handles) · annotation tool active (region tool inactive) · closing.

**Rebuild notes:** one overlay window per display (architect §6.1); window detection from the native helper. Arrow keys warp the OS cursor where capability `cursor.warp` exists, otherwise move a virtual crosshair. Wayland: a single overlay on the portal frame, no window detection (D19). Web: in-page overlay on the grabbed frame (P8-03). Mobile: crop screen on the captured image (Android).

**Links:** F-RGN-01..22 · P3-11, P3-12, P3-13.

---

## S-CAP-02 · Screen color picker overlay

- **Original:** `$ORIG/ShareX.Avalonia/Windows/{ScreenColorPickerWindow.axaml(.cs),ScreenColorPickerOptions.cs,ScreenColorPickerTextFormatter.cs,ScreenColorPickerResult.cs}` · catalog [`ScreenColorPickerWindow`](../catalog/ScreenColorPickerWindow.md)
- **Opens from:** `ScreenColorPicker` job; eyedropper of the color picker dialog.
- **Window:** transparent, topmost, borderless, over the frozen screen.
- **Content:** preview box following the pointer: magnifier (if `ShowMagnifier`), color swatch, info text (default `#000000`, formatted with `InfoText`).
- **Interactions:** click picks (Ctrl+click uses `FormatCtrl`); Esc cancels; arrows nudge.
- **Links:** F-T-04 · P7-04.

---

## S-CAP-03 · Scrolling capture window

- **Original:** `$ORIG/ShareX.ScreenCaptureLib/Presentation/ScrollingCapture/ScrollingCaptureWindow.*` · catalog [`ScrollingCaptureWindow`](../catalog/ScrollingCaptureWindow.md)
- **Window:** "ShareX - Scrolling capture", 900 × 650 (min 620 × 440), centered.
- **Layout:** toolbar · preview area (scrollable stitched image; empty state "Select a scrollable window to begin") · status bar (status icon + text, result size).
- **Toolbar:** Capture… (scan-line; toggles to stop while capturing) · Upload / Save (disabled until a result) · Copy (disabled until a result) · Options… · Help (circle-help → docs; tooltip "Scrolling screenshot help").
- **Status texts:** Ready · Capturing… · Stopping capture… · Window selection cancelled · Capture successful · Capture partially successful · Capture failed.
- **Options overlay** ("Scrolling capture options"): "Start delay:" (100–5000 ms, step 100) · "Scroll delay:" · "Scroll method:" · "Scroll amount:" — that is: Start delay (100–5000 ms, step 100) · Scroll delay (100–5000 ms) · Scroll method (Mouse wheel / Down arrow / Page down / Scroll message) · Scroll amount (1–6 "times"; label/hint change per method) · ☐ Automatically scroll to top · ☐ Auto ignore bottom edge · ☐ Show scrolling capture region · ☐ Automatically upload / save · Cancel / OK.
- **Platforms:** Windows, macOS, Linux X11 only (§4.5); hidden on Wayland, web and mobile.
- **Links:** F-SCR-01..06 · P6-08.

## S-CAP-04 · Scrolling capture region border

- **Original:** `ScrollingCaptureRegionWindow.*`, `RecordingRegionBorder.cs` · transparent topmost window drawing a border around the captured region during the scroll loop (when `ShowRegion`).
- **Links:** F-SCR-05 · P6-08.

---

## S-CAP-05 · Auto capture window

- **Original:** `$ORIG/ShareX/Presentation/AutoCapture/*` · catalog [`AutoCaptureWindow`](../catalog/AutoCaptureWindow.md)
- **Window:** "ShareX - Auto capture", 460 × 430, fixed size, centered; tray tooltip "ShareX - Auto capture" while running.
- **Controls:** ◉ Custom region / ◯ Fullscreen · region text ("No region selected" or "X: …, Y: …, Width: …, Height: …") · Select region… (opens S-CAP-01 rectangle mode) · "Repeat time:" (1–86400, step 0.1) "seconds" · ☐ Automatically minimize to tray · ☐ Wait until tasks complete · **Start/Stop** (play/stop icon; disabled until a region exists in custom mode) · status row (timer icon, "Ready" or "Time left: {n} s ({p}%) — Total: {count}", progress bar).
- **Links:** F-AUTO-01..03 · P6-09.

---

## S-REC-01 · Screen recording window (recorder bar during recording)

- **Original:** `$ORIG/ShareX.ScreenCaptureLib/Presentation/ScreenRecording/{ScreenRecordWindow.*,RecordingRegionBorder.cs}` · catalog [`ScreenRecordWindow`](../catalog/ScreenRecordWindow.md)
- **Window:** "ShareX - Screen recording", transparent, topmost, not in taskbar, spanning the region plus the toolbar.
- **Content:** red/dashed region border around the recording area (excluded from capture) · toolbar: drag handle with status indicator + timer `00:00:00` (shown when `ScreenRecordShowTimer`) · buttons **Start/Stop** (circle-play) · **Pause/Resume** · **Restart** (enabled while recording/paused) · **Abort** (x); labels shown when `ScreenRecordShowButtonLabels`, tooltips otherwise · inline abort confirmation "Abort this recording?" Cancel / Abort (when `ScreenRecordAskConfirmationOnAbort`).
- **Tray menu while recording:** Start/Stop · Pause/Resume · Restart · Abort; tray text "Waiting…", "Click to start recording.", "Click to stop recording.", "Encoding… n%".
- **States:** Waiting · countdown (start delay) · Recording · Paused · Encoding (progress) · Stopped/Aborted.
- **Region:** can be **moved** with the drag handle while Waiting or Paused (no resize; `ScreenRecordWindow.axaml.cs:747-790`); the final region is read at start and again on resume.
- **Links:** F-REC-04..10 · P6-04.

## S-REC-02 · Recorder setup bar (built-in recorder)

- **Original:** `$ORIG/ShareX/Presentation/ScreenRecording/{ScreenRecorderBarWindow.*,ScreenRecorderBarSettings.cs,CameraLayoutPreview.cs}` · catalog [`ScreenRecorderBarWindow`](../catalog/ScreenRecorderBarWindow.md)
- **Opens:** before recording when the built-in recorder is used and `ScreenRecordShowBar` (rebuild: before every recording when `ScreenRecordShowBar`, whatever the backend, X7).
- **Window:** "Built-in screen recorder", transparent, topmost, auto-sized toolbar near the region.
- **Toolbar items:** **Record** (circle) · **System audio** split button (toggle + ▾ panel: device list "Default output device"/"Unavailable output device", refresh devices, "Recording volume (%)") · **Microphone** split (same, "Default microphone") · **Camera** split (device "First available camera"/"Camera unavailable"/"No cameras detected"; panel tabs **Overlay**: layout preview, Shape Circle/Rectangle, Placement Top left/Top right/Bottom left/Bottom right, Width (% of recording), Margin (pixels); **Capture**: Capture resolution, Camera FPS) · **Start delay** split ("On"/"Off", 1–5 seconds presets) · **Cursor** toggle · **Mouse highlighter** split (panel with highlighter settings) · **Options** (panel tabs **Recording**: Screen recording FPS, Video bitrate (kbps), ☐ Use fixed duration + Duration (seconds); **Bar**: ☐ Show recorder bar before recording, ☐ Show recording timer, ☐ Show recording toolbar button labels) · **Cancel** (x).
- **Error line:** e.g. "The selected recording window is no longer available."
- **Rebuild notes:** the rebuild records with FFmpeg (deviation X7) but keeps this bar as the pre-recording setup for every backend. System audio stays on by default where the OS allows it (P6-06a); where it does not, the toggle is disabled with a hint. Settings changed here are committed back to task settings.
- **Links:** F-REC-18..21 · P6-04, P6-06.

## S-REC-03 · Screen recording options (FFmpeg)

- **Original:** `$ORIG/ShareX.ScreenCaptureLib/Presentation/FFmpegOptions/FFmpegOptionsWindow.*` · catalog [`FFmpegOptionsWindow`](../catalog/FFmpegOptionsWindow.md)
- **Opens from:** task settings → Screen recorder page.
- **Window:** "ShareX - Screen recording options", 940 × 720 (min 760 × 620), centered on owner.
- **Header:** video icon, "Screen recording", "Choose what to capture and how FFmpeg should encode it." · tab strip **Sources · Video · Audio · Advanced** · footer **Reset options** (with inline "Reset all options?" Cancel / Reset).
- **Sources tab:** FFmpeg executable (☐ Use a custom FFmpeg path, path box "Path to ffmpeg.exe", browse) · Capture sources (Refresh devices; Video source combo: None, "Desktop capture (GDI)", "Desktop capture (Desktop Duplication API)", DirectShow devices; Audio source combo) · device status line ("Looking for capture devices…", "No DirectShow devices found. Desktop capture is ready.", "n DirectShow device(s) found.", "FFmpeg was not found at …", "FFmpeg could not enumerate DirectShow devices…") · **Get recorder devices** button (**dropped in the rebuild**, D11: it installs the screen-capture-recorder DirectShow filter). Browse tooltip "Browse for ffmpeg.exe"; combo placeholders "Choose a video source", "Choose an audio source". Video source "None" + an audio source = **audio-only recording** (m4a/opus/ogg/mp3).
- **Video tab:** group header "Encoder settings"; Video encoder combo with summary + hint per codec (H.264 software "The best default for broad playback compatibility.", H.265, VP8, VP9, Xvid, NVIDIA H.264/HEVC, AMD H.264/HEVC, Intel Quick Sync H.264/HEVC, Animated GIF, Animated WebP, Animated PNG) · per-codec settings panel: **x264/x265** Preset (Ultra fast … Placebo; warning "Slow presets can cause dropped frames during screen recording. Fast or faster is recommended."; hint "Faster presets encode more reliably in real time but produce larger files."), ☐ Use a target bitrate instead of constant quality, "Constant Rate Factor (CRF)" 0–51 ("Lower values improve quality and increase file size. 0 is lossless; 28 is the ShareX default.") or "Target bitrate (kbps)" 100–100000 · **VPx** bitrate · **Xvid** "Variable bitrate quality" 1–31 ("1 gives the highest quality and largest file; 31 gives the lowest quality and smallest file.") · **NVENC** preset (Fastest … Slowest), tune (High quality, Low latency, Ultra low latency, Lossless), bitrate · **AMF** usage (Generic transcoding, Ultra low latency transcoding, Low latency transcoding, Webcam, High quality transcoding, Low latency high quality transcoding), quality (Prefer speed, Balanced, Prefer quality), bitrate · **QSV** preset (Very fast … Very slow), bitrate · **GIF** palette mode (Full frame, Changed regions only, Each frame separately), "Dithering mode" (None, bayer, heckbert, floyd_steinberg, sierra2, sierra2_4a, sierra3, burkes, atkinson), Bayer scale 0–5 ("Higher values produce more visible banding. The default is 2.") · "This encoder does not require additional settings." for others.
- **Audio tab:** Audio encoder combo (AAC, Opus, Vorbis, MP3) · warning when the video codec is animated ("Animated image formats do not include audio. Choose a video format to enable audio encoding.") · AAC/Opus bitrate combos, Vorbis/MP3 quality combos ("Lower values produce higher quality.").
- **Advanced tab:** Additional arguments ("Example: -vf scale=1920:-2") · ☐ Use custom commands · placeholder help ("Custom command placeholders: $fps$, $area_x$, $area_y$, $area_width$, $area_height$, $cursor$, $duration$, and $output$.") · "FFmpeg command" preview / custom command text · footer button "Reset encoding options".
- **Rebuild notes:** sources become per-OS (avfoundation, x11grab, PipeWire); "ffmpeg.exe" wording per OS. No "Test" button (not in the original). Hardware encoder rows (NVENC/AMF/QSV) shown only when the encoder is present (`ffmpeg.encoder.<name>`); VideoToolbox added on macOS as the hardware choice for imported "require hardware encoder" settings.
- **Links:** F-REC-12..15, F-REC-23..24 · P6-05, P6-01.
