# Rev 7 report (`REPORT.md`)

One section per card, in the order of plan section 6.1. Evidence block format: `card · criterion · command · verbatim output · PASS | FAIL | NOT VERIFIED | loaded`.
Plan: `PLAN.md` (this folder). Ledger: `TASKS.md`. Logs: `logs/`. Mode: one agent, no sub-agent (D-10).

---

## P7-01 · Pin the spec and reconcile the ledger (2026-12-21)

**What was done.**
1. `docs/plan/v7/PLAN_v7_remaining_resource_targets.md` copied to `docs/plan/v6/rev7/PLAN.md`; the "Source" cell of each of the 24 `RQ-*` rows of section 2 now carries the exact `path:line` (all lines of `docs/plan/v6/PLAN_v6_improve_resource_consume.md`, `CLAUDE.md:12`, `docs/plan/v6/rev5/QUESTIONS.md:34`).
2. `TASKS.md` created: the 156 rev6 rows verbatim, plus 32 new rows (Part D), plus the mapping table.
3. 37 old rows got a note at the end of their last cell (`continued by <card> (v7)`, `superseded by <card>`, `partially mapped`); none deleted, no state changed.
4. "G-17" marked "undefined, dropped by D-09" (ledger header bullet and row U-25). No TASKS row cited it; the citations are in the old plan line 154 and `rev6/QUESTIONS.md` row 3.

**Deviation from the plan text, reported.** Plan section 10.2 grouped `U-13 … U-16` as "ShellCore, AppCore split" and `U-17 … U-18` as "own loop, bridge". The real titles are: U-12 = B2 (already PARTIAL, `crates/shell-core` exists), U-13 = B3, U-14 … U-17 = B4a … B4d, U-18 = B5, U-19 = B6, U-20 = B7, U-21 = B8, U-22 = B9, U-23 = B4e, U-24 = X3-b, U-25 = B10, U-26 = Z5, U-27/U-31 = X4-2. The plan allows this ("corrects it in TASKS.md if a title differs"); the corrected table is at the end of `TASKS.md`. K7-07 therefore also continues U-12.

### Evidence

| card | criterion | command | output | verdict |
|---|---|---|---|---|
| P7-01 | T-P1a red first: new rows before the file exists | `grep -c "^| [PFKUIC]7-" docs/plan/v6/rev7/TASKS.md` | `ugrep: warning: docs/plan/v6/rev7/TASKS.md: No such file or directory`, `exit=2` (`logs/P7-01-red.txt`) | red as required |
| P7-01 | T-P1b red first: total rows before the new ledger | `grep -cE "^\| [A-Z]7?-[0-9]+[a-z]? \|" docs/plan/v6/rev6/TASKS.md` | `156` (`logs/P7-01-red.txt`) | red as required (expected 188) |
| P7-01 | T-P1a: 32 new rows | `grep -c "^| [PFKUIC]7-" docs/plan/v6/rev7/TASKS.md` | `32` | PASS |
| P7-01 | T-P1b: 188 rows in all | `grep -cE "^\| [A-Z]7?-[0-9]+[a-z]? \|" docs/plan/v6/rev7/TASKS.md` | `188` | PASS |
| P7-01 | new row ids equal the card ids of PLAN.md (32 = 32) | `diff <(…TASKS.md ids…) <(…PLAN.md ids…)` | `diff: empty` | PASS |
| P7-01 | no rev6 row deleted or reordered | `diff <(rev6 ids) <(rev7 ids)` | `ids equal, same order`; 156 rev6 rows kept | PASS |
| P7-01 | 24 requirement rows pinned to a line | `grep -cE '^\| RQ-[0-9]+ .*:[0-9]+' PLAN.md` | `24` | PASS |
| P7-01 | break-it: delete one new row (K7-06) | `sed -i "" "/^| K7-06 /d" …/TASKS.md` then both greps | `31` and `187` (`logs/P7-01-breakit.txt`); after restore `32` and `188` | PASS (test can fail) |

**Counts after P7-01** (computed from the rows by the builder, see the Checkpoint table of `TASKS.md`): DONE 43 · PARTIAL 33 · NOT STARTED 83 · BLOCKED 22 · PARKED 1 · NOT VERIFIED 3 · DROPPED 3 = 188. The rev6 part alone is 42 DONE, 33 PARTIAL, 52 NOT STARTED, 22 BLOCKED, 1 PARKED, 3 NOT VERIFIED, 3 DROPPED = 156, exactly the figures the plan quotes; Part D adds 1 DONE and 31 NOT STARTED.

**NOT VERIFIED:** none. The real run of a docs card is the count on the real repo plus the break (plan card text).

---

## P7-07 · Record the fixed decisions (2026-12-21)

**What was done.** `QUESTIONS.md` section A holds the 17 rows of plan section 3 (D-01 … D-17), copied by script from `PLAN.md`. K7-06 and K7-07 were already NOT STARTED in the new ledger with reasons "D-04 fixed" / "D-06 fixed" (P7-01 wrote them that way). 19 older rows (E-39 … E-57) had the state `BLOCKED-BY I-02`; I-02 is the decision "enter design B?", which D-06 fixes, so they are NOT STARTED now (only the state and reason cells changed; the reason keeps "was BLOCKED-BY I-02"). Reason for touching them: the card's expected result is "no row is BLOCKED-BY a decision" (plan section 5, P7-07). `U-28`, `U-29`, `U-30` stay BLOCKED-BY a card (U-12, U-16, U-21), not a decision; the mapping says K7-08/K7-09 free them.

**New file:** `ledger.py` (this folder): prints the state counts, `--write` rewrites the Checkpoint table of `TASKS.md`, `--check` fails when the table differs from the rows or the total is not 188 (rule R8: prints the number of rows checked, 188). Kept in the repo because the scratchpad helper of the earlier rounds was lost (memory note rev6).

| card | criterion | command | output | verdict |
|---|---|---|---|---|
| P7-07 | red first: no decisions file | `grep -cE "^\| D-[0-9]{2} \|" docs/plan/v6/rev7/QUESTIONS.md` | `ugrep: warning: docs/plan/v6/rev7/QUESTIONS.md: No such file or directory`, `exit=2` (`logs/P7-07-red.txt`) | red as required |
| P7-07 | red first: rows waiting for a decision | `git show HEAD:docs/plan/v6/rev7/TASKS.md \| grep -cE "\| BLOCKED-BY I-02 \|"` | `19` (`logs/P7-07-blocked-check.txt`) | red as required |
| P7-07 | 17 decisions recorded, verbatim | `grep -cE …QUESTIONS.md`; `diff` against plan section 3 | `17`; `diff: empty` | PASS |
| P7-07 | no new row is BLOCKED-BY a decision | `grep -E "^\| [PFKUIC]7-" TASKS.md \| grep -c "BLOCKED-BY D"` | `0` | PASS |
| P7-07 | no row has the state BLOCKED-BY I-02 | `grep -cE "\| BLOCKED-BY I-02 \|" TASKS.md` | `0` (was 19) | PASS |
| P7-07 | ledger table equals the rows | `python3 -I docs/plan/v6/rev7/ledger.py --check` | `rows checked: 188`, `PASS: table matches the rows`; before `--write` the same command printed `FAIL: the Checkpoint table does not match the rows (run with --write)`, exit 1 | PASS (gate can fail) |

**Break-it:** n/a, no code (plan card text). **Real run:** n/a, no code. **NOT VERIFIED:** none.

**Counts after P7-07** (`ledger.py`): DONE 44 · PARTIAL 33 · NOT STARTED 101 (25 + 24 + 22 + 30) · BLOCKED 3 · NOT VERIFIED 3 · PARKED 1 · DROPPED 3 = 188; the exact table is the Checkpoint of `TASKS.md`.

---

## P7-02 · Byte-precise footprint; the harness keeps finished runs (continues N-33) (2026-12-21)

**What was built** (`xtask/src/resource/`, tests in `xtask/tests/resource.rs`, `resource_quiet.rs`):
1. **Footprint in bytes (D-01).** `physfoot` (plan §12.1, built to `~/sharex-rev5/tools/physfoot`, source `tools/src/physfoot.c`, outside the repo) is called by argv through `RR_TOOLS` or `PATH`; each idle sample stores `footprint_<at>_bytes` next to the whole-MB value. T1a, T1b and T1d are computed from the bytes (`bytes / 2^20`, exact in an f64), so 41,943,041 B fails a hard gate of 40 and 41,943,040 B passes. When `physfoot` is missing or refuses the pid the card's fallback `footprint -p <pid> -f bytes` is used (same number, checked below); the results note says which tool read them.
2. **Finished runs are kept (N-33).** Every run is appended to `<out>/<scenario>.jsonl` the moment it ends (`sync_data`); the summary `<scenario>.json` is built from that file, also after a failure, with the note `incomplete: …`.
3. **`top` without a row is a failed sample, not an abort.** One retry while the app is alive; a second failure sets `failed_sample = 1`, leaves the readings that only `top` gives unmeasured (never 0) and the run goes on. An app that is gone is not retried: the run fails as before and the finished runs are in the file.
4. **Quiet check (D-03).** Before a scenario that starts the app: a 30 s `top`, quiet = no other process above 10 %; busy → wait 10 min, look again, three looks in all, then the run is taken anyway with `load.quiet = false`, `load.tries`; `--check` appends `; loaded` to the verdict lines of such a run.

