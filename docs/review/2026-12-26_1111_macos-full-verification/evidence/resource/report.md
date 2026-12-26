# Resource measurements

| What | Measured | Limit | Goal | Result |
|---|---|---|---|---|
| physical footprint, tray idle (idle-real), +30 s to +5 min (T1a) | 24.97 MB | 40 MB | 30 MB | ok |
| footprint at +5 s (idle-real) (T1b) | 25.02 MB | 60 MB | 40 MB | ok |
| footprint growth after the session (soak, release build) (T1c) | not measured | 3 MB | 1 MB | - |
| footprint with the main window open, 90 s after the start (1x display) (T1d) | 44.89 MB | 55 MB | 45 MB | ok |
| growth over 50 window open/close cycles (design B) (T1e) | not measured | 2 MB | 0 MB | - |
| CPU share over the 5 minute window (idle-real) (T2a) | 0.00 % | 0.05 % | 0.01 % | ok |
| interrupt wake-ups per second (idle-real, real launch) (T2b) | 0.02 /s | 1 /s | 0.2 /s | ok |
| egui frames in 5 s with the window open and no input (T2c) | not measured | 0 frames | 0 frames | - |
| threads at idle (idle-real) (T2d) | 9.00 threads | 12 threads | 9 threads | ok |
| start to tray ready, p50 (T3a) | 237.84 ms | 200 ms | 120 ms | FAIL |
| start to the first frame of the main window (T3b) | 261.85 ms | 300 ms | 200 ms | warn |
| idle to active, UI down (second launch to first frame) (T3c) | 82.77 ms | 200 ms | 150 ms | ok |
| idle to active, UI up (linger) (T3d) | not measured | 100 ms | 50 ms | - |
| hotkey to overlay visible (real hotkey) (T3e) | not measured | 150 ms | 100 ms | - |
| CPU time from the start to +5 s (T3f) | 0.20 s | 0.3 s | 0.15 s | warn |
| stripped binary (T4a) | 37.59 MB | 38 MB | 30 MB | warn |
| binary, gzip -9 (T4b-gzip) | 19.16 MB | 17 MB | 14 MB | FAIL |
| binary, xz -9e (T4b-xz) | 13.69 MB | 11 MB | 9 MB | FAIL |
| .app on disk (du -sk) (T4c) | not measured | - | - | - |
| no size regression against the last accepted build (T4d) | 37.59 MB | 42.538 MB | - | ok |

Medians. FAIL is above the limit, warn above the goal.

## idle-real

