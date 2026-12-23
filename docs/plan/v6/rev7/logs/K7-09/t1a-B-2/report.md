# Resource measurements

## start-silent

commit `B`, macOS 27.3, Apple M1, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 197.77 | 205.42 | 206.73 | 206.73 |
| T3f | 0.17 | 0.18 | 0.20 | 0.20 |
| cpu_5s_ms | 170.00 | 180.00 | 200.00 | 200.00 |
| mark_ms | 197.77 | 205.42 | 206.73 | 206.73 |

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
FAIL  T3a: 205.42 ms is above the hard gate 200 ms (scenario start-silent; min 197.77 / median 205.42 / max 206.73; loaded)
skip  T3b: not measured
skip  T3c: not measured
skip  T3d: not measured
skip  T3e: not measured
warn  T3f: 0.18 s is above the goal 0.15 s (scenario start-silent; min 0.17 / median 0.18 / max 0.20; loaded)
skip  T4a: not measured
skip  T4b-gzip: not measured
skip  T4b-xz: not measured
skip  T4c: not measured
skip  T4d: not measured
```
