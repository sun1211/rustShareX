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

## Environment event 2026-12-17, about 21:15: the 2560 x 1440 display is gone (STOP-3)

`preflight` at the start of this session: `display 2: 2560x1440 scale=1.0 main=true`, `display 1: 1080x1920 scale=1.0 main=false`, `displays=2`. At 20:20 the window list still showed VS Code at `[3,30 1547x1324]`. At about 21:15, before the second try of P0.7 pass 1:

```
display 1: 1080x1920 scale=1.0 main=true
displays=1
```

`system_profiler SPDisplaysDataType` lists only `DELL P2319H, Resolution: 1080 x 1920, Main Display: Yes, Online: Yes`; `NSScreen.screens` has one screen, `frame=(0, 0, 1080, 1920)`; a `caffeinate -u` wake and a 20 s wait did not bring the other display back. The plan's card P0 says "Fit: local-mac with the primary display at least 1300 px wide (2560 here)", and the 12 display-width cases of P0.1 failed on exactly this 1080 px display. A pass started now would be red for that reason alone, and no value, test or baseline may be edited for it (EC2, EC7). **Pass 1b is not started; the owner must reconnect (or wake) the 2560 x 1440 display.**

## P0.7 pass 1c (HEAD `611ab621`, both displays on): `cargo xtask ci` red in one platform test, not in e2e

`ci` ran its 141 e2e suites first and they were all green (`layout_parity: 155 passed; 0 failed` in 1022 s, so both cases of pass 1 passed). Its last step, `cargo test --workspace`, stopped at one case (`passed=5166 failed=1 ignored=15 targets=615`, 22:01 to 23:13):

```
test a_file_written_again_later_is_reported_as_changed_not_created_again ... FAILED
crates/platform/tests/native_watcher.rs:93:9:
assertion `left == right` failed: shot0.png: every file's kinds: {"shot0.png": [Created], "shot1.png": [Created, Changed], ... "shot7.png": [Created, Changed]}
  left: Some([Created])
 right: Some([Created, Changed])
```

Only the first of the 8 files lacked its `Changed` (the append at +350 ms was never reported); the other 7 were right. Nothing in `crates/platform` was touched since the run in which it passed (P0.2: workspace 5264 passed, 0 failed; pass 1: the same step green).

| Case | In `ci` | Alone ×10 (same build) | Verdict |
|---|---|---|---|
| `native_watcher::a_file_written_again_later_is_reported_as_changed_not_created_again` | red once (above) | `cargo test -p sx-platform --features native-shell --test native_watcher`: **10 of 10 ok** (5.67 to 5.78 s); the same with ten `yes` CPU burners running: **10 of 10 ok** | **Flake, cause not found.** The test asserts that the OS (FSEvents) delivers a later write 350 ms after the creation; one lost or merged OS event shows as a missing `Changed`. CPU load does not reproduce it. No test, wait or limit was touched. |

The pass is re-run under a new label (1d) on the commit that records this note.

## Environment event 2026-12-18, P0.7 pass 1d (HEAD `b33eb1b3`): the Mac was in use, 11 window cases failed

`ci` stopped after its e2e step (`passed=1084 failed=11 ignored=7 targets=144`, 23:17 to 00:13); `cargo test --workspace` never ran. All 11 failures are "the window is not on screen", in 5 of 141 suites, each suite otherwise green:

| Suite | Failed cases | Message |
|---|---|---|
| `app_lifecycle` | 6 of 46 (`main_window_*`) | `app_lifecycle.rs:1698: no on-screen ShareX window in "ShareX|830|360|900|752|0\ndialog|…|0\ntoast|…|0"` (the last field, `kCGWindowIsOnscreen`, is `0` for every window of the app) |
| `capture_overlay` | 2 of 32 | `not found: window "region-overlay-2" at [0.0, 30.0, 400.0, 300.0]` |
| `cov_d_toast_viewer` | 1 of 3 | `cov_d_toast_viewer.rs:214` |
| `editor_start_and_dialogs` | 1 of 21 | `crates/e2e-client/src/editor.rs:397` |
| `history_windows` | 1 of 7 | `history_windows.rs:180` |

Evidence for the cause (read at 00:13, right after the run): `HIDIdleTime` was 0.21 s and then 0.09 s (someone is typing or moving the mouse), the frontmost app was Google Chrome, and the window list showed Chrome at `[1484,52 1066x1320]`, Terminal at `[1941,866 597x507]` and three Finder windows on the primary display. It is the same signature as the first P0.5 event above (140 of 155 `layout_parity` cases, `not found: window`). The rule recorded there stands: the Mac must not be used while a window suite runs. **Not proven for each of the 11 cases**; the proof is that the same 5 suites pass in a pass run on an idle Mac. No test, wait or limit was touched.

Pass 1e starts only when the Mac has had no keyboard or mouse input for 10 minutes (`HIDIdleTime` gate in `p07_pass.zsh`, a script outside the repo).

## Environment event 2026-12-18, P0.7 pass 1e (HEAD `a6720c01`): `ci` green, `e2e` red because only the 1080 x 1920 display was on

Pass 1e started at 15:20:00 on a Mac that had had no input for 604 s (the gate of `p07_pass.zsh`). I did **not** run `preflight` before it; that was a miss of STOP-0, which lists the displays.

