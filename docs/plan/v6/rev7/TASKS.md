# Rev 7 ledger (`TASKS.md`)

- **Plan:** `docs/plan/v6/rev7/PLAN.md` (a copy of `docs/plan/v7/PLAN_v7_remaining_resource_targets.md` with every requirement pinned to `path:line`). Output files are in `docs/plan/v6/rev7/`.
- **Carried over from:** `docs/plan/v6/rev6/TASKS.md` (the 156 rows of Parts A, B and C are copied verbatim on 2026-12-21; the only change is a note `continued by <card> (v7)` or `superseded by <card>` at the end of the named rows; no row is deleted, no state is reset). History and evidence of every earlier row stay in `docs/plan/v6/rev6/` and `rev5/`.
- **New rows of Revision 7:** the 32 cards of Part D (P7-01 … C7-03). Total = 156 + 32 = **188**.
- **Mode:** one agent doing every role directly, no sub-agent (D-10). **Attempts:** 3 per card, 5 for K7-07, K7-08, K7-09 (plan section 5).
- **States:** `DONE` | `PARTIAL` | `NOT STARTED` | `IN PROGRESS` | `STUCK` | `PARKED` | `BLOCKED: <reason>` | `NOT VERIFIED` | `awaiting-verdict` | `DROPPED` (owner only).
- **"G-17":** the old plan (`docs/plan/v7/plan_v6_rev5_remain.md:154`, row U-25) and `rev6/QUESTIONS.md` row 3 cite "G-17"; no file defines it. **Undefined, dropped by D-09.** No other TASKS row cites it.
- **Counting rule (used by T-P1a and T-P1b):** a data row is a line matching `^\| [A-Z]7?-[0-9]+[a-z]? \|`; a new row matches `^\| [PFKUIC]7-`.

## Checkpoint (after F7-03, 2026-12-22)

Total = 156 rev6 rows + 32 new = 188. States are counted from the rows below by the builder script.

| state | Part A | Part B | Part C | Part D (v7) |
|---|---|---|---|---|
| BLOCKED | 0 | 3 | 0 | 1 |
| DONE | 12 | 22 | 9 | 7 |
| DROPPED | 0 | 1 | 2 | 0 |
| NOT STARTED | 25 | 24 | 21 | 20 |
| NOT VERIFIED | 2 | 1 | 0 | 0 |
| PARKED | 0 | 1 | 0 | 0 |
| PARTIAL | 24 | 8 | 1 | 4 |
| **Total** | 63 | 60 | 33 | 32 |

---

## Part A · the original rows E-00 … E-62

`closed by` names the Rev 5 card or the Part C row that closes the gap. Evidence paths are under `docs/plan/v6/` unless they start with `rev5/`.