commit `e05ab748`, macOS 27.3, Apple M1, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1a | 24.80 | 24.97 | 25.13 | 25.13 |
| T1b | 24.84 | 25.02 | 25.06 | 25.06 |
| T2a | 0.00 | 0.00 | 0.00 | 0.00 |
| T2b | 0.01 | 0.02 | 0.05 | 0.05 |
| T2d | 9.00 | 9.00 | 10.00 | 10.00 |
| cpu_15s_ms | 180.00 | 180.00 | 190.00 | 190.00 |
| cpu_30s_ms | 180.00 | 180.00 | 190.00 | 190.00 |
| cpu_5s_ms | 180.00 | 180.00 | 190.00 | 190.00 |
| cpu_60s_ms | 180.00 | 190.00 | 200.00 | 200.00 |
| cpu_90s_ms | 190.00 | 200.00 | 210.00 | 210.00 |
| cpu_end_ms | 200.00 | 210.00 | 210.00 | 210.00 |
| cpu_window_ms | 0.00 | 10.00 | 10.00 | 10.00 |
| cpu_window_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| failed_sample | 0.00 | 0.00 | 0.00 | 0.00 |
| fds_15s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_30s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_5s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_60s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_90s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_end | 42.00 | 42.00 | 42.00 | 42.00 |
| footprint_15s_bytes | 25985984.00 | 26133488.00 | 26166184.00 | 26166184.00 |
| footprint_15s_mb | 25.00 | 25.00 | 25.00 | 25.00 |
| footprint_30s_bytes | 25985984.00 | 26133488.00 | 26166184.00 | 26166184.00 |
| footprint_30s_mb | 25.00 | 25.00 | 25.00 | 25.00 |
| footprint_5s_bytes | 26051520.00 | 26231720.00 | 26280944.00 | 26280944.00 |
| footprint_5s_mb | 25.00 | 25.00 | 25.00 | 25.00 |
| footprint_60s_bytes | 25969600.00 | 26149800.00 | 26330096.00 | 26330096.00 |
| footprint_60s_mb | 25.00 | 25.00 | 25.00 | 25.00 |
| footprint_90s_bytes | 26002368.00 | 26166184.00 | 26346480.00 | 26346480.00 |
| footprint_90s_mb | 25.00 | 25.00 | 25.00 | 25.00 |
| footprint_bytes_from_physfoot | 1.00 | 1.00 | 1.00 | 1.00 |
| footprint_end_bytes | 25985984.00 | 26182592.00 | 26330096.00 | 26330096.00 |
| footprint_end_mb | 25.00 | 25.00 | 25.00 | 25.00 |
| malloc_large_15s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_30s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_5s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_60s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_90s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_end_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| power | 0.00 | 0.00 | 0.00 | 0.00 |
| rss_15s_mb | 93.27 | 93.38 | 93.48 | 93.48 |
| rss_30s_mb | 93.27 | 93.38 | 93.48 | 93.48 |
| rss_5s_mb | 93.31 | 93.55 | 93.61 | 93.61 |
| rss_60s_mb | 93.25 | 93.47 | 93.56 | 93.56 |
| rss_90s_mb | 93.27 | 93.48 | 93.58 | 93.58 |
| rss_end_mb | 74.55 | 93.47 | 93.56 | 93.56 |
| threads_15s | 9.00 | 9.00 | 10.00 | 10.00 |
| threads_30s | 9.00 | 9.00 | 10.00 | 10.00 |
| threads_5s | 10.00 | 13.00 | 13.00 | 13.00 |
| threads_60s | 8.00 | 8.00 | 9.00 | 9.00 |
| threads_90s | 9.00 | 9.00 | 10.00 | 10.00 |
| threads_end | 8.00 | 8.00 | 9.00 | 9.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| top_threads | 8.00 | 8.00 | 9.00 | 9.00 |
| wakeups_per_s | 0.01 | 0.02 | 0.05 | 0.05 |
| wakeups_total | 3.00 | 11.00 | 19.00 | 19.00 |
| wakeups_window | 3.00 | 6.00 | 14.00 | 14.00 |
| window_s | 300.65 | 300.70 | 301.10 | 301.10 |

- the footprints in bytes were read by `physfoot` (proc_pid_rusage)

## idle-window