| Step | Result (verbatim from `P0.7-pass1e-summary.txt`) |
|---|---|
| `cargo xtask ci` | `ci exit=0 passed=6383 failed=0 ignored=15 targets=775 end 16:47:28` (15:20:00 to 16:47:28): the first green `ci` of the branch |
| `cargo xtask e2e` | `e2e exit=1 passed=1047 failed=8 ignored=7 targets=141 end 17:45:39`; `xtask e2e: failing suite(s): visual_capture, visual_editor` |

`preflight` after the run: `display 1: 1080x1920 scale=1.0 main=true`, `displays=1`. The 2560 x 1440 display that the P0.4 baselines were taken on was off. Picture sizes (`sips`, metadata only, the pictures were not opened):

| Case | Stored baseline (P0.4, 2026-12-17) | This run | Message |
|---|---|---|---|
| `s-view-01` dark | 2560 x 1296 | 1080 x 1728 | `differs from its baseline in 100.00% of pixels` |
| `s-fx-01` dark | 1180 x 760 | 1080 x 760 | `100.00%` (the window is clamped to the only display) |
| `s-pin-02` dark | 224 x 124 | 224 x 124 | `100.00%` |
| `s-cap-01` light and dark | 400 x 300 | 400 x 300 | `6.78%` |
| `s-ed-04`, `s-ed-03`, `s-ed-07a`, `s-ed-08` dark | 1238 x 640 | 1238 x 640 | `0.22%`, `0.25%`, `0.36%`, `0.81%` |

Two of the eight cases changed size with the display; the other six keep their size, so their cause is **not shown** to be the display. Only a re-run with the 2560 display on tells (STOP-3). Not edited: no baseline, no test, no gate. `E2E-REPORT.md` was rewritten by the runner from this run (all dates, 8 rows fail); I restored it with `git checkout` because the run does not count, a valid run rewrites it. The input log of the pass (`P0.7-pass1e-input.txt`) shows short keyboard or mouse activity at 15:21, 16:19, 16:29, 16:31, 16:45, 17:15, 17:16, 17:29 and 17:30; no window case of `ci` or of the 133 passing `e2e` suites failed.

Pass 1f runs when `preflight` prints `displays=2` and the Mac has had no input for 10 minutes.

## 2026-12-18, E-14: `native::macos::tests::include_cursor_draws_only_around_the_pointer` fails when someone is using the mouse

| Date | Case | Where it failed | Command run alone | Result | Row that met it |
|---|---|---|---|---|---|
| 2026-12-18 | `include_cursor_draws_only_around_the_pointer` | once in `cargo test -p sx-platform --features native-tests` (137 passed in E-12's and E-13's runs), then 2 of 10 and 1 of 12 alone: `macos/tests.rs:158:5: the cursor changed no pixel` | `cargo test -p sx-platform --features native-tests --lib include_cursor_draws_only_around_the_pointer` | runs 1 to 10 of the last series: **10 of 10 ok**, each started with 7 to 19 s without keyboard or mouse input (`HIDIdleTime`); the one failure of that series started with 0 s (input just before); run 12 at 0 s was ok | E-14 (the row does not touch capture; the cursor wrapper last changed in E-12, `a6720c01`) |

Reading: the test reads the real pointer and the real screen, so input during it can change the picture it compares; the failures follow input. **Not proven** as the cause: it was not run on the older binary with input on purpose. Listed here, no edit, no retry wrapper (plan §12.1 rule 5).

## 2026-12-19, E-21: `sharex-cli` `ts_ported` `ocr::reads_the_fixture_picture_as_text_and_as_json_with_a_real_engine` failed once in the full parallel run

| Date | Case | Where it failed | Command run alone | Result | Row that met it |
|---|---|---|---|---|---|
| 2026-12-19 | `ocr::reads_the_fixture_picture_as_text_and_as_json_with_a_real_engine` | once in `cargo test --workspace --no-fail-fast` (`apps/cli/tests/ts_ported/support.rs:47`): `sharex ocr hello.png --scale 1 exited 1 … the picture could not be read: The operation couldn't be completed. (TextRecognition.CRImageReaderError error 1.)` | `cargo test -p sharex-cli --test ts_ported ocr::` | ok 3 of 3 (the first run took 29 s, the next two 0.36 s); the second full workspace run: 648 targets, 5346 passed, 0 failed | E-21 |

Reading: the error comes from Apple's text-recognition engine (`TextRecognition.CRImageReaderError`) while it read the picture, inside the system and not in our pool code; it came with a cold engine (29 s) during a run with every test binary at once. **Not proven** as the cause: no failing run was repeated on the commit before E-21, because it did not fail again. It is recorded so that a second failure is recognised.

## 2026-12-19, E-26: `sx-feature-tools-data` `ocr_ui::select_region_recognizes_again_and_cancel_changes_nothing` failed once in the full parallel run

| Date | Case | Where it failed | Command run alone | Result | Row that met it |
|---|---|---|---|---|---|
| 2026-12-19 | `select_region_recognizes_again_and_cancel_changes_nothing` | once in `cargo test --workspace --no-fail-fast` (`features/domain/tools-data/tests/ocr_ui.rs:265`, `left: 1, right: 2`: the second recognition had not run when the count was read) | `cargo test -p sx-feature-tools-data --test ocr_ui select_region` ×5 | ok 5 of 5 | E-26 |

Reading: the test clicks and then steps frames until `is_busy()` is false (`pump`, `ocr_ui.rs:93`); if the click has not made the state busy at the first look, the loop ends at once and the count is read too early. It is a wait on an asynchronous job with no condition for "started", so a loaded Mac can make it fail. **Not proven** as the cause (it did not fail again, and the card of that row did not touch OCR); the test is not edited.
