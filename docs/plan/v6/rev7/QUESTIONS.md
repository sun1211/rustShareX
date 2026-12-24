# Rev 7 questions (`QUESTIONS.md`)

Plan: `PLAN.md` (this folder). Nothing here blocks a card: every question that could stop the work is answered in section A, and every place
the older plans said "STOP and ask" has a fixed fallback (plan section 9.3). Section B holds review notes written when a card goes STUCK;
they are for a later look, never a wait. The owner may override a decision only by editing this file before the card it affects starts.

## §A · Fixed decisions (copied verbatim from plan section 3 by P7-07, 2026-12-21)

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
| D-18 | Default frame loop (replaces the fallback of D-15) | Owner, 2026-12-24: "move to host-own now. clean up if needed". `host-own` is the only frame loop: the feature flag, `eframe`, `vendor/eframe` and `xtask e2e --host` are removed. Accepted with it: about +15 MB after the first window (ADR 0024). Visual parity and `ci` on this machine stay NOT VERIFIED. | decided | I7-03 |

## §B · Review notes (written when a card goes STUCK; plan section 9.2 step 3)

| card | still failing (quoted) | attempts | causes ruled out | best hypothesis | what the fallback did |
|---|---|---|---|---|---|
| P7-03 (not STUCK; review note) | every measuring run is `loaded` (Finder 35–65 % at the D-03 pre-check) | 1 | H1 (harness `HOME` folders): refuted by the A/B, no-app baseline 55.7 % | Finder sizes the root volume for its own windows `Data`, `Downloads`, `tam` (`TFSInfoSizer::SizeFolder`, vRefNum -100 '/') | none needed (code unchanged); owner can close those windows before a session |
| P7-06 (BLOCKED after 2 attempts) | `xtask ci: failing suite(s): app_lifecycle, custom_uploader, history_windows, visual_capture, visual_editor` (10 tests; e.g. `left: (Some(1080.0), Some(760.0)) right: (Some(1120.0), Some(760.0))`) | 2 | display sleep/lock (pmset: display on since 16:18, caffeinate held); harness lookup (no window lost); the rev6 `layout_parity` block (155/155 green now) | the 2560×1440 display is no longer connected (`preflight: displays=1`), so wide windows are clamped | none possible in code (expected values are not changed); later cards judge ci per suite; owner reconnects the display and runs `cargo xtask ci` twice |
