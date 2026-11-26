# 0004 · UI: egui/eframe multi-viewport, overlays as pre-created hidden viewports

- **Status:** Accepted (macOS evidence, spike RS1; other OSes NOT VERIFIED)
- **Date:** 2026-11-26
- **Card:** R0-02 (draft) → R0-10 (acceptance)
- **Deciders:** owner (+ copilot-cli)

## Context

The UI must draw from state without a browser (RD2, SD1). Region capture overlays must appear within 150 ms of a
hotkey on mixed-DPI, multi-monitor setups (architect §16, T8).

## Options

| Option | Pros | Cons |
|---|---|---|
| A. `egui`/`eframe` (wgpu), multi-viewport | Immediate mode fits "draw from state"; AccessKit built in | Overlay latency and text shaping must be proven |
| B. Tauri (webview) | Web UI reuse | Keeps a browser (rejected) |
| C. Slint / iced | Native widgets | Less mature multi-window and testing story |

## Decision

A, confirmed on macOS by RS1. Overlays are viewports created at start-up and **parked** (transparent, click-through)
rather than hidden: hide/show took about 1 s to redraw, parked overlays showed in 52 ms warm and 146 ms cold
(`docs/reseach/spikes-rust/RS1-overlays.md`). Windows and Linux overlay behaviour is NOT VERIFIED.

## Consequences

Nothing in L0–L3 depends on egui (checked by `cargo xtask layers`). If RS1 fails the budget, this ADR is superseded.
