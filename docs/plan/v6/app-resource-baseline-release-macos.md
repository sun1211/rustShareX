# Baseline of the release build `$BASE`, macOS (plan v6 card P4, row E-09)

**Build:** `$BASE` = the release build of commit `48df4d2a` (`signed/sharex-desktop`, 54,451,680 B unsigned), measured by the harness of `cargo xtask resource` of commit `67a1a49f`.

**Conditions of every number below.**

| | |
|---|---|
| Machine | Apple M1, macOS 27.3, `$BASE` run from `signed/sharex-desktop` (the e2e scenarios from a build of the same commit with `--profile e2e --features e2e`, 60,069,040 B) |
| Displays | **one**: DELL P2319H 1080 x 1920, scale 1.0, main. The 2560 x 1440 display of the earlier sessions was off (`preflight`: `displays=1`). The warm-up of `$BASE` grabs every display three times, so with two displays the early footprint is higher: on the evening of 2026-12-18, with both displays on, the same build read 100 to 101 MB at +5 s with 58 MB of Malloc Large (`E-12.md` §4); here, with one display, 74 MB with 31 MB |
| Keychain | not read: every run started with an empty `HOME` (`E-03.md` §5). The absolute numbers are those of a start without the settings secrets; the Keychain read adds to the start time of a real session |
| Quiet | pass 1 ran 01:51 to 04:02 and pass 2 to 05:08 on 2026-12-19; the last keyboard or mouse input before them was at about 00:10 and the next one at about 06:34 (`HIDIdleTime`), and no other build or test ran on the machine in between |
| Windows | `idle-real`, `idle-first-run`, `idle-tray`, `idle-window` use the harness's 5-minute window; the exception is `idle-matrix` (60 s windows, 12 launches, to bound the night) |
| Counts | latency scenarios 10 runs, the others 3 (the plan's rule); the e2e `soak-35` is the relative check of plan §1.1 (a 320 x 200 fake display, so small pictures), the release soak (RR-12) is not run on `$BASE` |


## 1. The rows of plan §1.2 today

| Gate | What | Hard / goal | Today: median [min .. max] of n | Verdict |
|---|---|---|---|---|
| T1a | physical footprint, tray idle (idle-real), +30 s to +5 min | 40 / 30 MB | **74** [57 .. 75] of 3 | above the hard gate |
| T1b | footprint at +5 s (idle-real) | 60 / 40 MB | **74** [74 .. 75] of 3 | above the hard gate |
| T1c | footprint growth after the session (soak, release build) | 3 / 1 MB | **226** [141 .. 307] of 3 | above the hard gate |
| T1d | footprint with the main window open, 90 s after the start (1x display) | 55 / 45 MB | **72** [58 .. 84] of 3 | above the hard gate |
| T2a | CPU share over the 5 minute window (idle-real) | 0.05 / 0.01 % | **0.1097** [0.1064 .. 0.1163] of 3 | above the hard gate |
| T2b | interrupt wake-ups per second (idle-real, real launch) | 1 / 0.2 /s | **1.58** [1.577 .. 1.82] of 3 | above the hard gate |
| T2d | threads at idle (idle-real) | 12 / 9 threads | **20** [20 .. 21] of 3 | above the hard gate |
| T3a | start to tray ready, p50 | 200 / 120 ms | **266** [242.2 .. 290.7] of 10 | above the hard gate |
| T3b | start to the first frame of the main window | 300 / 200 ms | **310.2** [290.2 .. 405.2] of 10 | above the hard gate |
| T3c | idle to active, UI down (second launch to first frame) | 200 / 150 ms | **145.2** [128.7 .. 168.8] of 10 | within |
| T3e | the real hotkey to the overlay's first frame, p50 | 250 / 200 ms | **246.7** [239.0 .. 249.9] of 20 (section 4) | within the hard gate by 3 ms (borderline, D12) **[Corrected 2026-12-19: the gate is 150 / 100 ms (plan v6 §1.2, `PLAN_v6_improve_resource_consume.md:192`); 246.7 ms is above it by 96.7 ms: FAIL. See the note under §4.]** |
| T3f | CPU time from the start to +5 s | 0.3 / 0.15 s | **0.31** [0.3 .. 0.34] of 10 | above the hard gate |
| T4a | stripped binary | 38 / 30 MB | **54.45** [54.45 .. 54.45] of 1 | above the hard gate |
| T4b-gzip | binary, gzip -9 | 17 / 14 MB | **23.24** [23.24 .. 23.24] of 1 | above the hard gate |
| T4b-xz | binary, xz -9e | 11 / 9 MB | **15.22** [15.22 .. 15.22] of 1 | above the hard gate |

Not measured by any scenario on this build, with the command that would: T1e (50 window cycles; needs design B), T2c (egui frames in 5 s; `ui.inspect` counter of the e2e build, card C2), T3d (idle to active from the UI-up linger; design B), T4c (the `.app` on disk: `cargo xtask resource --scenario size --app <ShareX.app>`, needs card R9-11).

## 2. A second run (reproduction within ±10 %)

| Gate | Pass 1 median | Pass 2 median | Difference | Within ±10 % |
|---|---|---|---|---|
| T1a | 74 | 74 | +0.0 % | yes |
| T1b | 74 | 74 | +0.0 % | yes |
| T2a | 0.1097 | 0.1064 | -3.0 % | yes |
| T2b | 1.58 | 2.03 | +28.5 % | NO |
| T2d | 20 | 20 | +0.0 % | yes |
| T3a | 266 | 254.9 | -4.2 % | yes |
| T3c | 145.2 | 175 | +20.5 % | NO |
| T3f | 0.31 | 0.32 | +3.2 % | yes |

Pass 2 repeated `start-silent` (10), `wake-main` (10), `idle-real`, `idle-tray` and `idle-first-run` (3 each) on the same build, after the rest of pass 1 and the RR-5 and `vmmap` runs, on the same quiet machine; its raw files are in `baseline-raw/pass2-*`. **Two rows are not within ±10 %** and are shown as they are: **T2b** (wake-ups per second, 1.58 then 2.03) and **T3c** (second launch to first frame, 145 then 175 ms). T2b counts `top`'s `IDLEW`, a counter of wake-ups out of an idle CPU, divided by 300 s: it moves with what else the machine does in those 5 minutes (the E-08 pairs of the evening read 0.01 to 0.04 per second for the same polling loop because another project's tests were running: `E-08.md` §4c); T3c is a 130 to 180 ms measurement of a window appearing, whose spread within one pass is 129 to 169 ms. Both stay above or near their gates in either pass (T2b above the hard gate of 1 per second in both; T3c within 200 ms in both), so no verdict changes. All the other rows reproduce to within 5 %.

