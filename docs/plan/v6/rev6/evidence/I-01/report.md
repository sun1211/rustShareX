# Resource measurements

## idle-window

commit `6850a566`, macOS 27.3, Apple M1, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1d | 47.00 | 48.00 | 54.00 | 54.00 |
| cpu_15s_ms | 340.00 | 480.00 | 560.00 | 560.00 |
| cpu_30s_ms | 340.00 | 560.00 | 3920.00 | 3920.00 |
| cpu_5s_ms | 340.00 | 410.00 | 550.00 | 550.00 |
| cpu_60s_ms | 430.00 | 560.00 | 11180.00 | 11180.00 |
| cpu_90s_ms | 540.00 | 570.00 | 13330.00 | 13330.00 |
| cpu_end_ms | 550.00 | 1140.00 | 13330.00 | 13330.00 |
| cpu_window_ms | 0.00 | 10.00 | 570.00 | 570.00 |
| cpu_window_pct | 0.00 | 0.00 | 0.19 | 0.19 |
| fds_15s | 44.00 | 45.00 | 45.00 | 45.00 |
| fds_30s | 44.00 | 45.00 | 45.00 | 45.00 |
| fds_5s | 45.00 | 45.00 | 45.00 | 45.00 |
| fds_60s | 44.00 | 45.00 | 45.00 | 45.00 |
| fds_90s | 44.00 | 45.00 | 45.00 | 45.00 |
| fds_end | 44.00 | 44.00 | 45.00 | 45.00 |
| footprint_15s_mb | 48.00 | 48.00 | 54.00 | 54.00 |
| footprint_30s_mb | 48.00 | 48.00 | 181.00 | 181.00 |
| footprint_5s_mb | 48.00 | 53.00 | 53.00 | 53.00 |
| footprint_60s_mb | 48.00 | 48.00 | 62.00 | 62.00 |
| footprint_90s_mb | 47.00 | 48.00 | 54.00 | 54.00 |
| footprint_end_mb | 47.00 | 47.00 | 54.00 | 54.00 |
| malloc_large_15s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_30s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_5s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_60s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_90s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_end_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| power | 0.00 | 0.00 | 0.10 | 0.10 |
| rss_15s_mb | 108.11 | 121.17 | 121.44 | 121.44 |
| rss_30s_mb | 103.06 | 121.17 | 170.78 | 170.78 |
| rss_5s_mb | 121.08 | 121.42 | 121.62 | 121.62 |
| rss_60s_mb | 103.23 | 114.48 | 121.16 | 121.16 |
| rss_90s_mb | 103.94 | 110.17 | 121.17 | 121.17 |
| rss_end_mb | 79.78 | 90.30 | 109.84 | 109.84 |
| threads_15s | 9.00 | 10.00 | 11.00 | 11.00 |
| threads_30s | 9.00 | 10.00 | 12.00 | 12.00 |
| threads_5s | 14.00 | 14.00 | 14.00 | 14.00 |
| threads_60s | 8.00 | 9.00 | 11.00 | 11.00 |
| threads_90s | 8.00 | 9.00 | 9.00 | 9.00 |
| threads_end | 7.00 | 7.00 | 8.00 | 8.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.10 | 0.10 |
| top_threads | 7.00 | 7.00 | 8.00 | 8.00 |
| wakeups_per_s | 0.00 | 0.00 | 0.01 | 0.01 |
| wakeups_total | 1.00 | 4.00 | 9.00 | 9.00 |
| wakeups_window | 1.00 | 1.00 | 4.00 | 4.00 |
| window_s | 301.03 | 301.04 | 301.06 | 301.06 |


## size

