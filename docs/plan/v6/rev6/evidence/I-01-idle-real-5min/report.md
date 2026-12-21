# Resource measurements

## idle-real

commit `6850a566`, macOS 27.3, Apple M1, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1a | 40.00 | 40.00 | 41.00 | 41.00 |
| T1b | 40.00 | 41.00 | 41.00 | 41.00 |
| T2a | 0.00 | 0.00 | 0.01 | 0.01 |
| T2b | 0.00 | 0.01 | 0.01 | 0.01 |
| T2d | 9.00 | 9.00 | 9.00 | 9.00 |
| cpu_15s_ms | 320.00 | 330.00 | 410.00 | 410.00 |
| cpu_30s_ms | 320.00 | 410.00 | 470.00 | 470.00 |
| cpu_5s_ms | 310.00 | 330.00 | 410.00 | 410.00 |
| cpu_60s_ms | 320.00 | 410.00 | 570.00 | 570.00 |
| cpu_90s_ms | 330.00 | 420.00 | 590.00 | 590.00 |
| cpu_end_ms | 340.00 | 460.00 | 600.00 | 600.00 |
| cpu_window_ms | 10.00 | 10.00 | 40.00 | 40.00 |
| cpu_window_pct | 0.00 | 0.00 | 0.01 | 0.01 |
| fds_15s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_30s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_5s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_60s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_90s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_end | 44.00 | 44.00 | 44.00 | 44.00 |
| footprint_15s_mb | 40.00 | 40.00 | 41.00 | 41.00 |
| footprint_30s_mb | 40.00 | 40.00 | 41.00 | 41.00 |
| footprint_5s_mb | 40.00 | 41.00 | 41.00 | 41.00 |
| footprint_60s_mb | 40.00 | 40.00 | 41.00 | 41.00 |
| footprint_90s_mb | 40.00 | 40.00 | 40.00 | 40.00 |
| footprint_end_mb | 39.00 | 39.00 | 40.00 | 40.00 |
| malloc_large_15s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_30s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_5s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_60s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_90s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_end_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| power | 0.00 | 0.00 | 0.00 | 0.00 |
| rss_15s_mb | 108.50 | 108.91 | 109.17 | 109.17 |
| rss_30s_mb | 91.77 | 108.91 | 109.25 | 109.25 |
| rss_5s_mb | 108.70 | 109.08 | 109.47 | 109.47 |
| rss_60s_mb | 91.75 | 98.03 | 109.27 | 109.27 |
| rss_90s_mb | 81.58 | 98.95 | 108.17 | 108.17 |
| rss_end_mb | 81.14 | 82.05 | 85.84 | 85.84 |
| threads_15s | 9.00 | 9.00 | 9.00 | 9.00 |
| threads_30s | 8.00 | 9.00 | 9.00 | 9.00 |
| threads_5s | 14.00 | 14.00 | 14.00 | 14.00 |
| threads_60s | 7.00 | 8.00 | 8.00 | 8.00 |
| threads_90s | 8.00 | 9.00 | 9.00 | 9.00 |
| threads_end | 7.00 | 8.00 | 8.00 | 8.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| top_threads | 7.00 | 8.00 | 8.00 | 8.00 |
| wakeups_per_s | 0.00 | 0.01 | 0.01 | 0.01 |
| wakeups_total | 0.00 | 3.00 | 12.00 | 12.00 |
| wakeups_window | 0.00 | 2.00 | 3.00 | 3.00 |
| window_s | 300.77 | 300.83 | 300.94 | 300.94 |


## Gates

```text
warn  T1a: 40.00 MB is above the goal 30 MB (scenario idle-real; min 40.00 / median 40.00 / max 41.00)
warn  T1b: 41.00 MB is above the goal 40 MB (scenario idle-real; min 40.00 / median 41.00 / max 41.00)
skip  T1c: not measured
skip  T1d: not measured
skip  T1e: not measured
ok    T2a: 0.00 % (scenario idle-real; min 0.00 / median 0.00 / max 0.01)
ok    T2b: 0.01 /s (scenario idle-real; min 0.00 / median 0.01 / max 0.01)
skip  T2c: not measured
ok    T2d: 9.00 threads (scenario idle-real; min 9.00 / median 9.00 / max 9.00)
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