commit `e05ab748`, macOS 27.3, Apple M1, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1d | 44.84 | 44.89 | 45.17 | 45.17 |
| cpu_15s_ms | 360.00 | 380.00 | 440.00 | 440.00 |
| cpu_30s_ms | 360.00 | 380.00 | 440.00 | 440.00 |
| cpu_5s_ms | 360.00 | 380.00 | 430.00 | 430.00 |
| cpu_60s_ms | 360.00 | 380.00 | 440.00 | 440.00 |
| cpu_90s_ms | 370.00 | 400.00 | 450.00 | 450.00 |
| cpu_end_ms | 400.00 | 460.00 | 470.00 | 470.00 |
| cpu_window_ms | 0.00 | 10.00 | 100.00 | 100.00 |
| cpu_window_pct | 0.00 | 0.00 | 0.03 | 0.03 |
| failed_sample | 0.00 | 0.00 | 0.00 | 0.00 |
| fds_15s | 45.00 | 45.00 | 45.00 | 45.00 |
| fds_30s | 45.00 | 45.00 | 45.00 | 45.00 |
| fds_5s | 45.00 | 45.00 | 45.00 | 45.00 |
| fds_60s | 45.00 | 45.00 | 45.00 | 45.00 |
| fds_90s | 45.00 | 45.00 | 45.00 | 45.00 |
| fds_end | 45.00 | 45.00 | 45.00 | 45.00 |
| footprint_15s_bytes | 47088624.00 | 48088024.00 | 48497648.00 | 48497648.00 |
| footprint_15s_mb | 45.00 | 46.00 | 46.00 | 46.00 |
| footprint_30s_bytes | 47088624.00 | 48120792.00 | 48497648.00 | 48497648.00 |
| footprint_30s_mb | 45.00 | 46.00 | 46.00 | 46.00 |
| footprint_5s_bytes | 47236080.00 | 48317400.00 | 48727024.00 | 48727024.00 |
| footprint_5s_mb | 45.00 | 46.00 | 46.00 | 46.00 |
| footprint_60s_bytes | 47072240.00 | 48104408.00 | 48481264.00 | 48481264.00 |
| footprint_60s_mb | 45.00 | 46.00 | 46.00 | 46.00 |
| footprint_90s_bytes | 47023088.00 | 47072216.00 | 47367152.00 | 47367152.00 |
| footprint_90s_mb | 45.00 | 45.00 | 45.00 | 45.00 |
| footprint_bytes_from_physfoot | 1.00 | 1.00 | 1.00 | 1.00 |
| footprint_end_bytes | 47006704.00 | 47154112.00 | 47399920.00 | 47399920.00 |
| footprint_end_mb | 45.00 | 45.00 | 45.00 | 45.00 |
| malloc_large_15s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_30s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_5s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_60s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_90s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_end_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| power | 0.00 | 0.00 | 0.00 | 0.00 |
| rss_15s_mb | 113.80 | 114.53 | 115.36 | 115.36 |
| rss_30s_mb | 108.69 | 114.22 | 114.53 | 114.53 |
| rss_5s_mb | 114.00 | 114.75 | 115.61 | 115.61 |
| rss_60s_mb | 108.66 | 113.38 | 113.80 | 113.80 |
| rss_90s_mb | 96.00 | 113.30 | 113.75 | 113.75 |
| rss_end_mb | 95.86 | 98.94 | 112.86 | 112.86 |
| threads_15s | 9.00 | 9.00 | 9.00 | 9.00 |
| threads_30s | 9.00 | 9.00 | 9.00 | 9.00 |
| threads_5s | 14.00 | 14.00 | 14.00 | 14.00 |
| threads_60s | 8.00 | 8.00 | 8.00 | 8.00 |
| threads_90s | 8.00 | 8.00 | 8.00 | 8.00 |
| threads_end | 7.00 | 7.00 | 7.00 | 7.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| top_threads | 7.00 | 7.00 | 7.00 | 7.00 |
| wakeups_per_s | 0.00 | 0.01 | 0.01 | 0.01 |
| wakeups_total | 2.00 | 6.00 | 6.00 | 6.00 |
| wakeups_window | 1.00 | 4.00 | 4.00 | 4.00 |
| window_s | 300.88 | 300.99 | 301.11 | 301.11 |

- the footprints in bytes were read by `physfoot` (proc_pid_rusage)

## size

commit `e05ab748`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T4a | 37.59 | 37.59 | 37.59 | 37.59 |
| T4b-gzip | 19.16 | 19.16 | 19.16 | 19.16 |
| T4b-xz | 13.69 | 13.69 | 13.69 | 13.69 |
| binary_bytes | 37593680.00 | 37593680.00 | 37593680.00 | 37593680.00 |
| gzip_bytes | 19155799.00 | 19155799.00 | 19155799.00 | 19155799.00 |
| section___DATA.__bss_bytes | 17692.00 | 17692.00 | 17692.00 | 17692.00 |
| section___DATA.__common_bytes | 192.00 | 192.00 | 192.00 | 192.00 |
| section___DATA.__data_bytes | 224056.00 | 224056.00 | 224056.00 | 224056.00 |
| section___DATA.__la_symbol_ptr_bytes | 4728.00 | 4728.00 | 4728.00 | 4728.00 |
| section___DATA.__thread_bss_bytes | 752.00 | 752.00 | 752.00 | 752.00 |
| section___DATA.__thread_data_bytes | 305.00 | 305.00 | 305.00 | 305.00 |
| section___DATA.__thread_vars_bytes | 720.00 | 720.00 | 720.00 | 720.00 |
| section___DATA_CONST.__cfstring_bytes | 64.00 | 64.00 | 64.00 | 64.00 |
| section___DATA_CONST.__const_bytes | 1218480.00 | 1218480.00 | 1218480.00 | 1218480.00 |
| section___DATA_CONST.__got_bytes | 1344.00 | 1344.00 | 1344.00 | 1344.00 |
| section___TEXT.__const_bytes | 7575880.00 | 7575880.00 | 7575880.00 | 7575880.00 |
| section___TEXT.__cstring_bytes | 368175.00 | 368175.00 | 368175.00 | 368175.00 |
| section___TEXT.__eh_frame_bytes | 2272088.00 | 2272088.00 | 2272088.00 | 2272088.00 |
| section___TEXT.__gcc_except_tab_bytes | 1064344.00 | 1064344.00 | 1064344.00 | 1064344.00 |
| section___TEXT.__stub_helper_bytes | 7116.00 | 7116.00 | 7116.00 | 7116.00 |
| section___TEXT.__stubs_bytes | 7140.00 | 7140.00 | 7140.00 | 7140.00 |
| section___TEXT.__text_bytes | 23927076.00 | 23927076.00 | 23927076.00 | 23927076.00 |
| section___TEXT.__unwind_info_bytes | 430048.00 | 430048.00 | 430048.00 | 430048.00 |
| segment___DATA_CONST_bytes | 1228800.00 | 1228800.00 | 1228800.00 | 1228800.00 |
| segment___DATA_bytes | 262144.00 | 262144.00 | 262144.00 | 262144.00 |
| segment___LINKEDIT_bytes | 458752.00 | 458752.00 | 458752.00 | 458752.00 |
| segment___PAGEZERO_bytes | 4294967296.00 | 4294967296.00 | 4294967296.00 | 4294967296.00 |
| segment___TEXT_bytes | 35667968.00 | 35667968.00 | 35667968.00 | 35667968.00 |
| xz_bytes | 13690316.00 | 13690316.00 | 13690316.00 | 13690316.00 |

