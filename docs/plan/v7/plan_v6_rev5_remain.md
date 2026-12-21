# Plan v6 · Revision 6 · Render on demand (continuous, implementation-first)

- **Date:** 2026-12-20 · **Branch:** `v6/resource` · **Base:** Revision 5 (`docs/plan/v6/rev5/PLAN.md`) and V6 Revision 4 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md`).
- **What this file is:** a re-ordering and a change of rules for the work that is left. The V6 cards stay the spec of each card. Revision 5's card list stays (nothing is dropped, R11); this file changes the ORDER, the DONE rule and the stop rules, and adds 3 cards (R-01, R-02, R-03).
- **Why a Revision 6:** Revision 5 stalled. The ledger says 34 of 150 rows are DONE and the agent stopped because the machine was "never quiet". The work that reaches the owner's targets comes last in Revision 5; the work that does not change the product comes first.
- **Start at:** §6 Phase 0, then Phase 1 with card **R-01 / U-05**. **Stop when:** every row is DONE, DROPPED or DEFERRED by the owner (quoted), or PARKED with a written question after the second pass (§8). The session never stops because of one blocked card.
- **Output files:** `PLAN.md` (this file), `TASKS.md` (ledger), `QUESTIONS.md`, `REPORT.md`, `logs/`, `evidence/`, all under `docs/plan/v6/rev6/`. States of existing rows are carried over from the current `TASKS.md`; this plan never resets a DONE row.

---

## 0. Why the plan got stuck (evidence is in Revision 5 itself)

| # | Cause | Where it is in Revision 5 | Effect |
|---|---|---|---|
| 1 | The core work comes last. "Render the UI only when needed" is wave 4 / 4′ (U-13 … U-31, 19 of 57 cards). It is behind I-02, behind I-01, behind about 40 other cards. | §6.1 order, §6.2 graph | the target work starts only after everything else is DONE |
| 2 | A card is DONE only with a real run on a quiet machine (SP-4, R8, P-02 step 2). One busy process (the Finder window, pid 801) makes every measuring card impossible to finish. | §3.3 SP-4, R8 | measuring cards block I-01, I-01 blocks I-02, I-02 blocks wave 4 |
| 3 | 15 open owner decisions (D12 … D27) and rule R3 "never solve it another way". | §3.2, R3 | most cards are BLOCKED-BY a question |
| 4 | The loop guard says "stop the session and ask when no independent card is left", with 2 attempts per card. | §8.2 | one STUCK card or one open question ends the session |
| 5 | 9 prerequisite cards (P-01 … P-09) change no product code, and they come before any product work. | §6.1 | no progress on T1 / T2 / T3 for a long time |
| 6 | U-05 (no frames when the window is covered) is the one card that is exactly on target. It failed its real run ("the covered window still draws") and waits for a question and a quiet Finder. | status of 2026-12-20 | the most important defect is not worked on |

## 1. Owner instruction (the spine of this plan)

Owner, 2026-12-20: "only render UI when require to optimize resource consume. so focus on this." and "not need to test in quiet env also. focus on implement to achieve target, improve also." and "This plan make ai stuck and can not continuous, very bad."

This message is recorded as the owner's answer that: (a) the render-on-demand work is the main line; (b) a quiet machine is not required; (c) the plan must not stop on one blocked card. It replaces STOP-6 (G0 decision) by the automatic rule in §6 Phase 3. The owner may veto any of this in `QUESTIONS.md`.

**Principle: nothing is built, drawn or kept unless something needs it right now.**

Three states of the UI:
- **Down** (tray idle): no window, no egui context, no wgpu device or surface, no font atlas or texture, no timer that wakes the app, 0 frames, no capture buffer held, threads at or below 9.
- **Up** (a window or the overlay is shown): the UI is built on first need. A frame is drawn only when input arrives, something animates, or data changes. A window that is covered, minimised or idle draws 0 frames.
- **Linger**: after the last window closes the UI is kept for a short time so that reopening is fast (V6 design B, T3d ≤ 100 ms), then it is torn down and the process returns to Down.

**Render-on-demand contract** (each line becomes a test, written first and red first):

| id | Contract | Delivered by | Deterministic check (no quiet machine needed) |
|---|---|---|---|
| RC1 | 0 egui frames in 5 s with a window open and idle (T2c). | R-01 | e2e `idle_frames`: frame counter equals 0 |
| RC2 | 0 frames while the window is covered or minimised. | U-05 | e2e frame counter equals 0 after the window is occluded; real run: cover with any other app window |
| RC3 | No repaint request or timer fires while nothing visibly changes (spinner, toast life, cursor blink only while visible and focused). | R-01 | list of repaint sources, each with a test that it stops |
| RC4 | In Down no UI object is alive. | R-02 (e2e build only) | e2e counter of live UI objects equals 0 in Down; release build: threads and footprint categories |
| RC5 | The UI is created only by a hotkey, a tray click or a second launch, and the overlay appears within the T3e gate. | U-28, U-21 | marks `hotkey_pressed` to `overlay_first_frame` |
| RC6 | Capture buffers are freed once the last step that needs them ends; one RGBA buffer per grab. | K-01, U-02, R-03 | counting-allocator contract test |
| RC7 | Start-up creates nothing optional. | U-03, U-28 | `app.counters` in the e2e build |

## 2. Targets and the cards that deliver them

| Target | Hard gate / goal | Delivered by | Phase |
|---|---|---|---|
| T1 RAM (footprint, tray idle) | ≤ 40 MB / < 30 MB (D16: highest sample in +30 s … +5 min) | U-03, U-28, R-03, K-01, U-02, U-29, U-30, then design B (U-12 … U-27) removes the resident UI stack (about 17 MB in E-25, G-17) | 2, 3 |
| T2 CPU idle | ≤ 0.05 % and ≤ 1 wake-up/s, 0 frames / ≤ 0.01 % and ≤ 0.2/s | R-01, U-05, U-04, U-06 | 1 |
| T3 Start and idle → active | tray ready ≤ 200 ms, overlay ≤ 150 ms / ≤ 120 ms, window ≤ 300 ms | U-03, U-28, K-01, P-05 marks, U-19 … U-21 | 2, 3 |
| T4 Bundle | ≤ 38 MB binary / ≤ 30 MB, no growth | U-01, U-07, U-08 (U-09 DROPPED by the owner, D13: T4a stays reported FAIL) | 4 (parallel) |

## 3. Rules

### 3.1 New rules (they replace the Revision 5 rules named in brackets)

- **N1 No quiet-machine requirement** (replaces SP-4, the quiet check in P-02, and every "quiet" condition in Revision 5 and in the status of 2026-12-20). Each run records `uptime` and the top 5 processes by CPU as information only. A busy machine never blocks a card (see §4).
- **N2 Defaults, not blocks** (replaces R3 for open questions). Every open decision has a default in §5. The agent applies the default, writes `ASSUMED (Dn = default)` in `QUESTIONS.md`, and continues. The owner may veto later; a veto creates a rework row. A card is never BLOCKED-BY a decision that has a default.
- **N3 Never stop for one card** (replaces the "stop the session" rule of §8.2). A STUCK card becomes PARKED with its question; the agent goes on to the next card. After all cards are DONE, PARKED or waiting for the ladder, each PARKED card gets one second pass with a different approach (attempt budget: 2 per pass, 2 passes; D17 stays 2 per pass). The session ends only when every row is terminal, or when context runs out (then `HANDOFF.md`).
- **N4 DONE means** (replaces R8 for measuring conditions only): (1) the card's deterministic test is red first and green after; (2) one real run of the app in the state the card names, on whatever load the machine has, with the app log scanned; (3) a before / after A/B from the same session (§4). A green `cargo xtask ci` alone is still never DONE.
- **N5 Implementation first.** Each product card carries its own before / after measurement. Measurement-only cards (P-06, P-07, P-08, P-09, I-04) run in parallel or late and never block a product card.
- **N6 Displays.** Development runs on the displays that are connected. The two-display table is taken at C-01 if the second display is connected; if not, it is NOT VERIFIED with its command (D24).
- **N7 Owner-only stops** are only these: a feature removal or a visual change (INV2), a destructive or irreversible action, a push, and the final sign-offs OS-1 … OS-4 (prepared, listed open in the report, never blocking).

### 3.2 Kept unchanged

R1, R2, R4, R4a, R5, R6, R7 (no weakened test, no changed threshold), R8a, R9, R9a, R10 (new problem = new row), R11 and R11a/b (no silent drop: only the owner sets DROPPED or DEFERRED, quoted), R13 (own processes only, no owner data, no push), R14, R15, V6 EC6, EC10, EC12, the flake rule, the borderline rule, and invariants INV1 (never lose a capture), INV2 (parity and visuals), INV3 (no warm-up grab without Screen Recording permission), INV4 (no control channel or `app.counters` in the release build), INV5 (no user content in marks or logs). Execution mode: one agent, directly, no sub-agent (D14).

## 4. Measuring without a quiet machine

| Metric | What it depends on | Needs a quiet machine? | How it is measured now |
|---|---|---|---|
| Footprint (T1) | kernel count for that one process (`footprint -p`); other processes do not add to it. It depends on the build type (stripped or symbols), the state and the number of displays. | No | same build type, same state, same time after start; the A and B sample are taken in the same session |
| CPU and wake-ups (T2) | per-process CPU time and per-process wake-ups; load from other processes changes them only a little. | No | deterministic proxies first: frame counter, repaint-source list, timer list, thread count. Real run second: `top -l 2 -s <s>` for the pid |
| Latency (T3) | sensitive to load. | No, but A/B | alternate the two binaries: Base, New, Base, New, … (10 pairs). Compare medians and the ratio. Load hits both the same way. Split with marks (P-05) so the part we own is visible |
| Binary size (T4) | file bytes | No | `ls -l`, `gzip -9`, `xz -9e` |

- A gate verdict on an absolute value (PASS / FAIL) is taken at the ladder check (I-01) and at C-01, with the load recorded next to it. Inside a card the verdict is relative: better, equal or worse than the previous commit.
- If an absolute value is within ±10 % of its hard gate, do more runs (10, show min / median / max). The limit does not move. Never wait for a quiet machine.
- Keep: empty `HOME` for every timed run (no Keychain dialog, D25) and the seeded state with `"AfterCaptureJob": "SaveImageToFile"` (never touch the owner's clipboard or data).

## 5. Decision register: every open item has a default

| Dn | State | Rule now |
|---|---|---|
| D10, D11, D12 | answered | adopted (Revision 4 rules, EC11 included) |
| D13 | answered | declined; T4a gate stays and is reported FAIL; U-09 DROPPED by the owner |
| D14 | answered | one agent, directly, no sub-agent |
| D15 | answered | 250 ms not approved; budgets file restored to 150 / 100 (F-01) |
| D16 | answered | T1a is the highest sample in +30 s … +5 min |
| D17 | answered | 2 attempts per pass; 2 passes (N3), flagged for owner veto |
| D18, D19, D20 | answered | K-01, S2 item (f) and the four marks are approved |
| D21, D22 | answered | E-11 accepted (the plain `$BASE` profile is recorded by P-09, non-blocking); `malloc_history` retro-approved |
| D23 | answered, conflicting | default: accept as is; T2b and T3c are checked again with 10 A/B pairs inside P-06 (non-blocking) |
| D24 | answered | see N6 |
| D25 | answered | empty `HOME` |
| D26 | open | default: fix every growth owner that is our code and at least 3 MB (F-03); record the others; do not wait |
| D27 | answered | record only (F-04) |
| S6, S7 (U-05, U-06 questions in `QUESTIONS.md`; their text is not in this file) | open | default: the option marked "recommended"; if none is marked, the option that keeps INV2 and follows the card's V6 Spec; record it as ASSUMED and go on |
| I-02 (G0 decision) | replaced | automatic rule in Phase 3 (owner instruction of §1) |

## 6. Order of work

### Phase 0 · Small enablers (no owner wait)

| # | Card | What | Notes |
|---|---|---|---|
| 1 | P-03 | send the decision batch once, with the defaults of §5 | does not block anything |
| 2 | P-01 | reconcile the states with the existing `TASKS.md` (read only) | never reset a DONE row |
| 3 | F-01 | budgets T3e = 150 / 100 | D15 answered; test `the_budgets_file_matches_the_plan_gates` red first |
| 4 | P-05 | four marks: `hotkey_received`, `grab_started`, `grab_done`, `overlay_window_created` | D20 approved; static names, no content |
| 5 | P-04 | harness: T1a by D16, matrix thread column filled, min / median / max printed | |
| 6 | P-02 | environment file only: display count, `uptime`, top 5 processes, empty `HOME`, one launch reaches `tray_ready` | no quiet check |
| 7 | F-02 | V6 appendix with the corrections C-11, F1, F5, reading 3 | docs |

### Phase 1 · Stop drawing when nothing changes (T2, the first product work)

| # | Card | What | Acceptance |
|---|---|---|---|
| 8 | **R-01** (new) | Repaint audit. Step 1: list every caller of repaint requests, every timer and every animation (by symbol) in `evidence/R-01-sources.txt`. Step 2: write e2e `idle_frames` (window open, idle 5 s, frame counter equals 0), red first. Step 3: stop each source that fires while nothing changes, one source per commit. | RC1, RC3; T2c |
| 9 | **U-05** (G4) | A covered or minimised window draws 0 frames. First find who requests the frame (log the caller at each repaint request; use the egui repaint-cause facility if the version has it). Check that the window-system occlusion event reaches the app and stops the repaint requests and the drawing. | RC2. The test counts frames, so the Finder load does not matter. Cover the window with any other app window (an empty Finder window is fine; the heavy folder window is not needed) |
| 10 | U-04 (G3) | `MemoryHints::MemoryUsage`, `PowerPreference::LowPower`; keep each only with its measured gain | T1d |
| 11 | U-06 (C5) | low QoS for background threads | energy only; no gain → `awaiting-verdict`, not a block |

### Phase 2 · Build nothing until it is needed (T1, T3; rung 2 of the ladder)

| # | Card | What | Acceptance |
|---|---|---|---|
| 12 | U-03 | S2 (a)–(f): nothing optional at start (permission checks, history DB, window factories, one language bundle, unused hubs, display list only when a saved position needs it) | RC7; `start-silent` A/B |
| 13 | U-28 (S3) | Tray first: no GPU, fonts or window at a `-silent` start. E-11 says about 130 ms of the start is the window system. | RC5, RC7; T3a, T3f, T1a |
| 14 | R-03 (new) | Check G-02 on HEAD: the capture warm-up must hold no memory at idle. If the +5 s spike is still there, make the warm-up lazy or free its buffers (INV3 stays). | tray state, +5 s footprint; RC6 |
| 15 | K-01 | one RGBA buffer per grab (three copies today) | contract tests `a_grab_allocates_one_frame` and `a_grab_has_the_same_pixels_as_before` |
| 16 | U-02 (L3) | drop raw pixels after save, also for a failed task | RC6, INV1 |
| 17 | U-29 (C3) | deferred viewports | |
| 18 | U-30 (G2) | toast and dialog exist only while shown | RC3 |
| 19 | P-07 then F-03 | attribute the soak growth, then fix the owners that are our code (D26 default) | T1c |
| 20 | P-08, P-09, P-06 | measurement cards, parallel, never blocking | |
| 21 | I-01 (ladder check) | absolute table of T1 … T4 on HEAD (load recorded, A/B for latency) | feeds Phase 3 rule |

### Phase 3 · Remove the UI stack when Down (design B; rung 3)

**Entry rule (automatic, replaces I-02 / STOP-6):** after I-01, enter Phase 3 unless T1a is below 30 MB and T1d, T2c, T3c, T3d, T3e are all met. Write the decision, with the I-01 table and G-17, in `handoffs/B0.md`, and inform the owner in the checkpoint. Do not wait for an answer.

| # | Card | V6 card |
|---|---|---|
| 22 | U-12 | B2 ShellCore without egui and ShellUi (`cargo tree -p sx-shell-core | grep -c egui` equals 0) |
| 23 | R-02 (new) | e2e counter of live UI objects equals 0 in Down (RC4); written red first on the current host, green after U-19 |
| 24 | U-13 … U-17 | B3 AppCore / AppUi, B4a own winit loop with `--host own`, B4b viewports and commands, B4c IME / drop / accesskit / occlusion, B4d platform behaviour and the eframe checklist |
| 25 | U-18 … U-22 | B5 control bridge, B6 lifecycle and pre-warm, B7 window contents per Up, B8 overlay from Down (T3e gate 150 ms), B9 lifecycle soak and `cycle-50` |
| 26 | U-23 | B4e `host-own` becomes the default (eframe stays as fallback until here) |
| 27 | U-24 … U-27, U-31 | X3-b, B10 (ADR 0024, cite G-17), Z5 remove eframe, X4-2 docs upkeep (U-31 is done together with U-27: same docs, still its own ledger row) |

Rule for the Phase 3 stops (V6 STOP-7 eframe difference, STOP-8 T3e after rung 2): the card becomes PARKED with its question, the checkpoint tells the owner, and the agent goes on with Phase 4 and Phase 5 cards (N3).

### Phase 4 · Size (any time, parallel, never blocking)

U-01 (Z2 profile matrix), U-07 (Z3 dependency diet), U-08 (Z4 assets), U-10 (X1 budgets and CI job), U-11 (X3-a soak suites, after U-02 and F-03). U-09 (emoji table) stays in the ledger as DROPPED by the owner (D13), with the owner's words quoted. No saving → `awaiting-verdict`, not a block.

### Phase 5 · Close

F-04 (icon buffers: record only), I-04a / b / c (re-run the gap table after each group), I-03 (apply verdicts), C-01 (final measurement: two displays if connected, D16, borderline rule), C-02 and C-03 (command packs for Windows and `.app`, NOT VERIFIED by owner), C-04 (C6 closed, owner D5 = no), C-05 (sign-offs prepared, listed open), C-06 (final report). A hard-gate FAIL at C-01 is reported FAIL with the number and the owning card; it is not hidden (V6 STOP-9 becomes a note to the owner in the report, the session still finishes).

## 7. Per-card flow (replaces §8.1)

1. PICK the next card in §6 whose files are free and whose product dependency is DONE. A parked or default-assumed dependency does not stop it.
2. CHECK the gap on the real app; if it is already gone, DONE "no change" with the evidence.
3. TEST RED: write the deterministic test from the spec (frame counter, counter, contract test, size) and save `logs/<card>-red.txt`.
4. CHANGE: the smallest change (R4). Write the hypothesis first in `logs/<card>-attempts.md`.
5. VERIFY: unit → integration → e2e suite of the card → one real run in the named state (any load) with the app log scanned → A/B before / after in the same session (§4) → BREAK-IT (back up, break, red, restore, `diff -q` empty).
6. REGRESSION (EC11): binary size not more than +100 KB; one `idle-real`; the card's suites; compare with the last DONE row. Worse by more than ±10 % is its own attempt.
7. RECORD: `REPORT.md` section, ledger row with evidence, one commit `Refs: V6-<id>`, worktree clean.
8. CHECKPOINT (§8) and back to 1.

## 8. Continuity and loop guard

- **STUCK** when the budget (2 attempts in this pass) is spent, the same failure signature appears twice, the number of failing checks did not go down, the attempt undoes an earlier one, passing would need a forbidden move (R7, R2, R13), or the cause is outside the card.
- **When STUCK:** leave the code safe (commit the green part as PARTIAL, or save a patch and restore); write in `QUESTIONS.md`: card, still failing (quoted), attempts, causes ruled out, best hypothesis, one precise question, options and consequences, what is needed to resume; mark the card PARKED; **go on to the next card at once.**
- **After the last card:** second pass over the PARKED cards, one different approach each (N3). Then the final report with every row in a terminal state.
- **Only these end the session early:** the machine or repository is in an unsafe state, an irreversible action is needed (N7), or context runs out (write `HANDOFF.md` with the checkpoint, the current card and attempt, the last command and its output, the exact next step).
- **CHECKPOINT** (end of every card and every answer): counts per state; total = previous total + NEW rows (report a mismatch first); rows changed with their evidence; PARKED questions; next card.

## 9. Ledger (order only; states come from the existing `TASKS.md`)

Revision 5 had 57 cards: 9 P + 4 F + 1 K + 31 U + 6 I + 6 C. Revision 6 adds R-01, R-02, R-03: **60 cards**. Part A rows (E-00 … E-62) stay and point to the card that closes them. P-01 checks the counts.

| Phase | Cards |
|---|---|
| 0 | P-03, P-01, F-01, P-05, P-04, P-02, F-02 |
| 1 | R-01, U-05, U-04, U-06 |
| 2 | U-03, U-28, R-03, K-01, U-02, U-29, U-30, P-07, F-03, P-08, P-09, P-06, I-01 |
| 3 | U-12, R-02, U-13 … U-27, U-31 |
| 4 | U-01, U-07, U-08, U-09 (DROPPED), U-10, U-11 |
| 5 | F-04, I-04a, I-04b, I-04c, I-02 (automatic), I-03, C-01 … C-06 |

Check: 7 + 4 + 13 + 18 (U-12, R-02, U-13 … U-27 = 15, U-31) + 6 + 12 = 60.

## 10. Report layout

`REPORT.md`: one section per card with criteria, method, command, verbatim output (or the file link), verdict (PASS / FAIL / NOT VERIFIED / BLOCKED), why the output supports the verdict, what was assumed, what is left open. The final report (C-06): suite counts, the §1.2 before → after table (Base, HEAD after each phase, final, with the load recorded), the NOT VERIFIED list with commands, the ASSUMED defaults the owner may still veto, open sign-offs, and the final state of every ledger row. Nothing is called "complete" while a row is not DONE (R15).