# Resource measurements

## idle-real

commit `3755b37f`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1a | 42.00 | 42.00 | 42.00 | 42.00 |
| T1b | 41.00 | 41.00 | 41.00 | 41.00 |
| T2a | 0.10 | 0.10 | 0.10 | 0.10 |
| T2b | 0.03 | 0.03 | 0.03 | 0.03 |
| T2d | 10.00 | 10.00 | 10.00 | 10.00 |
| cpu_15s_ms | 330.00 | 330.00 | 330.00 | 330.00 |
| cpu_30s_ms | 360.00 | 360.00 | 360.00 | 360.00 |
| cpu_5s_ms | 330.00 | 330.00 | 330.00 | 330.00 |
| cpu_60s_ms | 360.00 | 360.00 | 360.00 | 360.00 |
| cpu_90s_ms | 370.00 | 370.00 | 370.00 | 370.00 |
| cpu_end_ms | 400.00 | 400.00 | 400.00 | 400.00 |
| cpu_window_ms | 30.00 | 30.00 | 30.00 | 30.00 |
| cpu_window_pct | 0.10 | 0.10 | 0.10 | 0.10 |
| fds_15s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_30s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_5s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_60s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_90s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_end | 44.00 | 44.00 | 44.00 | 44.00 |
| footprint_15s_mb | 41.00 | 41.00 | 41.00 | 41.00 |
| footprint_30s_mb | 41.00 | 41.00 | 41.00 | 41.00 |
| footprint_5s_mb | 41.00 | 41.00 | 41.00 | 41.00 |
| footprint_60s_mb | 41.00 | 41.00 | 41.00 | 41.00 |
| footprint_90s_mb | 42.00 | 42.00 | 42.00 | 42.00 |
| footprint_end_mb | 39.00 | 39.00 | 39.00 | 39.00 |
| malloc_large_15s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_30s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_5s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_60s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_90s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_end_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| power | 0.00 | 0.00 | 0.00 | 0.00 |
| rss_15s_mb | 116.03 | 116.03 | 116.03 | 116.03 |
| rss_30s_mb | 89.36 | 89.36 | 89.36 | 89.36 |
| rss_5s_mb | 116.14 | 116.14 | 116.14 | 116.14 |
| rss_60s_mb | 89.55 | 89.55 | 89.55 | 89.55 |
| rss_90s_mb | 93.28 | 93.28 | 93.28 | 93.28 |
| rss_end_mb | 89.80 | 89.80 | 89.80 | 89.80 |
| threads_15s | 10.00 | 10.00 | 10.00 | 10.00 |
| threads_30s | 10.00 | 10.00 | 10.00 | 10.00 |
| threads_5s | 13.00 | 13.00 | 13.00 | 13.00 |
| threads_60s | 8.00 | 8.00 | 8.00 | 8.00 |
| threads_90s | 8.00 | 8.00 | 8.00 | 8.00 |
| threads_end | 7.00 | 7.00 | 7.00 | 7.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| top_threads | 7.00 | 7.00 | 7.00 | 7.00 |
| wakeups_per_s | 0.03 | 0.03 | 0.03 | 0.03 |
| wakeups_total | 1.00 | 1.00 | 1.00 | 1.00 |
| wakeups_window | 1.00 | 1.00 | 1.00 | 1.00 |
| window_s | 31.06 | 31.06 | 31.06 | 31.06 |

- the CPU window was 30 s, not the 5 minutes of gate T2a

## Gates

```text
FAIL  T1a: 42.00 MB is above the hard gate 40 MB (scenario idle-real; min 42.00 / median 42.00 / max 42.00)
warn  T1b: 41.00 MB is above the goal 40 MB (scenario idle-real; min 41.00 / median 41.00 / max 41.00)
skip  T1c: not measured
skip  T1d: not measured
skip  T1e: not measured
FAIL  T2a: 0.10 % is above the hard gate 0.05 % (scenario idle-real; min 0.10 / median 0.10 / max 0.10)
ok    T2b: 0.03 /s (scenario idle-real; min 0.03 / median 0.03 / max 0.03)
skip  T2c: not measured
warn  T2d: 10.00 threads is above the goal 9 threads (scenario idle-real; min 10.00 / median 10.00 / max 10.00)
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
