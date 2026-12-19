# Resource measurements

## idle-first-run

commit `b69cfcdb`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| cpu_15s_ms | 600.00 | 600.00 | 600.00 | 600.00 |
| cpu_30s_ms | 620.00 | 620.00 | 620.00 | 620.00 |
| cpu_5s_ms | 580.00 | 580.00 | 580.00 | 580.00 |
| cpu_60s_ms | 650.00 | 650.00 | 650.00 | 650.00 |
| cpu_90s_ms | 720.00 | 720.00 | 720.00 | 720.00 |
| cpu_end_ms | 790.00 | 790.00 | 790.00 | 790.00 |
| cpu_window_ms | 70.00 | 70.00 | 70.00 | 70.00 |
| cpu_window_pct | 0.12 | 0.12 | 0.12 | 0.12 |
| fds_15s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_30s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_5s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_60s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_90s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_end | 44.00 | 44.00 | 44.00 | 44.00 |
| footprint_15s_mb | 87.00 | 87.00 | 87.00 | 87.00 |
| footprint_30s_mb | 87.00 | 87.00 | 87.00 | 87.00 |
| footprint_5s_mb | 87.00 | 87.00 | 87.00 | 87.00 |
| footprint_60s_mb | 87.00 | 87.00 | 87.00 | 87.00 |
| footprint_90s_mb | 86.00 | 86.00 | 86.00 | 86.00 |
| footprint_end_mb | 70.00 | 70.00 | 70.00 | 70.00 |
| malloc_large_15s_mb | 34.00 | 34.00 | 34.00 | 34.00 |
| malloc_large_30s_mb | 34.00 | 34.00 | 34.00 | 34.00 |
| malloc_large_5s_mb | 34.00 | 34.00 | 34.00 | 34.00 |
| malloc_large_60s_mb | 34.00 | 34.00 | 34.00 | 34.00 |
| malloc_large_90s_mb | 34.00 | 34.00 | 34.00 | 34.00 |
| malloc_large_end_mb | 18.00 | 18.00 | 18.00 | 18.00 |
| power | 0.20 | 0.20 | 0.20 | 0.20 |
| rss_15s_mb | 159.94 | 159.94 | 159.94 | 159.94 |
| rss_30s_mb | 159.94 | 159.94 | 159.94 | 159.94 |
| rss_5s_mb | 160.28 | 160.28 | 160.28 | 160.28 |
| rss_60s_mb | 159.94 | 159.94 | 159.94 | 159.94 |
| rss_90s_mb | 160.11 | 160.11 | 160.11 | 160.11 |
| rss_end_mb | 144.22 | 144.22 | 144.22 | 144.22 |
| threads_15s | 19.00 | 19.00 | 19.00 | 19.00 |
| threads_30s | 19.00 | 19.00 | 19.00 | 19.00 |
| threads_5s | 26.00 | 26.00 | 26.00 | 26.00 |
| threads_60s | 19.00 | 19.00 | 19.00 | 19.00 |
| threads_90s | 19.00 | 19.00 | 19.00 | 19.00 |
| threads_end | 19.00 | 19.00 | 19.00 | 19.00 |
| top_cpu_pct | 0.10 | 0.10 | 0.10 | 0.10 |
| top_threads | 19.00 | 19.00 | 19.00 | 19.00 |
| wakeups_per_s | 2.12 | 2.12 | 2.12 | 2.12 |
| wakeups_total | 277.00 | 277.00 | 277.00 | 277.00 |
| wakeups_window | 127.00 | 127.00 | 127.00 | 127.00 |
| window_s | 60.75 | 60.75 | 60.75 | 60.75 |

- the CPU window was 60 s, not the 5 minutes of gate T2a

## idle-matrix

commit `b69cfcdb`, macOS 27.3, Apple M1, 4 run(s)

### -silent

