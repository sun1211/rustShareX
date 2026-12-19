# Evidence of the target verdict (tool output, verbatim)

Taken from the output of the commands run on 2026-12-19 on the release build `p-final` (commit `482e40c0`, 49,867,568 B). The raw files these were printed from are no
longer on this Mac (see `README.md` §6). Times are the Mac's local time.

## 1. Build

```
p-final 482e40c0 exit=0 427 s 49867568 B
```

## 2. Gate table of `$BASE` (E-09 pass 1), final session F1 and final session F2 (`verdict_table.py`)

Sessions: F1 = `start-silent:10 start-window:10 wake-main:10 size:1 idle-real:3 idle-window:3`, 14:30 to 15:14; F2 = the same list, 15:21 to 16:02.

```
| Gate | What | Hard / goal | $BASE | final 1 | final 2 | Verdict (every final session) |
|---|---|---|---|---|---|---|
| T1a | physical footprint, tray idle (idle-real), +30 s to +5 min | 40 / 30 MB | 74 [57..75] n=3 | 40 [40..44] n=3 | 40 [40..40] n=3 | PASS |
| T1b | footprint at +5 s (idle-real) | 60 / 40 MB | 74 [74..75] n=3 | 41 [41..41] n=3 | 40 [40..40] n=3 | PASS |
| T1c | footprint growth after the session (soak, release build) | 3 / 1 MB | 226 [141..307] n=3 | n/a | n/a | n/a |
| T1d | footprint with the main window open, 90 s after the start (1x display) | 55 / 45 MB | 72 [58..84] n=3 | 47 [47..53] n=3 | 47 [47..47] n=3 | PASS |
| T2a | CPU share over the 5 minute window (idle-real) | 0.05 / 0.01 % | 0.1097 [0.1064..0.1163] n=3 | 0.02658 [0.01994..0.05318] n=3 | 0.003324 [0.003323..0.07643] n=3 | PASS |
| T2b | interrupt wake-ups per second (idle-real, real launch) | 1 / 0.2 /s | 1.58 [1.577..1.82] n=3 | 0.003333 [0..0.003333] n=3 | 0.01 [0.003333..0.01] n=3 | PASS |
| T2d | threads at idle (idle-real) | 12 / 9 threads | 20 [20..21] n=3 | 9 [9..9] n=3 | 10 [9..10] n=3 | PASS |
| T3a | start to tray ready, p50 | 200 / 120 ms | 266 [242.2..290.7] n=10 | 212.6 [202.8..239.1] n=10 | 201.1 [189.6..246.2] n=10 | FAIL |
| T3b | start to the first frame of the main window | 300 / 200 ms | 310.2 [290.2..405.2] n=10 | 272.5 [239.2..304.3] n=10 | 273 [250.4..454.3] n=10 | PASS |
| T3c | idle to active, UI down (second launch to first frame) | 200 / 150 ms | 145.2 [128.7..168.8] n=10 | 155.1 [132.7..165.9] n=10 | 126 [124.1..137] n=10 | PASS |
| T3f | CPU time from the start to +5 s | 0.3 / 0.15 s | 0.31 [0.3..0.34] n=10 | 0.315 [0.31..0.32] n=10 | 0.315 [0.29..0.35] n=10 | FAIL |
| T4a | stripped binary | 38 / 30 MB | 54.45 [54.45..54.45] n=1 | 49.87 [49.87..49.87] n=1 | 49.87 [49.87..49.87] n=1 | FAIL |
| T4b-gzip | binary, gzip -9 | 17 / 14 MB | 23.24 [23.24..23.24] n=1 | 21.8 [21.8..21.8] n=1 | 21.8 [21.8..21.8] n=1 | FAIL |
| T4b-xz | binary, xz -9e | 11 / 9 MB | 15.22 [15.22..15.22] n=1 | 14.57 [14.57..14.57] n=1 | 14.57 [14.57..14.57] n=1 | FAIL |
```

Per-run T2a (CPU share, %) and T2b (wake-ups per second), the three `idle-real` runs of each session:

