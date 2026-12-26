# Resource measurements

| What | Measured | Limit | Goal | Result |
|---|---|---|---|---|
| physical footprint, tray idle (idle-real), +30 s to +5 min (T1a) | 16.58 MB | 40 MB | 30 MB | ok |
| footprint at +5 s (idle-real) (T1b) | 16.51 MB | 60 MB | 40 MB | ok |
| footprint growth after the session (soak, release build) (T1c) | 2.78 MB | 3 MB | 1 MB | warn |
| footprint with the main window open, 90 s after the start (1x display) (T1d) | 54.62 MB | 55 MB | 45 MB | warn |
| growth over 50 window open/close cycles (design B) (T1e) | not measured | 2 MB | 0 MB | - |
| CPU share over the 5 minute window (idle-real) (T2a) | 0.00 % | 0.05 % | 0.01 % | ok |
| interrupt wake-ups per second (idle-real, real launch) (T2b) | 0.00 /s | 1 /s | 0.2 /s | ok |
| egui frames in 5 s with the window open and no input (T2c) | not measured | 0 frames | 0 frames | - |
| threads at idle (idle-real) (T2d) | 11.00 threads | 12 threads | 9 threads | warn |
| start to tray ready, p50 (T3a) | 166.94 ms | 200 ms | 120 ms | warn |
| start to the first frame of the main window (T3b) | 229.82 ms | 300 ms | 200 ms | warn |
| idle to active, UI down (second launch to first frame) (T3c) | 98.95 ms | 200 ms | 150 ms | ok |
| idle to active, UI up (linger) (T3d) | not measured | 100 ms | 50 ms | - |
| hotkey to overlay visible (real hotkey) (T3e) | not measured | 150 ms | 100 ms | - |
| CPU time from the start to +5 s (T3f) | 0.14 s | 0.3 s | 0.15 s | ok |
| stripped binary (T4a) | 49.18 MB | 38 MB | 30 MB | FAIL |
| binary, gzip -9 (T4b-gzip) | 23.25 MB | 17 MB | 14 MB | FAIL |
| binary, xz -9e (T4b-xz) | 17.36 MB | 11 MB | 9 MB | FAIL |
| .app on disk (du -sk) (T4c) | not measured | - | - | - |
| no size regression against the last accepted build (T4d) | 49.18 MB | 42.538 MB | - | FAIL |

Medians. FAIL is above the limit, warn above the goal.

## hotkey-real

commit `d17da24`, Ubuntu 24.04.5 LTS, Intel(R) Xeon(R) Processor @ 2.10GHz, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3e_1display | 67.90 | 71.40 | 348.00 | 348.00 |
| created_to_first_frame_ms | 32.50 | 54.10 | 254.50 | 254.50 |
| done_to_window_created_ms | -5.30 | -3.40 | 68.30 | 68.30 |
| grab_ms | 14.10 | 15.50 | 21.40 | 21.40 |
| last_window_created_ms | 14.30 | 16.00 | 108.40 | 108.40 |
| pressed_to_received_ms | 0.20 | 0.50 | 39.80 | 39.80 |
| received_to_grab_started_ms | 2.60 | 2.80 | 3.90 | 3.90 |

- displays: 1; state: tray; key: Ctrl+Option+1 (region capture, key 18); 10 press(es), the metric is `T3e_1display` (decision D-02: the gate `T3e` is the tray state with both displays on)

## idle-real

