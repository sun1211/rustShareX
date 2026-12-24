# Resource measurements

## hotkey-real

commit `d18`, macOS 27.3, Apple M1, 5 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3e | 88.30 | 96.00 | 104.00 | 104.00 |
| created_to_first_frame_ms | 49.00 | 51.40 | 57.50 | 57.50 |
| done_to_window_created_ms | -34.90 | -23.90 | -20.00 | -20.00 |
| grab_ms | 59.80 | 69.40 | 72.10 | 72.10 |
| last_window_created_ms | 38.60 | 45.00 | 50.80 | 50.80 |
| pressed_to_received_ms | 0.30 | 0.30 | 0.40 | 0.40 |
| received_to_grab_started_ms | 1.70 | 1.70 | 2.10 | 2.10 |

- displays: 2; state: tray; key: Ctrl+Option+1 (region capture, key 18); 5 press(es), the metric is `T3e` (decision D-02: the gate `T3e` is the tray state with both displays on)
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
ok    T3e: 96.00 ms (scenario hotkey-real; min 88.30 / median 96.00 / max 104.00; loaded)
skip  T3f: not measured
skip  T4a: not measured
skip  T4b-gzip: not measured
skip  T4b-xz: not measured
skip  T4c: not measured
skip  T4d: not measured
```