| metric | min | median | max |
|---|---|---|---|
| cpu_100s_ms | 460.00 | 460.00 | 460.00 |
| cpu_end_ms | 530.00 | 530.00 | 530.00 |
| cpu_window_ms | 70.00 | 70.00 | 70.00 |
| cpu_window_pct | 0.12 | 0.12 | 0.12 |
| fds_100s | 43.00 | 43.00 | 43.00 |
| fds_end | 43.00 | 43.00 | 43.00 |
| footprint_100s_mb | 68.00 | 68.00 | 68.00 |
| footprint_end_mb | 68.00 | 68.00 | 68.00 |
| malloc_large_100s_mb | 26.00 | 26.00 | 26.00 |
| malloc_large_end_mb | 26.00 | 26.00 | 26.00 |
| power | 0.20 | 0.20 | 0.20 |
| rss_100s_mb | 146.30 | 146.30 | 146.30 |
| rss_end_mb | 146.30 | 146.30 | 146.30 |
| threads_100s | 20.00 | 20.00 | 20.00 |
| threads_end | 20.00 | 20.00 | 20.00 |
| top_cpu_pct | 0.10 | 0.10 | 0.10 |
| top_threads | 20.00 | 20.00 | 20.00 |
| wakeups_per_s | 2.20 | 2.20 | 2.20 |
| wakeups_total | 336.00 | 336.00 | 336.00 |
| wakeups_window | 132.00 | 132.00 | 132.00 |
| window_s | 60.78 | 60.78 | 60.78 |

### -silent -NSAppSleepDisabled YES

| metric | min | median | max |
|---|---|---|---|
| cpu_100s_ms | 490.00 | 490.00 | 490.00 |
| cpu_end_ms | 550.00 | 550.00 | 550.00 |
| cpu_window_ms | 60.00 | 60.00 | 60.00 |
| cpu_window_pct | 0.10 | 0.10 | 0.10 |
| fds_100s | 43.00 | 43.00 | 43.00 |
| fds_end | 43.00 | 43.00 | 43.00 |
| footprint_100s_mb | 51.00 | 51.00 | 51.00 |
| footprint_end_mb | 48.00 | 48.00 | 48.00 |
| malloc_large_100s_mb | 9.75 | 9.75 | 9.75 |
| malloc_large_end_mb | 7.52 | 7.52 | 7.52 |
| power | 0.20 | 0.20 | 0.20 |
| rss_100s_mb | 129.45 | 129.45 | 129.45 |
| rss_end_mb | 127.22 | 127.22 | 127.22 |
| threads_100s | 19.00 | 19.00 | 19.00 |
| threads_end | 19.00 | 19.00 | 19.00 |
| top_cpu_pct | 0.10 | 0.10 | 0.10 |
| top_threads | 19.00 | 19.00 | 19.00 |
| wakeups_per_s | 2.07 | 2.07 | 2.07 |
| wakeups_total | 300.00 | 300.00 | 300.00 |
| wakeups_window | 124.00 | 124.00 | 124.00 |
| window_s | 60.82 | 60.82 | 60.82 |

### -silent -multi

| metric | min | median | max |
|---|---|---|---|
| cpu_100s_ms | 360.00 | 360.00 | 360.00 |
| cpu_end_ms | 370.00 | 370.00 | 370.00 |
| cpu_window_ms | 10.00 | 10.00 | 10.00 |
| cpu_window_pct | 0.02 | 0.02 | 0.02 |
| fds_100s | 42.00 | 42.00 | 42.00 |
| fds_end | 42.00 | 42.00 | 42.00 |
| footprint_100s_mb | 67.00 | 67.00 | 67.00 |
| footprint_end_mb | 51.00 | 51.00 | 51.00 |
| malloc_large_100s_mb | 26.00 | 26.00 | 26.00 |
| malloc_large_end_mb | 9.75 | 9.75 | 9.75 |
| power | 0.00 | 0.00 | 0.00 |
| rss_100s_mb | 146.36 | 146.36 | 146.36 |
| rss_end_mb | 130.47 | 130.47 | 130.47 |
| threads_100s | 18.00 | 18.00 | 18.00 |
| threads_end | 18.00 | 18.00 | 18.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.00 |
| top_threads | 18.00 | 18.00 | 18.00 |
| wakeups_per_s | 0.00 | 0.00 | 0.00 |
| wakeups_total | 2.00 | 2.00 | 2.00 |
| wakeups_window | 0.00 | 0.00 | 0.00 |
| window_s | 60.77 | 60.77 | 60.77 |

