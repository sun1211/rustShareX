# Spike S1 — macOS capture and overlay windows (P0-14, DR-44 / MAC-36)

Measured on this Mac: macOS 27.2 (26B123), Apple M1 (arm64), Electron 33.4.11. Two displays, both 1× (not Retina):
DELL U2520D 2560×1440 main display at (0,0), and DELL P2319H 1080×1920 portrait display (rotated 90°) at (-1080,-284). Neither display has a notch.
The probes were throw-away Electron scripts plus the built app driven by Playwright with `--e2e` and **no** fake capture.

## Results

| Question | Result |
|---|---|
| Permission | Screen Recording and Accessibility were granted, but **inherited from the terminal** (TCC responsible process). The first-run prompt of a packaged ShareX.app was not tested, because `tccutil reset` would revoke the user's grants. |
| Capture each display at native size (`desktopCapturer`) | Main display: 492 ms cold, then about 291 ms per grab. Portrait display: about 286 ms. Sizes were exact and no frame was black. |
| Pixel exactness against `screencapture -x -D n` | Portrait display: 100 % identical. Main display: 82.13 % identical (mean channel difference 4.87), because its content was changing. |
| Crop exactness | `nativeImage.crop` was byte-equal to a manual slice on both displays. |
| Pre-created overlay: show → painted (double rAF), both displays | 71.8 / 42.3 / 47.7 / 39.5 / 34.6 ms |
| Hotkey → first paint (F13 posted with CGEvent through the helper) | Hotkey to callback: 107 ms the first time, then 0.7–5.7 ms. Hotkey to painted: **151 ms** the first time, then **37–44 ms**. Meets the 150 ms target once warm. |
| Negative coordinates (portrait display) | Overlay bounds exact. Recording a region at X −900 worked: argv `-i 2:none … crop=600:800:180:384`. |
| Spaces / full-screen apps | `isVisibleOnAllWorkspaces` is true, and overlays sit at CG layer 1000. Over a full-screen BrowserWindow (its own Space), the overlay showed on top: checked by pixels in both `screencapture` and `desktopCapturer`. The app stayed full screen, show → paint took 150 ms, and the overlay covers the menu bar. Switching between ordinary Spaces cannot be automated (no public API), so it needs a **human check**. |
| Built app, real displays | PrintScreen gave 3640×1920 (the virtual bounding box) in 1747 ms including the save. ActiveMonitor gave 2560×1440 in 657 ms. RectangleRegion took **765 ms** from job to both overlays visible. |
| HiDPI / mixed DPI / notch | **Not testable here**: both displays are 1×, and there is no notch display. |

## Findings (not fixed here: app source is out of scope)

1. **Overlay is offset by the menu bar (bug).** A frameless overlay with the default `roundedCorners` on the menu-bar display gets frame y=−28, height 1468, in both CG and `getBounds`. The region canvas (2560×1440) is stretched over 1468 px, so the frozen frame is shifted and stretched vertically, and the menu-bar rows cannot be selected. The recorder shows the same problem: an overlay drag produced fractional crops such as `crop=640:352:400:392.37` (400 × 1440/1468). With `roundedCorners: false`, the bounds are exactly 0,0,2560,1440. Fix: add `roundedCorners: false` in `apps/desktop/src/main/overlays/overlay-window.ts`. **Fix applied:** overlay, inspect-picker and frozen-tool windows set `roundedCorners: false`; the offset could not be reproduced afterwards in an isolated probe, so a re-check on the menu-bar display is still worth doing.
2. **Overlay open is slow (765 ms > 150 ms).** `screen-capturer.ts` calls `getSources` once per distinct display size, one after another (2 × ~290 ms). Fix: grab the displays in parallel, or show the pre-created overlays first and paint the frozen frame when it arrives. **Fixed:** `screen-capturer.ts` now grabs the size groups in parallel (`Promise.all`), with a unit test.
3. **Escape needs two presses** on a page that does not have focus.
4. `scaleDipRect` multiplies the origin by the scale factor. This is a risk on mixed DPI and is untested here (see the HiDPI row).

## Untested — needs a human on suitable hardware
Retina / mixed DPI, a notch display, Spaces switching, and the first-run permission prompt of the signed app.
