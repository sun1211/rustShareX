# Resource measurements

## idle-real

commit `6850a566`, macOS 27.3, Apple M1, 3 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1a | 38.00 | 40.00 | 41.00 | 41.00 |
| T1b | 38.00 | 40.00 | 41.00 | 41.00 |
| T2a | 0.00 | 0.00 | 0.03 | 0.03 |
| T2b | 0.00 | 0.00 | 0.03 | 0.03 |
| T2d | 9.00 | 9.00 | 10.00 | 10.00 |
| cpu_15s_ms | 290.00 | 330.00 | 370.00 | 370.00 |
| cpu_30s_ms | 290.00 | 330.00 | 370.00 | 370.00 |
| cpu_5s_ms | 290.00 | 330.00 | 370.00 | 370.00 |
| cpu_60s_ms | 300.00 | 330.00 | 370.00 | 370.00 |
| cpu_90s_ms | 320.00 | 350.00 | 390.00 | 390.00 |
| cpu_end_ms | 320.00 | 360.00 | 390.00 | 390.00 |
| cpu_window_ms | 0.00 | 0.00 | 10.00 | 10.00 |
| cpu_window_pct | 0.00 | 0.00 | 0.03 | 0.03 |
| fds_15s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_30s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_5s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_60s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_90s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_end | 44.00 | 44.00 | 44.00 | 44.00 |
| footprint_15s_mb | 38.00 | 40.00 | 41.00 | 41.00 |
| footprint_30s_mb | 38.00 | 40.00 | 41.00 | 41.00 |
| footprint_5s_mb | 38.00 | 40.00 | 41.00 | 41.00 |
| footprint_60s_mb | 38.00 | 40.00 | 41.00 | 41.00 |
| footprint_90s_mb | 38.00 | 40.00 | 41.00 | 41.00 |
| footprint_end_mb | 38.00 | 40.00 | 40.00 | 40.00 |
| malloc_large_15s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_30s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_5s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_60s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_90s_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| malloc_large_end_mb | 0.00 | 0.00 | 0.00 | 0.00 |
| power | 0.00 | 0.00 | 0.00 | 0.00 |
| rss_15s_mb | 113.30 | 117.67 | 117.91 | 117.91 |
| rss_30s_mb | 113.30 | 117.67 | 117.91 | 117.91 |
| rss_5s_mb | 113.34 | 117.86 | 118.11 | 118.11 |
| rss_60s_mb | 113.31 | 117.66 | 117.89 | 117.89 |
| rss_90s_mb | 113.31 | 117.67 | 117.86 | 117.86 |
| rss_end_mb | 113.30 | 116.70 | 117.66 | 117.66 |
| threads_15s | 9.00 | 9.00 | 10.00 | 10.00 |
| threads_30s | 9.00 | 9.00 | 10.00 | 10.00 |
| threads_5s | 11.00 | 14.00 | 14.00 | 14.00 |
| threads_60s | 8.00 | 8.00 | 9.00 | 9.00 |
| threads_90s | 8.00 | 8.00 | 9.00 | 9.00 |
| threads_end | 7.00 | 8.00 | 8.00 | 8.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| top_threads | 7.00 | 8.00 | 8.00 | 8.00 |
| wakeups_per_s | 0.00 | 0.00 | 0.03 | 0.03 |
| wakeups_total | 0.00 | 1.00 | 3.00 | 3.00 |
| wakeups_window | 0.00 | 0.00 | 1.00 | 1.00 |
| window_s | 30.96 | 31.00 | 31.02 | 31.02 |

- the CPU window was 30 s, not the 5 minutes of gate T2a

## Gates

```text
warn  T1a: 40.00 MB is above the goal 30 MB (scenario idle-real; min 38.00 / median 40.00 / max 41.00)
ok    T1b: 40.00 MB (scenario idle-real; min 38.00 / median 40.00 / max 41.00)
skip  T1c: not measured
skip  T1d: not measured
skip  T1e: not measured
ok    T2a: 0.00 % (scenario idle-real; min 0.00 / median 0.00 / max 0.03)
ok    T2b: 0.00 /s (scenario idle-real; min 0.00 / median 0.00 / max 0.03)
skip  T2c: not measured
ok    T2d: 9.00 threads (scenario idle-real; min 9.00 / median 9.00 / max 10.00)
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