commit `d17da24`, Ubuntu 24.04.5 LTS, Intel(R) Xeon(R) Processor @ 2.10GHz, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1a | 16.50 | 16.58 | 16.58 | 16.58 |
| T1b | 16.45 | 16.51 | 16.53 | 16.53 |
| T2a | 0.00 | 0.00 | 0.00 | 0.00 |
| T2b | 0.00 | 0.00 | 0.00 | 0.00 |
| T2d | 11.00 | 11.00 | 11.00 | 11.00 |
| cpu_15s_ms | 150.00 | 150.00 | 170.00 | 170.00 |
| cpu_30s_ms | 150.00 | 150.00 | 170.00 | 170.00 |
| cpu_5s_ms | 150.00 | 150.00 | 170.00 | 170.00 |
| cpu_60s_ms | 150.00 | 150.00 | 170.00 | 170.00 |
| cpu_90s_ms | 160.00 | 160.00 | 180.00 | 180.00 |
| cpu_end_ms | 160.00 | 160.00 | 180.00 | 180.00 |
| cpu_window_ms | 0.00 | 0.00 | 0.00 | 0.00 |
| cpu_window_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| failed_sample | 0.00 | 0.00 | 0.00 | 0.00 |
| fds_15s | 17.00 | 17.00 | 17.00 | 17.00 |
| fds_30s | 17.00 | 17.00 | 17.00 | 17.00 |
| fds_5s | 17.00 | 17.00 | 17.00 | 17.00 |
| fds_60s | 17.00 | 17.00 | 17.00 | 17.00 |
| fds_90s | 17.00 | 17.00 | 17.00 | 17.00 |
| fds_end | 17.00 | 17.00 | 17.00 | 17.00 |
| footprint_15s_bytes | 17244160.00 | 17313792.00 | 17330176.00 | 17330176.00 |
| footprint_15s_mb | 16.45 | 16.51 | 16.53 | 16.53 |
| footprint_30s_bytes | 17244160.00 | 17313792.00 | 17330176.00 | 17330176.00 |
| footprint_30s_mb | 16.45 | 16.51 | 16.53 | 16.53 |
| footprint_5s_bytes | 17244160.00 | 17313792.00 | 17330176.00 | 17330176.00 |
| footprint_5s_mb | 16.45 | 16.51 | 16.53 | 16.53 |
| footprint_60s_bytes | 17244160.00 | 17313792.00 | 17330176.00 | 17330176.00 |
| footprint_60s_mb | 16.45 | 16.51 | 16.53 | 16.53 |
| footprint_90s_bytes | 17301504.00 | 17383424.00 | 17387520.00 | 17387520.00 |
| footprint_90s_mb | 16.50 | 16.58 | 16.58 | 16.58 |
| footprint_bytes_from_physfoot | 1.00 | 1.00 | 1.00 | 1.00 |
| footprint_end_bytes | 17301504.00 | 17383424.00 | 17387520.00 | 17387520.00 |
| footprint_end_mb | 16.50 | 16.58 | 16.58 | 16.58 |
| malloc_large_15s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_30s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_5s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_60s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_90s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_end_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| power | 0.00 | 0.00 | 0.00 | 0.00 |
| rss_15s_mb | 104.79 | 105.40 | 105.59 | 105.59 |
| rss_30s_mb | 104.79 | 105.40 | 105.59 | 105.59 |
| rss_5s_mb | 104.79 | 105.40 | 105.59 | 105.59 |
| rss_60s_mb | 104.79 | 105.40 | 105.59 | 105.59 |
| rss_90s_mb | 104.84 | 105.47 | 105.65 | 105.65 |
| rss_end_mb | 104.84 | 105.47 | 105.65 | 105.65 |
| threads_15s | 11.00 | 11.00 | 11.00 | 11.00 |
| threads_30s | 11.00 | 11.00 | 11.00 | 11.00 |
| threads_5s | 11.00 | 11.00 | 11.00 | 11.00 |
| threads_60s | 10.00 | 10.00 | 10.00 | 10.00 |
| threads_90s | 11.00 | 11.00 | 11.00 | 11.00 |
| threads_end | 10.00 | 10.00 | 10.00 | 10.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| top_threads | 10.00 | 10.00 | 10.00 | 10.00 |
| wakeups_per_s | 0.00 | 0.00 | 0.00 | 0.00 |
| wakeups_total | 546.00 | 836.00 | 1008.00 | 1008.00 |
| wakeups_window | 0.00 | 0.00 | 0.00 | 0.00 |
| window_s | 300.03 | 300.03 | 300.03 | 300.03 |

- the footprints in bytes were read by `physfoot` (proc_pid_rusage)

## idle-window

