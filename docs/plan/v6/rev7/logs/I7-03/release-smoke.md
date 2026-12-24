# Resource measurements

## hotkey-real

commit `d18fix`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3e | 87.40 | 89.80 | 198.80 | 198.80 |
| created_to_first_frame_ms | 55.80 | 77.80 | 189.10 | 189.10 |
| done_to_window_created_ms | -125.80 | -57.90 | -22.00 | -22.00 |
| grab_ms | 61.20 | 67.50 | 133.60 | 133.60 |
| last_window_created_ms | 9.50 | 11.50 | 66.20 | 66.20 |
| pressed_to_received_ms | 0.30 | 0.40 | 0.40 | 0.40 |
| received_to_grab_started_ms | 1.40 | 1.70 | 8.80 | 8.80 |

- displays: 2; state: tray; key: Ctrl+Option+1 (region capture, key 18); 10 press(es), the metric is `T3e` (decision D-02: the gate `T3e` is the tray state with both displays on)
- the app was restarted 1 time(s) because another app was frontmost after a press (Escape was not typed)

## size

commit `d18fix`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T4a | 42.57 | 42.57 | 42.57 | 42.57 |
| T4b-gzip | 21.56 | 21.56 | 21.56 | 21.56 |
| T4b-xz | 14.87 | 14.87 | 14.87 | 14.87 |
| binary_bytes | 42570576.00 | 42570576.00 | 42570576.00 | 42570576.00 |
| gzip_bytes | 21564970.00 | 21564970.00 | 21564970.00 | 21564970.00 |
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
| section___TEXT.__eh_frame_bytes | 2165872.00 | 2165872.00 | 2165872.00 | 2165872.00 |
| section___TEXT.__gcc_except_tab_bytes | 1121908.00 | 1121908.00 | 1121908.00 | 1121908.00 |
| section___TEXT.__stub_helper_bytes | 6936.00 | 6936.00 | 6936.00 | 6936.00 |
| section___TEXT.__stubs_bytes | 6960.00 | 6960.00 | 6960.00 | 6960.00 |
| section___TEXT.__text_bytes | 29007736.00 | 29007736.00 | 29007736.00 | 29007736.00 |
| section___TEXT.__unwind_info_bytes | 389976.00 | 389976.00 | 389976.00 | 389976.00 |
| segment___DATA_CONST_bytes | 1196032.00 | 1196032.00 | 1196032.00 | 1196032.00 |
| segment___DATA_bytes | 262144.00 | 262144.00 | 262144.00 | 262144.00 |
| segment___LINKEDIT_bytes | 491520.00 | 491520.00 | 491520.00 | 491520.00 |
| segment___PAGEZERO_bytes | 4294967296.00 | 4294967296.00 | 4294967296.00 | 4294967296.00 |
| segment___TEXT_bytes | 40665088.00 | 40665088.00 | 40665088.00 | 40665088.00 |
| xz_bytes | 14867260.00 | 14867260.00 | 14867260.00 | 14867260.00 |

- no `.app` bundle was given (`--app <path>`): T4c is not measured (needs card R9-11)

## start-silent

commit `d18fix`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 206.05 | 247.36 | 365.10 | 365.10 |
| T3f | 0.19 | 0.20 | 0.22 | 0.22 |
| cpu_5s_ms | 190.00 | 200.00 | 220.00 | 220.00 |
| mark_ms | 206.05 | 247.36 | 365.10 | 365.10 |

- one start before the runs was discarded: the first launch of a new binary is slow

## start-window

commit `d18fix`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3b | 255.09 | 282.27 | 435.21 | 435.21 |
| cpu_5s_ms | 300.00 | 350.00 | 560.00 | 560.00 |
| mark_ms | 255.09 | 282.27 | 435.21 | 435.21 |

- one start before the runs was discarded: the first launch of a new binary is slow

## wake-main

commit `d18fix`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3c | 47.68 | 52.38 | 88.49 | 88.49 |
| second_launch_exit_code | 0.00 | 0.00 | 0.00 | 0.00 |
| second_launch_ms | 11.78 | 12.28 | 25.10 | 25.10 |
| wake_to_first_frame_ms | 47.68 | 52.38 | 88.49 | 88.49 |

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
FAIL  T3a: 247.36 ms is above the hard gate 200 ms (scenario start-silent; min 206.05 / median 247.36 / max 365.10; loaded)
warn  T3b: 282.27 ms is above the goal 200 ms (scenario start-window; min 255.09 / median 282.27 / max 435.21; loaded)
ok    T3c: 52.38 ms (scenario wake-main; min 47.68 / median 52.38 / max 88.49; loaded)
skip  T3d: not measured
ok    T3e: 89.80 ms (scenario hotkey-real; min 87.40 / median 89.80 / max 198.80; loaded)
warn  T3f: 0.20 s is above the goal 0.15 s (scenario start-silent; min 0.19 / median 0.20 / max 0.22; loaded)
FAIL  T4a: 42.57 MB is above the hard gate 38 MB (scenario size; min 42.57 / median 42.57 / max 42.57)
FAIL  T4b-gzip: 21.56 MB is above the hard gate 17 MB (scenario size; min 21.56 / median 21.56 / max 21.56)
FAIL  T4b-xz: 14.87 MB is above the hard gate 11 MB (scenario size; min 14.87 / median 14.87 / max 14.87)
skip  T4c: not measured
ok    T4d: 42.57 MB (scenario size; min 42.57 / median 42.57 / max 42.57)
```
