# RS9 · can the UI stack leave the process? (spike G0, card B0 of plan v6)

- **Card:** B0 (row E-06) · **Date:** 2026-12-18 · **Machine:** Apple M1, macOS 27.3, Rust 1.100.0, displays 2560×1440 + 1080×1920 (both on); egui, eframe, egui-wgpu, egui-winit 0.37.0, wgpu 30.0.2, winit 0.30.13, tray-icon 0.27, global-hotkey 0.10 (the versions of `Cargo.lock`); release profile of the app (`lto = "thin"`, `codegen-units = 1`, `strip`).
- **Code:** `spikes/g0-ui-lifecycle/` (own Cargo workspace, outside the main build). Real font set of the app (`sx_ui_kit::fonts::definitions_for_app()`, embedded faces plus the system font as mapped in L6), a tray icon with "Open window" / "Quit", one global hotkey, and per Up a window with a heading, text and one 1920×1080 texture.
- **Run:** `cargo build --release --offline` in the spike folder with `CARGO_TARGET_DIR=$HOME/sharex-v6-target-g0`, then `g0-ui-lifecycle --variant <own-loop|eframe-return|device-kept|eframe-hide|leak> --cycles 50 --out <file>.json`. Footprint is read in-process with `proc_pid_rusage` (the `phys_footprint` of `footprint -p`); cross-check on V1 at +10 s: `footprint -p` printed `phys_footprint: 14 MB`, the spike read 13.6 MB. Raw JSON (same keys as `cargo xtask resource`), the traces and the latency batches are in `docs/plan/v6/handoffs/B0/`.
- **Scenario (the card's):** start → +30 s idle (S0) → open, draw 5 s → close → +5 s, +30 s, +90 s → 50 cycles of open 5 s / close 5 s → footprint after cycle 2, 10, 50. One run of each variant (about 10.5 min), the windows opened on the owner's displays.

## The five variants

| Variant | What Down does |
|---|---|
| **V1 own loop** (`own-loop`) | winit `EventLoop` + `egui-winit` + `egui_wgpu::winit::Painter`; Down drops the `Painter` (with its wgpu instance, adapter, device, queue and surface), the `egui::Context`, the egui-winit state and the window |
| **V2 eframe return** (`eframe-return`) | `eframe::run_native` once per Up (`run_and_return`, default `true`), closed by `ViewportCommand::Close`; the tray is installed on the main thread before any run and the main thread waits between runs |
| **V3 device kept** (`device-kept`) | V1, but the `wgpu` instance, adapter, device and queue of the first Up are kept in a `WgpuSetupExisting` and given to every later `Painter` |
| **V4 eframe hide** (`eframe-hide`) | today's design: one hidden eframe window made at start (tray installed inside the running loop), Down is `ViewportCommand::Visible(false)` |
| **V0 leak control** (`leak`) | V1 with the `Painter` never dropped (`std::mem::forget`), the window only hidden |

## Measured values

### Measured values (one run of 50 cycles per variant)

| Measure | V1 own loop | V2 eframe return | V3 device kept | V4 eframe hide | V0 leak control |
|---|---|---|---|---|---|
| S0: footprint +30 s after start, no window yet (MB) | 13.6 | 11.8 | 13.6 | 63.6 | 13.7 |
| start → tray ready (ms) | 126 | 162 | 177 | 383 | 153 |
| threads at S0 | 4 | 5 | 4 | 6 | 5 |
| first Up (cold) → first frame (ms) | 33 | 74 | 35 | 2 | 30 |
| footprint at the end of the first Up, 5 s (MB) | 57.5 | 68.1 | 59.7 | 70.1 | 57.3 |
| first Down (ms) | 4.7 | 58.1 | 13.1 | 0.2 | 0.8 |
| footprint Down +5 s (MB) | 45.7 | 51.2 | 57.7 | 66.4 | 57.4 |
| footprint Down +30 s (MB) | 45.2 | 51.1 | 49.5 | 66.3 | 57.3 |
| footprint Down +90 s (MB) | 45.2 | 43.1 | 49.5 | 50.3 | 41.1 |
| threads Down +90 s | 6 | 6 | 6 | 7 | 6 |
| Down wake-ups per second (+30 s … +90 s) | 0.00 | 0.02 | 0.02 | 0.00 | 0.00 |
| Down CPU, ms per minute | 1.1 | 2.4 | 1.0 | 4.2 | 1.4 |
| footprint after cycle 2 (MB) | 45.3 | 51.4 | 58.2 | 50.3 | 83.2 |
| footprint after cycle 10 (MB) | 45.0 | 53.4 | 57.9 | 50.5 | 187.9 |
| footprint after cycle 50 (MB) | 46.3 | 54.7 | 59.5 | 50.5 | 715.2 |
| drift: cycle 50 − cycle 2 (MB) | 1.0 | 3.3 | 1.4 | 0.2 | 632.0 |
| Down → first frame, p50 of cycles 1–10 (ms) | 14 | 25 | 16 | 127 | 19 |
| Down → first frame, p50 of all 50 cycles (ms) | 22 | 36 | 28 | 122 | 16 |
| Down time p50 (ms) | 5.2 | 28.8 | 4.0 | 0.2 | 0.8 |
| CPU time per cycle (ms) | 61 | 95 | 65 | 40 | 48 |

Notes on single numbers: V4's cold first Up reads 2 ms because the first frame of the hidden window is drawn before the window is shown; its cycle figures (about 127 ms) are the ones to use. "Down → first frame" is the time from the Up request to the end of the first painted frame (V4: the second frame after the show command, an over-estimate by one frame). The 50-cycle drift and the +5/+30/+90 s readings are single runs; the latency lines below are repeated.

## Gate G0

### V1 (own loop), the design

| Line | Limit | Measured | Verdict |
|---|---|---|---|
| S0, tray idle before any window | ≤ 28 MB | 13.63 MB | **PASS** |
| start → tray ready | ≤ 150 ms | **p50 of 17 runs 151.0 ms** (min 132.8, max 182.5); p50 of the first 10 runs 145.0 ms | **FAIL by 1 ms** (see below) |
| drift over 50 cycles | ≤ 2 MB | +0.95 MB (45.3 → 46.3) | **PASS** |
| Down → first frame, p50 of 10 | ≤ 150 ms | 14.5 ms (p50 of cycles 1–10); batch of 17 runs: 16.6 ms | **PASS** |
| Down wake-ups | ≤ 1 per s | 0.00 per s (+30 … +90 s) | **PASS** |

**The start line.** The first 10 runs gave a median of 145.0 ms, within 10 % of the limit, so the borderline rule of plan §1.2 applied: seven more runs, 17 in all, median **151.0 ms**, over the limit, and the limit does not move, so the line is a FAIL by 1 ms. Disclosed beside it, not instead of it: an independent later batch of 10 runs gave a median of 128.9 ms (min 122.6, max 219.0) and all 28 runs together give 146.2 ms; 12 of the 28 runs were over 150 ms. The spike cannot tell 145 from 151: the measurement moves by more than the margin from batch to batch. Where the time goes (batch of 10, split by an extra timestamp): **about 102 ms from process start until winit calls `resumed`** (before any application code runs) and **about 25 ms for the tray icon, the menu and the hotkey** after it. The same start code runs in V0, V2 (partly), V3 and V4, so their start figures (126–177 ms, V4 383 ms because it builds the eframe window first) show the same spread, not a difference of design.

### V3 (device kept)

| Line | Limit | Measured | Verdict |
|---|---|---|---|
| S0 | ≤ 28 MB | 13.64 MB | PASS |
| start → tray ready | ≤ 150 ms | 177.3 ms in its one run; same start code as V1 (distribution above) | FAIL in its run, not repeated |
| drift over 50 cycles | ≤ 2 MB | +1.36 MB | PASS |
| Down → first frame, p50 of 10 | ≤ 150 ms | 15.7 ms | PASS |
| Down wake-ups | ≤ 1 per s | 0.02 per s | PASS |

The rule for V3 reads "S0 ≤ 35 MB". The literal S0 (before the first Up, 13.6 MB) trivially passes; the device stays resident after the first Up, so the fair reading is the steady Down state: **49.5 MB at Down +90 s, over 35 MB → FAIL** (V1 keeps 45.2 MB, so keeping the device keeps more, not less, in this measurement).

### The decision the card's rules give

- V1: four of five lines PASS, one (start → tray ready) is a FAIL by 1 ms on a measurement that moves by 20 ms between batches. By the text "all must hold for V1" V1 does not pass.
- V1 does not fail on memory, so the second rule ("V1 fails on memory but V3 passes with S0 ≤ 35 MB") does not apply; V3 does not pass either way.
- Read literally, the third rule ("both fail → stop track B, report tray idle ≈ 40 MB, ask for design C") is where the text lands. That is the owner's decision at **STOP-6 (E-37)**, with D7; this report does not take it. What the owner needs to know: every memory, drift, latency and wake-up line passes with large margin (S0 13.6 against 28 MB, drift 0.95 against 2 MB, Down → first frame 14.5 against 150 ms, 0.00 wake-ups), and the one failing line is a 1 ms miss on the start of any macOS process that is about 100 ms of event-loop start before application code.

## What stays after Down (not a G0 line)

### What stays after Down (not a G0 line; the plan's gate T1c says after a session ≤ S0 + 3 MB)

| Variant | S0 (MB) | Down +90 s (MB) | Down +90 s − S0 (MB) |
|---|---|---|---|
| V1 own loop | 13.6 | 45.2 | +31.6 |
| V2 eframe return | 11.8 | 43.1 | +31.2 |
| V3 device kept | 13.6 | 49.5 | +35.9 |
| V4 eframe hide | 63.6 | 50.3 | -13.3 |
| V0 leak control | 13.7 | 41.1 | +27.4 |

After Down the process still holds about **31 MB more than at S0** in every variant, and that figure is stable (no drift). The plan's gate T1c (after a session ≤ S0 + 3 MB) would not hold with these numbers. `vmmap -summary` after Down +90 s (V1) shows where: a **7.7 MB `Malloc Large` block (the system UI font file, read whole by `get_system_ui_font` into a static `OnceLock` that is never dropped, `crates/ui-kit/src/fonts.rs:146`)**, about **15.9 MB `Malloc Large (empty)` that is freed but still resident** (the allocator keeps it; the 1920×1080 texture upload buffers are 8.3 MB each) and about 10.8 MB resident in `Malloc Small`. None of this is graphics memory (IOSurface 48 KB, IOAccelerator under 1 MB after Down). The spike did not test returning the allocator's memory (`malloc_zone_pressure_relief`); the plan has no card for it, so whether the 31 MB can be given back is open and bears directly on T1c.

## Leak control (V0)

### Leak control (V0): the measurement must see a leak

| Reading | V0 leak (MB) | V1 own loop (MB) | V0 − V1 (MB) |
|---|---|---|---|
| Down +5 s | 57.4 | 45.7 | +11.7 |
| Down +30 s | 57.3 | 45.2 | +12.0 |
| Down +90 s | 41.1 | 45.2 | -4.1 |
| after cycle 2 | 83.2 | 45.3 | +37.9 |
| after cycle 10 | 187.9 | 45.0 | +143.0 |
| after cycle 50 | 715.2 | 46.3 | +668.9 |

- the leak stays up after the first Down (+5 s and +30 s: +11.7 and +12.0 MB) and piles up over the cycles (+668.9 MB after cycle 50), so **the measurement can see a leak**
- observation: at Down +90 s the leaked first window is at 41.1 MB, below V1's 45.2 MB: macOS gives back what a hidden, unused window holds after about a minute, so a single Down read at +90 s can hide a leak that the 50 cycles show clearly.

## Findings about the other variants

1. **V2: a second winit event loop can be created in one macOS process, and a tray installed on the main thread before any event loop works.** 50 `run_native` calls ran with no error note, with the tray created first. The cost: Down takes 28.8 ms (p50) against 5.2 ms for V1, Down → first frame 25 ms, and a drift of +3.3 MB over 50 cycles (over the 2 MB line). Whether the tray menu can be *clicked* while no eframe run exists was not tested (the spike pumps the main run loop at most every 1.5 s, which an operator would feel); nobody clicked the menu during the runs.
2. **V4 (today's design) is not a lighter or faster Down:** S0 63.6 MB with the hidden window, 50.3 MB at Down +90 s, 127 ms to show the window again. The same texture and fonts hold in all variants, so the difference with V1 (13.6 MB at S0, 14 ms) is the eframe window and its wgpu stack living from the start.
3. **A first V4 run stalled and is not explained.** It was started at 08:16:05, showed 0 % CPU, one hidden window and no JSON after 14 minutes, and was stopped by pid at 08:30:10 (the `exit=0` in `g0-runs.log` is the exit status of the `wait`, not of the run). A second, complete V4 run with a progress trace (`eframe-hide.trace.log`, about 10 s per cycle) did not stall, and a shortened V4 run with a 30 s hidden period did not stall either. Cause not found; if the cause is "a long-hidden eframe window stops answering `Visible(true)`" it matters for today's wake path, but nothing in these runs shows it.
4. **Footprint after the first Down is not a sure leak detector:** see the leak control (the leaked window fell back from 57 to 41 MB at +90 s).

## Deviations and what is not verified

- One full run per variant. The G0 latency lines were repeated (17 runs, plus 10 in an independent batch); the memory and drift lines are single runs.
- The spike binary was rebuilt twice while the runs were going on, only to add a progress trace (`G0_TRACE`) and one timestamp (`start_to_loop_ms`); the timing and measuring code did not change. The first four full runs were made before these two additions; the second V4 run used the trace build; the latency batches 1 and 2 used the build before and after the timestamp. The JSON field `commit` says `48df4d2a` (the branch head at the runs); the spike source was committed afterwards.
- The idle-timer behaviour of an open window is not honoured by the spike (a finite `repaint_delay` is ignored), so nothing here says how much CPU an open window uses; only the Down state and the transitions are measured.
- Display count: both displays were on. The windows (800×640 logical) opened on the owner's main display; no key or mouse input was injected.
- Disk: free space on the data volume was 38 GiB during the runs, under the 40 GiB of STOP-0 (other builds on the volume were growing); the runs write under 1 MB.
- V4's first Up and the S0 reading of V3 are noted in their rows; the spike runs one process per variant, so the tray icon of one run never coexisted with another.
