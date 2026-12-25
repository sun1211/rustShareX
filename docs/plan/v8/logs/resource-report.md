# Resource measurements

| What | Measured | Limit | Goal | Result |
|---|---|---|---|---|
| physical footprint, tray idle (idle-real), +30 s to +5 min (T1a) | 25.25 MB | 40 MB | 30 MB | ok |
| footprint at +5 s (idle-real) (T1b) | 25.38 MB | 60 MB | 40 MB | ok |
| footprint growth after the session (soak, release build) (T1c) | not measured | 3 MB | 1 MB | - |
| footprint with the main window open, 90 s after the start (1x display) (T1d) | 46.11 MB | 55 MB | 45 MB | warn |
| growth over 50 window open/close cycles (design B) (T1e) | not measured | 2 MB | 0 MB | - |
| CPU share over the 5 minute window (idle-real) (T2a) | 0.00 % | 0.05 % | 0.01 % | ok |
| interrupt wake-ups per second (idle-real, real launch) (T2b) | 0.00 /s | 1 /s | 0.2 /s | ok |
| egui frames in 5 s with the window open and no input (T2c) | not measured | 0 frames | 0 frames | - |
| threads at idle (idle-real) (T2d) | 9.00 threads | 12 threads | 9 threads | ok |
| start to tray ready, p50 (T3a) | 222.55 ms | 200 ms | 120 ms | FAIL |
| start to the first frame of the main window (T3b) | 255.07 ms | 300 ms | 200 ms | warn |
| idle to active, UI down (second launch to first frame) (T3c) | 56.53 ms | 200 ms | 150 ms | ok |
| idle to active, UI up (linger) (T3d) | not measured | 100 ms | 50 ms | - |
| hotkey to overlay visible (real hotkey) (T3e) | not measured | 150 ms | 100 ms | - |
| CPU time from the start to +5 s (T3f) | 0.19 s | 0.3 s | 0.15 s | warn |
| stripped binary (T4a) | 45.32 MB | 38 MB | 30 MB | FAIL |
| binary, gzip -9 (T4b-gzip) | 22.87 MB | 17 MB | 14 MB | FAIL |
| binary, xz -9e (T4b-xz) | 15.64 MB | 11 MB | 9 MB | FAIL |
| .app on disk (du -sk) (T4c) | not measured | - | - | - |
| no size regression against the last accepted build (T4d) | 45.32 MB | 42.538 MB | - | FAIL |

Medians. FAIL is above the limit, warn above the goal.

## idle-real

