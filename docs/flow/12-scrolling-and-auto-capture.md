# 12 · Scrolling capture and auto capture

Sources: `$ORIG/ShareX.ScreenCaptureLib/{ScrollingCaptureManager,ScrollingCaptureOptions,ScrollingCaptureService}.cs`,
`Presentation/ScrollingCapture/*`, `$ORIG/ShareX/TaskHelpers.cs` (`OpenScrollingCapture`),
`$ORIG/ShareX/Presentation/AutoCapture/*`.

Rebuild: `packages/core/src/services/{scrolling-capture-service,auto-capture-service}.ts`,
`packages/core/src/features/scrolling-capture/{stitch,compare,status}.ts`, `apps/desktop/src/main/scrolling-host.ts`,
`apps/desktop/src/main/adapters/input-synthesizer.ts`, wiring in `apps/desktop/src/main/{index,pipeline}.ts`.

## Sequence diagram

Scrolling capture (§1):

```mermaid
sequenceDiagram
    participant J as JobService (ScrollingCapture)
    participant S as ScrollingCaptureService
    participant H as ScrollingCaptureHost (scrolling-host)
    participant I as InputSynthesizer
    participant ST as ScrollingStitcher
    J->>S: openWindow, startStop()
    alt state is not ready (capturing)
        S->>S: stopRequested = true, state stopping
    else ready
        S->>H: pickTarget() region overlay + window under it
        alt cancelled
            S-->>J: message cancelled
        else picked
            opt showRegion
                S->>H: showBorder(rect)
            end
            Note over S: no window under the region: failed
            S->>I: activate(window), sleep StartDelay
            opt autoScrollTop
                S->>I: scrollToTop(window), sleep ScrollDelay
            end
            loop until stop requested
                S->>H: grab(rect) without cursor
                S->>ST: isEnd(frame)
                Note over S,ST: identical to previous frame: bottom reached, break
                S->>ST: add(frame) stitch by row overlap
                Note over S,ST: no overlap found: break
                S->>I: scroll(window, ScrollMethod, ScrollAmount)
                S->>S: sleep rest of ScrollDelay
            end
            S->>H: showBorder(undefined)
            S-->>J: message successful / partial / failed
            opt AutoUpload and a result
                S->>H: runImageTask(result)
            end
        end
    end
```

Auto capture (§2):

```mermaid
sequenceDiagram
    participant J as JobService (StartAutoCapture / StopAutoCapture)
    participant A as AutoCaptureService
    participant T as Task list (busy)
    participant C as CaptureService
    J->>A: start()
    opt AutoCaptureMinimizeToTray
        A->>A: minimize main window
    end
    loop alive
        A->>A: wait delay (first 1 s), publish status every 100 ms
        alt AutoCaptureWaitUpload and tasks busy
            A->>T: busy()
            A->>A: delay = 1 s, next round
        else
            A->>A: AfterCaptureJob without AnnotateImage
            A->>C: capture(fullscreen or custom-region, settings)
            Note over C: flow 06 image task
            A->>A: count++, delay = RepeatTime x 1000 ms
        end
    end
    J->>A: stop()
    A->>A: restore main window
```

## 1. Scrolling capture

Trigger: `ScrollingCapture` job or menu → `ScrollingCaptureWindowIntegration.StartStopAsync(options, onImage, onDone)`
(calling it while capturing stops the capture).

1. **Select:** region overlay (default options) returns a rectangle **and the window under it**; no window → abort.
2. **Start** (`StartCapture`):
   1. Show a region border window when `ShowRegion`.
   2. Activate the window; wait `StartDelay` ms (default 300).
   3. `AutoScrollTop` → send Home + `WM_VSCROLL SB_TOP`; wait `ScrollDelay`.
   4. Loop until stop requested:
      1. Capture the rectangle (no cursor).
      2. If identical to the previous frame → **end** (bottom reached).
      3. Scroll by `ScrollMethod`: mouse wheel (−120 × `ScrollAmount`), Down arrow × amount, Page Down, or
         `WM_VSCROLL SB_LINEDOWN` × amount.
      4. **Stitch** the new frame onto the result (`CombineImages`: compare rows to find the best vertical overlap,
         tracking best match count/index and the ignore-bottom offset when `AutoIgnoreBottomEdge` handles sticky
         footers); no match → end.
         **Deviation (order):** the rebuild stitches the captured frame (`stitcher.add`) *before* it scrolls, i.e. steps 4 then 3
         per round (`ScrollingCaptureService.capture`); each frame is still stitched once, but a stitch failure or identical-frame end
         now happens before the extra scroll.
      5. Wait the remainder of `ScrollDelay` (counted from the start of the round).
      Any error from the helpers (activate, scroll, grab) ends the loop; the result is **partially successful** when frames were
      stitched, otherwise failed (`crashed` handling in `capture`). A stitch that produced nothing is always Failed.
   5. Close the border; status Successful / PartiallySuccessful / Failed.
   **Deviation (platform):** the scroll methods go through `InputSynthesizer` (`apps/desktop/src/main/adapters/input-synthesizer.ts`):
   mouse wheel, Down arrow and Page Down are sent through the native helper; `WM_VSCROLL` (scroll message) is Windows-only and
   falls back to the wheel on macOS; "scroll to top" sends Home plus a long wheel-up. The target window is the one containing the
   middle of the region (`windowUnder`, `scrolling-host.ts`), not the window under the cursor.
