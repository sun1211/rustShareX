# Resource measurements

## start-silent

commit `A`, macOS 27.3, Apple M1, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 191.53 | 222.95 | 237.85 | 237.85 |
| T3f | 0.33 | 0.33 | 0.36 | 0.36 |
| cpu_5s_ms | 330.00 | 330.00 | 360.00 | 360.00 |
| mark_ms | 191.53 | 222.95 | 237.85 | 237.85 |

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
FAIL  T3a: 222.95 ms is above the hard gate 200 ms (scenario start-silent; min 191.53 / median 222.95 / max 237.85; loaded)
skip  T3b: not measured
skip  T3c: not measured
skip  T3d: not measured
skip  T3e: not measured
FAIL  T3f: 0.33 s is above the hard gate 0.3 s (scenario start-silent; min 0.33 / median 0.33 / max 0.36; loaded)
skip  T4a: not measured
skip  T4b-gzip: not measured
skip  T4b-xz: not measured
skip  T4c: not measured
skip  T4d: not measured
```
