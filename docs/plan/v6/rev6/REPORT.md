# Revision 6 report (render on demand)

One section per card, in the order they were done. Each section: criteria, method, command, verbatim output or the log that holds it, verdict and why, what was assumed, what is open. Logs are in `logs/`, larger evidence in `evidence/`. Dates are 2026-12-20, macOS 27.3, Apple M1. The load of the machine is information next to every number (rule N1).

---

## R-01 · Repaint audit: every source, one stopped per commit

**State: DONE.** Commits `a4e266cd` (A8), `4c1272f6` (C16), `f9de8b08` (C14), `d8da7c59` (C15), `ac2c3971` (C13), `3755b37f` (the e2e cases and N-31). The covered-window leak found on the way is **not** fixed here: it is card U-05, PARKED (QUESTIONS §C).

**Criteria (plan RC1, RC3, T2c).** (1) Every `request_repaint*` source of the app is listed with a verdict. (2) A source that fires while nothing on screen changes is stopped, one per commit, each with a test that is red before and green after. (3) An e2e case per leak counts the passes of an idle window and finds 0. (4) A real release run in the named state (a tool window open and idle), before and after, in one session, with the app log scanned.

**Method 1: the audit.** `evidence/R-01-sources.txt` lists 42 sources (A shell and kit, B main window and app, C feature windows), each with file:line, what fires it, whether the screen changes, and a verdict. Five LEAK entries (eight windows): A8 (the determinate `progress_bar` asked for a frame every 1.0 s, in the **main window**), C13 (network monitor, 1 s), C14 (auto-capture, 200 ms), C15 (scrolling capture, 250 ms in two windows), C16 (four video tool windows, 200 ms). C12 (mouse overlay, 16 ms) is kept: it is an animation by design (RC3).

**Finding that unblocks U-05.** The 1000 ms request of the main window that rev5 could not trace is A8: `widgets::progress_bar` called `request_repaint_after_secs(1.0)` for every determinate bar (the task tile of an upload that only waits).

**Method 2: red first, then green, then break-it.**

| Source | Red (before the change) | Green | Break-it (change undone, red again, restored) |
|---|---|---|---|
| A8 | `logs/R-01-A8-red.txt`: `a_determinate_progress_bar_asks_for_no_frame ... FAILED`, `a bar that only waits for a result asked for a frame after 1s` | `logs/R-01-A8-green.txt`: `test result: ok. 6 passed` | `logs/R-01-A8-breakit.txt`: same test FAILED, `restored identical` |
| C15 | `logs/R-01-C15-red.txt`: `error[E0599]: no method named set_waker found for struct Arc<ScrollingHub>` | `logs/R-01-C15-green.txt`: `test result: ok. 2 passed` (`hub_waker.rs`) | e2e break-it below |
| C13, C14, C15 (window), C16 | `logs/R-01-e2e-red.txt`: `test result: FAILED. 2 passed; 9 failed`, e.g. 80 passes in 4 s for each video tool window and auto-capture, 684 for scrolling, 32 for the network monitor | `logs/R-01-e2e-final3.txt`: `test result: ok. 9 passed; 0 failed; 2 ignored` | `logs/R-01-C-breakit2.txt`: the seven fixes undone: `test result: FAILED. 2 passed; 7 failed`, `did not rest for 2s within 20s: 400 passes in that time`, then `restored identical (7 files, diff -q empty)`. First break-it with the first version of the helper: `logs/R-01-C-breakit.txt`, `80 passes in 4 s` per window |

**Method 3: e2e on the real app (`--features e2e`, real windows and GPU).** Cases in `apps/desktop/tests/e2e/idle_frames.rs`: a task that waits for its upload, and the idle thumbnailer, converter, trimmer, GIF trimmer, Auto Capture, scrolling capture (after a finished run) and the paused network monitor. A window is counted after nothing has drawn for 2 s in a row (3 s for the monitor), then 4 s are counted. Command: `CARGO_TARGET_DIR=$HOME/sharex-rev5/target-dev CARGO_INCREMENTAL=0 cargo xtask e2e --suite idle_frames`. Output (`logs/R-01-e2e-final3.txt`, load before `3.98 6.46 6.71`, after `8.80 9.44 9.14`):

