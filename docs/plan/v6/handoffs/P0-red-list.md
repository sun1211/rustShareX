# P0.1 · Freeze: the red list at `9062779e` (2026-12-17)

- **State:** partial. P0.1 to P0.6 done; P0.7 in progress (pass 1 red, see P0.7a).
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

**C · stored visual baselines are older than the UI parity work, needs D11 (P0.4, STOP-2)** · deterministic (2 of 2). Side-by-side: `handoffs/P0/sidebyside/sheet.html` (the pictures were removed on 2026-12-25; see commit `f01a9efd`) (stored baseline, actual, Electron reference per id).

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

## Owner answers (2026-12-17)

D10 = **A** · D11 = **all 12 ids of table C** · D12 = adopt Revision 4 (EC11, EC12, flake, resume, borderline, ±1 MB) · D13 = measure the emoji table first, ask at E-16 · D14 = one agent, run directly.

## P0.3 · F-HIST-11 done (commit `268f41fa`)

| Criterion | Command | Result (verbatim) | Verdict |
|---|---|---|---|
| the two ported cases expect the Electron layout: 248 x 150 in the 250 px tile, and 318 x 200 in the 320 px tile (same rule: tile minus 1 px border each side) | `cargo xtask e2e --suite history_image` | `test result: ok. 10 passed; 0 failed` | PASS |
| `layout_history` (the Electron measurements) unedited and green | `cargo test -q -p sx-feature-history --test layout_history` | `test result: ok. 18 passed; 0 failed` | PASS |
| red check: a wrong expected value fails | set 247 and 317, run both cases | `tiles_have_a_header_… --- FAILED  left: Some((248.0, 150.0))  right: Some((247.0, 150.0))`, `thumbnail_size_and_header_… --- FAILED … "Timed out waiting for the new tile size"`; restored, both green again | PASS |

The 318 is derived from the Electron rule (tile 250, picture 248), not read from the Rust output; the red check shows the Rust output is exactly 248 and 318.

## P0.4 · visual baselines done

Command: `cargo xtask e2e --suite visual_capture --suite visual_editor --suite visual_shell --update-baselines` (exit 0; `Update::All` overwrites only a picture that differs beyond tolerance, `crates/e2e-client/src/visual.rs`).

| Criterion | Command | Result (verbatim) | Verdict |
|---|---|---|---|
| the three red suites are green after the update | same command | `ok. 1 passed` (capture), `ok. 8 passed` (editor), `ok. 3 passed` (shell) | PASS |
| green twice in a row, without the update flag | `cargo xtask e2e --visual`, run 1 and run 2 | both `exit=0`; per suite `1 passed`, `8 passed`, `3 passed`, no failure | PASS |
| only the approved pictures changed | `git status --short` | 21 PNG files under `apps/desktop/tests/e2e/visual/mac/` | see the scope note |