commit `d17da24`, Ubuntu 24.04.5 LTS, Intel(R) Xeon(R) Processor @ 2.10GHz, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1d | 54.58 | 54.62 | 54.90 | 54.90 |
| cpu_15s_ms | 550.00 | 570.00 | 580.00 | 580.00 |
| cpu_30s_ms | 550.00 | 570.00 | 580.00 | 580.00 |
| cpu_5s_ms | 550.00 | 570.00 | 580.00 | 580.00 |
| cpu_60s_ms | 550.00 | 570.00 | 580.00 | 580.00 |
| cpu_90s_ms | 610.00 | 630.00 | 640.00 | 640.00 |
| cpu_end_ms | 610.00 | 630.00 | 640.00 | 640.00 |
| cpu_window_ms | 0.00 | 0.00 | 0.00 | 0.00 |
| cpu_window_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| failed_sample | 0.00 | 0.00 | 0.00 | 0.00 |
| fds_15s | 18.00 | 18.00 | 18.00 | 18.00 |
| fds_30s | 18.00 | 18.00 | 18.00 | 18.00 |
| fds_5s | 18.00 | 18.00 | 18.00 | 18.00 |
| fds_60s | 18.00 | 18.00 | 18.00 | 18.00 |
| fds_90s | 18.00 | 18.00 | 18.00 | 18.00 |
| fds_end | 18.00 | 18.00 | 18.00 | 18.00 |
| footprint_15s_bytes | 57229312.00 | 57278464.00 | 57565184.00 | 57565184.00 |
| footprint_15s_mb | 54.58 | 54.62 | 54.90 | 54.90 |
| footprint_30s_bytes | 57229312.00 | 57278464.00 | 57565184.00 | 57565184.00 |
| footprint_30s_mb | 54.58 | 54.62 | 54.90 | 54.90 |
| footprint_5s_bytes | 57229312.00 | 57278464.00 | 57565184.00 | 57565184.00 |
| footprint_5s_mb | 54.58 | 54.62 | 54.90 | 54.90 |
| footprint_60s_bytes | 57229312.00 | 57278464.00 | 57565184.00 | 57565184.00 |
| footprint_60s_mb | 54.58 | 54.62 | 54.90 | 54.90 |
| footprint_90s_bytes | 57229312.00 | 57278464.00 | 57565184.00 | 57565184.00 |
| footprint_90s_mb | 54.58 | 54.62 | 54.90 | 54.90 |
| footprint_bytes_from_physfoot | 1.00 | 1.00 | 1.00 | 1.00 |
| footprint_end_bytes | 57229312.00 | 57278464.00 | 57565184.00 | 57565184.00 |
| footprint_end_mb | 54.58 | 54.62 | 54.90 | 54.90 |
| malloc_large_15s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_30s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_5s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_60s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_90s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_end_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| power | 0.00 | 0.00 | 0.00 | 0.00 |
| rss_15s_mb | 160.62 | 160.66 | 161.37 | 161.37 |
| rss_30s_mb | 160.62 | 160.66 | 161.37 | 161.37 |
| rss_5s_mb | 160.62 | 160.66 | 161.37 | 161.37 |
| rss_60s_mb | 160.62 | 160.66 | 161.37 | 161.37 |
| rss_90s_mb | 160.62 | 160.66 | 161.37 | 161.37 |
| rss_end_mb | 160.62 | 160.66 | 161.37 | 161.37 |
| threads_15s | 25.00 | 25.00 | 25.00 | 25.00 |
| threads_30s | 25.00 | 25.00 | 25.00 | 25.00 |
| threads_5s | 25.00 | 25.00 | 25.00 | 25.00 |
| threads_60s | 24.00 | 24.00 | 24.00 | 24.00 |
| threads_90s | 25.00 | 25.00 | 25.00 | 25.00 |
| threads_end | 24.00 | 24.00 | 24.00 | 24.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| top_threads | 24.00 | 24.00 | 24.00 | 24.00 |
| wakeups_per_s | 0.00 | 0.00 | 0.00 | 0.00 |
| wakeups_total | 3533.00 | 3663.00 | 4466.00 | 4466.00 |
| wakeups_window | 0.00 | 0.00 | 0.00 | 0.00 |
| window_s | 300.03 | 300.03 | 300.04 | 300.04 |

- the footprints in bytes were read by `physfoot` (proc_pid_rusage)

## peak-real

commit `d17da24`, Ubuntu 24.04.5 LTS, Intel(R) Xeon(R) Processor @ 2.10GHz, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| peak_bytes | 55250944.00 | 55758848.00 | 55939072.00 | 55939072.00 |
| peak_over_pre_mb | 36.20 | 36.72 | 36.80 | 36.80 |
| pre_press_bytes | 17256448.00 | 17297408.00 | 17350656.00 | 17350656.00 |

- release build, one real full-screen capture per run, the footprint read about four times a second for 6 s (RR-13, observational: a peak between two reads is missed)

## size

commit `d17da24`, Ubuntu 24.04.5 LTS, Intel(R) Xeon(R) Processor @ 2.10GHz, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T4a | 49.18 | 49.18 | 49.18 | 49.18 |
| T4b-gzip | 23.25 | 23.25 | 23.25 | 23.25 |
| T4b-xz | 17.36 | 17.36 | 17.36 | 17.36 |
| binary_bytes | 49179872.00 | 49179872.00 | 49179872.00 | 49179872.00 |
| gzip_bytes | 23248290.00 | 23248290.00 | 23248290.00 | 23248290.00 |
| xz_bytes | 17355336.00 | 17355336.00 | 17355336.00 | 17355336.00 |

- no `.app` bundle was given (`--app <path>`): T4c is not measured (needs card R9-11)

## soak-real