**Additions the card text does not list, and why** (plan rule R3 asks for it to be said):
- Two flags, `--quiet-window SECS` (default 30) and `--quiet-wait SECS` (default 600; 0 = one look, no waiting). Without them D-03 cannot be tested (a test would wait 20 minutes) and no short try is possible. Defaults are the numbers of D-03.
- `QUIET_LIMIT_PERCENT` 5 → 10, because D-03 defines quiet as "above 10 %" (it also changes what `--quiet-check` prints).
- The existing case `a_measuring_scenario_on_a_busy_machine_starts_and_prints_the_load` (rule N1) now passes `--quiet-wait 0 --quiet-window 3`. **Its assertions are unchanged**; without the flags D-03 would make it wait, and the test ran against a 60 s limit. This is a spec change (D-03 over N1's "look once"), not a weakened test; flagged here so the owner can object.
- The `uptime` line is read at every look (found in the real run: the second look printed the first look's clock); covered by `assert_eq!(load.uptime, "up 3")`, red first (`logs/P7-02-uptime-red.txt`).

### Evidence

| card | criterion | command | output (verbatim, trimmed) | verdict |
|---|---|---|---|---|
| P7-02 | red first: 10 unit/in-process cases + 1 CLI case fail on a stub | `cargo test -p xtask --test resource p7_02` (`logs/P7-02-red.txt`) | `test result: FAILED. 0 passed; 10 failed`; reasons: `left: Err("stub")  right: Ok(108413696)`, `["warn  T1a: 40.00 MB is above the goal 30 MB …"] left: 0 right: 1`, `called Result::unwrap() on an Err value: "top: a header has no row under it"`, `No such file or directory` (the `.jsonl`); CLI case: stdout lacks `try 3 of 3` | red as required |
| P7-02 | green: harness test files | `cargo test -p xtask` | `106 passed`, `41 passed` (`resource`), `4 passed` (`resource_quiet`), `7 passed`, `4 passed` = 162, 0 failed | PASS |
| P7-02 | `reads_the_footprint_in_bytes` | in the 41 above | passes; the real sampler on this test process agrees with `footprint -f bytes` to a MiB and is not a whole number of MiB | PASS |
| P7-02 | `t1a_is_judged_in_bytes` | same | 41,943,041 B → `FAIL … 40.000001`; 41,943,040 B → exit 0 | PASS |
| P7-02 | `a_failed_run_keeps_the_finished_runs` | same | 2 lines in `start-silent.jsonl`, summary has 2 runs, notes `incomplete … the app exited` | PASS |
| P7-02 | `top_without_a_row_is_a_failed_sample_not_an_abort` + 2 neighbours | same | `top` called twice, `failed_sample = 1`, `T2b` not measured, `footprint_end_bytes = 41,000,000`; retry that answers → `failed_sample = 0`, `wakeups_per_s = 3.0`; app gone → `the app exited`, 1 call | PASS |
| P7-02 | D-03: 3 looks, 600 s pauses, 10 % boundary, unreadable top is not quiet, `loaded` mark | 5 cases | `pauses == [600 s, 600 s]`, windows `[30, 30, 30]`, `quiet=false tries=3`; 10.0 quiet, 10.1 not; verdict line has `loaded` | PASS |
| P7-02 | break-it (7 breaks) | `logs/P7-02-breakit.txt` | each break → the named test `FAILED`; file restored (`cmp` equal). **Break 3 first survived** (`reads_the_footprint_in_bytes ... ok`): the test used the fallback because `RR_TOOLS` was unset, so the broken `physfoot` branch never ran. Re-run as 3a (`RR_TOOLS` set, `physfoot: 1048576 B is a whole number of MiB` → FAILED) and 3b (unset, `footprint -f bytes: …` → FAILED) | PASS (survivor found and closed by running both paths) |
| P7-02 | **real run, `physfoot` vs `footprint -p` at one second** | `logs/P7-02-real-script.txt` Part A | `physfoot 80788` → `phys_footprint_bytes=42648512`; `footprint -p 80788 -f bytes` → `Footprint: 42648512 B`; `footprint -p` → `Footprint: 41 MB`. Samples 1 and 2 of the first attempt: `42271680` and `42255296` against `Footprint: 42271680 B` / `42255296 B` (identical to the byte; the card allowed 0.2 MB) | PASS |
| P7-02 | **real run, `idle-real --runs 3`, `kill -9` in run 3** | `docs/plan/v6/rev7/evidence/P7-02-run-script.sh`; `logs/P7-02-real-*` | `$ kill -9 29230 (21:45:39)`; `xtask resource: the app exited (signal: 9 (SIGKILL)) before +90 s`; `harness exit code: 1`; `idle-real.jsonl: 2` lines; summary `runs in the summary: 2`; note `incomplete: 2 run(s) finished, then the scenario stopped: the app exited (signal: 9 (SIGKILL)) before +90 s` | PASS |
| P7-02 | D-03 on the real machine | same run | `try 1 of 3 … not quiet, waiting 600 s` (WindowServer 25.2 %, Code Helper 14.7 %), `try 2 of 3 … Finder 58.3 %`, third look busy → runs taken; summary `load: {'quiet': False, 'tries': 3}` | PASS, **loaded** |
| P7-02 | `--check` on the real results | `cargo xtask resource --check --out …/results` (`logs/P7-02-check.txt`) | `warn  T1a: 39.06 MB is above the goal 30 MB (scenario idle-real; min 39.06 / median 39.06 / max 40.36; loaded)`; `ok    T2b: 0.03 /s (… loaded)`; exit 0 | PASS |
| P7-02 | app log scanned | 20 s tray-only launch of the release binary, stderr to a file | `app.log (0 bytes)` | none |
| P7-02 | gates of the repo for what changed | `cargo fmt --all -- --check`; `cargo clippy -p xtask --all-targets -- -D warnings`; `cargo xtask comments` | exit 0; no warning; `xtask comments: ok (2096 files, 0 baseline exceptions)` (it first listed 12 missing step comments in my code; fixed) | PASS |

### What the real run shows about the product (information, not the verdict of T1a)

The two finished runs of this release build (`08937456`, loaded machine): T1a **39.06 MiB** (run 1) and **40.36 MiB** (run 2, `footprint_30s_bytes = 42,320,832`). Whole-MB `footprint` printed `40 MB` for both. In bytes the second run is **over the 41,943,040 B gate**. T1a "at the limit" in the rev6 report (40/41/40 MB) was therefore a coin toss; the byte rule makes it a measurable FAIL in some runs. This is the input for K7-02/K7-03.

**R9 regression sweep:** not applicable, the product binary is unchanged by this card (xtask only). **R12:** the run lasted 38 minutes (20 of them the D-03 wait), started with no key injection, no window, empty `HOME`.
**NOT VERIFIED:** `cargo xtask ci` was not run for this card (it is red for a known reason before P7-06: 56 × `layout_parity`); the checks of the files changed are the rows above. Command for the owner: `cargo xtask ci`.

---

## P7-03 · Quiet measuring machine (Finder load) (2026-12-21) — DONE, "no change"

**Question.** Does the new empty `HOME` that the harness makes for every start (`<temp>/sx-resource-<pid>-<n>/h`, D25) cause the Finder load of 55–80 % that the measuring runs of rev6 saw (hypothesis H1 of RQ-23)?

**Answer: no.** Finder is as busy with no app and no harness running as during the runs, and moving the folders under a Spotlight-skipped parent did not lower it. The code is therefore unchanged by this card (the experiment is kept as a diff, `logs/P7-03-reverted-variant-B.diff`).

**What was done, in the order of the card.**
1. Red test `home_roots_live_under_an_unindexed_parent` written first (`logs/P7-03-red.txt`: `"/var/folders/x4/…/T" must end in .noindex`, FAILED). The folders then went under `<temp>/sharex-homes.noindex/` with a `.metadata_never_index` file (variant B); the test went green; 106 + 42 + 4 + 7 + 4 tests passed.
2. Break-it (`logs/P7-03-breakit.txt`): without the suffix → FAILED (`…/sharex-homes" must end in .noindex`). Without the marker → **first survived** (`ok`): a marker written by an earlier green run was still on disk. The test was changed to delete a left-over marker first; then red (`… must hold .metadata_never_index`).
3. A/B, `docs/plan/v6/rev7/evidence/P7-03-ab-script.sh`: today's root (A: the `xtask` of commit `c33f55e1`) against variant B, interleaved A B A B A B, each one `idle-real --runs 1` of the same release binary `08937456`; Finder's CPU time read with `ps -o time= -p <Finder pid>` before and after (CPU seconds ÷ wall seconds). Before them, 120 s with nothing of ours running.

### Evidence (`logs/P7-03-real.txt`, verbatim)

```
BASELINE (no app, no harness): Finder CPU 55.7 % over 120 s
RUN A1: exit 0, Finder CPU 34.3 % over 422 s; T1a 40.267 MiB
RUN B1: exit 0, Finder CPU 21.6 % over 422 s; T1a 39.657 MiB
RUN A2: exit 0, Finder CPU 21.0 % over 422 s; T1a 39.048 MiB
RUN B2: exit 0, Finder CPU 37.2 % over 422 s; T1a 40.188 MiB
RUN A3: exit 0, Finder CPU 29.6 % over 423 s; T1a 40.173 MiB
RUN B3: exit 0, Finder CPU 51.0 % over 422 s; T1a 40.235 MiB
```

| variant | Finder CPU of the 3 runs | mean | `load` block of each run (busiest at the pre-check) |
|---|---|---|---|
| none (no app, no harness) | 55.7 % (120 s) | 55.7 % | – |
| A, today's root | 34.3 / 21.0 / 29.6 % | 28.3 % | A1 Finder 64.3 %; A2 WindowServer 26.1 %; A3 duetexpertd 21.8 % |
| B, `.noindex` parent + marker | 21.6 / 37.2 / 51.0 % | 36.6 % | B1 Finder 50.5 %; B2 Finder 62.5 %; B3 Finder 35.3 % |

All six `load` blocks say `quiet=False tries=1` (the A/B used `--quiet-wait 0`, one look: the point here is Finder, not a quiet run).

**Why this supports "no change":** (1) B is not lower than A (36.6 % against 28.3 %), and the ranges (21.0–34.3 against 21.6–51.0) overlap; the spread inside one variant is larger than the gap between the two. (2) The run with **no harness at all** has the highest Finder load (55.7 %), so the harness is not what keeps Finder busy. (3) Variant B was real: the string `sharex-homes.noindex` is in the B binary and not in A (`strings … | grep -c`: A 0, B 1), and after the runs the parent held `.metadata_never_index`. The card's own rule for this outcome: "DONE 'no change' if Finder load is not caused by the harness (evidence: equal load in both variants)". The loads are not equal run for run; they are not different in the direction of H1 either, which is the criterion that matters.

**What Finder is doing (read only, `sample 513 3`, 2026-12-21 21:51, no harness running).** Its main thread is idle (`mach_msg`, 2127 of 2127 samples). The work is on `DispatchQueue_69: Slow TFolderSizingThread::GetFolderSizingQueue: vRefNum = -100 '/'`: `TFSInfoSizer::SizeFolder → TOperationSizer::ResumeSizing → TDeepCFURLIterator::Next → … getattrlistbulk` (1657 of 2127 samples inside that syscall). That is Finder computing the **size of the whole root volume**, which a Finder window in list view with "Calculate all sizes", or a Get Info window on the disk, does. `winlist 513` shows three Finder windows open on the desktop: `Data`, `Downloads`, `tam`. I did not close them (they are the owner's windows).

**Fallback of the card applied:** "the load is outside the code: record it; the D-03 retry rule handles every later run; continue". The retry rule is the one built in P7-02: every later measuring run waits up to 2 × 10 min for a quiet machine and is marked `loaded` if it never comes.

**For the owner (not a task of mine, no code can do it):** before a measuring session close the three Finder windows (or switch "Calculate all sizes" off in View ▸ Show View Options for the `Data` window); then the D-03 check can find the machine quiet and the runs stop being `loaded`.

**NOT VERIFIED:** that closing the Finder windows makes Finder quiet (not done, the windows are the owner's). Command for the owner: close the windows, then `top -l 2 -s 30 -pid $(pgrep -x Finder) -stats pid,command,cpu | tail -1`.

---

## P7-06 · Green CI baseline (2026-12-21/22) — BLOCKED: the 2560×1440 display is not connected

**Result: `cargo xtask ci` did not exit 0 (2 attempts, both red). Not DONE.** The card's own block, `layout_parity` (56 × `not found: window "task-settings"`), did **not** return; the red is a different, environment-caused set.

### What happened

| attempt | command | result |
|---|---|---|
| 1 | `caffeinate -d -i sh -c 'cargo xtask ci …'` (`logs/P7-06-ci-1.txt`, 22:50 → 00:09, 80 min) | `xtask e2e: 143 suite(s), 1079 result(s)`; `xtask ci: failing suite(s): app_lifecycle, custom_uploader, history_windows, visual_capture, visual_editor`; `exit=1` |
| 2 | `cargo xtask e2e --suite app_lifecycle --suite custom_uploader --suite history_windows --suite visual_capture --suite visual_editor` (`logs/P7-06-attempt2-five-suites.txt`) | the same 10 tests FAILED again; `xtask e2e: 5 suite(s), 85 result(s)`; `exit=1` |

Green parts of the same `ci` run (verbatim from `P7-06-ci-1.txt`): `cargo fmt --check` and `clippy --workspace -D warnings` (no output), `orig-check`, `layers`, `boundaries`, `contracts`, `duplicates`, `comments: ok (2096 files, 0 baseline exceptions)`, `ui-rule`, `settings-readers`, `resource-rules`, `i18n`, `trace (enforce, unit): 788 ids checked, 0 with gaps`, `status: up to date`, `fixtures: ok (357 files, 25 rows)`, `fixtures --check-oracle: ok (320 files, 39 rows)`, the e2e clippy and `--lib --test control --test startup`. **`layout_parity: test result: ok. 155 passed; 0 failed … finished in 992.19s`** (in rev6 the same suite had 56 failures; this run did not reproduce them, cause of the old block not established, see below).

`ci` stops at the first failing step, so its last two steps never ran in attempt 1. They were run on their own (`logs/P7-06-ci-tail-steps.txt`): invariant I14 `grep -c '^sx-control '` → `0`; `cargo test --workspace` → **662 test binaries, 5432 passed, 0 failed, exit=0**.

### The cause of the 10 failures (evidence)

`TOOLS/preflight` at the start of this session said two displays (2560×1440 main + 1080×1920). Now:

```
display 1: 1080x1920 scale=1.0 main=true
displays=1
```
and `system_profiler SPDisplaysDataType` lists only `DELL P2319H: Resolution: 1080 x 1920 … Main Display: Yes`. The failures are all about a window that is wider than that one display, which the product clamps:

| suite / test | assertion text (verbatim) |
|---|---|
| `app_lifecycle` · `main_window_opens_at_the_saved_size_and_position` | `saved position: the window is at (80, 140), expected (120, 140)` (saved 1000 × 800 at x = 120 → 120 + 1000 > 1080) |
| `custom_uploader` · `opens_from_the_main_navigation_at_1120_by_760…` | `left: (Some(1080.0), Some(760.0))  right: (Some(1120.0), Some(760.0))` |
| `history_windows` · `a_history_window_opens_at_its_saved_size_and_place` | `wanted the default 1300x700: {"height":700.0,…,"width":1080.0,"x":0.0,"y":303.0}` |
| `visual_capture` · `s_cap_01_region_capture_overlay` | `s-cap-01 (light) differs from its baseline in 6.78% of pixels` (dark: the same) |
| `visual_editor` · 7 tests | `s-ed-04 (dark) differs … 0.22 %`, `s-ed-07a … 0.36 %`, `s-fx-01 (dark) differs … 100.00 %` and four more |

Power and lock were ruled out (card step 2): `pmset -g log` shows `Display is turned on` at 16:18 with no `off` since, and a `caffeinate` assertion held for the whole run. How the window lookup handles a lost display (step 2) is not the issue here: no window was lost, they opened and were clamped.

**Why this is not a defect to fix in code:** the expected values (1120, 1300, x = 120, the baselines) are those of a wide display; changing them would be the forbidden "change the test to pass", and the product clamping a window to the display is the right behaviour. Before this change of the machine the same suites were green: `rev6/logs/CI-final.txt` ends `failing suite(s): layout_parity` alone (143 suites).

**Not established:** why `layout_parity` failed with 56 × `not found: window "task-settings"` in rev6 and passed now. Attempt 1 ran with `caffeinate -d -i` (card step 1) and on a one-display machine; the rev6 run had neither a recorded caffeinate nor the same display set. I cannot say which factor mattered; it stays an open observation, not a "flake" verdict (R10 asks 10 × alone for that; the card's fallback is for a block that returns, and it did not).

### Status of the card and what follows

- Card: **BLOCKED: `cargo xtask ci` is red on a one-display machine (10 tests of 5 suites that need a width over 1080); two attempts**. Done-when ("two exit 0") not met. The card's fallback principle is applied for the cards after it: **each later card judges `ci` per suite** (the 5 suites above are the known red; everything else must stay as in `P7-06-ci-1.txt`).
- `apps/desktop/tests/e2e/E2E-REPORT.md` was rewritten by the two runs (rule 10): the seven `visual_editor` cases moved from `pass` to `fail` and the four other rows carry the new failure text. It is committed as the latest result on this machine (display set: one 1080×1920).
- **For the owner:** reconnect the 2560×1440 display (make it the main display), then run `cargo xtask ci; echo $?` twice. If the first run is green, P7-06 turns DONE with that output; if `layout_parity` shows the old block again, step 3 of the card applies.
- NOT VERIFIED: the two green `ci` runs; that the 10 tests pass again with the wide display back (they did before, per `CI-final.txt`, but not re-run now).

---

## P7-04 · One T3e instrument; reconcile 236 vs 398 ms (2026-12-22) — PARTIAL

**Built:** the scenario `cargo xtask resource --scenario hotkey-real [--runs 10] [--window-open]` (`xtask/src/resource/hotkey.rs`, `scenario.rs::hotkey_real`, four OS methods on `Sampler`). It starts the app (RR-2 tray seed, empty `HOME`), waits for `tray_ready` and 12 s of warm-up, then per press: types **Ctrl+Option+1** with `TOOLS/inject`, reads the six marks of that press from the perf file, types Escape **only while the overlay's own app is frontmost** (else it types nothing, stops the app and starts it again, and says so in the notes), and keeps one run per press. T3e is `hotkey_pressed → overlay_first_frame` (plan v6 §1.2); the five gaps are stored next to it.

**Where I differ from the card text (stated, with the evidence):**
1. **Key 18, not 19.** The card says `inject 19 ca`. In the app's own defaults `("RectangleRegion", "D1", "ca")` is the region capture and `("PrintScreen", "D2", "ca")` the full-screen one (`libs/hotkeys-model/src/defaults.rs:28-29`); only the region capture draws the overlay that T3e ends at, and the P-05 run used key 18. Key 19 saves a file and never writes `overlay_first_frame`. Covered by `the_hotkey_is_the_region_capture_and_escape_closes_it`.
2. **Metric names follow D-02.** The plain gate id `T3e` is written only for the tray state with **both displays on**; one display gives `T3e_1display`, an open window `T3e_window_open[_1display]` (information). This machine has one display now, so no number below is the gate.
3. **"`hotkey_pressed` (inject time from the harness)" is not built.** V6 §1.2 defines T3e from the app's own `hotkey_pressed` mark, which is how the 235.6 and 397.6 ms were measured, so the reconciliation needs no harness clock. Not building it keeps the two numbers comparable. NOT DONE on purpose; the OS-delivery time before the mark is therefore not in any number here.
4. **A build from before card P-05 (`482e40c0`) writes only two marks.** T3e is computed from those two; the five gaps stay unmeasured (never 0) and the notes say why.
5. One more cell than the card's four: the P-05 build `4adcb05f` in tray state, because the card's Done-when needs the reported 160 ms split between "build" and "displays".

### Tests (red first, `logs/P7-04-red.txt`; green; break-its `logs/P7-04-breakit.txt`)

| test | what it proves | red output (verbatim) |
|---|---|---|
| `parses_the_split_marks_of_p05` | the gaps of all 10 presses of the real P-05 perf file equal the table `P-05-parse.py` printed from it (two programs, one input), and the medians 101.4 / 87.4 / 65.5 / 140.5 / 397.6 | `ten hotkey_pressed marks in the file  left: 0` |
| `an_incomplete_press_has_no_hops_and_a_second_window_is_not_a_second_press`, `a_build_with_two_marks_gives_t3e_and_no_gaps` | an unfinished press has no number; the second display's window is not a second press; a two-mark build still has T3e | `left: None` (first red run `left: 0`) |
| `hotkey_real_builds_ten_presses_with_the_tray_seed` | the real loop against a real child process and a fake keyboard: one start with `-silent` and the save-only tray seed, 10 × (key 18 `ca`, key 53) in order, 10 runs, every gap and T3e of the scripted marks, press *n* read from its own marks | `called Result::unwrap() on an Err value: "hotkey-real is not built"` |
| `escape_is_typed_only_when_the_app_is_frontmost` | R13: no Escape into another app; the app is started again | same |
| `another_sharex_desktop_stops_the_scenario_before_any_key_is_typed` | STOP-0: nothing started, nothing typed | `hotkey-real is not built` (not the `STOP-0` text) |
| `the_window_open_state_and_one_display_are_not_the_gate`, `only_the_tray_state_with_two_displays_is_the_gate`, `a_build_with_two_marks_runs_with_t3e_and_unmeasured_gaps`, `the_frontmost_app_is_the_entry_marked_in_front`, `the_hotkey_is_the_region_capture_and_escape_closes_it` | D-02 names, the unmeasured gaps, the `lsappinfo` entry marked `(in front)`, the key constants | `left: ""`, `left: None`, `left: (0, "")` |

Green: `cargo test -p xtask` → 106 + **52** + 4 + 7 + 4 passed, 0 failed (resource: 41 before the card, +11). `cargo fmt --check`, `cargo clippy -p xtask --all-targets -- -D warnings`, `cargo xtask comments: ok (2097 files, 0 baseline exceptions)` (it first listed 14 missing step comments; fixed).

**Break-its (7, all red, files restored with `cmp`):** (1) one mark dropped from the parser (the card's) → `parses_the_split_marks_of_p05` + 3 more FAILED; (2) Escape typed whoever is frontmost → `escape_is_typed_only_when_the_app_is_frontmost` FAILED; (3) key 19 → 4 FAILED incl. the key test; (4) STOP-0 removed → FAILED; (5) marks read from the start of the file → 2 FAILED, **only because the fake gives every press its own number** (390 + n ms): with equal numbers this break had survived, so the fake was changed before the break-its; (6) one display named `T3e` → FAILED; (7) no restart → FAILED.

### Real runs (`docs/plan/v6/rev7/evidence/P7-04-run-script.sh`, `…-p05-build.sh`; output in `logs/P7-04-real/`)

Machine: **1 display** (DELL P2319H 1080×1920; `preflight: displays=1`), D-03 default (3 looks, 10 min apart) and **`loaded` in every cell** (Finder 35–59 %, see P7-03), 10 real presses per cell, apps copied to names of their own, no ShareX of the owner running (`pgrep -x 'sharex-desktop.*'` empty before and after: `processes left: []`).

| cell (state, build) | metric | min | **p50** | max | restarts* |
|---|---|---|---|---|---|
| tray, `482e40c0` (49.87 MB, 2 marks) | `T3e_1display` | 233.6 | **238.1** | 242.5 | 0 |
| tray, `4adcb05f` (the P-05 build) | `T3e_1display` | 355.7 | **365.0** | 376.7 | 0 |
| tray, HEAD (`08937456`) | `T3e_1display` | 356.1 | **364.4** | 370.8 | 2 |
| window open, `482e40c0` | `T3e_window_open_1display` | 43.7 | **48.8** | 62.6 | 1 |
| window open, HEAD | `T3e_window_open_1display` | 59.7 | **69.7** | 72.8 | 9 |

\*restarts = the app was started again because another app, not the overlay's, was frontmost after the press (Escape not typed). In the `head-window` cell 9 of 10 presses were therefore the first press after a fresh start; the state (window open) is the same, a repeated press is not what was measured. Why the overlay's app is not frontmost there is not explained here.

HEAD tray gaps, p50 (ms): `pressed→received` **101.4** (min 100.5, max 101.5), `received→grab_started` 2.4, `grab` 39.5, `done→window_created` 94.2, `created→first_frame` 127.8; last display's window 237.1. P-05 (2 displays): 101.4 / 3.1 / 87.4 / 65.5 / 140.5.

### What explains 397.6 against 236.8 ms (`logs/P7-04-factors.txt`)

| step | ms | evidence |
|---|---|---|
| gap to explain: P-05 (`4adcb05f`, 2 displays) 397.6 − README (`482e40c0`, 1 display) 236.8 | 160.8 | the two reports |
| the instrument reproduces the old number: `482e40c0` tray, 1 display | 238.1 (1.3 ms from 236.8) | cell 1 |
| **build** (same state, same 1 display): HEAD − `482e40c0` | **126.4** | 364.4 − 238.1 |
| **build**, P-05 build − `482e40c0` | **127.0** | 365.0 − 238.1 |
| `4adcb05f` against HEAD at 1 display | 0.6 | nothing changed in this latency since `4adcb05f` |
| left for displays and load: 397.6 − 365.0 | **32.6** | NOT separable here |

So **the build explains 127 of 161 ms (79 %)**, and 32.6 ms stay open: P-05 had 2 displays and a loaded machine (VS Code 84 %, WindowManager 56 %, WindowServer 55 % before it). The hop table points at the second display (its grab is 87.4 ms against 42.4 ms here, about twice, which is what grabbing a second screen costs), but the other hops move the opposite way (`done→window_created` 65.5 vs 89.5), so **that is an inference, not a measurement**. It is above the ±20 ms the card asks for → **not fully explained** → the card's fallback applies.

**State** is the biggest factor of all: with the main window open the overlay's first frame comes **189 ms (`482e40c0`) / 295 ms (HEAD) sooner** (48.8 / 69.7 ms against 238.1 / 364.4 ms) because the UI stack is already up; with the window closed it has to be built, which is what design B (K7-07..K7-09) attacks. **Load** is the same `loaded` flag in every cell (Finder), so it cannot explain a difference between the cells.

**Fallback of the card applied:** the matrix is recorded as it is; the **HEAD tray-state p50 on one display, 364.4 ms (min 356.1, max 370.8), is the T3e "before" for F7-01** and the later cards, with the caveat that it is the one-display number: T3e as the gate (D-02) is measured with both displays on and is NOT MEASURED on this machine now.

**Observation for F7-01 (not investigated here):** `pressed→received` is a constant **101.4 ms** (σ < 1 ms) in HEAD and in `4adcb05f`; the build that gave 238 ms in total cannot have had it. 71 commits lie between `482e40c0` and `4adcb05f`/HEAD; finding the one that added a 100 ms step is the profile F7-01 does.

**NOT VERIFIED:** (a) T3e with both displays on, and so whether the second display explains the last 32.6 ms: re-run `docs/plan/v6/rev7/evidence/P7-04-run-script.sh <xtask> <HEAD app> 08937456 <482e40c0 app> <out>` with the 2560×1440 display connected (the cells then write `T3e` and `T3e_window_open`); (b) why the overlay's app is not frontmost after a press in the window-open HEAD cell.

## P7-05 · Release soak and peak scenarios (T1c on release) (2026-12-22) — DONE

**Built:** `cargo xtask resource --scenario soak-real [--runs 3]` (RR-12) and `--scenario peak-real [--runs 3]` (RR-13), in `xtask/src/resource/scenario.rs` (`soak_real`, `peak_real`, `count_files`, `require_no_other_instance`), `hotkey.rs` (`CAPTURE_KEY`, `SOAK_CYCLES`, `SoakTiming`, `parse_winlist`) and `sample.rs` (`Sampler::close_windows` = `axclose`, `onscreen_windows` = `winlist`, `rr_tool`). `soak-real`: the tray seed (save-only), S0 at +60 s in bytes, 35 × (`inject 19 ca`, 4 s), 5 × (a second launch = the wake, 2 s, `axclose`, 2 s), 90 s, S0′; it counts the files under `<personal>/Screenshots/` recursively and **fails the run with "N of 35"** when a capture saved nothing (the run is kept first, N-33). Metrics: `footprint_s0_bytes`, `footprint_s0_after_bytes`, `T1c` (= `growth_mb`, the budget row, hard 3 / goal 1 MB), `files_saved`, `cycles_done`. `peak-real`: the footprint read about 4 times a second for 6 s after one real press of key 19; `pre_press_bytes`, `peak_bytes`, `peak_over_pre_mb` (observational, no gate; a peak between two reads is missed). STOP-0 (no other `sharex-desktop`) applies to both, as in P7-04. `SOAK_CAPTURES` (35) is the constant `soak-35` already had, now `pub(crate)`.

**Where I differ from the card text (stated):**
1. **Key 19 is right here** (the card says `inject 19 ca`): it is the full-screen capture, which saves a file and opens no overlay (P7-04 explains 18 vs 19). A break-it with key 18 turns 5 tests red.
2. **"5 × (wake, close)" stops at a window that stays open** (the card's fallback), and the notes then say "reduced scenario". Real finding with the real tools (2026-12-22): after `axclose` a window of layer 3, `size=400x68 name="toast"`, stays on screen, so `winlist` is read as "normal windows (layer 0) on screen" (`parse_winlist`), not the `onscreen=N` number: with the raw number the fallback would fire on every cycle (red test first: `left: Some(3)`, expected 1). Cycles done in the real runs: 5 of 5.
3. **The 4K and 5760×2160 captures of plan §1.1 cannot be made**: the soak captures the displays that are on (one 1080×1920 display now); written in the result notes.
4. The first listing check (below) failed for a reason outside the app; attempt 2 of the card's "2 tries" met it.

### Tests (red first `logs/P7-05-red.txt`; break-its `logs/P7-05-breakit.txt`; sweep `logs/P7-05-sweep.txt`)

| test (`xtask/tests/resource.rs`, module `p7_04_resource`) | what it proves | red output (verbatim) |
|---|---|---|
| `soak_real_seeds_save_only_so_the_clipboard_is_untouched` (the card's) | the app is started with `-silent` on the seed `UseDefaultAfterCaptureJob: true` + `AfterCaptureJob: "SaveImageToFile"`, no `Clipboard`; the key is (19, `ca`) | `called \`Result::unwrap()\` on an \`Err\` value: "soak-real is not built"` |
| `soak_real_counts_the_saved_files` (the card's) | 35 presses of key 19 and nothing else; 5 wakes (a real second launch of a real child process that exits 0 while the first lives) and 5 closes; `files_saved` 35, S0/S0′ bytes, `T1c` 2.0 for a scripted +2 MiB | same |
| `soak_real_fails_when_a_capture_saved_no_file` | capture 7 saves nothing → the run fails with `34 of 35` | `soak-real is not built` |
| `soak_real_stops_the_cycles_when_a_window_stays_open` | the card's fallback: one close, the cycles stop, 35 files and S0′ stand, a note says "reduced" | same |
| `peak_real_reports_the_peak_over_the_value_before_the_press` | one press, no Escape; pre-press 40 MB, peak 90 MB, +50 MB in MiB | same |
| `winlist_counts_the_normal_windows_on_screen` | only layer-0 windows on screen count (the toast, a desktop-level window and an off-screen one do not); a tool without its summary line gives no answer | `left: Some(3)` (the first version of this test, `the_winlist_summary_line_gives_the_windows_on_screen`, was red with `left: None`) |

Green: `cargo test -p xtask` → 106 + **58** + 4 + 7 + 4 passed, 0 failed (resource: 52 before the card, +6); `cargo fmt --check`, `cargo clippy -p xtask --all-targets -- -D warnings`, `cargo xtask comments: ok (2097 files, 0 baseline exceptions)`, `cargo xtask status: up to date`. The stand-in app of the P7-04 tests got a pid file so that a second start is a wake; that exposed a race in my fixture (the trigger file was written after the marks, a test saw "no app yet" in 2 of 3 runs) → the file is written first; 5 green runs in a row afterwards. No existing test was changed in its assertions.

**Break-its (7, files restored with `cmp`):** (1) the card's, the soak without the save-only seed → **survived the first time**: `hotkey_start` launched every real-key scenario as `HotkeyReal`, so the soak rule was never consulted; it now takes the scenario, and the break is red (`soak_real_seeds_save_only_so_the_clipboard_is_untouched` FAILED); (2) files not counted → `soak_real_fails_when_a_capture_saved_no_file` FAILED; (3) no wake → `soak_real_counts_the_saved_files` FAILED; (4) no close → 2 FAILED; (5) peak not taken from the later reads → `peak_real_reports_…` FAILED; (6) a window left open not noticed → `soak_real_stops_the_cycles_…` FAILED; (7) key 18 → 5 FAILED. Every one red after the fix.

### Real runs (HEAD app `08937456`, release build; `evidence/P7-05-run-script.sh`, `evidence/P7-05-clipboard-run.sh`; output in `logs/P7-05-real/`, `logs/P7-05-real-clipboard/`)

Machine: **1 display** (DELL 1080×1920, `preflight: displays=1`, Screen Recording and Accessibility granted), no other ShareX, apps copied to names of their own. D-03: 3 looks 10 min apart, **`loaded` in both scenarios** (Finder 42–54 %, `logs/P7-05-real/run-script.log`); the pictures the soak saved lived under the harness's temporary personal folder, which the harness removes (`find … -name '*.jpg'` under the run folders: 0).

`soak-real --runs 3` (`soak-real.json`, bytes in the file; MiB here):

| run | S0 | S0′ | `T1c` growth | files saved | cycles |
|---|---|---|---|---|---|
| 1 | 36.34 | 90.53 | **+54.19** | 35 | 5 |
| 2 | 42.99 | 98.72 | **+55.73** | 35 | 5 |
| 3 | 38.24 | 88.63 | **+50.39** | 35 | 5 |

`--check` (`logs/P7-05-check.txt`): `warn  T1c: 54.19 MB is above the hard gate 3 MB (scenario soak-real; min 50.39 / median 54.19 / max 55.73; loaded; scope ci: only a warning in this job)`. A fourth soak (attempt 2, below, quiet check skipped): S0 41.72, S0′ 83.09, **+41.38**, 35 files, 5 cycles.

`peak-real --runs 3`:

| run | before the press | peak | peak − before |
|---|---|---|---|
| 1 | 44,237,760 B (42.2 MiB) | 98,599,944 B (94.0 MiB) | **+51.84 MiB** |
| 2 | 41,960,360 B (40.0 MiB) | 92,505,096 B (88.2 MiB) | **+48.20 MiB** |
| 3 | 42,648,512 B (40.7 MiB) | 92,324,848 B (88.0 MiB) | **+47.38 MiB** |

**These are the "before" of K7-01 and K7-02 on one display:** T1c 50–56 MiB against the 3 MB gate (a FAIL, expected before K7-01/K7-02), and a one-capture peak of +47 to +52 MiB. Observation, not tested here: the 35-capture growth is about the size of a single capture's peak. That is what a heap that keeps its high-water mark would show; it is not shown to be that, and it says nothing about a leak per capture. K7-01/K7-02 have to find the cause.

**The clipboard check of the card (identical listing before/after):**
- **Attempt 1** (the three-plus-three run above, about an hour): `CLIPBOARD: DIFFERENT` (`before: «class HTML», 594, «class utf8», 21 … Unicode text, 42`; `after: «class HTML», 398, «class utf8», 97 …`). The listing cannot tell the app from the person at the machine, so I measured the app alone: the pasteboard change counter (it rises on every write by any program) stood at 35, 35, 35 while idle, rose to 36 during a first 3-capture try, then **38, 38, 38** and **stayed at 38 across 3 further real captures** (`files 3, 4, 5`; the first try's "0 files" was my `find` looking for `*.png`: the app saves `.jpg`). Between my own checks, with no app of mine running, the counter went 36 → 38. So something else on this machine writes the pasteboard, and the app did not. This is an inference from the counter, not a proof of who wrote it.
- **Attempt 2** (one real soak, 35 captures, 5 cycles, 5.5 min, `logs/P7-05-real-clipboard/run-script.log`): `clipboard before: «class utf8», 83390, «class ut16», 166590, string, 34577, Unicode text, 166588`, `clipboard after:` the same string, **`CLIPBOARD LISTING: identical before and after`**, change counter `38` before and `38` after, and the once-a-second watcher logged only its first line (`03:57:44 counter=38`). (The `Terminated: 15` line in that log is the watcher being stopped by the script.) This meets the card's check literally on a real soak.

**NOT VERIFIED:** (a) 2 displays: the soak captures every display that is on, so with the 2560×1440 display back the numbers will be larger and must be re-taken (**update 2026-12-22, F7-01:** the display is back; one soak on the F7-01 build gave S0 43.3 → S0′ 99.5 MB, +56.17 MB, 35 files, 5 cycles; three runs are still to take) (`evidence/P7-05-run-script.sh <xtask> <app> <commit> <out>`); (b) a quiet machine: both batches are `loaded` (D-03 not reached, Finder); (c) the 4K/5760×2160 pictures of plan §1.1 (not makeable on these displays); (d) the clipboard check on an idle machine for the full three-run script (it prints the change counter now).

## F7-01 · Hotkey reaches the app without the 101 ms delay (2026-12-22) — DONE

**Criteria (card):** in the tray state the hotkey reaches the kernel in ≤ 10 ms (`pressed → received` p50); T3e ≤ 150 ms; gain [E] about −90 ms; red-first test, break-it, `hotkey-real --runs 10`, `cargo xtask e2e --suite capture_hotkey`.

**Result:** `pressed → received` p50 **101.4 → 0.4 ms** (max 0.9); T3e (tray, **both displays on**, the D-02 state) p50 **383.6 → 120.2 ms**, a gain of 263 ms, not 90: the same wait sat in three places of the path. T3e is inside the hard gate (150) and above the goal (100): `warn  T3e: 119.90 ms is above the goal 100 ms … loaded` (`logs/F7-01-check.txt`); before: `FAIL  T3e: 383.30 ms is above the hard gate 150 ms`.

### Cause (not one of the card's three hypotheses as written)

| card hypothesis | verdict | evidence |
|---|---|---|
| H1: the sink waits for a frame that the hidden root runs on a ~100 ms cadence | **the wait for a frame is real, the cadence is not the app's** | `shell-core` pumps the inbox in the frame (`ShellCore::logic`, `PUMP_BATCH`); the hotkey sink posts and calls the waker (`ctx.request_repaint()`), and the frame comes 100 ms later; idle frames are not periodic (0 wake-ups in 300 s) |
| H2: the event loop sleeps in a ~100 ms `WaitUntil` (`request_repaint_after(100ms)` in the app) | **a 100 ms deadline exists, in eframe, not in the app** | `eframe 0.37.0 src/native/run.rs`, `UserEvent::RequestRepaint`: `when.max(Instant::now() + INVISIBLE_WINDOW_REPAINT_INTERVAL)` (= 100 ms) for every window that is invisible or minimized, i.e. the root after `Visible(false)`; no 100 ms repaint request in `apps/desktop` (`grep`) |
| H3: the run loop does not service the event while inactive | **false** | `hotkey_pressed` is written in the OS callback itself and is on time; the 101 ms lies after it, and with the window open the same hop is 0.4 ms |

Proof by experiment (one build of HEAD with only that line changed, via `--config patch.crates-io…`, no repo file touched; `hotkey-real --runs 10`, 1 display, tray): `pressed→received` 101.1 / 101.4 (two baseline cells) → **0.3**, `done→window_created` 98.5 / 105.1 → **10.4**, `created→first_frame` 127.7 / 129.0 → **25.0**, T3e 362.7 / 372.3 → **66.4 ms** (`logs/F7-01-h2-experiment.txt`).

**The card's step 3 could not be done as written:** "dispatch the capture command to the kernel directly from the sink's thread" needs the dispatcher on that thread, but `Dispatcher::dispatch/pump` take `&mut self` and are driven by the UI frame (that is K7-07's AppCore). It would also not have helped: the overlay's windows are created and drawn by later frames of the same hidden root, which waited as well (the two other 100 ms).

### What I changed

1. **`vendor/eframe` = eframe 0.37.0 with one hunk** (`src/native/run.rs`): the 100 ms delay applies only on Windows, where upstream added it (egui issue 7776). Wired by `[patch.crates-io]` in `Cargo.toml` (+ `[workspace] exclude = ["vendor"]`, so it is not a member), the register row of `docs/dependencies.md`, `vendor/eframe/PATCH.md` (what, why, `diff -r` to see it, **remove it with K7-08**), and `"vendor"` in the comment checker's skip list (a third-party copy is not ours to annotate). `Cargo.lock`: the two `source`/`checksum` lines of `eframe`.
2. **`PromptHook::new(wake)` in `apps/desktop/src/e2e.rs`** (e2e build only): `prompts.select`/`prompts.error` queued a prompt on the control thread and never woke the UI, so the dialog showed only if some other frame came; that frame used to be the 100 ms-delayed repaint of the parked windows. Found by the full e2e run, below.

**Deviations (stated):** (1) the fix is a patched dependency, not code in the hotkey sink; (2) the red test is a real-app E2E case in `apps/desktop/tests/e2e/app_lifecycle.rs`, not `wiring_hotkey.rs` (a fake-hotkey wiring test cannot see an eframe delay, and the card says never to mock the thing under test); (3) the fix applies on macOS and Linux, **not on Windows**, where I cannot test it (G5).

### Tests (red first `logs/F7-01-red.txt`, green `logs/F7-01-green.txt`, break-its `logs/F7-01-breakit.txt`)

`a_hotkey_with_the_main_window_hidden_reaches_the_kernel_within_10_ms` (`app_lifecycle`, `-silent` start, real app, real eframe, the fake display layout, `Control+Alt+1` through the same sink as a real press, reads the two perf marks):
- **red** on the unpatched tree: `hotkey_pressed to hotkey_received with the main window hidden: 102.5 ms` … `the press took 102.5 ms to reach the kernel with the main window hidden; the limit is 10 ms`.
- **green** 3 + 2 times after: `0.3 ms`, `0.3 ms`, `0.3 ms`, `0.3 ms`, `0.6 ms`.
- **break-it 1:** the throttle put back inside `vendor/eframe` → `102.2 ms … FAILED`; restored with `cmp`. **Break-it 2:** `"vendor"` removed from the comment checker's skip list → `xtask comments: 605 comment violation(s)` (in the third-party code); restored → `ok (2097 files, 0 baseline exceptions)`.

### Real runs on this machine (two displays again, `displays=2`; `evidence/F7-01-run-script.sh`, `logs/F7-01-real/`)

D-03: one look (the waits are skipped; every run is `loaded`: Finder 31–51 %, another session's `gitext` 46 %), 10 real presses per cell, apps copied to names of their own, no other ShareX.

| cell | metric | min | **p50** | max | restarts |
|---|---|---|---|---|---|
| tray, before (`08937456`) | `T3e` | 292.7 | **383.6** | 791.6 | 9 |
| tray, **F7-01 build** | `T3e` | 102.5 | **120.2** | 160.3 | 8 |
| window open, before | `T3e_window_open` | 95.6 | 118.4 | 174.3 | 4 |
| window open, F7-01 | `T3e_window_open` | 94.3 | 108.0 | 151.2 | 4 |

F7-01 tray gaps, p50 ms: `pressed→received` **0.4**, `received→grab_started` 1.8, grab 70.8, `done→window_created` **10.2** (was 66.8), `created→first_frame` **36.1** (was 141.4); last display's window created 84.2 (was 241.3). What is left of T3e is the grab (about 71 ms) and the two windows: F7-02's target.

P7-04's open 32.6 ms (second display and load): HEAD tray T3e is 383.6 ms on two displays against 364.4 ms on one, so the second display explains about 19 ms of it.

**Regression checks on the same build:** `idle-real` ×2 (T2a, T2b): `T2a 0.0 %` and `0.0199 %` (hard 0.05), `T2b 0.0167/s` both (hard 1), 9 threads (`logs/F7-01-idle/`); before the build, with the all-platform experiment binary, three idle runs gave 0.0532 / 0.0199 / 0.0 against three baseline runs of 0.0199 / 0.0033 / 0.0033, wake-ups 0 to 0.017/s: not distinguishable at n = 3, one sample above 0.05, which no baseline run reached. `soak-real --runs 1` (35 real captures, 5 real wake/close cycles, i.e. the hidden-to-visible transitions): `S0 43.3 MB, S0' 99.5 MB (+56.17 MB), 35 file(s) saved, 5 wake/close cycle(s)`, so no lost wake and T1c is as before (50–56 MiB). `Clipboard`: `CLIPBOARD LISTING: DIFFERENT`; the change counter rose at 09:48:04 (before the first capture) and 09:52:50 (during the last idle wait) and not during the 35 captures: other programs, not shown by this run (P7-05 attempt 2 was identical on a quiet stretch).

### Full e2e (`cargo xtask e2e`, 143 suites, `logs/F7-01-e2e/`)

- **Run 1 (patch, no hook fix):** 1059 passed, 7 failed. Three are the one-display failures of P7-06. **Four were new** (`s_com_04`, `s_com_05`, `ui_f_1_01_…`, `ui_p_5_01_…`, all "Timed out waiting for node s-com-05…"). A/B on the same machine, throttle restored → 4/4 pass twice; patch → 0/4 and 1/4. Trace of eframe's events (temporary, removed) showed the app idle (0.1–0.3 % CPU), no frame after t = 224 ms, and in the working run the extra frame at ~208 ms from the delayed parked-window repaints: the lost wake of the test hook above. After the hook fix, 4/4 pass three times (`logs/F7-01-ab-layout-parity.txt`).
- **Run 2 (final):** 1065 passed, **1 failed**, 14 ignored: `idle_frames::the_paused_network_monitor_draws_no_frames` (`8 passes in 4 s … network-monitor … "occluded":true`). `capture_hotkey` 1/1, `app_lifecycle` 53/53, `layout_parity` 155/155; the three one-display failures of P7-06 and the visual ones are gone because the 2560×1440 display is back.
- **`idle_frames` is unstable on two displays and not because of this change:** alternating the two behaviours in one build (a temporary `EFRAME_THROTTLE` switch, removed), four rounds each, same machine: throttle restored → the suite failed in **4 of 4** rounds (3, 3, 4+, 2 cases); patch → **3 of 4** (4, 2, 1, 0 cases) (`logs/F7-01-idle-frames-ab.txt`); the failing windows are always `"occluded":true`. It passed in both P7-06 runs, when there was one display. **Open for P7-06** (see its row).

`E2E-REPORT.md` carries the dates and results of run 2, and the new case has its row ("a hotkey with the main window hidden reaches the kernel within 10 ms"). (Corrected 2026-12-22 in F7-02: this paragraph first said the case had no row; I had looked before the report was rewritten.)

**NOT VERIFIED:** (a) Windows and Linux (the patch is not applied on Windows; Linux was not run; G5); (b) T3e goal 100 ms (at 120.2 ms; F7-02, F7-03); (c) a quiet machine (`loaded` throughout); (d) `cargo xtask ci` twice green with two displays (the `idle_frames` instability above); (e) the clipboard check on this build on an idle machine.

## F7-02 · The overlay windows are made while the screen is grabbed (2026-12-22) — PARTIAL

**Criteria (card):** the overlay window is requested before the grab ends; it shows the frozen picture; a failed grab closes it and loses nothing; T3e ≤ 150 ms; `capture_overlay` and `capture_hotkey` green; overlay ids unchanged; T3e measured.

**What changed.** Before: the capture worker grabbed the screen, then `select` published the request, then the UI made the windows (hidden, one pass), then drew them (second pass): grab → window → first frame in series. Now:
- `RegionSelector::open(&[OverlaySpec])` / `close()` (`ports.rs`, default no-ops). The region flow calls `open` for the displays it is about to grab (`flow.rs`), before `prepare` and the grab, and `close` when the grab fails; the error path itself is unchanged.
- `OverlayHub` keeps a *pending* request (the specs, no pictures): `open` sets it and wakes the UI, `close` clears it and wakes the UI, `select` clears it first (also when the grab gave no frame). `OverlaySpec::numbered` is the one place that names a display's window (the pending windows and the drawn ones get the same ids, so the drawn pass reuses the window).
- `OverlayWindows::render_pending` makes one hidden, empty window per pending display with the new `sx_ui_kit::viewport::create_hidden` (declared hidden in every pass it is wanted, one paint request in the creating pass, no content), and tells the host the names once (`overlay_window_created`). The pass that gets the pictures draws and shows the windows as before. The windows' viewport builder and the primary scale are shared by both (`viewport_builder`, `primary_scale`).
- E2E build only: `SHAREX_E2E_GRAB_DELAY_MS` (`SlowCapturer`) makes the fixture screen take time to grab, like a real one.

**Deviations (stated).** (1) The card names `wiring_hotkey.rs`; no such file exists, so the two named tests live in `features/domain/capture/tests/flow.rs` (flow level, with the existing doubles) next to the existing region tests, and the real-app test in `app_lifecycle.rs`. (2) The card's "hotkey sink starts the grab job and sends `WantOverlay`" is not how this code is built: the sink only posts the press (F7-01), the capture command runs the flow on a worker, and the flow is where the grab starts, so `open` is called there. (3) A display-parallel grab, which I started and then removed as outside the card, is not part of this change.

### Tests (red `logs/F7-02-red.txt`, `logs/F7-02-red-e2e.txt`; green `logs/F7-02-green-e2e*.txt`; break-its `logs/F7-02-breakit.txt`)

- `flow.rs`: `the_overlay_window_is_requested_before_the_grab_ends` (grab 200 ms: `overlay-open:1,2` is in the log before `capture` and `grabbed`, and no `overlay-close`), `the_overlay_opens_one_window_for_the_one_display_of_active_monitor_mode`, `a_failed_grab_closes_the_overlay` (open → grabbed → close; permission message, no overlay question). Red before the flow called `open`: 3 failed, 38 passed; 41/41 after.
- `hub_tests.rs`: `open_shows_a_pending_request_that_the_frames_replace`, `close_drops_the_pending_request_and_wakes_the_ui`, `no_frames_leave_nothing_pending` (11/11).
- `ui-kit/tests/viewport.rs`: `a_window_made_before_its_content_is_kept_hidden_until_the_content_pass_shows_it` (3/3).
- Real app, `app_lifecycle.rs`: `the_overlay_window_is_made_while_the_screen_is_still_being_grabbed` (one display, grab 400 ms) and `both_overlay_windows_of_two_displays_are_made_while_the_screen_is_still_being_grabbed` (`two-mixed-dpi`). **Red** with the flow's `open` call off: `grab_started 2647.3, window created 3059.5, grab_done 3057.0, first frame 3085.6` and `the window was made 412.2 ms after the grab began`. **Green** (single, three runs): window created 9.2 / 9.6 / 10.8 ms after `grab_started`, first frame 5.3 / 4.8 / 7.4 ms after `grab_done`; two displays (three runs): both windows 15.5 / 14.8 / 14.6 ms after the grab began (two marks, one per display), first frame 16.1 / 15.9 / 5.8 ms after `grab_done`.
- **Break-its (all valid, files restored byte-identical):** A the names told on every request (e2e: `the window was announced more than once`); B `open` moved after the grab (flow tests 1 and 3 red, 39 passed); C `close` removed (test 3 red, 40 passed); D `select` leaves the pending request (2 hub tests red); E `create_hidden` stops declaring the window once it exists (viewport test red). The first attempts at B and C were void (B did not compile; C passed because my `at()` helper counted a missing log entry as late): the helper now fails on a missing entry, and B and C were run again. Test 3 of the three hub tests (`no_frames_leave_nothing_pending`) passed against the stub, so only D proves it.

### Real runs (release build of this tree, `evidence/F7-02-run-script.sh`, `logs/F7-02-ab/`, `logs/F7-02-real/`)

**One display, tray, 10 real presses per cell, interleaved, machine quiet at the start (load average 1.4; the harness still flags every run `loaded`):**

| cell | build | T3e_1display p50 (min–max) | first frame after `grab_done`, p50 |
|---|---|---|---|
| 1 | F7-02 | **41.2** (38.7–47.2) | 10.6 |
| 1 | F7-01 | 70.1 (61.4–152.3) | 35.7 |
| 2 | F7-02 | **40.5** (38.8–46.7) | 9.9 |
| 2 | F7-01 | 68.4 (61.7–122.8) | 32.3 |
| 3 | F7-02 | 64.6 (50.4–132.5) | 13.0 |
| 3 | F7-01 | 69.2 (61.9–91.4) | 36.1 |

The window is made about 10 ms after the press in every press, during the grab; `done→window_created` is now negative (−20 ms p50 on one display, −65 ms on two): the gap is an overlap. Cell 3 of F7-02 has a longer grab (35–69 ms, against 27–31 ms in cells 1 and 2), which is why its T3e is higher; its first frame still follows the grab by 13.0 ms. Gain on one display: about **−29 ms** at p50 in the two cells with equal grabs.

**Two displays, tray (the D-02 judging state), one cell each, not comparable:** F7-02 `T3e` p50 **141.1** (72.7–236.1), control (the F7-01 build, same run) p50 **117.9** (64.6–159.9). The F7-02 cell ran at load average 25 (Chrome 47 %, Finder 37 %), the control at 8. In 5 of the 10 F7-02 presses the first frame came 105–135 ms after `grab_done` (T3e 186–236 ms); the other 5 came 15–28 ms after it (T3e 72.7–96.3). I do **not** know the cause of those five. It did not reproduce in the 40 F7-02 presses on one display (one press at 60.7 ms after the grab, the rest ≤ 17 ms), nor in three two-display e2e runs; the 2560×1440 display dropped out again before I could repeat it (`displays=1` from 11:30), so the two-display state cannot be re-measured now. The load difference is a possible cause, not a proven one.

**Verify:** `cargo xtask e2e --suite capture_overlay --suite capture_hotkey --suite overlay_crash_recovery --suite capture_kinds --suite auto_capture --suite visual_capture`: 6 suites, 44 results, exit 0 (`capture_overlay` 31 passed, 2 ignored; `visual_capture` `s_cap_01_region_capture_overlay` passed, so the overlay ids are unchanged) (`logs/F7-02-e2e-suites.txt`). `app_lifecycle` after the refactor: 54 passed, 1 failed: `main_window_opens_at_the_saved_size_and_position` (`the window is at (80, 140), expected (120, 140)`), the same one-display failure as P7-06. Gates: fmt, clippy (`sx-feature-capture`, `sx-ui-kit`, `sharex-desktop --features e2e`), `comments`, `ui-rule`, `layers`, `boundaries`, `contracts`, `duplicates`, `settings-readers`, `resource-rules`, `i18n`, `deny`, `status --check` all ok (`logs/F7-02-sweep.txt`); `cargo xtask budget` reports `effects 1080p cpu > legacy.Skew: 0.36 ms is more than 20% over the accepted 0.25 ms`, an image-effects timing this change does not touch (not investigated).

**Verdict: PARTIAL.** DONE: the windows are made during the grab (real app, one and two displays), the pixels draw them at once (first frame ~10 ms after the grab), a failed grab asks the selector to close, T3e on one display 70 → 41 ms. NOT DONE / NOT VERIFIED:
1. **T3e in the D-02 state (tray, both displays on) is not established.** One loaded cell gave p50 141.1 ms (inside the 150 hard gate, above the 100 goal, and worse than its control); the cause of the 105–135 ms stalls in it is unknown. Retake when the second display is connected: `docs/plan/v6/rev7/evidence/F7-02-run-script.sh <xtask> <out> f702a=<f702 app>=<label> f701ctl=<f701 app>=<label> f702b=<f702 app>=<label>` (three interleaved cells, quiet machine); if the stalls repeat, the fallback of the card is to keep the window hidden until the pixels arrive (this change already does so) and D-11 is judged at U7-04.
2. **A failed grab on the real app.** The e2e build cannot make the grab fail and I did not revoke Screen Recording. Covered by the flow test (`close` is called, error path unchanged) and the viewport test (a window not declared is not kept), not by an observed OS window closing. Command to run it: an e2e case with a capturer that returns `Permission` after the delay, then `winlist <pid>` showing `total` back to the window count before the press.
3. Windows and Linux: not run (the hidden-window creation and the pixel pass are the same egui calls; eframe's own paint path differs per OS).

### F7-02 addendum (2026-12-22, after F7-03): the two-display retake, `logs/F7-02-ab2/`

The second display was connected again at 15:15, so I ran the open measurement: three interleaved cells of the F7-02 build (`d25d2f1d`) and the F7-01 build, two displays, tray, 10 presses each (`evidence/F7-02-run-script.sh`). **The machine was heavily loaded** (load averages 11–47 at the cell starts; other sessions' `engine-…` builds at 70 %, Finder, ScanDoc, `kernel_task` at 27–39 %, WindowServer at 27–33 %); every run is `loaded`.

| cell | F7-02 T3e p50 (min–max) | F7-01 T3e p50 (min–max) | F7-02 grab p50 / max | F7-01 grab p50 / max |
|---|---|---|---|---|
| 1 | 235.2 (86.2–586.7) | 141.8 (118.1–198.6) | 126.0 / 526.4 | 88.6 / 137.4 |
| 2 | 222.2 (89.3–410.9) | 118.5 (106.0–167.9) | 106.5 / 366.0 | 70.8 / 112.0 |
| 3 | 96.9 (79.8–531.0) | 140.5 (120.0–536.5) | 70.1 / 456.4 | 85.4 / 456.5 |

What it shows and what it does not:
- **The medians cannot be trusted.** The grab itself has outliers of 366–526 ms in both builds under this load (F7-01 cell 3: 456.5 ms), and the F7-02 medians swing from 97 to 235 ms between neighbouring cells.
- **The fast presses of F7-02 are much faster** (minimum T3e 79.8–89.3 ms against 106–120 ms) and its window is made at 8–31 ms.
- **The post-grab stall is real and belongs to F7-02:** the first frame came more than 100 ms after `grab_done` in 6 of 30 F7-02 presses here (107, 118, 119, 127, 134, 145 ms; max 145) and in 5 of 10 in the first two-display cell, against **0 of 30** for the F7-01 build in the same cells (after-grab p50 45–51 ms, max 71.5 ms), and 0 of 40 on one display. So under load it is not only noise.
- **Not found why.** Candidates I did not test: (1) the window server doing the grab and the creation of two hidden windows at once (F7-02 grab p50 is higher than F7-01's in two of the three cells, 126 and 106 against 89 and 71 ms); (2) the first draw to a hidden window that was made 70 ms earlier instead of 5 ms earlier. Finding out needs per-pass marks in the root pass and a build with symbols; not done.
- **Consequence for the gate.** With the second display on, F7-02 does not reliably improve T3e and can make the p50 worse under load (222–235 ms against a hard gate of 150 ms in two cells). F7-01 alone measured 118–142 ms in the same cells. If the next quiet measurement shows the same, the change should be reverted for two displays or made conditional, and the gate argued at U7-04 (D-11). The one-display gain (T3e 70 → 41 ms) stands.

So F7-02 stays **PARTIAL**, and the row of the ledger says that the two-display state is the open part.

## F7-03 · The 181 MB / 13 s window-idle run (2026-12-22) — PARTIAL

**Question (card):** is the anomaly of report §4.2 run 3 (a window-open idle run with 181 MB and 13 s of CPU) reproducible? Expected: ≤ 55 MB and CPU ≤ 0.05 %.

**Method.** The release build of F7-02 (`d25d2f1d`), the main window open and left alone, `idle-window` = the 5-minute window of gate T2a that starts at +90 s, ten independent launches with the harness's D-03 waits skipped (`--quiet-wait 0 --quiet-window 3`; every run is `loaded`: Finder at 104 % in the quiet check). Then four more launches with `vmmap -summary` at +15 s and `xctrace record --template 'Time Profiler'` attached for the whole window (step 2 of the card). Scripts: `evidence/F7-03-run-script.sh`, `evidence/F7-03-profile-script.sh`, `evidence/F7-03-profile-summary.py`; results `logs/F7-03/ten-runs/`, `logs/F7-03/profiled/`.

**Result: the anomaly did not reproduce: 0 of 14 runs.**

| runs | footprint T1d | CPU in the window | over 0.05 % |
|---|---|---|---|
| 10 plain, one display | 46.0–48.6 MB | 0 / 0 / 420 / 10 / 150 / 10 / 950 / 80 / 450 / 0 ms (0.0000–0.3156 %) | 3 (runs 3, 7, 9: 0.1396, 0.3156, 0.1495 %); run 5 is 0.0499 % |
| 4 profiled, two displays | 46.4–48.8 MB | 10 / 100 / 1190 / 980 ms (0.0033–0.3931 %) | 2 (runs 3, 4: 0.3931, 0.3253 %) |

The footprint is flat inside every run (45–50 MB at +5 s … +end; `Malloc Large` 0.0 MB) and every run is under 55 MB: the 181 MB is not seen. The largest CPU in a window is 1190 ms, not 13 s. RSS falls from ~112 MB to 17–110 MB near the end in most runs (the OS compresses the idle pages; the footprint does not move), so it is not a memory signal.

**What the late CPU is (5 of 14 runs over 0.05 %, 0.4–1.2 s per 5 minutes).** The time profile of the two profiled runs that had it (runs 3 and 4, `logs/F7-03/profiled/profile-summary.txt`): the samples come in a few busy seconds (run 3: seconds 8–26, 84, 124, 139–150 of 293, e.g. 102 samples in one second), the rest of the window is empty. In the busy seconds the event thread decodes records from the WindowServer (`SLEventCreateNextEvent` → `CGSDecodeEventRecord`, 129 of 903 busy samples in run 3), AppKit routes them (`routeMouseMovedEvent` 10 and 14 samples, `-[NSWindow sendEvent:]` 11 and 29), and the main thread then runs the app's frame: Metal command submits (12 and 21) and Core Animation commits (36 and 30). The profiled run without the burst (run 2, 100 ms) has 102 samples in all, no event decoding. So the extra CPU is the app redrawing in answer to pointer events that the window server delivers while the machine is in use (the owner and other sessions work on it during the runs); it is not a timer (`CFRunLoopTimer` frames: 3–5 samples), not a leak, and not a wake-up (the harness counts 0–1 wake-ups in those windows). The release binary is stripped, so the app's own frames are addresses only: I cannot name the egui/winit functions in the stacks.

**Not proven.** (1) The link to pointer events is read from system frames in two profiles; I did not move the pointer over the window under control and measure (the command would be: start `idle-window --runs 1`, post `CGEventCreateMouseEvent` moves over the window for 10 s at +120 s, compare `cpu_window_ms` with a run without; it moves the owner's cursor, so I did not do it). (2) Whether the app should redraw less per pointer move (render-on-demand) is a design question for the later cards (K7-08). (3) The original 13 s / 181 MB run may have been such an interaction with a longer input burst; I cannot tell.

**Deviations.** The card's step 2 says to attach on "the next repro run"; no run reproduced the anomaly, so I profiled four extra launches in the hope of catching the smaller bursts, and did. Three attempts of the profile script were void (the first one's logs are in `logs/F7-03/profile-first-attempt/`): the first recorded +85…+300 s and missed most of the +90…+391 s window (a trace with one sample); the second recorded to +400 s, the app exited first and `xctrace` hung while saving (killed by pid, nothing else touched); the third was timed from the moment the script saw the app, not from its launch. The final script times every step from the app's launch and ends the recording before the app does.

**Tests / break-it:** none to write: no owner in our code was found (card: "else n/a with reason"). No source file changed.

**Verdict: PARTIAL.** The card's literal DONE condition ("0/10 reproduced") is met for the anomaly; the Expected CPU ≤ 0.05 % is missed in 5 of 14 runs and attributed, from profiles only, to input events on a machine that is in use. NOT VERIFIED: the controlled input experiment above; the same ten runs on a quiet machine (D-03); Retina.

## F7-04 · QoS-per-job prototype verdict (continues U-06) (2026-12-22) — DONE: reverted, the prototype is not adopted

**Question (card):** keep the QoS prototype (every pool thread at `QOS_CLASS_BACKGROUND`, patch `docs/plan/v6/rev6/evidence/U-06-proto-qos.patch`) or revert it? Rule of the card: keep only if capture latency is ≤ +5 ms **and** CPU is not worse; otherwise revert.

**Method (the card's step 1, as written).** Real hotkey presses with the real release binaries, two displays, tray, 8 presses per run, interleaved in time: baseline `sharex-desktop-3755b37f` r1, prototype `sharex-desktop-proto-qos` r1, baseline r2, prototype r2 (`zsh docs/plan/v6/rev6/evidence/U-06-run-script.sh ~/sharex-rev5/bin/<binary> 8 <binary>-r<n>`, 15:27–15:33). Step 2: `U-06-parse.py` on every perf file, output in `logs/F7-04/parse-all.txt`, run logs in `logs/F7-04/*.run.txt`. Both binaries are the builds of rev 5/6, i.e. before F7-01 (pressed→received 101.4 ms in every run, as in the old baseline).

**The machine was loaded for the whole time** (load averages 21 → 26 → 24 → 19 before each run, 67.7 after the last; Finder, `kernel_task`, other sessions' `engine-…` builds), so absolute numbers are not the T3e of a quiet machine; they are paired and interleaved.

| run | presses | T3e p50 (min–max), ms | grab p50, ms | restarts (another app was frontmost) |
|---|---|---|---|---|
| baseline r1 | 8 | 400.1 (380.7–2208.7) | 115.9 | 8 |
| prototype r1 | 8 | 538.4 (401.6–1188.6) | 226.4 | 5 |
| baseline r2 | 8 | 383.2 (377.7–521.0) | 81.1 | 0 |
| prototype r2 | 7 | 1683.3 (484.8–6762.4) | 1296.9 | 3 |
| **baseline, both** | 16 | **391.3** (max 2208.7) | 99.7 | – |
| **prototype, both** | 15 | **652.8** (max 6762.4) | 288.9 | – |

**Latency leg: fails.** The pair r1 (both runs ran within two minutes of each other, load 21–24): +138.3 ms at p50 and the grab is twice as long (226.4 vs 115.9 ms). Pooled: +261.5 ms at p50, grab +189.2 ms, the time after the grab +70.1 ms (266.4 vs 196.3). The limit of the rule is +5 ms; the pooled median is 52 times that limit and each pair is over it. The cause is the expected one for this change: the grab runs on a pool thread that is now a background-class thread, and the scheduler gives it less CPU when the machine is busy; it is what the run shows, but I did not isolate it (no run with only the grab thread changed).

**CPU leg: NOT VERIFIED, and not needed for the verdict** (the rule is "latency ≤ +5 ms **and** CPU ≤ before"; one failed leg decides). The script prints the CPU time of the process at the last press minus the CPU time of the first process; when the app is restarted it is a difference of two different processes, so three of the four numbers are meaningless (baseline r1 `-300 ms`, prototype r1 `640 ms`, prototype r2 `840 ms`). Only baseline r2 had no restart: 1980 ms over 8 presses (247 ms per press).

**Deviations and surprises.** Restarts: the script presses Escape only when the app is frontmost and restarts it otherwise; other applications took the focus in 16 of the 32 presses (31 of them parse to a complete mark set, the 31 in the table) (`frontpid=455` / `503` / `32082`), so the runs have restarts (first press after a 12-second warm-up each time). The prototype r2 had odd presses (1: `windows_during=1`, the overlay did not show within the script's 4-second wait, and the Escape that followed left one saved image; 6: `marks+3`; 7: `marks+11`) while the load average went to 67; one capture image and the preview thumbnail were created, **not looked at and deleted at once** (`find … -name '*.png' -o -name '*.jpg'` → 0). I did not repeat the runs: the verdict does not change by a quieter retake unless the prototype turned out to cost under +5 ms, and nothing in the 15 prototype presses points that way (the fastest prototype press was 401.6 ms against 377.7 ms for the fastest baseline press).

**Tests / break-it: none exist and none apply.** The prototype is not in the tree: `grep -rn 'pthread_set_qos_class\|QOS_CLASS' --include='*.rs' --include='*.toml'` finds nothing outside the evidence patch, `crates/kernel/src/lib.rs:4` is still `#![forbid(unsafe_code)]`, and there is no "prototype contract test" to run or to break. The card's fallback ("prototype branch gone → DONE 'dropped'") applies to the tree; the binaries were still on the disk, so the measurement was made.

**Verdict: revert = not adopted.** Nothing to revert in the code; the patch stays in `docs/plan/v6/rev6/evidence/` as the record, and K7-06/the kernel cards must not add a QoS class to the pool without a measurement that passes the +5 ms rule. NOT VERIFIED: the CPU leg; a retake on a quiet machine (D-03) — command: the card's step 1 with the four binaries after a quiet check; the same on the current build (F7-01/F7-02), because the old binaries have the 101 ms hotkey delay in them.

## K7-01 · One RGBA copy per display (continues K-01) (2026-12-22) — PARTIAL

**Criteria (card):** a real grab allocates one display-sized buffer per display, not three; V6 L2 peak ≤ 1 frame + 6 MB; [E] grab −20…−40 ms, peak −44 MiB; tests `a_grab_allocates_one_frame_per_display` (red today: 3) and the unedited `pipeline_copy`; break-it: reintroduce `to_vec`; real run `peak-real` (−2 frames) and the `hotkey-real` grab hop.

**Finding first: the card describes a state that no longer exists.** Its evidence (`alloc-trace-start-up.md`, 3 × 14.06 + 3 × 7.9 MiB) is the build before row K-01 (commit `54bb14a2`, 2026-12-20: `cg_image_to_rgba` reads the OS bytes in place and writes the converted pixels straight into the `Arc` the picture keeps; `crates/platform/src/native/macos/support.rs`, `frame::rgba_image_from_rows`). Steps 1 and 3 of the card (remove the two intermediate copies) were done there. So "red today: 3" is false: the test is **green on HEAD**.

**What I added (one test, no production code).** `a_real_grab_allocates_one_frame_per_display` in `crates/platform/src/native/macos/capture.rs` (next to K-01's test, where the counting allocator is; the card's path `crates/platform/tests/contract/capture.rs` does not exist and a second integration binary would copy that allocator). It grabs every real display through the public `capture_displays` call, counts the live bytes of the calling thread and requires peak ≤ frame + 1 MiB; it skips without the Screen Recording grant or without a display. K-01's own test used a synthetic picture and `cg_image_to_rgba` only.

**Red evidence = the break-its** (`logs/K7-01/breakit.txt`, files restored, `git diff --stat` = the +42 test lines only):
- the card's: `.to_vec()` of the OS bytes → `a_grab_allocates_one_frame` red (`held 16588816 bytes … for a frame of 8294400`) **and** the new test red (`the grab of display 2 held 29491968 bytes at once for a frame of 14745600 bytes`);
- a copy of the finished frame inside `capture_displays` → **only the new test** is red (`held 29491984 bytes`, 4 other tests ok): this is what the new test adds over K-01's.

Green on HEAD: `cargo test -p sx-platform capture` → 9 passed (`logs/K7-01/K7-01-verify-platform.txt`); `cargo test -p sx-feature-tasks --test pipeline_copy` → 3 passed, unedited (`…verify-pipeline-copy.txt`); fmt, `clippy -p sx-platform --all-targets -D warnings`, `xtask comments` (2097 files) and `xtask status` are ok.

**Real measurements on HEAD** (`logs/K7-01/experiments.txt`, throwaway tests, reverted):
- footprint peak of one real grab of the 2560×1440 display, first grab of a process: frame 14.06 MiB, peak over before **14.34 MiB** = one frame;
- stages in a release build: `CGDisplayCreateImage` 22–57 ms (118 ms on the first call) and the whole `cg_image_to_rgba` **2.1–6.4 ms** (one 32.5 ms outlier at load average 104); `CGDataProvider::data` costs 0.0 ms, it is not a copy;
- **the card's step 2** (draw once into the final buffer with `CGBitmapContext`, the image's own colour space): the pixels are identical (0 of 3,686,400 differ) and it takes 3.0–5.7 ms against 4.0–7.9 ms in place on the large display and 2.0–4.5 against 2.1–3.2 ms on the small one: **a saving of 0–4 ms per grab**, not 20–40 ms.

**Real run, before against after K-01** (`logs/K7-01/`, `evidence/K7-01-ab-script.sh`; interleaved A B A B; A = `sharex-desktop-4adcb05f`, the last build before K-01, B = `sharex-desktop-3755b37f`, the first with it; two displays, tray, every run `loaded`, load average 33 → 17; app logs: no error, warning or panic line):

| | `peak-real` peak over the pre-press value, MB (3 runs per cell) | `hotkey-real` grab hop p50 / min / max, ms (10 presses) |
|---|---|---|
| A1 before K-01 | 59.2, 46.9, 58.2 | 93.2 / 73.6 / 361.6 |
| B1 with K-01 | 59.2, 59.3, 59.1 | 91.8 / 69.8 / 400.4 |
| A2 before K-01 | 58.1, 60.4, 59.1 | 138.8 / 90.9 / 968.7 |
| B2 with K-01 | 57.7, 58.4, 59.7 | 109.0 / 76.9 / 157.0 |
| pooled | A median **58.6** (46.9–60.4) · B median **59.2** (57.7–59.7) | p50 within load noise; minima −4 and −14 ms |

**Result:** the task of the card is true and now guarded by a test that sees the real path, but **the card's expected effects are not there**: K-01 did not change the app's peak (58.6 → 59.2 MB, not −44 MiB) and the grab hop did not fall by 20–40 ms (the grab is the OS call, 22–57 ms of it, and a 2–6 ms conversion). The three copies of the old state were transient (freed inside the grab); the +59 MB peak of a press is set later, with the frame alive in the overlay. Not shown here which owner it is (NOT VERIFIED): `peak-real` against a build with the overlay's copies counted, or the `alloc-trace` build on a press.

**Not done, and why (a deviation the owner may overrule):** step 2 (`CGBitmapContext`) is not implemented. The goal it serves (one buffer per display) is already met, it saves at most 4 ms, and it would replace the validated K-01 path (padded rows, premultiplied cursors, channel orders) with a second one. If the owner wants it anyway: E3 in `experiments.txt` is the working draw (`NoneSkipLast`, the image's colour space).

**Verdict: PARTIAL.** NOT VERIFIED: the card's own evidence file repeated on HEAD (`alloc-trace` build: `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only CARGO_PROFILE_RELEASE_STRIP=none cargo build --release -p sharex-desktop --features alloc-trace`, then a press with `SHAREX_ALLOC_TRACE_FILE`); the grab hop on a quiet machine (D-03); 4K; the Windows and Linux capturers (not touched).

## K7-02 · Give memory back after a session (2026-12-22) — PARTIAL: no sub-step has a measured gain, no code kept

**Criteria (card):** after an editor or capture session the footprint returns to ≤ S0 + 3 MB. Steps, each its own commit and measured: (a) Skia cache limits + purge on editor close; (b) `MemoryRelief` + `malloc_zone_pressure_relief(NULL, 0)` at idle settle points; (c) destroy the editor viewport on close instead of hiding it. Fallback: a sub-step with no measured gain is reverted and recorded; still above +3 MB → PARTIAL, U7-03 continues.

**Red today** (the card's e2e cases exist already, `#[ignore]`d "quiet only"; run as written with `cargo test --profile e2e -p sharex-desktop --features e2e --test idle_release <case> -- --ignored --nocapture`, machine `loaded`, 2 displays; `logs/K7-02/red-*.txt`):

| case | S0 | S0' (90 s later) | growth | limit |
|---|---|---|---|---|
| `five_editor_sessions_grow_the_footprint_by_at_most_5_mb`, run 1 | 45.0 MB | 127.0 MB | **+82.0 MB** | 5 |
| same, run 2 (scratch build, `exp1-skia-and-vmmap.txt`) | 44.0 | 60.0 | **+16.0** | 5 |
| same, run 3 (scratch build, `exp2-relief.txt`) | 45.0 | 126.0 | **+81.0** | 5 |
| `an_idle_app_returns_to_its_start_footprint_and_draws_no_frame` (7 captures) | 133.0 | 138.0 | **+5.0** (frames 669 → 669) | 3 |
| same, with the relief thread (`exp3-…`) | 132.0 | 139.0 | **+7.0** (frames 1107 → 1107) | 3 |

The growth jumps between runs (+82, +16, +81; E-20 saw +77, +212, +17). The footprint categories explain it (`footprint -p`, S0' of run 1): **Malloc Large 63 MB in 2 regions** (0 at S0), Malloc Small 22 → 31 MB, graphics (unmapped) 2 → 11 MB, IOSurface unchanged 5.2 MB. `vmmap -w` of run 3 (`exp2-vmmap-s0prime-malloc-lines.txt`): `Malloc Large (empty)  7242c00000-7244ba8000 [ 31.7M 0K 0K 31.6M]` and `…7244c00000-7246bb0000 [ 31.7M 0K 0K 31.7M]`: two freed 31.7 MiB blocks that libmalloc keeps, resident 0, dirty 0, **swapped 63.3 MB**, which the footprint counts. Run 2 had no such regions (S0' categories: Malloc Small 28 MB, graphics 11 MB, no Malloc Large) and still grew +16 MB. E-20 traced the 31.7 MiB blocks to macOS itself: a system font file decrypted into a `CFData` that doubles up to 31.7 MiB (`libFontParser … __CFDataGrow → realloc → xzm_malloc_large_huge`) every time a normal window draws its title bar and menu text; libmalloc's timer gives the blocks back at a time the app does not control.

**(a) Skia caches: nothing to give back.** Scratch log inside the app at the editor's release (60 s after the last close; `exp2-skia-and-relief-at-release.txt`): `on_release: skia resource cache used 0 limit 33554432; font cache used 0 limit 2097152`. The raster library holds 0 B in both caches, so a purge frees nothing and lower limits change nothing. Not built, not committed (the card's fallback).

**(b) `malloc_zone_pressure_relief`: freed nothing in 9 of 9 calls.** Scratch call in the app, footprint read with `proc_pid_rusage` before and after:
- at the editor's release, run 3 (+81 MB, the 63.3 MB of empty large blocks present): `relief: footprint before 131695672 after 131695672 relief returned 0`;
- every 15 s through the 7-capture case (`exp3-relief-idle.txt`, 8 calls from t+15 s to t+120 s, the captures end near t+45 s): `t+ 45s footprint before 145720328 after 145720328 relief returned 0` … `t+120s footprint before 145228808 after 145228808 relief returned 0`.
This is the third independent result: E-20 (`S0' 258 MB` unchanged) and the research note (2 of 12 runs). Not built (no trait, no settle hook, no test, as the card's own fallback says), not committed.

**(c) Destroy the viewport on close instead of hiding it: not tried, reasoned only.** `crates/shell-core/src/viewports.rs` already releases a closed window's native window after `IDLE_RELEASE` (60 s, issue 005) and the gate reads the footprint 90 s after the last close, so destroying at the close moves nothing at S0'. In run 2 the window was released and 9 MB of graphics memory (unmapped) was still there, so the viewport is not what holds it. **NOT VERIFIED by a run**; command if wanted: the editor-cycles case with `IDLE_RELEASE` set to 0 in a scratch build, and compare `Owned physical footprint (unmapped) (graphics)`.

**Result.** The card's accept line (≤ S0 + 3 MB) is not met and none of its three sub-steps helps, measured in the app that is the unit under test. What is left is system memory (the font-parser blocks libmalloc keeps, +63 MB when they are still there), +6 MB Malloc Small and +9 MB of graphics. A fix that changes the app (not a call at idle) belongs to the owner decision D14 of rev 6 (options listed in `handoffs/E-20.md` §6) and to U7-03, as the card says. No tree change; the three scratch edits were reverted (`git status` shows only these logs). Editor reopen time is unchanged (nothing changed).

**Verdict: PARTIAL.** NOT VERIFIED: sub-step (c) by a run; the release build (`soak-real`, five RR-6/RR-7 cycles; the e2e profile is not the release binary and the editor cannot be opened on a release build without the e2e hooks); a quiet machine (D-03); the same cases on Windows/Linux (different allocators and font stacks).

## K7-03 · Small-allocation diet (continues L8 step 2) (2026-12-22/23) — DONE

**Criteria (card):** every start-up heap owner over 1 MB that tray mode does not need becomes lazy; one commit per owner, with its byte delta; tests: `app.counters` shows it not built at a `-silent` start (red first); break-it: build eagerly → red; real run `idle-real --runs 3` per commit; expected T1a ≤ 40 MB with margin [E 36–38].

**Step 1, re-measure on HEAD** (release build of `d25d2f1d`, empty `HOME`, `-silent`, +35 s; `logs/K7-03/footprint.txt`, `heap-s.txt`, `vmmap-summary.txt`): `Physical footprint: 40.5M` (peak 41.7M); `All zones: 111934 nodes (24363241 bytes)`; size classes `1040KB[1] 272KB[27] 208KB[1] …`; Malloc Small 23 MB. The size classes are those of the 2026-12-19 census (`docs/plan/v6/small-allocations-start-up.md`), whose owner table names **one** owner over 1 MB that tray mode does not need in full: the Fluent resources (`I18n::add_resource`, 1.4 MB live in 5,961 blocks); the window system (4.9 MB) is not ours, and every other owner is under 0.5 MB. **Deviation (same as that report, EC2):** the card's "tracer at 64 KiB for 5 s" cannot see allocations under 1 MiB made by the C libraries; the totals of `heap -s` are used instead, byte for byte.

**Owner size, measured before building anything.** A scratch build that skips all `.ftl` parsing (env var, removed) against the same build with it, interleaved, tray, +35 s (`logs/K7-03/ftl-skip-ab.txt`): live nodes 111,697 / 111,765 → 105,993 / 105,901 (−5.7k nodes, the 5,961 blocks of the old report), footprint −2…−3 MB; heap bytes were noisy between launches (24.3, 24.4, 20.8 MB with parsing). So the owner is above the card's 0.5 MB line and is the one commit of this card.

**Step 2, the emoji table:** `features/domain/editor/src/emoji.rs` builds it in a `OnceLock` (`catalog()`), and nothing in `apps/desktop/src` calls it at start; the census has no block of its size. Nothing to change.

**What I built (one commit, one owner).**
- `crates/kernel/src/i18n.rs`: `I18n::add_lazy_resource(language, feature, &'static str)` keeps the text; `pending()`, `parse_pending()`; a key that no parsed catalog has parses the pending ones only when a pending catalog's **text defines that message id** (a line `id =` at the first column; a longer id, a comment, a term or a text inside a value do not count), so ids nobody defines, which a tray start asks for (five `menu.destinations.*` keys have no id in any catalog), parse nothing; `set_language` counts a pending catalog as available; the parsed catalogs sit behind an `RwLock` so a late parse works through `&self`; a rejected lazy catalog is logged with `tracing::warn!`.
- `apps/desktop/src`: `app.rs` keeps `main-window` and `tray` eager (a silent start asks for 119 keys of the first and 17 of the second, found by logging every key looked up, `ui_lifecycle` scratch run), and every other catalog (11 in `app.rs`, 5 image-window, 2 toolbar, and the effects, recording, scrolling, video-tools and auto-capture ones: 23 in all) is added lazily; the e2e gauge `i18n_catalogs_pending` in `counters.rs` and `app.rs`.

**Tests, red first.**
- `crates/kernel/tests/i18n_lazy.rs`, 7 cases. Red: compile error (`no method named add_lazy_resource / pending / parse_pending`, `logs/K7-03/red-i18n-lazy.txt`); after the first implementation the two cases of the id rule were red against the "any miss parses everything" version (`red-i18n-lazy-2.txt`: `left: 0 right: 1` twice); green 7 passed, the 19 older i18n tests still pass.
- `apps/desktop/tests/e2e/ui_lifecycle.rs`: `a_silent_start_leaves_the_lazy_catalogs_unparsed` (gauge ≥ 20 after a silent start; it read 0 while the tray's own strings were in a lazy catalog and 23 after the fix) and `a_window_that_needs_a_lazy_catalog_parses_the_pending_ones` (editor start page opens → 0 pending). Green: 2 passed (`green-e2e.txt`).
- **Break-it** (card): `add_lazy_resource` parses at once → 5 of 7 kernel cases red (`breakit-eager-kernel.txt`) and the e2e case red: `"only 0 catalogs are still unparsed after a silent start; every window's catalog should wait"` (`breakit-eager-e2e.txt`); restored byte-identical (`cmp`).

**Real run, before against after** (`evidence/K7-03-ab-script.sh`, interleaved A B A B A B; A = release build of `d25d2f1d`, B = release build with the change; `idle-real --runs 1` for T1a plus a census launch with `heap -s` and `physfoot` at +35 s; two displays, tray; every run `loaded`, load average 10–35):

| cell | T1a (MB) | heap nodes | heap bytes | footprint at +35 s (B) |
|---|---|---|---|---|
| A1 | 40.58 | 111,666 | 24,345,385 | 41,976,768 |
| B1 | **37.44** | 106,139 | 22,253,481 | 40,387,520 |
| A2 | 42.06 | 106,431 | 27,846,169 | 42,025,920 |
| B2 | **38.31** | 101,225 | 25,840,329 | 39,551,912 |
| A3 | 40.30 | 106,402 | 27,828,457 | 41,927,592 |
| B3 | **37.91** | 101,155 | 25,800,697 | 40,043,456 |

**Byte delta of this commit:** T1a median **40.58 → 37.91 MB (−2.67 MB)**, all three pairs lower (−3.14, −3.75, −2.39); heap −5.2 to −5.5k nodes and −2.0 to −2.1 MB per pair. T1a is now inside the card's expected 36–38 MB band, and under the hard gate of 41.94 MB (D-01) in all three cells (A had 42.06 above it once).

**Regression sweep:** `cargo xtask e2e` on 14 suites (main_window, settings_window, history_window, editor_window, shell_tray_menu, shell_app_windows, startup_features, common_windows, recording_setup, scrolling, auto_capture, image_effects_window, cov_c_toolbar, ui_lifecycle): 84 results, 14 result lines ok, 0 failed (`sweep-e2e.txt`; the strings of every window still resolve after the late parse). `cargo test` of sx-kernel, sx-shell, sx-shell-core and sharex-desktop (`--lib --tests`): 78 result lines, 557 passed, 0 failed (`sweep-unit.txt`). Gates: fmt, `clippy -D warnings` (sx-kernel, sharex-desktop with e2e), `comments` (2098 files), ui-rule, layers, boundaries, contracts, duplicates, settings-readers, resource-rules, i18n all ok.

**Open points.** (1) A rejected lazy catalog is only logged when parsed late (before, at start); the clash test of `crates/shell/tests/areas.rs` still guards the bundled files. (2) The first window that needs a lazy catalog pays about 1.4 MB and a few milliseconds on its first frame; not measured as a time. (3) The Down-state memory above 40 MB at the main window is not this card's (K7-02/U7-03).

**NOT VERIFIED:** the same three pairs on a quiet machine (D-03); Windows/Linux (the same `I18n`, other allocators); the time of the first frame of a window that parses the catalogs (command: `hotkey-real`-style marks around `editor.open`).

**Verdict: DONE.**

## K7-04 · Start-up overlaps eframe; Metal only (2026-12-23) — PARTIAL: both steps measured, no gain, nothing kept

**Criteria (card):** the kernel composition runs on a thread during eframe's set-up and the creator joins it; wgpu asks for Metal only; expected T3a ≤ 200 ms / p95 ≤ 250 ms, T3f ≤ 0.30 s, [E] −20…−40 ms; fallback: no gain → revert, record.

**Step 1, the app work before `run_native` and in the creator** (scratch marks along `run` and the creator, release build, empty `HOME`, `-silent -multi`, 5 starts, `logs/K7-04/step1-marks-run{1..5}.txt`, medians of the five; the scratch marks are removed):

| from → to | ms (median) | what runs |
|---|---|---|
| `main_entered` → `s_logged` | 3.1 | flags, folders, the logger (the first log line compiles the redaction regexes: 2.7) |
| → `s_platform` | 4.8 | `native_platform` (hotkeys, history database, secure store) |
| → `kernel_ready` | 5.8 | the bounds of the window, **`compose_in`: 0.9** |
| → `run_native` called | 8.4 | the rest of `show` (icon, options, the video host slot) |
| `run_native` → the creator starts | **177.3** | eframe, winit, AppKit, wgpu/Metal: window, device, surface |
| `startup::run` | 9.2 | the start-up commands of the kernel (steps 8–10) |
| `install_main_window_with` | 18.0 | the windows registered in the shell |
| tray (`TrayHost::new`) | 11.2 | the status item |
| `tray_ready` | 224.8 | |

The first run after the build (cold file cache) shows the composition at **16.8 ms** (`s_bounds` +15.8 → `kernel_ready` +32.6), the four warm runs at 0.9 ms. So the premise of the card (about 20–40 ms of composition to hide behind eframe's 130–177 ms) holds only for a cold start; on a warm one there is about 1 ms to overlap.

**Tests, red first.**
- `wiring_gpu.rs::only_the_metal_backend_is_asked_for` (macOS): red `left: Backends(VULKAN | GL | METAL | DX12 | BROWSER_WEBGPU)`, `right: Backends(METAL)` (`logs/K7-04/red-metal.txt`; the sanity line that eframe's default is not Metal passed); green with `backends = METAL`, 3 passed (`green-metal.txt`).
- `app_lifecycle.rs::compose_starts_before_the_window_loop` (two marks, `compose_started` and `window_loop_entered`, and an e2e-only `SHAREX_E2E_COMPOSE_DELAY_MS=300` so the order is not a race between two 1 ms steps): red on the sequential code, which is also the card's break-it "compose on main": `order in ["+0.0ms main_entered", "+23.3ms compose_started", "+350.5ms kernel_ready", "+355.8ms window_loop_entered", "+597.0ms tray_ready", …]` (`red-order.txt`); green with the thread: 2 passed with the older `a_silent_start_writes_the_start_marks_in_order` (`green-order.txt`). A real run of the thread build shows the overlap only when the composition is long: cold `+18.0 compose_started, +23.7 window_loop_entered, +34.7 kernel_ready`, warm `+5.0, +6.2 kernel_ready, +7.5 window_loop_entered` (`thread-marks-run{1..3}.txt`).
- **Deviation:** the card names `apps/desktop/tests/wiring_start.rs`; the test went into `app_lifecycle.rs` next to the other mark-order test, whose launcher (`SilentLaunch`, the real binary) it needs. Both tests are gone with the code (below).

**Real run** (`evidence/K7-04-ab-start.sh`, `evidence/K7-04-summary.py`; interleaved A B C × 3 rounds × 10 starts, empty `HOME`, load average 2–7, so not the D-03 quiet machine; A = HEAD `59677e45`, B = A + Metal only, C = B + the thread):

| scenario, metric | A | B (Metal) | C (Metal + thread) | per round (A / C) |
|---|---|---|---|---|
| `start-silent` T3a median (ms) | 235.1 | 235.1 | **230.2** | 221.5 245.9 235.1 / 231.8 228.9 229.4 |
| `start-silent` T3a p95 | 267.9 | 278.5 | 292.5 | |
| `start-silent` CPU in the first 5 s | 310 ms | 310 ms | 310 ms | (T3f target 300 ms) |
| `start-window` T3b median (ms) | 281.4 | 280.4 | **291.9** | 273.7 296.8 283.2 / 305.8 290.5 288.8 |
| `start-window` T3b p95 | 322.1 | 326.7 | 349.1 | |

**Reading it:** Metal only changes nothing (235.1 → 235.1, 281.4 → 280.4, CPU the same: the default "primary plus GL" costs nothing on this build, where only Metal is compiled in: `cargo tree --target aarch64-apple-darwin` lists `objc2-metal` and `wgpu-hal` and no `ash`, `glow` or `khronos-egl`, `logs/K7-04/compiled-backends.txt`). The thread gives −4.9 ms in `start-silent` and +10.5 ms in `start-window`, both inside the 10–25 ms spread between rounds of the same build; the p95 is worse, not better. The card's [E] −20…−40 ms is not reached, T3a is still 230–235 ms against 200 and p95 268–292 against 250, T3f 0.31 against 0.30. Per the card's fallback ("no gain → revert, record") **nothing is kept**: `git diff -- apps` is empty; the patch that was measured is `evidence/K7-04-not-adopted.diff`.

**What the table says about the target.** 177 of the 225 ms are inside `run_native` before our creator runs (79 %); our own work before it is 8.4 ms and our creator's work is 40 ms (the start-up commands 9.2, the windows 18.0, the tray 11.2). The remaining levers are therefore (1) eframe's own set-up (window, wgpu device and surface creation; a Time Profiler capture of it was made on 2026-12-19, `docs/plan/v6/start-up-profile-macos.md`, 70 ms CPU plus sleeps) and (2) the 9.2 ms of start-up commands, which need only the dispatcher and could run on a thread before the window exists, but then the hotkey sink would be installed after the keys are registered (a press in the first 200 ms would be lost). Neither is in this card; (2) changes an order the card did not ask to change, so it is listed, not done.

**Not run (the change is not kept):** the hotkey press right after `tray_ready` on the thread build, and the failure path of the thread (a composition error now surfaces after the window exists, as an `Err` of the creator, instead of before it). **NOT VERIFIED:** a cold start (first start after login; the composition is 16.8 ms there and the thread would hide most of it; needs a purged file cache: `sudo purge`, then `start-silent --runs 1` on binary C, which `sharex-desktop-k704-thread` still is in `~/sharex-v7-bins`); a quiet-machine retake (D-03).

**Verdict: PARTIAL** — steps 1 to 4 done and measured; the card's Done-when (−20…−40 ms, T3a ≤ 200) is not met and the fallback was applied.

## K7-05 · Binary diet without D3/D13 (2026-12-23) — PARTIAL: −0.56 MB kept (a), (b) and (c) fail the size rule, (d) blocked

**Criteria (card):** each variant measured in a scratch `CARGO_TARGET_DIR`; kept only if it saves ≥ 0.5 MB, imaging benches within 5 %, no `$TS` feature removed; tests: size ratchet, `--visual` unchanged, `cargo xtask budget` before/after; break-it: +3 MB on the ratchet → `--check` red; real run: release `size`, `app_lifecycle` + `pipeline_flows` on that binary; expected −3…−6 MB.

**Where the bytes are** (symbols build of HEAD, `strip = none`, `resource --scenario size --by-crate`, `logs/K7-05/size-by-crate-baseline.txt`; 58.31 MB with symbols, 49.95 MB stripped): `__text` 29.54 MB: system/C 3.34, core 3.09, sx_kernel 1.39, sx_effects 1.19, sx_ui_kit 1.17, alloc 0.91, **naga 0.90**, egui 0.81, std 0.59, … **russh 0.39, rustls 0.36, sx_uploaders 0.34, zune_jpeg 0.29, rxing 0.29**. `__const` 14.40 MB: **9.0 MB of it is `features/domain/editor/data/emoji-noto.tsv`** (`include_str!`, 8,994,611 B; the 266 embedded files add up to 11.8 MB) — that is card K7-06, not this one. The card's "−3…−6 MB" was an estimate that took the sizes of whole crates; the code of the packages it names is 3.3 MB in all.

| variant | what | stripped binary (B) | vs HEAD 49,950,256 | 0.5 MB rule | decision |
|---|---|---|---|---|---|
| (a, all) | `opt-level = "s"` for russh, rustls, lettre, rxing, naga, zip, sx-uploaders **and** image, png, zune-jpeg, image-webp, tiff | 49,324,400 | **−625,856** | met | not kept: the codecs add only 65,504 B for code every save and decode runs |
| **(a)** | the same without the five image codecs | **49,389,904** | **−560,352** (−0.56 MB; gzip −0.23 MB, xz −0.11 MB) | met | **kept** (`Cargo.toml`) |
| (b) | egui default fonts off in every crate (25 Cargo.toml files; with only the root one nothing changes: −16 B, about 20 feature crates ask for them too) | 48,712,880 | −677,024 against (a) | met as removal; **not** once the face the screens need is kept | not kept |
| (c) | duplicate versions aligned (`cargo tree -d`: 86 pairs, build tools included) | not built | the crates that exist in two versions and have code in the binary hold 1.15 MB together (both versions): hashbrown 345 KB, regex_automata 243 KB, serde_core 208 KB, num_bigint 96 KB, png 55 KB, …; aligning all of them would give about half, 0.58 MB, and one pair at most 0.17 MB (even split) | no single pair reaches it | not kept, numbers only |
| (d) | skia-safe without `pdf`, `jpeg`, `embed-icudtl` | **BLOCKED** | – | – | see below |

**(a), the kept variant.** `[profile.release.package.<p>] opt-level = "s"` for the seven packages (root `Cargo.toml`, with the measured numbers in its comment). A build from the manifest gives the same bytes as the `--config` build (`Finished … in 0.93 s`, 49,389,904 B: cargo reused the artifacts, so the entries are the ones measured). Start-up, because `naga` translates shaders at start: A/B interleaved, 2 batches × 3 rounds × 10 `start-silent` starts (`evidence/K7-05-ab-start.sh`): batch 1 235.6 vs 240.9 ms, batch 2 232.1 vs 231.9 ms, **pooled 60 per side 233.8 vs 238.7 ms** (p95 291.7 vs 313.6), CPU of the first 5 s 320 vs 310 / 320 vs 320 ms; the difference is inside the 10–25 ms spread between rounds, so no regression is shown, but a change of a few ms is not excluded either.

**(b), why not.** Screens use the monospace face of egui's default fonts: 18 call sites of `FontFamily::Monospace` / `.monospace()` / `TextStyle::Monospace` outside tests, in 14 files (the kit's fields and style, the settings editors and report, the upload, task, tools and capture windows), and the proportional stack ends in the emoji and symbol faces of the same set. The card's condition is "if no screen uses them". Keeping Hack as an own asset (309,408 B) brings the 0.68 MB to about 0.37 MB, below the rule; the emoji faces (418,804 B) would take it further down. Not built beyond the measurement.

**(d), BLOCKED (1 attempt, the cause is fixed and not transient).** With `default-features = false, features = ["binary-cache"]` there is no prebuilt Skia archive for that feature set, so `skia-bindings` falls back to compiling Skia and stops: `failed to run ninja, does it exist in PATH?` (`logs/K7-05/build-d-skia-blocked.txt`); `ninja` is not installed. Why the gain is expected to be nil: the symbols binary holds no `SkPDF`, no Skia JPEG/WebP codec (the `jpeg`/`webp` symbols it has are `zune_jpeg`, `image_webp`, `sx_effects`), no `SkParagraph`, `SkSVG`, `SkShaper`, and `strings` finds no `icudt`; the code calls `skia_safe` only for paint, path, filter, text, surface and image (`libs/raster`), so the linker already drops what the features add. **NOT VERIFIED by a build:** install `ninja` and build Skia from source with those features (long); the expected result is 0 B.

**Tests.**
- Size ratchet (row T4d of `xtask/budgets/resource.toml`): lowered by `resource --scenario size --update-ratchet` from 49.885 to **49.39 MB** (`ratchet-update.txt`). `--check --scope ci` on the new binary: `ok    T4d: 49.39 MB`; on the old one: `FAIL  T4d: 49.95 MB is above the ratchet 49.39 MB + 0.1 MB`, exit 1 (`ratchet-check-*.txt`).
- **Break-it** (card): the ratchet set 3 MB lower (46.39) against the new binary → `FAIL  T4d: 49.39 MB is above the ratchet 46.39 MB + 0.1 MB`, `a hard gate or a ratchet is broken`, exit 1 (`breakit-ratchet.txt`).
- Release `size` (T4): HEAD 49,950,256 B / gzip 21,829,448 / xz 14,573,828 → **49,389,904 / 21,596,091 / 14,464,616** (`size-A.txt`, `size-B.txt`). Gates unchanged (D-05): T4a 38 MB (49.39: **not met**), gzip 17 (21.60: not met), xz 11 (14.46: not met).
- **Suites on the new binary** (the `e2e` profile inherits the package settings, its log compiles russh, naga, zip, … again): `app_lifecycle` 54 passed, **1 failed**, `pipeline_flows` 8 passed, 1 ignored (`e2e-app_lifecycle-pipeline_flows.txt`). The failure is `main_window_opens_at_the_saved_size_and_position`: `saved position: the window is at (80, 140), expected (120, 140)`. It is not this change: the same line is in `logs/P7-06-attempt2-five-suites.txt` and `P7-06-ci-1.txt` (HEAD of that day, one display), the row of `E2E-REPORT.md` already says "fails on a 1080 px wide display … x 120 becomes 80", and `preflight` prints `displays=1` now (the 2560×1440 display of F7-01 is gone again).
- **`--visual`**: 8 of 12 cases fail on the new build (`s_cap_01` 6.78 %, `s_ed_03` 0.25, `s_ed_04` 0.22, `s_ed_07a` 0.36, `s_ed_08` 0.81, `s_fx_01` / `s_pin_02` / `s_view_01` 100 % of pixels), and they passed on 2026-12-22 with two displays. **The baseline (HEAD, the change stashed, same machine state) fails the same 8 with the same percentages** (`e2e-visual-baseline.txt` against `e2e-visual.txt`: identical lines), so the change leaves the pixels as they were; the failures come from the one-display state. `E2E-REPORT.md` carries the latest results (8 rows pass → fail).
- **`cargo xtask budget`** (imaging benches): red before and after, on a loaded machine: 46 benches over the accepted value before, 14 after (`budget-before.txt`, `budget-after.txt`); the 5 benches that are over in both have a median ratio after/before of 0.99 (0.68 … 1.04). The change touches no imaging package, so none is expected to move, but the **5 % rule is NOT VERIFIED** at this noise.

**Not run / NOT VERIFIED:** `cargo xtask ci` (P7-06 is blocked on the one-display machine; every card judges per suite); the speed of a QR scan with rxing at `opt-level = "s"` (no bench exists for it, `libs/tools-data/src/qr.rs`); the imaging 5 % rule on a quiet machine (`cargo xtask budget` after reconnecting the display and with the load at D-03); (d) above; the visual suites on two displays (`cargo xtask e2e --visual` after `preflight` shows `displays=2`). The scratch target dirs were deleted.

**Verdict: PARTIAL** — one variant kept (−0.56 MB, 1.1 %), the card's expected −3…−6 MB is not reached; T4a is 49.39 MB against 38. The big item that K7-05 cannot touch is the 9.0 MB emoji table (K7-06).

## K7-06 · Emoji table stored compressed (D-04) (2026-12-23) — DONE, with three open points

**Criteria (card):** `emoji-noto.tsv` (8,994,611 B, `include_str!`) deflated at build time and inflated on first use; same data; first open ≤ +20 ms; tests `the_decoded_table_equals_the_source` and `nothing_is_decoded_at_start`, red first; break-it: decode at start → test 2 red; real run `size` and the emoji picker in the e2e app; expected −6…−7 MB stripped; fallback: first open > +20 ms → decode on a worker at first editor open.

**What I built.** `features/domain/editor/build.rs` deflates the file with `miniz_oxide` (level 9: 2,188,980 B in the scratch measurement, 2,205,387 at level 6) into `OUT_DIR`, with the size of the text as four bytes in front. `src/emoji.rs`: `PICTURES_DEFLATED` (`include_bytes!`), `static PICTURES: OnceLock<String>`, `pictures()` inflates once into a buffer of the final size (`DecompressorOxide`, no doubling), `pub fn pictures_loaded()`; `emoji_svg` and its index read `pictures()`. `miniz_oxide` is the workspace's own entry (already a dependency of `sx-codecs`); it is now also a dependency and a build-dependency of this crate (`Cargo.lock` gains the edge, no new crate).

**Tests.**
- `tests/emoji_lazy.rs::nothing_is_decoded_at_start`: red first, a compile error (`unresolved import sx_feature_editor::emoji::pictures_loaded`, `logs/K7-06/red-emoji.txt`); green after. **Deviation from the card:** the test is a file of its own, because every test of a file shares one process and the equality test asks for pictures, so "nothing decoded yet" could not hold in the same file.
- `tests/emoji.rs::the_decoded_table_equals_the_source`: every row of the source file comes back from `emoji_svg` as the same text (1,595 rows) and an unknown sequence has none. It is green on the old code too (`green-before-emoji.txt`: the behaviour is meant not to change), so it cannot be red first; its red is the break-it below.
- **Break-it 1** (card): `catalog()` also inflates the pictures → `the catalog inflated the pictures`, `nothing_is_decoded_at_start ... FAILED` (`breakit-eager.txt`). **Break-it 2:** the build deflates the file without its last 5,000 bytes → `the picture of 1f3f3 fe0f 200d 26a7 fe0f` differs, `the_decoded_table_equals_the_source ... FAILED` (`breakit-truncated.txt`). Both files restored byte for byte (`cmp`).
- Sweep: `cargo test -p sx-feature-editor` 31 result lines ok, 196 passed, 0 failed (`unit-editor.txt`); fmt, `clippy -D warnings` (with the `ui` feature), `xtask comments`, layers, boundaries, duplicates, contracts, resource-rules ok.

**Size** (`resource --scenario size`, `size-after.txt`): stripped binary 49,389,904 → **42,537,424 B (−6,852,480 B, −6.85 MB)**, inside the card's −6…−7 MB. gzip −9 21,596,091 → 21,545,771 (−0.05 MB), **xz −9e 14,464,616 → 14,855,864 (+0.39 MB, worse)**: xz had already packed the text better than deflate does, and a deflated blob does not compress again. Gates unchanged (D-05): T4a 38 MB (**42.54: not met**), gzip 17 (21.55: not met), xz 11 (14.86: not met). The ratchet T4d is lowered to 42.538 MB (`ratchet-update.txt`, `ratchet-check.txt`: `ok T4d`).

**First use.** Scratch test (deleted), release build, `emoji_svg("1f600")` as the first call of a process, load average 5–11: simple `decompress_to_vec` **20.0–21.2 ms** (median 20.8), +19.4 MB resident (the buffer doubles: 1+2+4+8+16 MB); exact-size buffer (the code kept) **19.3–21.2 ms** (median 19.9; 4 of 6 runs ≤ 20), **+11.06 MB** resident (`first-use-cost-release*.txt`). The second call costs 0.0005 ms. So the card's "≤ +20 ms" is met on the median and not on every run, on a loaded machine. The fallback (a worker at first editor open) is not applied: it would put the 11 MB into every editor session, also those that never open the picker.

**Real app.** (a) The editor e2e suites on the new build: `editor_window`, `editor_pickers`, `editor_start_and_dialogs`, `cov_e_editor_panels`, `visual_editor`: 5 suites, 44 results, all ok (`e2e-editor.txt`), among them the emoji cases (`the_emoji_tool_picks_a_glyph_from_the_catalog…`, `lists_every_emoji_narrows_by_group…`) and the pixel baseline `s_ed_05_insert_image_s_ed_06_emoji_picker ... ok`, so the pictures that the deflated table gives are the ones the baseline holds. With two displays again (`preflight` `displays=2`) the 7 visual rows that failed in K7-05 on one display are `pass` again in `E2E-REPORT.md`. (b) Nothing at start: `idle-real` interleaved A B A B, `--runs 1` each (three rounds planned; I stopped the script during round 3, so two rounds ran): footprint at +30 s A (before) 39 and 39 MB, B (after) 36 and 41 MB (`ab-idle.log`; load average 4.4–5.6 with Finder at 47–55 % CPU, i.e. not a quiet machine): no difference separable from the 5 MB spread between runs, and a table inflated at start would add 11 MB to B. Two runs a side prove no equality; the direct proof that start does not inflate is `nothing_is_decoded_at_start` (the catalog, the groups and the search leave `pictures_loaded()` false). (c) First use in the e2e app (scratch test, deleted; `footprint-after-picker.txt`): phys footprint 61.5 MB with the editor open, **73.5 MB with the picker open**, 74.3 after 5 s, 78.7 after 45 s (an e2e build with a whole session, so the rise is not all the table).

**Open points.**
1. **T1c exposure.** Before, the table was static data of the binary (clean mapped pages: not in the footprint). Now the first use of the picker leaves about **11 MB of heap for the rest of the process** (`OnceLock<String>`, as the card specified). A session that opens the picker ends at S0 + 11 MB against the T1c rule S0 + 3 MB. The soak session of `soak-real` does not open it, so the gate is not touched, but a user who does gets the cost. A cure that frees the table when the picker closes needs the pictures to be owned (`Arc<str>`) instead of `&'static str` in `EmojiCellView`: not in the card, not done.
2. The first-use cost sits at the 20 ms limit (above); a quiet-machine run is NOT VERIFIED.
3. xz of the binary is 0.39 MB worse (above); the T4b rows were failing already.

**NOT VERIFIED:** the first-use time on a quiet machine and on the `-O` of a Retina laptop (`cargo test --release -p sx-feature-editor` with a timer around the first `emoji_svg`); the footprint of the same session on the old code (needs the pre-change e2e build); Windows/Linux (same code, other inflate speed).

**Verdict: DONE** — size, tests, break-its and the editor suites meet the card; the three open points above are costs it does not rule on.

## Phase A result — SHORT PASS (2026-12-23)

**Scope decision (owner, in the session):** "not take long time testing at the moment like idle testing, just verify within 5 minutes, continue for other, we can re-verify all after all". So this checkpoint is the short half of §11.3 on the K7-06 release binary (built from the sources of `79a1caf7`; the commit adds only tests, docs, the ratchet and the report rows after that build): `size`, `start-silent` ×10, `start-window` ×10, `wake-main` ×10, `hotkey-real` ×10 (all 2 displays, `preflight displays=2`), the check of the saved results, and one 30 s tray reading. **Not run, on purpose:** `idle-window`, `idle-real`, `soak-real`, `peak-real`, `e2e idle_frames`, `e2e --quiet idle_release`: they are the long ones and move to **C7-01 (the final measurement)**, which must run the whole §11.3 set. Script `evidence/PhaseA-run-script.sh` (I stopped it by pid after `wake-main`; `hotkey-real` was then run by hand with the same flags); results and logs in `logs/PhaseA/`. The machine was **loaded** every time (Finder 52–66 %, WindowServer ~30 %, `gitext` ~40 % of one core: the `load` block of each result), so every latency below is a "loaded" number and no gate is claimed from it.

| Gap | Was (rev6) | Now (short pass, loaded) | Verdict |
|---|---|---|---|
| G-08 start → tray (T3a) | 227.7 ms | median **244.2**, min 211.1, p95 317.2 | NOT MET, not better (K7-04 kept nothing; K7-05 neutral); loaded |
| G-09 start → window worst (T3b) | max 327.5 | median 266.2, max **347.6** | NOT MET (goal ≤ 300 max), loaded |
| G-10 hotkey → overlay (T3e) | 397.6 / 389.5 ms (P-05, 2 displays) | median **91.3**, min 83.6, max 209.8 (10 presses) | gate ≤ 150 ms met on the median by the T3e definition of the harness (`ok T3e`); 1 press in 10 above 150; the P-05 figure was measured another way, so the drop is not a like-for-like claim |
| G-11 pressed → received | 101.4 ms | 0.3–0.6 ms | MET |
| G-12 start CPU 5 s (T3f) | 0.33 s | median **0.40**, min 0.33, p95 0.45 | NOT MET (≤ 0.30 s), loaded |
| G-13 stripped binary (T4a) | 49.93 MB | **42.54** (K7-05 −0.56, K7-06 −6.85) | NOT MET (≤ 38; 4.54 MB left; goal 30) |
| G-14 gzip / xz (T4b) | 21.82 / 14.58 | **21.55 / 14.86** | NOT MET (≤ 17 / ≤ 11); xz went up with K7-06 |
| G-15 wake from Linger (T3c) | n/a | median **27.6 ms**, max 42.0 (`wake-main` ×10) | MET (≤ 100 ms) |
| T4d size ratchet | 49.39 | 42.54 | ok |
| G-01, G-02, G-03, G-04, G-06, G-07, G-16 | see gap table | **not re-measured** | NOT VERIFIED here → C7-01 (idle/soak/peak/idle_frames/idle_release) |
| G-05, G-18, G-19 | no instrument / results lost / whole MB | not re-run; the instruments came with P7-05 / P7-02 / P7-03 (each card's own evidence) | closed by those cards, not re-checked here |

**Tray footprint, one reading only:** `-silent`, seeded save-only config, 30 s after start: `phys_footprint_bytes=44467112` (42.4 MiB), CPU 0:00.34. One sample on a loaded machine is not a T1a result; the interleaved `idle-real` A/B of K7-06 on this binary read 36 and 41 MB at +30 s, so this reading is inside the same ±5 MB spread. It is **not** a pass or a fail of T1a (≤ 41.94 MB hard gate): NOT VERIFIED until the 3-run `idle-real` of C7-01.

**Clipboard:** the listing before and after `hotkey-real` is identical (`CLIPBOARD identical`); no capture picture is kept (`find $HOME/sharex-v7-runs -name '*.jpg' -o -name '*.png'` = 0). No process of the app is left (`pgrep` = 0).

**Phase B starts (D-06) whatever the numbers.** What the short pass says for Phase B: T3a/T3b/T3f and the binary size are the gaps that Phase A did not close; the plan's K7-07 → K7-09 (no root window, no eframe) and the size cards after them own those.

## K7-07 · ShellCore and AppCore (2026-12-23) — PARTIAL

**Criteria (card):** `sx-shell-core` owns every non-drawing part of Shell and DesktopApp, the UI only executes `UiRequest`s. Steps: 1 job pump, intents, toast/dialog models and idle clock into ShellCore · 2 `UiRequest` (`WantWindow`, `CloseWindow`, `ShowOverlay`, `HideOverlay`, `Quit`) / `UiEvent` (`WindowClosed`, `FrameShown`, `UiDown`) · 3 kernel work of `DesktopApp::logic` into AppCore · 4 Context uses into AppUi, bounds saved in core. Tests `core.rs::a_job_runs_to_completion_with_no_ui`, `::wanting_a_window_emits_one_request_and_closing_it_starts_the_idle_clock`, `wiring_core.rs::a_tray_pick_with_no_ui_emits_one_want_window` (red first), existing shell tests unedited; break-it: egui in the core → layers red; verify `cargo tree -p sx-shell-core -e normal | grep -c egui` = 0, window suites, `--visual`. Fallback: a step with a parity break not closed → revert that step, PARTIAL.

**Step 1 was already done** by the v6 B2 split (`bd4c7eef`: `ShellCore` holds the job pump, intents, toast/dialog/progress models and the idle clock). Its two named tests exist and pass now (`logs/K7-07/` `cargo test -p sx-shell-core --test core`: 3 passed). Nothing was changed for step 1.

**Step 2 (done).** `UiRequest` gains `ShowOverlay` and `HideOverlay` (`crates/shell-core/src/lib.rs`); `UiEvent` already had the three listed variants. The shell's parked-window mapping ignores the two new ones (`get_visibility`).

**Step 3 (partly done): `AppCore`** in `crates/shell-core/src/app_core.rs` (the D-17 first choice: `layers` and `boundaries` accept it in `sx-shell-core`; it depends on `sx-menu-model`, a pure L1 library, and nothing else new). It owns, with a `Clock`: `ShowIntent` (moved from `apps/desktop`, re-exported under the old name), the tray click state machine and the double-click timer (`click`, `click_wait`), the close button plan with the first-close hint wait (`close_requested`, `hint_wait`), the silent start (`silent_start`), and the overlay wish (`take_requests(overlay_wanted)` emits `ShowOverlay`/`HideOverlay` once per change). What it decides comes out as `WantWindow(Main)`, `CloseWindow(Main)`, `ShowOverlay`, `HideOverlay` or a step (`Job`, `Wait`, `Hint`). `DesktopApp` now holds an `AppCore` instead of `show`, `clicks`, `click_started`, `hide_after_hint`, `hide_after_first_frame`, and executes the requests in `run_requests`; the overlay windows are drawn only while the core wants them and once more after (`overlay_shown`, `overlay_closing`; `OverlayHub::is_wanted` is a cheap check that clones nothing). **Not moved (still in `DesktopApp::logic`):** the launch queue and command lines, the effect-import, upload-dialog, error-reporter and e2e-prompt pumps, the frame hooks, the shell jobs, the capture requests (`bridge.apply(ctx)`), the tray menu rebuild and icon state, the copy forwarding, and the routing of a chosen menu row to intents (`menu_intents_with` is in the main-window feature). They use `Shell` (the egui half) or feature UI crates; moving them needs the `AppUi` half of step 4 first.

**Step 4 (small part done).** `remember_main_bounds` and `follow_settings` no longer take a `Context`: the frame reads the window rectangle (`main_window_bounds`) and the OS theme once in `logic` and passes the values in; the bounds decision (R-07) is headless (`remember_main_bounds(Option<Bounds>) -> Option<Duration>`). The close, hint, click-wait, tray-pick and silent-start decisions are the core's. **Not done:** there is no `AppUi` type; `app.rs` still has 14 `ctx: &Context` functions (13 before; 5 of the new ones are the executors `run_requests`, `show_main_window`, `hide_main_window`, `give_tray_hint`, `hide_window_silently`) and `ctx.` appears 14 times before and after. The `BoundsWatcher` stays in `apps/desktop/src/main_bounds.rs` (it has no egui in it; moving it to the core changes nothing a test can see). So **"bounds saved in core" and "Context uses into AppUi" are NOT done**; the card's `AppUi` split is what K7-08 (own frame loop) needs and will force.

**Tests.** `crates/shell-core/tests/app_core.rs` (5): `asking_for_the_main_window_twice_emits_one_want_window`, `a_left_click_waits_out_the_double_click_interval_and_a_second_click_replaces_it`, `the_first_close_gives_the_hint_and_hides_when_its_window_is_open`, `a_silent_start_hides_after_the_second_frame_once`, `the_overlay_is_asked_for_once_per_change`; `apps/desktop/tests/wiring_core.rs` (2): `a_tray_pick_with_no_ui_emits_one_want_window` (a double click on the tray icon through the real `DesktopApp`, its pick queue and the core: one `WantWindow(Main)`, then none), `a_single_tray_click_asks_the_ui_to_look_again_when_the_double_click_interval_ends`. **Red first:** the core tests were run before any implementation and failed to compile (`unresolved import sx_shell_core::app_core`, `no variant ShowOverlay`; `logs/K7-07/red-core.txt`). **Deviation:** `wiring_core.rs` was written after the code, so its red is shown as break-it 2 only, not as a compile error first.
- **Break-it 1** (card): `eframe` added to `sx-shell-core/Cargo.toml` → **`cargo xtask layers` stays `ok`**; `cargo xtask boundaries` fails with `4 violation(s)` (`sx-shell-core: reaches UI/window crate eframe / winit / wgpu / egui`, `breakit-boundaries.txt`). The card names `layers`; the gate that enforces the headless rule is `boundaries`. Restored; both ok again; `cargo tree -p sx-shell-core -e normal | grep -c egui` = **0**.
- **Break-it 2:** the main window's own job ignored in `AppCore::job` → `a_left_click_waits_out…` FAILED and `a_tray_pick_with_no_ui_emits_one_want_window` FAILED (`left: []`, `right: [WantWindow(Main)]`, `breakit-open.txt`). Restored (`cmp`).
- Sweep: fmt, clippy `-D warnings` (with the e2e feature), `xtask comments` ok; `sx-shell-core` + `sx-shell` + `sx-feature-capture` tests 27 result lines, 291 passed, 0 failed; desktop lib + `window_state`, `wiring_core`, `app_shell_jobs`, `silent_run_setting`: 54 passed, 0 failed (`app_shell_jobs` unedited).

**Window parity.** Plan: 14 window suites per step. Run, on the e2e build of the code after steps 2 and 3: `app_lifecycle` 55 passed, `capture_hotkey` 1, `capture_overlay` 31 (2 ignored), `main_window` 5, `overlay_crash_recovery` 0 (no test of its own runs), `shell_main_window` 12, `shell_tray_menu` 18, `ui_lifecycle` 2 (1 ignored): 8 suites, 127 results, exit 0 (`e2e-parity.txt`); `app_lifecycle` passes the case that failed on one display (`displays=2` again). After the last change (bounds and theme out of `Context`) six of them were run again on a fresh e2e build: `app_lifecycle` 55, `capture_hotkey` 1, `capture_overlay` 31 (2 ignored), `main_window` 5, `shell_main_window` 12, `shell_tray_menu` 18: **6 suites, 124 results, 0 failed, exit 0** (`e2e-parity-final.txt`). The E2E report rows of these suites were rewritten by `xtask e2e` with today's date. **NOT VERIFIED:** the other window suites of the 14 and `--visual` (moved to C7-01 by the owner's decision to keep per-card checks short).

**Real run** (release build `79a1caf7` + this change, 42,553,936 B, +16,512 B over K7-06; the harness uses an empty HOME per start): `start-silent` ×5 T3a median 217.2 ms (K7-06 short pass 244.2; loaded both, no claim), T3f 0.33 s; `wake-main` ×5 median **28.4 ms** (27.6 before); `hotkey-real` ×10 T3e median **88.2 ms**, min 80.3, max 97.2 (91.3 / 209.8 before: the overlay path now runs through `ShowOverlay`, no slower); clipboard identical before and after; no process left; no picture kept. `winlist` of the old (K7-06) and new binary in tray state and after a wake (second launch): **identical** (`total=4`, the same windows, two runs each, `winlist-wake.txt`). T4a 42.55 MB (gate 38: not met, as before), T4d ok (ratchet 42.538 + 0.1 tolerance). RR-7 (`axclose`) not run.

**Mistake of mine, recorded:** my first manual comparison started the new binary with the real HOME; a new release binary then waits on a Keychain dialog (memory note `v6-keychain-prompt-new-release-builds`), showed a single window and no wake, and looked like a regression until the same comparison with an empty HOME was identical. That run left a macOS `SecurityAgent` process (a Keychain dialog) that I do not own and did not touch; if it is still on screen the owner has to dismiss it.

**Verdict: PARTIAL.** Step 1 was already done, step 2 is done, step 3 moves the window, tray click, close, hint, silent start and overlay policy and leaves the rest of `DesktopApp::logic` in place, step 4 is only the bounds/theme decisions; no `AppUi`. Left, for the card to be DONE: the pumps and capture requests above, the `AppUi` split, `BoundsWatcher` into the core. Next card K7-08 needs the `AppUi` split.

## K7-08 · Own frame loop `crates/ui-host` (2026-12-23) — PARTIAL (loop at parity on 9 rungs; full suite, visual and timing not verified)

**Criteria (card):** winit + egui-winit + egui-wgpu loop behind `--features host-own`, at parity with eframe. Steps a (loop and one window, `ControlFlow::Wait`/`WaitUntil`, the `eframe::` behaviour checklist), b (viewports, commands, viewport info, transparent/borderless/always-on-top), c (IME, drag and drop, clipboard, accesskit, cursor, scale factor, `Occluded`), d (activation policy, Dock, launch without activation, reopen/open-file; `xtask e2e --host own`). Tests `crates/ui-host/tests/plan.rs` (`plan_wake` table, `a_second_window_does_not_redraw_the_first`), the ladder on `--host own` (`app_lifecycle`, `shell_main_window`, `settings_window`, `editor_window`, `capture_overlay`, `capture_hotkey`, `shell_toast`, `recording_bar`, `scrolling`, then full). Break-it: ignore `RedrawRequested` for window 2. Real run: release `--features host-own`, RR-2…RR-7, `winlist` matches eframe. Verify: `cargo test -p sx-ui-host`, ladder, `cargo xtask e2e --visual --host own`. Fallback D-15.

**How it was built, said plainly: the loop is a copy of eframe's, not a rewrite.** `vendor/ui-host-native` is `vendor/eframe` (eframe 0.37.0 plus the F7-01 patch) renamed `sx-ui-host-native` (library `sx_ui_host_native`), with one code change: its table of repaint times is the new `plan::Plan` (below). Reasons: parity by construction (the B0 spike had a 315-line loop for one window; eframe's native path is 3,300 lines of viewport, command, IME, accesskit and macOS handling that the ladder would have had to rediscover case by case), and K7-09 needs a loop this repository can change (a window, a surface and a GPU device that go away and come back). It lives under `vendor/`, so the comment gate and workspace lints do not apply to the copied code (same rule as `vendor/eframe`); `vendor/ui-host-native/README.md` and `CHANGES.md` say what it is and what changed. `crates/ui-host` is ours: it re-exports the loop as `native` (same names as eframe: `App`, `Frame`, `NativeOptions`, `run_native`, `egui_wgpu`) and the plan as `plan`, and sits at L4 in `xtask/layers.toml` (with the matching two-line edit in `docs/architect.md`). `apps/desktop` has the feature `host-own = ["dep:sx-ui-host"]`; `pub use eframe as ui_host` / `pub use sx_ui_host::native as ui_host` is the only switch (`gpu_options`, `NativeOptions`, `run_native`, `impl App for DesktopApp`, `launch_without_activation`). eframe stays the default and stays a dependency (the shell and the tests use `eframe::egui`); removing it is I7-03.

**The `eframe::` checklist (step a, by grep over `apps crates features libs`):** the app uses `eframe::run_native` (1 place, `apps/desktop/src/lib.rs`), `NativeOptions { viewport, centered, wgpu_options, event_loop_builder }` (2), `App::{logic, ui}` and `Frame` (unused argument) on `DesktopApp` (1), and `egui_wgpu::{WgpuConfiguration, SurfaceConfig}` (2); everything else under `eframe::` is `eframe::egui` types, which are the same crate in both hosts. Steps b to d are the copied code; each is covered by a case of the ladder below, not by a new test.

**Tests, red first.** `crates/ui-host/tests/plan.rs` (3 tests: `plan_wake_table`, `a_second_window_does_not_redraw_the_first`, `a_window_keeps_its_earliest_request`) was run before the code and failed to compile (`unresolved imports sx_ui_host::plan::Plan, Wake`; `red-plan.txt`), then passed (`green-plan.txt`). `xtask/src/e2e.rs::the_host_flag_picks_the_frame_loop` (`--host own` → `host_own`, features `e2e,host-own`; `--host eframe` default; an unknown or missing name is an error) was red first (`no field host_own`, `red-host-flag.txt`), then green. **The plan drives the loop:** `run.rs` keeps its repaint times in `Plan<WindowId>` (`request`, `take_due`, `pull_earlier`, `next`), so the table that the unit tests cover is the table the loop runs on. **Break-its:** (1) `take_due` keeps a handed-out window → `a_second_window_does_not_redraw_the_first` FAILED (`left: Poll`, `breakit-plan-due.txt`); (2) a later request replaces the earlier one → `a_window_keeps_its_earliest_request` FAILED (`breakit-plan-earliest.txt`); both restored (`cmp`), 3 passed. **Not run:** the card's loop-level break-it (ignore `RedrawRequested` for window 2 in `run.rs`, expect `shell_toast`/`settings_window` red): a rebuild and ladder cost 25 minutes on this machine's load; NOT VERIFIED, the two plan-level break-its stand in for it and are labelled so.

**The ladder on `--host own`** (`xtask e2e --host own`; builds `--features e2e,host-own`; the E2E report is not rewritten by a run on the other host, its host column is card C7-02): first run on the copy before the plan wiring: `app_lifecycle` 53 passed, **2 failed**, `shell_main_window` 12; `settings_window` 9, `editor_window` 3, `capture_overlay` 31 (2 ignored), `capture_hotkey` 1, `shell_toast` 3, `recording_bar` 10, `scrolling` 6 (`ladder-1.txt`, `ladder-2.txt`). The two failures: `a_hotkey_with_the_main_window_hidden_reaches_the_kernel_within_10_ms` (11.1 ms against a 10 ms limit) and `main_window_resize_is_written_once_at_the_end…` (2 writes instead of 1). I did not assume they were load: re-run three times (`rerun-2-failing.txt`): resize passed 3 of 3; the hotkey case passed 2 of 3 and failed once at 81.9 ms with `tray_ready` at 6,175 ms while the load average was 137 to 237 (other projects' builds on this machine). After the plan was wired into the loop: `app_lifecycle` **55 passed, 0 failed** (both cases pass), `capture_overlay` 31, `settings_window` 9, `shell_main_window` 12, `shell_toast` 3: 112 results, exit 0 (`ladder-3-wired.txt`). So 9 of the 9 named rungs are green on the final code (`editor_window`, `capture_hotkey`, `recording_bar`, `scrolling` were last run on the copy before the plan wiring, which changed only the repaint table). **NOT VERIFIED:** `cargo xtask e2e --visual --host own` (the "no baseline changed" check), and "then full" (the other suites on `--host own`); commands in the list at the end.

**Real run.** Release `--features host-own` (5m31s): stripped binary **42,553,936 B**, the same byte count as the eframe build of K7-07 (the files differ, `cmp`; the code is a copy). `winlist` of the eframe binary and the host-own binary in tray state and after a second launch (empty HOME, two runs each): **identical** (`total=9`, the same two windows after the wake, `winlist-host.txt`); clipboard identical before and after; no process left; no picture kept. **Timing is NOT VERIFIED:** the interleaved A B A B (`evidence/K7-08-ab.sh`, `ab-hotkey-t3e.txt`) ran at a load average of 38 to 161 and the display count fell to 1 during it (the harness labels the hotkey figure `T3e_1display`): start-silent T3a medians A 646.5 / 312.2 ms, B 262.5 / 436.9 ms; wake-main A 50.7 / 44.8, B 67.1 / 45.4; hotkey T3e_1display medians about 64 / 133 (A) and 115 / 145 (B). The spread inside each side is larger than any difference between the sides: nothing can be said about speed. RR-7 (`axclose`) not run.

**Open points.** (1) The copy is not "own code" in the sense of the card's wording; what makes it ours is that it is in this repository and can be changed (K7-09). (2) Both hosts are compiled when `host-own` is on (eframe is still linked for its `egui` re-export), so the feature build is not smaller; the byte count equals the eframe build only because the loop code is identical. (3) D-15 is not triggered: no parity difference is left on the rungs run. (4) `vendor/eframe` stays (default host) and its F7-01 patch is carried in the copy too; both go with I7-03.

**Verdict: PARTIAL.** Steps a to d are in the copied loop and the ladder of 9 rungs is green on it; the card's other checks (the full suite, `--visual --host own`, the loop-level break-it, timing on a quiet machine, RR-7) are NOT VERIFIED.

## K7-09 · Lifecycle Down/Warming/Up/Linger, teardown, `ui.state` (2026-12-23) — PARTIAL (the stack goes down and comes back; the footprint after Down does not return to S0 + 6 MB; pre-warm not done)

**Criteria (card):** with no window wanted, GPU, context and fonts leave the process (step 3), and `ui.state` says where the stack is (step 1); a pure `step(state, event, now)` (step 2); pre-warm on hotkey and second launch (step 4). Tests: lifecycle table, `crates/control/tests/ui_state.rs`, e2e `ui_lifecycle` (5 cases), break-its, release run (T1a, wake, footprint ≤ S0 + 6 MB after Down).

**What was built.**
- Step 1: `ui.state` answers `down|warming|up|linger` in every state; every other `ui.*` method answers `ui_down` while the state is Down (`crates/control/src/ui_state.rs`, `router.rs`; `docs/control-protocol.md`). `app.settle` treats a Down UI as idle. The e2e control server holds no clone of the egui context any more (it holds the shell's waker; the bridge keeps the newest context and lets it go in `UiBridge::release`). The card's "before-frame / after-frame / viewport naming" hooks were **not added**: the existing plugin hooks of the bridge were enough for every case.
- Step 2: `vendor/ui-host-native/src/lifecycle.rs` (`step`, `step_with`, `wake_at`), 5 table tests in `crates/ui-host/tests/lifecycle.rs`.
- Step 3: in `wgpu_integration.rs`, `tear_down` saves the root window's place, clears the viewports, calls `Painter::destroy`, lets the app release (`Shell::release_ui`: window pictures, wakers aimed at the loop), then drops the running part (painter with surfaces, Device, Queue, Adapter, Instance, and the egui context with its fonts, thumbnails and textures) and keeps a **bare** context plus a window-less integration so that the app's logic still runs while Down; `bring_up` builds a new context, window and GPU. `Painter::destroy` of egui-wgpu 0.37 is a no-op, the drop is what frees. "Never while wanted": `DesktopApp::windows_wanted()` (main shown, another window open or asked for, overlay up). "Never while dirty": the machine takes `held` (tested), but **`ui_held` has no dirty probe in the app** (an open editor window counts as wanted, so it is never torn down; an editor with unsaved work that was closed has nothing to keep).
- Step 4 (pre-warm hints from the hotkey and the second launch): **not done.** The pure machine has the `PrewarmHint` row and its test; no sink sends it. Reason, measured below: T3c and T3e are met without it.
- `xtask e2e --host own` sets `SHAREX_E2E_UI=always` for every suite but `ui_lifecycle` (test `only_the_lifecycle_suite_lets_the_ui_stack_go_down`, red first: `red-ui-stack-mode.txt`), so all other suites keep their windows.

**Tests, red first and break-it** (logs in `logs/K7-09/`).
| test | red | green | break-it |
|---|---|---|---|
| `crates/control/tests/ui_state.rs` (3) | `red-ui-state.txt` (no `with_ui_state`) | 3 passed | Down gate replaced by `false` → `ui.inspect in down answered Err("no tree yet for `main`")` (`breakit-ui-down.txt`) |
| `crates/ui-host/tests/lifecycle.rs` (5) | `red-lifecycle.txt` | 5 passed | `held` check disabled → `the_rows_of_the_card` FAILED "Linger + Tick at the end with unsaved work stays and extends" (`breakit-held.txt`) |
| `crates/shell-core/tests/release_all.rs` (1) | `red-release-all.txt` | 1 passed | – |
| `crates/ui-kit/tests/waker.rs` (1 added to the 5 that existed) | – (the code existed) | 6 passed | `retarget` made a no-op → `a_retargeted_waker_reaches_only_its_new_target` FAILED (`breakit-waker.txt`) |
| e2e `a_tray_only_app_holds_no_ui_object`, `open_then_close_ends_in_down_after_the_linger` (+ gauge `live_contexts`) | – | green | one clone of the old context leaked in `tear_down` → "1 egui context(s) are alive while the UI stack is Down" and "2 egui contexts are alive while the stack is Up, wanted 1" (`breakit-context.txt`), restored with `cmp`, green again (`green-context-after-breakit.txt`) |
The card's break-it "skip `Painter::destroy`" cannot go red: the function is empty in egui-wgpu 0.37. The break-it "skip the dirty check" exists only at the machine level (`held`), because the app has no dirty probe (see above).

**e2e on the own host** (`cargo xtask e2e --host own --suite ui_lifecycle`, `ui-lifecycle-final2.txt`): `a_capture_finishes_while_the_ui_is_down` ok (file saved, history row, toast request counted, state back to Down), `a_tray_only_app_holds_no_ui_object` ok, `open_then_close_ends_in_down_after_the_linger` ok (`up, linger, down`), `reopening_in_linger_costs_no_gpu_creation` ok (`gpu_surface_created` 1 and unchanged), the two K7-03 cases ok: **6 passed, 0 failed, 1 ignored**. The ignored one is the card's footprint case:

**FAIL — `the_footprint_after_down_returns_near_the_start` (kept `#[ignore]` as a known FAIL, limit 6 MiB unchanged; run with `-- --ignored`).**
- e2e profile: `footprint MiB: S0 24.0, Up 38.0, 30 s after Down 34.0` (`footprint-green.txt`, +10).
- Release `--features host-own`, empty HOME, two cycles (`evidence/K7-09-real-run.sh`, `real-run-1.txt`): S0 `phys_footprint_bytes=25756584`; after the close and 70 s `40797120` and `41370560` (+15.0 and +15.6 MB); `winlist` at S0 `total=0`, after Down `total=5 onscreen=0`.
- What was ruled out (`real-run-categories.txt`, `footprint-categories.txt`, `footprint-cycles.txt`): the GPU memory came back (`IOAccelerator (graphics)` 4 MB → 0.4 MB); the egui context is gone (`live_contexts` 1 → 0, break-it red when a clone is kept); there is no leak per cycle (34.0, 34.0, 33.0 MiB after three cycles). What stays: `Malloc Small` 16 MB → 24 MB, `Untagged` +1.3 MB, `CG Image` +1.0 MB, `CoreAnimation` +0.6 MB. K7-02 had already measured that `malloc_zone_pressure_relief` frees 0 B on this memory, so it was not tried again. Fallback rung 1 of the card (keep Instance and Device while Down) does not apply: it would add GPU memory, and the GPU memory is not what stays. → **D-15 for this criterion**: host-own stays behind its feature, I7-03 is skipped, the memory is recorded as the open point U7-03/D14 already names.
- Five windows (four 1080x30, one 500x500, ids created right after the main window; listing in `real-run-windows.txt`) are still owned by the process after Down. They are not windows of the shell (the main, toast and dialog windows are gone) and were not identified.

**Real run, release host-own** (binary 42,570,512 B, +16,576 B over K7-08; empty HOME; no process left; pictures left 0):
| measure | K7-08 (window kept hidden) | K7-09 | evidence |
|---|---|---|---|
| tray footprint at +12 s, 3 interleaved pairs | 40.73 / 40.72 / 40.49 MB, 11 windows | **26.23 / 26.20 / 25.94 MB, 0 windows** (−14.5 MB, goal < 30 met) | `tray-footprint.txt` |
| T3a start→tray, 3 + 3 runs (machine load 9–10) | 299, 247, 276, 238, 192, 223 ms | 205, 198, 207, 211, 229, 204 ms | `t1a-*.log` |
| CPU to +5 s (T3f) | 330–360 ms | 170–200 ms | same |
| wake from Down, second launch → first frame (T3c, 5 runs) | 38, 31, 24, 31, 32 ms | 110, 75, 76, 75, 80 ms (median 76, target ≤ 100) | `wake-N.log`, `wake-B.log` |
| hotkey → overlay from Down (T3e_1display, 5 runs) | 52, 45, 42, 49, 51 ms | 98, 83, 81, 84, 86 ms (median 84, target ≤ 150) | `hotkey-B.log`, `hotkey-N.log` |
| footprint 70 s after the first window closes | – | 40.8 and 41.4 MB (the K7-08 tray state is 40.6 MB: the end state equals the old start state) | `real-run-1.txt` |

**Regression sweep.** Own host with the stack kept up (`SHAREX_E2E_UI=always`): `app_lifecycle` 54 passed 1 failed, `capture_overlay` 31 (2 ignored), `settings_window` 9, `shell_main_window` 12, `shell_toast` 3 (`ladder-own.txt`). The one failure, `main_window_opens_at_the_saved_size_and_position` (window at x=80, expected 120), is a display state: the case saves a 1000-wide window at x=120 and the machine had only its 1080-wide display at that moment (`system_profiler`: one resolution); the same binary passes it 3 of 3 with the second display attached (`rerun-saved-position-2.txt`), and the K7-08 commit built in a clean worktree passes it too (`k708-saved-position.txt`). Not proven host-independent on one display. eframe host after the e2e control-server changes: `app_lifecycle` 55, `shell_toast` 3, `ui_lifecycle` 2, all green (`ladder-eframe.txt`; the E2E report was rewritten for the three `shell_toast` rows). Gates: `cargo xtask comments` ok (0 exceptions), `layers`, `boundaries`, `duplicates`, `contracts`, `resource-rules` ok, `cargo fmt --all --check` clean, clippy `-D warnings` clean on default, `host-own`, and `e2e,host-own --all-targets`; unit tests 506 passed in the touched crates, xtask 181 passed.

**Open points.** (1) The footprint criterion above. (2) The app starts a window and the GPU first and tears them down at its first lifecycle look (`start_down` is not built), so T3a did not gain from skipping them; the gain measured is what the tray state holds afterwards. (3) The four new cases run only on the own host, which does not rewrite `E2E-REPORT.md` until C7-02 adds the host column: they are not in the report yet. (4) Pre-warm (step 4) and the dirty probe (`ui_held`) are not built. (5) `Warming` can be seen on `ui.state` only until the first frame. (6) `cargo xtask ci`, `--visual --host own`, the rest of the 14-suite ladder on the own host and a quiet-machine timing were not run (machine load 4–10 during the runs).

**Verdict: PARTIAL.** Steps 1 to 3 work on the real app (tray footprint −14.5 MB, wake 76 ms, hotkey 84 ms, six e2e cases green, break-its red), step 4 is not built, and the card's footprint criterion fails (+15 MB after the first window against a limit of 6).

**K7-09 addendum (after the commit): what the retained memory is.** `heap -s` of the release binary at S0 and 70 s after the close (`heap-s0.txt`, `heap-down.txt`): live malloc blocks 68,278 nodes / 14.26 MB → 87,445 nodes / 18.15 MB (+3.9 MB live), while the physical footprint grew 12.5 MB, so about 4 MB is freed memory the allocator keeps and about 4 MB is live objects. Of the live growth, the classes the tool names are AppKit and CoreText objects the first window brings (`NSMenuBarItemView` +56, `CGDisplayList` +56, `CTRun` +56, `CTLine` +56, `MudaNSMenuItem` +77, `CFString` +2,997, CoreSVG renditions), 1.66 MB in total; the rest is unnamed blocks. These are the menu bar and text objects of an active regular app, not of the egui stack, which matches the 1080x30 windows (menu-bar sized) that stay. Hiding the app through System Events after Down changed nothing (`hide-experiment.txt`: 37,585,904 B before and after, 9 windows both times). Not tried: switching the app to the accessory activation policy while Down (the app sets no activation policy anywhere); it removes the Dock icon and the menu bar while no window is open, so it is a product decision for the owner, offered here as the one lever left for the footprint criterion.

## U7-01 · Main window family (2026-12-23) — PARTIAL: the main window content is built per Up and dropped at Down; the history windows stay eager

**Criteria (card):** the main and history windows are built per Up and released at Down; steps 1 factories, 2 bounds in core, 3 `on_release`; test `ui_lifecycle::a_window_content_is_built_once_per_up_and_dropped_at_down`; break-it "build eagerly → red"; real run `wake-main` ×10 and `idle-window` ×3; ladder `shell_main_window`, `history_windows` on `--host own`.

**Built.** `WindowRegistry::register_lazy(kind, factory)` and `observe_contents` (`crates/shell/src/windows.rs`): a `LazyContent` builds its content on the first draw or the first OS window made for it, drops it (after `on_release`) when the window is released (a minute after its close, or when the UI stack goes Down), and builds a new one at the next opening. `Main` is registered through it (`apps/desktop/src/app.rs`); the e2e counters `window_contents_built` and `window_contents_dropped`, registered since P2b and never bumped, now count it.

**Tests, red first.** `crates/shell/tests/lazy_content.rs` (2 tests) failed to compile first (`no method named register_lazy`, `red-lazy.txt`), then 2 passed. Break-it: the content built at registration → `a_window_content_is_built_once_per_up_and_dropped_at_down` FAILED "built at registration" (`breakit-eager.txt`), restored with `cmp`. e2e `a_window_content_is_built_once_per_up_and_dropped_at_down` (two openings from Down, built = dropped in each Down) passes on the own host.

**What did not work, and why (attempt 1, recorded).** Registering `History` and `ImageHistory` lazily too made `history_window` (9) and `history_image` (10) fail: "Timed out waiting for node s-hist-search" (`e2e-own.txt`). The History content answers `wants_open` from the store and remembers the request it already followed (`seen_seq`, `features/domain/history/src/ui/window.rs:273`); an unbuilt content has no wish, and a content built anew would follow an old request again and reopen a window the user closed. The wish has to live outside the content (ViewportShell wishes in `ShellCore`, the K7-07 remainder). Both history windows were put back to eager registration with a comment saying why; `register_lazy` documents the rule. The same holds for every content with a `wants_open` (settings, permissions, notifications, hash and OCR tool windows), which is why U7-02 cannot be done by this mechanism alone. Step 2 of the card (bounds in core) was not done for the same reason.

**Evidence after the revert** (`e2e-own-2.txt`, own host): `ui_lifecycle` 7 passed 1 ignored (the K7-09 footprint case), `shell_main_window` 12, `history_window` 9, `history_image` 10, all green; `cargo test -p sx-shell` 150 passed; comments, fmt, clippy `-D warnings` (default, `e2e,host-own`), layers, boundaries green.

**NOT VERIFIED.** The card's real runs (`wake-main` ×10 from Down and Linger, `idle-window` ×3: owner decision, long runs go to C7-01); the memory the main window content gives back at Down (not measured; the K7-09 retained memory is mostly AppKit objects, see K7-09).

**Verdict: PARTIAL.** Main is built per Up and dropped at Down with a red-first test, a break-it and an e2e case; the history windows, step 2 and the real runs are not done.

## U7-02 · Settings and tool windows on the own host (2026-12-23) — PARTIAL: parity measured under the real lifecycle, no per-window factories

**Criteria (card):** 0 idle frames and parity for the settings and tool windows on `--host own`; per window a factory, `on_release` and a repaint check; tests `idle_frames` and `layout_parity` on the own host; break-it "bare `request_repaint` → red"; real run RR-6 open each, `top` 60 s.

**Built.** `cargo xtask e2e --host own --lifecycle` runs every suite with the real lifecycle of the UI stack; without the flag every suite but `ui_lifecycle` runs with `SHAREX_E2E_UI=always` (K7-09). `--lifecycle` without `--host own` is an error. Test `the_lifecycle_flag_lets_every_suite_run_from_down` red first (`logs/U7-01/red-lifecycle-flag.txt`: "unknown argument --lifecycle"), then the xtask e2e tests: 13 passed.

**Evidence** (`logs/U7-02/lifecycle-run-1.txt`, own host, real lifecycle, 10 suites, 243 results, 0 failed): `layout_parity` 155, `capture_overlay` 31 (2 ignored), `shell_main_window` 12, `recording_bar` 10, `idle_frames` 9 (2 ignored), `settings_window` 9, `scrolling` 6, `editor_window` 3, `shell_toast` 3, `capture_hotkey` 1. These suites start with the main window shown, so the stack is Up while they run and goes Down only where a flow ends with no window wanted; the run shows no regression with the lifecycle on, not that every flow starts from Down.

**Not done, and why.** The per-window factories: the settings, permissions, notifications and tool windows (hash, OCR) answer `wants_open` from the store and keep the request they followed in their own content, exactly what stopped the history windows in U7-01 (`register_lazy` documents the rule); they need the wish moved into `ShellCore` first (K7-07 remainder). The break-it "bare `request_repaint`": the rule `no-bare-repaint` of `cargo xtask resource-rules` is enforced at 0 hits and was not broken again. The real run (RR-6 each window, `top` 60 s): owner decision, long runs go to C7-01.

**Verdict: PARTIAL.** The suites the card names are green on the own host with the lifecycle on (9 + 155 results); factories, the break-it and the real run are not done.

## U7-03 · Editor family (2026-12-23) — NOT STARTED as a card; nothing built, one fact recorded

**Criteria (card):** textures and Skia caches freed at close and at Down; `on_release` frees the textures, the teardown purges Skia; tests `ui_lifecycle::ten_cycles_with_a_4k_editor_open_each_time` and the `idle_release` editor case; break-it "keep textures → red"; real run 5 editor cycles on release.

**What I did.** No step of the card was run and no code was changed. What is already true: `EditorWindow::on_release` exists (`features/domain/editor/src/ui/window.rs:335`, plan v6 card L5) and `Shell::release_ui` calls it for every window the UI stack drops at Down (K7-09); `editor_window` is green with the real lifecycle (3 passed, U7-02 run). What K7-02 measured stays the finding: the Skia resource and font caches were 0 B at the editor's release and `malloc_zone_pressure_relief` freed 0 B in 9 of 9 calls, so a Skia purge has nothing to give; the memory an editor session keeps is macOS's font-parser blocks (+63 MB) and graphics (D14), outside our code. The card's own fallback says "residue outside our code → record, PARTIAL".

**Not done, and why.** The 4K ten-cycle case and the five-cycle release run are long runs on a loaded machine (owner decision: C7-01); with K7-02's result they cannot show a gain from code in this card. Left for the owner: whether D14 (the font-parser blocks) is to be attacked at all.

**Verdict: NOT STARTED** (recorded, not skipped silently). The editor's `on_release` and the Down teardown that calls it exist; the card's tests and runs were not written.

## U7-04 · Overlay from Down (2026-12-23) — PARTIAL: T3e met from Down without a pre-warm, which was not built

**Criteria (card):** the region overlay from Down, T3e ≤ 150 ms; step 1 pre-warm on the hotkey, step 2 measure rung 0, step 3 rung 1 (keep the device) if > 150, step 4 rung 2 (Linger 5 min after a capture) if still > 150; test `capture_hotkey::hotkey_from_down_shows_the_overlay`; break-it "remove pre-warm → red"; real run `hotkey-real` ×10 from Down per rung.

**Measured, rung 0 (no pre-warm).** `hotkey-real` on the release host-own binary (real key injection, tray start, so the stack is Down when the key goes in), 5 presses (`logs/K7-09/hotkey-N.log`): `T3e_1display` 98.2, 83.2, 80.6, 83.8, 85.6 ms, median 83.8 ms; the K7-08 binary with its window kept: 52.3, 45.2, 42.3, 48.5, 50.5 ms. The device-and-window creation costs about 35 ms (`done→window` 23 to 35 ms). Target 150 ms: **met on rung 0**, so steps 3 and 4 do not run. Machine load 4 to 5; not the ten presses of the card, not a quiet machine.

**Test (written after the measure, passes the first time because the code exists; its break-it is below).** `ui_lifecycle::a_region_capture_from_down_shows_the_overlay_and_returns_to_down` (own host): a silent tray start on the one-display fixture, state Down; the job `capture.region` that the hotkey runs; the overlay of display 1 is drawn (`s-cap-01`) and the state is not Down while it is; Escape after the 500 ms input delay; the state returns to Down and `live_ui_objects` reaches 0 (first attempt failed because the gauge is read at the next logic pass: it is now polled for 3 s, same value wanted). The test starts the job through the engine, not through the key: the press itself is what `hotkey-real` covers. Result: 8 passed, 1 ignored (`logs/U7-04/ui-lifecycle-final.txt`).
**Break-it:** `windows_wanted` made to ignore the overlay → the case FAILED "Timed out waiting for the overlay of display 1" (`breakit-overlay-wanted.txt`), restored with `cmp`. The card's break-it "remove pre-warm" does not exist because there is no pre-warm.

**Also green with the real lifecycle:** `capture_overlay` 31 (2 ignored), `capture_hotkey` 1 (U7-02 run).

**Not done.** Step 1, the pre-warm hint from the hotkey sink (`Event::PrewarmHint` exists in the pure machine, nothing sends it); ten presses per rung; the F7-02 two-display T3e. The overlay's own windows were not counted separately from the gauge.

**Verdict: PARTIAL.** T3e from Down is 84 ms against 150 and the overlay flow from Down is tested with a break-it; the pre-warm and the ten-press runs are not done.

## U7-05 · Toast and dialog not parked (2026-12-23) — PARTIAL: the toast window is created per toast and destroyed at expiry; the dialog stays parked; occlusion not built

**Criteria (card):** a toast and a dialog window are created when raised and destroyed at expiry; a covered window draws nothing; steps 1 remove `parked_kinds`, 2 occlusion stops redraw, 3 relief at expiry; tests `shell_toast::a_toast_window_is_gone_after_it_expires`, `idle_frames::a_window_covered_by_another_app_draws_no_frames` (un-ignored); break-it "park again → red"; real run `winlist` at S0 no toast, capture → toast → expiry; ladder `shell_toast`, `idle_frames` on `--host own`; side-by-side files for OS-4.

**Built (step 1, toast only).** `is_parked_kind` no longer names the toast kinds (`crates/shell/src/lib.rs`): a toast is drawn through the ordinary window path (`sx_ui_kit::viewport::show_immediate`, which also works under a hidden root) when its toast opens, and egui drops the OS window when it is no longer drawn. The registry kept a closed window as created for 60 s, so a toast window now has release delay 0 (`release_delay` in `crates/shell-core/src/viewports.rs`: Toast class → zero, every other window the idle delay).

**Tests, red first.** Unit `registry::a_toast_window_is_released_when_it_closes` (`red-registry.txt`: left `Some(60s)`, right `Some(0ns)`; green: registry 15 passed). e2e `shell_toast::a_toast_window_is_gone_after_it_expires` (`red-toast-gone.txt`: "Timed out waiting for the toast window is gone: the app still holds 2 native windows"; green after: shell_toast 4 passed). The gauge `live_ui_objects` reads the registry's `created` flag, not the OS windows, so the e2e alone cannot tell a parked window from a destroyed one: the OS check is the real run.

**Real run** (`logs/U7-05/real-run-final.txt`, `evidence/U7-05-real-run.sh`; e2e-profile app, eframe host, empty HOME, windows listed with a CoreGraphics lister; the toast is raised through `notifications.show`, 3 s):
- final code: before a toast `dialog (hidden)`, `ShareX`; while it shows `toast 400x68 on=true`, `dialog`, `ShareX`; after expiry `dialog`, `ShareX` (the toast window is gone).
- break-it, toast parked again (`real-run-breakit-parked.txt`): `toast on=false` is listed before the toast, `on=true` while it shows and `on=false` after expiry (the hidden window stays for the whole life of the app).
The card's break-it "park again → red" is this comparison; the e2e case does not go red for it (see above).

**Attempt 2, the dialog (recorded, reverted).** Removing all parking (the dialog too: `is_parked_kind`, `render_parked_window`, `parked_waits_for_a_pass`, the Visible commands, the hidden-root repaint) compiled and passed the shell unit tests (all green), but `common_dialogs::quit_on_the_error_window_closes_the_app` failed twice ("the app is still running after Quit", `quit-case-xtask-2.txt`; the report had it `pass` on 2026-12-22). I did not find the cause (the error window's Quit goes through `ErrorReporter::pump` and the shell's `logic`; the dialog window was the only difference). Per the two-attempt rule the dialog is parked again as before (`attempt2-unpark-dialog-lib.diff` keeps the diff), its parking comment says why.

**Ladder on the final code** (`e2e-eframe-final.txt`, default eframe host, results in the alphabetical order of the suites): 10 suites, 164 results (162 passed, 2 ignored, 0 failed): `app_lifecycle` 55, `common_dialogs` 2, `common_windows` 3, `destinations` 23, `idle_frames` 9 (2 ignored), `pipeline_dialogs` 26, `shell_quick_windows` 9, `shell_toast` 4, `task_completion` 11, `task_toast_actions` 20; E2E-REPORT.md rewritten for them. `idle_frames` on the own host with the lifecycle ran in U7-02 (9 passed).

**Covered window (step 2), not built.** Run once with `--ignored` on the final code (`covered-window.txt`): FAILED "40 passes in 5 s with the window covered by another app, 20 of them the main window's own (its `occluded` as its last pass saw it: true …)". The main window still draws while it reports `occluded: true`, and the parked dialog takes the other 20 passes; stopping the main window's redraw under occlusion is a change in the host fork, not made. The test stays `#[ignore]` with its reason updated.

**Not done.** The dialog un-parked; step 2 occlusion; step 3 relief at expiry (K7-02: `malloc_zone_pressure_relief` returns 0 B); the capture → toast real run through a real capture (the toast was raised by the job `notifications.show`); side-by-side files for OS-4 (D-14, produced later); `--host own` ladder for `shell_toast` (own host with the lifecycle: `shell_toast` 3 green in U7-02, the new case was run on the eframe host only).

**Verdict: PARTIAL.** Toast windows are not parked and are destroyed at expiry (real run, red-first tests, break-it by real-run comparison); the dialog, occlusion and relief are not done.

## U7-06 · Recording bar and scrolling keep the UI up (2026-12-23) — PARTIAL: tested with the fake FFmpeg, the real 10 s recording is NOT VERIFIED

**Criteria (card):** no teardown while a recording or a scrolling capture is active; step 1 an active recording or scrolling counts as a wanted window, step 2 parity; tests `ui_lifecycle::a_recording_keeps_the_ui_up`, the `recording_bar` and `scrolling` suites; break-it "ignore wanted → red"; real run on a release build: record 10 s from the tray, wait past the Linger, the file is complete, playable, size > 0; ladder `--suite recording_bar --suite scrolling --host own`; "parity break → D-15".

**Built.** Nothing new in the product code: since K7-09 the lifecycle counts an open window other than Main as wanted (`Shell::other_window_wanted`), and the recorder bar and the scrolling window are open windows while a recording or a scrolling capture runs (`ViewportKind::RecorderBar`, `ScrollingCapture`). This card adds the tests that pin it.

**Tests, with the break-it.**
- Unit `crates/shell/tests/wanted.rs::a_recording_keeps_the_ui_up` (new file): a harness shell with both windows registered; with only Main nothing is wanted; each of the two opened is wanted, closed again it is not. It passed the first time (the code existed, `green-wanted.txt`). Break-it: `other_window_wanted` made to ignore open windows → FAILED "RecorderBar is open and not wanted" (`breakit-wanted.txt`), restored with `cmp`, green again.
- e2e `ui_lifecycle::a_recording_keeps_the_ui_up` (own host): a silent tray start with a linger of 300 ms, state Down, a recording of a fixed region started with `recording.screen_custom_region` and the fake FFmpeg, the bar says `Recording`, two seconds later (about seven lingers) `ui.state` is `up` and the bar still answers, Stop leaves a non-empty recorded file, the state returns to Down. Green: ui_lifecycle 9 passed 1 ignored (`ui-lifecycle-green.txt`). Break-it, the same change in `other_window_wanted`: the case FAILED "Timed out waiting for the recording bar says Recording" (`breakit-ui-lifecycle.txt`; the lazy-catalog case that needs an open window failed with it, the other seven cases did not), restored with `cmp`, green again in the next run.

**Ladder** (`e2e-own-lifecycle.txt`, own host, real lifecycle, after the restore): `recording_bar` 10 passed, `scrolling` 6 passed, `ui_lifecycle` 9 passed 1 ignored (the K7-09 footprint case). 26 results, 0 failed. Earlier in the same run family (U7-02): the same two suites 10 and 6.

**NOT VERIFIED.** The real run (release build, a real FFmpeg, a 10 s recording from the tray, wait past the 60 s Linger, check the file with a player): it records the owner's screen and needs Screen Recording permission and the Linger wait; command for the owner: `HOME=<empty dir> target/release/sharex-desktop`, tray menu "Screen recording", stop after 10 s, `ffprobe <file>` after waiting 70 s. The scrolling capture has no lifecycle case of its own (the unit test covers its window kind; the suite runs green with the lifecycle).

**Verdict: PARTIAL.** The rule "a recording keeps the stack up" is tested at both levels with a break-it that goes red; the real recording is not run.

## I7-01 · Lifecycle soak (2026-12-23) — PARTIAL: the three short e2e cases pass and bite; the one-hour release run is deferred to C7-01

**Criteria (card, with the v6 B9 spec it points to):** 50 cycles, no growth, no thread or file-descriptor leak; tests `fifty_open_close_cycles_grow_at_most_2_mb` (footprint after cycle 2 vs cycle 50, linger 0, thread and descriptor counts equal to cycle 2), `ten_cycles_with_a_4k_editor_open_each_time` (cycle 10 ≤ cycle 2 + 3 MB), `quit_while_warming_exits_cleanly` (no hang, exit code 0, nothing left); break-it "skip `ThumbCache::clear`"; real run: release 50 × (RR-6, 5 s, RR-7, 70 s), footprint at cycles 2, 10, 50 (about one hour); drift > 2 MB: find the owner (vmmap diff cycle 2 vs 50), one fix attempt, else record FAIL.

**Built (tests only, `apps/desktop/tests/e2e/ui_lifecycle.rs`, own host).**
- `fifty_open_close_cycles_grow_at_most_2_mb`: linger 0; per cycle tray double-click → Up → main window drawn → `window.close` → Down; after cycle 2 and after cycle 50 the footprint (`footprint -p`), the thread count (`ps -M`) and the descriptor count (`lsof -p`); no window alive after cycle 50.
- `ten_cycles_with_a_4k_editor_open_each_time`: a 3840x2160 PNG opened with `editor.open` from Down and closed with `editor.close`, ten times, linger 0; cycle 10 against cycle 2, limit 3 MiB.
- `quit_while_warming_exits_cleanly`: tray double-click then `app.quit` at once; exit code 0 within 20 s and `ps -p` lists no process for the pid afterwards.

**Result:** ui_lifecycle 12 passed, 1 ignored (the K7-09 footprint case) (`ui-lifecycle-4.txt`).

**Break-it.** `ThumbCache` lives in the egui context data, which Down already drops, so there is no `ThumbCache::clear` call to skip; the red check is a leak injected at every Down in `Shell::release_ui`: (1) `mem::forget(vec![1u8; 1 << 20])`: the soak stayed GREEN (`breakit-leak-attempt1-green.txt`), because the compiler removes an unused allocation; that run proves nothing. (2) `black_box(Box::leak(vec![0xA5u8; 1 << 20]…))`: soak FAILED "the footprint grew from 37.0 MiB after cycle 2 to 87.0 MiB after cycle 50 (limit 2 MiB)" (`breakit-leak-ui-lifecycle.txt`). (3) one leaked thread plus the 1 MiB leak per Down: soak FAILED "threads and descriptors were (19, 46) after cycle 2 and (67, 46) after cycle 50", the 4K editor case FAILED "the footprint grew from 167.0 MiB after cycle 2 to 176.0 MiB after cycle 10 (limit 3 MiB)" (`breakit-thread-ui-lifecycle.txt`). The code was restored with `cmp` each time. `quit_while_warming_exits_cleanly` passed the first time and has no break-it (a quit that hangs cannot be injected without breaking every case); it is a check that has not been seen to fail.

**Deviation from the spec, recorded.** The spec says the thread count after cycle 50 equals that of cycle 2. It does not hold without any leak: the first run read 17 then 16 threads, the second 16 then 17 (`ui-lifecycle-2.txt`, `ui-lifecycle-3.txt`; descriptors 46/46 and 45/45). The test allows two more threads than at cycle 2 (a leak of one thread per cycle adds 48, shown by the break-it) and keeps the descriptor count exact. The spec's `lsof` check for leftover IOSurface descriptors after the quit is impossible for a process that has ended; the test checks that no process is left for the pid instead.

**Passed values not recorded:** a passing run prints no footprints (the failing runs show 37.0 MiB at cycle 2 for the soak and 167.0 MiB for the 4K editor case, both with the injected leak).

**NOT DONE / NOT VERIFIED.** The release run of 50 cycles with footprint at cycles 2, 10 and 50 (about one hour; owner decision: long runs go to C7-01): `$HOME/sharex-v7-bins/xtask-P705 resource --scenario soak-real …` is the closest existing scenario; a "RR-6, 5 s, RR-7, 70 s" cycle script does not exist yet. The vmmap diff for a drift is not needed (no drift seen). Thread and descriptor counts were not measured on a release build.

**Verdict: PARTIAL.** The e2e cases of the card pass and each one that can be made to fail was seen failing; the release run is not done.

## I7-02 · End-to-end flows from Down (2026-12-23) — PARTIAL: one flow crossing a mid-pipeline teardown, with a break-it; the hotkey and toast-to-editor legs and `soak-real` are not done

**Criteria (card):** hotkey → grab → save → upload (fake server) → toast → history → editor from the toast; a teardown in the middle of the pipeline loses nothing (RQ-20 is absolute); steps 1 a flow, 2 linger 0 during the pipeline; test `flows_from_down::a_capture_survives_a_teardown_mid_pipeline` (file bytes equal, history row present); break-it "make the pipeline wait for the UI → red"; real run `soak-real` from Down; a lost capture is never accepted.

**Built.** New suite `apps/desktop/tests/e2e/flows_from_down.rs` (registered in `apps/desktop/Cargo.toml`, own host only: `#![cfg(all(feature = "e2e", feature = "host-own"))]`) and `xtask e2e` runs it with the real lifecycle like `ui_lifecycle` (test `only_the_lifecycle_suite_lets_the_ui_stack_go_down` extended first: `red-xtask.txt` left `Some("always")` right `None`; `green-xtask.txt` 13 passed). The case: a silent tray start with linger 0, a custom uploader that posts to the mock host (reply delayed by 4 s) as the image destination with the copy-URL task, the main window opened (state Up), a full-screen capture `SaveImageToFile, UploadImageToHost, CopyURLToClipboard`; when the upload request has reached the mock host the main window closes and the state must reach Down within 3 s while the reply is pending (the clipboard does not hold the URL yet); then the reply arrives and the URL must be on the clipboard, the one saved file must be inside the uploaded multipart body byte for byte, and the history must hold its row.

**Evidence.** First attempt failed at the start ("Timed out waiting for the UI state `down`", `flows-1.txt`): xtask kept the stack up (`SHAREX_E2E_UI=always`) for every suite but `ui_lifecycle`; fixed in xtask (above), not in the test. Green: `flows_from_down` 1 passed in 4.7 s (`flows-2.txt`, `flows-final.txt`), `ui_lifecycle` 12 passed 1 ignored in the same final run. **Break-it** (the card's "pipeline waits for the UI" is not a single switch; the teardown losing the pipeline is the same failure): `App::release_ui` dispatching `tasks.stop_all` → FAILED "Timed out waiting for the URL on the clipboard" (`breakit-flows.txt`), restored with `cmp`, green again. Its earlier steps held in that run (upload request received, state Down within 3 s, no URL yet), which shows the teardown happened under the running upload.

**NOT DONE.** The hotkey press and the grab through the hotkey (the case starts the capture with the job, like `capture_hotkey`'s helper); the toast and "editor from the toast" legs (the pipeline runs with `showToast: false`); a capture that loses the UI at other points of the pipeline (before the upload, during the save); the real run `soak-real` from Down (owner decision: long runs go to C7-01); the ladder name `pipeline_flows` of the card is the suite `flows_from_down` here.

**Verdict: PARTIAL.** The core claim of the card, a capture survives a teardown in the middle of its pipeline with the file, the upload and the history intact, is tested and seen to fail when the teardown cancels the pipeline; the other legs and the real run are not done. No capture was lost in any run.

## I7-03 · host-own default, eframe removed (2026-12-23) — BLOCKED: skipped by decision D-15, nothing built

**Criteria (card):** 1 the default switches to the own host, 2 `eframe` and its workarounds are removed, 3 `docs/dependencies.md` follows; full suites; release smoke RR-2…RR-7; `cargo tree -p sharex-desktop | grep eframe` empty; "D-15 already applied → card DONE 'skipped by D-15' with evidence".

**Why it is skipped.** Decision D-15 of the plan: "Design-B parity difference not closed in 2 commits → keep `host-own` behind its feature (eframe stays default), record the difference, finish the remaining Phase B cards that do not depend on the default switch, skip I7-03, go to C." The difference exists and was not closed in two attempts: K7-09's footprint criterion fails (release, empty HOME: S0 25.8 MB, 40.8 and 41.4 MB after two Up/Down cycles, +15 MB; the e2e case `the_footprint_after_down_returns_near_the_start` stays `#[ignore]`, see K7-09), and the own host has not been run through the whole suite and the visual suites (K7-07/K7-08/K7-09 NOT VERIFIED lists). Two parity differences found on the way are recorded too: the covered window still draws on both hosts (U7-05, `idle_frames` case ignored) and the error-window Quit broke when the dialog was un-parked (U7-05).

**Evidence that nothing changed** (`logs/I7-03/eframe-still-default.txt`): `cargo tree -p sharex-desktop | grep eframe` is not empty (`eframe v0.37.0 (vendor/eframe)`), `host-own` is an optional feature, `apps/desktop/src/lib.rs` uses `eframe as ui_host` unless `host-own` is set.

**Status.** The plan calls this "DONE, skipped by D-15". The product requirement of the card (the new host is the only host, eframe gone) is not met, so it is recorded here as BLOCKED with the reason, not as DONE: a reader of this ledger must not take the row to mean the host was switched. Both hosts run the suites: the default eframe host (every suite) and `--host own` (the ones named in K7-09 to I7-02).

**Open for the owner.** Whether to accept +15 MB at the first window (AppKit menu-bar objects that stay after the stack is dropped) and switch the default anyway, or to look at the accessory activation policy while Down (K7-09 addendum); until then eframe stays.

## C7-01 · Final measurement (2026-12-23) — PARTIAL: short set ×2 on both final binaries, loaded; long set NOT VERIFIED (owner decision)

**Criteria (card):** every gate on the final release binary, quiet (D-03), bytes, 3 runs (10 latency), second pass within ±10 %; `docs/review/2026-12-23_2152_app-resource-final-release-macos.md` with baseline, Phase A result, final result, PASS/FAIL/NOT VERIFIED/loaded, owning card per FAIL; `cargo xtask resource --check`; a FAIL is recorded with what is left.

**What ran.** Release builds of `b399feac`, default (eframe, 42,553,968 B) and `--features host-own` (42,570,544 B); `xtask-P705 resource` scenarios `size` ×1, `start-silent` ×10, `start-window` ×10, `wake-main` ×10, `hotkey-real` ×10, twice (pass 1 and pass 2) on each binary (about 10 min per pass, both binaries); D-03 pre-check `--quiet-wait 0 --quiet-window 3`: the machine was not quiet (Finder 48 to 63 %, load 4.8 to 6.8) so every result is flagged `loaded`. The scope (short only) is the owner's decision "not take long time testing at the moment like idle testing … we can re-verify all after all", confirmed again for this card with the question "Short runs now, long runs later".

**Result (medians, pass 1 / pass 2).** `resource --check` verbatim for `own` pass 2 (`logs/C7-01/check-own-pass2.txt`): `FAIL T3a: 230.44 ms is above the hard gate 200 ms … loaded`, `warn T3b: 260.78 ms … goal 200 ms`, `ok T3c: 50.89 ms`, `ok T3e: 99.30 ms`, `warn T3f: 0.19 s`, `FAIL T4a: 42.57 MB … hard gate 38 MB`, `FAIL T4b-gzip: 21.56 MB … 17 MB`, `FAIL T4b-xz: 14.87 MB … 11 MB`, `ok T4d`; and for `eframe`: T3a 221.5 / 226.7 (FAIL), T3b 251.2 / 254.8, T3c 32.8 / 29.2, T3e 93.9 / 89.0, T3f 0.28 / 0.29, T4a 42.55 (FAIL), gzip 21.55 (FAIL), xz 14.86 (FAIL). Why this supports the verdict: the checks print the number, the gate and `loaded` for every line, and exit non-zero on the FAIL lines.

**Second pass.** 11 of 12 pairs within ±10 %; `eframe` T3c 32.8 → 29.2 (11.0 %), 120 ms under its hard gate.

**Not done / NOT VERIFIED:** T1a-T1e, T2a-T2d, T3d, T4c (12 gates without a number): `idle-real`, `idle-window`, `soak-real`, `peak-real` ×3, `idle_frames`, `idle_release`, the release 50-cycle run; commands in the review report §3. No quiet-machine number exists for any gate.

**Finding:** on `host-own` the `hotkey-real` harness restarted the app after every press (10 of 10 in both passes: "another app was frontmost after a press"), on `eframe` 1 and 0 times: the own-host overlay does not become the frontmost app. Not investigated; recorded for D-15 parity.

**No leftovers:** `find $HOME/sharex-v7-runs -type f ( -name '*.jpg' -o -name '*.png' )` = 0; no `sharex-desktop-c701-*` process. Evidence `docs/plan/v6/rev7/logs/C7-01/`, report `docs/review/2026-12-23_2152_app-resource-final-release-macos.md`.

## C7-02 · Full suites and docs (2026-12-24) — PARTIAL: docs DONE; "`ci` green twice" NOT MET (BLOCKED on this machine by two visual suites)

**Criteria (card):** `cargo xtask ci; echo $?` green twice; ADR 0024 "UI stack on demand"; `docs/architect.md` §3/§16/§18; `docs/convention.md` four rules; `docs/control-protocol.md` (`ui.state`, `ui_down`); E2E-REPORT host column.

**Docs (DONE).** `docs/adr/0024-ui-stack-on-demand.md` (new, indexed in `docs/adr/README.md`); `docs/architect.md` §3 (paragraph on the on-demand UI stack), §16 (the per-state, per-metric budget table of v6 §1.2 with the macOS column from C7-01 replaces "idle memory after start < 80 MB"; the Windows start row is kept as NOT VERIFIED), §18 (variant `--features host-own`, and the sentence that perf marks, decision D1, are in every variant); `docs/convention.md` §7.0 (the four rules: no stored `egui::Context`, repaint only for a reason, thumbnails only in egui and no `.to_vec()` of pixels, no polling loops; each names the `resource-rules` check that enforces it); `docs/control-protocol.md` already had `ui.state` and `ui_down` from K7-09 (lines 30 and 43, no change needed).

**E2E-REPORT host column (DONE, red first).** `xtask/src/e2e.rs`: `rewrite_own_host_section` + `OwnResult`; test `the_own_host_results_get_their_own_section` written first, red = `error[E0422]: cannot find struct, variant or union type OwnResult` (`logs/C7-02/red-own-section.txt`), then 14 xtask e2e tests green. A run with `--host own` no longer leaves the report alone, it writes the section `Own host runs` (columns Suite, Test, UI stack, macOS…) and never touches the eframe sections. Real runs: `cargo xtask e2e --host own --suite ui_lifecycle --suite flows_from_down` → 2 suites, 14 results (13 pass, 1 ignored); `cargo xtask e2e --host own --lifecycle` over the ten U7-05 suites → 164 results (162 pass, 2 ignored). The section holds 177 rows: 174 pass, 3 not run, 0 fail. The report's "How they run" table lists `--host own` and `--lifecycle`.

**Found by `ci` and fixed:** `crates/shell/src/windows.rs:136 [ui-rule] in on_release: if arm has more than one statement` — my own U7-01 code (`1a919084`), never checked with `ui-rule` after that commit. Red: `xtask ci: 1 ui-rule violation(s)` (`logs/C7-02/ci-run1-ui-rule-red.txt`); fix: the arm calls the new `LazyContent::release_built`; `xtask ui-rule: ok (289 files)`, `lazy_content` 2 passed, fmt clean, comments ok.

**`cargo xtask ci`, second run (after the fix), verbatim:** `xtask ci: failing suite(s): common_windows, cov_d_toast_viewer, layout_parity, visual_capture, visual_editor`, exit 1; 144 suites, 1084 results (`logs/C7-02/ci-run2-failures.txt`); every static gate before the e2e stage is ok (layers, boundaries, contracts, duplicates, comments, ui-rule, settings-readers, resource-rules). Retries (attempt 2, `logs/C7-02/retries.txt`): `common_windows` 3 passed (6.6 s; in `ci` the three timed out at ~170 s), `cov_d_toast_viewer` 3 passed, `layout_parity` 155 passed: **load flakes** (load average 9.7 during the `ci` run, the machine runs Finder at 50 % all the time). `visual_editor` failed again, 7 of 8, `visual_capture` `s_cap_01` is the known failure from before.

**Why the two visual suites are not my change.** Clean worktree at the Phase A checkpoint `7a4d8243` (07:17 of 12-23, before K7-07): `cargo xtask e2e --suite visual_editor` fails the same 7 tests with the same shares, `s-ed-04 0.22 %`, `s-ed-03 0.25 %`, `s-ed-07a 0.36 %`, `s-ed-08 0.81 %`, `s-fx-01 100 %`, `s-pin-02 100 %`, `s-view-01 100 %` (`logs/C7-02/base-7a4d8243-visual_editor.txt`). The pictures say where the window is: baseline `s-fx-01` 1180×760, now 1080×760; `s-view-01` 2560×1296, now 1080×1728 (`logs/C7-02/baseline-vs-actual-sizes.txt`): 1080 is the width of the portrait display, so the windows open on it (hypothesis from the sizes; the same cause as the 1080-wide display note of the E2E machine; the suite passed on 12-22). The 0.22 to 0.81 % diffs are above the 0.2 % tolerance; a different background behind the window is the likely cause, not checked.

**Not done:** a third full `ci` (would repeat the same two visual failures); the E2E column does not yet cover the 14 suites of the K7-07/K7-08 parity set on the own host (`--visual --host own`); `ci` green twice on a machine with one display (owner): `cargo xtask ci; echo $?` twice. The E2E report now says `fail` for the 8 visual rows (dated 2026-12-23) and still carries two stale `recording-bar` fail rows dated 2026-11-29 that were in the report before (same test names pass in rows dated 2026-12-22): not touched.

**Cleanup:** the clean worktree and its target dir were removed; today's `*.actual.png` of the failed visual runs were deleted; `find $HOME/sharex-v7-runs -type f ( -name '*.jpg' -o -name '*.png' )` = 0.

## C7-03 · Final report and sign-off files (2026-12-24) — PARTIAL

**Criteria (card):** v6 §11.2 report; side-by-side PNGs for OS-1…OS-4 under `handoffs/`; final checkpoint; every row of TASKS.md marked; the report lists every non-DONE row with reason; never "complete" while a row is not DONE.

**Done:** `docs/plan/v6/rev7/FINAL-REPORT.md` has the six parts of §11.2 (per-card table of all 32 cards with commit, state, method and what is open; failures and their fix or record; suite counts from the real `ci` run 2 and the retries; the §1.2 before → after table from C7-01; the NOT VERIFIED list with commands; open owner decisions). The checkpoint table was rewritten by `python3 -I docs/plan/v6/rev7/ledger.py --write` and `--check` prints `PASS: table matches the rows`; its heading now says "final, after C7-03". Counts: 9 DONE, 20 PARTIAL, 2 BLOCKED, 1 NOT STARTED of 32.

**BLOCKED: the side-by-side PNGs.** OS-1…OS-4 are pictures of the owner's screen that only the owner's eyes can judge; the standing rule is that screenshots of real runs of the owner's screen are not kept. The manual steps are in `FINAL-REPORT.md` §5 instead; no `handoffs/` PNG exists.

**The plan is not complete:** 23 of 32 cards are not DONE.

## I7-03 (2026-12-24, after owner decision D-18): the own loop is the only frame loop

**Status: PARTIAL.** The switch is done; one e2e case fails.

- `host-own` feature, `eframe`, `vendor/eframe`, `ShellApp` and `xtask e2e --host` are removed. `cargo tree -p sharex-desktop | grep -c "eframe "` = 0.
- Tests changed because the behaviour they described is gone: the two `--host` xtask tests and the own-host report section test were removed; the UI-stack mode test was rewritten.
- `cargo test --workspace`: 5492 passed, 0 failed, 8 ignored. `cargo xtask ci`: 144 suites, 1096 results, failing `history_image` (passed both re-runs) and `ui_lifecycle`.
- **Fails:** `fifty_open_close_cycles_grow_at_most_2_mb`, 3 of 3 runs: once +3.0 MiB (limit 2), twice one file descriptor more after cycle 50 than after cycle 2. A leak per cycle would give about 48; the cause is not found.
- **Overlay focus (bug, fixed):** the overlay asked for the keyboard before the command that shows its window; a hidden window drops it. Test `overlay_focus` red (`[Focus, Visible(true)]`) then green. Real release run: another app frontmost after 5 of 5 presses before, 1 of 10 after.
- Release smoke (loaded): T3a 247 ms FAIL, T3b 282, T3c 52, T3e 90, T3f 0.20 s, T4a 42.57 MB FAIL, gzip 21.56 FAIL, xz 14.87 FAIL.
- NOT VERIFIED: visual parity with the old app on this loop; idle and soak scenarios; Windows and Linux.
- Release binary: `cargo build --release -p sharex-desktop` -> `target/release/sharex-desktop`.

