# Handoff of the rev6 session (2026-12-20 / 21)

Written so the next session, or the owner, can go on without this conversation. Plan: `docs/plan/v7/plan_v6_rev5_remain.md`.
Ledger and checkpoint: `TASKS.md`. Reports with evidence: `REPORT.md`. Questions: `QUESTIONS.md`. Branch `rust_migrate`, nothing pushed.

## Where it stands

| Phase | Cards | State |
|---|---|---|
| 1 | R-01, U-05, U-04, U-06 | R-01 DONE; U-05 PARKED (covered window; second pass after U-30/U-21); U-04 see ledger; U-06 NOT VERIFIED (prototype built, real capture A/B waits for the owner away) |
| 2 | U-03, U-28, R-03, K-01, U-02, U-29, U-30, P-07, F-03, P-08, P-09, P-06, I-01 | R-03, P-07, F-03, P-08 DONE; U-03 (a)-(e) awaiting-verdict, U-28 not feasible in eframe, U-29 and U-30 BLOCKED (design B closes them), K-01 and U-02 PARTIAL (real runs), P-09 NOT STARTED (exporter script lost), P-06 PARTIAL, **I-01 PARTIAL: table written, decision = enter Phase 3** |
| 3 | R-02, U-12 … U-27, U-31 | R-02 PARTIAL (red written), U-12 PARTIAL, U-13 … U-27 and U-31 NOT STARTED |
| 4 | U-01, U-07, U-08, U-10, U-11 | U-01/07/08/10 DONE (no change or done earlier), U-11 PARTIAL |
| 5 | F-04, I-04a/b/c, I-03, C-01 … C-06 | NOT STARTED |

Commits of this session (newest first): `75e88410` docs I-01; `de1bd012` e2e cases (R-02, U-11); `fbadfe78` docs; `6850a566` xtask N-32;
`c76a8606` and `e129feae` editor fixes (F-03); `29fcac51` docs R-01/N-31; `3755b37f` idle_frames e2e; and the R-01 fixes before it.

## Real runs that need the owner away (full-screen overlays or a screen capture)

1. **U-06 QoS prototype A/B** (QUESTIONS §C): `for r in 1 2; do for b in sharex-desktop-3755b37f sharex-desktop-proto-qos; do docs/plan/v6/rev6/evidence/U-06-run-script.sh ~/sharex-rev5/bin/$b 8 $b-r$r; done; done`, then `python3 docs/plan/v6/rev6/evidence/U-06-parse.py <perf file>`. The binaries are in `~/sharex-rev5/bin/` (outside the repo; rebuild with `cargo build --release -p sharex-desktop` at the commit if the folder is gone).
2. **T3e, RR-5 (hotkey → overlay, ten presses)** for K-01, N-05, I-01: `docs/plan/v6/rev5/evidence/P-05-run-script.sh <release binary> 10 <label>`. The script writes into a scratchpad folder of an older session (`SCR=` on line 11): change it to a folder that exists. It types the key only while the app is frontmost, one app at a time, empty `HOME`, save-only seed.
3. **RR-13 (peak over one real capture, `$BASE` against HEAD)** and **RR-12 (release soak)**: no script exists (`soak-35` needs the control channel, so the e2e build). Writing one that injects hotkeys with `~/sharex-rev5/tools/inject` is the missing piece.

## Findings to read first

- `QUESTIONS.md` §B: the lost nine idle-real runs (row N-33), G-17 is defined nowhere, R-02 is red by construction, the idle-return soak case fails on T1c (+6.0 MB).
- The e2e windows open on the screen the owner works on (owner message of 2026-12-20). Nothing was built for it; options were given in the conversation (a second or virtual display, a VM, or a code change that parks e2e windows). The owner has not chosen.
- The scratchpad of a session is cleaned: `ledger.py` (the ledger helper) and `p5_report.py` (the start-up profile exporter) were lost once. `ledger.py` was rebuilt from its printed source; `p5_report.py` was not, which is why P-09 did not start.

## Phase 3, first step (U-13 = B3, AppCore / AppUi) as read from the code, nothing written yet

- `DesktopApp::logic` (`apps/desktop/src/app.rs:1811`) mixes kernel work with window commands. The methods that take a `Context` are `remember_main_bounds`, `run_capture_requests` (`bridge.apply(ctx)`), `follow_settings` (`ctx.system_theme()`), `run_tray_picks` / `run_tray_click`, `close_main_window`, `hide_main_window`, `finish_hint_wait`, `finish_click_wait`, `hide_silent_start`, `show_window`, `hide_window` and the `Shell::logic(ctx)` call (30 uses of `Context` in the file). The rest (`run_launch`, `answer_opened`, `run_shell_jobs`, `forward_copies`, the upload and error pumps, `refresh_tray_menu`, `rebuild_tray_menu`) needs none.
- `Shell` (`crates/shell/src/lib.rs`) still owns `ShellCore` plus the egui state; `AppCore` cannot hold the core until the core is moved out of `Shell` (U-12 left it inside). That move is the real first commit of U-13.
- Test first, as the card says: `apps/desktop/tests/wiring_core.rs::a_tray_pick_and_a_second_launch_with_no_ui_emit_one_want_window_each` and `…::the_main_window_bounds_are_saved_without_a_ui`. They fail to compile until the type exists, so write them together with the type, red-first by a stub that returns nothing.
- Parity ladder before and after: `app_lifecycle`, `shell_main_window`, `settings_window`, `editor_window`, `capture_overlay`, `capture_hotkey`, `shell_toast`, `recording_bar`, `scrolling`, then the full `cargo xtask e2e` (about 30 min a suite group on this machine, ~5 min to build the e2e profile after any change in a crate under `apps/desktop`).
- Layer rule to keep: `crates/shell-core` is L3 and may not reach egui, eframe, winit or wgpu (`xtask/layers.toml`, `cargo xtask layers`); an `AppCore` in `apps/` (L5) is not under that rule, so a headless check for it needs its own crate or a `cargo tree` test, as U-12 did.

## Safety state

Disk: `/Users/tam/data` 54 GiB free. `~/sharex-rev5/wt` is detached at `3755b37f` (release builds go to `~/sharex-rev5/target`; re-point it with `git -C ~/sharex-rev5/wt checkout --detach <commit>`). No `sharex-desktop` process of mine is running. The owner's file `docs/plan/v7/plan_v6_rev5_remain.md` is modified in the working tree by the owner and was not touched.