commit `d17da24`, Ubuntu 24.04.5 LTS, Intel(R) Xeon(R) Processor @ 2.10GHz, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1c | 2.63 | 2.78 | 2.78 | 2.78 |
| cycles_done | 0.00 | 0.00 | 0.00 | 0.00 |
| files_saved | 35.00 | 35.00 | 35.00 | 35.00 |
| footprint_s0_after_bytes | 20008960.00 | 20234240.00 | 20307968.00 | 20307968.00 |
| footprint_s0_bytes | 17248256.00 | 17317888.00 | 17391616.00 | 17391616.00 |
| growth_mb | 2.63 | 2.78 | 2.78 | 2.78 |
| s0_after_mb | 19.08 | 19.30 | 19.37 | 19.37 |
| s0_mb | 16.45 | 16.52 | 16.59 | 16.59 |

- run 1: reduced scenario, cycle 1: a window was still on screen after the close; the 35 captures and S0' stand
- run 2: reduced scenario, cycle 1: a window was still on screen after the close; the 35 captures and S0' stand
- run 3: reduced scenario, cycle 1: a window was still on screen after the close; the 35 captures and S0' stand
- release build, real full-screen captures of the displays that are on, save-only seed; 35 captures and 5 wake/close cycles (RR-12). The 4K and 5760x2160 pictures of plan section 1.1 cannot be made on these displays

## start-silent

commit `d17da24`, Ubuntu 24.04.5 LTS, Intel(R) Xeon(R) Processor @ 2.10GHz, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 160.75 | 166.94 | 210.87 | 210.87 |
| T3f | 0.14 | 0.14 | 0.19 | 0.19 |
| cpu_5s_ms | 140.00 | 140.00 | 190.00 | 190.00 |
| mark_ms | 160.75 | 166.94 | 210.87 | 210.87 |

- one start before the runs was discarded: the first launch of a new binary is slow

## start-window

commit `d17da24`, Ubuntu 24.04.5 LTS, Intel(R) Xeon(R) Processor @ 2.10GHz, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3b | 217.98 | 229.82 | 264.77 | 264.77 |
| cpu_5s_ms | 590.00 | 640.00 | 710.00 | 710.00 |
| mark_ms | 217.98 | 229.82 | 264.77 | 264.77 |

- one start before the runs was discarded: the first launch of a new binary is slow

## wake-main

commit `d17da24`, Ubuntu 24.04.5 LTS, Intel(R) Xeon(R) Processor @ 2.10GHz, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3c | 85.99 | 98.95 | 123.88 | 123.88 |
| second_launch_exit_code | 0.00 | 0.00 | 0.00 | 0.00 |
| second_launch_ms | 11.40 | 12.36 | 15.72 | 15.72 |
| wake_to_first_frame_ms | 85.99 | 98.95 | 123.88 | 123.88 |

- state measured: tray only, the main window never opened (the app today has no Down or linger state; the linger variant arrives with design B)

## Gates

```text
ok    T1a: 16.58 MB (scenario idle-real; min 16.50 / median 16.58 / max 16.58)
ok    T1b: 16.51 MB (scenario idle-real; min 16.45 / median 16.51 / max 16.53)
warn  T1c: 2.78 MB is above the goal 1 MB (scenario soak-real; min 2.63 / median 2.78 / max 2.78)
warn  T1d: 54.62 MB is above the goal 45 MB (scenario idle-window; min 54.58 / median 54.62 / max 54.90)
skip  T1e: not measured
ok    T2a: 0.00 % (scenario idle-real; min 0.00 / median 0.00 / max 0.00)
ok    T2b: 0.00 /s (scenario idle-real; min 0.00 / median 0.00 / max 0.00)
skip  T2c: not measured
warn  T2d: 11.00 threads is above the goal 9 threads (scenario idle-real; min 11.00 / median 11.00 / max 11.00)
warn  T3a: 166.94 ms is above the goal 120 ms (scenario start-silent; min 160.75 / median 166.94 / max 210.87)
warn  T3b: 229.82 ms is above the goal 200 ms (scenario start-window; min 217.98 / median 229.82 / max 264.77)
ok    T3c: 98.95 ms (scenario wake-main; min 85.99 / median 98.95 / max 123.88)
skip  T3d: not measured
skip  T3e: not measured
ok    T3f: 0.14 s (scenario start-silent; min 0.14 / median 0.14 / max 0.19)
FAIL  T4a: 49.18 MB is above the hard gate 38 MB (scenario size; min 49.18 / median 49.18 / max 49.18)
FAIL  T4b-gzip: 23.25 MB is above the hard gate 17 MB (scenario size; min 23.25 / median 23.25 / max 23.25)
FAIL  T4b-xz: 17.36 MB is above the hard gate 11 MB (scenario size; min 17.36 / median 17.36 / max 17.36)
skip  T4c: not measured
FAIL  T4d: 49.18 MB is above the ratchet 42.538 MB + 0.1 MB (scenario size; min 49.18 / median 49.18 / max 49.18)
```