| id | title | state | reason (verbatim from the handoff where quoted) | evidence | closed by |
|---|---|---|---|---|---|
| E-00 | pre-flight | DONE | "PF-1 … PF-15 read on the real machine; PF-16 is red on purpose, P0 turns it green" | `handoffs/E-00.md` table | — |
| E-01 | P0 green starting line | PARTIAL | P0.1 … P0.6 DONE; "E-01 / P0.7 (two green passes of `ci`, `e2e`, `e2e --visual`) **OPEN**". There is no `handoffs/E-01.md`; the P0 record is `P0-red-list.md` + `handoffs/P0/` | `handoffs/E-02.md` §7; `handoffs/P0-red-list.md`; `handoffs/flakes.md` | N-01, N-19 |
| E-02 | P1 `cargo xtask resource` | DONE | 5 of 5 checks PASS (§2); short windows and `wake-main` limits stated in §6 | `handoffs/E-02.md` §2, §6 | — |
| E-03 | P2 perf marks | DONE | all three RP lines PASS (§2). EC11 read in §4: `idle-real` 75 MB against E-02's 51 MB, "not a verdict"; the +30 s reading is explained later by G-20 (E-09: 74 MB at +30 s, 48–49 MB at the end) | `handoffs/E-03.md` §2, §4 | P-04 (D16) |
| E-04 | P2b `app.counters` | DONE | both RP lines PASS (`app_counters_answers_after_a_silent_start` 3 of 3; `strings $BIN \| grep -c app.counters` → `0`) | `handoffs/E-04.md` §2 | — |
| E-05 | P3 allocation tracer | DONE | both Accept lines ticked with traces | `alloc-trace-start-up.md` | — |
| E-06 | B0 spike G0 | DONE | table and decision written; "owner sign-off pending at E-37, STOP-6"; V1 start → tray 151.0 ms vs 150 ms is a FAIL by 1 ms | `handoffs/B0.md` §3 | I-02 |
| E-07 | B1 `UiWaker` | PARTIAL | "`cargo xtask e2e` and `--visual` results identical to P0's: **NOT DONE**" | `handoffs/E-07.md` §3 | N-02 |
| E-08 | C1 accept loop and idle audit | PARTIAL | "RR-6 … NOT DONE as the recipe"; `app_lifecycle`, `w3_int_launch` ran on a later tree; "STOP-5 recorded with a deviation to confirm" | `handoffs/E-08.md` §5, §6 | N-03 |
| E-09 | P4 baseline report | PARTIAL | ±10 % missed on T2b and T3c; T3e judged against 250 ms; one display (plan §4 G-13, G-19) | `app-resource-baseline-release-macos.md` §1, §2; `handoffs/E-09.md` | P-06, F-01 |
| E-10 | X4-1 | PARTIAL | "`cargo xtask ci` (doc checks) green: **PARTLY** … the full `ci` was not run" | `handoffs/E-10.md` §2 | N-04 |
| E-11 | P5 start-up profile | PARTIAL | RP lines PASS in the report (explained "to within 2 ms (plain) and 10 ms (`-multi`)"; children from E-22 `kidwatch`), but run after E-22/E-23 (D21) and there is no `handoffs/E-11.md` (V6 §12.1 rule 1f) | `start-up-profile-macos.md` §1, §4 | N-19, P-09, D21 |
| E-12 | L7 warm-up | PARTIAL | footprint before/after DONE (median +5 s 100 → 51 MB); "traced run, RR-5, RR-9 NOT DONE" | `handoffs/E-12.md` §4b, §5 | N-05 |
| E-13 | L6 map the system font | PARTIAL | −8.0 MB in 3 of 3 pairs; "the `cov_d_*` visual run NOT DONE (machine)" | `handoffs/E-13.md` §3 | N-06 |
| E-14 | L4 large blocks outside malloc | PARTIAL | "binary +1.3 MB (EC11 FAIL, owner decides); benches and RR-12 NOT DONE (machine)" | `handoffs/E-14.md` §4, §6 | N-07 |
| E-15 | X2 guardrail checks 1–5 | DONE | tests, mutation checks and the real-repo run shown (§5) | `handoffs/E-15.md` | — |
| E-16 | Z1 size and ratchet | DONE | tests, red checks and the §2.1 reproduction shown; "no ratchet value written (human)" | `handoffs/E-16.md` §6 | N-18 |
| E-17 | L1 thumbnails | PARTIAL | e2e soak +11.0 MB (before +1693.0 MB) PASS; "visual suites, RR-12 and OS-1 files NOT DONE" | `handoffs/E-17.md` §6, §7 | N-08 |
| E-18 | L2 shared capture buffer | PARTIAL | "RR-13, the two e2e suites and the bench NOT DONE (machine)" | `handoffs/E-18.md` §5, §6 | N-09 |
| E-19 | C2 repaint contract | PARTIAL | "RR-6, visual suites, every-window-kind sweep NOT DONE" | `handoffs/E-19.md` §5, §6 | N-10 |
| E-20 | L5 release on close | PARTIAL | "e2e accept line **FAIL (D14)**; release run, visual suites NOT DONE"; the owner's answer to that question is **not in the repo** (see `QUESTIONS.md` Q-C3) | `handoffs/E-20.md` §4, §6, §7 | N-11 |
| E-21 | C4 lazy worker pool | PARTIAL | threads 19 → 8, bench +3.9 % PASS; ""start CPU −0.01 s" **NOT MET**" | `handoffs/E-21.md` §6 | N-12 |
| E-22 | S1 no child on the start path | PARTIAL | `tray_ready` −51.5 ms DONE; "wiring test for a slow source NOT DONE; real-MDM comparison NOT VERIFIED" | `handoffs/E-22.md` §5, §6 | N-13 |
| E-23 | G1 a–c | PARTIAL | numbers 0, 0 and about −2 MB; "OS-2 NOT VERIFIED", visual suites not run | `handoffs/E-23.md` §6 | N-14 |
| E-24 | Z2 build-profile matrix | DONE | table has every column; (d) shown failing; (a) fat LTO was `awaiting-verdict`, then accepted: commit `482e40c0` "lto = "fat" for the release profile (owner decision, Z2 variant (a)): 55.79 to 49.87 MB" | `handoffs/E-24.md` §1, §6; `git show 482e40c0` | — |
| E-25 | L8 step 1 | PARTIAL | owners only for blocks < 1 KiB; tool swapped (plan D22); no `handoffs/E-25.md` | `small-allocations-start-up.md` | P-08, N-19; L8 step 2 continued by K7-03 (v7) |
| E-26 | L3 drop pixels after save | PARTIAL | "soak ≤ S0 + 10 MB **missed by 1 MB (+11.0)**; RR-12 NOT DONE" | `handoffs/E-26.md` §4 | N-15 |
| E-27 | S2 | PARTIAL | (f) the display list made lazy (2 call sites, red check, −14.5 ms pooled); (a)–(e) "not implemented; each sized by the profile; `awaiting-verdict`" | `handoffs/E-27.md` §1, §4 | N-16, U-03, I-03 |
| E-28 | G3 memory hints, power | DONE | both options measured, neither passes the card's keep rule; "nothing was changed" (the card says: otherwise reverted and numbers in the handoff) | `handoffs/E-28-E-29.md` §1 | — |
| E-29 | G4 no frames when occluded | PARTIAL | "no code was needed (eframe 0.37 already does it, by its source)"; the real check "0 frames while occluded" NOT VERIFIED | `handoffs/E-28-E-29.md` §2 | N-17 |
| E-30 | C5 low QoS | NOT STARTED | no handoff, no commit with `Refs: V6-C5` | `rev5/evidence/P-01-git-log.txt` (no `V6-C5`) | U-06 |
| E-31 | Z3 dependency diet | PARTIAL | "analysed; no change; (a) and (d) `awaiting-verdict`" | `handoffs/E-31-E-32.md` §4 | I-03 |
| E-32 | Z4 assets | PARTIAL | "analysed; no change; (b) `awaiting-verdict`" | `handoffs/E-31-E-32.md` §4 | I-03 |
| E-33 | X1 budgets and CI job | DONE | done by U-10 (X1) | `rev5/logs/U-10-*.txt` | U-10 |
| E-34 | X3-a soak suites | NOT STARTED | "NOT STARTED (partly covered)" | `handoffs/E-33-E-36.md` | U-11 |
| E-35 | B2 ShellCore / ShellUi | PARTIAL | U-12: ShellCore in crates/shell-core; overlay requests and theme follow left (N-30) | rev5/REPORT.md section U-12 | U-12 |
| E-36 | wave-3 gate | PARTIAL | "replaced by the final verdict sessions" on `482e40c0` (one display, empty `HOME`; raw per-run files no longer exist); the wave-3 gate on the wave's last commit is I-01 | `target-verdict/README.md` §2, §6; `handoffs/E-33-E-36.md` | I-01 |
| E-37 | G0 decision | NOT STARTED | needs I-01 and the owner (STOP-6) | — | I-02 |
| E-38 | apply the verdicts | NOT STARTED | needs I-02 | — | I-03 |
| E-39 | B3 AppCore / AppUi | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-13 |
| E-40 | B4a own loop, one window | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-14 |
| E-41 | B4b several viewports | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-15 |
| E-42 | B4c input details | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-16 |
| E-43 | B4d platform behaviour | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-17 |
| E-44 | B5 control bridge | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-18 |
| E-45 | B6 lifecycle | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-19 |
| E-46 | B7 window contents per Up | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-20 |
| E-47 | B8 toast/dialog, overlay from Down | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-21 |
| E-48 | B9 lifecycle soak | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-22 |
| E-49 | B4e `host-own` default | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-23 |
| E-50 | X3-b | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-24 |
| E-51 | B10 ADR and docs | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-25 |
| E-52 | Z5 remove eframe | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-26 |
| E-53 | X4-2 docs upkeep | NOT STARTED | wave 4; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-27 |
| E-54 | S3 tray first, no GPU | NOT STARTED | wave 4′; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-28 |
| E-55 | C3 deferred viewports | NOT STARTED | wave 4′; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-29 |
| E-56 | G2 toast/dialog only while shown | NOT STARTED | wave 4′; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-30 |
| E-57 | X4-2 docs upkeep (4′) | NOT STARTED | wave 4′; was BLOCKED-BY I-02, freed by D-06 (P7-07, v7) | — | U-31 |
| E-58 | P6 final measurement | NOT STARTED | `target-verdict/README.md` is an earlier measurement, not P6 | — | C-01 |
| E-59 | G5 Windows pack | NOT VERIFIED | pack written (C-02); Windows measurement is the owner's | docs/plan/v6/handoffs/G5.md | C-02 |
| E-60 | Z6 `.app` pack | NOT VERIFIED | pack written (C-03); needs R9-11 | docs/plan/v6/handoffs/Z6.md | C-03 |
| E-61 | C6 | DONE | owner D5 = no (2026-12-15), V6 §0.5 | `PLAN_v6_improve_resource_consume.md:132-141` | C-04 |
| E-62 | final report | NOT STARTED | — | — | C-06 |

---

## Part B · the cards of the plan

Columns as plan §7: id | title | req | depends on | state | attempts | last failure | reason | evidence | next. `next` records what P-01 found; the card's CHECK step (§8.1.2) still has to prove it on the real app before a card is set `DONE, no change`.

