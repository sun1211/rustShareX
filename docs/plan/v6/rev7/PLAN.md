# PLAN v7 · Reaching the remaining resource targets (self-contained, no open decisions)

**Product:** ShareX Rust port (`rust_migrate`), macOS, Apple M1 · **Starting point:** HEAD `5b3e9c45` (release numbers of build `6850a566`) · **Written:** 2026-12-21
**Supersedes for execution:** the remaining rows of `docs/plan/v7/plan_v6_rev5_remain.md` and `docs/plan/v6/rev6/TASKS.md`. The v6 plan (`docs/plan/v6/PLAN_v6_improve_resource_consume.md`) stays the spec for every card it names; this file is the order of work.

> **How this file is meant to be used.** It is written so it can be carried out from start to end **without waiting for any answer**. Every decision is fixed in §3. Every place where the older plans said "STOP and ask" has a fixed fallback action in §9.3. A card that cannot reach its goal is recorded as PARTIAL or FAIL with evidence, and the script goes on. The plan guarantees that work never waits. It does **not** guarantee that every target is met: some targets are expected to FAIL even after all work (§6.3), and the final report says so honestly.

---

## Contents

0. Execution contract (rules that bind every card)
1. Context: targets, current numbers, why the gap exists
2. Step 1 · Requirements
3. Decisions: all fixed
4. Step 2 · Gap table and common causes
5. Step 3 · Cards (P → F → K → U → I → C)
6. Order, size, dependency graph, expected end state
7. Risks and their fixed responses
8. NOT VERIFIED: out of scope, never blocking
9. Step 4 · Workflow per card, loop guard, fallbacks
10. TASKS.md ledger (new rows) and checkpoint 0
11. Commands and real-run recipes
12. Appendix: tools, log templates, file layout

---

## 0. Execution contract

All v6 rules still apply (v6 §0.4 EC1–EC12, §4, §12.1). The ones that matter most:

| # | Rule |
|---|---|
| R1 | Cards run in the order of §6.1. One card is IN PROGRESS at a time. |
| R2 | No substitution: the approach written in the card is the approach. If it cannot work, use the card's **Fallback** line (§9.3), never an improvised workaround. |
| R3 | No extra work: no refactor, feature or cleanup beyond the card. |
| R4 | Done means shown running: unit/e2e green is necessary, never enough. Every card has a **Real run** on the real app with pasted output. |
| R5 | Red first: every new test is shown failing for the right reason, then green, then broken on purpose (break-it) and shown red again. |
| R6 | Before → after with the same command on the same machine for every number. No before, no pass. |
| R7 | Nothing is changed to pass: no gate, threshold, test, expected value or baseline is edited to turn a result green. |
| R8 | A gate prints how many items it checked; 0 checked is not a pass. `cargo xtask trace --card V6-*` / `*7-*` is **not** a gate (it checks 0 ids). |
| R9 | Regression sweep after every product change: stripped binary size, one `idle-real` run, the card's suites; worse than the ±10 % band (size: +100 KB) is a FAIL of the card. |
| R10 | Flakes: a red the card cannot explain is run alone 10×; 10/10 green = flake, logged in `handoffs/flakes.md`, work goes on. Never retry-wrap, edit or ignore a test. |
| R11 | Commits: local, one per card (sub-steps as listed), Conventional Commits, `Refs: <card id>`, no AI trailer. No push. |
| R12 | Real runs drive the real app on this Mac: launch, inject keys (`TOOLS/inject`), second launch, close windows by Accessibility API, read with OS tools. Windows appear on the owner's displays; this was accepted by the owner on 2026-12-15 (v6 §0.5). Runs longer than 10 minutes are announced in the card's handoff first. |
| R13 | Never stop or touch a process the card did not start. Never type into another app. Before injecting keys, `pgrep -fl sharex-desktop` lists only the card's own process. |
| R14 | Measuring rules: release build for absolute numbers; e2e build for logic and relative numbers only. Footprint read in **bytes** (after P7-02). Hard gate verdict only from a quiet run (D-03); loaded runs are kept as information. Borderline rule: a 3-run median within ±10 % of a hard gate → 10 runs, report min/median/max; the limit does not move. |

Evidence block, pasted for every real-run line: `card · criterion · command · verbatim output · PASS | FAIL | NOT VERIFIED`.

---

## 1. Context

### 1.1 The four targets (owner, 2026-12-15, v6 §0.1, §1.2)

| # | Target | Hard gate | Goal |
|---|---|---|---|
| T1 | RAM, tray idle (physical footprint) | ≤ 40 MB | < 30 MB |
| T2 | No CPU when idle | ≤ 0.05 % CPU, ≤ 1 wake-up/s, 0 frames | ≤ 0.01 %, ≤ 0.2/s |
| T3 | Start-up and idle → active | ≤ 200 ms p50; overlay ≤ 150 ms | ≤ 120 ms |
| T4 | Bundle on disk | no growth; binary ≤ 38 MB | ≤ 30 MB |

### 1.2 Where the app is today (rev6 report, 2026-12-21, release `6850a566`, empty `HOME`, loaded machine)

| Gate | `$BASE` (2026-12-19) | Now | Verdict |
|---|---|---|---|
| T1a footprint tray idle | 74 MB | 40 / 41 / 40 MB (9 more runs: 40 ×6, 41 ×3) | at the limit, goal missed |
| T1b footprint +5 s | 74 | 41 | met |
| T1c growth after session | e2e +226 MB / 35 captures | e2e: 35 captures +8…+11; editor sessions +65; idle-return +6.0 | not met; not measured on release |
| T1d window open idle | 72 | 47 / 48 / 54 (one run spiked to 181 MB, 13.3 s CPU) | met at median; anomaly unexplained |
| T2a CPU | 0.1097 % | 0.0033 % | met |
| T2b wake-ups/s | 1.58 | 0.01 | met |
| T2c frames idle | – | 0, except a window covered by another app draws 60 passes / 5 s | not met in the covered case |
| T2d threads | 20 | 9 | met |
| T3a start → tray p50 | 266 ms | 227.7 (A/B pooled 217.6) | not met |
| T3b start → window | 310.2 | 275.4 (max 327.5) | met at p50 |
| T3c wake → first frame | 145.2 | 143.6 | met |
| T3d wake from Linger | – | state does not exist (needs design B) | not measurable |
| T3e hotkey → overlay | 246.7 | 397.6 / 389.5 (2 displays, tray, loaded) vs 235.6 / 236.8 (1 display, quiet, older build) | not met; not reconciled |
| T3f start CPU to +5 s | 0.31 s | 0.33 s | not met |
| T4a stripped binary | 54.45 MB | 49.93 MB | not met |
| T4b gzip / xz | 23.24 / 15.22 | 21.82 / 14.58 | not met |
| CI | – | `cargo xtask ci` exit 1: 1057 passed, 56 failed (all `layout_parity`, "task-settings not found"); the suite alone 155/155 | not green in one run |

### 1.3 Why the gap exists (the analysis behind this plan)

- **Against public references the app is already ahead on comparable metrics:** footprint 40 MB vs ~47 MB private commit for a Rust+egui screenshot tool (PinSight, Windows); idle CPU 0.0033 % vs 0.2 %; start-up CPU 0.33 s vs 0.6 s; compressed binary 14.6 MB vs ShareX's ~100 MB installer. The "5 MB" figure in such references is a Windows working-set trim (`SetProcessWorkingSetSize`), not freed memory; macOS `phys_footprint` has no equivalent and on Apple Silicon also counts GPU memory.
- **The remaining targets are stricter than any reference**, and what blocks them is structural:
  - eframe keeps the root window, Metal device, egui context and fonts for the whole process and initialises them before app code runs (~130 of 175 ms before `tray_ready`). T1 < 30 MB, T3a with margin, T3d and the covered-window case need **design B** (own loop, UI stack only while a window is wanted). The B0 spike measured 13.6 MB at S0 and 151 ms to tray.
  - The hotkey path has a flat **101 ms** between key press and the app receiving it in the tray state (0.4 ms with a window open), then grab 87 ms, window created 65 ms, first frame 140 ms, all in series.
  - Memory kept after a session: Skia and malloc caches, editor viewport, three RGBA copies per display per capture.
  - Binary: 9 MB emoji table stored raw, cold crates built for speed, `panic = "abort"` declined (D3, kept).

---

## 2. Step 1 · Requirements

`V6` = `docs/plan/v6/PLAN_v6_improve_resource_consume.md`. Card P7-01 (done) replaced each section anchor below with the exact `path:line`.