### -silent -multi -NSAppSleepDisabled YES

| metric | min | median | max |
|---|---|---|---|
| cpu_100s_ms | 370.00 | 370.00 | 370.00 |
| cpu_end_ms | 370.00 | 370.00 | 370.00 |
| cpu_window_ms | 0.00 | 0.00 | 0.00 |
| cpu_window_pct | 0.00 | 0.00 | 0.00 |
| fds_100s | 42.00 | 42.00 | 42.00 |
| fds_end | 42.00 | 42.00 | 42.00 |
| footprint_100s_mb | 51.00 | 51.00 | 51.00 |
| footprint_end_mb | 48.00 | 48.00 | 48.00 |
| malloc_large_100s_mb | 9.75 | 9.75 | 9.75 |
| malloc_large_end_mb | 7.52 | 7.52 | 7.52 |
| power | 0.00 | 0.00 | 0.00 |
| rss_100s_mb | 129.19 | 129.19 | 129.19 |
| rss_end_mb | 126.95 | 126.95 | 126.95 |
| threads_100s | 19.00 | 19.00 | 19.00 |
| threads_end | 19.00 | 19.00 | 19.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.00 |
| top_threads | 19.00 | 19.00 | 19.00 |
| wakeups_per_s | 0.00 | 0.00 | 0.00 |
| wakeups_total | 6.00 | 6.00 | 6.00 |
| wakeups_window | 0.00 | 0.00 | 0.00 |
| window_s | 60.81 | 60.81 | 60.81 |


## idle-real

commit `b69cfcdb`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1a | 51.00 | 51.00 | 51.00 | 51.00 |
| T1b | 51.00 | 51.00 | 51.00 | 51.00 |
| T2a | 0.31 | 0.31 | 0.31 | 0.31 |
| T2b | 0.65 | 0.65 | 0.65 | 0.65 |
| T2d | 22.00 | 22.00 | 22.00 | 22.00 |
| cpu_15s_ms | 470.00 | 470.00 | 470.00 | 470.00 |
| cpu_30s_ms | 490.00 | 490.00 | 490.00 | 490.00 |
| cpu_5s_ms | 460.00 | 460.00 | 460.00 | 460.00 |
| cpu_60s_ms | 520.00 | 520.00 | 520.00 | 520.00 |
| cpu_90s_ms | 730.00 | 730.00 | 730.00 | 730.00 |
| cpu_end_ms | 1650.00 | 1650.00 | 1650.00 | 1650.00 |
| cpu_window_ms | 920.00 | 920.00 | 920.00 | 920.00 |
| cpu_window_pct | 0.31 | 0.31 | 0.31 | 0.31 |
| fds_15s | 43.00 | 43.00 | 43.00 | 43.00 |
| fds_30s | 43.00 | 43.00 | 43.00 | 43.00 |
| fds_5s | 43.00 | 43.00 | 43.00 | 43.00 |
| fds_60s | 43.00 | 43.00 | 43.00 | 43.00 |
| fds_90s | 43.00 | 43.00 | 43.00 | 43.00 |
| fds_end | 43.00 | 43.00 | 43.00 | 43.00 |
| footprint_15s_mb | 51.00 | 51.00 | 51.00 | 51.00 |
| footprint_30s_mb | 51.00 | 51.00 | 51.00 | 51.00 |
| footprint_5s_mb | 51.00 | 51.00 | 51.00 | 51.00 |
| footprint_60s_mb | 51.00 | 51.00 | 51.00 | 51.00 |
| footprint_90s_mb | 51.00 | 51.00 | 51.00 | 51.00 |
| footprint_end_mb | 49.00 | 49.00 | 49.00 | 49.00 |
| malloc_large_15s_mb | 9.75 | 9.75 | 9.75 | 9.75 |
| malloc_large_30s_mb | 9.75 | 9.75 | 9.75 | 9.75 |
| malloc_large_5s_mb | 9.75 | 9.75 | 9.75 | 9.75 |
| malloc_large_60s_mb | 9.75 | 9.75 | 9.75 | 9.75 |
| malloc_large_90s_mb | 9.75 | 9.75 | 9.75 | 9.75 |
| malloc_large_end_mb | 7.52 | 7.52 | 7.52 | 7.52 |
| power | 0.30 | 0.30 | 0.30 | 0.30 |
| rss_15s_mb | 129.33 | 129.33 | 129.33 | 129.33 |
| rss_30s_mb | 129.33 | 129.33 | 129.33 | 129.33 |
| rss_5s_mb | 129.52 | 129.52 | 129.52 | 129.52 |
| rss_60s_mb | 96.92 | 96.92 | 96.92 | 96.92 |
| rss_90s_mb | 102.30 | 102.30 | 102.30 | 102.30 |
| rss_end_mb | 37.64 | 37.64 | 37.64 | 37.64 |
| threads_15s | 21.00 | 21.00 | 21.00 | 21.00 |
| threads_30s | 21.00 | 21.00 | 21.00 | 21.00 |
| threads_5s | 25.00 | 25.00 | 25.00 | 25.00 |
| threads_60s | 21.00 | 21.00 | 21.00 | 21.00 |
| threads_90s | 20.00 | 20.00 | 20.00 | 20.00 |
| threads_end | 22.00 | 22.00 | 22.00 | 22.00 |
| top_cpu_pct | 0.30 | 0.30 | 0.30 | 0.30 |
| top_threads | 22.00 | 22.00 | 22.00 | 22.00 |
| wakeups_per_s | 0.65 | 0.65 | 0.65 | 0.65 |
| wakeups_total | 347.00 | 347.00 | 347.00 | 347.00 |
| wakeups_window | 194.00 | 194.00 | 194.00 | 194.00 |
| window_s | 300.82 | 300.82 | 300.82 | 300.82 |