## 3. `vmmap -summary` of idle-real against idle-tray at +100 s

`footprint -p` of `$BASE` at +100 s after the start, in the real launch (`-silent`) and in the diagnostic (`-silent -multi -NSAppSleepDisabled YES`), same seeded tray state, empty `HOME` (`scratchpad/vmmap_diff.zsh`, raw: `docs/plan/v6/baseline-raw/vmmap-*.txt`):

| Category | idle-real | idle-tray |
|---|---|---|
| Footprint (headline) | 57 MB (`vmmap`: 57.4M, peak 75.5M) | 57 MB (`vmmap`: 57.3M, peak 75.6M) |
| Malloc Small, dirty | 27 MB | 27 MB |
| Malloc Large, dirty | 15 MB | 15 MB |
| Malloc Metadata | 1072 KB | 1088 KB |
| IOSurface | 0 B | 0 B |
| TOTAL dirty / clean / reclaimable | 57 MB / 31 MB / 3264 KB | 57 MB / 31 MB / 3456 KB |

**Reading:** at +100 s the two states are the same to the megabyte in every category. Plan §2.2 reading 3 (about 10 MB outside Malloc Large that the real launch has and the diagnostic does not) is **not reproduced** on this build and in this condition. What stands out is the **27 MB of dirty Malloc Small**, which is the subject of card L8 (E-25), and 15 MB of Malloc Large that the warm-up and the system font leave resident (cards L7 and L6).


## 4. The real hotkey to the overlay (RR-5)

Twenty real presses of the region-capture hotkey (Ctrl+Option+1 posted with `inject 18 ca`), 3 s apart from an idle tray, each closed with Escape (`inject 53`), on `$BASE` (`scratchpad/rr5.zsh`, two sessions of ten); the time from the mark `hotkey_pressed` to the mark `overlay_first_frame` of each press (raw: `baseline-raw/rr5-base*-perf.txt`):

