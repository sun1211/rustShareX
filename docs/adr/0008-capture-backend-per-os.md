# 0008 · Capture backend per OS

- **Status:** Accepted for macOS; Windows and Linux still Proposed (no evidence)
- **Date:** 2026-11-27
- **Card:** R0-10
- **Deciders:** owner (+ copilot-cli)

## Context

Region/fullscreen capture needs a per-OS screen grab behind a `crates/platform` trait (architect SD4). Spike RS1
measured the macOS options on a real two-display Mac (`docs/reseach/spikes-rust/RS1-overlays.md`).

## Options

| Option | Pros | Cons |
|---|---|---|
| A. `CGDisplayCreateImage` (via `xcap`/core-graphics) | 23-34 ms, pixel exact | Deprecated API |
| B. ScreenCaptureKit | Apple's supported path | 120 ms, colour conversion, Swift rpath, permission |
| C. `screencapture` CLI | Simple | 260-557 ms |

## Decision

macOS: A as the primary back-end behind the platform trait, B kept as the fallback if A is removed. Windows
(DXGI/GDI) and Linux (X11 XShm, Wayland portal) are not measured and stay proposed until RS1 is run there.

## Consequences

The capture-latency budget (150 ms) holds with A (grab ~75 ms for both displays). Watch: Apple removing A; add a
fixture comparing A and B pixels in R3.
