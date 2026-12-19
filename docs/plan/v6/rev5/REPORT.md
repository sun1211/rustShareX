# Rev 5 report (`REPORT.md`)

Plan: `docs/plan/v7/plan_v6_rev5_remain.md` §10. One section per card: criteria · method · command · output · verdict · why the output supports it · what was assumed · what is left open. Ledger: `TASKS.md`; questions: `QUESTIONS.md`.

## Progress (updated at every card)

| Done | Current | Next (what the owner follows) |
|---|---|---|
| P-01 | P-03 (asking the open decisions of `QUESTIONS.md` §B) | F-02 (docs only, no answer needed), then P-02 once D24 and D25 are answered |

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
