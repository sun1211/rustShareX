# Review: can an AI execute the UI parity plan without being blocked?

Plan reviewed: `docs/plan/v6/ui-parity/` (`README`, `01-missing`, `02-differences`, `03-measurements`, `04-implementation-plan`,
`05-method-and-not-verified`, `spec/design-kit-rules.md`, `driver/`). Compared with what one full execution of it produced
(`docs/plan/v6/ui-parity-fix/`: `STATUS.md`, `REPORT.md`, `logs/`). Companion file with the reusable prompts:
`docs/plan/v6/PROMPTS_ui_parity_fix_loop.md`.

## 1. Verdict

**The plan is a good specification and a poor unattended script.** An AI can fix a screen from it without asking anyone, but it
cannot finish the plan without a human, for five reasons it does not state:

1. **The pass rule cannot be met for every screen** by any amount of correct work (the tool compares block boundaries at a 90 %
   rule; 1 px rasteriser and window-corner effects flip a row). 52 of 143 ids still differ after the work.
2. **Nine owner decisions are listed (D1-D9); at least eight more appeared during the work** and each stopped one or more screens.
3. **The plan needs a 2560 × 1440 display** (`05` §1) and never says so as a prerequisite. On a 1080 × 1920 display the wide windows
   cannot reach their size.
4. **Some plan statements are wrong against the old picture** (§4). The plan's rule 1 (picture and `$TS` source win) saved the work, but the plan
   does not tell the AI to re-measure instead of trusting a plan number.
5. **The plan's own completion gate is empty**: `cargo xtask trace --card UI-S-01` prints `0 ids checked, 0 with gaps` and exits 0
   (run during this review). Rule 5 and every card's *Verify* line lean on it.

What an AI **can** do alone from the plan today: write the tests from the old pictures, rebuild a screen on the kit, capture it,
measure it, and report honestly. That is what 118 commits (`git log e77f4460..HEAD`) did.

## 2. What the execution shows (numbers, not impressions)

| Measure | Plan promise | Result | Source |
|---|---|---|---|
| Ids `ok` in both themes | all 143 | **90**; 52 layout differs; 1 no Rust picture (`s-com-09`); 0 wrong size | `logs/S-13-parity-table.txt` |
| Before the work | | 3 `ok` dark / 4 light of 143, none signed | `ui-parity/README.md` |
| Plan cards | 40 rows (P 5, K 7, F 15, S 13) | P: 1 DONE, 4 PARTIAL. K: 5 DONE, 2 PARTIAL. F: 13 DONE, 1 PARTIAL, 1 report-only. S: 1 DONE, 2 PARTIAL, 2 IN PROGRESS, 8 NOT DONE | `STATUS.md` (counted by script) |
| Test ids | 83 named in the plan | 76 of them exist in code; **279 distinct `UI-*` ids** written; S-10 alone has `UI-S-10-01..54` where the plan names 4 | grep of `Covers: [UI-…]`; `STATUS.md` |
| Commits | one per card | 118 after `e77f4460`: 93 feat, 10 fix, 8 docs, 6 test, 1 refactor | `git log` |
| Owner sign-off of sheets | S-13 | 0 (a person must do it) | `REPORT.md` §S-13 |
| Full E2E | green before sign-off | 141 suites, 1057 results, **21 failed** (18 older, 3 load flakes), 70 min | `logs/S-13-e2e-full.txt` |
| Workspace tests | green | 5263 passed, 1 flaky failure, 8 ignored | `logs/S-13-test-workspace.txt` |

Why the 52 ids fail (first difference reported by the tool, `logs/S-13-parity-table.txt`): 26 a row with no partner or an offset,
16 a boundary share just under 90 % (84-89 %), 9 a horizontal boundary off by some pixels, 1 a different column count.
**20 of the 52 fail in one theme only** (13 only light, 7 only dark). For several of the light-only failures (`s-cap-03`, `s-cap-05`, `s-dest-03/05/07`,
`s-shell-08`) the report names the capture's window corners as the cause: the old window is transparent outside its 12 px
corners, the Rust capture is not (`REPORT.md` §S-03, §S-06, §S-07). I did not check the other light-only ids for the same cause.
The split by cause is prose in `REPORT.md` §S-13; I did not re-count it per id.

## 3. Blockers that will stop the next AI (with the fix)

Each row: what happens, the evidence, who can remove it.

