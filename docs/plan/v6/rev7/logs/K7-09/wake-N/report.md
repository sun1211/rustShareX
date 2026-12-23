# Resource measurements

## wake-main

commit `N`, macOS 27.3, Apple M1, 5 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3c | 74.72 | 75.72 | 109.57 | 109.57 |
| second_launch_exit_code | 0.00 | 0.00 | 0.00 | 0.00 |
| second_launch_ms | 11.54 | 12.14 | 28.00 | 28.00 |
| wake_to_first_frame_ms | 74.72 | 75.72 | 109.57 | 109.57 |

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
skip  T3a: not measured
skip  T3b: not measured
ok    T3c: 75.72 ms (scenario wake-main; min 74.72 / median 75.72 / max 109.57; loaded)
skip  T3d: not measured
skip  T3e: not measured
skip  T3f: not measured
skip  T4a: not measured
skip  T4b-gzip: not measured
skip  T4b-xz: not measured
skip  T4c: not measured
skip  T4d: not measured
```
