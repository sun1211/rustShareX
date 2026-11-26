# RS1 · egui multi-viewport overlays and capture latency (card R0-10)

- **Card:** R0-10 · **ADRs:** 0004 (UI), 0008 (capture backend)
- **Date:** 2026-11-27 · **Machine:** Apple-silicon arm64, macOS 27.2.1, Rust 1.100.0, eframe/egui 0.37 (wgpu), real
  logged-in console. Two displays: 2560x1440 (main, scale 1.0) and 1080x1920 portrait at (-1080,-284), scale 1.0.
- **Code:** `spikes/rs1-overlays/` (own workspace, outside `cargo xtask ci`): `rs1_grab` (back-end benchmark),
  `rs1_overlays` (overlay app + driver), `rs1_lib` (grab + crop maths, 4 unit tests, pass).
- **Run:** `cd spikes/rs1-overlays && cargo build --release && ../target/release/rs1_grab 10 out`;
  `RS1_PARK=1 ../target/release/rs1_overlays 8 out --esc` and inject Escape with `rs3_inject key 53`
  (without `RS1_PARK` = hide/show mode).

## Capture back-ends (macOS, per display, 10 runs)

| Back-end | 2560x1440 median | 1080x1920 median | Notes |
|---|---|---|---|
| `CGDisplayCreateImage` | 34 ms (min 32) | 23 ms | Fastest, exact; deprecated by Apple but works on macOS 27 |
| `xcap 0.9` | 32 ms | 30 ms | Works; same pixels as CGDisplay (diffs only in live content: <0.2 % px) |
| ScreenCaptureKit (`screencapturekit` 12) | 122 ms (first 231) | 120 ms | Slowest; needs the Swift runtime rpath (`/usr/lib/swift`) and Screen Recording permission; pixels differ in colour (mean abs delta 1-9 per channel: colour-space conversion) |
| `screencapture -x` CLI | 260-557 ms | n/a | Baseline only; main display |

## Overlays

Design: one transparent, borderless, always-on-top, no-shadow deferred viewport per display, sized to the display
rect; the grabbed RGBA is uploaded with `NEAREST` and drawn uv 0..1 over the viewport; a magenta 8x8 marker is
observed from outside (1x1 `CGDisplay` capture polling) to time "visible on screen".

| Mode | Press to first overlay frame (in egui) | Press to visible on screen (observed) |
|---|---|---|
| Hide/show (`Visible(false/true)`), cold | 148 ms the very first time, then ~1.1-1.2 s (a hidden window redraws only after ~1 s) | ~1.15-1.25 s: **fails the 150 ms budget** |
| **Park** (`RS1_PARK=1`: always visible, transparent, click-through; show = passthrough off + draw), cold: grab + upload + show | median 90 ms (max 96) | **median 146 ms, max 157 ms** (grab 75 ms of it, upload call 5-14 ms) |
| Park, warm (textures resident) | 0.9 ms | **median 52 ms (max 74)** |

Gotchas found: the root viewport must also run a pass (`ctx.request_repaint()`), otherwise undeclared overlay
viewports are dropped; a hidden window does not redraw on its own, so keep `request_repaint_of` until the first frame.

## Correctness

| Check | Result |
|---|---|
| Pixel exactness, egui render of the overlay vs the grab (1:1, NEAREST, marker excluded) | **0 px differ** on both displays |
| Composited screen vs the grab | display 1: 0 px differ below the menu strip; display 0: 29k of 3.7M px differ (max delta 110) in live content on the desktop, unexplained, not a geometry error |
| Overlay frame vs display bounds | outer rect equals the display rect on both displays (`(0,0) 2560x1440`, `(-1080,-284) 1080x1920`), ppp 1.0 |
| Crop of (100.5, 120.25, 333.75, 257.5) pt | maps to (100,120,335,258) px (outward rounding); 0 px differ between grab and composited screen (park mode) |
| Menu bar | not covered by an always-on-top window (the strip stays OS-drawn) |
| Escape | received by the focused overlay in both modes (4 s / 2.8 s after trigger in the script) with real CGEvent injection |
| Focus | overlay 0 focused, overlay 1 not focused: key input only reaches one overlay; the controller must forward Esc |

## Decision

1. **egui/eframe multi-viewport stays (ADR 0004 accepted) with a change: overlays are pre-created and parked
   (transparent, click-through), not hidden.** Hide/show costs ~1 s on macOS.
2. **Capture backend macOS: `CGDisplayCreateImage` through `xcap`-class code; SCK only as the permission-aware fallback**
   (ADR 0008 accepted for macOS only).
3. Budget: the warm path (52 ms) is comfortable; the cold path (146 ms median, 157 ms max) is at the limit: the plan
   is to start grabbing in the hotkey handler and show overlays at once with the grab arriving into already-visible
   parked windows (R3 card).

## NOT VERIFIED

| Item | Command / reason |
|---|---|
| Windows (DXGI/WGC/GDI, DPI 100/150/200 %, mixed DPI) | `cargo run --release --bin rs1_grab` on Windows (the CGDisplay paths are `cfg(macos)`; DXGI/GDI back-ends are not written) |
| Linux X11 (XShm) / Wayland portal | needs those sessions (`xvfb-run -a` cannot show overlays) |
| macOS Retina / mixed DPI | this Mac has two scale-1.0 displays only; crop maths is unit-tested for scale 2 |
| Parking cost on Windows/Linux (compositor transparency, click-through) | run `RS1_PARK=1 rs1_overlays` there |