| # | Blocker | Evidence | Who / fix |
|---|---|---|---|
| B1 | **Display**: wide windows (1100-1300 px) cannot be reached on a 1080-wide screen, so their size is "wrong" regardless of code. `s-view-01`, `s-hist-01/02`, parts of P-4 | `REPORT.md` §S-12: Electron 1300 × 700 / 1100 × 720, Rust 1080 × 700 / 1080 × 720; STATUS P-2: "Display is now 1 × 1080 × 1920" | **Plan**: add a "preflight" step that prints the display size and stops with NOT VERIFIED for ids wider than it. **Env**: a 2560 × 1440 display |
| B2 | **Acceptance rule unreachable for some ids**: 1 px rasteriser rows, window-corner transparency, faint-border detection, text widths. The rule forbids lowering thresholds (correct) but gives no exception path | 9 ids differ by a horizontal boundary; `s-set-02c` "1 px band artefact"; `s-tool-27` "1 px text rows"; light-only failures above | **Plan**: add an "exception" status: *tolerated difference* = ink-band numbers of both pictures within 1 px + owner's written acceptance. Do not change the tool thresholds |
| B3 | **Decisions the plan does not list** (D10 and later). Each blocks a screen until answered | open in `STATUS.md`/`REPORT.md`: D10 effects *Open image…/Load from clipboard* load a source picture, Rust hands the result away; icon set (`volume-x`, `minimize`, `list-filter`, `chart-column`, `folder-down`); kit slider thumb radius 6 → 5 (a kit test pins 6); history thumbnails (no decoded-picture path); import wizard's old horizontal scroll bar; portable-build picture (`s-com-08`); toast red overflow notice (no spec: BLOCKED in S-03); `s-set-01-theme` (old picture has *Follow system theme* on, the harness must turn it off to force a theme); re-approval of the `visual_*` Rust baselines | **Plan**: list these in §P-6 before work starts, each with a recommended answer. **Owner**: answer once, up front |
| B4 | **Plan numbers that were wrong** (§4) | `REPORT.md` §S-08 "Where the plan was wrong", §F-7, §S-05, §S-07, §F-11, §K-5 | **Plan**: mark every number "hint, re-measure from the picture"; fix the listed rows |
| B5 | **Vacuous gate** `trace --card <UI-…>`: UI cards are in no Ports line, so the command checks nothing | `REPORT.md` §P-1 NOT VERIFIED; run now: `trace (card, unit): 0 ids checked, 0 with gaps` | **Plan**: replace by `cargo test -p <crate> -- <test id>` per card and a grep that the `Covers:` ids named by the card exist; or register the UI cards in a Ports line |
| B6 | **Verify command too coarse**: `cargo xtask e2e --suite layout_parity` captures every state (155 tests at the end; 602 s for the first 106; `05` says ~6 min for 67) and gives no per-id way | the run used `cargo test --profile e2e -p sharex-desktop --features e2e --test layout_parity -- <state filters> --test-threads=1` | **Plan**: add the per-id capture command and the `cargo xtask parity --ids` command to every S card's *Verify* line |
| B7 | **No regression step for shared changes**. A kit change for S-10 (`hint_label`) silently broke 2 layout tests and 13 pictures of Task settings (S-04) | bisect: green `ca8c78a6`, red `f66fbe10`; fixed `3b64d072`; pictures `ok` 187 → 200 after | **Plan**: after every K/kit edit run all `layout_*` tests and the full `cargo xtask parity`, and diff the verdicts against the saved report (prompt F in the companion file) |
| B8 | **Tests under-specified**. The plan sketches 83 ids; real work needed 279. Its S-01 "one table-driven test" and S-10 "table-driven over 28 tools" were not workable as written; the plan does not give the harness facts a test needs | harness keeps an 8 px margin (window + 16), a text field's node rect is ≈ 9 px inset, centred text reports its anchor not its box, a progress bar has no node rect | **Plan**: add the harness cheat sheet (companion file, "Pitfalls") to §0; say "one test per visible rule, names `UI-S-nn-nn`" |
| B9 | **Plan size**: `04` is 959 lines / 131 KB; the work crossed several context resets and survived only because `STATUS.md` recorded each step | `STATUS.md` has 40 rows with commands and results | **Plan**: split `04` into one file per card (K-1.md, S-01.md …) so an agent loads one card, and keep `STATUS.md` as the single index |
| B10 | **Environment hazards** not in the plan: the disk filled (54 GB of build output; fixed by deleting `target/debug/incremental`); two GUI runs at once corrupt `target/parity/report.json`; the full E2E takes 70 min of an unlocked screen; **18 older E2E failures keep `cargo xtask ci` red**, so rule 5 ("finish a card with `cargo xtask ci` green") cannot be met | `REPORT.md` §S-13; memory note on the data volume | **Plan**: record the known-red baseline at the start (names of the 18) and define "no new red" as the card gate; add a disk preflight (`df`) |
| B11 | **Flaky tests** that wait for threads fail a full run once and pass 50 of 50 alone | `hash_ui::compare_two_files_shows_the_second_row`, `ocr_ui::select_region_recognizes_again_and_cancel_changes_nothing`, 3 `task_toast_actions` under load | **Plan**: add the rule "re-run alone and stress 20-50 times, report as flaky, never edit" |
| B12 | **Harness faults** found only by looking at pictures: `app.windowshot` returned wallpaper or another app for windows under other windows; a window completely covered by the developer's editor window came out as one flat colour `(32, 36, 38)` because macOS does not paint covered windows (fixed in S-03: the window is floated above the others for the shot) | `REPORT.md` §S-03 | **Plan**: P-2's acceptance should include "look at each first picture of a new state" |
| B13 | **What the old pictures do not show** stays NOT VERIFIED: hover/focus looks, Windows/Linux, 2× display, a held download for `s-com-09`, the pin on one display | `REPORT.md` §S-13 NOT VERIFIED | **Env/owner**: list the commands for a person with that hardware (they exist) |