commit `6dbf162d`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1a | 25.25 | 25.25 | 25.25 | 25.25 |
| T1b | 25.38 | 25.38 | 25.38 | 25.38 |
| T2a | 0.00 | 0.00 | 0.00 | 0.00 |
| T2b | 0.00 | 0.00 | 0.00 | 0.00 |
| T2d | 9.00 | 9.00 | 9.00 | 9.00 |
| cpu_15s_ms | 180.00 | 180.00 | 180.00 | 180.00 |
| cpu_30s_ms | 180.00 | 180.00 | 180.00 | 180.00 |
| cpu_5s_ms | 180.00 | 180.00 | 180.00 | 180.00 |
| cpu_60s_ms | 180.00 | 180.00 | 180.00 | 180.00 |
| cpu_90s_ms | 180.00 | 180.00 | 180.00 | 180.00 |
| cpu_end_ms | 180.00 | 180.00 | 180.00 | 180.00 |
| cpu_window_ms | 0.00 | 0.00 | 0.00 | 0.00 |
| cpu_window_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| failed_sample | 0.00 | 0.00 | 0.00 | 0.00 |
| fds_15s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_30s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_5s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_60s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_90s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_end | 42.00 | 42.00 | 42.00 | 42.00 |
| footprint_15s_bytes | 26461120.00 | 26461120.00 | 26461120.00 | 26461120.00 |
| footprint_15s_mb | 25.00 | 25.00 | 25.00 | 25.00 |
| footprint_30s_bytes | 26461120.00 | 26461120.00 | 26461120.00 | 26461120.00 |
| footprint_30s_mb | 25.00 | 25.00 | 25.00 | 25.00 |
| footprint_5s_bytes | 26608576.00 | 26608576.00 | 26608576.00 | 26608576.00 |
| footprint_5s_mb | 25.00 | 25.00 | 25.00 | 25.00 |
| footprint_60s_bytes | 26461120.00 | 26461120.00 | 26461120.00 | 26461120.00 |
| footprint_60s_mb | 25.00 | 25.00 | 25.00 | 25.00 |
| footprint_90s_bytes | 26477504.00 | 26477504.00 | 26477504.00 | 26477504.00 |
| footprint_90s_mb | 25.00 | 25.00 | 25.00 | 25.00 |
| footprint_bytes_from_physfoot | 0.00 | 0.00 | 0.00 | 0.00 |
| footprint_end_bytes | 26461120.00 | 26461120.00 | 26461120.00 | 26461120.00 |
| footprint_end_mb | 25.00 | 25.00 | 25.00 | 25.00 |
| malloc_large_15s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_30s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_5s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_60s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_90s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_end_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| power | 0.00 | 0.00 | 0.00 | 0.00 |
| rss_15s_mb | 88.34 | 88.34 | 88.34 | 88.34 |
| rss_30s_mb | 88.34 | 88.34 | 88.34 | 88.34 |
| rss_5s_mb | 88.52 | 88.52 | 88.52 | 88.52 |
| rss_60s_mb | 88.36 | 88.36 | 88.36 | 88.36 |
| rss_90s_mb | 88.41 | 88.41 | 88.41 | 88.41 |
| rss_end_mb | 71.53 | 71.53 | 71.53 | 71.53 |
| threads_15s | 9.00 | 9.00 | 9.00 | 9.00 |
| threads_30s | 9.00 | 9.00 | 9.00 | 9.00 |
| threads_5s | 13.00 | 13.00 | 13.00 | 13.00 |
| threads_60s | 8.00 | 8.00 | 8.00 | 8.00 |
| threads_90s | 9.00 | 9.00 | 9.00 | 9.00 |
| threads_end | 8.00 | 8.00 | 8.00 | 8.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| top_threads | 8.00 | 8.00 | 8.00 | 8.00 |
| wakeups_per_s | 0.00 | 0.00 | 0.00 | 0.00 |
| wakeups_total | 0.00 | 0.00 | 0.00 | 0.00 |
| wakeups_window | 0.00 | 0.00 | 0.00 | 0.00 |
| window_s | 60.85 | 60.85 | 60.85 | 60.85 |

- the footprints in bytes of 1 of 1 run(s) were read by `footprint -f bytes` because `physfoot` was not found (set RR_TOOLS) or refused the pid; it prints the same number
- the CPU window was 60 s, not the 5 minutes of gate T2a

## idle-window

commit `6dbf162d`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1d | 46.11 | 46.11 | 46.11 | 46.11 |
| cpu_15s_ms | 490.00 | 490.00 | 490.00 | 490.00 |
| cpu_30s_ms | 580.00 | 580.00 | 580.00 | 580.00 |
| cpu_5s_ms | 460.00 | 460.00 | 460.00 | 460.00 |
| cpu_60s_ms | 580.00 | 580.00 | 580.00 | 580.00 |
| cpu_90s_ms | 590.00 | 590.00 | 590.00 | 590.00 |
| cpu_end_ms | 590.00 | 590.00 | 590.00 | 590.00 |
| cpu_window_ms | 0.00 | 0.00 | 0.00 | 0.00 |
| cpu_window_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| failed_sample | 0.00 | 0.00 | 0.00 | 0.00 |
| fds_15s | 45.00 | 45.00 | 45.00 | 45.00 |
| fds_30s | 45.00 | 45.00 | 45.00 | 45.00 |
| fds_5s | 45.00 | 45.00 | 45.00 | 45.00 |
| fds_60s | 45.00 | 45.00 | 45.00 | 45.00 |
| fds_90s | 45.00 | 45.00 | 45.00 | 45.00 |
| fds_end | 45.00 | 45.00 | 45.00 | 45.00 |
| footprint_15s_bytes | 48628720.00 | 48628720.00 | 48628720.00 | 48628720.00 |
| footprint_15s_mb | 46.00 | 46.00 | 46.00 | 46.00 |
| footprint_30s_bytes | 48481264.00 | 48481264.00 | 48481264.00 | 48481264.00 |
| footprint_30s_mb | 46.00 | 46.00 | 46.00 | 46.00 |
| footprint_5s_bytes | 48710640.00 | 48710640.00 | 48710640.00 | 48710640.00 |
| footprint_5s_mb | 46.00 | 46.00 | 46.00 | 46.00 |
| footprint_60s_bytes | 48464880.00 | 48464880.00 | 48464880.00 | 48464880.00 |
| footprint_60s_mb | 46.00 | 46.00 | 46.00 | 46.00 |
| footprint_90s_bytes | 48350192.00 | 48350192.00 | 48350192.00 | 48350192.00 |
| footprint_90s_mb | 46.00 | 46.00 | 46.00 | 46.00 |
| footprint_bytes_from_physfoot | 0.00 | 0.00 | 0.00 | 0.00 |
| footprint_end_bytes | 48333808.00 | 48333808.00 | 48333808.00 | 48333808.00 |
| footprint_end_mb | 46.00 | 46.00 | 46.00 | 46.00 |
| malloc_large_15s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_30s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_5s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_60s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_90s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_end_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| power | 0.00 | 0.00 | 0.00 | 0.00 |
| rss_15s_mb | 93.91 | 93.91 | 93.91 | 93.91 |
| rss_30s_mb | 93.88 | 93.88 | 93.88 | 93.88 |
| rss_5s_mb | 110.69 | 110.69 | 110.69 | 110.69 |
| rss_60s_mb | 93.25 | 93.25 | 93.25 | 93.25 |
| rss_90s_mb | 75.03 | 75.03 | 75.03 | 75.03 |
| rss_end_mb | 70.31 | 70.31 | 70.31 | 70.31 |
| threads_15s | 10.00 | 10.00 | 10.00 | 10.00 |
| threads_30s | 10.00 | 10.00 | 10.00 | 10.00 |
| threads_5s | 14.00 | 14.00 | 14.00 | 14.00 |
| threads_60s | 9.00 | 9.00 | 9.00 | 9.00 |
| threads_90s | 10.00 | 10.00 | 10.00 | 10.00 |
| threads_end | 9.00 | 9.00 | 9.00 | 9.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| top_threads | 9.00 | 9.00 | 9.00 | 9.00 |
| wakeups_per_s | 0.00 | 0.00 | 0.00 | 0.00 |
| wakeups_total | 1.00 | 1.00 | 1.00 | 1.00 |
| wakeups_window | 0.00 | 0.00 | 0.00 | 0.00 |
| window_s | 61.03 | 61.03 | 61.03 | 61.03 |