```
session 1: [239.0, 249.1, 241.9, 241.2, 247.9, 242.5, 247.6, 248.9, 247.3, 247.2]   p50 247.2  max 249.1
session 2: [248.5, 249.9, 244.9, 240.7, 242.4, 245.5, 245.7, 248.1, 246.9, 247.0]   p50 246.3  max 249.9
```

**T3e today: p50 246.7 ms (both sessions 247.2 and 246.3, 0.4 % apart)**, every press between 239 and 250 ms. The hard gate is 250 ms (goal 200 ms): the median is inside it by 3 ms and the slowest press is at it. The borderline rule (D12) applies: the limit does not move, and a median over it is a FAIL. The harness's own `wake-capture` (control channel, e2e build) reads 35 to 51 ms for the same step: it measures from the call to the overlay window's state, not from the key press (the key event, the hotkey thread and the screen grab are the rest). The saved images were not opened.

> **Correction 2026-12-19 (card F-01 of Rev 5, owner decision D15 "Not approved").** The paragraph above and the gate table judge T3e against 250 ms (goal 200 ms). Plan v6 §1.2 says **≤ 150 ms hard, ≤ 100 ms goal** (`PLAN_v6_improve_resource_consume.md:192`) and the budgets file has said so since its first commit (`c4013945`, `xtask/budgets/resource.toml`: `hard = 150.0`, `goal = 100.0`); no commit of that file ever held 250 for T3e (`git log -p -S250`: the only 250 is the T3a p95 in a comment). The 250 / 200 appears in this report's gate column and in no commit of the budgets file. Against the real gate the verdict of T3e is **FAIL**: p50 246.7 ms is 96.7 ms over the hard gate and the fastest of the 20 presses (239.0 ms) is 89 ms over. `cargo xtask resource --check` on the same presses exits 1 and names the gate (`rev5/evidence/F-01-check.txt`: `FAIL  T3e: 247.25 ms is above the hard gate 150 ms`). The old verdict line is kept above.

> **Second correction 2026-12-19 (card P-05 of Rev 5, row N-23).** The 246.7 ms of T3e was measured from `hotkey_pressed` to `overlay_first_frame`, and that mark was written when the overlay's windows were *built* (`OverlayWindows::announce`, called by `render_open` right after `build_shown`), not when a window drew content. The OS window of an overlay is made by a creation pass that draws nothing (`sx_ui_kit::viewport::show_immediate`, `render_creation_pass`), and its content is drawn by a later pass. So the number above stops **before** the window creation and the first draw: the real hotkey-to-first-frame time was longer by that part, and the verdict FAIL above can only get worse. Since P-05 the app writes `overlay_window_created` at the old point and `overlay_first_frame` at the end of the first pass that drew content (e2e test `a_region_capture_writes_the_six_capture_marks_in_order`, break-it in `rev5/logs/P-05-breakit-e2e.txt`). The baseline is not re-measured here: P-06 does it on a quiet machine, with the five intervals of card P-05.

> **Third note 2026-12-19 (card P-05 of Rev 5, real run on a release build of `4adcb05f`, tray state, two displays, 10 presses twice).** With the first frame marked after the first draw, `hotkey_pressed → overlay_first_frame` is **p50 397.6 ms** (min 386.9, max 415.7) and, in a second pass, **389.5 ms**; the gate is 150 ms. Of that, 101 ms is the delay between the OS callback and the bus event, 65 ms the creation of the overlay windows, 140 ms their first frame and 87 ms the grab. With the main window open the same binary gives 113.0 ms. Machine not quiet (owner decision S1); evidence `docs/plan/v6/rev5/evidence/P-05-t3e-split*.txt`. The E-09 figure of 246.7 ms stays above as the record of what was measured then.


## 5. The idle matrix (the verdict on C1)

The four launch variants of `idle-matrix`, three launches each, a **60 s** window (a deviation from the 5 minute default, to bound the night); each row is the median of its three launches.

