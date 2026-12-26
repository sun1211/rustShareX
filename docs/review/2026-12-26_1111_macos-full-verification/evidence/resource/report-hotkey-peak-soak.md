# Resource measurements

| What | Measured | Limit | Goal | Result |
|---|---|---|---|---|
| physical footprint, tray idle (idle-real), +30 s to +5 min (T1a) | not measured | 40 MB | 30 MB | - |
| footprint at +5 s (idle-real) (T1b) | not measured | 60 MB | 40 MB | - |
| footprint growth after the session (soak, release build) (T1c) | 59.63 MB | 3 MB | 1 MB | FAIL |
| footprint with the main window open, 90 s after the start (1x display) (T1d) | not measured | 55 MB | 45 MB | - |
| growth over 50 window open/close cycles (design B) (T1e) | not measured | 2 MB | 0 MB | - |
| CPU share over the 5 minute window (idle-real) (T2a) | not measured | 0.05 % | 0.01 % | - |
| interrupt wake-ups per second (idle-real, real launch) (T2b) | not measured | 1 /s | 0.2 /s | - |
| egui frames in 5 s with the window open and no input (T2c) | not measured | 0 frames | 0 frames | - |
| threads at idle (idle-real) (T2d) | not measured | 12 threads | 9 threads | - |
| start to tray ready, p50 (T3a) | not measured | 200 ms | 120 ms | - |
| start to the first frame of the main window (T3b) | not measured | 300 ms | 200 ms | - |
| idle to active, UI down (second launch to first frame) (T3c) | not measured | 200 ms | 150 ms | - |
| idle to active, UI up (linger) (T3d) | not measured | 100 ms | 50 ms | - |
| hotkey to overlay visible (real hotkey) (T3e) | 88.30 ms | 150 ms | 100 ms | ok |
| CPU time from the start to +5 s (T3f) | not measured | 0.3 s | 0.15 s | - |
| stripped binary (T4a) | not measured | 38 MB | 30 MB | - |
| binary, gzip -9 (T4b-gzip) | not measured | 17 MB | 14 MB | - |
| binary, xz -9e (T4b-xz) | not measured | 11 MB | 9 MB | - |
| .app on disk (du -sk) (T4c) | not measured | - | - | - |
| no size regression against the last accepted build (T4d) | not measured | 42.538 MB | - | - |

Medians. FAIL is above the limit, warn above the goal.

## hotkey-real

commit `e05ab748`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3e | 86.50 | 88.30 | 223.80 | 223.80 |
| created_to_first_frame_ms | 50.00 | 76.70 | 212.40 | 212.40 |
| done_to_window_created_ms | -62.30 | -60.60 | -21.60 | -21.60 |
| grab_ms | 64.80 | 70.00 | 71.70 | 71.70 |
| last_window_created_ms | 11.40 | 11.60 | 45.30 | 45.30 |
| pressed_to_received_ms | 0.30 | 0.30 | 0.40 | 0.40 |
| received_to_grab_started_ms | 1.50 | 1.60 | 1.70 | 1.70 |

- displays: 2; state: tray; key: Ctrl+Option+1 (region capture, key 18); 10 press(es), the metric is `T3e` (decision D-02: the gate `T3e` is the tray state with both displays on)

## peak-real

commit `e05ab748`, macOS 27.3, Apple M1, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| peak_bytes | 83706912.00 | 84968480.00 | 84968480.00 | 84968480.00 |
| peak_over_pre_mb | 55.00 | 56.14 | 56.23 | 56.23 |
| pre_press_bytes | 26002392.00 | 26035184.00 | 26100720.00 | 26100720.00 |

- release build, one real full-screen capture per run, the footprint read about four times a second for 6 s (RR-13, observational: a peak between two reads is missed)

## soak-real

commit `e05ab748`, macOS 27.3, Apple M1, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1c | 54.72 | 59.63 | 59.91 | 59.91 |
| cycles_done | 5.00 | 5.00 | 5.00 | 5.00 |
| files_saved | 35.00 | 35.00 | 35.00 | 35.00 |
| footprint_s0_after_bytes | 83412000.00 | 88622112.00 | 88867896.00 | 88867896.00 |
| footprint_s0_bytes | 26035184.00 | 26051568.00 | 26100720.00 | 26100720.00 |
| growth_mb | 54.72 | 59.63 | 59.91 | 59.91 |
| s0_after_mb | 79.55 | 84.52 | 84.75 | 84.75 |
| s0_mb | 24.83 | 24.84 | 24.89 | 24.89 |

- release build, real full-screen captures of the displays that are on, save-only seed; 35 captures and 5 wake/close cycles (RR-12). The 4K and 5760x2160 pictures of plan section 1.1 cannot be made on these displays

## Gates

```text
skip  T1a: not measured
skip  T1b: not measured
FAIL  T1c: 59.63 MB is above the hard gate 3 MB (scenario soak-real; min 54.72 / median 59.63 / max 59.91; loaded)
skip  T1d: not measured
skip  T1e: not measured
skip  T2a: not measured
skip  T2b: not measured
skip  T2c: not measured
skip  T2d: not measured
skip  T3a: not measured
skip  T3b: not measured
skip  T3c: not measured
skip  T3d: not measured
ok    T3e: 88.30 ms (scenario hotkey-real; min 86.50 / median 88.30 / max 223.80; loaded)
skip  T3f: not measured
skip  T4a: not measured
skip  T4b-gzip: not measured
skip  T4b-xz: not measured
skip  T4c: not measured
skip  T4d: not measured
```