| id | Requirement | Source | Type | How to test |
|---|---|---|---|---|
| RQ-01 | Tray-idle footprint, highest sample from +30 s to +5 min, ≤ 40 MB (goal < 30) | V6 §1.2 T1a (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:179`); rev5 D16 (`docs/plan/v6/rev5/QUESTIONS.md:34`, `rev5/TASKS.md:566`) | NONFUNC | `resource --scenario idle-real --runs 3`, bytes |
| RQ-02 | Footprint at +5 s ≤ 60 MB (goal ≤ 40) | V6 §1.2 T1b (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:180`) | NONFUNC | same |
| RQ-03 | Footprint after a session (S0′) ≤ S0 + 3 MB (goal + 1) | V6 §1.2 T1c (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:181`), §1.1 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:165`) | NONFUNC | `soak-real` (release) |
| RQ-04 | Window-open idle ≤ 55 MB at 1× (goal ≤ 45) | V6 §1.2 T1d (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:182`) | NONFUNC | `idle-window --runs 3` |
| RQ-05 | 50 open/close cycles grow ≤ 2 MB | V6 §1.2 T1e (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:183`) | NONFUNC | lifecycle soak |
| RQ-06 | Idle CPU over 5 min ≤ 0.05 % (goal ≤ 0.01) | V6 §1.2 T2a (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:184`) | NONFUNC | `idle-real` top window |
| RQ-07 | Idle wake-ups ≤ 1/s (goal ≤ 0.2) | V6 §1.2 T2b (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:185`) | NONFUNC | same |
| RQ-08 | 0 egui frames in 5 s with a window open and idle, also when covered by another app | V6 §1.2 T2c (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:186`), §1.3 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:207`), G4 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:636`) | BEHAV | e2e `idle_frames` |
| RQ-09 | ≤ 12 threads at S0 (goal ≤ 9) | V6 §1.2 T2d (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:187`) | NONFUNC | `ps -M` |
| RQ-10 | Start → tray ready p50 ≤ 200 ms, p95 ≤ 250 (goal ≤ 120) | V6 §1.2 T3a (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:188`) | NONFUNC | `start-silent --runs 10` |
| RQ-11 | Start → main window first frame ≤ 300 ms | V6 §1.2 T3b (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:189`) | NONFUNC | `start-window --runs 10` |
| RQ-12 | Wake from Down → first frame ≤ 200 ms (goal ≤ 150) | V6 §1.2 T3c (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:190`) | NONFUNC | `wake-main` |
| RQ-13 | Wake from Linger ≤ 100 ms (goal ≤ 50) | V6 §1.2 T3d (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:191`) | NONFUNC | `wake-main` in Linger |
| RQ-14 | Hotkey → overlay first frame ≤ 150 ms (goal ≤ 100), tray state, both displays | V6 §1.2 T3e (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:192`); D-02 | NONFUNC | `hotkey-real` |
| RQ-15 | CPU from start to +5 s ≤ 0.30 s (goal ≤ 0.15) | V6 §1.2 T3f (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:193`) | NONFUNC | `ps -o time` |
| RQ-16 | Stripped binary ≤ 38 MB (goal ≤ 30) | V6 §1.2 T4a (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:194`) | NONFUNC | `resource --scenario size` |
| RQ-17 | gzip -9 ≤ 17 MB, xz -9e ≤ 11 MB | V6 §1.2 T4b (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:195`) | NONFUNC | same |
| RQ-18 | `.app` ≤ binary + 2 MB | V6 §1.2 T4c (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:196`) | NONFUNC | out of scope (§8) |
| RQ-19 | No growth beyond the size ratchet (+100 KB) | V6 §1.2 T4d (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:197`) | NONFUNC | `resource --check` |
| RQ-20 | A capture is never lost, whatever state the UI is in | CLAUDE.md rule 2 (`CLAUDE.md:12`); V6 B6 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:790`) | BEHAV | pipeline safety tests, teardown mid-pipeline |
| RQ-21 | Look and behaviour stay at parity; visual baselines unchanged | V6 §4 rule 6 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:347`) | LOOK | `e2e --visual` |
| RQ-22 | `cargo xtask ci` green in one run, twice in a row | V6 EC4 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:119`), P0.7 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:385`) | SETUP | `cargo xtask ci` |
| RQ-23 | Every number has before/after; nothing edited to pass; gates print a checked count | V6 EC6, EC7, EC12 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:121`, `docs/plan/v6/PLAN_v6_improve_resource_consume.md:122`, `docs/plan/v6/PLAN_v6_improve_resource_consume.md:127`) | SETUP | handoff review |
| RQ-24 | A release build contains no control channel | V6 I14 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md:426`, `docs/plan/v6/PLAN_v6_improve_resource_consume.md:786`) | CONTRACT | `release_has_no_e2e` |

---

## 3. Decisions: all fixed

Every question that could stop the work is answered here. The value in **Fixed value** is applied. The owner may override a row only by editing this file **before** the card it affects starts; otherwise the value stands and nobody waits.

