# Resource measurements

## start-silent

commit `A`, macOS 27.3, Apple M1, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 247.04 | 275.83 | 299.52 | 299.52 |
| T3f | 0.34 | 0.34 | 0.35 | 0.35 |
| cpu_5s_ms | 340.00 | 340.00 | 350.00 | 350.00 |
| mark_ms | 247.04 | 275.83 | 299.52 | 299.52 |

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
FAIL  T3a: 275.83 ms is above the hard gate 200 ms (scenario start-silent; min 247.04 / median 275.83 / max 299.52; loaded)
skip  T3b: not measured
skip  T3c: not measured
skip  T3d: not measured
skip  T3e: not measured
FAIL  T3f: 0.34 s is above the hard gate 0.3 s (scenario start-silent; min 0.34 / median 0.34 / max 0.35; loaded)
skip  T4a: not measured
skip  T4b-gzip: not measured
skip  T4b-xz: not measured
skip  T4c: not measured
skip  T4d: not measured
```
