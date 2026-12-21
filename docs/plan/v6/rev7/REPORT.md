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
