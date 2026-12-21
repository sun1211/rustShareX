# Resource measurements

## start-silent

commit `6850a566`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 194.37 | 214.19 | 268.53 | 268.53 |
| T3f | 0.30 | 0.31 | 0.33 | 0.33 |
| cpu_5s_ms | 300.00 | 310.00 | 330.00 | 330.00 |
| mark_ms | 194.37 | 214.19 | 268.53 | 268.53 |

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
FAIL  T3a: 214.19 ms is above the hard gate 200 ms (scenario start-silent; min 194.37 / median 214.19 / max 268.53)
skip  T3b: not measured
skip  T3c: not measured
skip  T3d: not measured
skip  T3e: not measured
FAIL  T3f: 0.31 s is above the hard gate 0.3 s (scenario start-silent; min 0.30 / median 0.31 / max 0.33)
skip  T4a: not measured
skip  T4b-gzip: not measured
skip  T4b-xz: not measured
skip  T4c: not measured
skip  T4d: not measured
```
