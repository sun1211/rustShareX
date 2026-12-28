# 05 · Capture

Sources: `$ORIG/ShareX/CaptureHelpers/*.cs`, `$ORIG/ShareX/TaskHelpers.cs` (`GetScreenshot`),
`$ORIG/ShareX.ScreenCaptureLib/{Screenshot.cs,Screenshot_Transparent.cs,RegionCaptureOptions.cs,RegionCaptureTasks.cs}`,
`$ORIG/ShareX.ScreenCaptureLib/Presentation/RegionCapture/*`, `$ORIG/ShareX/TaskMetadata.cs`.

## Sequence diagram

Verified against `packages/core/src/services/capture-service.ts` (`createCaptureService`), the desktop wiring in
`apps/desktop/src/main/pipeline.ts` and the overlay reducer `packages/ui-dom/src/capture/region-overlay/state.ts`.

Common flow (`CaptureService.capture`):

```mermaid
sequenceDiagram
    autonumber
    participant Caller as JobService / tray / menu
    participant CS as CaptureService
    participant Shell as CaptureShell
    participant Icons as DesktopIcons
    participant Cap as ScreenCapturer / WindowInspector
    participant ITS as ImageTaskService (flow 06)

    Caller->>CS: capture(kind, taskSettings, autoHideForm)
    opt toastWindowAutoHide
        CS->>Shell: closeToast()
    end
    CS->>CS: sleep(screenshotDelay seconds)
    opt captureAutoHideDesktopIcons and capability desktop.icons
        CS->>Icons: areVisible() then setVisible(false)
    end
    opt autoHideForm and target is not the app's own window
        CS->>Shell: hideMainWindow()
    end
    opt anything was hidden
        CS->>CS: sleep(250 ms)
    end
    CS->>Cap: execute(kind) grab pixels and metadata
    Note over CS,Cap: errors are logged, PermissionError also shows a message, no task
    CS->>Icons: setVisible(true) (finally)
    CS->>Shell: restore main window (finally)
    alt nothing captured (cancel, window not found)
        CS-->>Caller: return without a task
    else image captured
        CS->>CS: play capture sound if playSoundAfterCapture
        CS->>CS: adjust flags (drop AnnotateImage if annotated, drop AddImageEffects if effects only for region)
        CS->>ITS: run(request) then runImageTask
    end
```

Region capture (`executeRegion`):

```mermaid
sequenceDiagram
    autonumber
    participant CS as CaptureService
    participant Cap as ScreenCapturer
    participant Sel as RegionSelector (overlay window)
    participant Win as WindowInspector
    participant Img as CaptureImaging

    CS->>Cap: captureDisplays(activeMonitorMode ? display under cursor : all, includeCursor = showCursor)
    Cap-->>CS: frozen frames
    CS->>Sel: select(frames, rectangle, allowAnnotation = not regionCaptureDisableAnnotation)
    alt user cancelled
        Sel-->>CS: undefined (no capture)
    else selection confirmed
        Sel-->>CS: rect, windowId, annotated image if drawn
        alt annotated image returned
            CS->>CS: use annotated image, allowAnnotation = false
        else plain selection
            CS->>Img: crop frozen frames to rect
        end
        CS->>CS: lastRegion = rect (memory only)
        CS->>Win: window by windowId else top-level window at selection centre
        CS-->>CS: shot + windowTitle/processName
    end
```

## 1. Common capture flow (`CaptureBase.Capture` → `CaptureAsync`)

1. `taskSettings ??= default task settings`.
2. If `ToastWindowAutoHide` → close the currently shown toast (so it is not captured).
3. Wait `ScreenshotDelay` seconds (decimal, menu presets 0–5 s; set from the tray "Screenshot delay" submenu).
4. `CaptureInternalAsync`:
   1. If `CaptureAutoHideDesktopIcons` and the active window is not fullscreen and desktop icons are visible → hide
      icons (Windows), remember to restore.
   2. If called with `autoHideForm` (menu items in the main window pass `true`; tray passes `false`) and the capture
      allows it → hide the main window, remember to re-activate.
   3. If anything was hidden → wait 250 ms.
   4. `AllowAnnotation = true`; run the kind's `Execute(Async)` → `TaskMetadata { Image, WindowTitle, ProcessName }`
      (exceptions logged, result `null`). Rebuild (`capture-service.ts` `capture`): a `PermissionError` is also shown to
      the user ("Permission needed: …"). Jobs registered by `registerJobs` (hotkeys, CLI) pass `autoHideForm = false`;
      only the main-window Window/Monitor menus pass `true` (`apps/desktop/src/main/index.ts`).
   5. `finally`: restore desktop icons; re-activate the main window; **`AfterCapture(metadata)`**.
