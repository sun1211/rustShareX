# Rev 6 questions (`QUESTIONS.md`)

Plan: `docs/plan/v7/plan_v6_rev5_remain.md` (§5 decision register, §8 loop guard). Earlier questions and the owner's answers are in
`docs/plan/v6/rev5/QUESTIONS.md` and stay valid. Nothing here blocks a card (rule N2: every open decision has a default, the
agent applies it, writes `ASSUMED`, and goes on; the owner may veto, and a veto becomes a rework row).

## §A · Defaults applied (ASSUMED, the owner may veto)

| # | Id | Open item | Default of plan §5 | Applied how | Since |
|---|---|---|---|---|---|
| 1 | Q-D26 | Fix scope for the soak growth (+141 … +307 MB in the e2e soak) | fix every growth owner that is our code and at least 3 MB (F-03); record the others | ASSUMED (D26 = default) when P-07 gives the numbers | 2026-12-20 |
| 2 | Q-D28 / S6 | U-05: how to close G4 (covered window draws) | the option marked "recommended" in rev5 S6, which is (a): the case stays FAIL with its evidence where eframe's parked windows decide, and G4 is proved again after design B (E-42, U-21). New finding in rev6 (see REPORT, R-01): the 1000 ms request of the main window that S6 could not trace is the determinate progress bar (`widgets::progress_bar`, source A8 of R-01); it is fixed there | ASSUMED (D28 = a) | 2026-12-20 |
| 3 | Q-D29 / S7 | U-06: QoS per job, the card contradicts the code | (a) "measure first (recommended)": a throwaway prototype outside the repo, the card is built per job only if `top` shows a difference; no gain → `awaiting-verdict`, not a block | ASSUMED (D29 = a) | 2026-12-20 |
| 4 | I-02 / STOP-6 | Enter design B (Phase 3)? | automatic rule of plan §6 Phase 3: enter unless T1a < 30 MB and T1d, T2c, T3c, T3d, T3e are all met; the decision is written in `handoffs/B0.md` with the I-01 table | applied at I-01 on 2026-12-21: **enter Phase 3** (T1a is 40 MB, not below 30; T3d has no meaning in design A; T3e was 397.6 ms at its last measurement); table and reasons in `handoffs/B0.md` §8 | 2026-12-21 |
| 5 | N1 | quiet machine no longer required | rule N1 of the plan; the harness records `uptime` and the top 5 processes as information only | built as row N-31 | 2026-12-20 |

## §B · Findings the owner may want to know (not questions)

| # | Finding | Where |
|---|---|---|
| 1 | The toast-fade case `a_toast_draws_frames_only_while_it_fades` judges the spacing of frames in milliseconds (33 ± 5 ms). On this machine under a load of about 4 its median was 40 ms. It stays quiet-only (owner answer S5) because it is a time, not a count. The three other frame cases left the quiet-only list (rule N1: a pass counter does not depend on load). Tell me if the toast case should run on a busy machine too (that needs a different bound, which only you can set). | `rev6/logs/R-01-e2e-red.txt` |
| 2 | `idle-real --runs 10` of I-01 died in run 10 (`xtask resource: top: a header has no row under it`: `top` found no row for the app, so the app process was gone at the end of the 5-minute window; no crash report exists in `~/Library/Logs/DiagnosticReports`; cause not found). The harness writes its results file only at the end, so the nine finished runs (66 minutes) produced no JSON; their console lines are kept in `evidence/I-01/idle-real.txt` and were read by hand (median 40 MB, CPU window 0 to 110 ms). A fresh run of 3 (`evidence/I-01-idle-real-5min`) gave the tool-computed numbers. Row N-33 (NOT STARTED): write the completed runs when a later one fails. | `logs/I-01-run.txt`, `evidence/I-01/idle-real.txt` |
| 3 | The plan cites "G-17" (the resident UI stack, "about 17 MB in E-25") twice, and no file in the repository defines G-17; E-25's report does not print 17 MB. The Phase 3 decision does not use it. Which file holds it? | `handoffs/B0.md` §8 |
| 4 | R-02's e2e case is red by construction on the present host: eframe creates the root window `Main` at start and keeps it, so a tray-only app holds one native window and the gauge reads 1, never 0. The case names the state Down of design B and is green only after U-19. It does not measure a leak. | `apps/desktop/tests/e2e/ui_lifecycle.rs` |
| 5 | The new idle-return case (X3-a) fails its footprint half on today's build: +6.0 MB after seven captures against T1c's 3 MB (the same retained part the captures-only soak shows, +8 to +11 MB after 35). The frame half passes. Not traced further: P-07 covered the editor half; the capture half is U-02's accept line. | `logs/U-11-idle-release.txt` |

## §C · STUCK / PARKED cards

### U-05 · PARKED (2026-12-20, first pass of two) · question for the owner, not blocking

**What was measured (real app, e2e build, real windows):** with another app's window over the main window the OS reports the
main window `occluded: true`, and the app still draws: `60 passes in 5 s with the window covered by another app, 20 of them the
main window's own` (`logs/R-01-e2e-green3.txt`). The 1000 ms request that rev5 could not trace is fixed (R-01, source A8), so
what is left is the eframe rule: a hidden root is skipped only if no other window of the app counts as visible, and the parked
`toast` and `dialog` windows (created hidden, `occluded: null`) count as visible until the OS says otherwise.

**Why it is parked:** the only fixes inside design A are U-30 (toast and dialog windows exist only while shown) or design B's own
loop (U-21). Both are later cards; U-05 is closed by the second pass after them. Default applied: S6 (a), the case is kept as a
tracked `#[ignore = "known FAIL, card U-05 …"]` so `cargo xtask ci` does not stay red for a known gap, and runs with
`cargo test --profile e2e -p sharex-desktop --features e2e --test idle_frames -- --ignored --exact a_window_covered_by_another_app_draws_no_frames`.

**Question (may stay unanswered):** is a covered main window allowed to draw until U-30 lands (what S6 (a) assumed), or should
U-30 move before the other Phase 2 cards? The default keeps the plan's order.

### U-06 · awaiting-verdict (2026-12-20) · question for the owner, not blocking

Default S7 (a) was applied: a throwaway prototype outside the repo (every `Pool::Io` worker at `QOS_CLASS_BACKGROUND`,
`evidence/U-06-proto-qos.patch`) is **built** (`logs/U-06-proto-build.txt`, release, 5m09s; binary
`~/sharex-rev5/bin/sharex-desktop-proto-qos`, the HEAD binary beside it as `sharex-desktop-3755b37f`; the worktree is clean again).
**It is not measured**, because the only measurement the card accepts is real: eight to ten region-capture hotkeys per run, each one
a full-screen overlay that takes the screen, the mouse and the keyboard for one to three seconds (4 runs of about 1.5 minutes, about
32 overlays). I did not start them while you work on this machine. The card is energy only (no T1 to T4 gate), and the plan says that
no gain is `awaiting-verdict` and never a block, so Phase 2 goes on.

**To measure** (about 6 minutes, you away from the screen, nothing else running that uses the keyboard): tell me, or run
`for r in 1 2; do for b in sharex-desktop-3755b37f sharex-desktop-proto-qos; do docs/plan/v6/rev6/evidence/U-06-run-script.sh ~/sharex-rev5/bin/$b 8 $b-r$r; done; done`
and then `python3 docs/plan/v6/rev6/evidence/U-06-parse.py <perf file named in the output>` per run. Read: T3e p50 (not worse than +5 ms)
and the process CPU over the presses; a gain only counts if both pairs agree. **Or** choose (c) drop U-06.