| id | title | req | depends on | state | attempts | last failure | reason | evidence | next |
|---|---|---|---|---|---|---|---|---|---|
| P-01 | ledger reconciliation | SP-1 | — | DONE | 1/2 | — | this file | `rev5/evidence/P-01-*.txt` | — |
| P-02 | measuring environment | SP-2..4 | P-01, D24, D25 | DONE | 1/2 | — | PF lines PASS, env and RR-2 launch PASS, break-it PASS (tray_ready +675 ms with an empty HOME, +8736 ms with the real HOME); the quiet check FAILED and is waived by the owner (S1) | `rev5/evidence/P-02-*.txt` | — |
| P-03 | decision batch | R3 | — | DONE | 1/2 | — | 13 questions answered 2026-12-19 (dialog + "approve all"); Q-D26 is asked after P-07 | `rev5/QUESTIONS.md` §B, §C | — |
| P-04 | harness fixes | SP-5 | P-01, D16 | DONE | 1/2 | — | T1a by D16 (highest sample from +30 s) already in the code, now held by a test with two break-its; check lines print min / median / max; idle-matrix threads are stored and printed for every variant (the 0 was the hand-made E-09 table); real run on $BASE: 20 / 19 / 19 / 19 | `rev5/logs/P-04-*.txt`, `rev5/evidence/P-04-*` | — |
| P-05 | T3e split marks | T3e | D20, P-02 | DONE | 1/2 | — | six marks in order (e2e red then green, 5 break-its), N-23 fixed; real run in the tray state x10 twice: T3e p50 397.6 / 389.5 ms (observation: gate 150 FAIL), A/B with the window open 113.0 ms; strings app.counters = 0 | `rev5/logs/P-05-*.txt`, `rev5/evidence/P-05-*` | — |
| P-06 | re-baseline + HEAD snapshot | PROC2 | P-02, P-04, D23, D24 | PARTIAL | 1/2 | — | HEAD pass (4adcb05f) running since 20:21 on 2026-12-19 in docs/plan/v6/rev5/evidence/P-06/head; then BASE pass 1 and pass 2 (48df4d2a); D23 = accept as is; machine not quiet (S1), load saved per scenario | `rev5/evidence/P-06/` | HEAD pass, then BASE x2, then the tables |
| P-07 | soak growth attribution | T1c | P-02 | DONE | 1/2 | — | attribution: editor cycles (+139 of +173 MB); ours = session clone per frame and wallpaper read per session; the rest is system (fonts, GPU) | rev6/REPORT.md section P-07; evidence/P-07-*; logs/P-07-* |  |
| P-08 | L8 step 1 finish | T1a | P-02, D22 | DONE | 1/2 | — | L8 step 1 report exists with the top 10 owners per residue (docs/plan/v6/small-allocations-start-up.md, row E-25); the 64 KiB tracer was replaced by malloc_history and the owner retro-approved it (D22, 2026-12-19); step 2: no owner above 1 MB outside the window system and the Fluent resources (row E-27d), so no new card; figures are NOT VERIFIED for repeatability (other app state) | docs/plan/v6/small-allocations-start-up.md; rev5/QUESTIONS.md row 9 | after P-02; L8 step 2 continued by K7-03 (v7) |
| P-09 | `$BASE` profile | T3a | D21, P-02 | NOT STARTED | 0/2 | — | measurement-only (N5): the exporter script of the E-11 profile (scratchpad p5_report.py) is not in the repository and was lost; a BASE profile needs a symbols build of 48df4d2a plus a new exporter; not started, never blocks | — | after P-02; partially mapped: closest card K7-04 (T3a); not built by v7 (measurement-only, exporter lost) |
| F-01 | budgets = spec (T3e) | PROC1 | D15 | DONE | 1/2 | — | every row of the budgets file equals V6 §1.2 (18 numeric rows + T4c and T4d checked for no number); T3e was already 150 / 100; E-09's verdict corrected to FAIL; T4c fixed by N-20 | `rev5/logs/F-01-*.txt`, `rev5/evidence/F-01-check.txt` | — |
| F-02 | V6 corrections appendix | CC-4 | P-01 | DONE | 1/2 | — | Appendix F (R5-1 … R5-4) added to the V6 plan with pointers at §0.2 item 0, C-11, F1, F5 and §2.2 reading 3 | `PLAN_v6_improve_resource_consume.md` Appendix F; `rev5/logs/F-02-checks.txt` | — |
| F-03 | soak growth fix | T1c | P-07, D26 | DONE (fix); T1c not met on e2e | 1/2 | — | two owners that are ours fixed (e129feae, c76a8606); editor-only soak +80 -> +55 MB median, Malloc Large 65 -> 16 MB in 3 of 3 pairs; captures-only +8..+11 MB; release soak RR-12 NOT VERIFIED | rev6/REPORT.md section F-03; logs/F-03-*; evidence/F-03-ab-* |  |
| F-04 | icon buffers | — | D27 | DONE | 1/2 | — | D27 = record only (owner dialog 2026-12-19): the finding is written in REPORT.md, no code | REPORT.md section F-04; E-05 table row 1,048,576 to 1,048,592 B, 5 to 11 buffers | none; a fix needs a new card if the owner asks; no v7 card continues it (DONE, record only); K7-03 re-measures every small owner above 1 MB |
| K-01 | one RGBA buffer per grab | T1b, T3e | D18, P-02, P-05 | PARTIAL | 1/2 | — | code, unit tests (3 new, 4 break-its), gates and e2e (capture_kinds + pipeline_*: 37 passed) done, commit 54bb14a2: peak of one 1080p grab 24,883,216 B -> one frame; the real runs (RR-13, RR-5, idle-real with 2 displays) and --visual count only on a quiet machine (S5) | logs/K-01-red.txt, K-01-green.txt, K-01-breakit.txt, K-01-e2e.txt | cargo xtask resource --scenario idle-real --runs 1 --window 30 on a quiet machine; cargo xtask e2e --visual; continued by K7-01 (v7) |
| U-01 | Z2 | T4a | P-01, P-02 | DONE | 1/2 | — | CHECK: no change. Cargo.toml [profile.release] has lto=fat, codegen-units=1, strip=true with a comment per setting (commit 482e40c0, owner accepted fat LTO 2026-12-19); the release build of 4adcb05f is 49,884,128 B against the table's 49,867,568 B (E-24); the panic-boundary test passes (logs/U-01-check.txt) | handoffs/E-24.md tables; rev5 logs/U-01-check.txt; evidence/P-06/head/size.txt | none; T4a stays FAIL at 49.88 MB against 38 (D13b); the (d) break-it is quoted from E-24 section 3, not re-run (it rebuilds every dependency with panic=abort) |
| U-02 | L3 | T1c, INV1 | P-07 | PARTIAL | 1/2 | — | L3 in HEAD (5d3e06b7); accept line: captures-only soak +10/+8/+11 MB on c76a8606 (3 runs) vs +10 MB; release run NOT VERIFIED | rev5/REPORT.md section U-02; logs/U-02-green.txt, U-02-breakit.txt; handoffs/E-26.md | P-07 names the owner of the growth, then F-03 (D26) |
| U-03 | S2 a–f | T3a | P-02, P-09, D19 | PARTIAL | 1/2 | — | (f) in HEAD; (a)-(e) 1-7 ms each below the +-15 ms drift: awaiting-verdict for I-03 (rev6 REPORT section U-03) | rev5/REPORT.md section U-03; logs/U-03-breakit.txt; handoffs/E-27.md | I-03 applies the verdicts on (a)-(e); quiet run of start-silent x10 |
| U-04 | G3 | T1d | P-01 | DONE | 1/2 | — | CHECK: no change. E-28 measured memory hints 0 MB and power preference +2 MB (power 0), not kept; HEAD has neither; a re-measure of T1d is a measurement and counts only on a quiet machine (S5) | handoffs/E-28-E-29.md section 3 | none; T1d is judged by P-06 on a quiet machine |
| U-05 | G4 | T2c | P-01 | PARKED | 1/2 | — | covered main window still draws (60 passes in 5 s): parked toast and dialog windows count as visible to eframe; second pass after U-30 / U-21; case is a tracked #[ignore] | rev6/QUESTIONS.md section C; rev6/REPORT.md section U-05; logs/R-01-e2e-green3.txt | second pass after U-30 or design B (U-21); question in QUESTIONS section C may stay unanswered; continued by U7-05 (v7) |
| U-06 | C5 | — | P-01 | NOT VERIFIED (awaiting-verdict: the prototype is built, the real capture A/B needs the owner away from the screen) | 1/2 | — | energy-only card; prototype outside the repo built (logs/U-06-proto-build.txt), real run of 32 full-screen overlays not started while the owner works; nothing built in the repo | rev6/REPORT.md section U-06; evidence/U-06-proto-qos.patch; evidence/U-06-run-script.sh | owner away ~6 min: command in QUESTIONS section C, or drop; continued by F7-04 (v7) |
| U-07 | Z3 | T4a | U-01 | DONE | 1/2 | — | CHECK: no change. E-31 analysed: skia features (a) need a prebuilt or a Skia build from source, rxing formats (d) at most 0.3 MB, (b) nothing to do, (c) not changed; no measured saving justifies a change | handoffs/E-31-E-32.md section 4 | none; T4a stays FAIL (D13b) |
| U-08 | Z4 | T4a | U-01 | DONE | 1/2 | — | CHECK: no change. E-32 analysed: (a) kept for the emoji picker, (b) script fonts about 0.3 MB not measured (the card calls it optional), (c) skipped by the card's rule | handoffs/E-31-E-32.md section 4 | none; T4a stays FAIL (D13b) |
| U-09 | emoji table | T4a | U-01, D13 | DROPPED | — | — | owner decision D13: declined ("compress or download the emoji table (−7 MB, declined as D13)", `target-verdict/README.md:70`) and, 2026-12-19 dialog, "Gate stays, FAIL reported": T4a stays 38 MB and is reported FAIL | `rev5/QUESTIONS.md` Q-D13b | none |
| U-10 | X1 | T4d | F-01 | DONE | 1/2 | — | scope column on all 20 rows, check --scope ci (ci rows fail, local rows warn), resource job in bench.yml, architect.md §16; 3 tests red then green, 4 break-its red, real runs incl. +3 MB red check; the GitHub run is NOT VERIFIED (owner); S4 asks what should fail a PR today | `rev5/logs/U-10-*.txt`, `rev5/evidence/U-10-run/` | owner answers S4 |
| U-11 | X3-a | T1c | U-02, F-03 | PARTIAL | 1/2 | — | X3-a: idle-return case (frames 495 to 495 green; footprint +6.0 MB vs 3 = known FAIL T1c) and overlay-gone guard (green, break-it red, restored) written; the two existing cases got their ids; toast-gone case is X3-b (needs B8, U-24); nightly job in .github/workflows/e2e.yml not built | rev6/REPORT.md section U-11; logs/U-11-*.txt; commit de1bd012 | P-07 then Q-D26 then F-03 then U-11; continued by K7-02 (v7) |
| U-12 | B2 | INV2 | P-01 | PARTIAL | 1/2 | — | core crate, 3 core tests, unedited shell tests, 24 dependents, gates, 14 e2e suites and visual_shell done; rest of e2e and visual NOT VERIFIED (N-04) | rev5/REPORT.md section U-12; logs/U-12-*.txt | N-04 full ci; U-13 adds ShowOverlay and HideOverlay (N-30); B2 continued by K7-07 step 1 (v7) |
| U-13 | B3 AppCore / AppUi | per V6 | I-02 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by K7-07 (v7) |
| U-14 | B4a | per V6 | I-02, U-13 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by K7-08 step a (v7) |
| U-15 | B4b | per V6 | I-02, U-14 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by K7-08 step b (v7) |
| U-16 | B4c | per V6 | I-02, U-15 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by K7-08 step c (v7) |
| U-17 | B4d | per V6 | I-02, U-16 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by K7-08 step d (v7) |
| U-18 | B5 | per V6 | I-02, U-17 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by K7-09 step 1 (v7) |
| U-19 | B6 | per V6 | I-02, U-18 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by K7-09 (v7) |
| U-20 | B7 | per V6 | I-02, U-19 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by U7-01, U7-02, U7-03, U7-06 (v7) |
| U-21 | B8 | per V6 | I-02, U-20 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by U7-04, U7-05 (v7) |
| U-22 | B9 | per V6 | I-02, U-21 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by I7-01 (v7) |
| U-23 | B4e | per V6 | I-02, U-22 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by I7-03 step 1 (v7) |
| U-24 | X3-b | per V6 | I-02, U-23 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by U7-05 (v7) |
| U-25 | B10 | per V6 | I-02, U-24 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by C7-02 (v7); its old 'cite G-17' is undefined, dropped by D-09 |
| U-26 | Z5 | per V6 | I-02, U-25 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by I7-03 steps 2-3 (v7) |
| U-27 | X4-2 | per V6 | I-02, U-26 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by C7-02 (v7) |
| U-28 | S3 | per V6 | I-02 | BLOCKED-BY U-12 (design B) | 1/2 | — | eframe resumed() creates window and wgpu surface before the app creator runs (wgpu_integration.rs:459-489); no hook, no workaround tried | rev6/REPORT.md section U-28 | made feasible by K7-08; closed with K7-08 (v7) |
| U-29 | C3 | per V6 | I-02, U-28 | BLOCKED-BY U-16 (B4) | 0/2 | — | V6 C3 is skipped by its own spec when B4 lands; Phase 3 is entered (I-01) but B4 is not built; nothing built meanwhile | — | unblocked by K7-09; closed by U7-01, U7-02 (v7) |
| U-30 | G2 | per V6 | I-02, U-29 | BLOCKED-BY U-21 (design B, B8) | 0/2 | — | V6 G2 depends on S3 (U-28, not feasible in eframe, see U-28) or B4; it says 'removing the parking is part of B8; in design B this card is closed by B8 (E-47)'. Parked windows are also the cause of U-05 | — | unblocked by K7-09; closed by U7-05 (v7) |
| U-31 | X4-2 (4′) | per V6 | I-02, U-30 | NOT STARTED | 0/2 | — | Phase 3 entered at I-01 (2026-12-21); not begun in this session: the first commit is the move of ShellCore out of Shell, then AppCore/AppUi (about 30 uses of Context in apps/desktop/src/app.rs) and a parity run of the 14 window suites per card; sized in HANDOFF.md | — | continued by C7-02 (v7) |
| I-01 | wave-3 gate | all | I-04b | PARTIAL | 1/2 | — | table of T1-T4 on HEAD 6850a566 written with load recorded; A/B of T3a (30 + 30 starts): 218.0 vs 217.6 ms, no change; decision: enter Phase 3 (T1a 40 MB, T3d n/a, T3e 397.6 ms last measured); NOT VERIFIED: T3e on HEAD, T3d, T4c, T1c release | rev6/REPORT.md section I-01; handoffs/B0.md section 8; evidence/I-01*, logs/I-01-* |  |
| I-02 | G0 decision | CC-2 | I-01 | DONE (replaced by the rule) | — | — | plan row 'I-02 replaced: automatic rule in Phase 3'; the rule was applied at I-01 on 2026-12-21: enter design B; written in handoffs/B0.md section 8 and QUESTIONS section A row 4 | rev6/REPORT.md section I-01 |  |
| I-03 | apply verdicts | — | I-02 | NOT STARTED | 0/2 | — | — | — | superseded by P7-07: the verdicts are fixed in v7 section 3 (D-06) and nobody applies them later |
| I-04a | STEP 2 re-run after P/F/K | all | P, F, K cards | NOT STARTED | 0/2 | — | — | — | superseded by the Phase A checkpoint of v7 (after K7-06) |
| I-04b | STEP 2 re-run after U-01 … U-12 | all | U-01 … U-12 | NOT STARTED | 0/2 | — | — | — | superseded by the Phase A checkpoint of v7 and the group re-runs of v7 section 9.1 |
| I-04c | STEP 2 re-run after wave 4 or 4′ | all | wave 4 or 4′ | NOT STARTED | 0/2 | — | — | — | superseded by C7-01 (final measurement re-runs Step 2) |
| C-01 | final measurement | all | I-04c | NOT STARTED | 0/2 | — | — | — | superseded by C7-01 |
| C-02 | G5 pack | — | — | DONE | 1/2 | — | pack written; E-59 stays NOT VERIFIED (owner) | docs/plan/v6/handoffs/G5.md; rev5/REPORT.md section C-02 | owner runs the pack on Windows |
| C-03 | Z6 pack | — | — | DONE | 1/2 | — | pack written; E-60 stays NOT VERIFIED (owner) until R9-11 | docs/plan/v6/handoffs/Z6.md; logs/C-02-size-command.txt | owner runs the pack after R9-11 |
| C-04 | C6 closed | — | — | DONE | 1/2 | — | the V6 board row already says D5 = no | PLAN_v6_improve_resource_consume.md:973 and :941; rev5/REPORT.md section C-04 |  |
| C-05 | sign-offs | INV2 | cards | NOT STARTED | — | — | owner | — | superseded by C7-03 (sign-off files, non-blocking by D-14) |
| C-06 | final report | all | C-01 … C-05 | NOT STARTED | 0/2 | — | — | — | superseded by C7-03 |
| R-01 | repaint audit: every source, e2e `idle_frames`, one source stopped per commit | RC1, RC3, T2c | P-01 | DONE | 1/2 | — | 5 leaks stopped (A8, C13..C16), e2e cases red then green, 2 break-its, real release A/B (4 pairs: 440-870 ms vs 0-20 ms CPU in 20 s) | rev6/REPORT.md section R-01; logs/R-01-*.txt; evidence/R-01-* | - |
| R-02 | e2e counter of live UI objects equals 0 in Down | RC4 | U-19 (green after), P-01 | PARTIAL | 1/2 | — | red case written and shown red (1 UI objects alive: the root window Main, created at start by eframe); green only after U-19 (the card says so); ignored with the reason; no break-it possible (red by construction) | rev6/REPORT.md section R-02; logs/R-02-red.txt; apps/desktop/tests/e2e/ui_lifecycle.rs; commit de1bd012 | after Phase 3 starts; continued by K7-09 (v7) |
| R-03 | capture warm-up holds no memory at idle (G-02 on HEAD) | RC6, INV3 | P-01 | DONE | 1/2 | — | CHECK on HEAD: no +5 s spike (41.0/42.0/41.0 vs 41.0/41.0/39.0 later), Malloc Large 0.0 in 18 samples; nothing to build | rev6/REPORT.md section R-03; logs/R-03-idle-real.txt; evidence/R-03-idle-real/ | - |