5. `AfterCapture`: only if an image exists:
   1. Play the **capture sound** (flow 07 §6). Deviation: `CaptureService` plays the built-in `capture` sound when
      `playSoundAfterCapture !== false` through the raw `SoundPlayer`; `UseCustomCaptureSound`/`CustomCaptureSoundPath`
      are only honoured by `NotificationService.playSound` (flow 07 §6), which this step does not call.
   2. If `AnnotateImage` is requested but `AllowAnnotation` is false (the user already annotated in the region
      overlay) → remove `AnnotateImage` from this run.
   3. If `ImageEffectOnlyRegionCapture` and the kind is not region/last-region → remove `AddImageEffects`.
   4. `UploadManager.RunImageTask(metadata, taskSettings)` → flow 06.

## 2. Screenshot engine options (`TaskHelpers.GetScreenshot`)

`CaptureCursor = ShowCursor`, `CaptureClientArea`, `RemoveOutsideScreenArea = true` (rectangles are intersected with
the virtual screen), `CaptureShadow`, `ShadowOffset = CaptureShadowOffset`, `AutoHideTaskbar =
CaptureAutoHideTaskbar` (hide the taskbar if it intersects the window rectangle, restore after),
`HDRScreenshotColorCorrection` (HDR → SDR tone mapping; cursor drawn after correction).

Status: only partly implemented. The core request (`ScreenCapturer.captureWindow`) carries `includeCursor`,
`transparent` and `clientAreaOnly`; `RemoveOutsideScreenArea` is done by `clampToVirtualScreen` for custom/last
regions. `CaptureShadow`/`ShadowOffset` exist only as the pure helper `transparentCaptureRect`
(`features/capture/transparent.ts`); `CaptureAutoHideTaskbar` is not read by any capture code; HDR correction is out of
scope (plan D11). The desktop capturer (`apps/desktop/src/main/adapters/screen-capturer.ts`) crops the display frame
and does not pass shadow/taskbar options. No card identified.

## 3. Capture kinds

| Kind (job) | Execute | Metadata |
|---|---|---|
| Fullscreen (`PrintScreen`) | whole virtual screen (all monitors) | foreground window info if it lies inside the screen working area, ignoring `explorer` |
| Monitor (menu → Monitor → n) | the monitor's rectangle | foreground window if inside that rectangle |
| Active monitor (`ActiveMonitor`) | monitor under the cursor | foreground window if inside |
| Window (menu → Window → item) | restore if minimized (+250 ms), activate if not active (+100 ms); then transparent capture if `CaptureTransparent && !CaptureClientArea`, else window rectangle (client area if `CaptureClientArea`) | that window |
| Active window (`ActiveWindow`) | foreground window, same transparent/normal rule | foreground window |
| Custom window (`CustomWindow`) | find a window by title `CaptureCustomWindow`; not found → message "Unable to find a window with specified window title"; found → as Window | that window |
| Custom region (`CustomRegion`) | rectangle `CaptureCustomRegion` | foreground window if inside |
| Region (`RectangleRegion`) | §4 | the window under the selection (if any) |
| Last region (`LastRegion`) | §5 | none |

The main window is not hidden when capturing itself (Window kind with the main window handle).

Rebuild details (`capture-service.ts` `execute`/`captureWindowShot`): Monitor with a stale index, Active window with no
foreground window, a missing/empty `CaptureCustomRegion` or a custom/last region entirely off-screen produce no
capture and no task. Custom window matches the title by **exact equality**. Window kinds activate/restore only through
the optional `activateWindow`/`isForeground` ports (Windows). Transparent capture is used only when the capturer
advertises `transparent-window`; the real desktop capturer advertises only `displays` and `window` (the fixture capturer
used by tests also advertises `transparent-window`), so on the real app a window capture is the cropped display frame.
The pixel reconstruction itself (`createTransparentImage`, `transparentCaptureRect`) is implemented in
`features/capture/transparent.ts`.