- the footprints in bytes of 1 of 1 run(s) were read by `footprint -f bytes` because `physfoot` was not found (set RR_TOOLS) or refused the pid; it prints the same number
- the CPU window was 60 s, not the 5 minutes of gate T2a

## size

commit `6dbf162d`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T4a | 45.32 | 45.32 | 45.32 | 45.32 |
| T4b-gzip | 22.87 | 22.87 | 22.87 | 22.87 |
| T4b-xz | 15.64 | 15.64 | 15.64 | 15.64 |
| binary_bytes | 45318512.00 | 45318512.00 | 45318512.00 | 45318512.00 |
| gzip_bytes | 22868488.00 | 22868488.00 | 22868488.00 | 22868488.00 |
| section___DATA.__bss_bytes | 17632.00 | 17632.00 | 17632.00 | 17632.00 |
| section___DATA.__common_bytes | 192.00 | 192.00 | 192.00 | 192.00 |
| section___DATA.__data_bytes | 224096.00 | 224096.00 | 224096.00 | 224096.00 |
| section___DATA.__la_symbol_ptr_bytes | 4720.00 | 4720.00 | 4720.00 | 4720.00 |
| section___DATA.__thread_bss_bytes | 752.00 | 752.00 | 752.00 | 752.00 |
| section___DATA.__thread_data_bytes | 305.00 | 305.00 | 305.00 | 305.00 |
| section___DATA.__thread_vars_bytes | 720.00 | 720.00 | 720.00 | 720.00 |
| section___DATA_CONST.__cfstring_bytes | 64.00 | 64.00 | 64.00 | 64.00 |
| section___DATA_CONST.__const_bytes | 1241248.00 | 1241248.00 | 1241248.00 | 1241248.00 |
| section___DATA_CONST.__got_bytes | 896.00 | 896.00 | 896.00 | 896.00 |
| section___TEXT.__const_bytes | 7645512.00 | 7645512.00 | 7645512.00 | 7645512.00 |
| section___TEXT.__cstring_bytes | 363141.00 | 363141.00 | 363141.00 | 363141.00 |
| section___TEXT.__eh_frame_bytes | 2327736.00 | 2327736.00 | 2327736.00 | 2327736.00 |
| section___TEXT.__gcc_except_tab_bytes | 1259028.00 | 1259028.00 | 1259028.00 | 1259028.00 |
| section___TEXT.__stub_helper_bytes | 7104.00 | 7104.00 | 7104.00 | 7104.00 |
| section___TEXT.__stubs_bytes | 7128.00 | 7128.00 | 7128.00 | 7128.00 |
| section___TEXT.__text_bytes | 31269048.00 | 31269048.00 | 31269048.00 | 31269048.00 |
| section___TEXT.__unwind_info_bytes | 417912.00 | 417912.00 | 417912.00 | 417912.00 |
| segment___DATA_CONST_bytes | 1245184.00 | 1245184.00 | 1245184.00 | 1245184.00 |
| segment___DATA_bytes | 262144.00 | 262144.00 | 262144.00 | 262144.00 |
| segment___LINKEDIT_bytes | 524288.00 | 524288.00 | 524288.00 | 524288.00 |
| segment___PAGEZERO_bytes | 4294967296.00 | 4294967296.00 | 4294967296.00 | 4294967296.00 |
| segment___TEXT_bytes | 43319296.00 | 43319296.00 | 43319296.00 | 43319296.00 |
| xz_bytes | 15641144.00 | 15641144.00 | 15641144.00 | 15641144.00 |

