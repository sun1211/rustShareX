# Rev 5 report (`REPORT.md`)

Plan: `docs/plan/v7/plan_v6_rev5_remain.md` §10. One section per card: criteria · method · command · output · verdict · why the output supports it · what was assumed · what is left open. Ledger: `TASKS.md`; questions: `QUESTIONS.md`.

## Progress (updated at every card)

| Done | Current | Next (what the owner follows) |
|---|---|---|
| P-01, P-03, F-02, F-01, N-20 | P-02 (measuring environment): tools built, PF lines PASS, `displays=2`; **the quiet check fails (Finder 62–77 % CPU)**, HEAD release build running | P-04 (no measuring), then P-05 / P-07 / P-08 / P-09 once the quiet check passes |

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