| Arguments | CPU in the window | Wake-ups | Threads at +30 s |
|---|---|---|---|
| `-silent` | 0.0656 % | 0.25 /s | 0 |
| `-silent -NSAppSleepDisabled YES` | 0.0986 % | 1.58 /s | 0 |
| `-silent -multi` | 0.0000 % | 0.03 /s | 0 |
| `-silent -multi -NSAppSleepDisabled YES` | 0.0328 % | 0.00 /s | 0 |

> **Correction 2026-12-19 (card P-04 of Rev 5, finding G-14).** The last column of this table is wrong, not the app. `idle-matrix` samples the process at **+100 s** (`MATRIX_OFFSET`), so its results hold `threads_100s` and have no `threads_30s`; the hand-made table asked for the missing key and printed 0. The real values, medians of the three launches of each variant from `baseline-raw/pass1-idle-matrix.json` (min / median / max in brackets): `-silent` **20** [19 / 20 / 20], `-silent -NSAppSleepDisabled YES` **19** [19 / 19 / 20], `-silent -multi` **18** [18 / 18 / 18], `-silent -multi -NSAppSleepDisabled YES` **19** [18 / 19 / 19] threads at +100 s. All four are above the T2d hard gate of 12. The harness itself was right: `cargo xtask resource` writes the key for every variant and `report.md` prints it (test `idle_matrix_reports_threads_for_every_variant`). The old column is kept above.

**Verdict on card C1.** The variants with `-multi` (no single-instance loop) are at 0.0000 % and 0.03 wake-ups per second or 0.0328 % and 0.00 per second; the variants without it are at 0.0656 % and 0.0986 % and up to 1.58 wake-ups per second. The single-instance accept loop is therefore worth about **0.07 to 0.1 % of a core and about 1.5 wake-ups per second**: that is what `E-08` removed (its build reads 0.0033 % and 0.01 to 0.02 per second on the same quiet machine, `E-08.md` §4c). The App Nap switch alone changes the wake-up count (the OS coalesces timers), not the cause.


## 6. Per-scenario figures (first pass)

### idle-first-run

Raw file: `baseline-raw/pass1-idle-first-run.json`; 3 run(s).

| metric | min | median | max |
|---|---|---|---|
| cpu_15s_ms | 390 | 420 | 680 |
| cpu_30s_ms | 410 | 460 | 1100 |
| cpu_5s_ms | 380 | 400 | 520 |
| cpu_60s_ms | 510 | 510 | 1340 |
| cpu_90s_ms | 570 | 630 | 1360 |
| cpu_end_ms | 1690 | 2350 | 2530 |
| cpu_window_ms | 1120 | 1170 | 1720 |
| cpu_window_pct | 0.3723 | 0.3889 | 0.5718 |
| fds_15s | 45 | 45 | 45 |
| fds_30s | 45 | 45 | 45 |
| fds_5s | 45 | 45 | 45 |
| fds_60s | 45 | 45 | 45 |
| fds_90s | 45 | 45 | 45 |
| fds_end | 45 | 45 | 45 |
| footprint_15s_mb | 84 | 84 | 89 |
| footprint_30s_mb | 79 | 84 | 84 |
| footprint_5s_mb | 84 | 84 | 89 |
| footprint_60s_mb | 60 | 75 | 84 |
| footprint_90s_mb | 59 | 60 | 75 |
| footprint_end_mb | 60 | 60 | 64 |
| malloc_large_15s_mb | 31 | 31 | 31 |
| malloc_large_30s_mb | 23 | 31 | 31 |
| malloc_large_5s_mb | 31 | 31 | 31 |
| malloc_large_60s_mb | 7.516 | 23 | 31 |
| malloc_large_90s_mb | 7.516 | 7.516 | 23 |
| malloc_large_end_mb | 7.516 | 7.516 | 7.516 |
| power | 0.4 | 0.4 | 0.6 |
| rss_15s_mb | 157 | 157.1 | 158.5 |
| rss_30s_mb | 150.8 | 157.1 | 157.5 |
| rss_5s_mb | 157.3 | 157.4 | 158.4 |
| rss_60s_mb | 134.7 | 149.6 | 157.4 |
| rss_90s_mb | 134 | 134.7 | 149.9 |
| rss_end_mb | 132.8 | 133.2 | 133.5 |
| threads_15s | 20 | 20 | 25 |
| threads_30s | 20 | 22 | 25 |
| threads_5s | 26 | 26 | 26 |
| threads_60s | 20 | 21 | 24 |
| threads_90s | 19 | 20 | 21 |
| threads_end | 20 | 21 | 24 |
| top_cpu_pct | 0.3 | 0.3 | 0.5 |
| top_threads | 20 | 21 | 24 |
| wakeups_per_s | 0.8633 | 1.493 | 1.593 |
| wakeups_total | 266 | 599 | 609 |
| wakeups_window | 259 | 448 | 478 |
| window_s | 300.8 | 300.8 | 300.9 |

