# Resource measurements

## soak-35

commit `29fcac51`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| growth_mb | 173.00 | 173.00 | 173.00 | 173.00 |
| s0_after_mb | 222.00 | 222.00 | 222.00 | 222.00 |
| s0_mb | 49.00 | 49.00 | 49.00 | 49.00 |

- e2e build, fake display 320x200: the pictures are small, so this is the count of captures and editor cycles, not the 1080p / 4K / 5760x2160 mix of plan §1.1 (the release build's real soak is recipe RR-12); the gate T1c is read on the release build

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
