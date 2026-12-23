# Resource measurements

## hotkey-real

commit `c701own`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3e | 94.10 | 103.20 | 144.80 | 144.80 |
| created_to_first_frame_ms | 50.30 | 55.30 | 101.40 | 101.40 |
| done_to_window_created_ms | -71.80 | -31.30 | -7.40 | -7.40 |
| grab_ms | 60.30 | 70.30 | 113.00 | 113.00 |
| last_window_created_ms | 38.60 | 50.30 | 70.70 | 70.70 |
| pressed_to_received_ms | 0.20 | 0.30 | 0.60 | 0.60 |
| received_to_grab_started_ms | 1.40 | 2.20 | 3.60 | 3.60 |

- displays: 2; state: tray; key: Ctrl+Option+1 (region capture, key 18); 10 press(es), the metric is `T3e` (decision D-02: the gate `T3e` is the tray state with both displays on)
- the app was restarted 10 time(s) because another app was frontmost after a press (Escape was not typed)

## size

commit `c701own`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T4a | 42.57 | 42.57 | 42.57 | 42.57 |
| T4b-gzip | 21.56 | 21.56 | 21.56 | 21.56 |
| T4b-xz | 14.87 | 14.87 | 14.87 | 14.87 |
| binary_bytes | 42570544.00 | 42570544.00 | 42570544.00 | 42570544.00 |
| gzip_bytes | 21564391.00 | 21564391.00 | 21564391.00 | 21564391.00 |
| section___DATA.__bss_bytes | 17448.00 | 17448.00 | 17448.00 | 17448.00 |
| section___DATA.__common_bytes | 168.00 | 168.00 | 168.00 | 168.00 |
| section___DATA.__data_bytes | 223712.00 | 223712.00 | 223712.00 | 223712.00 |
| section___DATA.__la_symbol_ptr_bytes | 4608.00 | 4608.00 | 4608.00 | 4608.00 |
| section___DATA.__thread_bss_bytes | 752.00 | 752.00 | 752.00 | 752.00 |
| section___DATA.__thread_data_bytes | 305.00 | 305.00 | 305.00 | 305.00 |
| section___DATA.__thread_vars_bytes | 720.00 | 720.00 | 720.00 | 720.00 |
| section___DATA_CONST.__cfstring_bytes | 64.00 | 64.00 | 64.00 | 64.00 |
| section___DATA_CONST.__const_bytes | 1193936.00 | 1193936.00 | 1193936.00 | 1193936.00 |
| section___DATA_CONST.__got_bytes | 888.00 | 888.00 | 888.00 | 888.00 |
| section___TEXT.__const_bytes | 7596360.00 | 7596360.00 | 7596360.00 | 7596360.00 |
| section___TEXT.__cstring_bytes | 360341.00 | 360341.00 | 360341.00 | 360341.00 |
| section___TEXT.__eh_frame_bytes | 2165216.00 | 2165216.00 | 2165216.00 | 2165216.00 |
| section___TEXT.__gcc_except_tab_bytes | 1120968.00 | 1120968.00 | 1120968.00 | 1120968.00 |
| section___TEXT.__stub_helper_bytes | 6936.00 | 6936.00 | 6936.00 | 6936.00 |
| section___TEXT.__stubs_bytes | 6960.00 | 6960.00 | 6960.00 | 6960.00 |
| section___TEXT.__text_bytes | 29005240.00 | 29005240.00 | 29005240.00 | 29005240.00 |
| section___TEXT.__unwind_info_bytes | 389808.00 | 389808.00 | 389808.00 | 389808.00 |
| segment___DATA_CONST_bytes | 1196032.00 | 1196032.00 | 1196032.00 | 1196032.00 |
| segment___DATA_bytes | 262144.00 | 262144.00 | 262144.00 | 262144.00 |
| segment___LINKEDIT_bytes | 491520.00 | 491520.00 | 491520.00 | 491520.00 |
| segment___PAGEZERO_bytes | 4294967296.00 | 4294967296.00 | 4294967296.00 | 4294967296.00 |
| segment___TEXT_bytes | 40665088.00 | 40665088.00 | 40665088.00 | 40665088.00 |
| xz_bytes | 14867780.00 | 14867780.00 | 14867780.00 | 14867780.00 |

- no `.app` bundle was given (`--app <path>`): T4c is not measured (needs card R9-11)

## start-silent

commit `c701own`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 198.94 | 230.88 | 283.89 | 283.89 |
| T3f | 0.17 | 0.18 | 0.24 | 0.24 |
| cpu_5s_ms | 170.00 | 180.00 | 240.00 | 240.00 |
| mark_ms | 198.94 | 230.88 | 283.89 | 283.89 |

- one start before the runs was discarded: the first launch of a new binary is slow

## start-window

commit `c701own`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3b | 251.48 | 261.09 | 379.32 | 379.32 |
| cpu_5s_ms | 300.00 | 310.00 | 400.00 | 400.00 |
| mark_ms | 251.48 | 261.09 | 379.32 | 379.32 |

- one start before the runs was discarded: the first launch of a new binary is slow

## wake-main

commit `c701own`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3c | 49.21 | 52.84 | 74.79 | 74.79 |
| second_launch_exit_code | 0.00 | 0.00 | 0.00 | 0.00 |
| second_launch_ms | 11.16 | 12.08 | 31.09 | 31.09 |
| wake_to_first_frame_ms | 49.21 | 52.84 | 74.79 | 74.79 |

- state measured: tray only, the main window never opened (the app today has no Down or linger state; the linger variant arrives with design B)

## Gates

```text
skip  T1a: not measured
skip  T1b: not measured
skip  T1c: not measured
skip  T1d: not measured
skip  T1e: not measured
skip  T2a: not measured
skip  T2b: not measured
skip  T2c: not measured
skip  T2d: not measured
FAIL  T3a: 230.88 ms is above the hard gate 200 ms (scenario start-silent; min 198.94 / median 230.88 / max 283.89; loaded)
warn  T3b: 261.09 ms is above the goal 200 ms (scenario start-window; min 251.48 / median 261.09 / max 379.32; loaded)
ok    T3c: 52.84 ms (scenario wake-main; min 49.21 / median 52.84 / max 74.79; loaded)
skip  T3d: not measured
warn  T3e: 103.20 ms is above the goal 100 ms (scenario hotkey-real; min 94.10 / median 103.20 / max 144.80; loaded)
warn  T3f: 0.18 s is above the goal 0.15 s (scenario start-silent; min 0.17 / median 0.18 / max 0.24; loaded)
FAIL  T4a: 42.57 MB is above the hard gate 38 MB (scenario size; min 42.57 / median 42.57 / max 42.57)
FAIL  T4b-gzip: 21.56 MB is above the hard gate 17 MB (scenario size; min 21.56 / median 21.56 / max 21.56)
FAIL  T4b-xz: 14.87 MB is above the hard gate 11 MB (scenario size; min 14.87 / median 14.87 / max 14.87)
skip  T4c: not measured
ok    T4d: 42.57 MB (scenario size; min 42.57 / median 42.57 / max 42.57)
```