**Transparent window capture** (`Screenshot_Transparent.CaptureWindowTransparent`): inflate the rectangle by
`ShadowOffset` when `CaptureShadow` and the window is not maximized and DWM is on; place a temporary window behind the
target filled white → capture, black → capture, white again → capture; if the two white captures differ (the window
changed) use the second white capture as is; otherwise compute alpha per pixel (`alpha = (black − white + 255)/255`,
color = black / alpha) and trim the transparent border (keeping the shadow when enabled).

## 4. Region capture (`CaptureRegion.ExecuteRegionCaptureAvaloniaAsync`)

1. Freeze the screen: capture the virtual screen (or only the active monitor when `ActiveMonitorMode`) **without the
   cursor**.
2. If `ShowCursor` and the cursor is visible → render the cursor bitmap separately with its position (it can be part
   of the capture as an annotation layer). **Deviation (parity audit DR-15):** the rebuild draws the cursor into the
   frozen frames (`includeCursor = ShowCursor`), so it is part of the picture and cannot be moved or deleted in the
   overlay.
3. Open the region overlay with: frozen image, screen bounds, `RegionCaptureOptions`, `ImageEditorOptions`,
   `EnableAnnotations = !RegionCaptureDisableAnnotation`, cursor bitmap/position.
4. Overlay result `null` (cancel) → no capture. Otherwise the cropped image (including annotations), the window info
   of the selected/central window, and `ImageModified` (annotations drawn) → `AllowAnnotation = !ImageModified`.

### 4.1 Overlay behaviour (`RegionCaptureWindow`)

- **Window detection:** when `DetectWindows`, load visible window rectangles (and child controls when
  `DetectControls`); hovering highlights the rectangle under the cursor; clicking selects it.
- **Create selection:** left-drag from an empty point; **Shift** constrains to a square (clamped to the screen);
  holding **Ctrl** while dragging moves the selection instead of resizing it.
- **Adjust:** with `QuickCapture = false`, the selection keeps 8 resize nodes; drag inside to move; drag nodes to
  resize; **double-click inside** confirms. With `QuickCapture = true` (default), releasing the mouse confirms.
- **Keyboard:** Enter confirms the selection; **Space** captures the whole frozen image (fullscreen); **`~`** (OemTilde)
  captures the monitor under the cursor; arrows move the **mouse cursor** by 1 px (Shift: 10 px); Delete clears the
  selection; Tab switches back to the region tool; Ctrl+H hides/shows the capture toolbar; Esc cancels the active
  annotation interaction or selection first, then the capture.
- **Mouse button actions** (configurable, `RegionCaptureAction`): right click (default `RemoveShapeCancelCapture`:
  clear the selection if the pointer is inside it, else cancel), middle (default `SwapToolType`: region tool ⇄
  annotation tool), X1 (default `CaptureFullscreen`), X2 (default `CaptureActiveMonitor`); other options: None,
  CancelCapture, RemoveShape, CaptureLastRegion. Right-press during creation cancels the creation.
- **Magnifier & info:** magnifier (square or circle, `MagnifierSize` 50–500, `MagnifierPixelCount` 3–35, odd;
  mouse wheel changes the pixel count and turns the magnifier on), crosshair (center and/or full-screen), info text
  (`CustomInfoText` with `$x $y $r $g $b $hex $HEX $n` when `UseCustomInfoText`), selection size/position label,
  background dim (`BackgroundDimStrength` %).
