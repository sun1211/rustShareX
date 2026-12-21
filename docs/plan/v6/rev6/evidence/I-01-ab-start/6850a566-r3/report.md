# Resource measurements

## start-silent

commit `6850a566`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | 196.96 | 223.48 | 718.38 | 718.38 |
| T3f | 0.32 | 0.36 | 0.63 | 0.63 |
| cpu_5s_ms | 320.00 | 360.00 | 630.00 | 630.00 |
| mark_ms | 196.96 | 223.48 | 718.38 | 718.38 |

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
FAIL  T3a: 223.48 ms is above the hard gate 200 ms (scenario start-silent; min 196.96 / median 223.48 / max 718.38)
skip  T3b: not measured
skip  T3c: not measured
skip  T3d: not measured
skip  T3e: not measured
FAIL  T3f: 0.36 s is above the hard gate 0.3 s (scenario start-silent; min 0.32 / median 0.36 / max 0.63)
skip  T4a: not measured
skip  T4b-gzip: not measured
skip  T4b-xz: not measured
skip  T4c: not measured
skip  T4d: not measured
```
