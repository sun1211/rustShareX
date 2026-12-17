# Flakes and environment events found while running the v6 script

Rule (plan §12.1 rule 5): a red that the row cannot explain is run alone 10 times; 10 of 10 green is a flake, listed here, and the row goes on. No retry wrapper, no edit, no ignore.

| Date | Case | Where it failed | Command run 10 times alone | Result | Row that met it |
|---|---|---|---|---|---|
| 2026-12-17 | `scrolling::the_scripted_page_is_stitched_taller_than_the_region` | the second full run of the P0.5 check: `scrolling.rs:248:13: assertion left == right failed: width 239  left: 239  right: 200` (passed in the run before) | `cargo test -q --profile e2e -p sharex-desktop --features e2e --test scrolling the_scripted_page_is_stitched_taller_than_the_region -- --test-threads=1 --exact` | 10 passed, 0 failed | P0.5 |
| 2026-12-17 | `layout_parity::ui_p_2_01_a_window_picture_is_the_window_and_only_the_window` | the same run: `layout_parity.rs:2259:65: viewer: no window picture: viewport viewer has no window rectangle` | `cargo test -q --profile e2e -p sharex-desktop --features e2e --test layout_parity ui_p_2_01_a_window_picture_is_the_window_and_only_the_window -- --test-threads=1 --exact` | 10 passed, 0 failed | P0.5 |
| 2026-12-17 | `control::the_running_app_answers_auth_inspect_and_quits_with_code_zero` | `cargo xtask ci` step 4: `control.rs:85:52: nodes` | `cargo test -q -p sharex-desktop --features e2e --test control the_running_app_answers -- --test-threads=1` | 10 passed, 0 failed (alone, warm binary). **Not a flake: a race, root cause and fix in `P0-red-list.md` P0.6** | P0.1, P0.6 |

## Environment event (not a test flake)

2026-12-17, the first P0.5 run of `layout_parity`: **140 of 155 cases failed** with `the screen did not open or could not be photographed: not found: window "settings" at [805.0, 178.0, 950.0, 752.0]` (`layout_parity.rs:231`). Three of them run alone straight afterwards failed the same way; the same three passed on the committed HEAD, on my edited tree, and in a full run about 25 minutes later (154 of 155). The Mac was in use (Chrome frontmost, the mouse on the primary display, `pmset`: display sleep prevented by `caffeinate` and Chrome). The cause was not isolated; the harness looks for each window by title and rectangle in the on-screen window list, so a window that is not on the active Space or not on screen is "not found". **Consequence for every later real run:** the active Space must show the desktop of the primary display (no full-screen app, no other Space), and the Mac must not be used while a window suite runs; a run that fails 100+ cases with `not found: window` is an environment event, not a result.

## Open observation, not fixed (EC3): `app.settle` times out on a silent start

Found by the P0.6 probe (`handoffs/P0/p06_probe.py`, `-silent`): with the window hidden, `app.settle` sometimes answers `{"error": "settle timed out; still busy: ui (main)"}` after 5 s. The unfixed binary: 2 of 11 runs (one of them the discarded warm-up); the fixed binary: 2 of 13 readable runs. It is **not** caused by the P0.6 fix (the unfixed binary does it as well). "still busy: ui (main)" means the `main` viewport keeps a repaint delay of 100 ms or less while hidden, which is also what the idle-CPU gate T2 is about; the owner's plan rows for the idle repaint (wave 1) are where it belongs. No test, gate or baseline was touched for it.

## P0.7 pass 1 (HEAD `ee01bb10`): `cargo xtask ci` red in `layout_parity`, 2 cases of 155

`ci` ran all 141 e2e suites (1093 passed, 2 failed, 7 ignored over 144 targets); the control test of P0.6 passed. Only `layout_parity` failed. Alone, 10 runs each:

| Case | In `ci` | Alone ×10 (same build) | Verdict |
|---|---|---|---|
| `ui_p_1_03_a_screenshot_reply_states_its_display_scale` | `layout_parity.rs:1799: the About window opens: "Timed out waiting for the about window"` | 6 of 10, then 7 of 10 ok; interleaved A/B: 17 of 20 ok with the P0.6 fix, 15 of 20 ok without it | **Not a flake: a race in the control bridge, traced and fixed** (`P0-red-list.md` P0.7a) |
| `ui_p_2_01_a_window_picture_is_the_window_and_only_the_window` | `layout_parity.rs:2269: ruler: 25 % of the picture is wallpaper blue` | first 10 runs after `ci`: **0 of 10 ok, the same message every time**; about 45 minutes later: 10 of 10 ok (`p201.txt`: 20:58 to 21:08), and 3 of 3 on the pre-P0.6 build | **Listed as an unexplained, state-dependent failure.** It is not the P0.6 change (it failed before and passed after, on the same code). Not explained: see below |

**What is known about `ui_p_2_01`:** `app.windowshot` (`apps/desktop/src/e2e.rs:263`) takes the window's own pixels after floating the window on top for a fixed 600 ms, because "the OS does not paint a window that other windows (an IDE, a terminal) cover completely". At the time the window list showed VS Code over the left 60 % of the primary display and three Finder windows (`allwin`, owner names and bounds only, no titles). **Hypothesis, not verified:** the 600 ms is a race against the OS repaint of a covered window, and a loaded or busy Mac (the run right after a 70-minute `ci`) loses it. To verify: run the case alone while the machine is deliberately loaded (a CPU burner) and with the window fully covered, and see whether the share of blue pixels rises; no test, wait or threshold was touched.
