# P0.1 · Freeze: the red list at `9062779e` (2026-12-17)

- **State:** partial. P0.1 done, P0.2 traced, P0.3 and P0.4 wait for D10 and D11 (STOP-1, STOP-2), P0.5 to P0.7 not started.
- **Where:** worktree `$HOME/sharex-v6` (branch `v6/resource`, clean checkout of `9062779e`), `CARGO_TARGET_DIR=$HOME/sharex-v6-target`, macOS 27.3, Apple M1, displays 2560x1440 (main) and 1080x1920. Raw logs: `$HOME/sharex-v6-target/logs/P0.1-*.txt`.

## Runs

| Command | Result (verbatim) | Time |
|---|---|---|
| `cargo xtask ci` | `xtask ci: 'cargo test -p sharex-desktop --features e2e --lib --test control --test startup' failed` · `ci exit=1`. Steps before it all passed: fmt, `clippy --workspace --all-targets -D warnings`, `xtask orig-check/layers (78)/boundaries (78)/contracts (32)/duplicates/comments (2032 files, 0 baseline exceptions)/ui-rule (282 files)/settings-readers (261 paths)/i18n (57 keys)`, `trace (enforce, unit): 788 ids checked, 0 with gaps`, `xtask status: up to date`, `xtask fixtures: ok (356 files, 25 rows)`, `clippy -p sharex-desktop --all-targets --features e2e` | 15:21:54 to 15:28:20 (6 m 26 s) |
| `cargo xtask e2e` (full, includes the six `visual_*` suites) | 141 suites, **1035 passed, 15 failed, 7 ignored** · `xtask e2e: failing suite(s): history_image, scrolling, visual_capture, visual_editor, visual_shell` | 15:29:17 to 16:41:59 (72 m 42 s) |
| the five failing suites again | the **same 15 failed** (`history_image 8 passed 2 failed`, `scrolling 5 passed 1 failed`, `visual_capture 0 passed 1 failed`, `visual_editor 0 passed 8 failed`, `visual_shell 0 passed 3 failed`) | 3 m |
| `cargo test --workspace --no-fail-fast` (the last step of `ci`, which never ran) | 626 targets, **5264 passed, 0 failed, 8 ignored** · `ws exit=0` | 16:42:31 to 16:49:36 (7 m 5 s) |
| control test alone, 10 times | `the_running_app_answers_auth_inspect_and_quits_with_code_zero`: 10 ok, 0 FAIL | 2 m |

`cargo xtask e2e --visual` is the same six `visual_*` suites that the full run already contains; it is run again as written at P0.7.

## The red list (16 ids, 4 causes)

**A · F-HIST-11, needs D10 (P0.3, STOP-1)** · deterministic (2 of 2 runs)

| Test | Failure (verbatim) |
|---|---|
| `history_image::tiles_have_a_header_on_top_a_play_badge_a_star_and_a_placeholder_for_a_missing_file` | `history_image.rs:251:9: assertion left == right failed  left: Some((248.0, 150.0))  right: Some((250.0, 150.0))` |
| `history_image::thumbnail_size_and_header_position_change_the_tiles_and_are_stored` | `history_image.rs:492:6: called Result::unwrap() on an Err value: "Timed out waiting for the new tile size"` |

**B · F-SCR-06, P0.5** · deterministic (2 of 2)

| Test | Failure (verbatim) |
|---|---|
| `scrolling::the_options_dialog_saves_the_options_and_they_come_back_after_a_restart` | `scrolling.rs:379:6: … "Timed out waiting for the options in the saved settings; saved options Err(Error(\"EOF while parsing a value\", line: 1, column: 0)); log \"\""` |

**C · stored visual baselines are older than the UI parity work, needs D11 (P0.4, STOP-2)** · deterministic (2 of 2). Side-by-side: `handoffs/P0/sidebyside/sheet.html` (stored baseline, actual, Electron reference per id).

| Id | Suite | Diff vs the stored baseline | Note |
|---|---|---|---|
| `s-cap-01` (light and dark) | `visual_capture` | 12.07 % | same size 400x300 |
| `s-shell-01`, `s-shell-02` | `visual_shell` | 6.48 % each | 900x720; the actual is closer to the Electron picture than the stored one (rail spacing, font, hotkey rows) |
| `s-shell-03` | `visual_shell` | 23.31 % | 900x720 |
| `s-ed-01` | `visual_editor` | 21.03 % | 1238x640 |
| `s-ed-02` | `visual_editor` | 99.98 % | 1238x640; stored = an unstyled black window, actual = the redesigned Start Screen, which equals `docs/old_screenshot/s-ed-02.dark.png` |
| `s-ed-05`, `s-ed-07`, `s-ed-08` | `visual_editor` | 17.94 %, 36.81 %, 42.00 % | 1238x640 |
| `s-fx-01` | `visual_editor` | 100 % | **size changed** 1000x700 to 1080x760 |
| `s-pin-01` | `visual_editor` | 100 % | **size changed** 480x320 to 560x360 |
| `s-view-01` | `visual_editor` | 100 % | **size changed** 2560x1269 to 1080x1728: the viewer reads `monitor_size` of the display it opens on (`features/domain/viewer/src/ui/window.rs:153,163`); the stored one was taken on a 2560 display, the run opened it on the 1080 one. Environment-dependent expected value |

(For the multi-theme ids only the theme that failed first is listed; a test stops at its first failing theme.)

**D · flake candidate, P0.6**

| Test | Evidence |
|---|---|
| `control::the_running_app_answers_auth_inspect_and_quits_with_code_zero` | failed once inside `ci`: `control.rs:85:52: nodes` (the `ui.inspect` reply of viewport `main` had no `nodes` array); 10 of 10 ok when run alone afterwards. The failing run was the first launch of a binary built seconds before (see E-00 NEW finding 1). The failed test left its app running: 49 minutes later the same app answered `ui.inspect main` with **80 nodes**, so the window existed and the reply at the failure time was early. Hypothesis (not yet proven): `app.settle` returns `ok` before the first frame of the main viewport |

## P0.2 · the display-width group (the 12 of the plan)

Passes today on the 2560 display (full run): `main_window_opens_at_the_saved_size_and_position`, `custom_uploader … 1120 by 760` (`opens_from_the_main_navigation_at_1120_by_760…`), `a_history_window_opens_at_its_saved_size_and_place`, `layout_parity` `s_ed_01`, and the three `fs_16_*` toast cases. The runner rewrote the three matching rows of `E2E-REPORT.md` from fail to pass.
The eight `visual_editor` cases still fail, but **not by width**: five have the same size and a stale stored picture, three changed size (table C). No code or expected value was changed.

## Questions for the owner (the script is waiting at these)

1. **D10** (P0.3): A (keep the Electron layout; the two ported `history_image` cases expect 248) or B (keep 250; change two `layout_history` expectations)? Recommended in `docs/plan/v5/03-implementation-status.md` §3: A.
2. **D11** (P0.4): which of the 12 ids of table C may get `--update-baselines`, after looking at `handoffs/P0/sidebyside/sheet.html`? For `s-view-01` the stored picture also depends on the display, so approving the new one fixes it only for this display layout.