```
test a_task_that_waits_for_its_upload_draws_no_frames ... ok
test five_seconds_after_start_no_frame_is_drawn ... ok
test the_idle_auto_capture_window_draws_no_frames ... ok
test the_idle_gif_trimmer_draws_no_frames ... ok
test the_idle_scrolling_capture_window_draws_no_frames ... ok
test the_idle_video_converter_draws_no_frames ... ok
test the_idle_video_thumbnailer_draws_no_frames ... ok
test the_idle_video_trimmer_draws_no_frames ... ok
test the_paused_network_monitor_draws_no_frames ... ok
test result: ok. 9 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 68.38s
```

The two ignored cases are the toast spacing (a time in ms; stays `--quiet`, QUESTIONS §B) and the covered window (known FAIL, below). Eight suites that open the changed windows (`idle_frames scrolling video_tools auto_capture tools_screen_windows main_window cov_d_main_window w3_mac_jobs`) before the final helper change: `logs/R-01-e2e-final.txt`, `xtask e2e: 8 suite(s), 128 result(s)`, exit 0.

**What the first version of the cases got wrong (found by real runs, fixed).** The cases waited a fixed 2 s after the window opened. Twice, on a machine where another project's e2e windows were opening (`logs/R-01-e2e-rerun.txt`: 6 of 9 failed with 4 to 28 passes, every window `repaint_ms: null`, i.e. nothing had asked for a frame), the late OS reports of a new window (place, focus, occlusion) fell inside the 4 s. The wait is now "no pass for 2 s in a row (max 20 s)". A leak never rests: the break-it above fails with `did not rest ... 400 passes`. Not assumed: that these late passes are OS events is read from `repaint_ms: null` and `occluded` toggling in the failure messages, not proven pass by pass.

**Method 4: real release run in the named state (tool window open, idle), A/B in one session, alternating.** Script `evidence/R-01-run-script.sh`; the release builds are `4adcb05f` (before) and `3755b37f` (after, built in `~/sharex-rev5/wt`, `cargo build --release -p sharex-desktop`, 4m48s); empty HOME, save-only seed, `-silent -<Job>`, started and stopped by pid. Output (`evidence/R-01-real-run-ab.txt`; load averages 5.77 6.42 6.67 at the start, 4.11 5.04 5.90 at the end; the busiest processes were rustc, Finder, WindowServer):

| Job | Round | Before (`4adcb05f`) CPU in 20 s idle | After (`3755b37f`) | `top` cpu / idle wake-ups, before → after |
|---|---|---|---|---|
| AutoCapture | 1 | 870 ms | 10 ms | 4.0 % / 6 → 0.0 % / 0 |
| AutoCapture | 2 | 850 ms | 0 ms | 4.0 % / 8 → 0.0 % / 1 |
| VideoConverter | 1 | 530 ms | 20 ms | 4.2 % / 10 → 0.0 % / 0 |
| VideoConverter | 2 | 440 ms | 0 ms | 4.3 % / 13 → 0.0 % / 1 |

The window of every run was on screen (`onscreen=1`, 460x562 and 850x632) and the app was alive at the end; the log of all 8 runs has 0 lines with panic, error or fatal. Four pairs, one run each: the difference (440 to 870 ms against 0 to 20 ms) is far larger than the spread, and the load was the same for both sides of each pair.

**Regression gates.** Binary size: `49933728` against `49884128` bytes = **+49,600 B** (limit +100 KB). One idle-real on the new release (`evidence/R-01-idle-real/`, `logs/R-01-idle-real.txt`): `window 31.1 s: cpu 30 ms (0.0966 %), top cpu 0 %, wake-ups 1 in 30 s`, footprint 41.0 MB at +30 s, with Finder at 49.5 % CPU on the machine (recorded in `load`). Unit tests of the touched crates: `logs/R-01-unit-1.txt` (556 passed, 0 failed). `cargo clippy -D warnings` on the touched crates and on `sharex-desktop --features e2e --all-targets`: clean (`logs/R-01-clippy.txt`); `cargo fmt --check`, `cargo xtask comments` (2095 files, 0 exceptions) and `cargo xtask resource-rules` clean.

