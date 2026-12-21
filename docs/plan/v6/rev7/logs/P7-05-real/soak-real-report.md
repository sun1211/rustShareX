# Resource measurements

## soak-real

commit `08937456`, macOS 27.3, Apple M1, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1c | 50.39 | 54.19 | 55.73 | 55.73 |
| cycles_done | 5.00 | 5.00 | 5.00 | 5.00 |
| files_saved | 35.00 | 35.00 | 35.00 | 35.00 |
| footprint_s0_after_bytes | 92931080.00 | 94929904.00 | 103515144.00 | 103515144.00 |
| footprint_s0_bytes | 38110120.00 | 40092608.00 | 45073344.00 | 45073344.00 |
| growth_mb | 50.39 | 54.19 | 55.73 | 55.73 |
| s0_after_mb | 88.63 | 90.53 | 98.72 | 98.72 |
| s0_mb | 36.34 | 38.24 | 42.99 | 42.99 |

- release build, real full-screen captures of the displays that are on, save-only seed; 35 captures and 5 wake/close cycles (RR-12). The 4K and 5760x2160 pictures of plan section 1.1 cannot be made on these displays

## Gates

```text
skip  T1a: not measured
skip  T1b: not measured
FAIL  T1c: 54.19 MB is above the hard gate 3 MB (scenario soak-real; min 50.39 / median 54.19 / max 55.73; loaded)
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
