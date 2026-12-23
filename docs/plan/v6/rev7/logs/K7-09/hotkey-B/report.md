# Resource measurements

## hotkey-real

commit `B`, macOS 27.3, Apple M1, 5 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3e_1display | 42.30 | 48.50 | 52.30 | 52.30 |
| created_to_first_frame_ms | 31.70 | 37.10 | 41.00 | 41.00 |
| done_to_window_created_ms | -27.50 | -26.10 | -22.10 | -22.10 |
| grab_ms | 30.70 | 35.70 | 36.30 | 36.30 |
| last_window_created_ms | 10.60 | 11.30 | 11.90 | 11.90 |
| pressed_to_received_ms | 0.30 | 0.40 | 0.70 | 0.70 |
| received_to_grab_started_ms | 1.60 | 1.80 | 1.90 | 1.90 |

- displays: 1; state: tray; key: Ctrl+Option+1 (region capture, key 18); 5 press(es), the metric is `T3e_1display` (decision D-02: the gate `T3e` is the tray state with both displays on)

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
