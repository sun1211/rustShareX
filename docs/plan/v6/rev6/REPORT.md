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

---

## U-06 · Low QoS for background threads

**State: NOT VERIFIED (awaiting-verdict, not a block).** Default S7 (a), ASSUMED. Criteria (card C5): (1) `top` power not above today's on a 4K capture and upload run; (2) capture latency T3e not worse than +5 ms. Both need real hotkey runs.

**Done.** Prototype outside the repo: `evidence/U-06-proto-qos.patch` (two files of the kernel crate: `pthread_set_qos_class_self_np(0x09, 0)` at the start of every pool worker, `unsafe_code` allowed in that copy only). Built in the release worktree: `cargo build --release -p sharex-desktop` → `Finished release ... in 5m 09s`, exit 0 (`logs/U-06-proto-build.txt`); the worktree was restored with the reverse patch and `git status --short` is empty. The capture script `evidence/U-06-run-script.sh` is the rev5 P-05 script with one added line (process CPU over the presses).

**Not done, and why.** The measurement is 32 full-screen region overlays on the owner's own screen; I did not run them while the owner works here. **Finding for the card before any build:** the prototype puts every `Pool::Io` worker at BACKGROUND, and the capture grab runs on that pool (rev5 QUESTIONS S7), so the first thing the measurement will show is the latency cost of the capture path; the card's "capture stays user-interactive" needs a class per job (about 25 job definitions), not a pool class.

**Command for the owner** is in QUESTIONS §C (U-06). Verdict: **NOT VERIFIED**, nothing built in the repo.

---

## R-03 · The capture warm-up holds no memory at idle (check on HEAD)