### idle-matrix

Raw file: `baseline-raw/pass1-idle-matrix.json`; 4 run(s).

| metric | min | median | max |
|---|---|---|---|
| cpu_100s_ms | 340 | 400 | 470 |
| cpu_end_ms | 350 | 435 | 520 |
| cpu_window_ms | 0 | 30 | 60 |
| cpu_window_pct | 0 | 0.04921 | 0.09858 |
| fds_100s | 43 | 43.5 | 44 |
| fds_end | 43 | 43.5 | 44 |
| footprint_100s_mb | 57 | 65 | 65 |
| footprint_end_mb | 49 | 53 | 65 |
| malloc_large_100s_mb | 15 | 23 | 23 |
| malloc_large_end_mb | 7.516 | 11.26 | 23 |
| power | 0 | 0.05 | 0.1 |
| rss_100s_mb | 127.1 | 139.4 | 144.3 |
| rss_end_mb | 126.6 | 131.4 | 144.3 |
| threads_100s | 18 | 19 | 20 |
| threads_end | 18 | 18.5 | 19 |
| top_cpu_pct | 0 | 0 | 0 |
| top_threads | 18 | 18.5 | 19 |
| wakeups_per_s | 0 | 0.1417 | 1.583 |
| wakeups_total | 2 | 82 | 230 |
| wakeups_window | 0 | 8.5 | 95 |
| window_s | 60.83 | 60.87 | 60.91 |

### idle-real

Raw file: `baseline-raw/pass1-idle-real.json`; 3 run(s).

| metric | min | median | max |
|---|---|---|---|
| T1a | 57 | 74 | 75 |
| T1b | 74 | 74 | 75 |
| T2a | 0.1064 | 0.1097 | 0.1163 |
| T2b | 1.577 | 1.58 | 1.82 |
| T2d | 20 | 20 | 21 |
| cpu_15s_ms | 330 | 350 | 370 |
| cpu_30s_ms | 350 | 360 | 400 |
| cpu_5s_ms | 320 | 330 | 350 |
| cpu_60s_ms | 380 | 390 | 420 |
| cpu_90s_ms | 420 | 440 | 450 |
| cpu_end_ms | 750 | 760 | 800 |
| cpu_window_ms | 320 | 330 | 350 |
| cpu_window_pct | 0.1064 | 0.1097 | 0.1163 |
| fds_15s | 44 | 44 | 44 |
| fds_30s | 44 | 44 | 44 |
| fds_5s | 44 | 44 | 44 |
| fds_60s | 44 | 44 | 44 |
| fds_90s | 44 | 44 | 44 |
| fds_end | 44 | 44 | 44 |
| footprint_15s_mb | 73 | 74 | 75 |
| footprint_30s_mb | 57 | 74 | 75 |
| footprint_5s_mb | 74 | 74 | 75 |
| footprint_60s_mb | 57 | 74 | 75 |
| footprint_90s_mb | 49 | 49 | 74 |
| footprint_end_mb | 48 | 49 | 49 |
| malloc_large_15s_mb | 31 | 31 | 31 |
| malloc_large_30s_mb | 15 | 31 | 31 |
| malloc_large_5s_mb | 31 | 31 | 31 |
| malloc_large_60s_mb | 15 | 31 | 31 |
| malloc_large_90s_mb | 7.516 | 7.516 | 31 |
| malloc_large_end_mb | 7.516 | 7.516 | 7.516 |
| power | 0.1 | 0.1 | 0.1 |
| rss_15s_mb | 151.5 | 151.8 | 152.9 |
| rss_30s_mb | 135.6 | 151.8 | 152.9 |
| rss_5s_mb | 151.8 | 152 | 153.1 |
| rss_60s_mb | 135.6 | 151.8 | 152.9 |
| rss_90s_mb | 127.7 | 129 | 151.8 |
| rss_end_mb | 126.5 | 126.7 | 129 |
| threads_15s | 20 | 20 | 21 |
| threads_30s | 20 | 20 | 21 |
| threads_5s | 25 | 25 | 25 |
| threads_60s | 20 | 20 | 21 |
| threads_90s | 19 | 19 | 20 |
| threads_end | 20 | 20 | 20 |
| top_cpu_pct | 0.1 | 0.1 | 0.1 |
| top_threads | 20 | 20 | 20 |
| wakeups_per_s | 1.577 | 1.58 | 1.82 |
| wakeups_total | 477 | 631 | 700 |
| wakeups_window | 473 | 474 | 546 |
| window_s | 300.8 | 300.9 | 300.9 |