## idle-tray

commit `b69cfcdb`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| cpu_15s_ms | 1300.00 | 1300.00 | 1300.00 | 1300.00 |
| cpu_30s_ms | 1300.00 | 1300.00 | 1300.00 | 1300.00 |
| cpu_5s_ms | 830.00 | 830.00 | 830.00 | 830.00 |
| cpu_60s_ms | 1670.00 | 1670.00 | 1670.00 | 1670.00 |
| cpu_90s_ms | 1730.00 | 1730.00 | 1730.00 | 1730.00 |
| cpu_end_ms | 1730.00 | 1730.00 | 1730.00 | 1730.00 |
| cpu_window_ms | 0.00 | 0.00 | 0.00 | 0.00 |
| cpu_window_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| fds_15s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_30s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_5s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_60s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_90s | 42.00 | 42.00 | 42.00 | 42.00 |
| fds_end | 42.00 | 42.00 | 42.00 | 42.00 |
| footprint_15s_mb | 50.00 | 50.00 | 50.00 | 50.00 |
| footprint_30s_mb | 50.00 | 50.00 | 50.00 | 50.00 |
| footprint_5s_mb | 50.00 | 50.00 | 50.00 | 50.00 |
| footprint_60s_mb | 50.00 | 50.00 | 50.00 | 50.00 |
| footprint_90s_mb | 48.00 | 48.00 | 48.00 | 48.00 |
| footprint_end_mb | 48.00 | 48.00 | 48.00 | 48.00 |
| malloc_large_15s_mb | 9.75 | 9.75 | 9.75 | 9.75 |
| malloc_large_30s_mb | 9.75 | 9.75 | 9.75 | 9.75 |
| malloc_large_5s_mb | 9.75 | 9.75 | 9.75 | 9.75 |
| malloc_large_60s_mb | 9.75 | 9.75 | 9.75 | 9.75 |
| malloc_large_90s_mb | 7.52 | 7.52 | 7.52 | 7.52 |
| malloc_large_end_mb | 7.52 | 7.52 | 7.52 | 7.52 |
| power | 0.00 | 0.00 | 0.00 | 0.00 |
| rss_15s_mb | 130.20 | 130.20 | 130.20 | 130.20 |
| rss_30s_mb | 108.00 | 108.00 | 108.00 | 108.00 |
| rss_5s_mb | 130.45 | 130.45 | 130.45 | 130.45 |
| rss_60s_mb | 108.16 | 108.16 | 108.16 | 108.16 |
| rss_90s_mb | 108.38 | 108.38 | 108.38 | 108.38 |
| rss_end_mb | 108.38 | 108.38 | 108.38 | 108.38 |
| threads_15s | 21.00 | 21.00 | 21.00 | 21.00 |
| threads_30s | 21.00 | 21.00 | 21.00 | 21.00 |
| threads_5s | 24.00 | 24.00 | 24.00 | 24.00 |
| threads_60s | 21.00 | 21.00 | 21.00 | 21.00 |
| threads_90s | 21.00 | 21.00 | 21.00 | 21.00 |
| threads_end | 21.00 | 21.00 | 21.00 | 21.00 |
| top_cpu_pct | 0.00 | 0.00 | 0.00 | 0.00 |
| top_threads | 21.00 | 21.00 | 21.00 | 21.00 |
| wakeups_per_s | 1.39 | 1.39 | 1.39 | 1.39 |
| wakeups_window | 15.00 | 15.00 | 15.00 | 15.00 |
| window_s | 10.79 | 10.79 | 10.79 | 10.79 |

