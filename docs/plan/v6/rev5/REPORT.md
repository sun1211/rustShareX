# Rev 5 report (`REPORT.md`)

Plan: `docs/plan/v7/plan_v6_rev5_remain.md` §10. One section per card: criteria · method · command · output · verdict · why the output supports it · what was assumed · what is left open. Ledger: `TASKS.md`; questions: `QUESTIONS.md`.

## Progress (updated at every card)

| Done | Current | Next (what the owner follows) |
|---|---|---|
| P-01 to P-05, P-03, F-01, F-02, U-10 (cards); N-18, N-20, N-21, N-22, N-23 (rows); E-33. Owner answers: S1 (waived, now replaced by S5), S2, S3, S4 and its ratchet follow-up, D23, **S5: every measurement is quiet-only** (all scenarios and the five measuring e2e cases, `size` exempt). Code done: N-26 (soak phases and sample files), N-27 (quiet check, exit code 3, `--quiet-check`), N-28 (code) | **N-28:** the normal e2e run of `idle_release`, `idle_frames`, `capture_overlay` (the five measuring cases must show as not run). **Quiet queue** (`logs/Q-supervisor.txt`, streamed into the chat): waits for a quiet machine, looks every 5 minutes, then runs the N-27 quiet path, the N-26 real run and the P-07 soaks | P-06 (needs a quiet machine: the HEAD pass and the stopped BASE pass 1 are information only), P-07 to P-09, K-01, F-03, F-04, U-01 onward. **Finding of P-05: T3e is 390 to 398 ms in the tray state (gate 150), 113 ms with the window open (N-25, for U-21).** **Open for you:** confirm that `size` stays exempt from the quiet rule; S3 option (b) only if you want it |

---

## P-01 · Ledger reconciliation of E-00 … E-25 (and, because HEAD is newer than the plan, E-26 … E-36)

**Criteria (plan §5.1 P-01, "Done when").** (1) Every row E-00 … E-25 has a state with a quoted evidence line. (2) D10 and D11 answers are quoted. (3) The path of the V6 file is recorded and each "V6 §x" of §3.1 is replaced by `path:line`. (4) The count check of §7.2 (57 cards) holds. (5) No product change.

**Method.** Read-only: git history, the handoffs, the evidence reports; then three documents written.

| Step of the card | Command | Output (verbatim, trimmed) | File |
|---|---|---|---|
| 1. commits since the V6 base | `git rev-list --count e77f4460..HEAD` | `196` (194 with a `Refs:` trailer; 69 with a `V6-*` ref) | `evidence/P-01-git-log.txt` |
| 2. handoffs present | `ls docs/plan/v6/handoffs/` | `B0 B0.md E-00.md E-02.md E-03.md E-04.md E-05.md E-07.md … E-33-E-36.md P0 P0-red-list.md flakes.md`; **no** `E-01.md`, `E-06.md`, `E-11.md`, `E-25.md`, `E-30.md` | `evidence/P-01-handoff-states.txt` |
| 3. states | each handoff's own state table, read row by row against the RP lines of V6 §12.2 | Part A of `TASKS.md`: 63 rows, `DONE 11 · PARTIAL 23 · NOT STARTED 10 · BLOCKED-BY I-02 19` | `TASKS.md` |
| 4. D10 / D11 | `sed -n 58,66p docs/plan/v6/handoffs/P0-red-list.md` | `D10 = **A** · D11 = **all 12 ids of table C** · D12 = adopt Revision 4 (…) · D13 = measure the emoji table first, ask at E-16 · D14 = one agent, run directly.` | `QUESTIONS.md` §A |
| 5. anchors | `sed -n "<n>p" docs/plan/v6/PLAN_v6_improve_resource_consume.md` for 31 lines | e.g. `V6:179  | T1a | physical footprint | S0 (`idle-real`), +30 s … +5 min | …` | `evidence/P-01-refs.txt`; the 26 cells of §3.1 now read `V6:<n>` |
| 6. count check | script over `TASKS.md` | `total rows: 139` and `part B ids equal 9 P + 4 F + 1 K + 31 U + 6 I + 6 C: 9 4 1 31 6 6` | `evidence/P-01-count.txt` |

**Verdict: PASS** on criteria 1–5.

**Why the evidence supports it.** The counts are printed by a script over the ledger, not typed. Every PARTIAL cites the handoff sentence that says a line is not done (quoted in the `reason` column), so the state is read from the owner's own handoff, not inferred. The anchors were printed from the V6 file after the edit.