```
sessionF1 T2a runs [0.0532, 0.0199, 0.0266] T2b [0.003, 0.0, 0.003]
sessionF2 T2a runs [0.0764, 0.0033, 0.0033] T2b [0.003, 0.01, 0.01]
```

First run of session F1, `idle-real` run 1 (footprint, CPU and threads at the marks):

```
[idle-real run 1] +5s: footprint 41.0 MB, Malloc Large 0.0 MB, rss 117.3 MB, cpu 320 ms, threads 13, fds 44
[idle-real run 1] +15s: footprint 40.0 MB, Malloc Large 0.0 MB, rss 117.2 MB, cpu 320 ms, threads 9, fds 44
[idle-real run 1] +30s: footprint 40.0 MB, Malloc Large 0.0 MB, rss 117.2 MB, cpu 320 ms, threads 9, fds 44
[idle-real run 1] +60s: footprint 40.0 MB, Malloc Large 0.0 MB, rss 117.2 MB, cpu 320 ms, threads 8, fds 44
[idle-real run 1] +90s: footprint 41.0 MB, Malloc Large 0.0 MB, rss 117.3 MB, cpu 340 ms, threads 9, fds 44
[idle-real run 1] window 300.9 s: cpu 160 ms (0.0532 %), top cpu 0 %, wake-ups 1 in 300 s (0.00/s, 4 since the start), power 0
```

## 3. T1a pooled (borderline rule D12: 7 more `idle-real` runs with 20 s windows, footprint only)

```
sessionF1 3 [40.0, 40.0, 44.0]
sessionF2 3 [40.0, 40.0, 40.0]
sessionF2x 7 [40.0, 40.0, 40.0, 40.0, 40.0, 41.0, 41.0]
pooled T1a n= 13 median 40.0 min 40.0 max 44.0 over 40: 3
```

## 4. T3a pooled (borderline rule D12: 20 more `start-silent` runs)

```
sessionF1 10 median 212.6
sessionF2 10 median 201.1
sessionF3x 20 median 215.0
pooled T3a n= 40 median 212.9 p95 249.3 under 200: 6
```

## 5. T3e: RR-5, 20 real presses of the region-capture hotkey (`hotkey_pressed` to `overlay_first_frame`)

```
rr5-F1: presses answered: 20
ms per press: [246.1, 240.7, 248.4, 237.4, 234.3, 252.0, 235.6, 240.3, 237.1, 235.5, 148.1, 218.7, 230.0, 230.8, 235.8, 234.5, 231.8, 233.0, 232.0, 238.5]
first 246.1  median of the rest 235.5  p50 all 235.6  max 252.0

rr5-F2: presses answered: 20
ms per press: [237.5, 241.3, 233.0, 238.6, 236.4, 237.7, 237.0, 238.1, 236.1, 239.4, 237.8, 235.9, 232.0, 235.1, 236.2, 237.2, 236.6, 236.4, 236.1, 238.4]
first 237.5  median of the rest 236.6  p50 all 236.8  max 241.3
```

## 6. T2c and the e2e suites on the same tree (`cargo xtask e2e`, the Mac quiet for 908 s when it started)

```
$ cargo test --profile e2e -p sharex-desktop --features e2e --test app_lifecycle -- --test-threads=1
test result: ok. 51 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 104.90s
$ cargo test --profile e2e -p sharex-desktop --features e2e --test checklist_page -- --test-threads=1
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.63s
$ cargo test --profile e2e -p sharex-desktop --features e2e --test idle_frames -- --test-threads=1
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 27.54s
$ cargo test --profile e2e -p sharex-desktop --features e2e --test pipeline_flows -- --test-threads=1
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 12.93s
xtask e2e: 4 suite(s), 64 result(s), report apps/desktop/tests/e2e/E2E-REPORT.md updated
INPUT_DURING_RUN=270 of 970 samples (16:34:46)
```

(The input samples were mostly during the build that precedes the tests.) The workspace tests of the same tree: 655 targets, 5362 passed, 0 failed, 8 ignored.