## 4. Plan statements that did not match the old picture or `$TS` source

| Plan said | Found | Where |
|---|---|---|
| S-08: remove the *Annotate image* row (D5) | the old app has it as "Open in image editor"; relabel, not remove. "Show in file manager" → "Show file in explorer" | `REPORT.md` §S-08 |
| S-08: wrap labels ≈ 100 px, 6 px scroll bar | `width: 150`; the old bar is Chromium's 15 px classic bar | same |
| F-7 / S-04: the Task nav row and override cards are missing | they exist; the opener landed on a different page (the old pictures are taken in the *workflow's* task settings window) | `REPORT.md` §F-7 |
| F-5: Index folder "asks for a folder first" | `$TS` differs | `REPORT.md` §F-5 |
| F-11: start-screen column 276 px | `$TS dialogs.tsx:176` says 300; the picture measures 299 | `REPORT.md` §F-11 |
| S-05: widths 215 / 190 px | 230 / 210 (`JOB_STYLE` / `KEY_STYLE`) | `REPORT.md` §S-05 |
| S-07: UI-S-07-04 "eight and three" buttons | the old source has 10 and 4 | `REPORT.md` §S-07 |
| K-5: flyout pitch 44 px | measured 39 px before the change; old 36 | `REPORT.md` §K-5 |
| K-6: fix the type weights that fail | they already matched (test green at once) | `REPORT.md` §K-6 |
| F-3: scrolling frames as JSON | `$TS` `fake-scroll.ts` does not do that; none invented | `REPORT.md` §F-3 |
| F-12: the four picture buttons may be hidden by the open menu | all seven buttons existed; the bar itself was wrong | `REPORT.md` §F-12 |
| P-4 group C: `ocr-languages` "not settled by the sources read" (620×560 old vs 640×480 Rust) | the `$TS` default is 620×560 = the old picture, so no decision was needed | `REPORT.md` §P-4 |

Also: `STATUS.md` still shows S-03 and S-04 as "IN PROGRESS" while their reports describe the finished steps, and P-5 as "6 rows NOT STARTED" although F-3, F-4 and F-13 built those hooks; these rows were never closed.

## 5. What worked and should stay

- Authority order in rule 1 (old picture, then `$TS` source with `git show 6f1119d1:<path>`, then the design CSS in
  `spec/design-kit-rules.md`). Every wrong plan number in §4 was caught because of it.
- Per-screen tables with the old size, severity, expected result and `$TS` file:line. They let an AI start a screen in minutes.
- Test-first with a kept red run, and break-it checks (change one thing in the product, the named test must go red).
- Rule 2 (no substitute approach, ask) and D1-D9 answered at the start: nothing was invented; the exceptions are listed.
- `STATUS.md` with one row per card and "never say complete unless DONE".
- The measuring tool as a floor, not a ceiling: the plan itself says a green row still needs a look, and the work found
  differences the tool did not (icons, weight, colour).

## 6. Commands that work (all were run in this work)

| Purpose | Command | Note |
|---|---|---|
| Old source / CSS | `git show 6f1119d1:<path>` | pinned `$TS` |
| Capture one or more states | `cargo test --profile e2e -p sharex-desktop --features e2e --test layout_parity -- <s_xxx_nn> --test-threads=1` | zsh: split several filters with `${=FILT}` |
| Capture all states | `cargo xtask e2e --suite layout_parity` | 155 tests; needs the screen unlocked |
| Measure | `cargo xtask parity --ids <id1>,<id2>` | writes `target/parity/report.json`, `target/parity/sheet.html`; never two at once |
| Whole inventory | `cargo xtask parity` and `cargo xtask parity inventory` | regenerates `docs/plan/v3/07-layout-audit.md` |
| Side by side | `python3 docs/plan/v6/ui-parity-fix/driver/compose.py <ids>` | → `evidence/<id>.<theme>.jpg` |
| Crate tests | `cargo test -p <crate> --features ui` | |
| House gates | `cargo fmt`, `cargo xtask comments`, `cargo xtask ui-rule`, `cargo clippy -p <crate> --all-targets -- -D warnings`, `cargo xtask i18n` | |
| Completion gate | `cargo xtask trace --card UI-S-01` | **checks nothing today** (B5) |
| All checks | `cargo xtask ci` | stops at the first red step; with the 18 older E2E failures it never reaches the end |
| Real-app suites | `cargo xtask e2e --suite <name>` | updates `apps/desktop/tests/e2e/E2E-REPORT.md` |
| Bisect a kit regression | `git checkout <commit> -- crates/ui-kit`, test, then `git checkout HEAD -- crates/ui-kit` | always restore |

## 7. Readiness per part of the plan

| Part | Can an AI finish it alone? | Why |
|---|---|---|
| P-1 reference folder | **Yes** (done) | pure code, one NOT VERIFIED (2× display) |
| P-2 window pictures (D7) | Mostly | mechanism done; element crops need P-3/P-5; wide windows need a big display (B1) |
| P-3 openers | Mostly | one row blocked by a harness conflict (`s-set-01-theme`, B3) |
| P-4 sizes | Mostly | groups A/B/C settled by reading `$TS`; wide sizes unverifiable (B1) |
| P-5 hooks | Mostly | prompt hooks, fake update / clock / scroll, editor Print button and the scroll-border opener were built under P-5, F-3, F-4, F-13; only moving a pin onto the display (F-15) is open. `STATUS.md` P-5 still says "6 rows NOT STARTED": stale |
| K-1 … K-4, K-7 | **Yes** | self-contained, spec is exact CSS |
| K-5, K-6 | Partly | plan names tab strip, nav rows, toast overflow but gives no test ids / no spec |
| F-1 … F-14 | **Yes**, with 2 open points | behaviour tests are checkable; D10 and F-12 need an owner answer |
| F-15 | No, report only | needs a one-display Mac |
| S-01 … S-12 | Yes for the structure; **not for `ok`** | the last 1-2 % of boundary share depends on rasteriser, corners, state and decisions (B2, B3) |
| S-13 | No | owner must sign 143 sheets; the tool never signs |

## 8. Edits that would make the plan runnable without blocks

1. **§0 Preflight** (new): print display size, free disk (`df`), clean worktree, no other GUI run; stop with NOT VERIFIED for ids wider than the display.
2. **§P-6**: add D10-D17 from B3 with a recommended answer each, so the owner answers once.
3. **§0.2 Definition of done**: add the *tolerated difference* status (B2) with the evidence it needs; keep the thresholds.
4. **Every card's Verify**: replace `trace --card` by the per-test `cargo test` command; add the per-id capture and `parity --ids` commands (B5, B6).
5. **New card K-8 "Regression sweep"** to run after any kit/frame change: re-capture all states, diff the verdicts against the saved report, bisect on a red (B7).
6. **§0 Harness cheat sheet** with the measuring facts and the kittest pitfalls (B8), and the Python snippets for measuring old pictures.
7. **Correct the rows in §4**, and state "plan numbers are hints; the picture and `$TS` win".
8. **Record the known-red baseline** (the 18 older E2E failures, the flaky tests) so "no new red" is the card gate (B10, B11).
9. **Split `04`** into one file per card; keep `STATUS.md` as the only index (B9).
10. **Close the stale `STATUS.md` rows**: S-03 and S-04 still read "IN PROGRESS", P-5 still reads "6 rows NOT STARTED" although F-3, F-4 and F-13 built those hooks.

## 9. Limits of this review

- Based on one execution of the plan on one Mac (macOS, one 1080 × 1920 display), not on a second run from scratch.
- Read in full this turn: `README.md`, `05-method-and-not-verified.md`, `04` §0, P-1..P-6, K intro and K-1, S-01 and the S-10 tables, plus the
  skeletons of the other K/F/S cards. `01`, `02`, `03` were read at their headers and first rows only; their per-screen rows were
  used through the execution results, not re-audited.
- The split of the 52 failing ids by cause is taken from `REPORT.md` §S-13 (prose); only the first-difference kinds were counted by script.
- Windows, Linux, a 2× display and the owner's sign-off are NOT VERIFIED (commands in `REPORT.md` §S-13).
