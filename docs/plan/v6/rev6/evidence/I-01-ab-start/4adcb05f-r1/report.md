# Resource measurements

## start-silent

commit `4adcb05f`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 207.48 | 219.22 | 255.40 | 255.40 |
| T3f | 0.30 | 0.31 | 0.34 | 0.34 |
| cpu_5s_ms | 300.00 | 310.00 | 340.00 | 340.00 |
| mark_ms | 207.48 | 219.22 | 255.40 | 255.40 |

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
FAIL  T3a: 219.22 ms is above the hard gate 200 ms (scenario start-silent; min 207.48 / median 219.22 / max 255.40)
skip  T3b: not measured
skip  T3c: not measured
skip  T3d: not measured
skip  T3e: not measured
FAIL  T3f: 0.31 s is above the hard gate 0.3 s (scenario start-silent; min 0.30 / median 0.31 / max 0.34)
skip  T4a: not measured
skip  T4b-gzip: not measured
skip  T4b-xz: not measured
skip  T4c: not measured
skip  T4d: not measured
```