commit `6850a566`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T4a | 49.93 | 49.93 | 49.93 | 49.93 |
| T4b-gzip | 21.82 | 21.82 | 21.82 | 21.82 |
| T4b-xz | 14.58 | 14.58 | 14.58 | 14.58 |
| binary_bytes | 49933728.00 | 49933728.00 | 49933728.00 | 49933728.00 |
| gzip_bytes | 21824182.00 | 21824182.00 | 21824182.00 | 21824182.00 |
| section___DATA.__bss_bytes | 17448.00 | 17448.00 | 17448.00 | 17448.00 |
| section___DATA.__common_bytes | 168.00 | 168.00 | 168.00 | 168.00 |
| section___DATA.__data_bytes | 223712.00 | 223712.00 | 223712.00 | 223712.00 |
| section___DATA.__la_symbol_ptr_bytes | 4608.00 | 4608.00 | 4608.00 | 4608.00 |
| section___DATA.__thread_bss_bytes | 752.00 | 752.00 | 752.00 | 752.00 |
| section___DATA.__thread_data_bytes | 305.00 | 305.00 | 305.00 | 305.00 |
| section___DATA.__thread_vars_bytes | 720.00 | 720.00 | 720.00 | 720.00 |
| section___DATA_CONST.__cfstring_bytes | 64.00 | 64.00 | 64.00 | 64.00 |
| section___DATA_CONST.__const_bytes | 1195104.00 | 1195104.00 | 1195104.00 | 1195104.00 |
| section___DATA_CONST.__got_bytes | 888.00 | 888.00 | 888.00 | 888.00 |
| section___TEXT.__const_bytes | 14403912.00 | 14403912.00 | 14403912.00 | 14403912.00 |
| section___TEXT.__cstring_bytes | 360209.00 | 360209.00 | 360209.00 | 360209.00 |
| section___TEXT.__eh_frame_bytes | 2135096.00 | 2135096.00 | 2135096.00 | 2135096.00 |
| section___TEXT.__gcc_except_tab_bytes | 1116256.00 | 1116256.00 | 1116256.00 | 1116256.00 |
| section___TEXT.__stub_helper_bytes | 6936.00 | 6936.00 | 6936.00 | 6936.00 |
| section___TEXT.__stubs_bytes | 6960.00 | 6960.00 | 6960.00 | 6960.00 |
| section___TEXT.__text_bytes | 29527576.00 | 29527576.00 | 29527576.00 | 29527576.00 |
| section___TEXT.__unwind_info_bytes | 382368.00 | 382368.00 | 382368.00 | 382368.00 |
| segment___DATA_CONST_bytes | 1212416.00 | 1212416.00 | 1212416.00 | 1212416.00 |
| segment___DATA_bytes | 262144.00 | 262144.00 | 262144.00 | 262144.00 |
| segment___LINKEDIT_bytes | 540672.00 | 540672.00 | 540672.00 | 540672.00 |
| segment___PAGEZERO_bytes | 4294967296.00 | 4294967296.00 | 4294967296.00 | 4294967296.00 |
| segment___TEXT_bytes | 47955968.00 | 47955968.00 | 47955968.00 | 47955968.00 |
| xz_bytes | 14576564.00 | 14576564.00 | 14576564.00 | 14576564.00 |

- no `.app` bundle was given (`--app <path>`): T4c is not measured (needs card R9-11)

## start-silent

commit `6850a566`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 215.12 | 227.74 | 268.47 | 268.47 |
| T3f | 0.32 | 0.33 | 0.35 | 0.35 |
| cpu_5s_ms | 320.00 | 330.00 | 350.00 | 350.00 |
| mark_ms | 215.12 | 227.74 | 268.47 | 268.47 |

- one start before the runs was discarded: the first launch of a new binary is slow

## start-window

commit `6850a566`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3b | 262.16 | 275.44 | 327.53 | 327.53 |
| cpu_5s_ms | 300.00 | 320.00 | 340.00 | 340.00 |
| mark_ms | 262.16 | 275.44 | 327.53 | 327.53 |

- one start before the runs was discarded: the first launch of a new binary is slow

## wake-main

commit `6850a566`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3c | 134.51 | 143.58 | 167.51 | 167.51 |
| second_launch_exit_code | 0.00 | 0.00 | 0.00 | 0.00 |
| second_launch_ms | 15.47 | 19.29 | 31.17 | 31.17 |
| wake_to_first_frame_ms | 134.51 | 143.58 | 167.51 | 167.51 |

- state measured: tray only, the main window never opened (the app today has no Down or linger state; the linger variant arrives with design B)

## Gates

```text
skip  T1a: not measured
skip  T1b: not measured
skip  T1c: not measured
warn  T1d: 48.00 MB is above the goal 45 MB (scenario idle-window; min 47.00 / median 48.00 / max 54.00)
skip  T1e: not measured
skip  T2a: not measured
skip  T2b: not measured
skip  T2c: not measured
skip  T2d: not measured
FAIL  T3a: 227.74 ms is above the hard gate 200 ms (scenario start-silent; min 215.12 / median 227.74 / max 268.47)
warn  T3b: 275.44 ms is above the goal 200 ms (scenario start-window; min 262.16 / median 275.44 / max 327.53)
ok    T3c: 143.58 ms (scenario wake-main; min 134.51 / median 143.58 / max 167.51)
skip  T3d: not measured
skip  T3e: not measured
FAIL  T3f: 0.33 s is above the hard gate 0.3 s (scenario start-silent; min 0.32 / median 0.33 / max 0.35)
FAIL  T4a: 49.93 MB is above the hard gate 38 MB (scenario size; min 49.93 / median 49.93 / max 49.93)
FAIL  T4b-gzip: 21.82 MB is above the hard gate 17 MB (scenario size; min 21.82 / median 21.82 / max 21.82)
FAIL  T4b-xz: 14.58 MB is above the hard gate 11 MB (scenario size; min 14.58 / median 14.58 / max 14.58)
skip  T4c: not measured
ok    T4d: 49.93 MB (scenario size; min 49.93 / median 49.93 / max 49.93)
```