### idle-tray

Raw file: `baseline-raw/pass1-idle-tray.json`; 3 run(s).

| metric | min | median | max |
|---|---|---|---|
| cpu_15s_ms | 310 | 340 | 340 |
| cpu_30s_ms | 310 | 340 | 350 |
| cpu_5s_ms | 300 | 340 | 340 |
| cpu_60s_ms | 310 | 350 | 360 |
| cpu_90s_ms | 310 | 350 | 390 |
| cpu_end_ms | 320 | 360 | 450 |
| cpu_window_ms | 10 | 10 | 60 |
| cpu_window_pct | 0.003324 | 0.003324 | 0.01994 |
| fds_15s | 43 | 43 | 43 |
| fds_30s | 43 | 43 | 43 |
| fds_5s | 43 | 43 | 43 |
| fds_60s | 43 | 43 | 43 |
| fds_90s | 43 | 43 | 43 |
| fds_end | 43 | 43 | 43 |
| footprint_15s_mb | 74 | 74 | 74 |
| footprint_30s_mb | 57 | 74 | 74 |
| footprint_5s_mb | 74 | 74 | 74 |
| footprint_60s_mb | 57 | 74 | 74 |
| footprint_90s_mb | 56 | 57 | 65 |
| footprint_end_mb | 48 | 49 | 57 |
| malloc_large_15s_mb | 31 | 31 | 31 |
| malloc_large_30s_mb | 15 | 31 | 31 |
| malloc_large_5s_mb | 31 | 31 | 31 |
| malloc_large_60s_mb | 15 | 31 | 31 |
| malloc_large_90s_mb | 15 | 15 | 23 |
| malloc_large_end_mb | 7.516 | 7.516 | 15 |
| power | 0 | 0 | 0 |
| rss_15s_mb | 151.6 | 151.9 | 152 |
| rss_30s_mb | 136 | 150.4 | 152 |
| rss_5s_mb | 151.8 | 152.1 | 152.3 |
| rss_60s_mb | 136 | 150.4 | 152 |
| rss_90s_mb | 135.9 | 136.1 | 142.7 |
| rss_end_mb | 102.5 | 127.1 | 134.8 |
| threads_15s | 18 | 19 | 19 |
| threads_30s | 18 | 19 | 19 |
| threads_5s | 24 | 24 | 24 |
| threads_60s | 18 | 19 | 19 |
| threads_90s | 18 | 19 | 19 |
| threads_end | 18 | 18 | 19 |
| top_cpu_pct | 0 | 0 | 0 |
| top_threads | 18 | 18 | 19 |
| wakeups_per_s | 0.003333 | 0.01 | 0.01333 |
| wakeups_total | 1 | 4 | 6 |
| wakeups_window | 1 | 3 | 4 |
| window_s | 300.8 | 300.9 | 300.9 |

### idle-window

Raw file: `baseline-raw/pass1-idle-window.json`; 3 run(s).