3. **Result:** the window shows the stitched preview and status; `AutoUpload` → `RunImageTask(result)` immediately,
   otherwise the window offers **Upload** (`RunImageTask`, i.e. the full after-capture pipeline) and **Copy** (image to
   clipboard); also Capture (start/stop), Options (edit the options inline), Help; action-completed sound (played in the rebuild whenever a
   result exists, not only on success). `ScrollingCaptureService.upload()/copy()` return false when there is no result yet.

Options: `StartDelay`, `AutoScrollTop`, `ScrollDelay`, `ScrollMethod`, `ScrollAmount`, `AutoIgnoreBottomEdge`,
`AutoUpload`, `ShowRegion`.

## 2. Auto capture

Window (`AutoCapture` job) with region (custom rectangle or fullscreen when empty, chosen with the region overlay),
repeat time (s), minimize to tray, wait for uploads; Start/Stop button; status with countdown and count.

1. Start: timer first fires after 1 s; delay = `AutoCaptureRepeatTime` × 1000 ms; `AutoCaptureWaitUpload` read;
   minimize to tray when `AutoCaptureMinimizeToTray`. Rebuild (`AutoCaptureService.start`): a second `start` while running returns
   false; `AutoCaptureWaitUpload` and `AutoCaptureRepeatTime` are re-read from the settings on **every tick** (so edits apply
   to a running capture); the delay is at least 100 ms; `configure` clamps the repeat time to 1–86400 s; `stop` restores the main window.
   The status (count, seconds left, percent) is published every 100 ms.
2. Each tick: if waiting for uploads and the task manager is busy (any task `InQueue`, `Preparing`, `Working` or `Stopping`,
   `apps/desktop/src/main/pipeline.ts`) → retry in 1 s; else capture and set the next
   interval to the delay.
3. Capture: rectangle `AutoCaptureRegion` (fullscreen if empty) with the screenshot engine; **remove `AnnotateImage`**
   from the run; `RunImageTask` (flow 06). Rebuild: `CaptureService.capture("custom-region" | "fullscreen", settings)` with the
   `AutoCaptureRegion` injected as `CaptureCustomRegion`; the region is chosen with the overlay by `selectRegion()`
   (`capture.regionShot`, no image task).
4. `StartAutoCapture` / `StopAutoCapture` jobs start/stop without needing the window visible.

## Test scenarios

Every scenario needs **both** a unit/service test (core, with fakes and fixtures) **and** a desktop E2E test
(Playwright-Electron on the built app), each tagged with the scenario ID (`[FS-…]` in the test name); see
[`../testing/README.md`](../testing/README.md) §7. The card columns name who writes them.

| ID | Scenario | Unit / service tests | Desktop E2E |
|---|---|---|---|
| FS-12-01 | Scrolling: each scroll method; end on identical frames; sticky-footer page stitched correctly; AutoUpload on/off; start/stop toggle. | P2-19, P6-08, P6-09 | P6-15 |
| FS-12-02 | Auto capture: interval timing with a fake clock; wait-for-uploads; annotate removed; region empty → fullscreen. | P2-19, P6-08, P6-09 | P6-15 |
| FS-12-03 | Auto capture: first tick after 1 s; busy (uploads pending) → retry after 1 s; minimize option. | P2-19, P6-08, P6-09 | P6-15 |
| FS-12-04 | Scrolling options: each of the 8 options (start delay, auto scroll top, scroll delay, method, amount, ignore bottom edge, auto upload, show region) changes the run. | P2-19, P6-08, P6-09 | P6-15 |
| FS-12-05 | Scrolling capture window (S-CAP-03) and region window (S-CAP-04) controls (E2E); auto capture window (S-CAP-05) controls (E2E). | P2-19, P6-08, P6-09 | P6-15 |
