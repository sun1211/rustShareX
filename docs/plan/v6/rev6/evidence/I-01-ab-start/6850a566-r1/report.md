# Resource measurements

## start-silent

commit `6850a566`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 199.75 | 209.28 | 256.73 | 256.73 |
| T3f | 0.31 | 0.31 | 0.33 | 0.33 |
| cpu_5s_ms | 310.00 | 310.00 | 330.00 | 330.00 |
| mark_ms | 199.75 | 209.28 | 256.73 | 256.73 |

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
FAIL  T3a: 209.28 ms is above the hard gate 200 ms (scenario start-silent; min 199.75 / median 209.28 / max 256.73)
skip  T3b: not measured
skip  T3c: not measured
skip  T3d: not measured
skip  T3e: not measured
FAIL  T3f: 0.31 s is above the hard gate 0.3 s (scenario start-silent; min 0.31 / median 0.31 / max 0.33)
skip  T4a: not measured
skip  T4b-gzip: not measured
skip  T4b-xz: not measured
skip  T4c: not measured
skip  T4d: not measured
```