| metric | min | median | max |
|---|---|---|---|
| T1d | 58 | 72 | 84 |
| cpu_15s_ms | 340 | 470 | 1090 |
| cpu_30s_ms | 360 | 640 | 1210 |
| cpu_5s_ms | 320 | 330 | 670 |
| cpu_60s_ms | 390 | 1090 | 1320 |
| cpu_90s_ms | 520 | 1350 | 1560 |
| cpu_end_ms | 1220 | 1590 | 3140 |
| cpu_window_ms | 240 | 700 | 1580 |
| cpu_window_pct | 0.07977 | 0.2327 | 0.5249 |
| fds_15s | 45 | 45 | 48 |
| fds_30s | 45 | 45 | 48 |
| fds_5s | 45 | 45 | 48 |
| fds_60s | 45 | 45 | 48 |
| fds_90s | 45 | 45 | 48 |
| fds_end | 45 | 45 | 48 |
| footprint_15s_mb | 82 | 85 | 112 |
| footprint_30s_mb | 61 | 82 | 83 |
| footprint_5s_mb | 81 | 82 | 117 |
| footprint_60s_mb | 57 | 72 | 84 |
| footprint_90s_mb | 58 | 72 | 84 |
| footprint_end_mb | 57 | 57 | 69 |
| malloc_large_15s_mb | 31 | 31 | 58 |
| malloc_large_30s_mb | 7.516 | 30 | 31 |
| malloc_large_5s_mb | 31 | 31 | 58 |
| malloc_large_60s_mb | 7.516 | 23 | 30 |
| malloc_large_90s_mb | 7.516 | 23 | 30 |
| malloc_large_end_mb | 7.516 | 7.516 | 15 |
| power | 0.1 | 0.3 | 0.5 |
| rss_15s_mb | 155 | 155.5 | 191.8 |
| rss_30s_mb | 114.1 | 131.2 | 155.5 |
| rss_5s_mb | 154.6 | 155.7 | 191.9 |
| rss_60s_mb | 117.5 | 131.5 | 147.5 |
| rss_90s_mb | 115.2 | 131.7 | 148 |
| rss_end_mb | 104.3 | 112.3 | 131.9 |
| threads_15s | 19 | 21 | 22 |
| threads_30s | 19 | 20 | 22 |
| threads_5s | 25 | 25 | 25 |
| threads_60s | 19 | 19 | 23 |
| threads_90s | 19 | 21 | 23 |
| threads_end | 19 | 20 | 21 |
| top_cpu_pct | 0 | 0.2 | 0.5 |
| top_threads | 19 | 20 | 21 |
| wakeups_per_s | 0.48 | 2.323 | 2.37 |
| wakeups_total | 168 | 790 | 832 |
| wakeups_window | 144 | 697 | 711 |
| window_s | 300.9 | 300.9 | 301 |

### size

Raw file: `baseline-raw/pass1-size.json`; 1 run(s).

| metric | min | median | max |
|---|---|---|---|
| T4a | 54.45 | 54.45 | 54.45 |
| T4b-gzip | 23.24 | 23.24 | 23.24 |
| T4b-xz | 15.22 | 15.22 | 15.22 |
| binary_bytes | 54451680 | 54451680 | 54451680 |
| gzip_bytes | 23235672 | 23235672 | 23235672 |
| section___DATA.__bss_bytes | 10296 | 10296 | 10296 |
| section___DATA.__common_bytes | 7392 | 7392 | 7392 |
| section___DATA.__data_bytes | 225760 | 225760 | 225760 |
| section___DATA.__la_symbol_ptr_bytes | 4648 | 4648 | 4648 |
| section___DATA.__thread_bss_bytes | 776 | 776 | 776 |
| section___DATA.__thread_data_bytes | 376 | 376 | 376 |
| section___DATA.__thread_vars_bytes | 816 | 816 | 816 |
| section___DATA_CONST.__cfstring_bytes | 64 | 64 | 64 |
| section___DATA_CONST.__const_bytes | 1412288 | 1412288 | 1412288 |
| section___DATA_CONST.__got_bytes | 1336 | 1336 | 1336 |
| section___TEXT.__const_bytes | 14756168 | 14756168 | 14756168 |
| section___TEXT.__cstring_bytes | 398951 | 398951 | 398951 |
| section___TEXT.__eh_frame_bytes | 2764228 | 2764228 | 2764228 |
| section___TEXT.__gcc_except_tab_bytes | 1252464 | 1252464 | 1252464 |
| section___TEXT.__stub_helper_bytes | 6996 | 6996 | 6996 |
| section___TEXT.__stubs_bytes | 7020 | 7020 | 7020 |
| section___TEXT.__text_bytes | 31764416 | 31764416 | 31764416 |
| section___TEXT.__unwind_info_bytes | 490192 | 490192 | 490192 |
| segment___DATA_CONST_bytes | 1425408 | 1425408 | 1425408 |
| segment___DATA_bytes | 262144 | 262144 | 262144 |
| segment___LINKEDIT_bytes | 1327104 | 1327104 | 1327104 |
| segment___PAGEZERO_bytes | 4294967296 | 4294967296 | 4294967296 |
| segment___TEXT_bytes | 51462144 | 51462144 | 51462144 |
| xz_bytes | 15215772 | 15215772 | 15215772 |

