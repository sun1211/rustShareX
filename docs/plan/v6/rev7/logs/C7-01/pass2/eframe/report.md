# Resource measurements

## hotkey-real

commit `c701eframe`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3e | 85.10 | 89.00 | 96.60 | 96.60 |
| created_to_first_frame_ms | 73.60 | 75.80 | 84.70 | 84.70 |
| done_to_window_created_ms | -60.70 | -55.50 | -52.60 | -52.60 |
| grab_ms | 62.40 | 65.20 | 69.10 | 69.10 |
| last_window_created_ms | 11.00 | 12.00 | 14.90 | 14.90 |
| pressed_to_received_ms | 0.30 | 0.40 | 0.50 | 0.50 |
| received_to_grab_started_ms | 1.60 | 1.70 | 3.30 | 3.30 |

- displays: 2; state: tray; key: Ctrl+Option+1 (region capture, key 18); 10 press(es), the metric is `T3e` (decision D-02: the gate `T3e` is the tray state with both displays on)

## size

commit `c701eframe`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T4a | 42.55 | 42.55 | 42.55 | 42.55 |
| T4b-gzip | 21.55 | 21.55 | 21.55 | 21.55 |
| T4b-xz | 14.86 | 14.86 | 14.86 | 14.86 |
| binary_bytes | 42553968.00 | 42553968.00 | 42553968.00 | 42553968.00 |
| gzip_bytes | 21548488.00 | 21548488.00 | 21548488.00 | 21548488.00 |
| section___DATA.__bss_bytes | 17448.00 | 17448.00 | 17448.00 | 17448.00 |
| section___DATA.__common_bytes | 168.00 | 168.00 | 168.00 | 168.00 |
| section___DATA.__data_bytes | 223712.00 | 223712.00 | 223712.00 | 223712.00 |
| section___DATA.__la_symbol_ptr_bytes | 4608.00 | 4608.00 | 4608.00 | 4608.00 |
| section___DATA.__thread_bss_bytes | 752.00 | 752.00 | 752.00 | 752.00 |
| section___DATA.__thread_data_bytes | 305.00 | 305.00 | 305.00 | 305.00 |
| section___DATA.__thread_vars_bytes | 720.00 | 720.00 | 720.00 | 720.00 |
| section___DATA_CONST.__cfstring_bytes | 64.00 | 64.00 | 64.00 | 64.00 |
| section___DATA_CONST.__const_bytes | 1193424.00 | 1193424.00 | 1193424.00 | 1193424.00 |
| section___DATA_CONST.__got_bytes | 888.00 | 888.00 | 888.00 | 888.00 |
| section___TEXT.__const_bytes | 7596360.00 | 7596360.00 | 7596360.00 | 7596360.00 |
| section___TEXT.__cstring_bytes | 360305.00 | 360305.00 | 360305.00 | 360305.00 |
| section___TEXT.__eh_frame_bytes | 2163296.00 | 2163296.00 | 2163296.00 | 2163296.00 |
| section___TEXT.__gcc_except_tab_bytes | 1119720.00 | 1119720.00 | 1119720.00 | 1119720.00 |
| section___TEXT.__stub_helper_bytes | 6936.00 | 6936.00 | 6936.00 | 6936.00 |
| section___TEXT.__stubs_bytes | 6960.00 | 6960.00 | 6960.00 | 6960.00 |
| section___TEXT.__text_bytes | 28986808.00 | 28986808.00 | 28986808.00 | 28986808.00 |
| section___TEXT.__unwind_info_bytes | 389536.00 | 389536.00 | 389536.00 | 389536.00 |
| segment___DATA_CONST_bytes | 1196032.00 | 1196032.00 | 1196032.00 | 1196032.00 |
| segment___DATA_bytes | 262144.00 | 262144.00 | 262144.00 | 262144.00 |
| segment___LINKEDIT_bytes | 491520.00 | 491520.00 | 491520.00 | 491520.00 |
| segment___PAGEZERO_bytes | 4294967296.00 | 4294967296.00 | 4294967296.00 | 4294967296.00 |
| segment___TEXT_bytes | 40648704.00 | 40648704.00 | 40648704.00 | 40648704.00 |
| xz_bytes | 14862916.00 | 14862916.00 | 14862916.00 | 14862916.00 |

- no `.app` bundle was given (`--app <path>`): T4c is not measured (needs card R9-11)

## start-silent

commit `c701eframe`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 217.00 | 226.70 | 241.76 | 241.76 |
| T3f | 0.28 | 0.29 | 0.35 | 0.35 |
| cpu_5s_ms | 280.00 | 290.00 | 350.00 | 350.00 |
| mark_ms | 217.00 | 226.70 | 241.76 | 241.76 |

- one start before the runs was discarded: the first launch of a new binary is slow

## start-window

commit `c701eframe`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3b | 236.85 | 254.84 | 343.38 | 343.38 |
| cpu_5s_ms | 290.00 | 290.00 | 390.00 | 390.00 |
| mark_ms | 236.85 | 254.84 | 343.38 | 343.38 |

- one start before the runs was discarded: the first launch of a new binary is slow

## wake-main

commit `c701eframe`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3c | 25.96 | 29.22 | 40.23 | 40.23 |
| second_launch_exit_code | 0.00 | 0.00 | 0.00 | 0.00 |
| second_launch_ms | 11.25 | 13.65 | 21.85 | 21.85 |
| wake_to_first_frame_ms | 25.96 | 29.22 | 40.23 | 40.23 |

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
FAIL  T3a: 226.70 ms is above the hard gate 200 ms (scenario start-silent; min 217.00 / median 226.70 / max 241.76; loaded)
warn  T3b: 254.84 ms is above the goal 200 ms (scenario start-window; min 236.85 / median 254.84 / max 343.38; loaded)
ok    T3c: 29.22 ms (scenario wake-main; min 25.96 / median 29.22 / max 40.23; loaded)
skip  T3d: not measured
ok    T3e: 89.00 ms (scenario hotkey-real; min 85.10 / median 89.00 / max 96.60; loaded)
warn  T3f: 0.29 s is above the goal 0.15 s (scenario start-silent; min 0.28 / median 0.29 / max 0.35; loaded)
FAIL  T4a: 42.55 MB is above the hard gate 38 MB (scenario size; min 42.55 / median 42.55 / max 42.55)
FAIL  T4b-gzip: 21.55 MB is above the hard gate 17 MB (scenario size; min 21.55 / median 21.55 / max 21.55)
FAIL  T4b-xz: 14.86 MB is above the hard gate 11 MB (scenario size; min 14.86 / median 14.86 / max 14.86)
skip  T4c: not measured
ok    T4d: 42.55 MB (scenario size; min 42.55 / median 42.55 / max 42.55)
```