- the CPU window was 10 s, not the 5 minutes of gate T2a

## idle-window

commit `b69cfcdb`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T1d | 56.00 | 56.00 | 56.00 | 56.00 |
| cpu_15s_ms | 320.00 | 320.00 | 320.00 | 320.00 |
| cpu_30s_ms | 340.00 | 340.00 | 340.00 | 340.00 |
| cpu_5s_ms | 300.00 | 300.00 | 300.00 | 300.00 |
| cpu_60s_ms | 370.00 | 370.00 | 370.00 | 370.00 |
| cpu_90s_ms | 420.00 | 420.00 | 420.00 | 420.00 |
| cpu_end_ms | 490.00 | 490.00 | 490.00 | 490.00 |
| cpu_window_ms | 70.00 | 70.00 | 70.00 | 70.00 |
| cpu_window_pct | 0.12 | 0.12 | 0.12 | 0.12 |
| fds_15s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_30s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_5s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_60s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_90s | 44.00 | 44.00 | 44.00 | 44.00 |
| fds_end | 44.00 | 44.00 | 44.00 | 44.00 |
| footprint_15s_mb | 83.00 | 83.00 | 83.00 | 83.00 |
| footprint_30s_mb | 83.00 | 83.00 | 83.00 | 83.00 |
| footprint_5s_mb | 83.00 | 83.00 | 83.00 | 83.00 |
| footprint_60s_mb | 83.00 | 83.00 | 83.00 | 83.00 |
| footprint_90s_mb | 56.00 | 56.00 | 56.00 | 56.00 |
| footprint_end_mb | 55.00 | 55.00 | 55.00 | 55.00 |
| malloc_large_15s_mb | 34.00 | 34.00 | 34.00 | 34.00 |
| malloc_large_30s_mb | 34.00 | 34.00 | 34.00 | 34.00 |
| malloc_large_5s_mb | 34.00 | 34.00 | 34.00 | 34.00 |
| malloc_large_60s_mb | 34.00 | 34.00 | 34.00 | 34.00 |
| malloc_large_90s_mb | 7.52 | 7.52 | 7.52 | 7.52 |
| malloc_large_end_mb | 7.52 | 7.52 | 7.52 | 7.52 |
| power | 0.10 | 0.10 | 0.10 | 0.10 |
| rss_15s_mb | 137.14 | 137.14 | 137.14 | 137.14 |
| rss_30s_mb | 136.14 | 136.14 | 136.14 | 136.14 |
| rss_5s_mb | 157.53 | 157.53 | 157.53 | 157.53 |
| rss_60s_mb | 136.14 | 136.14 | 136.14 | 136.14 |
| rss_90s_mb | 121.17 | 121.17 | 121.17 | 121.17 |
| rss_end_mb | 121.17 | 121.17 | 121.17 | 121.17 |
| threads_15s | 20.00 | 20.00 | 20.00 | 20.00 |
| threads_30s | 20.00 | 20.00 | 20.00 | 20.00 |
| threads_5s | 25.00 | 25.00 | 25.00 | 25.00 |
| threads_60s | 20.00 | 20.00 | 20.00 | 20.00 |
| threads_90s | 19.00 | 19.00 | 19.00 | 19.00 |
| threads_end | 19.00 | 19.00 | 19.00 | 19.00 |
| top_cpu_pct | 0.10 | 0.10 | 0.10 | 0.10 |
| top_threads | 19.00 | 19.00 | 19.00 | 19.00 |
| wakeups_per_s | 1.73 | 1.73 | 1.73 | 1.73 |
| wakeups_total | 311.00 | 311.00 | 311.00 | 311.00 |
| wakeups_window | 104.00 | 104.00 | 104.00 | 104.00 |
| window_s | 60.81 | 60.81 | 60.81 | 60.81 |

