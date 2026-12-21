# Resource measurements

## peak-real

commit `08937456`, macOS 27.3, Apple M1, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| peak_bytes | 92324848.00 | 92505096.00 | 98599944.00 | 98599944.00 |
| peak_over_pre_mb | 47.38 | 48.20 | 51.84 | 51.84 |
| pre_press_bytes | 41960360.00 | 42648512.00 | 44237760.00 | 44237760.00 |

- release build, one real full-screen capture per run, the footprint read about four times a second for 6 s (RR-13, observational: a peak between two reads is missed)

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
