# Resource measurements

## start-silent

commit `4adcb05f`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 185.47 | 199.83 | 216.91 | 216.91 |
| T3f | 0.31 | 0.32 | 0.36 | 0.36 |
| cpu_5s_ms | 310.00 | 320.00 | 360.00 | 360.00 |
| mark_ms | 185.47 | 199.83 | 216.91 | 216.91 |

- one start before the runs was discarded: the first launch of a new binary is slow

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
warn  T3a: 199.83 ms is above the goal 120 ms (scenario start-silent; min 185.47 / median 199.83 / max 216.91)
skip  T3b: not measured
skip  T3c: not measured
skip  T3d: not measured
skip  T3e: not measured
FAIL  T3f: 0.32 s is above the hard gate 0.3 s (scenario start-silent; min 0.31 / median 0.32 / max 0.36)
skip  T4a: not measured
skip  T4b-gzip: not measured
skip  T4b-xz: not measured
skip  T4c: not measured
skip  T4d: not measured
```
