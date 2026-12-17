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
