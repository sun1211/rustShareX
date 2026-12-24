# 0024 · The UI stack exists only while a window is wanted

- **Status:** Accepted. The own loop is the only frame loop since 2026-12-24 (decision D-18, card I7-03); eframe is removed
- **Date:** 2026-12-23
- **Card:** plan v7 K7-08, K7-09, U7-01…U7-06, I7-01…I7-03 (`docs/plan/v7/PLAN_v7_remaining_resource_targets.md`; v6 design B)
- **Deciders:** owner (+ agent)

## Context

A tray app spends almost all of its life with no window open, but the eframe frame loop keeps its root window, the GPU
surface, the wgpu device and the egui context for the whole life of the process. The release build with the own host but the
stack always up (K7-08) held 40.5 MB (physical footprint, empty `HOME`, tray, 12 s after the start, 11 OS windows) against a hard
gate of 41.94 MB, a card target of 40 MB and a goal of 30 MB.

## Options

| Option | Pros | Cons |
|---|---|---|
| A. Keep eframe; trim what it holds (textures, caches, parked windows) | No new host | The root window, the device and the context stay: the K7-02 sweep found nothing left to trim |
| B. Own frame loop (`crates/ui-host`, a copy of eframe 0.37 with `plan::Plan`): the UI stack is built when a window is wanted and dropped after it | The tray-only app holds no window, surface, device or context | A host to maintain; parity with eframe has to be shown |
| C. A second process for the UI | Memory of the UI is separate | Two processes, IPC, a second launch path for every window |

## Decision

B. It was built behind the cargo feature `host-own` and is now the only loop. The stack has four states, reported by the control method `ui.state`:
`down` (no window, no GPU, no egui context; the tray-only app), `warming` (being built because a window is wanted), `up`
(built and a window is wanted) and `linger` (the last window closed; the stack stays for 60 s, `SHAREX_UI_LINGER_MS` shortens it
in tests). The pure machine is `vendor/ui-host-native/src/lifecycle.rs` (`step`), the shell asks `Shell::other_window_wanted`
and the app `windows_wanted`; a window that is open, the overlay, a recording bar and a scrolling window all count as wanted.

Rules the decision brings:

1. **Work never waits for the UI.** A capture, a recording and an upload run on their own threads. A capture that finishes
   while the stack is Down is saved and has its history row; its toast brings the stack Up (`flows_from_down`).
2. **Nothing may hold the context.** The control channel, the wakers and the e2e hooks keep a `UiWaker`, never an
   `egui::Context` clone (`cargo xtask resource-rules`, `no-stored-context`); the gauge `live_contexts` is 0 in Down.
3. **A window's content may be built per Up** (`WindowRegistry::register_lazy`) only when it keeps nothing the next one needs;
   a content that answers `wants_open` from the store (history, settings, tool windows) stays eager until its wish moves into
   `ShellCore`.
4. A toast window is created when its toast opens and destroyed when it closes. The dialog window stays parked: un-parking it broke
   Quit on the error window (U7-05).
5. `ui.*` control methods answer `ui_down` while the stack is Down, except `ui.state`.

## Consequences

Measured on release builds of the own loop (empty `HOME`, loaded machine, `docs/plan/v6/rev7/REPORT.md`, K7-09 and U7-04), the build
of K7-08 (stack always up) against the build of K7-09 (lifecycle); the eframe default build is measured again in C7-01:

| Metric | K7-08 build, stack always up | K7-09 build, lifecycle |
|---|---|---|
| Tray footprint 12 s after the start | 40.5 to 40.7 MB | 25.9 to 26.2 MB (no window) |
| Wake of the main window | 24 to 38 ms (the window exists) | 75 to 110 ms (from Down) |
| Hotkey → overlay, one display | 42 to 52 ms | 81 to 98 ms (from Down, no pre-warm) |
| Start → tray ready (T3a) | 192 to 299 ms | 198 to 229 ms |

What is not met: after the first window opens and closes, the footprint is 40.8 MB again (+15 MB over the start), because AppKit
menu-bar objects and about 4 MB of freed heap stay in the process although the GPU memory, the context and the windows are
gone (heap diff in the K7-09 report). The e2e case `the_footprint_after_down_returns_near_the_start` records it and is
`#[ignore]`. The lever left is the accessory activation policy while Down, a product decision that has not been tried.

The owner accepted the +15 MB and switched the default on 2026-12-24 (D-18). Visual parity with the eframe baselines was not
established before the switch.
