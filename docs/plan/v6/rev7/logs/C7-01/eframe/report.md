# Resource measurements

## hotkey-real

commit `c701eframe`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3e | 89.90 | 93.90 | 122.40 | 122.40 |
| created_to_first_frame_ms | 77.60 | 82.00 | 111.40 | 111.40 |
| done_to_window_created_ms | -72.60 | -65.20 | -57.60 | -57.60 |
| grab_ms | 68.00 | 72.20 | 84.00 | 84.00 |
| last_window_created_ms | 11.10 | 12.20 | 16.40 | 16.40 |
| pressed_to_received_ms | 0.30 | 0.30 | 0.70 | 0.70 |
| received_to_grab_started_ms | 1.60 | 1.70 | 3.10 | 3.10 |

- displays: 2; state: tray; key: Ctrl+Option+1 (region capture, key 18); 10 press(es), the metric is `T3e` (decision D-02: the gate `T3e` is the tray state with both displays on)
- the app was restarted 1 time(s) because another app was frontmost after a press (Escape was not typed)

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
| T3a | 215.22 | 221.52 | 281.68 | 281.68 |
| T3f | 0.28 | 0.28 | 0.39 | 0.39 |
| cpu_5s_ms | 280.00 | 280.00 | 390.00 | 390.00 |
| mark_ms | 215.22 | 221.52 | 281.68 | 281.68 |

- one start before the runs was discarded: the first launch of a new binary is slow

## start-window

commit `c701eframe`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3b | 240.29 | 251.16 | 361.30 | 361.30 |
| cpu_5s_ms | 290.00 | 300.00 | 430.00 | 430.00 |
| mark_ms | 240.29 | 251.16 | 361.30 | 361.30 |

- one start before the runs was discarded: the first launch of a new binary is slow

## wake-main

commit `c701eframe`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3c | 23.21 | 32.83 | 62.69 | 62.69 |
| second_launch_exit_code | 0.00 | 0.00 | 0.00 | 0.00 |
| second_launch_ms | 11.54 | 15.27 | 53.18 | 53.18 |
| wake_to_first_frame_ms | 23.21 | 32.83 | 62.69 | 62.69 |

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
FAIL  T3a: 221.52 ms is above the hard gate 200 ms (scenario start-silent; min 215.22 / median 221.52 / max 281.68; loaded)
warn  T3b: 251.16 ms is above the goal 200 ms (scenario start-window; min 240.29 / median 251.16 / max 361.30; loaded)
ok    T3c: 32.83 ms (scenario wake-main; min 23.21 / median 32.83 / max 62.69; loaded)
skip  T3d: not measured
ok    T3e: 93.90 ms (scenario hotkey-real; min 89.90 / median 93.90 / max 122.40; loaded)
warn  T3f: 0.28 s is above the goal 0.15 s (scenario start-silent; min 0.28 / median 0.28 / max 0.39; loaded)
FAIL  T4a: 42.55 MB is above the hard gate 38 MB (scenario size; min 42.55 / median 42.55 / max 42.55)
FAIL  T4b-gzip: 21.55 MB is above the hard gate 17 MB (scenario size; min 21.55 / median 21.55 / max 21.55)
FAIL  T4b-xz: 14.86 MB is above the hard gate 11 MB (scenario size; min 14.86 / median 14.86 / max 14.86)
skip  T4c: not measured
ok    T4d: 42.55 MB (scenario size; min 42.55 / median 42.55 / max 42.55)
```
