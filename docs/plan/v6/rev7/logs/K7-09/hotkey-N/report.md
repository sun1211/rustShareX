# Resource measurements

## hotkey-real

commit `N`, macOS 27.3, Apple M1, 5 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3e_1display | 80.60 | 83.80 | 98.20 | 98.20 |
| created_to_first_frame_ms | 24.60 | 25.60 | 25.80 | 25.80 |
| done_to_window_created_ms | 22.90 | 24.30 | 34.90 | 34.90 |
| grab_ms | 29.30 | 33.40 | 34.80 | 34.80 |
| last_window_created_ms | 54.90 | 59.20 | 72.60 | 72.60 |
| pressed_to_received_ms | 0.20 | 0.30 | 0.30 | 0.30 |
| received_to_grab_started_ms | 1.40 | 1.80 | 2.60 | 2.60 |

- displays: 1; state: tray; key: Ctrl+Option+1 (region capture, key 18); 5 press(es), the metric is `T3e_1display` (decision D-02: the gate `T3e` is the tray state with both displays on)
- the app was restarted 5 time(s) because another app was frontmost after a press (Escape was not typed)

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
skip  T3a: not measured
skip  T3b: not measured
skip  T3c: not measured
skip  T3d: not measured
skip  T3e: not measured
skip  T3f: not measured
skip  T4a: not measured
skip  T4b-gzip: not measured
skip  T4b-xz: not measured
skip  T4c: not measured
skip  T4d: not measured
```
