# Resource measurements

## hotkey-real

commit `c701own`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3e | 90.60 | 99.30 | 195.10 | 195.10 |
| created_to_first_frame_ms | 49.80 | 57.10 | 137.60 | 137.60 |
| done_to_window_created_ms | -115.80 | -31.20 | -14.10 | -14.10 |
| grab_ms | 63.10 | 67.80 | 165.70 | 165.70 |
| last_window_created_ms | 38.70 | 42.30 | 61.10 | 61.10 |
| pressed_to_received_ms | 0.20 | 0.30 | 2.00 | 2.00 |
| received_to_grab_started_ms | 1.70 | 1.80 | 5.60 | 5.60 |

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
| T3a | 217.64 | 230.44 | 252.77 | 252.77 |
| T3f | 0.18 | 0.19 | 0.20 | 0.20 |
| cpu_5s_ms | 180.00 | 190.00 | 200.00 | 200.00 |
| mark_ms | 217.64 | 230.44 | 252.77 | 252.77 |

- one start before the runs was discarded: the first launch of a new binary is slow

## start-window

commit `c701own`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3b | 246.44 | 260.78 | 329.31 | 329.31 |
| cpu_5s_ms | 300.00 | 310.00 | 1100.00 | 1100.00 |
| mark_ms | 246.44 | 260.78 | 329.31 | 329.31 |

- one start before the runs was discarded: the first launch of a new binary is slow

## wake-main

commit `c701own`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3c | 47.73 | 50.89 | 89.07 | 89.07 |
| second_launch_exit_code | 0.00 | 0.00 | 0.00 | 0.00 |
| second_launch_ms | 11.90 | 12.66 | 40.37 | 40.37 |
| wake_to_first_frame_ms | 47.73 | 50.89 | 89.07 | 89.07 |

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
FAIL  T3a: 230.44 ms is above the hard gate 200 ms (scenario start-silent; min 217.64 / median 230.44 / max 252.77; loaded)
warn  T3b: 260.78 ms is above the goal 200 ms (scenario start-window; min 246.44 / median 260.78 / max 329.31; loaded)
ok    T3c: 50.89 ms (scenario wake-main; min 47.73 / median 50.89 / max 89.07; loaded)
skip  T3d: not measured
ok    T3e: 99.30 ms (scenario hotkey-real; min 90.60 / median 99.30 / max 195.10; loaded)
warn  T3f: 0.19 s is above the goal 0.15 s (scenario start-silent; min 0.18 / median 0.19 / max 0.20; loaded)
FAIL  T4a: 42.57 MB is above the hard gate 38 MB (scenario size; min 42.57 / median 42.57 / max 42.57)
FAIL  T4b-gzip: 21.56 MB is above the hard gate 17 MB (scenario size; min 21.56 / median 21.56 / max 21.56)
FAIL  T4b-xz: 14.87 MB is above the hard gate 11 MB (scenario size; min 14.87 / median 14.87 / max 14.87)
skip  T4c: not measured
ok    T4d: 42.57 MB (scenario size; min 42.57 / median 42.57 / max 42.57)
```