> no `.app` bundle was given (`--app <path>`): T4c is not measured (needs card R9-11)

### soak-35

Raw file: `baseline-raw/pass1-soak-35.json`; 3 run(s).

| metric | min | median | max |
|---|---|---|---|
| growth_mb | 141 | 226 | 307 |
| s0_after_mb | 190 | 276 | 363 |
| s0_mb | 49 | 50 | 56 |

> e2e build, fake display 320x200: the pictures are small, so this is the count of captures and editor cycles, not the 1080p / 4K / 5760x2160 mix of plan §1.1 (the release build's real soak is recipe RR-12); the gate T1c is read on the release build

### start-silent

Raw file: `baseline-raw/pass1-start-silent.json`; 10 run(s).

| metric | min | median | max |
|---|---|---|---|
| T3a | 242.2 | 266 | 290.7 |
| T3f | 0.3 | 0.31 | 0.34 |
| cpu_5s_ms | 300 | 310 | 340 |
| mark_ms | 242.2 | 266 | 290.7 |

> one start before the runs was discarded: the first launch of a new binary is slow

### start-window

Raw file: `baseline-raw/pass1-start-window.json`; 10 run(s).

| metric | min | median | max |
|---|---|---|---|
| T3b | 290.2 | 310.2 | 405.2 |
| cpu_5s_ms | 300 | 325 | 360 |
| mark_ms | 290.2 | 310.2 | 405.2 |

> one start before the runs was discarded: the first launch of a new binary is slow

### wake-capture

Raw file: `baseline-raw/pass1-wake-capture.json`; 10 run(s).

| metric | min | median | max |
|---|---|---|---|
| overlay_ms_e2e | 34.88 | 40.78 | 51.63 |

> e2e build, fake display 320x200, engine command `capture.region`; regression only (the gate T3e is the real hotkey on the release build, card P4)

### wake-main

Raw file: `baseline-raw/pass1-wake-main.json`; 10 run(s).

| metric | min | median | max |
|---|---|---|---|
| T3c | 128.7 | 145.2 | 168.8 |
| second_launch_exit_code | 0 | 0 | 0 |
| second_launch_ms | 14.54 | 24.26 | 40.66 |
| wake_to_first_frame_ms | 128.7 | 145.2 | 168.8 |

> state measured: tray only, the main window never opened (the app today has no Down or linger state; the linger variant arrives with design B)

## 7. NOT VERIFIED, with the command

| Item | Command | Why not here |
|---|---|---|
| The numbers with two displays (the plan's machine) | the same scenarios with the 2560 x 1440 display on | that display is off (`preflight`: `displays=1`); `$BASE`'s warm-up grabs every display, so +5 s and the first 30 s are higher with two |
| The numbers with the Keychain read | `cargo xtask resource --scenario <s> --bin $HOME/sharex-v6-target/signed/sharex-desktop` with the real `HOME` (an approved build: one answer once) | every run here used an empty `HOME` |
| T1c on the release build (RR-12: 35 real captures, 90 s) | the recipe RR-12 | puts overlays on the screen for 5 minutes; the e2e relative soak is in section 6 (`soak-35`: +141, +226 and +307 MB with small pictures (T1c is 3 MB)) |
| T1e, T2c, T3d | design B (E-37 and later); `ui.inspect` frame counter after card C2 | do not exist on this build |
| Retina (T1d at 2x, T4c) | `cargo xtask resource --scenario idle-window` and `--scenario size --app <ShareX.app>` | no Retina display here; no `.app` before R9-11 |
| Windows, MDM | the owner's command packs (E-59) | not this machine |