- no `.app` bundle was given (`--app <path>`): T4c is not measured (needs card R9-11)

## start-silent

commit `6dbf162d`, macOS 27.3, Apple M1, 5 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 208.07 | 222.55 | 248.37 | 248.37 |
| T3f | 0.19 | 0.19 | 0.21 | 0.21 |
| cpu_5s_ms | 190.00 | 190.00 | 210.00 | 210.00 |
| mark_ms | 208.07 | 222.55 | 248.37 | 248.37 |

- one start before the runs was discarded: the first launch of a new binary is slow

## start-window

commit `6dbf162d`, macOS 27.3, Apple M1, 5 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3b | 220.80 | 255.07 | 297.85 | 297.85 |
| cpu_5s_ms | 370.00 | 480.00 | 590.00 | 590.00 |
| mark_ms | 220.80 | 255.07 | 297.85 | 297.85 |

- one start before the runs was discarded: the first launch of a new binary is slow

## wake-main

commit `6dbf162d`, macOS 27.3, Apple M1, 5 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3c | 52.34 | 56.53 | 89.30 | 89.30 |
| second_launch_exit_code | 0.00 | 0.00 | 0.00 | 0.00 |
| second_launch_ms | 12.01 | 15.85 | 30.61 | 30.61 |
| wake_to_first_frame_ms | 52.34 | 56.53 | 89.30 | 89.30 |

- state measured: tray only, the main window never opened (the app today has no Down or linger state; the linger variant arrives with design B)

## Gates

```text
ok    T1a: 25.25 MB (scenario idle-real; min 25.25 / median 25.25 / max 25.25; loaded)
ok    T1b: 25.38 MB (scenario idle-real; min 25.38 / median 25.38 / max 25.38; loaded)
skip  T1c: not measured
warn  T1d: 46.11 MB is above the goal 45 MB (scenario idle-window; min 46.11 / median 46.11 / max 46.11; loaded)
skip  T1e: not measured
ok    T2a: 0.00 % (scenario idle-real; min 0.00 / median 0.00 / max 0.00; loaded)
ok    T2b: 0.00 /s (scenario idle-real; min 0.00 / median 0.00 / max 0.00; loaded)
skip  T2c: not measured
ok    T2d: 9.00 threads (scenario idle-real; min 9.00 / median 9.00 / max 9.00; loaded)
FAIL  T3a: 222.55 ms is above the hard gate 200 ms (scenario start-silent; min 208.07 / median 222.55 / max 248.37; loaded)
warn  T3b: 255.07 ms is above the goal 200 ms (scenario start-window; min 220.80 / median 255.07 / max 297.85; loaded)
ok    T3c: 56.53 ms (scenario wake-main; min 52.34 / median 56.53 / max 89.30; loaded)
skip  T3d: not measured
skip  T3e: not measured
warn  T3f: 0.19 s is above the goal 0.15 s (scenario start-silent; min 0.19 / median 0.19 / max 0.21; loaded)
FAIL  T4a: 45.32 MB is above the hard gate 38 MB (scenario size; min 45.32 / median 45.32 / max 45.32)
FAIL  T4b-gzip: 22.87 MB is above the hard gate 17 MB (scenario size; min 22.87 / median 22.87 / max 22.87)
FAIL  T4b-xz: 15.64 MB is above the hard gate 11 MB (scenario size; min 15.64 / median 15.64 / max 15.64)
skip  T4c: not measured
FAIL  T4d: 45.32 MB is above the ratchet 42.538 MB + 0.1 MB (scenario size; min 45.32 / median 45.32 / max 45.32)
```