- the CPU window was 60 s, not the 5 minutes of gate T2a

## size

commit `b69cfcdb`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T4a | 54.43 | 54.43 | 54.43 | 54.43 |
| T4b-gzip | 23.23 | 23.23 | 23.23 | 23.23 |
| T4b-xz | 15.21 | 15.21 | 15.21 | 15.21 |
| binary_bytes | 54434672.00 | 54434672.00 | 54434672.00 | 54434672.00 |
| gzip_bytes | 23231851.00 | 23231851.00 | 23231851.00 | 23231851.00 |
| section___DATA.__bss_bytes | 10296.00 | 10296.00 | 10296.00 | 10296.00 |
| section___DATA.__common_bytes | 7392.00 | 7392.00 | 7392.00 | 7392.00 |
| section___DATA.__data_bytes | 225632.00 | 225632.00 | 225632.00 | 225632.00 |
| section___DATA.__la_symbol_ptr_bytes | 4648.00 | 4648.00 | 4648.00 | 4648.00 |
| section___DATA.__thread_bss_bytes | 776.00 | 776.00 | 776.00 | 776.00 |
| section___DATA.__thread_data_bytes | 376.00 | 376.00 | 376.00 | 376.00 |
| section___DATA.__thread_vars_bytes | 816.00 | 816.00 | 816.00 | 816.00 |
| section___DATA_CONST.__cfstring_bytes | 64.00 | 64.00 | 64.00 | 64.00 |
| section___DATA_CONST.__const_bytes | 1411904.00 | 1411904.00 | 1411904.00 | 1411904.00 |
| section___DATA_CONST.__got_bytes | 1336.00 | 1336.00 | 1336.00 | 1336.00 |
| section___TEXT.__const_bytes | 14756168.00 | 14756168.00 | 14756168.00 | 14756168.00 |
| section___TEXT.__cstring_bytes | 398902.00 | 398902.00 | 398902.00 | 398902.00 |
| section___TEXT.__eh_frame_bytes | 2762660.00 | 2762660.00 | 2762660.00 | 2762660.00 |
| section___TEXT.__gcc_except_tab_bytes | 1252060.00 | 1252060.00 | 1252060.00 | 1252060.00 |
| section___TEXT.__stub_helper_bytes | 6996.00 | 6996.00 | 6996.00 | 6996.00 |
| section___TEXT.__stubs_bytes | 7020.00 | 7020.00 | 7020.00 | 7020.00 |
| section___TEXT.__text_bytes | 31757824.00 | 31757824.00 | 31757824.00 | 31757824.00 |
| section___TEXT.__unwind_info_bytes | 489984.00 | 489984.00 | 489984.00 | 489984.00 |
| segment___DATA_CONST_bytes | 1425408.00 | 1425408.00 | 1425408.00 | 1425408.00 |
| segment___DATA_bytes | 262144.00 | 262144.00 | 262144.00 | 262144.00 |
| segment___LINKEDIT_bytes | 1327104.00 | 1327104.00 | 1327104.00 | 1327104.00 |
| segment___PAGEZERO_bytes | 4294967296.00 | 4294967296.00 | 4294967296.00 | 4294967296.00 |
| segment___TEXT_bytes | 51445760.00 | 51445760.00 | 51445760.00 | 51445760.00 |
| xz_bytes | 15213968.00 | 15213968.00 | 15213968.00 | 15213968.00 |