| # | Question | Fixed value | Basis | Cards |
|---|---|---|---|---|
| D-01 | How is T1a read? | **In bytes**: pass when the highest sample ≤ 40 × 2²⁰ B (41,943,040 B). Whole-MB values are also shown. | removes rounding as a pass condition | P7-02, C7-01 |
| D-02 | Which state judges T3e? | **Tray state, main window hidden, both displays on** (the user's state). Window-open state recorded as information. | the user's real state | P7-04, F7-01, F7-02, U7-04 |
| D-03 | What is a quiet run? | Pre-check: 30 s `top`; quiet = no other process above 10 % CPU. If not quiet: wait 10 min and retry, up to 3 times. After 3 failed tries the run is taken anyway, flagged `loaded`, and its verdict is marked `loaded` in the report. Work never waits longer. | no blocking; honest flag | all measuring cards |
| D-04 | Emoji table | **Store compressed** (deflate at build time, decode on first use of the picker). Data unchanged, no feature removed; D13's "keep the table" is honoured. | −6…−7 MB, no loss | K7-06 |
| D-05 | T4a/T4b with D3 = no | **Gates unchanged** (R7). D3 stays **no** (12 `catch_unwind` sites, RQ-20). If T4 still fails after K7-05/K7-06, it is reported FAIL with the remaining gap. | R7, RQ-20 | C7-01 |
| D-06 | Enter design B? | **Yes**, after Phase A (K7-01…K7-06) is DONE or PARTIAL. | the only route to T1 goal, T3a margin, T3d, covered window | K7-07 onward |
| D-07 | Windows appear on the owner's screen during runs | **Accepted** (owner answer 2026-12-15, v6 §0.5). No isolation work is built. Long runs are announced in the handoff. Before injecting keys, R13 applies. | existing owner answer | all real runs |
| D-08 | Purge Skia/malloc caches after a session? | **Yes**, provided editor reopen grows by ≤ 20 ms; otherwise use a lower cache limit instead of purging. | T1c | K7-02 |
| D-09 | "G-17" cited but undefined | **Dropped.** The citation is marked "undefined, dropped by D-09" in the ledger. | no file defines it | P7-01 |
| D-10 | Execution mode (v6 D14) | **One agent doing every role directly** (the mode of the UI-parity work and of rev6). The red-first, break-it and real-run rules still apply in full. | rev6 practice | all |
| D-11 | T3e still > 150 ms after Phase A | **Continue**; T3e is judged again at U7-04 with the ladder rung 0 → 1 → 2 applied automatically. | no blocking | F7-02, U7-04 |
| D-12 | v6 Revision 4 additions (EC11, EC12, flake rule, resume rule, borderline rule, ±1 MB check) | **Confirmed**; they are R8–R10, R14 here. | – | all |
| D-13 | v6 D10, D11 (F-HIST-11, visual baselines) | **Already closed** by earlier work (ci-stage gates pass). If a visual baseline turns red: the code is fixed, the baseline is never updated (R7). | R7 | all |
| D-14 | Owner sign-offs (OS-1…OS-4) | **Non-blocking.** The card is DONE when visual baselines are unchanged; side-by-side files are produced for a later look and listed in the final report. | v6 §12.4 | U7-05, C7-03 |
| D-15 | Design-B parity difference not closed in 2 commits | Fixed fallback: keep `host-own` behind its feature (eframe stays default), record the difference, finish the remaining Phase B cards that do not depend on the default switch, skip I7-03, go to C. | no blocking | K7-08 … I7-03 |
| D-16 | Linger and pre-warm | Linger **60 s**, pre-warm on hotkey and on second launch (v6 D4). | v6 D4 | K7-09 |
| D-17 | New crate for the core | `sx-shell-core` holds ShellCore **and** AppCore (v6 D8, assumption A-1). If `cargo xtask layers` refuses AppCore there: AppCore goes into a new crate `sx-app-core` at L3 with the same rules. | no blocking | K7-07 |

---

## 4. Step 2 · Gap table (from the rev6 evidence; every card's CHECK step re-confirms on the real app)

Types: SETUP · STATE · CONTRACT · STRUCT · LOOK · BEHAV · NONFUNC · EXTRA. Severity: S0 matches · S1 minor · S2 structural · S3 rebuild · S4 unreachable.

| id | Variant | Type | Sev | Difference | Spec | Current | Evidence | Cause | Req |
|---|---|---|---|---|---|---|---|---|---|
| G-01 | tray idle | NONFUNC | S2 | no margin; goal missed | ≤ 40 / < 30 MB | 40/41/40 | `docs/plan/v6/rev6/evidence/I-01-idle-real-5min/idle-real.json` | CC1, CC3 | RQ-01 |
| G-02 | 35 captures (e2e) | NONFUNC | S2 | growth | ≤ +3 MB | +8/+10/+11 | `logs/F-03-captures-after-x3.txt` | CC3, CC4 | RQ-03 |
| G-03 | editor sessions (e2e) | NONFUNC | S2 | growth | ≤ +3 MB | +65/+66/+65 | `logs/F-03-soak-after-x3.txt` | CC3 | RQ-03 |
| G-04 | idle-return after captures | NONFUNC | S1 | growth | ≤ +3 MB | +6.0 | `logs/U-11-idle-release.txt` | CC3 | RQ-03 |
| G-05 | release soak | SETUP | S4 | no instrument | RR-12 | none | rev6 report §11 | CC2 | RQ-03 |
| G-06 | window idle run 3 | NONFUNC | S2 | unexplained spike | ≤ 55 MB | 181 MB, 13.3 s CPU | `evidence/I-01/` | unknown | RQ-04 |
| G-07 | window covered | BEHAV | S3 | draws | 0 frames | 60 passes / 5 s | `logs/R-01-e2e-green3.txt` | CC1 | RQ-08 |
| G-08 | start → tray | NONFUNC | S3 | slow | ≤ 200 ms | 227.7 (A/B 217.6) | `evidence/I-01-ab-start/` | CC1, CC5 | RQ-10 |
| G-09 | start → window worst | NONFUNC | S1 | slow tail | ≤ 300 ms | max 327.5 | I-01 | CC1 | RQ-11 |
| G-10 | hotkey → overlay | NONFUNC | S3 | slow | ≤ 150 ms | 397.6/389.5 (2 displays), 236 (1 display) | `docs/plan/v6/rev5/evidence/P-05-real-run.txt`, `docs/plan/v6/target-verdict/README.md` §3 | CC5, CC4, CC1 | RQ-14 |
| G-11 | hotkey pressed → received | BEHAV | S2 | flat delay | part of RQ-14 | 101.4 ms (0.4 with window open) | P-05 | CC5 | RQ-14 |
| G-12 | start CPU | NONFUNC | S2 | high | ≤ 0.30 s | 0.33 | I-01 | CC1, CC5 | RQ-15 |
| G-13 | stripped binary | NONFUNC | S3 | large | ≤ 38 MB | 49.93 | size result | CC6 | RQ-16 |
| G-14 | compressed binary | NONFUNC | S3 | large | ≤ 17 / ≤ 11 | 21.82 / 14.58 | same | CC6 | RQ-17 |
| G-15 | wake from Linger | STATE | S4 | state missing | ≤ 100 ms | n/a | report §6.1 | CC1 | RQ-13 |
| G-16 | tray-only holds no UI object | STRUCT | S3 | root window kept | 0 | 1 | `ui_lifecycle` (R-02 red) | CC1 | RQ-01 |
| G-17x | full ci | SETUP | S2 | red block | exit 0 | 56 × layout_parity | `logs/CI-final.txt` | CC2 | RQ-22 |
| G-18 | 10-run idle file | SETUP | S2 | results lost | keep finished runs | 9 runs lost | ledger N-33 | CC2 | RQ-23 |
| G-19 | precision | SETUP | S1 | rounding decides T1a | bytes | whole MB | report §3 | CC2 | RQ-01 |

### Common causes

| CC | Cause | Gaps | Card(s) |
|---|---|---|---|
| CC1 | eframe keeps root window, GPU device, egui context, fonts; initialises before app code | G-01 goal, G-07, G-08, G-09, G-12, G-15, G-16 | K7-04 (eframe phase), K7-07 → K7-08 → K7-09 |
| CC2 | measurement chain imprecise, noisy, fragile | G-05, G-17x, G-18, G-19, T3e disagreement | P7-02 … P7-06 |
| CC3 | memory kept after a session (Skia, malloc, editor) | G-02, G-03, G-04, G-01 margin | K7-02, K7-03 |
| CC4 | three RGBA copies per display per capture | G-02, G-10 | K7-01 |
| CC5 | serial work on hotkey and start paths | G-08, G-10, G-11, G-12 | F7-01, F7-02, K7-04 |
| CC6 | binary content (emoji raw, cold crates for speed, duplicates) | G-13, G-14 | K7-05, K7-06 |

---

## 5. Step 3 · Cards

**DoD (standard Done-when, applies to every card):** red output saved → green; real run PASS in every variant; app log scanned with no new error/warning (or "none" written); regression sweep R9 not worse than the previous DONE card; traced to its RQ ids; evidence files in `docs/plan/v6/rev7/logs/`; report section in `docs/plan/v6/rev7/REPORT.md`; ledger row updated; one commit; worktree clean.

**Attempt budget:** 3 per card; 5 for K7-07, K7-08, K7-09. **Fallback:** every card has one; it is applied automatically when the card goes STUCK (§9.2).

Work folder: `docs/plan/v6/rev7/` (PLAN.md = this file, TASKS.md, REPORT.md, QUESTIONS.md for review notes only, HANDOFF.md, `logs/`, `handoffs/`).

### P · Prerequisites

#### P7-01 · Pin the spec and reconcile the ledger
| Field | Content |
|---|---|
| Task | Pin every RQ to `path:line`, add the 32 rows of §10 to TASKS.md, mark the older rows this plan continues. |
| Requirement | RQ-01 … RQ-24 |
| Evidence | rev6 report §12: 156 rows (42 DONE, 33 PARTIAL, 52 NOT STARTED, 22 BLOCKED-BY, 1 PARKED, 3 NOT VERIFIED, 3 DROPPED); "G-17" undefined |
| Expected | V6 §1.2, §0.4, §12 |
| Depends on | none |
| Steps | 1 copy this file to `docs/plan/v6/rev7/PLAN.md` · 2 `grep -n` each T-id row in V6 and write the line into §2 · 3 create `docs/plan/v6/rev7/TASKS.md`: copy the 156 rows of `docs/plan/v6/rev6/TASKS.md` unchanged, append the 32 rows of §10 · 4 in the copied rows, add "continued by <card>" to N-33 (P7-02), U-06 (F7-04), K-01 (K7-01), L8 (K7-03), U-13…U-27 and U-31 (K7-07…I7-03 per §10.2), R-02 (K7-09), U-05 (U7-05), U-11 (K7-02); mark "G-17" citations "undefined, dropped by D-09"; never delete a row · 5 count rows |
| Tests | T-P1a: rows matching `^\| [PFKUIC]7-` = 32 = cards in PLAN.md · T-P1b: total data rows = 188. Red first (run before step 3: 0 and 156). |
| Break-it | delete one new row → T-P1a prints 31 (red); restore |
| Real run | n/a for the app (docs card); the real run is the count on the real repo plus the break |
| Verify | `grep -c '^| [PFKUIC]7-' docs/plan/v6/rev7/TASKS.md` → 32; total-row count → 188 |
| Done when | DoD; the §10.2 mapping table is in TASKS.md |
| Fallback | if the U-13…U-31 contents cannot be matched one to one, map each old row to the closest card and write "partially mapped" in its reason |

#### P7-02 · Byte-precise footprint; harness keeps finished runs (continues N-33)
| Field | Content |
|---|---|
| Task | Footprint in bytes; each run written when it ends; a bad `top` sample does not abort; the quiet pre-check of D-03. |
| Requirement | RQ-01, RQ-23 (G-18, G-19) |
| Evidence | report §3 "read in whole MB"; §11 "run 10 died (`top: a header has no row under it`)" |
| Expected | D-01, D-03; V6 E-02 (harness within ±1 MB of a manual reading at the same second; here ±0.2 MB) |
| Depends on | P7-01 |
| Steps | 1 build `TOOLS/physfoot` (§12.1) · 2 `xtask/src/resource/sample.rs`: call `physfoot <pid>` by argv, store `footprint_bytes` next to the whole-MB value · 3 append each finished run to `target/resource/<scenario>.jsonl` at once; the summary JSON is built from the `.jsonl` · 4 a `top` parse failure is retried once, then recorded as `failed_sample` and the run goes on · 5 pre-run quiet check per D-03; the `load` block holds the check result and `quiet: true/false`; `--check` marks verdicts of non-quiet runs `loaded` · 6 T1a verdict in bytes (D-01) |
| Tests | `xtask/tests/resource.rs`: `reads_the_footprint_in_bytes`, `a_failed_run_keeps_the_finished_runs`, `top_without_a_row_is_a_failed_sample_not_an_abort`, `a_loaded_run_is_marked_loaded_in_the_verdict`, `t1a_is_judged_in_bytes` (41,943,041 B → FAIL; 41,943,040 B → PASS). All red first. |
| Break-it | write results only at the end → test 2 red; parse MB → test 1 red; compare whole MB → test 5 red |
| Real run | `cargo xtask resource --scenario idle-real --runs 3 --bin <release>`; during run 3 `kill -9` the app → runs 1–2 present in `.jsonl`; at one sample second `physfoot` vs `footprint -p` within 0.2 MB (both pasted) |
| Verify | `cargo test -p xtask resource`; the real run; `cargo xtask resource --check --out <dir>` |
| Done when | DoD; N-33 → "continued by P7-02, DONE" |
| Fallback | if `proc_pid_rusage` is refused for the pid, parse `footprint -p` "phys_footprint" in bytes (`footprint -p <pid> -f bytes` or the bytes column) and record the method |

#### P7-03 · Quiet measuring machine (Finder load)
| Field | Content |
|---|---|
| Task | Find and remove the Finder/Spotlight load that the harness's per-start `HOME` folders may cause. |
| Requirement | RQ-23 |
| Evidence | report §3 "Finder at 68–80 % CPU during the whole pass" |
| Expected | D-03: no other process > 10 % CPU in the pre-check |
| Depends on | P7-02 |
| Steps | 1 hypothesis H1: new empty `HOME` per start is indexed by Spotlight/Finder · 2 A/B, 3 × `idle-real` each: today's root vs a parent folder `$SCRATCH/sharex-homes.noindex` (the `.noindex` suffix and a `.metadata_never_index` file) · 3 keep the variant with the lower Finder CPU; make it the harness default |
| Tests | `xtask/tests/resource.rs::home_roots_live_under_an_unindexed_parent` (red first) |
| Break-it | remove the suffix/marker → test red |
| Real run | 3 × `idle-real`; `load` blocks pasted for both variants |
| Verify | test; runs |
| Done when | DoD, or DONE "no change" if Finder load is not caused by the harness (evidence: equal load in both variants) |
| Fallback | the load is outside the code: record it; D-03 retry rule handles every later run; continue |

#### P7-04 · One T3e instrument; reconcile 236 vs 398 ms
| Field | Content |
|---|---|
| Task | A `hotkey-real` scenario with a mark at every hop, run as a matrix that explains the 160 ms difference. |
| Requirement | RQ-14 |
| Evidence | `target-verdict/README.md` §3 (235.6 ms, 1 display, `482e40c0`); `P-05-real-run.txt` (397.6 ms, 2 displays, `4adcb05f`; hops 101.4 / 87.4 / 65.5 / 140.5 ms) |
| Expected | T3e ≤ 150 ms; D-02 |
| Depends on | P7-02, P7-03 |
| Steps | 1 `xtask/src/resource/scenario.rs`: scenario `hotkey-real` = RR-2 tray seed, RR-5 `TOOLS/inject 19 ca` 10 times 3 s apart, read marks from the perf file · 2 marks in the app (if missing): `hotkey_pressed` (inject time from the harness), `hotkey_received`, `grab_start`, `grab_done`, `window_created`, `overlay_first_frame` · 3 per press close the overlay with Esc (`inject 53 ""`) · 4 matrix: state {tray, window open} × build {`482e40c0`, HEAD}, 2 displays |
| Tests | `xtask/tests/resource.rs::hotkey_real_builds_ten_presses_with_the_tray_seed`, `::parses_the_split_marks_of_p05` (fixture = P-05 output). Red first. |
| Break-it | drop one mark from the parser → test 2 red |
| Real run | the 4-cell matrix, p50 per hop per cell |
| Verify | tests; `cargo xtask resource --scenario hotkey-real --runs 10 --bin <b>` per cell |
| Done when | DoD; REPORT names which factor(s) (build, state, load) explain the difference within ±20 ms |
| Fallback | if not explained: record the matrix as is; HEAD tray-state p50 becomes the T3e "before" for F7-01 |

#### P7-05 · Release soak and peak scenarios (T1c on release)
| Field | Content |
|---|---|
| Task | Add `soak-real` (RR-12) and `peak-real` (RR-13). |
| Requirement | RQ-03, RQ-20 |
| Evidence | report §11 "no release script injects real captures" |
| Expected | V6 §1.1 S0′, RR-12, RR-13; seed `AfterCaptureJob = SaveImageToFile` |
| Depends on | P7-02, P7-03 |
| Steps | 1 `soak-real`: tray seed; S0 at +60 s; 35 × (`inject 19 ca`, 4 s); 5 × (RR-6 wake, 2 s, RR-7 close, 2 s); 90 s; S0′ · 2 assert 35 files under `$RR/p/Screenshots/` · 3 `peak-real`: sampler at 4 Hz for 6 s around one press; peak − pre-press value |
| Tests | `::soak_real_seeds_save_only_so_the_clipboard_is_untouched`, `::soak_real_counts_the_saved_files`. Red first. |
| Break-it | remove the seed → test 1 red |
| Real run | `soak-real --runs 3`, `peak-real --runs 3` on HEAD; clipboard listing (`osascript -e 'clipboard info'`) identical before/after |
| Verify | tests; runs |
| Done when | DoD; results are the "before" of K7-01, K7-02 |
| Fallback | if the 5 wake/close cycles fail to close a window, run the 35 captures only and record the reduced scenario |

#### P7-06 · Green CI baseline
| Field | Content |
|---|---|
| Task | `cargo xtask ci` exits 0 twice in a row; the `layout_parity` block explained or proven a flake. |
| Requirement | RQ-22 |
| Evidence | `logs/CI-final.txt`: 56 × "not found: window \"task-settings\""; suite alone 155/155 |
| Expected | V6 P0.7 |
| Depends on | P7-03 |
| Steps | 1 `caffeinate -d -i &` for the run; run `cargo xtask ci` · 2 if the block returns: `pmset -g log` around the failure time (display sleep, lock), read how the window lookup handles a lost display · 3 fix the cause (harness or product) without changing any expected value · 4 run `ci` twice |
| Tests | existing suites; if a defect is fixed, a test that waits on the window without a sleep (red first) |
| Break-it | revert the fix → the new test red (only if a fix was made) |
| Real run | `cargo xtask ci` × 2 (drives the real e2e app) |
| Verify | `cargo xtask ci; echo $?` twice |
| Done when | DoD, two exit 0 |
| Fallback | after 3 attempts: run `layout_parity` alone 10×; 10/10 green → flake (R10), logged; the card is PARTIAL with "ci green except a logged flake"; every later card judges ci per suite |

#### P7-07 · Record the fixed decisions
| Field | Content |
|---|---|
| Task | Copy §3 into `docs/plan/v6/rev7/QUESTIONS.md` as "fixed decisions" and set every dependent ledger row free. |
| Requirement | all |
| Evidence | §3 |
| Expected | no row is BLOCKED-BY a decision |
| Depends on | P7-01 |
| Steps | 1 write the table · 2 set K7-06 and K7-07 from BLOCKED-BY to NOT STARTED with reason "D-04/D-06 fixed" |
| Tests | n/a (no code): the check is `grep -c 'BLOCKED-BY D' TASKS.md` → 0 for `*7-` rows |
| Break-it | n/a (no code) |
| Real run | n/a (no code) |
| Verify | the grep |
| Done when | grep 0 |
| Fallback | n/a |

### F · Behaviour

#### F7-01 · Hotkey reaches the app without the 101 ms delay
| Field | Content |
|---|---|
| Task | In the tray state the hotkey reaches capture dispatch in ≤ 10 ms. |
| Requirement | RQ-14 |
| Evidence | P-05: `pressed → received` 101.4 ms flat (spread 1 ms); 0.4 ms with window open |
| Expected | hop ≤ 10 ms [D]; T3e ≤ 150 |
| Depends on | P7-04 |
| Steps | 1 add marks OS callback → sink → kernel dispatch (if P7-04 did not) · 2 test hypotheses in order, one attempt each: **H1** the sink waits for a UI frame / `logic()` pass that the hidden root runs on a ~100 ms cadence; **H2** the event loop sleeps in `WaitUntil` of a ~100 ms deadline (`request_repaint_after(100ms)` somewhere); **H3** the run loop does not service the event while inactive · 3 smallest change: the hotkey sink dispatches the capture command to the kernel directly from its thread and wakes the UI through `UiWaker` (no wait for a frame) |
| Tests | `apps/desktop/tests/wiring_hotkey.rs::a_hotkey_with_the_ui_hidden_dispatches_the_capture_before_any_frame` (fake hotkey, hidden root; dispatch observed with the frame counter unchanged). Red first. |
| Break-it | route the dispatch through `logic()` again → red |
| Real run | `hotkey-real`, tray: `pressed → received` p50 ≤ 10 ms; whole T3e recorded |
| Verify | test; `cargo xtask e2e --suite capture_hotkey`; `hotkey-real --runs 10` |
| Done when | DoD; gain [E] −90 ms |
| Fallback | if H1–H3 are all false (delay inside OS delivery): record the hop as fixed cost, card PARTIAL, continue with F7-02 |

#### F7-02 · Grab runs in parallel with overlay creation
| Field | Content |
|---|---|
| Task | The grab starts on a worker when the hotkey arrives, while the overlay windows are created; the overlay draws when the pixels arrive. |
| Requirement | RQ-14, RQ-20 |
| Evidence | P-05: grab 87.4 → window created 65.5 → first frame 140.5, in series |
| Expected | T3e ≤ 150; permission rule unchanged; overlay shows the frozen picture; a failed grab loses nothing |
| Depends on | F7-01 |
| Steps | 1 hotkey sink starts the grab job and sends `WantOverlay` with no gap · 2 overlay window created with no content; first content frame when pixels arrive · 3 failed grab → overlay closed, error path as today |
| Tests | `wiring_hotkey.rs::the_overlay_window_is_requested_before_the_grab_ends` (fake capturer 200 ms), `::a_failed_grab_closes_the_overlay`. Red first. Existing overlay guard stays green. |
| Break-it | serialise again → test 1 red |
| Real run | `hotkey-real` tray; `winlist` shows overlays appear and vanish |
| Verify | tests; `cargo xtask e2e --suite capture_overlay --suite capture_hotkey`; `--visual` overlay ids unchanged |
| Done when | DoD; T3e measured |
| Fallback | if an empty overlay frame is visible (flash) and visual parity breaks: keep the window hidden until pixels arrive but still created in parallel; still > 150 ms → D-11 (judged at U7-04) |

#### F7-03 · Explain the 181 MB / 13 s window-idle run
| Field | Content |
|---|---|
| Task | Reproduce or rule out the anomaly; fix its owner if reproduced. |
| Requirement | RQ-04 |
| Evidence | report §4.2 run 3 |
| Expected | ≤ 55 MB; CPU ≤ 0.05 % |
| Depends on | P7-02, P7-03 |
| Steps | 1 `idle-window --runs 10` quiet · 2 if reproduced: on the next repro run `xcrun xctrace record --template 'Time Profiler' --attach <pid> --time-limit 30s` and `vmmap -summary` at +15 s · 3 fix the owner |
| Tests | if found: a test on the owner (red first); else n/a with reason |
| Break-it | per cause |
| Real run | the 10 runs, each listed |
| Verify | as steps |
| Done when | DoD, or DONE "no change, 0/10 reproduced" |
| Fallback | reproduced but owner outside our code (system framework): record, PARTIAL, continue |

#### F7-04 · QoS-per-job prototype verdict (continues U-06)
| Field | Content |
|---|---|
| Task | Keep or revert the QoS prototype from paired real-capture runs. |
| Requirement | RQ-14, RQ-06 |
| Evidence | rev6 U-06 NOT VERIFIED |
| Expected | capture latency not worse than +5 ms; CPU not worse |
| Depends on | P7-03 |
| Steps | 1 `for r in 1 2; do for b in sharex-desktop-3755b37f sharex-desktop-proto-qos; do docs/plan/v6/rev6/evidence/U-06-run-script.sh ~/sharex-rev5/bin/$b 8 $b-r$r; done; done` · 2 `python3 docs/plan/v6/rev6/evidence/U-06-parse.py <perf file>` per run · 3 decision rule: keep if latency ≤ +5 ms and CPU ≤ before; else revert |
| Tests | existing prototype contract test |
| Break-it | skip the QoS call → contract test red |
| Real run | the commands above |
| Verify | as steps |
| Done when | DoD; keep/revert applied |
| Fallback | binaries missing: rebuild both from their commits; if the prototype branch is gone, DONE "dropped, prototype not found" |

### K · Shared base (Phase A: eframe stays)

#### K7-01 · One RGBA copy per display (continues K-01)
| Field | Content |
|---|---|
| Task | A real grab allocates one display-sized buffer per display, not three. |
| Requirement | RQ-03, RQ-14 |
| Evidence | `alloc-trace-start-up.md`: `to_vec ← cg_image_to_rgba`, `to_rgba`, `rgba_image` = 3 × 14.06 + 3 × 7.9 MiB |
| Expected | V6 L2 peak ≤ 1 frame + 6 MB on the read-only path |
| Depends on | P7-05 |
| Steps | 1 read K-01's done part in the ledger · 2 macOS capturer draws the `CGImage` once into the final `Arc<[u8]>` via `CGBitmapContext` over that buffer with the RGBA layout · 3 remove the two intermediate copies |
| Tests | `crates/platform/tests/contract/capture.rs::a_grab_allocates_one_frame_per_display` (counting allocator, native; red today: 3); `pipeline_copy` tests unedited |
| Break-it | reintroduce `to_vec` → red |
| Real run | `peak-real` (expect −2 frames); `hotkey-real` grab hop |
| Verify | `cargo test -p sx-platform capture`; `cargo test -p sx-feature-tasks --test pipeline_copy`; real runs; `--visual` capture ids |
| Done when | DoD; [E] grab −20…−40 ms, peak −44 MiB |
| Fallback | if CoreGraphics forces one internal copy: keep 2 copies, record, PARTIAL |

#### K7-02 · Give memory back after a session
| Field | Content |
|---|---|
| Task | After an editor or capture session, footprint returns to ≤ S0 + 3 MB. |
| Requirement | RQ-03 |
| Evidence | G-02, G-03, G-04 |
| Expected | T1c; D-08 |
| Depends on | K7-01, P7-05 |
| Steps (each its own commit, each measured) | a. Skia: set resource-cache and font-cache limits; purge on editor close (`skia_safe::graphics::purge_all_caches()` or the equivalent in `libs/raster`) · b. `MemoryRelief` trait in `crates/platform`; native calls `malloc_zone_pressure_relief(NULL, 0)` (with `// SAFETY:`) at idle settle points (a window closed for 60 s; pipeline finished) · c. destroy the editor viewport on close instead of hiding it (check `vmmap -summary` IOSurface before/after) |
| Tests | `crates/platform/tests/contract/memory_relief.rs::relief_runs_on_the_native_os`; `crates/shell/tests/shell.rs::an_idle_settle_calls_relief_once` (fake clock); e2e `idle_release` editor-cycles and idle-return cases (red today) |
| Break-it | remove the relief call → idle-return red; skip purge → editor case red |
| Real run | `soak-real --runs 3`; 5 editor cycles on release; editor reopen time (≤ +20 ms) |
| Verify | tests; `cargo xtask e2e --quiet --suite idle_release`; runs |
| Done when | DoD; T1c verdict on release |
| Fallback | a sub-step with no measured gain is reverted and recorded; reopen > +20 ms → lower the limit instead of purging (D-08); still above +3 MB → PARTIAL, U7-03 continues it |

#### K7-03 · Small-allocation diet (continues L8 step 2)
| Field | Content |
|---|---|
| Task | Make every start-up heap owner > 1 MB that tray mode does not need lazy. |
| Requirement | RQ-01 (margin) |
| Evidence | `$BASE` 27 MB dirty Malloc Small; `small-allocations-start-up.md` |
| Expected | T1a ≤ 40 MB with margin [E 36–38] |
| Depends on | P7-02, K7-02 |
| Steps | 1 re-measure on HEAD: `heap -s <pid>`, `vmmap -summary`, tracer at 64 KiB for 5 s · 2 check first whether the emoji table is parsed at start · 3 one commit per owner > 1 MB (lazy / `OnceLock`), measured |
| Tests | per owner: `app.counters` shows it not built at `-silent` start (red first) |
| Break-it | build eagerly → that test red |
| Real run | `idle-real --runs 3` bytes per commit |
| Verify | tests; runs |
| Done when | DoD; byte delta per commit |
| Fallback | an owner with < 0.5 MB measured gain is reverted and listed |

#### K7-04 · Start-up overlaps eframe; Metal only
| Field | Content |
|---|---|
| Task | Kernel/feature composition runs on a thread during eframe's set-up; wgpu asks only for Metal. |
| Requirement | RQ-10, RQ-11, RQ-15 |
| Evidence | `start-up-profile-macos.md`: ~130 of 175 ms in eframe/winit/AppKit/Metal |
| Expected | T3a ≤ 200 / p95 ≤ 250; T3f ≤ 0.30 s; `tray_ready` stays at real readiness (R7) |
| Depends on | P7-02, P7-03 |
| Steps | 1 list app work before `run_native` and in the creator · 2 start composition on a thread at `main_entered`; join in the creator · 3 `WgpuSetup::CreateNew` with `backends = wgpu::Backends::METAL` · 4 A/B 3 rounds × 10 alternating |
| Tests | `apps/desktop/tests/wiring_start.rs::compose_starts_before_the_window_loop` (mark order); `wiring_gpu.rs::only_the_metal_backend_is_asked_for`. Red first. |
| Break-it | compose on main → test 1 red |
| Real run | `start-silent`, `start-window` A/B; one RR-5 press right after `tray_ready` proves the hotkey works |
| Verify | tests; A/B script `docs/plan/v6/rev6/evidence/I-01-ab-start.sh` |
| Done when | DoD; [E] −20…−40 ms |
| Fallback | composition needs the main thread (AppKit objects): move only the non-AppKit part; no gain → revert, record |

#### K7-05 · Binary diet without D3/D13
| Field | Content |
|---|---|
| Task | Reduce the binary with settings that need no owner reversal. |
| Requirement | RQ-16, RQ-17, RQ-19 |
| Evidence | `__text` 29.5 MB, `__const` 14.4 MB |
| Expected | V6 size rule: ≥ 0.5 MB each; imaging benches within 5 %; no `$TS` feature removed |
| Depends on | P7-06 |
| Steps (each measured in a scratch `CARGO_TARGET_DIR`, deleted after) | a. `[profile.release.package.<name>] opt-level = "s"` for `russh`, `rustls`, `lettre`, `rxing`, `naga`, `zip`, image codecs, `sx-uploaders` · b. egui default fonts off if no screen uses them (`FontDefinitions::empty()` + own families) · c. `cargo tree -d` duplicates aligned · d. Skia features trimmed |
| Tests | size ratchet; `--visual` unchanged; `cargo xtask budget` ratio before/after |
| Break-it | +3 MB on the ratchet → `--check` red |
| Real run | release `size`; `app_lifecycle` + `pipeline_flows` on that binary |
| Verify | `cargo xtask resource --scenario size`; benches; suites |
| Done when | DoD; [E] −3…−6 MB |
| Fallback | a variant failing the size rule is reverted and listed with its numbers |

#### K7-06 · Emoji table stored compressed (D-04)
| Field | Content |
|---|---|
| Task | `emoji-noto.tsv` deflated at build time, decoded on first picker use. |
| Requirement | RQ-16 |
| Evidence | `features/domain/editor/data/emoji-noto.tsv` 8,994,611 B, `include_str!` at `features/domain/editor/src/emoji.rs:101` |
| Expected | same data; first open ≤ +20 ms |
| Depends on | K7-05 |
| Steps | 1 `build.rs` compresses with `miniz_oxide` (already a dependency) into `OUT_DIR` · 2 `include_bytes!` the compressed blob; `OnceLock<String>` decodes on first use · 3 measure size and first-open time |
| Tests | `features/domain/editor/tests/emoji.rs::the_decoded_table_equals_the_source`, `::nothing_is_decoded_at_start` (red first) |
| Break-it | decode at start → test 2 red |
| Real run | `size`; open the emoji picker in the e2e app, time first open |
| Verify | tests; `size`; editor e2e suite |
| Done when | DoD; [E] −6…−7 MB stripped |
| Fallback | first open > +20 ms → decode on a worker at first editor open; still slow → keep, record the cost |

#### Checkpoint after Phase A
Re-run Step 2 on every gap (previous → new verdict per id) and the full §11.3 measurement set on the Phase A release binary. This is the "Phase A result" in REPORT.md. Then Phase B starts (D-06), whatever the numbers.

### K · Phase B (design B)

#### K7-07 · ShellCore and AppCore (continues U-13 …; v6 B2, B3)
| Field | Content |
|---|---|
| Task | `sx-shell-core` owns every non-drawing part of Shell and DesktopApp; the UI side only executes `UiRequest`s. |
| Requirement | RQ-01, RQ-13, RQ-21 |
| Evidence | report §12: move ShellCore out of Shell, split DesktopApp (~30 Context uses) |
| Expected | V6 B2, B3; D-17 |
| Depends on | Phase A checkpoint, P7-06 |
| Steps (each a commit + 14-window-suite parity run) | 1 job pump, intents, toast/dialog models, idle clock into ShellCore · 2 `UiRequest` (`WantWindow`, `CloseWindow`, `ShowOverlay`, `HideOverlay`, `Quit`) / `UiEvent` (`WindowClosed`, `FrameShown`, `UiDown`) · 3 kernel work of `DesktopApp::logic` into AppCore · 4 Context uses into AppUi; bounds saved in core |
| Tests | `crates/shell-core/tests/core.rs::a_job_runs_to_completion_with_no_ui`, `::wanting_a_window_emits_one_request_and_closing_it_starts_the_idle_clock`; `apps/desktop/tests/wiring_core.rs::a_tray_pick_with_no_ui_emits_one_want_window`. Red first. Existing shell tests unedited. |
| Break-it | import egui in core → `cargo xtask layers` red |
| Real run | release RR-2, RR-5, RR-6, RR-7 as before; `winlist` identical |
| Verify | `cargo tree -p sx-shell-core -e normal \| grep -c egui` → 0; window suites; `--visual` |
| Done when | DoD |
| Fallback | layers refuse AppCore in sx-shell-core → `sx-app-core` (D-17); a parity break not closed in the budget → revert that step, PARTIAL, continue Phase B with what is split |

#### K7-08 · Own frame loop `crates/ui-host` (v6 B4a–d)
| Field | Content |
|---|---|
| Task | winit + egui-winit + egui-wgpu loop behind `--features host-own`, at parity with eframe. |
| Requirement | RQ-08, RQ-10, RQ-21 |
| Evidence | B0 spike 151 ms to tray, 13.6 MB at S0 |
| Expected | V6 B4 spec; ladder `app_lifecycle`, `shell_main_window`, `settings_window`, `editor_window`, `capture_overlay`, `capture_hotkey`, `shell_toast`, `recording_bar`, `scrolling`, then full |
| Depends on | K7-07 |
| Steps | a. loop + one window (`ControlFlow::Wait`/`WaitUntil` from `set_request_repaint_callback`); write the `eframe::` behaviour checklist (grep) · b. multiple viewports, commands, viewport info, transparent/borderless/always-on-top · c. IME, drag-and-drop, clipboard, accesskit, cursor, scale factor, `Occluded` stops redraw · d. activation policy, Dock, launch without activation, reopen/open-file; `xtask e2e --host own` flag |
| Tests | `crates/ui-host/tests/plan.rs` `plan_wake` table (no deadline → Wait; +33 ms → WaitUntil; two → earlier; past → one Poll); `::a_second_window_does_not_redraw_the_first`; the ladder on `--host own` |
| Break-it | ignore `RedrawRequested` for window 2 → red |
| Real run | release `--features host-own`: RR-2…RR-7, `winlist` matches eframe |
| Verify | `cargo test -p sx-ui-host`; ladder; `cargo xtask e2e --visual --host own` no baseline changed |
| Done when | DoD; checklist ticked |
| Fallback | D-15 |

#### K7-09 · Lifecycle Down/Warming/Up/Linger; teardown; pre-warm; `ui.state` (v6 B5, B6; R-02 green)
| Field | Content |
|---|---|
| Task | With no window wanted, GPU, context and fonts leave the process; pre-warm on hotkey and second launch. |
| Requirement | RQ-01, RQ-12, RQ-13, RQ-20 |
| Evidence | R-02 red: `live_ui_objects` = 1 |
| Expected | V6 B6; D-16; teardown order: windows → `Painter::destroy()` → surfaces, Device, Queue, Adapter, Instance → egui Context → ThumbCache::clear → wakers inert → font unmapped → contents dropped; never while wanted/dirty/recording |
| Depends on | K7-08 |
| Steps | 1 e2e hooks (before-frame, after-frame, viewport naming) + `ui.state` (`Down/Warming/Up/Linger`), other `ui.*` return `ui_down` unless `SHAREX_E2E_UI=always` · 2 pure `step(state, event, now)` · 3 teardown in order · 4 pre-warm hints |
| Tests | lifecycle table tests (v6 B6 list); `crates/control/tests/ui_state.rs`; `ui_lifecycle`: `a_tray_only_app_holds_no_ui_object`, `open_then_close_ends_in_down_after_the_linger`, `a_capture_finishes_while_the_ui_is_down`, `reopening_in_linger_costs_no_gpu_creation`, `the_footprint_after_down_returns_near_the_start` |
| Break-it | skip `Painter::destroy` → footprint case red; skip dirty check → dirty case red |
| Real run | release host-own tray: T1a ×3 bytes; RR-6 ×10 from Down and in Linger; RR-6, RR-7, wait 70 s, footprint ≤ S0 + 6 MB, `winlist` empty; `top` while Down |
| Verify | `cargo test -p sx-ui-host`; `cargo xtask e2e --suite ui_lifecycle`; whole set with `SHAREX_E2E_UI=always --host own`; `cargo xtask ci` (`release_has_no_e2e`) |
| Done when | DoD; T1a, T3c, T3d measured |
| Fallback | memory not returned after teardown → keep `wgpu::Instance` + `Device` while Down (rung 1), record; still failing → D-15 |

### U · Units (window families on host-own; each composes K7-07…K7-09)

| Card | Task | Req | Depends | Steps | Tests (red first) | Break-it | Real run | Verify | Fallback |
|---|---|---|---|---|---|---|---|---|---|
| **U7-01** Main window family | Main and history windows built per Up, released at Down | RQ-04, RQ-11–13 | K7-09 | 1 factories · 2 bounds in core · 3 `on_release` | `ui_lifecycle::a_window_content_is_built_once_per_up_and_dropped_at_down` | build eagerly → red | `wake-main` from Down/Linger ×10; `idle-window` ×3 | ladder `shell_main_window`, `history_windows` `--host own` | parity break → D-15 |
| **U7-02** Settings and tool windows | 0 idle frames, parity | RQ-08, RQ-21 | K7-09 | per window: factory, `on_release`, repaint check | `idle_frames` cases + `layout_parity` on `--host own` | bare `request_repaint` → red | RR-6 open each, `top` 60 s | `--suite idle_frames --suite layout_parity --host own` | per window PARTIAL, listed |
| **U7-03** Editor family | Textures and Skia caches freed at close and Down | RQ-03, RQ-05 | K7-09, K7-02 | `on_release` frees textures; teardown purges Skia | `ui_lifecycle::ten_cycles_with_a_4k_editor_open_each_time`; `idle_release` editor case | keep textures → red | 5 editor cycles release, S0′ | `editor_window` suite | residue outside our code → record, PARTIAL |
| **U7-04** Overlay from Down | Pre-warm + parallel grab; T3e ≤ 150 | RQ-14, RQ-20 | K7-09, F7-02, K7-01 | 1 pre-warm on hotkey · 2 measure rung 0 · 3 if > 150: rung 1 (keep device) · 4 if > 150: rung 2 (Linger 5 min after a capture) | `capture_hotkey::hotkey_from_down_shows_the_overlay`; overlay guard green | remove pre-warm → red | `hotkey-real` ×10 from Down (70 s after close) per rung | `--suite capture_overlay --suite capture_hotkey --host own` | after rung 2 still > 150: keep the best rung, record T3e FAIL with the rung table |
| **U7-05** Toast and dialog not parked (continues U-05) | Created when raised, destroyed at expiry; covered window draws nothing | RQ-08, RQ-03 | K7-09 | 1 remove `parked_kinds` · 2 occlusion stops redraw · 3 relief at expiry | `shell_toast::a_toast_window_is_gone_after_it_expires`; `idle_frames::a_window_covered_by_another_app_draws_no_frames` (un-ignored) | park again → red | `winlist` at S0 no toast; capture → toast → expiry | `--suite shell_toast --suite idle_frames --host own` | side-by-side files for OS-4 produced (D-14) |
| **U7-06** Recording bar and scrolling | No teardown while recording/scrolling active | RQ-20, RQ-21 | K7-09 | 1 active recording/scrolling = wanted · 2 parity | `ui_lifecycle::a_recording_keeps_the_ui_up`; `recording_bar`, `scrolling` suites | ignore wanted → red | release: record 10 s from tray, wait past Linger, file complete and playable size > 0 | `--suite recording_bar --suite scrolling --host own` | parity break → D-15 |

Every U card: DoD applies; real-run evidence in `logs/<card>-*.txt`.

### I · Integration

| Card | Task | Req | Depends | Steps | Tests | Break-it | Real run | Verify | Fallback |
|---|---|---|---|---|---|---|---|---|---|
| **I7-01** Lifecycle soak (v6 B9) | 50 cycles, no growth, no thread/FD leak | RQ-05, RQ-03 | U7-01…U7-06 | e2e + release cycle-50 | `fifty_open_close_cycles_grow_at_most_2_mb`, `ten_cycles_with_a_4k_editor_open_each_time`, `quit_while_warming_exits_cleanly` | skip `ThumbCache::clear` → red | release 50 × (RR-6, 5 s, RR-7, 70 s); footprint at cycles 2, 10, 50 (~1 h, announced) | `--suite ui_lifecycle` | drift > 2 MB: find owner (vmmap diff cycle 2 vs 50), one fix attempt, else record FAIL |
| **I7-02** End-to-end flows from Down | hotkey → grab → save → upload (fake server, e2e) → toast → history → editor from toast; teardown mid-pipeline loses nothing | RQ-20, RQ-14, RQ-03 | I7-01 | 1 flow · 2 Linger 0 during pipeline | `flows_from_down::a_capture_survives_a_teardown_mid_pipeline` (file bytes equal, history row present) | make the pipeline wait for the UI → red | release `soak-real` from Down | `--suite pipeline_flows --host own`; `soak-real` | a lost capture is never accepted: revert the change that caused it, card stays IN PROGRESS until fixed (this is the one card whose fallback is "fix", since RQ-20 is absolute) |
| **I7-03** host-own default; eframe removed (B4e, Z5) | the new host is the only host | RQ-16, RQ-21 | I7-02 | 1 default switch · 2 remove `eframe` and workarounds · 3 `docs/dependencies.md` | full suites | — | release smoke RR-2…RR-7 | `cargo tree -p sharex-desktop \| grep eframe` empty; `size` | D-15 already applied → card DONE "skipped by D-15" with evidence |

### C · Close-out

| Card | Task | Req | Depends | Steps | Verify | Done when |
|---|---|---|---|---|---|---|
| **C7-01** Final measurement (v6 P6) | every gate on the final release binary, quiet (D-03), bytes, 3 runs (10 latency), second pass within ±10 % | RQ-01…RQ-19 | I7-03 | §11.3 set ×2; `docs/review/2026-12-23_2152_app-resource-final-release-macos.md` with baseline, Phase A result, final result, PASS/FAIL/NOT VERIFIED/loaded, owning card per FAIL | `cargo xtask resource --check` | every gate has a number or an §8 entry; a FAIL is recorded with what is left (no stop) |
| **C7-02** Full suites and docs (B10, X4-2) | `ci` green twice; ADR 0024 "UI stack on demand"; `docs/architect.md` §3/§16/§18; `docs/convention.md` four rules; `docs/control-protocol.md` (`ui.state`, `ui_down`); E2E-REPORT host column | RQ-21, RQ-22 | C7-01 | write docs; run ci ×2 | `cargo xtask ci; echo $?` ×2 | DoD |
| **C7-03** Final report and sign-off files | v6 §11.2 report; side-by-side PNGs for OS-1…OS-4 under `handoffs/`; final checkpoint; every row of TASKS.md marked | all | C7-02 | — | ledger counts | the report lists every non-DONE row with reason; never "complete" while a row is not DONE |

---

## 6. Order, size, graph, expected result

### 6.1 Execution order

| # | Card | Size | Phase | Expected effect [E] |
|---|---|---|---|---|
| 1 | P7-01 | S | P | ledger consistent |
| 2 | P7-07 | S | P | no row blocked by a decision |
| 3 | P7-02 | M | P | T1a judged in bytes; runs never lost |
| 4 | P7-03 | S | P | numbers without load noise |
| 5 | P7-06 | S–M | P | green line |
| 6 | P7-04 | M | P | T3e explained |
| 7 | P7-05 | M | P | T1c measurable on release |
| 8 | F7-01 | S–M | A | T3e −90 ms |
| 9 | F7-02 | M | A | T3e −50…−80 ms |
| 10 | F7-03 | S | A | T1d risk closed |
| 11 | F7-04 | S | A | verdict |
| 12 | K7-01 | M | A | grab −20…−40 ms, peak −44 MiB |
| 13 | K7-02 | M | A | T1c → ≤ +3 MB |
| 14 | K7-03 | M | A | T1a 40 → 36–38 MB |
| 15 | K7-04 | M | A | T3a −20…−40 ms |
| 16 | K7-05 | M | A | −3…−6 MB binary |
| 17 | K7-06 | S | A | −6…−7 MB binary |
| — | Phase A checkpoint (Step 2 re-run, full measurement) | S | | |
| 18 | K7-07 | L | B | parity only |
| 19 | K7-08 | XL | B | covered window fixed |
| 20 | K7-09 | L | B | T1a 25–30 MB; T3a ~150 ms |
| 21–26 | U7-01…U7-06 | M each | B | T3e ≤ 150; T1c; T3d |
| 27 | I7-01 | M | B | T1e |
| 28 | I7-02 | M | B | RQ-20 proof |
| 29 | I7-03 | S | B | −1…−2 MB |
| 30–32 | C7-01…C7-03 | S each | C | verdict |

### 6.2 Dependency graph

```
P7-01 ─► P7-07
P7-01 ─► P7-02 ─► P7-03 ─┬─► P7-06 ─► K7-05 ─► K7-06
                         ├─► P7-04 ─► F7-01 ─► F7-02 ─────────────┐
                         ├─► P7-05 ─► K7-01 ─► K7-02 ─► K7-03      │
                         ├─► F7-03, F7-04                          │
                         └─► K7-04                                 │
Phase A checkpoint ─► K7-07 ─► K7-08 ─► K7-09 ─┬─► U7-01, U7-02, U7-05, U7-06
                                               ├─► U7-03 (+K7-02)
                                               └─► U7-04 (+F7-02, K7-01)
U7-* ─► I7-01 ─► I7-02 ─► I7-03 ─► C7-01 ─► C7-02 ─► C7-03
```
Independent after P7-03: {F7-01→F7-02}, {K7-01→K7-02→K7-03}, K7-04, F7-03, F7-04, {K7-05→K7-06}. Hot file `apps/desktop/src/lib.rs`: K7-04 → K7-07 → K7-08 in that order. The order of §6.1 is the one used.

### 6.3 Expected end state [E] (honest)

| Target | After Phase A | After Phase B | Expected verdict |
|---|---|---|---|
| T1a | 36–38 MB | 25–30 MB | hard PASS; goal likely PASS |
| T1c | ≤ S0 + 3 MB | ≤ S0 + 3 MB | likely PASS |
| T2 | met, covered window still draws | all met | PASS |
| T3a | 190–205 ms | ~150 ms | PASS after B |
| T3d | n/a | ≤ 100 ms | PASS after B |
| T3e | 150–200 ms | ≤ 150 ms (with ladder) | uncertain |
| T3f | ~0.30 s | < 0.30 s | likely PASS |
| T4a | ~37–38 MB (with K7-05 + K7-06) | −1…−2 MB more | borderline PASS |
| T4b gzip ≤ 17 / xz ≤ 11 | ~18–19 / ~13–14 MB | similar | **expected FAIL** (D-05: gates unchanged, reported) |
| T4c `.app` | – | – | NOT VERIFIED (§8) |

---

## 7. Risks and fixed responses

| Risk | Fixed response |
|---|---|
| 101 ms is inside OS hotkey delivery | F7-01 fallback: record as fixed cost, continue; U7-04 ladder decides T3e |
| Skia purge slows editor reopen > 20 ms | lower cache limit instead (D-08) |
| `malloc_zone_pressure_relief` shows no gain | revert, record |
| Machine never quiet | D-03 retry, then measure flagged `loaded` |
| Design B parity drift | D-15 |
| T3e from Down > 150 ms | ladder rungs 0→1→2; then record FAIL |
| Teardown loses a capture | I7-02: never accepted; revert the cause and fix |
| T1a goal still missed after B | C7-01 names the residues (L8, GPU footprint) |
| T4b xz not met | reported FAIL per D-05 |
| Build volume full | worktree and targets on the system volume; scratch targets deleted after reading sizes |
| Owner's own ShareX running (hotkey conflict) | `pgrep` before each run; if it runs, wait 10 min and retry up to 3 times, then skip that real-run line as NOT VERIFIED with the command and continue (never kill it) |

---

## 8. NOT VERIFIED: out of scope, never blocking

These items need hardware or access this Mac does not have. They are listed in the final report with their command and never hold up any card.

| Item | Command for the owner |
|---|---|
| T3e with one display | unplug the second display; `cargo xtask resource --scenario hotkey-real --runs 10 --bin <b>` |
| T4c `.app` / disk image | after packaging (R9-11): `du -sk ShareX.app`; `ls -l ShareX.dmg` |
| T1d on Retina | Retina Mac: `cargo xtask resource --scenario idle-window --runs 3` |
| Windows (G5) | V6 §5.5 G5 command pack |
| Hosted CI | `gh auth login`; push; `gh run watch` |
| Keychain start cost | launch with the real `HOME`; `start-silent --runs 10` |
| MDM policy value | machine with an MDM profile setting `PersonalPath` |
| Eyes-on sign-offs OS-1…OS-4 | the side-by-side files under `docs/plan/v6/rev7/handoffs/` |
| Energy (`powermetrics`) | `sudo powermetrics --samplers tasks -i 1000 -n 300` during `idle-real` |

---

## 9. Step 4 · Workflow per card

### 9.1 Loop

1. **PICK** the next card of §6.1 whose dependencies are DONE, PARTIAL or skipped by a fallback → IN PROGRESS.
2. **CHECK** re-read the spec; confirm the gap on the real app. Gone → DONE "no change" with evidence.
3. **DIAGNOSE** per difference: spec value | current | smallest change | file | shared or local.
4. **TEST RED** write tests from the spec; run; save `logs/<card>-red.txt`.
5. **ATTEMPT** write the hypothesis in `logs/<card>-attempts.md` first; smallest change; gates.
6. **VERIFY** unit → integration → real app run (drive, capture, scan the app log; write "none" if clean) → e2e → edge cases (empty / invalid / boundary / failure) → break-it. All PASS → 7; else loop guard.
7. **REGRESSION** shared code, config or harness changed → re-run every user; diff verdicts; any ok → not ok is fixed as its own attempt and commit.
8. **RECORD** REPORT.md section; ledger row with evidence; one commit; clean worktree.
9. **FEEDBACK** new gaps → NEW rows (never delete); update plan notes.
10. **CHECKPOINT** counts per state, total = previous + NEW (report mismatch first), changed rows, next card. Back to 1.

After each card group, re-run Step 2 on all gap ids and record previous → new.

### 9.2 Loop guard (non-blocking)

Attempt log columns: `# | hypothesis | change | expected | actual (quoted) | failure signature` (failing test ids + first error line + the value that is off).

A card is **STUCK** when: the attempt budget is spent; the same signature appears twice in a row; the failing count did not go down; an attempt undoes an earlier one; passing needs a forbidden move (R2, R7, R13); or the cause is outside the card.

When STUCK, **without asking**:
1. Leave the code safe: commit the green part as PARTIAL, or save the change as `logs/<card>.patch` and restore.
2. Apply the card's **Fallback** line (§5).
3. Write a review note in QUESTIONS.md: card | still failing (quoted) | attempts link | causes ruled out | best hypothesis | what the fallback did. This is for later review, not a wait.
4. Dependent cards continue on the result the fallback left (a PARTIAL dependency counts as satisfied for ordering; its gap is carried in the final report).

### 9.3 The only stop

The session stops only when the machine cannot build or run the app at all (disk full, toolchain broken, OS update in progress), because no plan can pre-decide that. Action: write HANDOFF.md (checkpoint, current card and attempt, last command and output, exact next step) and resume from it in the next session (v6 §12.1 rule 6: read §0, §9, §11 and only the current card; re-check displays, disk and running apps first).

---

## 10. TASKS.md (new rows; the 156 rev6 rows stay unchanged above them)

### 10.1 Rows

| id | title | req | depends on | state | attempts | last failure | reason | evidence | next |
|---|---|---|---|---|---|---|---|---|---|
| P7-01 | Pin spec, reconcile ledger | all | – | NOT STARTED | 0/3 | – | – | – | run |
| P7-07 | Record fixed decisions | all | P7-01 | NOT STARTED | 0/1 | – | – | – | – |
| P7-02 | Byte footprint, robust harness (cont. N-33) | RQ-01, RQ-23 | P7-01 | NOT STARTED | 0/3 | – | – | – | – |
| P7-03 | Quiet machine | RQ-23 | P7-02 | NOT STARTED | 0/3 | – | – | – | – |
| P7-06 | Green CI baseline | RQ-22 | P7-03 | NOT STARTED | 0/3 | – | – | – | – |
| P7-04 | One T3e instrument | RQ-14 | P7-02, P7-03 | NOT STARTED | 0/3 | – | – | – | – |
| P7-05 | Release soak scenario | RQ-03, RQ-20 | P7-02, P7-03 | NOT STARTED | 0/3 | – | – | – | – |
| F7-01 | Hotkey without 101 ms delay | RQ-14 | P7-04 | NOT STARTED | 0/3 | – | – | – | – |
| F7-02 | Grab parallel to overlay | RQ-14, RQ-20 | F7-01 | NOT STARTED | 0/3 | – | – | – | – |
| F7-03 | idle-window anomaly | RQ-04 | P7-02, P7-03 | NOT STARTED | 0/3 | – | – | – | – |
| F7-04 | QoS prototype verdict (cont. U-06) | RQ-14, RQ-06 | P7-03 | NOT STARTED | 0/3 | – | – | – | – |
| K7-01 | One RGBA copy per display (cont. K-01) | RQ-03, RQ-14 | P7-05 | NOT STARTED | 0/3 | – | – | – | – |
| K7-02 | Memory back after session (cont. U-11) | RQ-03 | K7-01, P7-05 | NOT STARTED | 0/3 | – | – | – | – |
| K7-03 | Small-alloc diet (cont. L8) | RQ-01 | P7-02, K7-02 | NOT STARTED | 0/3 | – | – | – | – |
| K7-04 | Start-up overlap, Metal only | RQ-10, RQ-11, RQ-15 | P7-02, P7-03 | NOT STARTED | 0/3 | – | – | – | – |
| K7-05 | Binary diet without D3/D13 | RQ-16, RQ-17, RQ-19 | P7-06 | NOT STARTED | 0/3 | – | – | – | – |
| K7-06 | Emoji table compressed | RQ-16 | K7-05 | NOT STARTED | 0/3 | – | D-04 fixed | – | – |
| K7-07 | ShellCore/AppCore split (cont. U-13…) | RQ-01, RQ-13, RQ-21 | Phase A checkpoint | NOT STARTED | 0/5 | – | D-06 fixed | – | – |
| K7-08 | Own loop ui-host | RQ-08, RQ-10, RQ-21 | K7-07 | NOT STARTED | 0/5 | – | – | – | – |
| K7-09 | Lifecycle, teardown, ui.state (cont. R-02) | RQ-01, RQ-12, RQ-13, RQ-20 | K7-08 | NOT STARTED | 0/5 | – | – | – | – |
| U7-01 | Main window family | RQ-04, RQ-11–13 | K7-09 | NOT STARTED | 0/3 | – | – | – | – |
| U7-02 | Settings and tool windows | RQ-08, RQ-21 | K7-09 | NOT STARTED | 0/3 | – | – | – | – |
| U7-03 | Editor family | RQ-03, RQ-05 | K7-09, K7-02 | NOT STARTED | 0/3 | – | – | – | – |
| U7-04 | Overlay from Down | RQ-14, RQ-20 | K7-09, F7-02, K7-01 | NOT STARTED | 0/3 | – | – | – | – |
| U7-05 | Toast/dialog not parked (cont. U-05) | RQ-08, RQ-03 | K7-09 | NOT STARTED | 0/3 | – | – | – | – |
| U7-06 | Recording bar and scrolling | RQ-20, RQ-21 | K7-09 | NOT STARTED | 0/3 | – | – | – | – |
| I7-01 | Lifecycle soak | RQ-05, RQ-03 | U7-01…U7-06 | NOT STARTED | 0/3 | – | – | – | – |
| I7-02 | E2E flows from Down | RQ-20, RQ-14, RQ-03 | I7-01 | NOT STARTED | 0/3 | – | – | – | – |
| I7-03 | host-own default, eframe out | RQ-16, RQ-21 | I7-02 | NOT STARTED | 0/3 | – | – | – | – |
| C7-01 | Final measurement | RQ-01…RQ-19 | I7-03 | NOT STARTED | 0/2 | – | – | – | – |
| C7-02 | Full suites and docs | RQ-21, RQ-22 | C7-01 | NOT STARTED | 0/2 | – | – | – | – |
| C7-03 | Final report, sign-off files | all | C7-02 | NOT STARTED | 0/1 | – | – | – | – |

### 10.2 Mapping of the open rev6 Phase 3 rows

| rev6 row(s) | Continued by |
|---|---|
| U-13 … U-16 (ShellCore, AppCore split) | K7-07 |
| U-17 … U-18 (own loop, bridge) | K7-08, K7-09 step 1 |
| U-19 (lifecycle; R-02 green) | K7-09 |
| U-20 … U-25 (window families, toast, overlay) | U7-01 … U7-06 |
| U-26 (soak) | I7-01 |
| U-27, U-31 (default switch, eframe removal, docs) | I7-03, C7-02 |
| U-28 (not feasible inside eframe) | made feasible by K7-08; closed with K7-08 |
| U-29, U-30 (blocked by design B) | unblocked by K7-09; closed by the U7 card that covers them |
| P-09, F-04, I-03, I-04a/b/c, C-01, C-05, C-06 (rev6 NOT STARTED) | P7-01 reads each and maps it to the closest `*7-` card or marks it "superseded by <card>" with the reason; none deleted |

(P7-01 checks this mapping against the real titles of those rows and corrects it in TASKS.md if a title differs.)

### 10.3 Checkpoint 0

- Cards in this plan: **32**. New rows in TASKS.md: **32**. Match.
- Ledger total after P7-01: 156 + 32 = **188**.
- New rows by state: 32 NOT STARTED, 0 BLOCKED (every decision fixed in §3).
- Next card: **P7-01**, then P7-07, then P7-02.

---

## 11. Commands and real-run recipes

### 11.1 Setup (once per session)
```sh
git worktree add -b v7/resource $HOME/sharex-v7 <HEAD>      # system volume
export CARGO_TARGET_DIR=$HOME/sharex-v7-target
cd $HOME/sharex-v7
git status; git log -1
pgrep -fl sharex-desktop                                    # must list nothing
df -h $HOME                                                 # ≥ 40 GiB free
system_profiler SPDisplaysDataType | grep Resolution
TOOLS/preflight                                             # permissions + displays
```

### 11.2 Build
```sh
cargo build --release -p sharex-desktop                     # $BIN = $CARGO_TARGET_DIR/release/sharex-desktop
cargo xtask e2e --suite app_lifecycle                       # builds the e2e binary
```

### 11.3 Full measurement set (per checkpoint and C7-01)
```sh
B=$CARGO_TARGET_DIR/release/sharex-desktop; C=$(git rev-parse --short HEAD); O=out/$C
cargo xtask resource --scenario size         --runs 1  --bin $B --commit $C --out $O
cargo xtask resource --scenario start-silent --runs 10 --bin $B --commit $C --out $O
cargo xtask resource --scenario start-window --runs 10 --bin $B --commit $C --out $O
cargo xtask resource --scenario wake-main    --runs 10 --bin $B --commit $C --out $O
cargo xtask resource --scenario hotkey-real  --runs 10 --bin $B --commit $C --out $O
cargo xtask resource --scenario idle-window  --runs 3  --bin $B --commit $C --out $O
cargo xtask resource --scenario idle-real    --runs 3  --bin $B --commit $C --out $O
cargo xtask resource --scenario soak-real    --runs 3  --bin $B --commit $C --out $O
cargo xtask resource --scenario peak-real    --runs 3  --bin $B --commit $C --out $O
cargo xtask resource --check --out $O
cargo xtask e2e --suite idle_frames
cargo xtask e2e --quiet --suite idle_release
```

### 11.4 Recipes (v6 §13.4, unchanged)
- **RR-2 launch in a state:** `RR=$(mktemp -d)`; `mkdir -p $RR/p $RR/d`; tray state: `$RR/p/ApplicationConfig.json` = `{"ShowStartScreen": false, "DefaultTaskSettings": {"UseDefaultAfterCaptureJob": true, "AfterCaptureJob": "SaveImageToFile"}}`; then `SHAREX_PERSONAL_FOLDER=$RR/p SHAREX_DOCUMENTS_FOLDER=$RR/d SHAREX_PERF=1 SHAREX_PERF_FILE=$RR/perf.txt $BIN -silent &`.
- **RR-3 sample:** `TOOLS/physfoot $PID`; `footprint -p $PID`; `ps -o rss=,time= -p $PID`; `ps -M -p $PID`; `lsof -p $PID | wc -l`; `vmmap -summary $PID`.
- **RR-4 CPU window:** `top -l 2 -s <s> -pid $PID -stats pid,cpu,idlew,power,threads,ports`; IDLEW is a counter: rate = growth between samples.
- **RR-5 hotkey:** `TOOLS/inject 19 ca` (Ctrl+Option+2, full screen). Esc: `TOOLS/inject 53 ""`.
- **RR-6 wake:** run `$BIN` again, same env, no args; exit 0.
- **RR-7 close:** `TOOLS/axclose $PID`.
- **RR-8 children:** `TOOLS/kidwatch <s> -- $BIN -silent`.
- **RR-9 no permission:** `launchctl submit -l v7.<card> -o $RR/out.log -e $RR/err.log -- /usr/bin/env SHAREX_PERSONAL_FOLDER=$RR/p SHAREX_DOCUMENTS_FOLDER=$RR/d $BIN -silent`; end with `launchctl remove v7.<card>`.
- **RR-10 stop:** `kill $PID`; wait 5 s; `ps -o pid= -p $PID`. Never `pkill` by name.
- **RR-11 awake:** `caffeinate -d -i -t <s> &`.
- **RR-12 soak / RR-13 peak:** implemented by P7-05 as `soak-real` / `peak-real`.

---

## 12. Appendix

### 12.1 New tool `physfoot` (outside the repo, built into `TOOLS/` with the v6 Appendix D tools)

```c
// physfoot <pid>: prints the physical footprint of a process in bytes (the value `footprint` rounds to MB)
#include <libproc.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>

int main(int argc, char **argv) {
    if (argc != 2) { fprintf(stderr, "usage: physfoot <pid>\n"); return 2; }
    struct rusage_info_v4 ri;
    // Same-user processes need no root
    if (proc_pid_rusage(atoi(argv[1]), RUSAGE_INFO_V4, (rusage_info_t *)&ri) != 0) { perror("proc_pid_rusage"); return 1; }
    printf("phys_footprint_bytes=%llu\n", (unsigned long long)ri.ri_phys_footprint);
    return 0;
}
```
Build: `clang -O2 physfoot.c -o TOOLS/physfoot`. The other tools (`inject`, `winlist`, `axclose`, `preflight`, `kidwatch`) are in v6 Appendix D.

### 12.2 Log templates

`logs/<card>-attempts.md`
```
| # | hypothesis | change | expected | actual (quoted) | failure signature |
```
Evidence block in REPORT.md:
```
card · criterion · command · verbatim output · PASS | FAIL | NOT VERIFIED | loaded
```
Checkpoint block:
```
counts: DONE n · PARTIAL n · IN PROGRESS n · NOT STARTED n · STUCK n · NEW n · total N (prev + NEW = N ✓)
changed rows: <id> <old> → <new> (evidence)
review notes added: <ids>
next: <card>
```

### 12.3 File layout
```
docs/plan/v6/rev7/
  PLAN.md          this file
  TASKS.md         188 rows (156 rev6 + 32 new)
  REPORT.md        one section per card + phase checkpoints
  QUESTIONS.md     fixed decisions + review notes (never a wait)
  HANDOFF.md       only when a session ends mid-card
  logs/            <card>-red.txt, <card>-attempts.md, <card>-real-*.txt, <card>.patch
  handoffs/        side-by-side PNGs, flakes.md
docs/review/2026-12-23_2152_app-resource-final-release-macos.md   C7-01 output
```