- **Rebuild additions in the key handler** (`ui-dom/src/capture/region-overlay/state.ts` `reduceKey`): the digit keys
  1–9 and 0 capture the 1st–10th monitor, **Insert** acts as the left button at the crosshair, `` ` `` is accepted like
  `~`, Esc asks before it cancels (deviation X20), and arrow targets are clamped to the display. The 500 ms input delay applies to keys.
- **Annotation tools** in the overlay toolbar (same tools as the editor, S-ED-01) when annotations are enabled;
  result is flattened into the crop.
- **Fine rules** (`RegionCaptureWindow.axaml.cs`, `RegionCaptureOptions.cs`):
  - Keyboard input is ignored for the first **500 ms** after the overlay opens (`InputDelay`, `:487-500`).
  - A selection smaller than **5 px** (`MinimumSize`) falls back to the hover window rectangle, else is cleared
    (`:797-807`).
  - Pressing on a hovered window and dragging more than **4 px** switches to creating a new selection
    (`:729-737`); a click without that drag selects the window.
  - **Right-press while creating** cancels the creation (`:822-837`).
  - `ActiveMonitorMode`: only the monitor under the cursor gets an overlay and the cursor stays on it (`:127`,
    `CaptureRegion.cs:53`).
  - The toolbar follows the monitor under the cursor, scaled for that monitor's DPI (`:876-893`).
  - **One** selection rectangle only: no multi-region, no snapping, no size presets (absent in ShareX 21; the
    classic getsharex.com docs describe older ShareX). These are non-goals.
  - Arrow keys warp the **OS cursor** (`CaptureHelpers.SetCursorPosition`). Rebuild: through
    `WindowController.setCursorPosition` where capability `cursor.warp` exists (Windows, X11, macOS with
    Accessibility); otherwise a virtual crosshair moves inside the overlay and the magnifier/info follow it (P3-10,
    P3-12).
- **Confirm (`Complete`):** clamp to the image, snapshot the editor workspace for that rectangle, find window info
  (selected window candidate, or the top-level window containing the selection's center), store
  **`LastRegionRectangle`** (in memory only, not persisted across restarts), close.

## 5. Last region (`CaptureLastRegion`)

No last region yet → behave as Region (§4). Otherwise capture `LastRegionRectangle` directly (no overlay, no
metadata). Inside the overlay, action `CaptureLastRegion` completes with the last rectangle (intersected with the
screen). Rebuild (`capture-service.ts`): the rectangle is clamped to the virtual screen and, when it no longer lies on
any display, nothing is captured; the last-region shot never includes the cursor. Only a confirmed Region capture
updates `lastRegion()`.

## 6. Region selection helpers used by other features

`RegionCaptureTasks.GetRegionImageAsync(options)` (OCR, analyze image, QR region scan, pin-from-screen with rectangle)
and `GetRectangleRegionAsync(options)` (screen recorder, scrolling capture window selection) reuse the same overlay
returning only an image or only a rectangle + window info.

## 7. Metadata (`TaskMetadata`)

`Image`, `WindowTitle`, `ProcessName` (from `WindowInfo`), used by name patterns `%t`/`%pn`, subfolder pattern for
windows, `NameFormatPatternActiveWindow`, history tags (`WindowTitle`, `ProcessName`).

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-05-01 | Each kind with fake displays (two monitors, mixed DPI, negative origin): exact pixels. | P2-20, P3-14 | P3-29 |
| FS-05-02 | Delay honored; toast auto-closed; main window hidden only when `autoHideForm`. | P2-20, P3-14 | P3-29 |
| FS-05-03 | Region overlay: drag, Shift square, Ctrl move-while-creating, quick vs adjust mode, double-click confirm, Enter, Space (fullscreen), `~` (active monitor), arrows nudge cursor, Delete, Esc order, each mouse-button action. | P2-20, P3-14 | P3-29 |
| FS-05-04 | Annotate in overlay → `AnnotateImage` skipped later. | P2-20, P3-14 | P3-29 |
| FS-05-05 | `ImageEffectOnlyRegionCapture` removes effects for non-region kinds. | P2-20, P3-14 | P3-29 |
| FS-05-06 | Last region: first call opens overlay, second call captures the same rectangle without overlay. | P2-20, P3-14 | P3-29 |
| FS-05-07 | Custom window not found → message, no task. | P2-20, P3-14 | P3-29 |
| FS-05-08 | Transparent window: alpha reconstruction on a window over white/black; shadow inclusion. | P2-20, P3-14 | P3-29 |
| FS-05-09 | Monitor by index (menu list) and window from list (restore/activate) capture the right pixels. | P2-20, P3-14 | P3-29 |
| FS-05-10 | Overlay fine rules: 500 ms input delay; < 5 px selection falls back to the hover window; 4 px drag threshold on a hovered window; right-press cancels creation. | P2-20, P3-14 | P3-29 |
| FS-05-11 | `ActiveMonitorMode` shows one overlay and confines the cursor. | P2-20, P3-14 | P3-29 |
| FS-05-12 | Arrow keys: OS cursor moves 1/10 px where `cursor.warp` exists, else the virtual crosshair moves. | P2-20, P3-14 | P3-29 |
| FS-05-13 | Each magnifier/crosshair/info-text/dim option renders (visual baseline of the overlay). | P2-20, P3-14 | P3-29 |
| FS-05-14 | Wayland: capture through the portal on the captured frame (single overlay), window detection hidden. | P2-20, P3-14 | P3-26 |