**Scope note (needs the owner's eye).** The 21 files are the 12 approved ids **plus 8 sub-states that the same 12 test functions also compare** and that the old run never reached, because a test stops at its first failing picture: `s-ed-03`, `s-ed-04`, `s-ed-06`, `s-ed-07a`, `s-fx-02`, `s-fx-03`, `s-pin-02`, `s-pin-03`. They were stale for the same reason and the 12 tests cannot be green without them, so they were updated in the same run, but you approved the 12 by name. Pictures: `handoffs/P0/sidebyside-extra/sheet.html` (the pictures were removed on 2026-12-25; see commit `f01a9efd`) (old stored | new | Electron). Sizes: `s-fx-02`/`s-fx-03` 1000x700 to 1180x760, `s-pin-03` 480x960 to 760x560 (the Electron reference is 760x560), the others unchanged in size. To refuse any of them: `git checkout 268f41fa -- apps/desktop/tests/e2e/visual/mac/<id>.dark.png` and the owning test stays red.

**Open risk (not closed here).** `s-view-01`, `s-fx-0x`, `s-pin-0x` take their size from the display the window opens on. The new baselines were taken with the windows opening on the layout of this session (they came out 1080x1728 for the viewer: the 1080x1920 display). They passed twice in a row, but the stored size is a property of this display arrangement; if the cursor or the main display changes, `s-view-01` can go red again. P0.7's second green run and every later full run are the check.

## P0.5 · F-SCR-06 done (root cause: the options were written to a place the schema refuses)

**Trace (every step is real output):**

| Step | Evidence (verbatim) |
|---|---|
| The click reaches the app | app log: `{"level":"info","message":"scrolling capture: options handed to the settings"}` |
| No settings file is ever written | personal folder at the timeout: `"History.db"=12288B "Models"=64B "Logs"=96B "app.log"=1336B`, **no `ApplicationConfig.json`** |
| The hook sees the change and tries to store it | `scrolling_hook: change ScrollingOptions { … auto_scroll_top: false … } -> ScrollingOptions { … auto_scroll_top: true … }` |
| Every store is refused, and the refusal is thrown away (`let _ =` in `store`, `last` is already set, so there is no retry) | `store ScrollingCaptureOptions.StartDelay -> Err("InvalidParams(\"path\")")` for all 8 members |
| The real `settings.set` handler (no UI, kernel test rig) refuses the top-level path and accepts the nested one | `PROBE ScrollingCaptureOptions.StartDelay -> Err("InvalidParams(\"path\")")` · `PROBE DefaultTaskSettings.CaptureSettings.ScrollingCaptureOptions.StartDelay -> Ok("ok")` (`.AutoScrollTop`, `.ScrollMethod` also ok); controls `ProxySettings.Password -> Ok`, `AutoCaptureRepeatTime -> Ok` |
| The schema puts the class under the capture settings | `libs/config/src/generated.rs:347` is a field of `TaskSettingsCapture`; original `TaskSettings.cs:376,438` `class TaskSettingsCapture { … public ScrollingCaptureOptions ScrollingCaptureOptions }`, `SettingManager.cs:259` `DefaultTaskSettings.CaptureSettings.ScrollingCaptureOptions`; `$TS` `cov-b-scrolling.test.ts:13` reads `DefaultTaskSettings?.CaptureSettings?.ScrollingCaptureOptions` |

The write was not missing, truncated or racing: it was refused. Before this fix the Rust app could not save these options at all, and a seeded `ScrollingCaptureOptions` at the top level was read by the hook only because the reader used the same wrong place.

**Fix (owner answer: yes, product and both test places).** `apps/desktop/src/capture_options.rs`: the hook reads the stored options with the JSON pointer `/DefaultTaskSettings/CaptureSettings/ScrollingCaptureOptions` and writes each member to `DefaultTaskSettings.CaptureSettings.ScrollingCaptureOptions.<member>`. Tests moved to the same place as `$TS`: `scrolling.rs` (the expected path, the error read-back, the seed of `stop_brings_a_running_capture_back_to_ready`) and the seed of `Launch::Scrolling` in `layout_parity.rs`.

| Criterion | Command | Result (verbatim) | Verdict |
|---|---|---|---|
| RED: with the nested expectations and the unchanged product the case fails for the right reason | `cargo test -q --profile e2e -p sharex-desktop --features e2e --test scrolling -- --test-threads=1` | `Timed out waiting for the options in the saved settings; saved options Err(Error("EOF while parsing a value", line: 1, column: 0))` · `test result: FAILED. 5 passed; 1 failed` | RED as intended |
| GREEN: the options case passes and the options come back after a restart | `cargo xtask e2e --suite scrolling --suite auto_capture --suite layout_parity`, two runs | `the_options_dialog_saves_the_options_and_they_come_back_after_a_restart ... ok` in both runs; `scrolling ok. 6 passed` (run 1), `auto_capture ok. 5 passed` (both runs) | PASS |
| the red check: the unfixed product is the broken implementation | the RED row above is the same tree without the `capture_options.rs` change | fails, then passes with the change | PASS |
| `ApplicationConfig.json` read back holds the options | the case reads the file in the personal folder and asserts `AutoScrollTop true`, `ScrollMethod MouseWheel`, `StartDelay 300` under `DefaultTaskSettings.CaptureSettings.ScrollingCaptureOptions` | the case passes | PASS |
| `layout_parity` still passes with the moved seed | second run | `154 passed; 1 failed` — the one failure is the flake `ui_p_2_01_…` (10 of 10 alone, `flakes.md`) | PASS (flake listed) |
| fmt, clippy, comments | `cargo fmt --all -- --check`, `cargo clippy -q -p sharex-desktop --all-targets --features e2e -- -D warnings`, pre-commit `xtask comments` | no output, no warning | PASS |

**Not fixed here (noted, EC3 forbids extra work):** `store()` still discards a refused `settings.set`; that silence is why the defect lived unnoticed. A follow-up could log a refusal. **Environment event** during this step: see `flakes.md` (140 `layout_parity` cases failed once with `not found: window`, then passed).

## P0.6 · control test flake done (root cause: `app.settle` said `ok` before the first frame)

**What failed:** `cargo xtask ci` step 4, `control::the_running_app_answers_auth_inspect_and_quits_with_code_zero`, `control.rs:85:52: nodes` (`.expect("nodes")` on the `ui.inspect` reply). The case passed 10 of 10 alone, so the reason had to be found by reproducing it, not by re-running.

**Reproduction on the real app** (`handoffs/P0/p06_probe.py`: starts the e2e-built app, connects the moment the control port listens, calls `app.settle`, then `ui.inspect` of `main`, prints the verbatim replies). Unfixed binary, warm, 10 launches, 5 of them:

```
connect@0.26s settle->{"id": 1, "result": "ok"} @0.28s inspect-> {"error": "no tree yet for `main`", "id": 1}
```

The other 5 reached the first frame in time (`@0.39s inspect-> 80 nodes`). So `ui.inspect` had no `result`, which is exactly `.expect("nodes")`. A heavily loaded machine (the `xtask ci` run) makes the first frame later, so the race is hit more often than in a quiet run.

**Root cause:** `UiBridge::settle` (`crates/control/src/bridge.rs`) calls the UI settled when two polls see an unmoving pass counter, an empty input queue and no repaint delay of 100 ms or less. Before the window has ended its first pass all three hold trivially (counter 0, no delays recorded, `Iterator::all` of an empty map is true), so a client that connects early is told `ok` about a window that has no tree. `docs/control-protocol.md:59,90` say `ok` means the UI is idle and that a client reads after it.

**Fix:** `settle` counts the UI as settled only after the root window has ended one pass (`root_passes > 0`), with a step comment. The router's `app.settle` loop keeps retrying until its timeout, so a late first frame makes it wait and not fail.

| Criterion | Command | Result (verbatim) | Verdict |
|---|---|---|---|
| RED: the new unit test fails on the unfixed code, for the right reason | `cargo test -q -p sx-control the_ui_is_not_settled` | `settled before the first pass` · `test result: FAILED. 0 passed; 1 failed` | RED as intended |
| the test's second half models a still window, not a window that keeps repainting | first version of the second half failed on the fixed code; diagnostic print: `DIAG repaint_delay=0ns` (egui asks for an immediate repaint after a first frame) | fixture changed to a long delay, with a comment; the assertion and its meaning did not change | fixture was wrong, product right |
| GREEN | `cargo test -q -p sx-control` | `test result: ok. 10 passed` and `ok. 16 passed` | PASS |
| red check: take the condition out again | same test with `if now == last && self.is_idle()` | `settled before the first pass` · `1 failed`; restored, `10 passed` | PASS |
| Real app, same probe, 10 launches (after one discarded warm-up) | `python3 -I p06_probe.py <bin> <port>` | unfixed: 5 of 10 `no tree yet`. **Fixed: 10 of 10 `inspect-> 80 nodes`**, `settle ok` at 0.37 to 0.47 s (it now waits for the first frame) | PASS |
| The named case, alone, 10 times | `cargo test -q --profile e2e -p sharex-desktop --features e2e --test control the_running_app_answers_auth_inspect_and_quits_with_code_zero -- --test-threads=1 --exact` | `pass=10 fail=0`; whole suite `test result: ok. 3 passed` | PASS |
| fmt, clippy | `cargo fmt --all -- --check`, `cargo clippy -q -p sx-control --all-targets -- -D warnings` | no output | PASS |

**Edge case checked (silent start, the window is created invisible):** a root pass still happens there (`settle` returned `ok` with 80 nodes in 9 of 10 fixed runs), so the new condition does not hang it. The probe found a second, older problem that this fix does not touch and does not cause: see `flakes.md`, "Open observation".

**NOT VERIFIED:** the fix removes the race for any machine load only by construction (the condition is "first root pass ended"); the original failing `xtask ci` run could not be replayed under the same load. P0.7 runs `cargo xtask ci` again in full.

## P0.7a · pass 1 was red: `ui.clickId` read the layout from before its own scroll (found while closing P0)

Pass 1 of P0.7 (`cargo xtask ci`, HEAD `ee01bb10`): 1093 passed, 2 failed (`layout_parity` only). One of them is a defect of the control bridge, which the green runs of P0.1 and P0.5 had not shown (it fails 15 to 25 % of the runs, with and without the P0.6 change).

**Trace (real app, temporary diagnostics, all reverted):**

| Step | Evidence (verbatim) |
|---|---|
| The About entry is on screen at the end, the window is visible, but the `about` window has no tree | `s-main-nav-about bounds=[8.0,515.0,228.0,547.0]` · `about viewport: Err("no tree yet for `about`")` · `window.state: visible: true` |
| A second click on the same button opens About, every time (3 of 3 failing runs) | `second click -> Ok(())` |
| `find` (`bridge.rs`) first sees the button below the window (555 high), asks egui to scroll it into view, and reads the tree again after `wait_stable` | `reachable=false rect=[[8.0 597.0] - [228.0 629.0]] pass=54` · `after scroll rect=[[8.0 597.0] - [228.0 629.0]] pass_at_inject_return=57 pass_now=62` (same rectangle: the click point is y = 613, outside the window) |
| The scroll shows 1 to 3 passes later; there is no long animation | timeline, failing run: `wait_stable returned after 9 ms at pass 64 rect.y0=597` and, next sample, `t=9ms pass=66 rect.y0=515`; passing run: `wait_stable returned after 13 ms at pass 63 rect.y0=515` |

**Root cause:** `wait_stable` returns when the viewport reports a repaint delay above zero. The pass that took the `ScrollIntoView` request can report that, and the pass that shows the scroll comes after it, so the tree read right after is the one from before the scroll, and the click is injected at a point the window no longer has the button on.

**Fix (`crates/control/src/bridge.rs`, `find`):** after the scroll request the tree is read again until the widget is reachable by the click (`is_reachable`), bounded by the module's existing `STABLE_WAIT` (250 ms); past the bound it acts on the newest layout as before.

| Criterion | Command | Result (verbatim) | Verdict |
|---|---|---|---|
| RED: the case fails alone on the unfixed code | `cargo test -q --profile e2e -p sharex-desktop --features e2e --test layout_parity ui_p_1_03_a_screenshot_reply_states_its_display_scale -- --test-threads=1 --exact` ×10, ×20, ×10 | `pass=6 fail=4`; `pass=7 fail=3`; interleaved A/B `pass=9 fail=1 / pass=7 fail=3 / pass=8 fail=2 / pass=8 fail=2` | RED (15 to 40 %) |
| GREEN: the same command ×40 with the fix | same | `pass=40 fail=0` | PASS |
| red check on the same tree: loop exit forced on the first read (the old behaviour) | same ×30 | `OLD behaviour x30: pass=23 fail=7` | RED as intended; fix restored (`cmp` identical) |
| new test `clicking_a_button_below_the_fold_scrolls_to_it_and_reaches_it` (`crates/control/tests/channel.rs`, a button 40 rows down a 60-point scroll area) | `cargo test -q -p sx-control --test channel` | `test result: ok. 17 passed`; with `ScrollIntoView` replaced by `Focus`: `left: 0 right: 1` · `FAILED`; restored `17 passed` | PASS. **Honest limit:** this test does not reproduce the race (30 of 30 pass on the unfixed code; the test rig scrolls in the same pass, also with frames paced at 16 ms); it guards the scroll-then-click path, the race itself is shown by the e2e numbers above |
| fmt, clippy, crate tests | `cargo fmt --all -- --check`, `cargo clippy -q -p sx-control --all-targets -- -D warnings`, `cargo test -q -p sx-control` | no output; `10 passed`, `17 passed` | PASS |

`ui_p_2_01` (the other red of pass 1) is not explained: see `flakes.md`, "P0.7 pass 1". Pass 1 must be run again in full.