**Count check (plan §7.2):** 9 P + 4 F + 1 K + 31 U + 6 I + 6 C = **57**. Rows above, one per id: P-01 … P-09 (9), F-01 … F-04 (4), K-01 (1), U-01 … U-31 (31), I-01, I-02, I-03, I-04a, I-04b, I-04c (6), C-01 … C-06 (6) = **57**. Equal.

---

## Part C · NEW rows from P-01 (RK-1, R10): the RP lines the handoffs say are not done

Every row must be `DONE` or `NOT VERIFIED (+ command)` before I-01 (plan RK-1). Several rows share one run: **one** `cargo xtask e2e` + `cargo xtask e2e --visual` on a clean tree at one commit, with both displays on and an idle Mac, closes the visual and e2e lines of N-02, N-06, N-08, N-10, N-11, N-14; each row still gets its own quoted result.

| id | from | missing line (quoted) | command | state | evidence |
|---|---|---|---|---|---|
| N-01 | E-01 | P0.7 "two green passes of `ci`, `e2e`, `e2e --visual`" | `cargo xtask ci`; `cargo xtask e2e`; `cargo xtask e2e --visual` (twice in a row, idle Mac, both displays) | NOT STARTED | `handoffs/E-02.md` §7 |
| N-02 | E-07 | "`cargo xtask e2e` and `--visual` results identical to P0's" | as N-01, compared with P0's counts | NOT STARTED | `handoffs/E-07.md` §3 |
| N-03 | E-08 | RR-6 second-launch wake; `app_lifecycle` and `w3_int_launch` on a tree that holds E-08; the STOP-5 deviation to confirm | RR-6; `cargo xtask e2e --suite app_lifecycle --suite w3_int_launch` | NOT STARTED | `handoffs/E-08.md` §5, §6 |
| N-04 | E-10 | the full `cargo xtask ci` | `cargo xtask ci` | NOT STARTED | `handoffs/E-10.md` §2 |
| N-05 | E-12 | traced run, RR-5 first-grab latency (p50 not worse than `$BASE` + 10 ms), RR-9 no-permission run | RR-5 ×10 with the P-05 marks; RR-9 | NOT STARTED | `handoffs/E-12.md` §4b |
| N-06 | E-13 | `cov_d_*` visual suites, no baseline file changed | `cargo xtask e2e --visual` | NOT STARTED | `handoffs/E-13.md` §3 |
| N-07 | E-14 | the imaging-bench line (medians within 5 %), RR-12, and the owner's answer on the +1.3 MB (EC11) | `cargo xtask budget`; RR-12 | NOT STARTED | `handoffs/E-14.md` §4, §5 |
| N-08 | E-17 | visual suites, RR-12 (≤ S0 + 20 MB), sign-off OS-1 files | `cargo xtask e2e --visual`; RR-12 | NOT STARTED | `handoffs/E-17.md` §6 |
| N-09 | E-18 | RR-13 peak over one real capture (`$BASE` against HEAD), `capture_kinds` and `pipeline` e2e, bench line | RR-13; `cargo xtask e2e --suite capture_kinds --suite pipeline` | NOT STARTED | `handoffs/E-18.md` §5 |
| N-10 | E-19 | RR-6 CPU with the main window open (≤ 0.05 %), visual suites, every-window-kind sweep | RR-6 + `top -l 2 -s 60`; `--visual` | NOT STARTED | `handoffs/E-19.md` §5 |
| N-11 | E-20 | five RR-6/RR-7 cycles on the release build, visual suites; the accept line is a FAIL until the owner confirms the floor (Q-C3) | RR-6, RR-7 ×5, 90 s settle, `footprint -p` | NOT STARTED | `handoffs/E-20.md` §6 |
| N-12 | E-21 | "start CPU −0.01 s" NOT MET (measured 0); visual and timing items | `cargo xtask resource --scenario start-silent --runs 10` before/after | NOT STARTED | `handoffs/E-21.md` §6 |
| N-13 | E-22 | `start_does_not_wait_for_the_policy_read` wiring test; real-MDM comparison (owner-run list) | `cargo test -p sharex-desktop --test wiring_start_bounds`; MDM: owner | NOT STARTED | `handoffs/E-22.md` §5 |
| N-14 | E-23 | visual suites; sign-off OS-2 (10 minutes of resize and drag, eyes needed: owner) | `cargo xtask e2e --visual` | NOT STARTED | `handoffs/E-23.md` §6 |
| N-15 | E-26 | RR-12 on a release build; soak +11.0 MB against ≤ S0 + 10 MB; a soak with failing uploads | RR-12; e2e `idle_release` | NOT STARTED | `handoffs/E-26.md` §4 |
| N-16 | E-27 | (a)–(e) `awaiting-verdict` → I-03; the full `cargo xtask e2e` the row asks for | `cargo xtask e2e` | NOT STARTED | `handoffs/E-27.md` §3, §4 |
| N-17 | E-29 | "0 frames while occluded" with the window behind Finder, `-NSAppSleepDisabled YES` | e2e `ui.inspect` frame counter over 5 s; Finder activated by `osascript` | NOT STARTED | `handoffs/E-28-E-29.md` §2 |
| N-18 | E-16 | no ratchet value is written (`--update-ratchet` is "a human's command"); T4d reads `ok` without it (owner answer S4, 2026-12-19: T4d is the size guard of the CI job, so until a person runs `cargo xtask resource --scenario size --update-ratchet` on the accepted release the job cannot fail on size; the +3 MB copy passes, `logs/S4-real-run.txt`) | `cargo xtask resource --check` | DONE (owner: "approve your suggest"; ratchet 49.885 MB from the release build of `4adcb05f`; the +3 MB copy fails T4d; commit `e5ab276a`, `logs/N-18-ratchet.txt`; the hosted runner may differ by more than the 0.1 MB tolerance, its first run will say) | `handoffs/E-16.md` §6 |
| N-19 | E-01, E-11, E-25 | no `handoffs/E-01.md`, `E-11.md`, `E-25.md` (V6 §12.1 rule 1f: handoff and board row in the same commit) | `ls docs/plan/v6/handoffs/` | NOT STARTED | `rev5/evidence/P-01-handoff-states.txt` |
| N-20 | F-01 step 4 | the budgets row `T4c` has `goal = 38.0`; V6:196 gives the hard gate "≤ binary + 2 MB" and the goal "–" (no number): a value the spec does not have (R2) | extend `the_budgets_file_matches_the_plan_gates` with T4c (no goal), red first, then remove the goal | DONE | `rev5/logs/N-20-*.txt`, `rev5/evidence/N-20-check.txt` |
| N-21 | P-02 step 3, D25 | `cargo xtask resource` launched the app with the real `HOME` (`spawn` set only the four `SHAREX_*` variables), so a new release binary stops on a Keychain dialog inside the latency being measured; D25 (owner, 2026-12-19) says every timed launch gets an empty `HOME` | test `a_timed_launch_runs_with_an_empty_home_of_its_own` red first, then `HOME=<workspace>/h` in `launch_env`; real run shows the variable on the running process | DONE | `rev5/logs/N-21-*.txt`, `rev5/evidence/N-21-launch-env.txt` |
| N-22 | P-04 real run | the `commit` field of every results JSON is `git rev-parse --short HEAD` of the checkout that runs xtask (`xtask/src/resource/mod.rs:180`), not the commit of the binary given with `--bin`: the real run of P-04 measured a `$BASE` build (`48df4d2a`) and its JSON says `9150aab3`; P-06 compares `$BASE` and HEAD tables | label by the binary: a `--commit <id>` flag, or the binary's own version string if it carries one; test first, then fix before P-06 | DONE | `rev5/logs/N-22-*.txt` |
| N-23 | P-05 (code reading, then the e2e red) | `overlay_first_frame` was marked when the overlay's windows were **built** (`announce()` in `render_open`), not when a window drew content: `show_immediate` makes the OS window in a creation pass that draws nothing and draws the content in a later pass. The mark's own doc says "the first pass that drew a region overlay window". So T3e (real hotkey → `overlay_first_frame`, E-09: 246.7 ms) stopped before the window creation and the first draw | test first: the e2e order test with a gap of at least 1 ms between `overlay_window_created` and `overlay_first_frame` (red: 0.2 ms); then the flag `drawn` set in the content closure | DONE | `rev5/logs/P-05-red-gap.txt`, `P-05-green-gap.txt`, `P-05-breakit-e2e.txt` |
| N-24 | P-05 gates | `cargo clippy -p sharex-desktop --features e2e --all-targets -- -D warnings` fails in `apps/desktop/tests/e2e/idle_release.rs` (5 `println!` in helper functions, lines 128, 192, 203, 212, 213; `print_stdout` is deny, tests inside a `#[test]` fn are allowed); commit `ce05673b`, not touched by P-05 | the helpers print through the test harness's own channel or carry a reasoned `#[allow]`; red first = the clippy line | DONE | rev5/REPORT.md section N-24; logs/U-12-clippy-e2e.txt (red), logs/N-24-clippy-green.txt |
| N-25 | P-05 real run | in the tray state (main window hidden) a real hotkey takes **p50 397.6 ms** (second pass 389.5) to the first overlay frame; the same binary with the main window open takes 113.0 ms. `pressed→received` is a flat 101 ms (spread 1 ms) against 0.4 ms with the window open; `done→window_created` 65.5 against 10.5 ms; `created→first_frame` 140.5 against 22.2 ms. Hypothesis (not proven): a hidden root window runs frames only on a slow cadence, so each hand-off of the capture waits for one | decide the B8 ladder rung with U-21 from these marks; before that, read eframe 0.37's handling of a hidden root viewport and show it with a `ctx.request_repaint` timing test | NOT STARTED (belongs to U-21) | `rev5/evidence/P-05-t3e-split.txt`, `P-05-t3e-split-2.txt`, `P-05-t3e-split-window-open.txt` |
| N-26 | P-07 step 1 | the harness cannot take the P-07 samples: `soak-35` runs the 35 captures and the 5 editor cycles in one session and samples only the footprint total at S0 and S0'. P-07 needs `footprint -p` categories and `vmmap -summary` at S0, after the 35 captures only, after the 5 editor cycles only and after both (three sessions), saved as files | add a phase option to `--scenario soak-35` (`captures`, `editor`, `both`) that saves the two outputs at each point; test first (red), break-it; then take the P-07 samples; still to run: `cargo xtask resource --scenario soak-35 --phase captures` | PARTIAL (code and tests done, commit `843a213c`: 6 tests red then green, 5 break-its; the real run with the sample files is queued for a quiet machine, `logs/Q-supervisor.txt`) | `REPORT.md` P-07 |
| N-27 | owner answer S5 (2026-12-19): "change test case and condition to running in quiet env only" | every `cargo xtask resource` scenario except `size` counted whatever the machine was doing; now it reads `top` for 3 s and measures only when no other process uses more than 5 % CPU (plan P-02 step 2); otherwise it prints NOT VERIFIED, the busy processes and the command, writes no file and exits with 3; `--quiet-check` only reads the machine; the CI idle-real step turns exit 3 into a warning | the quiet path of a real scenario (`quiet check ok`) needs a quiet machine; still to run: `cargo xtask resource --scenario idle-real --runs 1 --window 30` on a quiet machine | DROPPED (replaced by N-31 on the owner's rule N1; the quiet run is no longer required) | `QUESTIONS.md` S5 |
| N-28 | owner answer S5 | the five e2e cases that measure the app (`idle_release` ×2: footprint growth; `idle_frames` ×2: frame counts; `capture_overlay`: 150 ms latency) are `#[ignore = "quiet environment only ..."]`, so a normal run reports them as not run (never as passed); `cargo xtask e2e --quiet` runs exactly those after the quiet check, NOT VERIFIED (exit 3) otherwise; a test keeps the list and the sources equal | the quiet run of the five cases (`E2E-REPORT.md` rows); still to run: `cargo xtask e2e --quiet` on a quiet machine | DROPPED (replaced by N-31 on the owner's rule N1; the quiet run is no longer required) | `QUESTIONS.md` S5 |
| N-29 | U-05 root cause | the covered main window keeps drawing; three questions are open: (1) who asks the main window for a frame every 1000 ms while an upload runs (`repaint_ms: 1000`; the progress loop asks for 100 ms), (2) why the OS occlusion report reaches the app in only 3 of 6 runs while a standalone window gets it 3 of 3, (3) whether the parked `dialog` and `toast` windows are the only visible children | find the 1000 ms requester (a repaint trace or the bridge's `repaint_ms` per pass), then repeat the covered case 5 times and count how often `occluded` is true; red first: the case itself; command: `cargo xtask e2e --quiet --suite idle_frames` | NOT STARTED (belongs to U-05 / Q-D28) | `rev5/logs/U-05-run9.txt`, `U-05-run10.txt` |
| N-30 | U-12 | `ShowOverlay{displays}` and `HideOverlay` of the card's `UiRequest` list are not in the enum, and "settings follow" stays in `Shell` (the theme needs egui) | add `ShowOverlay` and `HideOverlay` with the card that creates overlays on them (U-13 / B3), with a test that the overlay windows exist only during a capture; the theme follow stays in the UI half unless the owner wants it split; command: `cargo test -p sx-shell-core` | NOT STARTED (belongs to U-13) | `rev5/REPORT.md` section U-12 |
| N-31 | owner instruction of 2026-12-20, rule N1 of revision 6 ("not need to test in quiet env also") | rows N-27 and N-28 (owner answer S5) made every measuring scenario and five e2e cases refuse to run unless no other process used more than 5 % CPU; N1 replaces that: the load is recorded as information beside the numbers and nothing is refused | `cargo xtask resource` (every scenario except `size`) and `cargo xtask e2e --quiet` print `load: <uptime>; busiest: <top five>` and put a `load` object in the results file; `--quiet-check` names the busy processes and exits 0; `needs_quiet`, `require_quiet`, `not_verified_message` and the exit code 3 are gone; the frame-count e2e cases (start idle, covered window, idle tool windows) are no longer quiet-only, the toast case stays quiet-only because it judges the spacing of frames in ms (QUESTIONS §B) | DONE (code and 3 + 3 tests: `cargo test -p xtask` 106 + 30 + 3 + 7 + 4 passed, clippy and fmt clean; 2 break-its red then restored identical: `logs/N-31-breakit.txt`) | `rev6/REPORT.md` section N-31 |
| N-32 | found at R-03, 2026-12-20: `cargo xtask resource --check` printed "T1a: not measured" for a results file with three measured runs | `idle` stored `run n` as the run label, the report made one group per label and left the median empty (the idle-matrix variant rule) | only `idle-matrix` keeps its label (`stored_label`); the other scenarios store the empty label, so their runs are one group with a median | DONE (test red `left: None / right: Some(41.0)`, green 31 passed in `xtask/tests/resource.rs`; clippy, fmt, comments clean; commit `6850a566`) | `rev6/REPORT.md` section N-32 |
| N-33 | found at I-01, 2026-12-21: `idle-real --runs 10` died in run 10 with `top: a header has no row under it` (the app process was gone at the end of the 5-minute window) | the harness writes its results only after the last run, so nine finished runs (66 minutes) left no JSON | when a run fails after others finished, write the finished runs with a note naming the failed run, and say it on stderr; test with a failing second run | DONE (v7, P7-02, 2026-12-21; was: NOT STARTED (needs a seam to fail one run without a real app; the nine runs are read by hand from `evidence/I-01/idle-real.txt`)) | `rev6/QUESTIONS.md` §B finding 2; continued by P7-02 (v7), DONE: `logs/P7-02-real-script.txt` (kill -9 in run 3 kept 2 runs) |

---

---

## Part D · the 32 cards of the v7 plan

Columns as in Part B. `req` names the `RQ-*` ids of plan section 2. The order of work is plan section 6.1.

| id | title | req | depends on | state | attempts | last failure | reason | evidence | next |
|---|---|---|---|---|---|---|---|---|---|
| P7-01 | Pin spec, reconcile ledger | all | – | DONE | 1/3 | – | 32 rows = 32 cards; 188 total; mapping corrected against real titles (U-12 .. U-31) | `logs/P7-01-red.txt`, `logs/P7-01-real.txt`, `logs/P7-01-breakit.txt`; REPORT.md section P7-01 | P7-07 |
| P7-07 | Record fixed decisions | all | P7-01 | DONE | 1/1 | – | QUESTIONS.md section A holds D-01 … D-17 (17 rows); 19 rows that were BLOCKED-BY I-02 (E-39 … E-57) freed; no `*7-` row is BLOCKED-BY a decision | `logs/P7-07-red.txt`, `logs/P7-07-real.txt`; REPORT.md section P7-07 | P7-02 |
| P7-02 | Byte footprint, robust harness (cont. N-33) | RQ-01, RQ-23 | P7-01 | DONE | 1/3 | – | 162 xtask tests green (11 new, red first, 7 break-its); real run: physfoot = footprint -f bytes to the byte, kill -9 in run 3 kept 2 runs, D-03 flagged `loaded`; adds flags --quiet-window/--quiet-wait and one flag pair on the N1 case (REPORT.md) | `logs/P7-02-*`, `evidence/P7-02-run-script.sh`; REPORT.md section P7-02 | P7-03 |
| P7-03 | Quiet machine | RQ-23 | P7-02 | DONE | 1/3 | – | DONE "no change": H1 refuted. A/B 3 × 3 `idle-real`, Finder CPU A 28.3 % (21.0–34.3) vs B `.noindex` 36.6 % (21.6–51.0), no-app baseline 55.7 %; Finder is sizing the root volume for its own open windows (`TFSInfoSizer::SizeFolder`, vRefNum -100 '/'). Red test + break-it done, code reverted (diff kept) | `logs/P7-03-*`, `evidence/P7-03-ab-script.sh`; REPORT.md section P7-03 | P7-06 |
| P7-06 | Green CI baseline | RQ-22 | P7-03 | BLOCKED | 2/3 | – | BLOCKED: `ci` red (exit 1, twice) on a one-display machine: 10 tests in 5 suites need a width over 1080 (`displays=1`, DELL 1080×1920 only). `layout_parity` 155/155 green; the rev6 block did not return. Other ci steps green; `cargo test --workspace` 5432/0 (separately). Owner: reconnect the 2560×1440 display, run `cargo xtask ci` twice **Update 2026-12-22 (during F7-01):** the 2560×1440 display is connected again (`displays=2`); the full `cargo xtask e2e` then gave 1065 passed / 1 failed, the failing case in `idle_frames`, a suite that is unstable on two displays with or without the F7-01 change (4 of 4 rounds red with the old behaviour, 3 of 4 with the new; F7-01 REPORT). So `ci` twice green is still not reached; a retry needs that suite looked at first (not done: the card is BLOCKED after 2 tries) | `logs/P7-06-*`; REPORT.md section P7-06, `logs/F7-01-e2e/`, `logs/F7-01-idle-frames-ab.txt` | P7-04 |
| P7-04 | One T3e instrument | RQ-14 | P7-02, P7-03 | PARTIAL | 1/3 | – | scenario `hotkey-real` built (11 new tests red first, 7 break-its, 52 resource tests green); 5 real cells at 1 display: tray 482e40c0 238.1 ms (reproduces 236.8), tray 4adcb05f 365.0, tray HEAD 364.4, window-open 48.8 / 69.7. Build explains 127 of the 161 ms; 32.6 ms (second display / load) NOT separable with one display, above ±20 ms. Key 18 not 19; metric names per D-02 | `logs/P7-04-*`, `logs/P7-04-real/`, `evidence/P7-04-run-script*.sh`; REPORT.md section P7-04 | P7-05 |
| P7-05 | Release soak scenario | RQ-03, RQ-20 | P7-02, P7-03 | DONE | 2/3 | – | scenarios `soak-real` and `peak-real` built (6 new tests red first, 7 break-its; the card's seed break survived once and led to a fix; 58 resource tests green). Real, HEAD, 1 display, loaded: T1c +54.19 / +55.73 / +50.39 MiB (median 54.19 vs gate 3 = the "before" of K7-01/K7-02), 35 files and 5 cycles each; peak +51.84 / +48.20 / +47.38 MiB. Clipboard: attempt 1 DIFFERENT (another program wrote it: change counter), attempt 2 identical before/after and counter 38 → 38 | `logs/P7-05-*`, `logs/P7-05-real/`, `logs/P7-05-real-clipboard/`, `evidence/P7-05-*.sh`; REPORT.md section P7-05 | K7-01, K7-02 |
| F7-01 | Hotkey without 101 ms delay | RQ-14 | P7-04 | DONE | 1/3 | – | cause: eframe 0.37 delays every repaint request of an invisible window by 100 ms (3 places on the path); fix: `vendor/eframe` with one hunk (not on Windows) + `PromptHook::new(wake)` (a lost wake the delay had hidden). Red e2e case 102.5 ms → 0.3 ms; real, 2 displays, tray: `pressed→received` 101.4 → 0.4 ms, T3e p50 383.6 → 120.2 ms (hard gate 150 passed, goal 100 not); idle T2a 0.0/0.0199 %, soak 35 files + 5 cycles ok; full e2e 1065 pass / 1 fail (`idle_frames`, unstable on 2 displays with or without the patch). Card deviations: fix is a patched dependency, test is an e2e case, not applied on Windows | `logs/F7-01-*`, `vendor/eframe/PATCH.md`, `evidence/F7-01-*.sh`; REPORT.md section F7-01 | F7-02 |
| F7-02 | Grab parallel to overlay | RQ-14, RQ-20 | F7-01 | PARTIAL | 1/3 | – | overlay windows made ~10 ms after the press, during the grab (`RegionSelector::open/close`, hub pending request, `viewport::create_hidden`); first frame ~10 ms after the grab (was ~35). Real, one display, quiet: T3e p50 70 → 41 ms. NOT established: T3e in the D-02 state (two displays): retaken under heavy load, F7-02 p50 235 / 222 / 97 ms against F7-01 142 / 119 / 141 ms in three interleaved cells; 11 of 40 F7-02 presses had a first frame >100 ms after the grab, 0 of 40 for F7-01 (cause unknown, not load alone); may need reverting for two displays; failed grab not observed on the real app. Card names `wiring_hotkey.rs` (does not exist): tests are in `flow.rs` + e2e | `logs/F7-02-*`, `evidence/F7-02-run-script.sh`; REPORT.md section F7-02 | F7-03 |
| F7-03 | idle-window anomaly | RQ-04 | P7-02, P7-03 | PARTIAL | 1/3 | – | anomaly (181 MB, 13 s) reproduced 0/14 (10 plain + 4 profiled): footprint 46.0–48.8 MB, CPU in the window 0–1190 ms. 5 of 14 runs are over 0.05 % (0.14–0.39 %); the Time Profiler of two of them shows pointer events from the window server and the redraws they cause (no timer, no leak), so attributed to input on a machine in use, not proven by a controlled input run. No source change | `logs/F7-03/`, `evidence/F7-03-*`; REPORT.md section F7-03 | F7-04 |
| F7-04 | QoS prototype verdict (cont. U-06) | RQ-14, RQ-06 | P7-03 | DONE | 1/3 | – | verdict revert (not adopted): 4 paired real-hotkey runs (2 baseline, 2 prototype, 32 presses of which 31 complete, two displays, loaded machine): T3e p50 391.3 ms baseline vs 652.8 ms prototype (+261.5 ms, rule +5 ms), grab p50 99.7 vs 288.9 ms; the CPU leg could not be read (3 of 4 runs restarted the app), NOT VERIFIED and not needed. No QoS code in the tree, no contract test exists | `logs/F7-04/`; REPORT.md section F7-04 | K7-01 |
| K7-01 | One RGBA copy per display (cont. K-01) | RQ-03, RQ-14 | P7-05 | PARTIAL | 1/3 | – | one frame per display already true since K-01 (`54bb14a2`); new test `a_real_grab_allocates_one_frame_per_display` sees the real `capture_displays` path (2 break-its red, 1 of them only this test); 9 platform + 3 `pipeline_copy` tests green. The card's [E] gains are not there: peak-real 58.6 MB before K-01 vs 59.2 MB with it (not −44 MiB), grab hop within noise; CGBitmapContext draw (step 2) measured at 0–4 ms and not built | `logs/K7-01/`, `evidence/K7-01-ab-script.sh`; REPORT.md section K7-01 | K7-02 |
| K7-02 | Memory back after session (cont. U-11) | RQ-03 | K7-01, P7-05 | NOT STARTED | 0/3 | – | – | – | – |
| K7-03 | Small-alloc diet (cont. L8) | RQ-01 | P7-02, K7-02 | NOT STARTED | 0/3 | – | – | – | – |
| K7-04 | Start-up overlap, Metal only | RQ-10, RQ-11, RQ-15 | P7-02, P7-03 | NOT STARTED | 0/3 | – | – | – | – |
| K7-05 | Binary diet without D3/D13 | RQ-16, RQ-17, RQ-19 | P7-06 | NOT STARTED | 0/3 | – | – | – | – |
| K7-06 | Emoji table compressed | RQ-16 | K7-05 | NOT STARTED | 0/3 | – | D-04 fixed | – | – |
| K7-07 | ShellCore/AppCore split (cont. U-12, U-13) | RQ-01, RQ-13, RQ-21 | Phase A checkpoint | NOT STARTED | 0/5 | – | D-06 fixed | – | – |
| K7-08 | Own loop ui-host (cont. U-14 … U-17) | RQ-08, RQ-10, RQ-21 | K7-07 | NOT STARTED | 0/5 | – | – | – | – |
| K7-09 | Lifecycle, teardown, ui.state (cont. R-02, U-18, U-19) | RQ-01, RQ-12, RQ-13, RQ-20 | K7-08 | NOT STARTED | 0/5 | – | – | – | – |
| U7-01 | Main window family | RQ-04, RQ-11–13 | K7-09 | NOT STARTED | 0/3 | – | – | – | – |
| U7-02 | Settings and tool windows | RQ-08, RQ-21 | K7-09 | NOT STARTED | 0/3 | – | – | – | – |
| U7-03 | Editor family | RQ-03, RQ-05 | K7-09, K7-02 | NOT STARTED | 0/3 | – | – | – | – |
| U7-04 | Overlay from Down | RQ-14, RQ-20 | K7-09, F7-02, K7-01 | NOT STARTED | 0/3 | – | – | – | – |
| U7-05 | Toast/dialog not parked (cont. U-05) | RQ-08, RQ-03 | K7-09 | NOT STARTED | 0/3 | – | – | – | – |
| U7-06 | Recording bar and scrolling | RQ-20, RQ-21 | K7-09 | NOT STARTED | 0/3 | – | – | – | – |
| I7-01 | Lifecycle soak | RQ-05, RQ-03 | U7-01 … U7-06 | NOT STARTED | 0/3 | – | – | – | – |
| I7-02 | E2E flows from Down | RQ-20, RQ-14, RQ-03 | I7-01 | NOT STARTED | 0/3 | – | – | – | – |
| I7-03 | host-own default, eframe out | RQ-16, RQ-21 | I7-02 | NOT STARTED | 0/3 | – | – | – | – |
| C7-01 | Final measurement | RQ-01 … RQ-19 | I7-03 | NOT STARTED | 0/2 | – | – | – | – |
| C7-02 | Full suites and docs | RQ-21, RQ-22 | C7-01 | NOT STARTED | 0/2 | – | – | – | – |
| C7-03 | Final report, sign-off files | all | C7-02 | NOT STARTED | 0/1 | – | – | – | – |

### Mapping of the open rev6 Phase 3 rows (plan section 10.2, corrected against the real titles by P7-01)

The plan's table grouped U-13 … U-16 as "ShellCore, AppCore split" and U-17 … U-18 as "own loop, bridge". The real titles differ (U-12 is B2 and already PARTIAL; U-13 is B3; U-14 … U-17 are B4a … B4d; U-18 is B5), so the table below is the corrected one. The note in each row of Parts A to C uses it.

| rev6 row | real title | continued by |
|---|---|---|
| `U-12` | B2 ShellCore / ShellUi (PARTIAL) | K7-07 step 1 |
| `U-13` | B3 AppCore / AppUi | K7-07 |
| `U-14, U-15, U-16, U-17` | B4a, B4b, B4c, B4d (own loop) | K7-08 steps a, b, c, d |
| `U-18` | B5 control bridge | K7-09 step 1 |
| `U-19` | B6 lifecycle | K7-09 |
| `U-20` | B7 window contents on Up, dropped on Down | U7-01, U7-02, U7-03, U7-06 |
| `U-21` | B8 toast, dialog, overlay from Down | U7-04, U7-05 |
| `U-22` | B9 soak | I7-01 |
| `U-23` | B4e default switch | I7-03 step 1 |
| `U-24` | X3-b toast-gone case | U7-05 |
| `U-25` | B10 ADR and docs | C7-02 |
| `U-26` | Z5 remove eframe | I7-03 steps 2-3 |
| `U-27, U-31` | X4-2 docs | C7-02 |
| `U-28` | S3 (not feasible inside eframe) | made feasible by K7-08, closed with K7-08 |
| `U-29` | C3 (blocked by B4) | unblocked by K7-09, closed by U7-01, U7-02 |
| `U-30` | G2 (blocked by B8) | unblocked by K7-09, closed by U7-05 |
| `R-02, U-05, U-06, U-11, K-01, N-33, E-25 / P-08 (L8 step 2)` | as the plan names them | R-02 K7-09 · U-05 U7-05 · U-06 F7-04 · U-11 K7-02 · K-01 K7-01 · N-33 P7-02 · L8 K7-03 |
| `P-09` | `$BASE` profile (measurement-only) | partially mapped: closest K7-04; not built by v7 |
| `F-04` | icon buffers (DONE, record only) | none; K7-03 re-measures small owners |
| `I-03` | apply verdicts | superseded by P7-07 |
| `I-04a, I-04b` | STEP 2 re-runs | superseded by the Phase A checkpoint and plan section 9.1 |
| `I-04c, C-01` | STEP 2 re-run, final measurement | superseded by C7-01 |
| `C-05, C-06` | sign-offs, final report | superseded by C7-03 |

### Checkpoint 0 (2026-12-21, after P7-01)

Cards in the plan: 32. New rows: 32. Ledger total: 156 + 32 = 188. New rows by state: 31 NOT STARTED, 1 DONE (P7-01). Every decision of plan section 3 is fixed; no row is BLOCKED-BY a decision. Next cards: P7-07, then P7-02.