- no `.app` bundle was given (`--app <path>`): T4c is not measured (needs card R9-11)

## soak-35

commit `b69cfcdb`, macOS 27.3, Apple M1, 1 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| growth_mb | 201.00 | 201.00 | 201.00 | 201.00 |
| s0_after_mb | 251.00 | 251.00 | 251.00 | 251.00 |
| s0_mb | 50.00 | 50.00 | 50.00 | 50.00 |

- e2e build, fake display 320x200: the pictures are small, so this is the count of captures and editor cycles, not the 1080p / 4K / 5760x2160 mix of plan §1.1 (the release build's real soak is recipe RR-12); the gate T1c is read on the release build

## start-silent

commit `b69cfcdb`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3a | n/m | n/m | n/m | n/m |
| T3f | 0.32 | 0.33 | 0.35 | 0.35 |
| cpu_5s_ms | 320.00 | 330.00 | 350.00 | 350.00 |
| mark_ms | n/m | n/m | n/m | n/m |

- one start before the runs was discarded: the first launch of a new binary is slow
- the build wrote no `tray_ready` mark in 10 of 10 run(s) within 5 s (SHAREX_PERF=1 and SHAREX_PERF_FILE were set): that latency is not measured (card P2 adds the marks)

## start-window

commit `b69cfcdb`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3b | n/m | n/m | n/m | n/m |
| cpu_5s_ms | 310.00 | 310.00 | 330.00 | 330.00 |
| mark_ms | n/m | n/m | n/m | n/m |

- one start before the runs was discarded: the first launch of a new binary is slow
- the build wrote no `main_window_first_frame` mark in 10 of 10 run(s) within 5 s (SHAREX_PERF=1 and SHAREX_PERF_FILE were set): that latency is not measured (card P2 adds the marks)

## wake-capture

commit `b69cfcdb`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| overlay_ms_e2e | 37.58 | 54.09 | 59.81 | 59.81 |

- e2e build, fake display 320x200, engine command `capture.region`; regression only (the gate T3e is the real hotkey on the release build, card P4)

## wake-main

commit `b69cfcdb`, macOS 27.3, Apple M1, 10 run(s)

| metric | min | median | p95 | max |
|---|---|---|---|---|
| T3c | n/m | n/m | n/m | n/m |
| second_launch_exit_code | 0.00 | 0.00 | 0.00 | 0.00 |
| second_launch_ms | 33.87 | 45.98 | 60.19 | 60.19 |
| wake_to_first_frame_ms | n/m | n/m | n/m | n/m |

- state measured: tray only, the main window never opened (the app today has no Down or linger state; the linger variant arrives with design B)
- the build wrote no `main_window_first_frame` mark in 10 of 10 run(s): the wake latency is not measured (card P2 adds the marks)

## Gates

```text
FAIL  T1a: 51.00 MB is above the hard gate 40 MB (scenario idle-real)
warn  T1b: 51.00 MB is above the goal 40 MB (scenario idle-real)
skip  T1c: not measured
FAIL  T1d: 56.00 MB is above the hard gate 55 MB (scenario idle-window)
skip  T1e: not measured
FAIL  T2a: 0.31 % is above the hard gate 0.05 % (scenario idle-real)
warn  T2b: 0.65 /s is above the goal 0.2 /s (scenario idle-real)
skip  T2c: not measured
FAIL  T2d: 22.00 threads is above the hard gate 12 threads (scenario idle-real)
skip  T3a: not measured
skip  T3b: not measured
skip  T3c: not measured
skip  T3d: not measured
skip  T3e: not measured
FAIL  T3f: 0.33 s is above the hard gate 0.3 s (scenario start-silent)
FAIL  T4a: 54.43 MB is above the hard gate 38 MB (scenario size)
FAIL  T4b-gzip: 23.23 MB is above the hard gate 17 MB (scenario size)
FAIL  T4b-xz: 15.21 MB is above the hard gate 11 MB (scenario size)
skip  T4c: not measured
ok    T4d: 54.43 MB (scenario size)
```