**What P-01 found (not fixed here, R10):**
1. The plan's snapshot (`052141c4`, branch `v6/resource`) is stale: HEAD `58664e0a` holds E-24 … E-36 and the target verdict. U-01, U-04, U-07, U-08 are done or closed in HEAD; U-02, U-03(f), U-05 are in HEAD with open lines. Each card's CHECK step must still prove it on the real app before it is set "DONE, no change".
2. 19 NEW rows (Part C, N-01 … N-19): every handoff line that says "NOT DONE" or "NOT VERIFIED" became a row, as RK-1 asks.
3. D-numbers collide (V6-D14 vs E20-D14, E22-D15 vs this plan's D15); `QUESTIONS.md` names the source of each.
4. The real-run tools and the raw per-run evidence of the target verdict were deleted with the worktree (`target-verdict/README.md` §6). P-02 must rebuild the five TOOLS from V6 Appendix D.
5. The Mac was not quiet at P-01 time: `ps -A -o pid,%cpu,comm | sort -k2 -nr | head -6` printed `Finder 80.2`, `WindowServer 25.7`, `claude 10.1`, `Code 8.1`. No number is taken in P-01; P-02's quiet check decides when measuring may start.

**What was assumed.** That a handoff's state table is true for the commit that carries it. P-01 does not re-run any suite (the card says "reads files only"); the cards that depend on a row re-check it in their CHECK step.

**What is left open.** Part C rows N-01 … N-19; `QUESTIONS.md` §B (13 questions) and §C (4 confirmations).

**Edge cases (convention §17.2.4) for a documents-only card.** Invalid/empty: the count script exits non-zero if a part has no rows (it prints 0 and the total would not be 139). Boundary: the 57-card count equals the plan's own §7.2 figure. Failure path: a missing handoff is a finding (N-19), not a silent DONE.

**Commit:** see `git log --grep 'V6-rev5-P-01'` (the hash is not printed here: a file cannot hold the hash of its own commit).

---

## P-03 · Owner decision batch

**Criteria (plan P-03).** Every Dn is answered with its quote and date in `QUESTIONS.md`, or still listed as open with the cards it blocks; the plan's §3.2 and the ledger are updated and the cards the answers name are unblocked.

**Method.** Three dialogs (13 questions, plan §9 plus Q-D13b) on 2026-12-19, then the owner's message "all your suggest is good, approve all".

| Question | Answer (quoted from the dialog) | Effect |
|---|---|---|
| Q-D24 displays | "Two displays (Recommended)" | P-02 / P-06 need the 2560×1440 display connected by the owner |
| Q-D25 Keychain | "Empty HOME (Recommended)" | every timed run uses an empty `HOME` |
| Q-D16 T1a rule | "Highest sample (Recommended)" | P-04 step 2 |
| Q-D15 T3e gate | "Not approved (Recommended)" | F-01 restores 150 / 100; E-09's T3e becomes FAIL |
| Q-D20 marks | "Approve (Recommended)" | P-05 |
| Q-D18 capture copy | "New card K-01 (Recommended)" | K-01 after P-05 |
| Q-D22 L8 tool | "Retro-approve (Recommended)" | P-08 |
| Q-D21 profile | "Accept + record $BASE (Recommended)" | P-09 |
| Q-D23 repro band | "Accept as is" | **not** the recommendation; the later "approve all" points the other way: kept as answered, asked again before P-06 |
| Q-D19 S2 (f) | "Retro-approve (Recommended)" | U-03 (f) stays |
| Q-D27 icons | "Record only (Recommended)" | F-04 writes the finding only |
| Q-D13b T4a gate | "Gate stays, FAIL reported (Recommended)" | U-09 DROPPED by the owner; T4a is FAIL in every report |
| Q-D17, Q-C1 … Q-C4 | "all your suggest is good, approve all" | D17 = 2; the four confirmations are recorded as confirmed (Q-C3 names no option, so the state of the code stands) |

**Verdict: PASS** for P-03. **Why.** `QUESTIONS.md` has an answer, quote and date per item; `evidence/P-03-count.txt` shows 139 rows and 57 cards; the plan's §3.2 carries the answers. Q-D26 is not asked yet by design (after P-07).

**Assumed.** That "approve all" covers the items I had not yet asked (D17, C1 … C4) and does not override the explicit D23 choice. **Left open.** D23 (asked again at P-06), Q-D26 (after P-07), and the unclear sentence "send message to retry again" (read as: report a failing step and retry it within the budget of 2; the owner may correct this).

---

## F-02 · Correct the V6 text that evidence has refuted

**Criteria.** (1) V6 has a dated appendix with one row per correction (C-11, F1, F5, §2.2 reading 3): was / is / quoted evidence. (2) §0.2 item 0 and C-11 point to it. (3) No row is deleted. (4) The doc checks of `cargo xtask ci` are green. (5) The `V6:<n>` anchors of the plan's §3.1 still point at the same lines.

**Method / commands / output.**

| Check | Command | Output (verbatim) |
|---|---|---|
| appendix and pointers | `git diff --stat docs/plan/v6/PLAN_v6_improve_resource_consume.md` | `21 insertions(+), 5 deletions(-)`: the 5 changed lines are the five pointer lines (appended on the same line); the 21 insertions are Appendix F |
| anchors did not move | the 31 `sed -n "<n>p"` lines of `evidence/P-01-refs.txt`, printed again, then `diff -q` | `anchors unchanged (diff -q prints nothing)` |
| static checks of `ci` | `cargo xtask orig-check layers boundaries contracts duplicates comments ui-rule settings-readers i18n deny`, one by one | `orig-check: ok`, `layers: ok (78 scanned)`, `boundaries: ok (78 scanned)`, `contracts: ok (32 scanned)`, `duplicates: ok (1 scanned)`, `comments: ok (2087 files, 0 baseline exceptions)`, `ui-rule: ok (293 files)`, `settings-readers: ok (261 paths, 1335 files, 6 allowed)`, `i18n: ok (2 crate(s), 57 key(s))`, `bans ok, licenses ok, sources ok` (`logs/F-02-checks.txt`) |

**Verdict: PASS** for criteria 1 to 5, with one limit: the **full** `cargo xtask ci` was not run (it holds the 70-minute e2e suites and the Mac is not quiet, see P-02); the static checks above are the same set E-10 ran. Full `ci` is row N-04.

**Why the evidence supports it.** Each "Is" cell quotes the file that shows it (`alloc-trace-start-up.md`, `app-resource-baseline-release-macos.md`, `handoffs/E-02.md`, `handoffs/E-12.md`); the old text is untouched, so a reader of C-11, F1, F5 or reading 3 sees the pointer next to the claim; the `diff -q` shows no cited line moved.

**Assumed.** That E-09's "same build" in its Conditions row means `$BASE`. **Left open.** Break-it is n/a for a documents card; the plan's other "Today" cells are re-measured by P-06.

---

## F-01 · Budgets file equals the spec (T3e)

**Criteria.** (1) Every hard gate and goal of `xtask/budgets/resource.toml` equals plan v6 §1.2 (`V6:179-197`), T3e = 150 / 100 ms. (2) E-09's T3e verdict is FAIL with a dated note, the old line kept. (3) `cargo xtask resource --check` on the E-09 RR-5 data exits 1 naming T3e. (4) Every other row is diffed; a mismatch becomes a new row.

**What the evidence says about the plan's premise.** The plan (G-03, F-01 step 1) says the file holds 250. It does not and never did: `git log --format='%h %ad %s' -- xtask/budgets/resource.toml` lists two commits (`c4013945`, `c87980ad`), and `git log -p -S'250'` shows `+id = "T3e"` with `hard = 150.0` from the first commit; the only "250" is a comment about the T3a p95. The 250 / 200 is in the E-09 *report's* gate column. So step 2 ("set 150 / 100") needed no change.

| Step | Command | Output (verbatim, trimmed) | File |
|---|---|---|---|
| test written, run on the current file | `cargo test -p xtask --test resource the_budgets_file` | `the_budgets_file_matches_the_plan_gates ... ok` · `1 passed` (green before any change, so it proves nothing alone) | `logs/F-01-green-before-change.txt` |
| break-it 1: T3e hard 150 → 250 | same | `assertion left == right failed: T3e: hard gate  left: Some(250.0) right: Some(150.0)` · `FAILED`; restored, `diff -q` prints nothing | `logs/F-01-breakit.txt` |
| break-it 2: T3e goal 100 → 200 | same | `T3e: goal  left: Some(200.0) right: Some(100.0)` · `FAILED`; restored | same |
| break-it 3: row T2c deleted | same | `the budgets file has no row T2c` · `FAILED`; restored | same |
| after the restores | same | `test result: ok. 1 passed` | same |
| real run | `cargo xtask resource --check --out <dir with the E-09 RR-5 presses>`; median of the ten presses of `baseline-raw/rr5-base.txt` computed by script = 247.25 | `FAIL  T3e: 247.25 ms is above the hard gate 150 ms (scenario rr5-base-e09)` · `xtask resource: a hard gate or a ratchet is broken` · `exit=1` | `evidence/F-01-check.txt`, `evidence/F-01-rr5-base-e09.json` |
| gates | `cargo fmt --all -- --check`; `cargo clippy -p xtask --all-targets -- -D warnings`; `cargo test -p xtask`; `cargo xtask comments` | `exit=0`; `Finished`; `103 passed` + `7 passed` + `7 passed` + `4 passed`, 0 failed; `comments: ok (2087 files, 0 baseline exceptions)` | `logs/F-01-gates.txt` |

**Verdict: PASS** for criteria 1 to 3 (T3e and the 17 other numeric rows equal the plan; the check names T3e). **Criterion 4 found one mismatch → N-20:** the `T4c` row has `goal = 38.0`, V6:196 says the goal is "–". F-01 is therefore **PARTIAL** until N-20 is done (plan R10: a new problem is a new row, not fixed inside the card).

**Why the evidence supports it.** The expected table is typed from the plan in the test, not read from the file; three different breaks of it go red for the named reason and the file is byte-identical after each restore; the real `--check` on E-09's own raw presses fails the way the correction note says.

**Assumed.** That the median of the ten presses of `rr5-base.txt` (247.25) stands in for the report's 20-press p50 (246.7); both are above 150 by a wide margin. **Left open.** N-20; the E-09 report's other judgements (T2b and T3c reproduction, one display) belong to P-06.

**Files changed:** `xtask/tests/resource.rs` (the test, 40 lines), `docs/plan/v6/app-resource-baseline-release-macos.md` and `docs/plan/v6/handoffs/E-09.md` (dated corrections, old text kept). No product code.

---

## N-20 · The T4c row of the budgets file has a goal the plan does not give (from F-01 step 4)

**Criteria.** `T4c` in `xtask/budgets/resource.toml` carries no `goal` and no `hard` number (V6:196: hard "≤ binary + 2 MB", relative; goal "–"); the test guards it.

| Step | Command | Output (verbatim) | File |
|---|---|---|---|
| red | `cargo test -p xtask --test resource the_budgets_file` with the T4c asserts added, file unchanged | `T4c: the plan has no goal` · `FAILED. 0 passed; 1 failed` | `logs/N-20-red.txt` |
| fix | `goal = 38.0` removed from the T4c row, one comment line added | — | `xtask/budgets/resource.toml` |
| green | same command | `test result: ok. 1 passed` | `logs/N-20-green-breakit.txt` |
| break-it | the goal put back | `T4c: the plan has no goal` · `FAILED`; restored, `diff -q` prints nothing | same |
| real run | `cargo xtask resource --check --out docs/plan/v6/baseline-raw` | `skip  T4c: not measured`, `ok    T4d: 54.45 MB (scenario size)`, `FAIL  T4a: 54.45 MB is above the hard gate 38 MB`, `exit=1` | `evidence/N-20-check.txt` |
| gates | fmt, clippy `-p xtask`, `cargo test -p xtask`, `cargo xtask comments` | `exit=0`, `exit=0`, `103 + 7 + 7 + 4 passed`, `ok (2087 files, 0 baseline exceptions)` | `logs/N-20-gates.txt` |

**Verdict: PASS.** **Why:** the test fails when the number is there and passes when it is not; the real check still treats T4c as "not measured", so no verdict of any run changes. **Assumed:** the 38.0 was never read by a verdict (T4c has no producer until R9-11). **Left open:** the `.app` size itself is C-03 / NOT VERIFIED (owner). F-01 is DONE with this row.

---

## P-04 · Harness: reduction rule of D16, matrix threads, min / median / max

**Criteria (plan card P-04, SP-5).** (1) T1a is reduced by D16 (a): the highest sample from +30 s to the end of the window. (2) The `idle-matrix` thread column is not 0 for any variant. (3) Every gate line of `--check` shows min, median and max.

**What the evidence says about the plan's premises.** Two of the three steps were already true in the code, so the tests are guards and their proof is the break-its below:
- *Step 2:* `gate_metrics` already took `max_of(footprint_30s … footprint_end)`, which is D16 (a). Nothing to change.
- *Step 1 / G-14:* the harness never had an empty column. `idle-matrix` samples at +100 s (`MATRIX_OFFSET`) and stores `threads_100s`, `threads_end` and `top_threads` per variant; `report.md` prints them. The "Threads at +30 s … 0" table of E-09 §5 was typed by hand from a key (`threads_30s`) that the matrix does not write. The plan allows "rename the column to the time it is sampled" as the smaller change: the E-09 table now carries a dated correction (`app-resource-baseline-release-macos.md` under §5) with the real medians 20 / 19 / 18 / 19.
- *Step 3:* new. `check` lines end with `; min a / median b / max c` when the results file holds both ends.

| Step | Command | Output (verbatim, trimmed) | File |
|---|---|---|---|
| tests first | `cargo test -p xtask --test resource` with the three new tests | the two guards `ok`; `check_prints_min_median_and_max_of_the_runs ... FAILED` (red: no spread printed) | `logs/P-04-red.txt` |
| green | same, with `Measured` and `{spread}` in `report.rs` | `test result: ok. 10 passed; 0 failed` | `logs/P-04-green.txt` |
| break-it 1 (the plan's): T1a takes the first settled sample | same | `left: Some(40.0) right: Some(48.0)` · FAILED; restored, `diff -q` silent | `logs/P-04-breakit.txt` |
| break-it 2: T1a takes the last sample | same | `left: Some(49.0) right: Some(74.0)` · FAILED; restored | same |
| break-it 3: the hard-gate line prints no spread | same | `check_prints_min_median_and_max_of_the_runs ... FAILED`; restored (a first attempt did not compile and is marked invalid in the log) | same |
| break-it 4: `record` forgets the threads | same | `idle_matrix_reports_threads_for_every_variant ... FAILED` (`left: None right: Some(10.0)`); restored | same |
| break-it 5: `record` writes the descriptor count as threads | same | `left: Some(40.0) right: Some(10.0)` · FAILED; restored | same |
| real run | `cargo xtask resource --scenario idle-matrix --runs 1 --window 10 --bin target-base/release/sharex-desktop` (the `$BASE` release build of `48df4d2a`) | `threads 20`, `19`, `19`, `19` at +100 s; `report.md`: `\| threads_100s \| 20.00 \| 20.00 \| 20.00 \|` and the same for the other variants; `exit=0`; no app process left | `logs/P-04-real-run.txt`, `evidence/P-04-matrix/`, `evidence/P-04-threads-column.txt` |
| gates | fmt, clippy `-p xtask --all-targets -D warnings`, `cargo test -p xtask`, `cargo xtask comments` | `exit=0`, `Finished`, `103 + 11 + 7 + 4 passed`, `ok (2087 files, 0 baseline exceptions)` | `logs/P-04-gates.txt` |

**Verdict: PASS** for criteria 1 to 3. **Why:** the D16 test fails both for "first" and for "last" and passes only for "highest"; the thread test pushes a real `ps -M` listing (10 threads, recorded from this Mac) through `record`, `results_json` and `render_report`, and fails when the count is dropped or replaced; the real run shows 19-20 where the report said 0.

**Not valid, and not used:** the CPU, wake-up and power figures of that real run. The quiet check of P-02 still fails (Finder at 62-82 % CPU), and the window was 10 s, not 60 s or 5 min. Only the thread counts and the footprints (which are not read for any verdict) are quoted. **Assumed:** thread counts do not depend on the quiet state. **Left open:** `cargo xtask ci` in full (N-04); N-22 (the `commit` field names the checkout, not the binary: this run's JSON says `9150aab3` for a `48df4d2a` binary).

---

## N-21 · Every timed launch gets an empty `HOME` (owner decision D25)

**Criteria.** The app that `cargo xtask resource` starts has `HOME` set to an empty folder of the run's own workspace; the seeded folders and perf variables are unchanged.

| Step | Command | Output (verbatim, trimmed) | File |
|---|---|---|---|
| red | `launch_env` extracted with the old four variables, test `a_timed_launch_runs_with_an_empty_home_of_its_own` | `a timed launch must set HOME` · FAILED | `logs/N-21-red.txt` |
| fix | `HOME=<workspace>/h` in `launch_env`; the workspace creates `h` | - | `xtask/src/resource/scenario.rs` |
| green | same test, whole file | `test result: ok. 11 passed` | `logs/N-21-green-breakit.txt` |
| break-it 1: `HOME` removed | same | `a timed launch must set HOME` · FAILED; restored | same |
| break-it 2: `HOME` is the real one | same | `"/Users/tam" must start empty` · FAILED; restored | same |
| real run | `ps eww -p <pid>` of the app the P-04 run started | `HOME=.../sx-resource-47740-0/h`, `SHAREX_PERSONAL_FOLDER=.../p`, `SHAREX_PERF=1`; the `h` folder was empty at +20 s | `evidence/N-21-launch-env.txt` |

**Verdict: PASS.** **NOT VERIFIED:** that the empty `HOME` removes the Keychain wait on a binary the OS has not seen (the P-02 break-it, which needs a new binary and a quiet machine). **Why this is a row of its own:** plan P-02 step 3 asks for the environment of "every timed run", but the harness set no `HOME`; the plan did not list that change (R10).

---

## P-02 · Measuring environment (DONE; the quiet check is waived by the owner, S1)

**Criteria (plan card P-02).** PF-1, 3, 4, 5, 13, 15, 17, 18 re-run and saved; a quiet check before measuring; the launch environment saved; one RR-2 `tray` launch reaches `tray_ready` without a dialog; the break-it with the real `HOME`.

| Step | Command / source | Result (verbatim, trimmed) | File | Verdict |
|---|---|---|---|---|
| PF-1, 3, 4, 5, 13, 15, 17, 18 | the commands of V6 section 13.1 | 24 of 24 tools; `screen_recording_granted=true`, `accessibility_trusted=true`; `displays=2` (2560x1440 + 1080x1920, scale 1.0); data volume 54 GiB free; nothing running; `sudo: a password is required` (expected, B-4: `kidwatch` replaces `fs_usage`); 198 commits since `e77f4460`; `trace (card, unit): 0 ids checked, 0 with gaps` | `evidence/P-02-pf.txt` | PASS (PF-15 is the known B-4) |
| quiet check | `ps -A -o pid,%cpu,comm`, `top -l N -s S -o cpu`, `ioreg HIDIdleTime`, `sample <Finder>` | FAIL at the first check and at all four sample sets of the later block: Finder 62-80 % (it is sizing folders), a VS Code renderer 6-20 %, a Chrome helper 5-8 %, WindowServer 7-11 % | `evidence/P-02-quiet.txt` | **FAIL**, then **waived by the owner** (S1, 2026-12-19: "continue with normal running OS, not need quite"); every measuring run now saves the machine load next to its numbers |
| launch environment | `launch_env` (N-21) + the RR-2 seed | `HOME` empty, four `SHAREX_*` variables, `-silent`, seed `SaveImageToFile` | `evidence/P-02-env.txt` | PASS |
| HEAD release binary | `CARGO_TARGET_DIR=~/sharex-rev5/target cargo build --release -p sharex-desktop` in a worktree at `35f4db7d` | `Finished release ... in 6m 22s`, `exit=0`; 49 884 096 bytes; no file under `apps/ crates/ features/` or `Cargo.lock` differs from HEAD | `logs/P-02-build-release.txt` | PASS |
| RR-2 `tray` launch | the recipe by hand, empty `HOME`, `SHAREX_PERF=1` | `main_entered +0.0`, `kernel_ready +37.9`, `tray_ready +432.1`, `ui_ready +432.3` ms; no dialog; `HOME` still empty; stopped by its own pid; `pgrep -x sharex-desktop` afterwards 0 | `evidence/P-02-rr2-tray.txt` | PASS (reaches `tray_ready` inside 1 s; the 432 ms is **not** a measurement: the machine was not quiet) |
| break-it (real `HOME`) | `HOME=$HOME SHAREX_PERF=1 SHAREX_PERF_FILE=<file> <fresh copy of the release binary> -silent` | not run: it raises a Keychain dialog on the owner's screen that needs the owner's click and asks for items of the login keychain (R13) | QUESTIONS S2 | **NOT VERIFIED** (command given) |
| break-it (real `HOME`), run after the owner's answer S2 "Run it now" | `p02_keychain.sh` (saved as `evidence/P-02-keychain-break-script.sh`): a fresh copy of the release binary, a throwaway personal folder, one launch with an empty `HOME` and one with the real `HOME`, 15 s each, stopped by pid; nothing typed or clicked | empty `HOME`: `tray_ready: +675.3ms`; real `HOME`: `tray_ready: +8735.7ms (the run waited 8 s of 15)`, `HIDIdle now: 0.2 s` (a person answered the dialog); after stop `pid alive: no`, `pgrep sharex: ''`, SecurityAgent processes 0 a few seconds later | `evidence/P-02-keychain-breakit.txt` | **PASS**: the check sees the Keychain wait (8.7 s against 0.7 s) |

**Verdict: PASS.** All PF lines pass or carry an owner answer; the quiet check and the environment files are saved; one RR-2 `tray` launch reached `tray_ready` in 432 ms without a dialog; the break-it showed the Keychain wait (+8 736 ms against +675 ms). **The quiet check itself FAILED and is waived by the owner (S1)**: the machine is a normal running OS (Finder, VS Code, Chrome), so every number from now on is a number *on a busy machine* and says so with the load beside it (`ps` top six before and after each run). The gates are not changed. **Assumed:** the empty-`HOME` launches (all timed runs) are the right conditions for the numbers; the real-Keychain wait is a separate cost the owner pays once per new build. **Left open:** which button the owner pressed on the dialog (not mine to know).

---

## P-05 · Four marks between `hotkey_pressed` and `overlay_first_frame` (DONE), with N-23 (DONE) and the finding N-25

**Criteria (plan card P-05, owner decision D20).** A region capture started by a hotkey writes `hotkey_pressed < hotkey_received < grab_started < grab_done < overlay_window_created < overlay_first_frame`; marks are static names, written only with `SHAREX_PERF=1`; the existing no-`/`-or-`=` test stays green; five intervals of 10 real presses are saved.

**Where each mark sits.** `hotkey_received`: the app subscribes to the hotkeys feature's `Pressed` event (an accepted press, not a held key). `grab_started` / `grab_done`: a capturer decorator (`apps/desktop/src/perf_marks.rs`, installed in `compose.rs`) around every full-size grab; a warm-up corner grab (`max_pixels`) writes none. `overlay_window_created`: the overlay's windows are built (`on_open`). `overlay_first_frame`: see N-23. The feature crates cannot name the app's trace, hence the decorator and the event.

**N-23 found on the way (R10: its own row, DONE in this commit).** Reading `features/domain/capture/src/ui/overlay.rs` showed that `overlay_first_frame` was written by `announce()` right after the windows were *built*, before any pass drew them, and `show_immediate` makes the OS window in a creation pass that draws nothing. So the old mark stopped before the window creation and the first draw: E-09's 246.7 ms for T3e was measured to a point too early (second dated note in the E-09 report). Fix: each window sets `drawn` inside its content closure; the host is told once per request when the first window has drawn.

| Step | Command | Output (verbatim, trimmed) | File |
|---|---|---|---|
| e2e test first | `cargo test --profile e2e -p sharex-desktop --features e2e --test app_lifecycle a_region_capture_writes_the_six -- --test-threads=1` on the unchanged app | `no \`hotkey_received\` mark in [... "[perf] +798.4ms hotkey_pressed", "[perf] +811.7ms overlay_first_frame"]` · FAILED | `logs/P-05-red-full.txt` |
| marks added, test green | same | `ok`; with the 1 ms gap rule added the same test ran **red** against the first placement (the end of the creation pass): `overlay_first_frame is only 0.2 ms after overlay_window_created` | `logs/P-05-green-full.txt`, `logs/P-05-red-gap.txt` |
| placement fixed (N-23), green | same, `--nocapture` | `the five gaps between the six marks, in ms: 0.5 \| 2.6 \| 0.2 \| 8.0 \| 17.1` · `ok` (fake hotkey and fake capture: **not** a measurement) | `logs/P-05-green-gap.txt` |
| unit tests of the grab marks | `cargo test -p sharex-desktop --lib perf_marks` | `a_full_size_grab_is_bracketed_by_its_two_marks`, `a_warm_up_corner_grab_writes_no_mark`, `a_refused_grab_writes_both_marks_and_keeps_its_error`: `3 passed` | `logs/P-05-unit.txt` |
| break-it, the plan's: `grab_done` removed | unit and e2e | unit: `left: ["grab_started"] right: ["grab_started", "grab_done"]` (2 tests red); e2e: `no \`grab_done\` mark in [...]` · FAILED; restored, `diff -q` silent | `logs/P-05-breakit-unit.txt`, `logs/P-05-breakit-e2e.txt` |
| break-it: warm-up guard removed | unit | `a_warm_up_corner_grab_writes_no_mark ... FAILED`; restored | same unit file |
| break-it: `grab_done` only on success | unit | `a_refused_grab_writes_both_marks_and_keeps_its_error ... FAILED`; restored | same |
| break-it: the first frame told again when the windows are built (old N-23 behaviour) | e2e | `overlay_first_frame is only 0.10000000000002274 ms after overlay_window_created` · FAILED; restored | `logs/P-05-breakit-e2e.txt` |
| the hotkey mark | the first e2e red run (the feature absent) is its break-it | `no hotkey_received mark` | `logs/P-05-red-full.txt` |
| suite | `cargo xtask e2e --suite app_lifecycle` | `test result: ok. 52 passed; 0 failed ... finished in 104.44s`; `E2E-REPORT.md` gained the row `a region capture writes the six capture marks in order ... pass ... 2026-12-19`; no app process left | `logs/P-05-e2e-suite.txt` |
| regression | `cargo test -p sx-feature-capture --all-features`, `-p sharex-desktop --lib`, `-p sx-feature-hotkeys` | `62 + 8 + 7 + 38 + 1 + 4 + 3 + 6` passed; `33 passed`; `15 + 1` passed; 0 failed | `logs/P-05-unit-regression.txt` |
| gates | fmt, clippy (`sharex-desktop`, `sx-feature-capture`, `--features e2e --test app_lifecycle`), `xtask comments`, `ui-rule`, `layers`, `boundaries` | `exit=0`, `Finished` x2, `ok (2088 files, 0 baseline exceptions)`, `ok (293 files)`, `ok (78 scanned)` x2 | `logs/P-05-gates.txt` |
| real run, tray state (RR-2 `tray`, RR-5 x10) | `p05_run.sh` (scratchpad copy in `evidence/P-05-run-script.sh`): empty `HOME`, save-only seed, `-silent`, 12 s settle, then `inject 18 ca` (region capture, saves nothing) x10; Escape only when `lsappinfo` says the frontmost pid is the app's own, else stop by pid and relaunch | all 10: `windows_during=3 frontpid=<app pid> dismissed_by=escape windows_after=1`; `pgrep -x sharex-desktop` afterwards: empty; files saved: 0 | `evidence/P-05-real-run.txt`, `P-05-perf-marks.txt` |
| the five intervals, 10 presses | `p05_parse.py` over the marks | `pressed→received` 100.6 / **101.4** / 101.6 ms (min / median / max); `received→grab_started` 2.1 / 3.1 / 3.4; `grab` 77.3 / 87.4 / 92.1; `done→window_created` 60.2 / 65.5 / 79.1; `created→first_frame` 135.4 / 140.5 / 152.5; **T3e total 386.9 / 397.6 / 415.7 ms** | `evidence/P-05-t3e-split.txt` |
| second pass, same state (EC12) | same script | total **375.3 / 389.5 / 398.0 ms**; `pressed→received` 101.0 / 101.4 / 101.5. p50 differs by 2.0 % (rule: within 10 %) | `evidence/P-05-real-run-2.txt`, `P-05-t3e-split-2.txt` |
| A/B, same binary, main window **open** (launch without `-silent`) | same script with `LAUNCH_ARGS=""`, 6 presses | `pressed→received` 0.3 / 0.4 / 0.5; `done→window_created` 10.0 / 10.5 / 11.1; `created→first_frame` 20.0 / 22.2 / 25.4; **total 109.0 / 113.0 / 118.5 ms** | `evidence/P-05-real-run-window-open.txt`, `P-05-t3e-split-window-open.txt` |
| no counters in the release binary | `strings $BIN \| grep -c app.counters` on the release of `4adcb05f` (49 884 128 B) | `0`; each of the six mark names occurs once in the binary | `evidence/P-05-strings.txt` |
| machine load (owner decision S1: measure on the normal OS) | `ps -A -o pid,%cpu,comm -r` before and after each run | busy in all three runs: Finder 22 to 72 %, a VS Code renderer 5 to 84 %, WindowServer 10 to 55 %, Chrome 46 % once; `loadavg` 2.6 to 3.5 | the `#` lines of each `P-05-real-run*.txt` |

**Verdict: PASS** (all of the card's "Done when": the marks, the order test, the suite, `app.counters` absent, and the five intervals of 10 real presses in `evidence/P-05-t3e-split.txt`, reproduced by a second pass). **The measured T3e is a FAIL against the gate, as an observation:** in the tray state `hotkey_pressed → overlay_first_frame` is **p50 397.6 ms (pass 2: 389.5 ms)** against a hard gate of 150 ms and a goal of 100 ms (V6:192). The gate verdict is C-01's; nothing was changed to make it fit (R7).

**What the five intervals say (the point of the card).**
1. **`pressed→received` is 101 ms on every press** (spread 1 ms in 20 presses). A load effect would not be that flat: it is a fixed delay between the OS callback and the event on the bus. In the open-window A/B the same interval is 0.4 ms, so it is tied to the **hidden root window**: the sink posts to the kernel inbox, and the waker is `ctx.request_repaint()` on the root context (`crates/ui-kit/src/waker.rs`, `repaint.rs`); with no visible root window the post is drained only at the next frame the loop runs.
2. With the window hidden, **every later hand-off is slower too**: `done→window_created` 65.5 ms against 10.5, `created→first_frame` 140.5 ms against 22.2. The grab itself does not depend on the state (87.4 ms against 78.9, within the machine's noise).
3. So of the 390 to 398 ms in the tray state, about 100 ms is the wake-up, about 200 ms is waiting on frames of a hidden root, and about 87 ms is the grab of two displays (the target of K-01). With the main window open the total is 113 ms: inside the hard gate and 13 ms over the goal.
4. **This is a hypothesis, not a proven cause** (the A/B changes one thing, the window state, but I did not read eframe 0.37's redraw handling: the registry copy here is 0.31.1 and `Cargo.lock` pins 0.37.0). It is recorded as row **N-25**, owned by U-21 (B8, overlay from Down), whose plan line says the P-05 marks choose the ladder rung.

**Why PASS holds.** The marks are written by the real release binary: each press wrote 7 lines (six names plus the second display's `overlay_window_created`), in order, with no file saved and no process left. The number reproduces (2.0 %). The A/B differs from the main run only in the window state. **Assumed:** the first `overlay_window_created` of a press is the first display's window, and `overlay_first_frame` is written once per request after a window drew content (N-23). **Not done and why:** the full-screen key (RR-5's own example, keycode 19) was not used: it would write a picture of the owner's screen to disk and T3e needs only the overlay. The Keychain dialog check of P-02 was not repeated here (P-02, S2). **Deviation from the plan, owner's choice S1:** the machine was not quiet; the load is quoted above and in each run file.

---

## U-10 · X1 budgets and CI job (E-33) (DONE; the GitHub run is NOT VERIFIED, as the card says)

**Criteria (plan X1 / row E-33).** (1) `xtask/budgets/resource.toml` has one row per §1.2 id, each with a `scope` (`ci` or `local`). (2) `--check --scope ci` fails only for `ci` rows; a `local` row only warns; without `--scope` every row is enforced. (3) A job `resource` in `bench.yml` runs on a pull request that touches `crates/**` or `apps/**`. (4) A deliberate +3 MB in the binary (red check, not committed) makes the check fail.

**Scope of each row** (typed in the test from X1's list "binary size, footprint of S0 and S0', thread count, frame counts, wake-ups; latency gates are local"): `ci` = T1a, T1b, T1c, T1d, T1e (footprints), T2b (wake-ups), T2c (frames), T2d (threads), T4a, T4b-gzip, T4b-xz, T4c, T4d (size). `local` = T2a (CPU share), T3a to T3f (latency, CPU time): the list does not name them, so they only warn in CI. This is my reading of the list, written in the test and in the budgets file header; one word per row flips it.

| Step | Command | Output (verbatim, trimmed) | File |
|---|---|---|---|
| tests first, against a stub that ignores the scope | `cargo test -p xtask --test resource` | `a_ci_scope_row_fails_the_job_and_a_local_scope_row_only_warns ... FAILED`, `a_row_without_a_scope_is_local ... FAILED`, `every_gate_row_has_the_scope_of_plan_x1 ... FAILED` (`left: None right: Some("ci")`) | `logs/U-10-red.txt` |
| green | `cargo test -p xtask` | `103 + 14 + 7 + 4 passed` | `logs/U-10-green.txt` |
| break-it 1: every row enforced | same | 2 tests FAILED (`left: 1 right: 0`); restored, `diff -q` silent | `logs/U-10-breakit.txt` |
| break-it 2: a row without a scope counts as `ci` | same | `a_row_without_a_scope_is_local ... FAILED`; restored | same |
| break-it 3: a `ci` row never fails | same | `a_ci_scope_row_fails_the_job... FAILED` (`left: 0 right: 1`); restored | same |
| break-it 4: `T3e` made a `ci` row in the file | same | `every_gate_row_has_the_scope_of_plan_x1 ... FAILED` (`left: Some("ci") right: Some("local")`); restored | same |
| real run 1 | `cargo xtask resource --scenario size --bin <release of 4adcb05f>`; `--check --scope ci`; `--check` | `49884128 B (49.88 MB), gzip 21807498 B, xz 14570540 B`; both checks: `FAIL T4a 49.88 > 38`, `FAIL T4b-gzip`, `FAIL T4b-xz`, `ok T4d`, `exit=1` | `logs/U-10-real-run-1.txt` |
| real run 2 (the red check) | scratch budgets (T4d ratchet 49.885 MB, the three hard size rows `local`): the real binary, then the same binary with 3 MB of zeros appended | A: three `warn ... scope local: only a warning in this job`, `ok T4d`, `exit=0`. B: `53.03 MB`, `FAIL  T4d: 53.03 MB is above the ratchet 49.885 MB + 0.1 MB`, `exit=1` | `logs/U-10-real-run-2.txt`, `evidence/U-10-run/` |
| real run 3 | `--check --scope ci` on E-09's own results | `warn  T3a: 265.97 ms is above the hard gate 200 ms (...; scope local: only a warning in this job)`, T3b, T3f the same | `logs/U-10-real-run-3.txt` |
| job and doc | `bench.yml` parsed with Ruby and Python YAML; `docs/architect.md` section 16 | `jobs: ['budget', 'resource']`, `on: workflow_dispatch, schedule, pull_request`; the old `budget` job is guarded with `if: github.event_name != 'pull_request'` | `.github/workflows/bench.yml` |
| gates | fmt, clippy `-p xtask`, `cargo test -p xtask`, `xtask comments`, `xtask deny` | `exit=0`, `Finished`, `103 + 14 + 7 + 4 passed`, `ok (2088 files, 0 baseline exceptions)`, `bans ok, licenses ok, sources ok` | `logs/U-10-gates.txt` |

**Verdict: PASS** for criteria 1, 2 and 4; criterion 3 is written and parses but **NOT VERIFIED**: the job has not run on GitHub (nothing is pushed). Command for the owner: open a pull request that touches `apps/` or `crates/` and read the `resource` job of `bench`. **Owner question S4 (QUESTIONS.md section D):** the job is red on arrival with the real budgets file, because the gates it enforces are the ones you decided to keep as FAIL. **Assumed:** the hosted runner has no Keychain dialog (the harness launches with an empty `HOME`, N-21) and runs the tray idle state without Screen Recording. **Not changed:** the T4d ratchet number (yours to set).

---

## N-22 · The results file names the commit of the binary (DONE), found by P-04, needed by P-06

**Criteria.** (1) `cargo xtask resource --scenario <s> --commit <id>` writes `<id>` as `commit` in the results JSON and in `report.md`, and does not ask git. (2) Without the flag the label is the checkout's HEAD, as before. (3) A label that is not a plain id (empty, a space, `../x`, a quote, `$(id)`, longer than 40) is refused with an error that names `--commit`, and nothing is written. Owner question S3 (recommended option (a), taken; (b) stays open for the owner).

| Step | Command | Output (verbatim, trimmed) | File |
|---|---|---|---|
| tests first, against a stub that ignores the flag | `cargo test -p xtask --test resource` | `a_commit_flag_labels_the_run_with_the_commit_of_the_binary ... FAILED`, `a_commit_label_that_is_not_a_plain_id_is_refused ... FAILED`; `without_the_commit_flag_the_label_is_the_head_of_the_checkout` passes (a guard) | `logs/N-22-red.txt` |
| green | `cargo test -p xtask` | `103 + 17 + 7 + 4 passed` | `logs/N-22-green.txt` |
| break-it 1: the flag ignored | same | 2 FAILED; restored, `diff -q` silent | `logs/N-22-breakit.txt` |
| break-it 2: no check of the characters | same | `a_commit_label_that_is_not_a_plain_id_is_refused ... FAILED`; restored | same |
| break-it 3: no length limit | same | the same test FAILED (41 characters accepted); restored | same |
| break-it 4: git asked even with the flag | same | `a_commit_flag_labels_the_run_with_the_commit_of_the_binary ... FAILED` (the test's `head` panics); restored | same |
| real run | `cargo xtask resource --scenario size --bin <$BASE build of 48df4d2a> --commit 48df4d2a` from the checkout at `da702aad` | `commit in the results: 48df4d2a`; report.md: `commit \`48df4d2a\`, macOS 27.3, Apple M1, 1 run(s)`; without the flag `da702aad`; with `--commit "a b"`: `--commit: \`a b\` is not a plain id (...)`, `exit=1; files written: 0` | `logs/N-22-real-run.txt` |
| gates | fmt, clippy `-p xtask`, `cargo test -p xtask`, comments, deny | `exit=0`, `Finished`, `103 + 17 + 7 + 4 passed`, `ok (2088 files, 0 baseline exceptions)`, `bans ok, licenses ok, sources ok` | `logs/N-22-gates.txt` |

**Verdict: PASS.** **Why the evidence supports it.** The real harness, run from a checkout whose HEAD is not the binary's commit, writes the commit it is given; the three tests fail when the flag, the character check, the length limit or the lazy git call is removed. **Assumed:** the person passes the right id (the harness cannot read it from the binary, which is option (b)). **Left open:** P-06 must pass `--commit` for every `$BASE` and HEAD run; a run without it is still labelled with the checkout's HEAD.

**Addendum to U-10, 2026-12-19 (owner answer S4, "only no-regression rows"):** `T4a`, `T4b-gzip`, `T4b-xz` moved from `ci` to `local` in the budgets file (and in the scope test, with the owner's answer quoted there). Test red first (`logs/S4-red.txt`: `left: Some("ci") right: Some("local")`), green after the file change (`logs/S4-green.txt`, `103 + 17 + 7 + 4`), real run on the release binary of `4adcb05f` in a folder that holds only its own `size.json`: `--check --scope ci` gives three `warn ... scope local: only a warning in this job`, `ok T4d`, `exit=0`; without a scope the same file gives `FAIL T4a`, `FAIL T4b-gzip`, `FAIL T4b-xz`, `exit=1` (`logs/S4-real-run.txt`). **What this shows and does not show:** the CI job is no longer red on arrival; but `T4d` has no ratchet number, so the +3 MB copy also passes (`exit=0`): the job guards nothing on size until the owner runs `--update-ratchet`. The first run of the real check on this evidence folder read the padded copy as well (the check reads every results file of a folder) and printed 53.03 MB: the padded copy now lives in `evidence/U-10-run/padded/` and `logs/S4-green.txt` carries a note.

## N-18 · The size ratchet T4d has a number (DONE)

**Criteria.** Owner answer ("approve your suggest", 2026-12-19): run `--update-ratchet` on the release build of `4adcb05f` and commit the number. The same build passes `--check --scope ci`; the build + 3 MB fails on `T4d`.
**Command and output** (`logs/N-18-ratchet.txt`): `xtask resource --scenario size --bin <release 4adcb05f> --commit 4adcb05f --out evidence/N-18-ratchet --update-ratchet` printed `the size ratchet of xtask/budgets/resource.toml is now 49.885 MB`; `git diff -U0` shows exactly one added line, `ratchet = 49.885`. `--check --scope ci` on this build: `ok T4d: 49.88 MB`, three `warn … scope local`, exit 0. On `evidence/U-10-run/padded` (+3 MB): `FAIL T4d: 53.03 MB is above the ratchet 49.885 MB + 0.1 MB`, exit 1. All tests green after the change (`logs/N-18-tests.txt`: `103 + 29 + 2 + 7 + 4`).
**Verdict: PASS** (commit `e5ab276a`). **Assumed:** the hosted runner builds the same size within 0.1 MB. **Left open:** the first GitHub run decides that (NOT VERIFIED, needs a pull request that touches `apps/` or `crates/`).

## N-26 · `soak-35` phases and raw sample files (code DONE, real run queued)

**Criteria (P-07 step 1 needs them).** `--phase both|captures|editor` selects the steps; a half soak writes `soak-35-<phase>.json` (it cannot replace the gate file); S0 and S0' each save the raw `footprint -p` and `vmmap -summary` text under `soak-samples/`.
**Method.** Tests first (`logs/N-26-red.txt`: 6 of 23 failed), code, green (`logs/N-26-green.txt`: `103 + 23 + 7 + 4`), five break-its (`logs/N-26-breakit.txt`): editor half still captures, half soak writes the whole-soak file, vmmap full listing (**the first try stayed green, so the test was weak; I added "no `Non-writable regions`" and it went red**), shared file names, flag ignored on another scenario. Commit `843a213c`.
**Verdict: PASS for the code; the real run with the e2e app is NOT VERIFIED** (it counts only on a quiet machine, S5): `cargo xtask resource --scenario soak-35 --phase editor --runs 1 --bin <e2e>` (queued as `n26-soak-editor`). **Finding:** no budgets row reads `growth_mb`, so the e2e soak is a relative check; T1c is judged on the real release soak (RR-12).

## N-27 · Measurements count only in a quiet environment (owner answer S5) (code DONE, quiet path queued)

**Criteria.** Every `cargo xtask resource` scenario except `size` reads `top -l 2 -s 3` and measures only when no other process (not this harness, not `top`) uses more than 5 % of a CPU; otherwise NOT VERIFIED, exit code 3, no results file. `--quiet-check` only reads the machine.
**Method.** `quiet.rs` (parser of the last `top` sample, message, `require_quiet`, `status`), the gate in `run`, exit code 3 in `main.rs`, the CI `idle-real` step turns exit 3 into a warning. Tests first: `logs/N-27-red.txt` (6 unit tests on a **real** `top` output, plus the real-binary test against a real busy `yes` process), green `logs/N-27-green.txt` (`103 + 29 + 2 + 7 + 4`), then `--quiet-check` (`logs/N-27b-*.txt`). Eight break-its are red (`logs/N-27-breakit.txt`; **one did not apply the first time, its search text occurred twice, and was redone**). Commits `70a45c51`, `56606fef`.
**Real run on the machine as it was** (`evidence/N-27/N-27-real-run.txt`): `idle-real` printed `NOT VERIFIED … Finder (pid 801) 67.7 %, Code Helper (Ren (pid 84592) 19.6 %, WindowServer 18.3 %, kernel_task 11.3 %, Code Helper 5.8 %`, exit 3, no results folder; `size` ran and wrote `size.json`.
**Verdict: PASS for the busy path; the quiet path of a real scenario is NOT VERIFIED** until a quiet machine runs `cargo xtask resource --scenario idle-real --runs 1 --window 30` (queued as `n27-quiet-path`). **Left open:** the check runs once at the start of a scenario, so a burst in the middle of a 20-minute run is not caught (the P-06 driver saves the load before and after each scenario).
**Effect on earlier work:** the HEAD pass of P-06 (20:21 to 22:24) and the stopped BASE pass 1 were taken on a busy machine (load average 8 to 20 at the start); by S5 they are information, not gate results.


## F-04 · Icon buffers at start (DONE as recorded; the value is NOT VERIFIED: the spec has none)

**Criteria (plan §5.2 F-04).** Record the transient icon buffers; build a fix only if the owner asks (D27). **Owner answer:** Q-D27 = "(b) record only" (dialog 2026-12-19, `QUESTIONS.md`).
**What is recorded.** Evidence G-26 (plan §2): at start the app allocates **5 to 11 transient buffers of 1,048,576 to 1,048,592 B (1 MiB each)** (E-05 table row "1,048,576 to 1,048,592 … 5 to 11"), from `render_logo`, `dock_icon`, `to_winit_icon` and `set_title_and_icon_mac`. No spec value exists for them (V6 has no gate for icon buffers; T1a is the total), so there is nothing to verify them against.
**Verdict: NOT VERIFIED** for any threshold (the plan's own Expected for this card); the card's work, the record, is done. **What was not done:** no code was read or changed, no buffer was measured again (a measurement would count only on a quiet machine, S5). **Left open:** if the owner wants the buffers removed, a new card with a spec value is needed; the share of the T1a footprint they hold is also not measured here.

## N-28 · The e2e cases that measure the app are quiet-only (owner answer S5) (code and normal run DONE, quiet run NOT VERIFIED)

**Criteria.** The five e2e cases that measure the running app (`idle_release`: footprint after 35 captures and after 5 editor sessions; `idle_frames`: frames after the start and during a toast; `capture_overlay`: the overlay within 150 ms) carry `#[ignore = "quiet environment only (row N-28): run it with `cargo xtask e2e --quiet --suite <suite>`"]`. A normal run reports them as ignored, never as passed; `cargo xtask e2e --quiet` runs exactly these after the same quiet check as N-27 and answers NOT VERIFIED (exit 3) on a busy machine. Thresholds are unchanged.
**Method.** Tests first (`logs/N-28-red.txt`: 3 of 10 failed): the flag selects only quiet suites, the run arguments are `--ignored --exact <names> --test-threads=1`, and a scan test compares the list `QUIET_ONLY` with the real `#[ignore]` lines in the sources (it also checks that each reason names its command). Green `logs/N-28-green.txt` (`106 + 29 + 4 + 7 + 4`). Break-its (`logs/N-28-breakit.txt`): a case loses its mark, the run drops `--ignored`, `--quiet` selects every suite, `e2e --quiet` skips the quiet check: all red. **The last one first hung for 631 s** (my test had no time limit and the broken command built and ran a real suite); I stopped that process tree by pid, gave the real-binary tests a 60 s limit with a process-group kill and a guard that stops the busy `yes` fixture even when an assertion fails, and redid it: red in 60 s with `did not answer within 60s: it ran past the quiet check`.
**Real run, normal mode** (`logs/N-28-e2e-normal.txt`, `cargo xtask e2e --suite idle_release --suite idle_frames --suite capture_overlay`): `capture_overlay` `30 passed; 0 failed; 2 ignored` (one of them is the old "no controllable cursor" ignore, the other is the latency case), `idle_frames` and `idle_release` `0 passed; 0 failed; 2 ignored` each, every ignore says `quiet environment only (row N-28)`; `E2E-REPORT.md` was rewritten by the run (the latency row now reads `not run`).
**Verdict: PASS** for the mechanism; **the five measurements are NOT VERIFIED** on this machine until a quiet one runs `cargo xtask e2e --quiet` (their last passing result is 2026-12-18 for the latency case and 2026-12-19 for the frame cases in the old report). **Not covered by the mark** (and why): `w3_mac_jobs` `StopUploads` (a 5 s functional limit, not a performance number), the `app_lifecycle` upload-gap asserts (a deliberate delay), `crates/platform/tests/large_alloc.rs` (it reads the footprint of a test process, deterministic, not an app run). Say so if you want any of them quiet-only too.

## U-01, U-04, U-07, U-08 · CHECK cards (DONE, no change in HEAD)

**Criteria.** The plan marks these four "CHECK expected: DONE, no change": the earlier work (E-24, E-28, E-31, E-32) is in HEAD and nothing new is asked.
**Method.** Read the handoffs' state tables and HEAD, run the one named test that is cheap. **U-01 (Z2):** `Cargo.toml` `[profile.release]` is `codegen-units = 1`, `lto = "fat"`, `strip = true`, each with its reason (commit `482e40c0`); today's release build is **49,884,128 B** against **49,867,568 B** in the E-24 table (16 KB newer code); `cargo test -p sx-platform --lib a_panicking_sink` printed `1 passed` (`logs/U-01-check.txt`); the plan names `crates/platform/tests/panic_boundary.rs`, which does not exist: the proof is that test in `hooks.rs` plus `crates/platform/examples/panic_boundary.rs` (drift recorded). **U-04 (G3):** E-28 measured memory hints at 0 MB and the power preference at +2 MB (power 0), kept neither; HEAD has neither. **U-07 (Z3), U-08 (Z4):** E-31 and E-32 analysed each item and found no measured saving (skia features need a prebuilt or a source build, `rxing` at most 0.3 MB, script fonts about 0.3 MB, the emoji table is D13b).
**Verdict: PASS (DONE, no change) for all four.** **Not re-run:** the break-it of U-01 (the `panic = "abort"` build, E-24 section 3: a failing example), because it rebuilds every dependency; its command is `RUSTFLAGS="-C panic=abort" cargo run -p sx-platform --example panic_boundary`. T1d (U-04) and T4a (U-07, U-08) are not re-measured here: T1d is a measurement (quiet-only, S5) and T4a is **FAIL at 49.88 MB against 38**, reported as decided in D13b.

## K-01 · A display grab holds one full frame (code, unit tests and e2e DONE, quiet real runs NOT VERIFIED)

**Criteria.** `cg_image_to_rgba` copied the OS bytes (`to_vec`), converted them into a second `Vec`, and `Arc::from` copied that into a third buffer. A 1080p grab must hold one frame (8,294,400 B) of Rust-side bytes at its peak instead of three, with the same pixels.
**Method.** Tests first (`logs/K-01-red.txt`): a counting global allocator (gated per thread, so other tests do not count) measures the peak of one grab of a 1920×1080 picture; `a_grab_allocates_one_frame` was **red: 24,883,216 B held for a frame of 8,294,400 B**. Two pixel tests were written to be green in both versions: a 3×2 BGRA picture with 4 padding bytes per row, expected RGBA written out by hand, and a translucent premultiplied pixel (50, 25, 0, alpha 100 → 128, 64, 0, 100, worked out by hand). Change: the OS bytes are read in place and `frame::rgba_image_from_rows` writes the converted pixels straight into the `Arc<[u8]>` the picture keeps (`to_rgba` and the new function share one loop, `convert_rows`). Green `logs/K-01-green.txt`: `76 passed; 0 failed`, peak = one frame.
**Break-its** (`logs/K-01-breakit.txt`, each restored, diff identical): the `to_vec` back → allocation test red (16,588,816 B); `Arc::from` of a `Vec` back → red (16,588,816 B); red and blue swapped → 4 tests red; straightening off → the translucent test red (`[50, 25, 0, 100]` instead of `[128, 64, 0, 100]`). One attempt did not apply (rustfmt had split the line my search text expected); I noticed from the "NOT APPLIED" line, redid it with the real text, and noted it in the log.
**Gates.** `cargo fmt --check`, `clippy -p sx-platform --all-targets -D warnings`, `cargo xtask comments` (2 findings fixed by adding comments), `cargo xtask deny`: ok. **E2E** (`logs/K-01-e2e.txt`, `cargo xtask e2e --suite capture_kinds --suite pipeline_capture_flags --suite pipeline_flows --suite pipeline_windows`): 4 suites, 39 results, **37 passed, 2 ignored (pre-existing), 0 failed**, exit 0; `E2E-REPORT.md` updated by the run.
**Verdict: PASS** for the allocation and the pixels. **NOT VERIFIED (quiet machine only, S5):** the real peak (RR-13), the capture with the P-05 marks (RR-5) and the idle-real footprint with two displays: `cargo xtask resource --scenario idle-real --runs 1 --window 30`. The plan's `--visual` suites were not run (they compare screenshots and need a clean display: `cargo xtask e2e --visual`).

## U-05 · G4 no frames while occluded (E-29, N-17) (measured FAIL on the real app, attempt 1 of 2; owner question S6)

**Criteria.** V6 G4: "hidden or fully occluded windows request no frames", accept "0 frames while occluded (`ui.inspect` counter, `-NSAppSleepDisabled YES`)". The plan's way to cover the window is Finder; I used the repo's own `tests/e2e/support/occluder.swift` instead: a solid window of a separate process (layer 1000, no focus taken) drawn over the app's own window and nothing else on the owner's screen.
**What was built (code and tests, verified).** `idle_frames::a_window_covered_by_another_app_draws_no_frames` (quiet-only, `#[ignore]` with its command; in `QUIET_ONLY`, so the list-against-sources test covers it: red `logs/U-05-list-red.txt`, green `U-05-list-green.txt`). The case holds an upload open for 60 s (mock host `delay`), reads the counter 5 s in view (needs at least 3 passes, after a 3 s settle, so only a sustained stimulus counts), puts the cover over the window (rectangle from the window's own `window.state`, 4 points more on each side and 80 below), waits 2 s, reads 5 s under the cover (must be 0), removes the cover and reads 5 s again (must be at least 3: the app is alive). To make this possible the control bridge's `window.state` of the main window now also reports `x y width height` (it had only title, visible and topmost), `occluded` (what the OS told egui), `passes` (the main window's own count; `ui.inspect` adds every window's) and `windows` (name, title, occluded, `repaint_ms` of each window the bridge has seen). One unit test, `window_state_of_the_main_window_says_where_it_is`, was written red first (`logs/U-05-bridge-red*.txt`: 5 red runs, one per field) and is green (`U-05-bridge-green5.txt`, `11 passed` in the crate; `channel` 17 passed). **Break-its** (`logs/U-05-bridge-breakit.txt`): x dropped, `occluded` dropped, total passes instead of the root's, `repaint_ms` dropped, the window list emptied: each turns the test red, each file restored identical. The case's own guard: with no held upload (`delay: None`) it fails at the in-view reading with "the held upload draws nothing, so a quiet window under a cover would prove nothing" (`logs/U-05-breakit-control2.txt`; the first version of the guard passed that reading on the transient passes of a finishing upload and failed only at the last one, so I added the 3 s settle and redid it). The mistakes on the way, all fixed and recorded in the logs: an assumed 10 frames a second (measured: one frame, three passes, every 1005 ms), `app.windowshot` does not exist for the main window, a type slip, and a search text that rustfmt had re-wrapped (the "ok" it printed was the unchanged test).
**Real result (information only: the machine was busy, S5).** `logs/U-05-run10.txt`: **FAIL, 15 passes in 5 s with the window covered, 5 of them the main window's own**; the control readings pass (in view 5 s ≥ 3; back after the cover 5 s ≥ 3). Geometry is not the cause: the window list taken every second during run 6 (`logs/U-05-windows.txt`) has the app's window at x 90, y 600, 900 × 752, layer 0 and the cover at x 86, y 596, 908 × 800, layer 1000, for 6 s. The OS side works: a standalone window (`logs/U-05-os-occlusion.txt`; my first attempt was discarded because the cover left the title bar in view) is told `visible=false` at all three cover levels and `visible=true` when the cover goes. What the app showed over runs 5 to 10: `occluded` true in runs 7, 8 and 10, null in runs 5, 6 and 9, so the OS tells the app about the cover in some runs only (unexplained, row N-29). In the runs where it was told, the pass still ran, because **eframe 0.37 skips a hidden window's pass only if none of its child windows counts as visible** (`wgpu_integration.rs:703`, `is_viewport_or_descendant_visible`, which treats "never told anything" as visible) and the window list shows two such children, the parked `dialog` and `toast` windows (`occluded: null`, no repaint request of their own). The main window itself asks to be drawn again every 1000 ms (`repaint_ms: 1000`), which keeps the loop alive; the source of that request is not found (not the 100 ms progress loop; N-29).
**Verdict: FAIL** for the accept line (measured, with a case that is red for a stated reason), **not a test artefact** (cover verified in place, control readings pass, the break-it fails where it should). **State: BLOCKED-BY Q-D28.** Nothing in the shell can make eframe skip the pass while a parked window exists; the plan's own E-42 says G4's occlusion proof is run again in B4c, and B8 (U-21) removes the parked windows. **Not verified:** that a fix in the shell (no own timers or wake-ups while hidden) would reach 0 (it depends on the OS telling the app, 3 of 6 runs here, and it would leave a stale frame after uncovering). **Quiet run:** `cargo xtask e2e --quiet --suite idle_frames` (the case is quiet-only like the other frame counters). **Noticed on the way:** the five `crates/control/tests/channel.rs` cases that wait for the UI to settle fail when run in parallel under `taskpolicy -b` on a loaded machine ("settle timed out; still busy: ui") and pass at normal priority with one thread (17 passed): the same family as the known `control.rs` settle flake, not changed by this work (`logs/U-05-channel-check.txt`). **E2E-REPORT:** the `idle-frames` section was fixed (its table sat at the end of the previous section, so every run appended duplicates); a second run changes nothing.

## U-06 · C5 low QoS (E-30) (read, not built: BLOCKED-BY owner question S7)

**Criteria.** V6 C5: CPU pool at `QOS_CLASS_UTILITY`, I/O pool and watcher at `QOS_CLASS_BACKGROUND`, the UI thread and the capture path user-interactive; accept: `top` power not above today's on a 4K capture + upload run, capture latency not worse than +5 ms; "drop the card if P1 shows no `top` power difference".
**What I checked before writing code** (`grep`, no run): `Pool::Cpu` has **0** users outside tests and `examples/pool_bench.rs`; `capture.run`, hotkeys, recovery, uploads (`StepExecutor::pool` defaults to `Pool::Io`), FFmpeg, update, history and watch folders are all `Pool::Io` jobs. So the card's two lines cannot both hold on a per-pool class: the CPU pool is empty in the app, and the I/O pool carries the capture path. Applying BACKGROUND to the I/O pool would put the capture grab at the lowest class, against the T3e 150 ms target; the only reading that satisfies both is a class per job (about 25 job definitions). Worker threads inherit the class of the thread that creates them (the UI thread, user-interactive), so today's workers are not low.
**Verdict: NOT STARTED as code, BLOCKED-BY Q-D29 (S7).** Nothing was changed. Both accept lines are measurements (S5: quiet machine only); the commands, once a prototype exists, are the P-06 `idle-real` pass plus a `top -stats power` read around a 4K capture + upload run on a quiet machine. Recommended answer: measure first with a throwaway prototype, build per job only if `top` shows a difference.

## U-12 · B2 ShellCore / ShellUi (E-35) (code, core tests, shell tests and 14 e2e suites DONE; the other e2e and visual suites NOT VERIFIED)

**Criteria (V6 B2).** A new crate `sx-shell-core` holds what the frame loop does that is not drawing (job pump, intents, toast, dialog and progress models, which windows are open and when each closed, quit) and speaks to the UI through `UiRequest` / `UiEvent`; `egui` is not in its tree; `crates/shell` keeps drawing and behaves as before; `crates/shell/tests` pass **unedited**; the architect crate table is updated in the same commit.

**Method.** Tests first (`logs/U-12-red.txt`): the three named tests in `crates/shell-core/tests/core.rs` were red twice (the crate was in no layer, `layers` red; then the tests did not compile, no `ShellCore`). After the core existed the first run was red a third time for a reason of mine: the main window is open from the start, so a UI is asked for it first (`WantWindow(Main)`) and my three tests had left that request out; the tests were corrected to name it, the core was not changed (stated in the log). Then the move: `kinds`, `viewports`, `intents`, `prompts`, `toasts`, `progress`, `host` went to the core with `git mv`; `menus` is split (rows in the core, key parsing in the shell, `pub use` keeps `sx_shell::menus::MenuRow`); `Shell` became the core plus egui glue: the frame's logic runs in `ShellCore::logic(&mut dyn UiSide)`, and `crates/shell/src/side.rs` answers what the core needs of the toolkit (shortcuts, clipboard, the windows whose content wants to be open, the release of a closed window). Every old path (`sx_shell::intents`, `::kinds`, `::prompts`, `::toasts`, `::progress`, `::host`, `::viewports`, `QuitIntent`, `SHELL_EN`) still resolves through re-exports, so no other crate and no test was edited. The old `shown_parked` set became the core's *acknowledged* set: a window request is a **change** (a kind that was shown is not asked for again), held back while the UI is down, and asked for again after `UiEvent::UiDown`; the shell takes the parked-window changes from `ShellCore::take_requests_for` with the same filter it used before.

**Evidence (all from real runs).**
- Core tests: `crates/shell-core/tests/core.rs` 3 passed (`a_job_runs_to_completion_with_no_ui`, `wanting_a_window_emits_one_request_and_closing_it_starts_the_idle_clock`, `a_task_that_finishes_with_the_ui_down_queues_one_toast_request`). `cargo tree -p sx-shell-core -e normal | grep -c egui` → **0** (also with dev dependencies; the shell's own tree → 8, the control).
- **Shell tests, unedited** (`git status crates/shell/tests` empty): 148 tests in 13 binaries, all passed (`logs/U-12-shell-tests.txt`: 151 passed with the core's 3, 0 failed).
- The 24 feature crates that depend on the shell: 274 test binaries, **1823 passed, 0 failed, 7 ignored** (`logs/U-12-dependents.txt`).
- Gates: `cargo fmt --check` ok; `cargo clippy --workspace --all-targets -D warnings` ok (`logs/U-12-clippy.txt`); `xtask layers, boundaries, contracts, duplicates, comments, ui-rule, settings-readers, resource-rules, i18n, deny, orig-check, trace --check-ports, trace --enforce, status --check, fixtures --check, fixtures --check-oracle` all ok (`logs/U-12-checks.txt` plus the reruns after the i18n fix). `docs/architect.md` (§5.1 L3 row, crate list, A.7 table, A.8) and `xtask/layers.toml` (`crates/shell-core` = 3) updated.
- E2E on the real app (normal machine, `logs/U-12-e2e.txt`): `shell_toast` 3, `shell_app_windows` 10, `shell_main_window` 12, `shell_quick_windows` 9, `shell_tray_menu` 18, `common_dialogs` 2, `interaction_dialogs` 3, `task_toast_actions` 20, `capture_overlay` 30 (+2 quiet-only ignored), `app_lifecycle` 51 passed and **1 failed**, `idle_frames` and `idle_release` only their quiet-only cases (ignored), `permission_toast` and `window_host_release` 0 cases on this OS. Visual: `visual_shell` 3 passed (`logs/U-12-visual.txt`), no baseline changed.
- The one failure, `main_window_opens_at_the_saved_size_and_position` ("the window is at (80, 140), expected (120, 140)"), is **not caused by this change**: the same single test fails with the same message on the base worktree (`48df4d2a`, `logs/U-12-e2e-base.txt`), and E2E-REPORT already records it failing on `f1ae3a3c` ("causes not examined", the display).

**Break-it (the card's red check).** The card says `layers` must fail when the core imports egui. It does not: `layers` only checks the layer table; the headless rule is in **`cargo xtask boundaries`**. With an `eframe` dependency added to the core, `layers` stays ok and `boundaries` reports 4 violations (`reaches UI/window crate eframe, winit, wgpu, egui`); the manifest was restored byte for byte and both are ok again (`logs/U-12-breakit-layers.txt`). The card text should say `boundaries`.

**Found on the way (own fixes).** The `i18n` check wants a catalog in every crate that names a key in a `tr("…")` call; the core had one (`dialog.needsForce.message`). Moving the key would have broken every test in other crates that load only `SHELL_EN`, so the catalog stays in the shell (one `SHELL_EN` for all windows), the core names the key by `NEEDS_FORCE_KEY`, and `en.ftl` declares the prefix `# dynamic: dialog.needsForce.` like its other run-time prefixes.

**Not done, recorded (R10/R11): row N-30.** (1) `UiRequest::ShowOverlay{displays}` and `HideOverlay` of the card's list are not in the enum: nothing in the shell creates overlays today (the overlay windows are the capture feature's), so a variant would have no producer and no test; card U-13 (B3) creates the overlay on those requests and adds them. (2) "settings follow": the only follower in the shell is the theme (`set_dark`, `set_accent`), which needs egui's `Theme` and stays in `Shell`. (3) `stash@{0}` ("v6 B2 shell-core split, started and not finished") is an older partial attempt that this work supersedes; I did not touch it, the owner may drop it.

**Verdict: PARTIAL.** PASS for the three core tests, the egui-free tree, the unedited shell tests, the dependents, the gates, 13 of 14 related e2e suites and `visual_shell`; the one failing e2e case fails identically on the base. **NOT VERIFIED:** the rest of the e2e suites (about 110) and the other five visual suites (`cargo xtask e2e` and `cargo xtask e2e --visual`, part of the full `cargo xtask ci`, row N-04); the e2e clippy step (`cargo clippy -p sharex-desktop --all-targets --features e2e -- -D warnings`) is red only in `idle_release.rs` (row N-24, not this change).

## N-24 · e2e clippy red in `idle_release.rs` (fixed)

**Criteria.** `cargo clippy -p sharex-desktop --all-targets --features e2e -- -D warnings` (step 4 of `cargo xtask ci`) must be green.
**Red first.** `logs/U-12-clippy-e2e.txt` (run while closing U-12): 5 × `use of println!` in `apps/desktop/tests/e2e/idle_release.rs` (helper functions are not `#[test]` functions, so `allow-print-in-tests` does not cover them), exit 101, nothing else red.
**Fix.** One helper `report(line)` with `#[allow(clippy::print_stdout)]` and a comment that says why (a measuring case has nothing else to report its numbers to); the five prints call it. No test, threshold or expected value changed.
**Green.** `logs/N-24-clippy-green.txt`: the same clippy command, exit 0. `cargo test -p xtask e2e`: 12 passed (the list-against-sources scan of the quiet-only cases included), `an_e2e_quiet_run_on_a_busy_machine_is_not_verified_and_builds_nothing` passed.
**Verdict: PASS.** The two cases of the file are quiet-only, so their behaviour is NOT VERIFIED on a normal machine (unchanged, S5); only their helper printing changed.

## C-02 · G5 Windows command pack, C-03 · Z6 `.app` command pack, C-04 · C6 closed (E-59, E-60, E-61)

**C-02 (E-59).** `docs/plan/v6/handoffs/G5.md`: V6 §5.3's spec and decision rule (D6: keep a backend only if it passes the visual suite and saves ≥ 15 MB in S1), the PowerShell steps (build, empty personal folder, start, `Get-Process … PrivateMemorySize64, WorkingSet64, CPU`, `typeperf`, stop only the started process), the state table with the gates each state feeds, and a result table for the owner. **Found while writing it:** `cargo xtask resource` has only `MacSampler` and takes one `--scenario` per call, so the V6 command `--scenario idle-tray,idle-window,start-silent` neither parses nor runs on Windows; the pack says so and gives the measurement by hand. The Windows `Sampler` (V6 card P1's port) is written by no card of this plan. **State: NOT VERIFIED (owner)**, as V6 §0.5 pre-approves.
**C-03 (E-60).** `docs/plan/v6/handoffs/Z6.md`: `du -sk ShareX.app`, the `Contents/Resources` listing, `hdiutil create -format UDZO|ULFO|ULMO`, and `cargo xtask resource --scenario size --bin <binary>` for the comparison base; the size command was run here and works (`logs/C-02-size-command.txt`: 49,884,128 B, gzip 21,807,498 B, xz 14,570,540 B). T4c and the 40 MB installer line are the gates. **State: NOT VERIFIED (owner) until R9-11 exists** (no `.app` or `.dmg` is built in the tree).
**C-04 (E-61).** The V6 board row for C6 already says it: "closed by owner decision D5 = no (2026-12-15)" (`PLAN_v6_improve_resource_consume.md:973`; §0.5 answers line 941: "D5 **no** (C6 closed)"). Nothing to build; the ledger row E-61 stays DONE and C-04 records it.
**Verdict: PASS for the three cards as the plan defines them (packs written, row quoted); the Windows and `.app` measurements themselves are NOT VERIFIED (owner).**

## U-03 · S2 nothing optional at start (E-27a–f) (CHECK: (f) is in HEAD and proven; (a)–(e) awaiting verdict; the real runs NOT VERIFIED)

**Criteria.** Six sub-steps: (a) permission checks, (b) history DB, (c) window factories, (d) one language bundle, (e) unused hubs, (f) the display list only when a saved position needs it (D19, approved).
**What HEAD holds.** The E-27 handoff (`docs/plan/v6/handoffs/E-27.md`) sized each sub-step from the E-11 start-up profile: (a) nothing to gain on the main thread; (b) ≤ 3 ms and a behaviour change (a database that cannot be opened is reported later); (c) ≤ 7 ms for a change in every feature's registration; (d) 1.4 MB and under 1 ms; (e) ≤ 2 ms. None of (a)–(e) is implemented, each with that number as the reason, which is the `awaiting-verdict` state of V6 §12.4; **(f) is implemented** in `9683b82d` and `befb9f69` (both ancestors of HEAD): `main_bounds::start_bounds_on` lists the displays inside the first position check, and the mouse highlighter reads its area when it is switched on.
**Evidence (this run).** `cargo test -p sharex-desktop --test wiring_start_bounds`: 2 passed (`a_start_without_a_saved_position_does_not_list_the_displays`, `a_saved_position_is_checked_against_the_displays_once`); `cargo test -p sx-feature-tools-screen --test polling_area`: 1 passed. **Break-it** (`logs/U-03-breakit.txt`): list the displays eagerly in `start_bounds_on` → `a_start_without_a_saved_position_does_not_list_the_displays` FAILED ("the displays were listed for nothing, left 1, right 0"); the file was restored byte for byte. The app-level suite `app_lifecycle` ran in U-12: 51 passed, 1 failed identically on the base (the saved-position case).
**Verdict.** (f): PASS (tests green, break-it red). (a)–(e): **awaiting-verdict**, nothing built, the numbers above are E-27's; they are applied or dropped by the owner's verdicts in I-03. **NOT VERIFIED (quiet machine, S5):** the `start-silent` ×10 before/after pair and the `idle-real` footprint, with the commands `cargo xtask resource --scenario start-silent --runs 10` and `--scenario idle-real`; E-27's own pooled pair (222.5 → 208.0 ms, the two blocks disagreeing) was taken on a busy machine.

## U-02 · L3 drop raw pixels after save (E-26) (CHECK: code and tests in HEAD, break-it red; the accept line NOT MET at last measurement, the real run NOT VERIFIED)

**Criteria.** A failed or stopped task that saved its file lets go of its raw pixels; a retry rebuilds them from the saved encoded picture; a task whose save failed keeps its pixels. Accept (RR-12): soak footprint ≤ S0 + 10 MB.
**What HEAD holds.** `5d3e06b7` (an ancestor of HEAD): `complete.rs` step 6 calls `Pipeline::drop_pixels` for a `Failed` or `Stopped` task whose `file_path` is set; `pixels(task)` decodes the slot's encoded picture on demand; `held_bytes()` counts what the tasks hold.
**Evidence (this run).** `cargo test -p sx-feature-tasks --test pipeline_release`: 4 passed (`a_failed_upload_keeps_the_file_and_holds_no_pixels`, `a_retry_reads_the_saved_file`, `a_failed_save_still_holds_the_pixels_for_the_retry`, `the_pixels_come_back_from_the_encoded_picture_when_a_step_asks`; `logs/U-02-green.txt`). The card's `cargo test -p sx-feature-tasks safety` matches no test (0 tests in every target; the same finding as the E-26 handoff). **Break-it** (`logs/U-02-breakit.txt`): skip the `drop_pixels` call → `a_failed_upload_keeps_the_file_and_holds_no_pixels` FAILED ("the failed task still holds pixels") and `the_pixels_come_back_from_the_encoded_picture_when_a_step_asks` FAILED; the file was restored byte for byte. The e2e suites `capture_kinds`, `pipeline_capture_flags`, `pipeline_flows`, `pipeline_windows` passed in K-01 (37 passed, 2 ignored) on a tree that holds this code.
**Verdict.** Code and tests: PASS. **The accept line is not met by the last measurement:** the E-26 handoff measured the 35-capture soak at +11.0 MB against ≤ S0 + 10 MB (the same +11.0 as before L3, because every soak capture completes and a completed task was already released, so L3 cannot lower that number). Who owns the growth is the question of P-07; the fix is F-03 (blocked on the owner's D26). **NOT VERIFIED (quiet machine, S5):** RR-12 on a release build (`cargo xtask resource --scenario soak-35 --runs 1`, the queue step `p07-captures` of the supervisor takes the first reading).