**Covered window: known FAIL, not part of R-01.** `a_window_covered_by_another_app_draws_no_frames` (now `#[ignore]` with its command) finds `60 passes in 5 s with the window covered by another app, 20 of them the main window's own (its occluded ... true ...)` (`logs/R-01-e2e-green3.txt`). With A8 fixed the main window itself asks for nothing (`repaint_ms` 44683 = a far timer); the passes come from eframe drawing the covered root because the parked `toast` and `dialog` windows count as visible. This is U-05.

**NOT VERIFIED.** (a) A8 in a release build: the release has no control channel (INV4) and the state needs an upload that waits; verified by the unit test and by the e2e case on the real app. (b) C13 (paused network monitor) and C15 (scrolling window at rest) in a release build: same reason (a click, a screen region); e2e only. Command for the owner: `cargo xtask e2e --suite idle_frames`. (c) The rest of the 8 suites after the last helper change (only `idle_frames` was rerun): covered by the final `cargo xtask ci`.

**Open.** The `E2E-REPORT.md` rows of the new cases carry `RC1 R-01 T2c` as ids and a one-line expectation (rule 10); the five old `row N-28` mentions in code comments and `#[ignore]` reasons still name a dropped row (they describe the `--quiet` cases that stay).

---

## N-31 · Rule N1: the load is recorded, a busy machine refuses nothing

**State: DONE** (owner's instruction of 2026-12-20, "not need to test in quiet env also"; it replaces rows N-27 and N-28, both marked DROPPED). Commit `3755b37f`.

**Criteria.** (1) `cargo xtask resource` (every scenario except `size`) and `cargo xtask e2e --quiet` start on a busy machine, print `load: <uptime>; busiest: <five busiest processes>`, and the results file carries a `load` object. (2) `size` records no load. (3) `--quiet-check` names the busy processes and exits 0. (4) A `top` that cannot be read is a note in the load, never an error. (5) Exit code 3 and `NOT VERIFIED` for the machine's load no longer exist.

**Tests (spec first, then behaviour; `xtask/tests/resource.rs`, `xtask/tests/resource_quiet.rs`, the real `xtask` binary against a real busy process, `yes > /dev/null`):** `the_load_keeps_the_uptime_line_and_the_five_busiest_processes`, `a_top_that_cannot_be_read_is_a_note_and_not_an_error`, `the_results_file_gets_the_busiest_processes_with_pid_command_and_share`, `a_measuring_scenario_on_a_busy_machine_starts_and_prints_the_load`, `the_size_scenario_runs_on_a_busy_machine`, `the_quiet_check_flag_names_the_busy_process_and_exits_with_0`. `cargo test -p xtask`: `106 + 30 + 3 + 7 + 4 passed, 0 failed` (`logs/N-31-xtask-all.txt`); clippy and fmt clean.

**Break-its (`logs/N-31-breakit.txt`):** keeping 50 processes instead of 5 → `the_load_keeps_the_uptime_line_and_the_five_busiest_processes ... FAILED`; removing the printed load line → `a_measuring_scenario_on_a_busy_machine_starts_and_prints_the_load ... FAILED`; both restored, `restored identical`.

**Real run.** `cargo xtask resource --scenario idle-real --runs 1 --window 30 …` on a machine with Finder at 49.5 % CPU started and finished (exit 0), printed `xtask: idle-real: load: … busiest: Finder (pid 801) 49.5 %, Code Helper (Ren (pid 84592) 17.4 %, WindowServer (pid 200) 15.8 %, mds_stores (pid 468) 13.3 %, kernel_task (pid 0) 11.0 %`, and `evidence/R-01-idle-real/idle-real.json` has the `load` object with those five.

**Assumed (ASSUMED, QUESTIONS §A).** The four cases that stay `--quiet`-only (toast spacing, two footprint-growth cases, the 150 ms overlay latency) judge a time or a footprint that a loaded machine bends; they are not run by default and are never refused, only selected by `--quiet`.

---

## U-05 · Covered window draws no frames

**State: PARKED** (first pass of two). Measured FAIL, cause and the question in QUESTIONS §C; the case is kept with a tracked `#[ignore]` so `cargo xtask ci` is not red for a known gap. Second pass after U-30 / U-21.