- no `.app` bundle was given (`--app <path>`): T4c is not measured (needs card R9-11)

## start-silent

commit `e05ab748`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 213.80 | 237.84 | 267.66 | 267.66 |
| T3f | 0.18 | 0.20 | 0.22 | 0.22 |
| cpu_5s_ms | 180.00 | 200.00 | 220.00 | 220.00 |
| mark_ms | 213.80 | 237.84 | 267.66 | 267.66 |

- one start before the runs was discarded: the first launch of a new binary is slow

## start-window

commit `e05ab748`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3b | 241.76 | 261.85 | 276.50 | 276.50 |
| cpu_5s_ms | 290.00 | 300.00 | 310.00 | 310.00 |
| mark_ms | 241.76 | 261.85 | 276.50 | 276.50 |

- one start before the runs was discarded: the first launch of a new binary is slow

## wake-main

commit `e05ab748`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3c | 58.48 | 82.77 | 90.65 | 90.65 |
| second_launch_exit_code | 0.00 | 0.00 | 0.00 | 0.00 |
| second_launch_ms | 15.90 | 29.37 | 35.66 | 35.66 |
| wake_to_first_frame_ms | 58.48 | 82.77 | 90.65 | 90.65 |

- state measured: tray only, the main window never opened (the app today has no Down or linger state; the linger variant arrives with design B)

## Gates

```text
ok    T1a: 24.97 MB (scenario idle-real; min 24.80 / median 24.97 / max 25.13; loaded)
ok    T1b: 25.02 MB (scenario idle-real; min 24.84 / median 25.02 / max 25.06; loaded)
skip  T1c: not measured
ok    T1d: 44.89 MB (scenario idle-window; min 44.84 / median 44.89 / max 45.17; loaded)
skip  T1e: not measured
ok    T2a: 0.00 % (scenario idle-real; min 0.00 / median 0.00 / max 0.00; loaded)
ok    T2b: 0.02 /s (scenario idle-real; min 0.01 / median 0.02 / max 0.05; loaded)
skip  T2c: not measured
ok    T2d: 9.00 threads (scenario idle-real; min 9.00 / median 9.00 / max 10.00; loaded)
FAIL  T3a: 237.84 ms is above the hard gate 200 ms (scenario start-silent; min 213.80 / median 237.84 / max 267.66; loaded)
warn  T3b: 261.85 ms is above the goal 200 ms (scenario start-window; min 241.76 / median 261.85 / max 276.50; loaded)
ok    T3c: 82.77 ms (scenario wake-main; min 58.48 / median 82.77 / max 90.65; loaded)
skip  T3d: not measured
skip  T3e: not measured
warn  T3f: 0.20 s is above the goal 0.15 s (scenario start-silent; min 0.18 / median 0.20 / max 0.22; loaded)
warn  T4a: 37.59 MB is above the goal 30 MB (scenario size; min 37.59 / median 37.59 / max 37.59)
FAIL  T4b-gzip: 19.16 MB is above the hard gate 17 MB (scenario size; min 19.16 / median 19.16 / max 19.16)
FAIL  T4b-xz: 13.69 MB is above the hard gate 11 MB (scenario size; min 13.69 / median 13.69 / max 13.69)
skip  T4c: not measured
ok    T4d: 37.59 MB (scenario size; min 37.59 / median 37.59 / max 37.59)
```