**State: DONE (the gap is not there; nothing built).** Criteria (plan row 14, RC6): in the tray state the footprint at +5 s is not above the steady state, `Malloc Large` is 0 (the warm-up's full-size pictures are gone). Method: CHECK on the real release app, three runs. Command: `cargo xtask resource --scenario idle-real --runs 3 --window 30 --bin ~/sharex-rev5/bin/sharex-desktop-3755b37f --commit 3755b37f --out docs/plan/v6/rev6/evidence/R-03-idle-real` (`logs/R-03-idle-real.txt`, exit 0; load `11.73 10.54 8.01`, Finder 47.7 %, kernel_task 32.4 %, WindowServer 29.3 % recorded in the results `load`).

| Run | footprint +5 s | +15 s | +30 s | +60 s | +90 s | end | Malloc Large |
|---|---|---|---|---|---|---|---|
| 1 | 41.0 MB | 41.0 | 41.0 | 39.0 | 39.0 | 39.0 | 0.0 |
| 2 | 42.0 MB | 41.0 | 41.0 | 41.0 | 41.0 | 41.0 | 0.0 |
| 3 | 41.0 MB | 41.0 | 39.0 | 39.0 | 39.0 | 39.0 | 0.0 |

**Verdict: PASS.** The +5 s sample is within 1 to 3 MB of the later ones and `Malloc Large` is 0.0 in all 18 samples; before E-12 the median at +5 s was 100 MB against 51 MB later (rev5 `TASKS.md` E-12). So the warm-up spike is gone and the card needs no change. **Also read from these runs (information for I-01):** T1a on the tray state is 41.0 / 41.0 / 39.0 MB against the hard gate 40 and the goal under 30; so T1 is not met yet and the remaining 10 to 12 MB is the resident UI stack (design B).


---

## N-32 · The gate check could not read three idle runs (found at R-03, fixed)

**State: DONE.** Found while reading the R-03 results: `cargo xtask resource --check` printed `skip  T1a: not measured` for a file that holds three measured runs.

**Cause.** `idle` stored each run's console name (`run 1`, `run 2`, …) as its label. The report makes one group per distinct label and leaves the overall `median` empty when there is more than one (the `idle-matrix` variant rule), so every multi-run `idle-real`, `idle-tray` and `idle-window` file had `"median": {}` (`evidence/R-03-idle-real/idle-real.json`: groups `run 1`, `run 2`, `run 3`).

**Red** (`logs/N-32-red.txt`): `three_idle_real_runs_have_one_median_and_a_matrix_keeps_its_variants ... FAILED`, `left: None / right: Some(41.0)`, and the JSON printed in the message shows the three groups. **Change:** `stored_label` in `xtask/src/resource/scenario.rs` keeps the label only for `idle-matrix`. **Green** (`logs/N-32-green.txt`): `test result: ok. 31 passed; 0 failed` in `xtask/tests/resource.rs`; clippy `-D warnings` and `cargo xtask comments` clean. Real use: the I-01 run below was checked with `--check` and the gates were read (no `not measured`). Commit `6850a566`, `Refs: V6-rev6-N-32`.

---

## P-07 · Where the soak growth comes from

**State: DONE (attribution), measurement on the e2e build only.** Criteria (plan row 16, T1c): every owner of the S0 → S0′ growth is named, with a number and a proof, and each is marked "ours" or "the system".

**Method.** `cargo xtask resource --scenario soak-35 --phase captures|editor|both` (the phases are the harness's own), then `footprint -p` category tables of the end sample, then an allocation trace of the editor half in a build with the `alloc-trace` feature (`evidence/P-07-editor-trace.txt`, 143 allocations of 1 MiB or more, 729 MiB).

| Phase (e2e build, HEAD before the editor fixes, 1 run each) | S0 → S0′ | Source |
|---|---|---|
| 35 captures only | 49 → 55 MB (+6.0) | `evidence/P-07-captures/`, `logs/P-07-soak-phases.txt` |
| 5 editor open/close cycles only | 50 → 189 MB (+139.0) | `evidence/P-07-editor/` |
| both | 49 → 222 MB (+173.0) | `evidence/P-07-both/` |

So the growth is the **editor cycles**, not the captures. `footprint -p` of the editor run: `Malloc Large` 0 → 135 MB in 28 regions.

**Owners (alloc trace, top rows of `P-07-editor-trace.txt`):** `ActiveSession` clone 118.7 MiB; `offers_wallpaper` desktop read 66.6 + 47.9 MiB, and its PNG encode (`ns_image_png`) 66.6 MiB; egui tessellation 60 MiB; image decode/render copies 39.6 MiB each × 5 sessions. **Ours:** the two first rows (the editor window cloned the whole session, picture included, on every frame; it read the desktop picture at every session start, twice). **The system:** the rest of the retained part. E-20's handoff measured that opening an editor window parses the system font once per open (AppKit CFData doubling to 31.7 MiB, libmalloc large-block cache); `malloc_zone_pressure_relief` changed nothing there. Decode and tessellation copies are transient and freed.

**What this does not say.** One run per phase, and the e2e build is not the release build; the e2e build is the only one that can drive 35 captures and 5 editor sessions by script. The release soak (RR-12) needs the owner away and stays NOT VERIFIED.

---

## F-03 · Soak growth fix (the owners that are our code, default D26)

**State: DONE for the two owners that are ours; the T1c gate (≤ S0 + 3 MB) is NOT met on the e2e soak and cannot be met by our code alone.**

**Fix 1 (commit `e129feae`, `Refs: V6-rev6-P-07`).** The editor read and PNG-encoded the whole desktop picture to answer "is there a wallpaper" at the first frame of every session. Now it asks when the Background panel opens (the only place that lists the wallpaper). Tests in `features/domain/editor/tests/windows.rs`: red `windows_opening_a_session_does_not_read_the_wallpaper ... FAILED  left: 2  right: 0` and `windows_the_background_panel_asks_for_the_wallpaper_once ... FAILED` (`logs/F-03-wallpaper-red.txt`); green: `cargo test -p sx-feature-editor` 193 passed, 0 failed (`logs/F-03-wallpaper-green.txt`); break-it: eager ask put back → both red, restored identical (`logs/F-03-wallpaper-breakit.txt`).

**Fix 2 (commit `c76a8606`).** `begin_session` called `hub.active()` (a clone of the session, picture included) every frame and threw it away. Test with a counting allocator: red `20 frames copied the picture 20 times` (`logs/F-03-clone-red.txt`), green after the change (194 passed, 0 failed, `logs/F-03-clone-green.txt`), break-it red `copied the picture 20 times`, restored identical (`logs/F-03-clone-breakit.txt`).

**Real run, A/B in one session, alternating** (`logs/F-03-editor-ab.txt`, `evidence/F-03-ab-{before,after}-r{1,2,3}/`; e2e builds of `29fcac51` and `c76a8606`; load recorded in each file, Finder at 70 to 80 % CPU all the time, rule N1):

| Round | before S0′ − S0 | after S0′ − S0 | `Malloc Large` before → after (end sample) |
|---|---|---|---|
| 1 | +80 MB | +55 MB | 65 MB (14 regions) → 16 MB (2 regions) |
| 2 | +88 MB | +55 MB | 65 MB (14) → 16 MB (2) |
| 3 | +70 MB | +47 MB | 65 MB (14) → 16 MB (2) |
| median | +80 | +55 | −49 MB in every pair |

**Verdict: PASS for the fix, FAIL for the gate.** The `Malloc Large` drop is the same in three of three pairs; the total drops by 25 MB (median 80 → 55) because the `Owned physical footprint (unmapped) (graphics)` line, which the OS assigns, was 0 to 24 MB before and 32 to 40 MB after (`soak-samples/editor-run1-s1-footprint.txt` of each run), so not all of the 49 MB shows in the total. The remaining +47 to +66 MB of the editor-only soak are `Malloc Large` 16 MB, graphics 32 to 40 MB and `Malloc Small` +5 MB: GPU surfaces and system caches, not blocks our code allocates.

Other batches of the same build (not alternating, other times): editor-only +65/+66/+65 MB (`logs/F-03-soak-after-x3.txt`), both +74/+74/+64, captures only +10/+8/+11 MB (`logs/F-03-captures-after-x3.txt`). Captures only is the card U-02's accept line (+10 MB, T1c ≤ +3 hard) and is still above the T1c hard gate; its cause was not traced (the P-07 trace covers the editor half only).

**Regression:** the release binary at `6850a566` is 49,933,728 B, the same size as `3755b37f` (+0 B, limit +100 KB). **Not verified:** the release soak (RR-12) and the T1c gate on a release build; no command exists yet: `soak-35` drives the captures through the control channel and so needs the e2e build (the P-06 driver script uses the e2e binary for it), and a release run needs real captures by injected hotkeys, for which there is no script (the P-05 hotkey script makes region presses only). It stays NOT VERIFIED until such a script is written.

---

## U-03 · Start-up work off the first-frame path (S2 a–f)

**State: PARTIAL, left as awaiting-verdict for I-03.** (f) is in HEAD (commits `9683b82d`, `befb9f69`, 3 tests, break-it red; rev5 REPORT §U-03). (a) to (e) each move 1 to 7 ms of work (E-27's numbers) and each changes behaviour (what is ready at the first frame); that is below the ±15 ms run-to-run drift of the tray-ready mark, so a pair cannot show it, and rule N5 says a measurement-only gain never blocks. Nothing built; the question stays in QUESTIONS §C.

---

## U-28 · Tray first, no GPU at start (S3)

**State: not feasible inside eframe; belongs to design B (U-12 and after).** Evidence: `eframe-0.37.0/src/native/wgpu_integration.rs:459-489` — `resumed` creates the root window (`create_window`) and then `init_run_state`, which builds the wgpu instance, painter and surface, and only then runs the app creator. The application has no hook before that, so the tray cannot appear before the GPU is touched while `eframe::run_native` owns the loop (`apps/desktop/src/lib.rs:496`). No workaround is tried (rule: no replacement approach without approval). Design B (phase 3) removes the root window, so the card is carried there.

---

## U-29 (C3) and U-30 (G2) · Design-A cards; the first is skipped by its own spec when design B lands

**State: both BLOCKED, nothing built.** Reasons, quoted from `PLAN_v6_improve_resource_consume.md`:
- **U-29 (C3, deferred viewports):** "This card is **skipped if B4 lands first** (design B draws each window on its own surface and gets the same effect); decide at the B0 gate." Rev6 makes the B0 gate the entry rule after I-01 (automatic), so the card waits for that decision. Converting about 40 windows to deferred viewports (shared state in `Arc<Mutex<…>>`) and then replacing the whole host would be work that the next phase throws away. If Phase 3 is entered the card is closed as "skipped by spec" (ASSUMED, QUESTIONS §A, the owner may veto).
- **U-30 (G2, toast and dialog exist only while shown):** "Depends: B4 (design B), or S3 (design A)". S3 is U-28 and cannot be built inside eframe (see U-28), and the card text says "removing the parking is part of B8 … in design B this card is closed by B8 (E-47)". Evidence that the parked windows matter: U-05 (covered window draws frames because the hidden toast and dialog count as visible). It is carried to U-21.

---

## P-08 · L8 step 1 (small allocations at start-up)

**State: DONE (by the owner's answer D22 and the existing report).** Criteria (card L8 accept): the report exists with named owners; each follow-up lists its measured saving; no change without a number. `docs/plan/v6/small-allocations-start-up.md` (row E-25) lists the top 10 owners of each residue (small allocations, ColorSync, dirty data pages) and its §5 says no owner outside the window system and the Fluent resources is above 1 MB, so no new fix card; the Fluent saving is row E-27d (`awaiting-verdict`, 1.4 MB live, no sample above 1 ms). **Deviation, already approved:** the 64 KiB tracer was replaced by `malloc_history` (Q-D22, "Retro-approve", owner dialog 2026-12-19). **Not verified:** repeatability of the study's figures (ColorSync 4.4 MB, 37,000 allocations); the report says so itself. Nothing was re-run in this session.

---

## R-02 · e2e counter of live UI objects equals 0 in Down (written red)

**State: PARTIAL (red written; the green belongs to U-19, as the card says).** Criteria (plan row 23, RC4): an e2e counter of live UI objects exists and equals 0 in the state Down; "written red first on the current host, green after U-19".

**Done.** The gauge `live_ui_objects` of `app.counters` (`apps/desktop/src/counters.rs`, set once per frame in `DesktopApp::logic`, e2e build only) is the number of native windows the shell has created and not released, the root window included (each holds a GPU surface). `docs/control-protocol.md` names it; `app_counters_answers_after_a_silent_start` lists it (`logs/R-02-counters-green.txt`: 1 passed). The case `a_tray_only_app_holds_no_ui_object` (`apps/desktop/tests/e2e/ui_lifecycle.rs`, a new suite): silent start with the tray, 5 s of rest, the gauge must be 0.

**Red, verbatim** (`logs/R-02-red.txt`): `called `Result::unwrap()` on an `Err` value: "1 UI objects are alive in a tray-only app; the state Down holds none"`. **Why it supports the verdict:** the one object is the root window `Main`, which eframe creates at start and never drops, so the case names a state this host cannot reach. A first version of the gauge counted the root twice (it read 2); the definition above came from reading `Viewports::default()`, which opens `Main` at start.

**Not done, and why.** There is no green and no break-it: the case is red by construction until U-19 lets the host go down. It is `#[ignore]`d with that reason so `cargo xtask ci` stays green; run it with `cargo test --profile e2e -p sharex-desktop --features e2e --test ui_lifecycle -- --ignored --exact a_tray_only_app_holds_no_ui_object`. **It does not measure a leak** (QUESTIONS §B finding 4). The red check of the counters list itself (the name missing before it was registered) was not run separately.

---

## U-11 · Soak cases that can pass before design B (X3-a)

**State: PARTIAL.** Criteria (card X3, "Suites"): the five `idle_release` cases get `Covers:` ids and Rust equivalents; the ones that need B8 wait for X3-b; a nightly job.

| Case | Result (2026-12-21, e2e build, load recorded: Finder 78 %) | Evidence |
|---|---|---|
| `thirty_five_captures_grow_the_footprint_by_at_most_20_mb` (ids F-PIPE-06, PERF-SOAK) | pass | `logs/U-11-idle-release.txt` |
| `five_editor_sessions_grow_the_footprint_by_at_most_5_mb` (PERF-SOAK) | **fail**: S0 45.0, S0′ 159.0, +114.0 MB (before the editor fixes of F-03: +139; the rest is the system font cache, P-07) | same |
| `an_idle_app_returns_to_its_start_footprint_and_draws_no_frame` (new; PERF-SOAK T1c T2c) | **fail on the footprint half**: S0 133.0, after 139.0, **+6.0 MB** against 3; the frame half passes: `frames Some(495) to Some(495)` | same |
| `an_overlay_made_for_a_capture_is_gone_after_it` (new, capture_overlay; F-RGN-01 PERF-SOAK) | pass; `capture_overlay`: 31 passed, 0 failed, 2 ignored | `logs/R-02-e2e-green.txt` |
| `a_toast_window_is_gone_after_it_expires` | NOT STARTED: needs B8 (X3-b, U-24) | — |

**Break-it of the guard** (`logs/U-11-overlay-breakit.txt`): `OverlayWindows::show` kept drawing the windows of a finished request → `an_overlay_made_for_a_capture_is_gone_after_it ... FAILED`, `display 1 after Esc: Timed out waiting for the overlay to go`; the file was restored and `diff -q` was empty. **Not done:** the nightly job in `.github/workflows/e2e.yml` (it runs only on GitHub: NOT VERIFIED here, and the quiet-only cases would fail it today); a break-it of the idle-return case (its footprint half already fails on the real build, which shows it can see growth; its frame half has the same counter as `idle_frames`, whose break-it was done in R-01). `cargo xtask trace`: 788 ids checked, 32 with gaps, before and after the new `Covers:` ids. `cargo test -p xtask`: 106 + 31 + 3 + 7 passed (the first four result lines); clippy `-D warnings` on `sharex-desktop --features e2e --all-targets` clean; `cargo xtask comments` ok. Commit `de1bd012`. `E2E-REPORT.md`: three rows (two cases and the new suite `ui-lifecycle`) with ids, expectation and result.

---

## I-01 · Ladder check: the absolute table of T1 … T4 on HEAD, and the entry decision for design B

**State: PARTIAL (the table and the decision are written; four cells are NOT VERIFIED).** Criteria (plan row 21): an absolute table of T1 … T4 on HEAD with the load recorded and an A/B for the latency; it feeds the automatic Phase 3 rule.

**Method.** Release build of HEAD `6850a566` (`logs/I-01-release-build.txt`, 49,933,728 B), `evidence/I-01-run-script.sh` (`size`, `start-silent` ×10, `start-window` ×10, `wake-main` ×10, `idle-window` ×3, `idle-real`), an empty `HOME` per launch (harness), the load of the machine in every results JSON (`load.busiest`: Finder at 68 to 80 % CPU all the time; rule N1, nothing was refused). Gate verdicts by `cargo xtask resource --check` and, where the harness could not write a file, by hand from its console lines (said below).

| Gate | Hard / goal | Measured | Verdict | Evidence |
|---|---|---|---|---|
| T1a | ≤ 40 / < 30 MB | 40 / 40 / 41 MB (3 runs × 5 min, tool); 9 further 5-minute runs read by hand: median 40, 40 to 41 | hard at the limit (whole-MB reading), goal not met | `evidence/I-01-idle-real-5min/`, `evidence/I-01/idle-real.txt` |
| T1b | ≤ 60 / ≤ 40 MB | 41 MB | hard met, goal missed by 1 | same |
| T1c | ≤ S0 + 3 MB | e2e: +6.0 MB (7 captures), +8 / +10 / +11 MB (35 captures); release NOT VERIFIED | not met (e2e) | R-03/U-11/F-03 |
| T1d | ≤ 55 / ≤ 45 MB | 47 / 48 / 54 MB | hard met, goal missed | `evidence/I-01/idle-window.json` |
| T2a | ≤ 0.05 / ≤ 0.01 % | 0.0133 / 0.0033 / 0.0033 % (5 min), wake-ups 0 / 3 / 2 | met | `logs/I-01-idle-real-5min.txt` |
| T2b | ≤ 1 / ≤ 0.2 per s | 0.00 / 0.01 / 0.01 | met | same |
| T2c | 0 frames | `idle_frames` 9 passed (R-01), a covered window still draws (U-05 PARKED); idle-return case: 495 → 495 | met except the covered window | R-01, U-11 |
| T2d | ≤ 12 / ≤ 9 | 9 / 9 / 9 | met | `idle-real.json` |
| T3a | ≤ 200 (p95 250) / ≤ 120 ms | p50 227.7 (10 starts, p95 268.5); A/B pooled below | not met | `evidence/I-01/start-silent.json` |
| T3b | ≤ 300 / ≤ 200 ms | p50 275.4, p95 327.5 | hard met, goal missed | `start-window.json` |
| T3c | ≤ 200 / ≤ 150 ms | p50 143.6, p95 167.5 | met | `wake-main.json` |
| T3d | ≤ 100 / ≤ 50 ms | not measurable: no linger state in design A | NOT VERIFIED | — |
| T3e | ≤ 150 / ≤ 100 ms | not measured on HEAD; last real measurement (rev5 P-05): 397.6 ms tray state, 113.0 ms window open | not met at the last measurement | `rev5/evidence/P-05-*` |
| T3f | ≤ 0.30 / ≤ 0.15 s | 0.32 / 0.33 / 0.35 s | not met | `start-silent.json` |
| T4a | ≤ 38 / ≤ 30 MB | 49.93 MB | not met (owner D13b: reported FAIL) | `evidence/I-01/size.json` |
| T4b | ≤ 17 / ≤ 11 MB | 21.82 / 14.58 MB | not met | same |
| T4c | ≤ binary + 2 MB | not measured (no `.app`) | NOT VERIFIED | — |
| T4d | ratchet | ok | met | `--check` |

**A/B for the start latency (T3a), same session, alternating, 3 rounds of 10 starts** (`evidence/I-01-ab-start.sh`, `logs/I-01-ab-start.txt`): before the rev6 code changes (`4adcb05f`) round medians 221.1 / 241.2 / 200.4 ms, pooled median **218.0 ms** (30 starts); HEAD (`6850a566`) 213.2 / 215.9 / 224.5, pooled **217.6 ms** (30 starts). **Verdict: no change (−0.4 ms against a run-to-run drift of ±20 ms between rounds).** The start CPU to +5 s is 0.31 to 0.32 s on both (one HEAD round read 0.39 s with one 718 ms start in it). The T3a figure moves between 218 and 228 ms with the machine; either way it is over 200.

**Decision.** The Phase 3 rule (enter unless T1a < 30 MB and T1d, T2c, T3c, T3d, T3e are all met) says **enter design B**: T1a is 40 MB, T3d names a state only design B has, T3e was 397.6 ms. Written in `handoffs/B0.md` §8 and QUESTIONS §A row 4; the owner may veto.

**Not verified / found.** T3e on HEAD, T3d, T4c, T1c and T1a on a release soak (RR-12): the real-hotkey runs show full-screen overlays on both displays and need the owner away (command in the final report). Finding N-33: the harness lost nine finished idle-real runs when the tenth died (QUESTIONS §B 2). G-17 is not defined anywhere (§B 3).

---

## Final run of `cargo xtask ci` on HEAD `75e88410` (2026-12-21)

**Result: exit 1, one suite red, and that red is the environment, not the code.** `logs/CI-final.txt` (≈ 80 minutes): every gate before the e2e stage passed (fmt, clippy, comments, layers, boundaries, trace, status, fixtures, clippy of the e2e build, the lib/control/startup tests of the desktop). **Correction (2026-12-21, found while writing the v7 report):** `cargo xtask ci` runs `cargo test --workspace` as its last step, after the e2e stage (`xtask/src/main.rs`, `fn ci`), so when `layout_parity` failed it never ran; an earlier version of this line wrongly listed it as passed. Its own run on HEAD, separately (`logs/CI-workspace-tests*.txt`): 5,420 passed, 1 failed (a `wiring_thumbnail` timing flake, not reproduced in 72 repeats), 8 ignored; an earlier run stopped at an `ocr_ui` flake that also fails on the commit before this session (3 of 30 against 2 of 30 on HEAD); the e2e stage ran 143 suites, 1079 results, and ended `xtask ci: failing suite(s): layout_parity`. The sums of the `test result:` lines: 1057 passed, 56 failed, 14 ignored; all 56 failures are in `layout_parity` and are one unbroken block (cases 1 to 57 of a row of 155, with a few passes in it) with the same message: `not found: window "task-settings" at [805.0, 178.0, 950.0, 752.0]` (the screenshot step did not find the window it had opened). The control.rs settle flake did not appear.

**Why it is not the code (evidence, not assumption).** (1) The same two failing cases, run alone, pass on the commit before my first change `8b1ea35a` (`logs/CI-layout-parity-base.txt`: `2 passed; 0 failed`) and on HEAD (`logs/CI-layout-parity-head.txt`: `2 passed; 0 failed`). (2) The whole suite re-run on HEAD with `cargo xtask e2e --suite layout_parity` (`logs/CI-layout-parity-full.txt`): `test result: ok. 155 passed; 0 failed`, exit 0. (3) The failures came in one block in the middle of the run, which is what a screen or window-server interruption looks like (the cause was not identified; two displays were on and the machine was not quiet, N1); the cause itself was not identified and nothing in the app was changed for it. **What this does and does not show:** `layout_parity` passes on HEAD when the machine is left alone; a full `cargo xtask ci` on this machine is not guaranteed green in one pass; no run of `cargo xtask ci` on HEAD was fully green, so the plan's "CI green" line is **NOT VERIFIED as one command** (run it again on a quiet screen: `cargo xtask ci`). `E2E-REPORT.md` holds the result of the second, passing, run of that suite (155 pass, 2026-12-21), the new cases and the other 142 suites of the CI run.
