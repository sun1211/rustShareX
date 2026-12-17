# Review: can an AI execute the UI parity plan without being blocked?

Plan reviewed: `docs/plan/v6/ui-parity/` (`README`, `01-missing`, `02-differences`, `03-measurements`, `04-implementation-plan`,
`05-method-and-not-verified`, `spec/design-kit-rules.md`, `driver/`). Compared with what one full execution of it produced
(`docs/plan/v6/ui-parity-fix/`: `STATUS.md`, `REPORT.md`, `logs/`). Companion file with the reusable prompts:
`docs/plan/v6/PROMPTS_ui_parity_fix_loop.md`.

**Contents:** Part 1 (§1-9) judges the UI parity plan. **Part 2 (§10-14)** is general: rules for an AI that writes a plan (PR-1 … PR-15),
four paste-ready prompts (generate, lint, refine, write rules), rules for the rules (RR-1 … RR-7), and how they were applied to
`PLAN_v6_improve_resource_consume.md` (Revision 4).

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


---

# Part 2 · Rules and prompts for an AI that writes rules or plans

Parts 1-9 above judge one plan. Part 2 turns what went wrong (and what held) into rules an AI must follow when it **generates a
plan or a rules block**, plus four paste-ready prompts. Every rule names the blocker it comes from (§3, B1-B13) and the evidence, so it can be
retired when the cause is gone. Applied once already: the resource plan `PLAN_v6_improve_resource_consume.md`, Revision 4 (§14).

## 10. Rules for writing a plan (PR-1 … PR-15)

A plan that follows these can be started by an AI with no human in the loop until a listed STOP. Each rule is testable: the
*check* column is what a reviewer (or the lint prompt, §12) runs.

| # | Rule | Check | From |
|---|---|---|---|
| PR-1 | **Preflight is step 0.** List every precondition as a command with its expected output: display size, free space **per volume** (say which volume), running apps that conflict, permissions, tools, a clean worktree. A red line is a STOP, not a note. Re-read it at the start of every session. | the plan has a step 0 whose lines are commands; run them today | B1, B10, B12 |
| PR-2 | **A gate must prove it can fail.** Every command the plan uses as a gate is run once on the real repo (output pasted in the plan) and once against a deliberate break. A gate that prints "0 checked" is not a gate. | each gate shows `N checked` with N > 0 and a failing control | B5 (`trace --card` checks 0 ids) |
| PR-3 | **All decisions up front, in one table.** Scan every step for "owner", "decide", "ask", "if X fails", "approve". Each becomes a row: id, question, recommended answer, the step it blocks, what happens if unanswered. A decision found later is added the same day with the next id. The AI asks all of them in one message before step 1. | count the decisions in the cards against the table; the difference must be 0 | B3 (D1-D9 listed; ≥ 9 more appeared) |
| PR-4 | **Acceptance must be reachable.** For each "done when" write the measure's resolution and noise (units, tolerance, number of runs), what happens within noise of the limit (more runs, then a verdict), and an exception path that needs the owner's **written** acceptance. The limit itself is never lowered to pass. | each acceptance line has a number, a tolerance and a run count | B2 (52 of 143 ids stuck at 84-89 % or by 1 px) |
| PR-5 | **Numbers are labelled hints.** Label each number measured / read in code / derived / estimate / not verified, with the command and the date. A step starts with its own "before". When the source (picture, code, spec) disagrees with a plan number, the source wins and the plan is corrected in the same commit. **A count quoted in prose must equal the list it summarises** (compute it). | recount every "N sites/rows/ids" against its list | B4 (12 wrong values in §4; "13" sites that are 12) |
| PR-6 | **One unit, one command.** Every step gives the exact command for a single unit (one id, one card), the output line that means pass, the test `file::function`, and why that test is red now. A full-suite command is never the only one. | run the unit command for the first step: it works and prints the pass line | B6, B8 |
| PR-7 | **Shared change, sweep after.** A step that touches shared code (kit widget, frame, allocator, build profile, i18n prefix) lists its consumers and ends with a run over all of them against a saved baseline; a consumer that got worse is a FAIL of the step. | steps that touch shared code name the sweep command | B7 (`hint_label`: 2 tests, 13 pictures) |
| PR-8 | **Record the known-red baseline.** Before step 1: every failing test with name, cause and "flaky or not". The gate is "no new red" unless a step exists to make it green and it can be done on this machine. A red that the step cannot explain is run alone 10 times before it is called new; flakes are listed, never retried by a wrapper, edited or ignored. | the plan has a red list with a date and a flake protocol | B10, B11 (18 older failures; 1-3 flaky tests per full run) |
| PR-9 | **Load only what a step needs.** One index (the board) and one section or file per card; the plan says which sections a new session reads (index, rules, STOP table, then the current row and its card) and how to resume (board + last handoff). If the plan passes ~100 KB, split it. | the resume paragraph exists; a row can be executed from index + its card alone | B9 (131 KB and 209 KB plans) |
| PR-10 | **Stale-proof the plan.** Record the base commit. Step 0 counts commits since, lists changed files the plan names, and checks cited lines against changed hunks (snippet, §11). Cite code by symbol and file; a line number is only a hint. | run the drift snippet on the day | v6 R4-3 (119 commits, 12 of 101 named paths changed) |
| PR-11 | **No contradicting rules.** When the plan's rules and the task's rules can differ (who edits files, sub-agents or direct, commits, tools), the plan names the choice and the question that picks it. The AI scans for conflicts before step 1 and asks. | list rule pairs that disagree; each has a precedence line | v6 D14 (rule 9 agents vs a direct run) |
| PR-12 | **Closed lists.** The steps only a person or special hardware can do are listed up front with their commands (`NOT VERIFIED (owner)`); everything else the AI runs itself. The STOP table is the only place the script may stop, and each STOP says what the AI has ready and what the owner answers. | every NOT VERIFIED and STOP appears in a table; none elsewhere | B13 |
| PR-13 | **Truthful, closed status.** A step has one state from a fixed list; the board changes in the same commit as the work; "complete" only when every item is DONE. A stale row is a defect of the plan. | compare the board with the log of the work | parity `STATUS.md` (S-03, S-04, P-5 stale) |
| PR-14 | **Dry-run one unit before approving the plan.** Execute the first step of the first card end to end (capture, measure, test red, fix, test green, commit) and fix the plan with what broke. | the plan has a "dry run" note with the corrections | every wrong value in §4 was found only by executing |
| PR-15 | **Evidence is output, and a tool is not an eye.** Acceptance lines ask for pasted real output. Where a tool only samples (boundaries, counts), the plan also asks for a look or a second measure. | acceptance lines name an output, not a claim | parity (`ok` rows that looked wrong) |

## 11. Snippet: the drift check of PR-10 (run in step 0, reusable)

```python
# usage: python3 -I drift.py <plan.md> <base-commit>     (run inside the repository)
import re, subprocess, sys
plan, base = open(sys.argv[1], encoding="utf-8").read(), sys.argv[2]
git = lambda *a: subprocess.run(["git", *a], capture_output=True, text=True).stdout
changed = set(git("diff", "--name-only", f"{base}..HEAD").split())
# repo-relative paths named in backticks, line suffix removed
paths = set(re.findall(r"`((?:apps|crates|features|libs|xtask|docs)/[A-Za-z0-9_./-]+\.[a-z]+)(?::[0-9–,-]+)?`", plan))
print("commits since base :", git("rev-list", "--count", f"{base}..HEAD").strip())
print("named paths changed:", len([p for p in paths if p in changed]), "of", len(paths))
# cited lines that sit inside a changed hunk (old side) were rewritten; the others only move
for path, line in sorted({(p, int(l)) for p, l in re.findall(r"`([A-Za-z0-9_./-]+\.rs):(\d+)", plan) if p in changed}):
    hunks = [(int(a), int(b or 1)) for a, b in re.findall(r"^@@ -(\d+)(?:,(\d+))? ", git("diff", "-U0", f"{base}..HEAD", "--", path), re.M)]
    print(f"{path}:{line}", "REWRITTEN" if any(s <= line < s + max(n, 1) for s, n in hunks) else "may have moved")
```

Gate-validity check (PR-2), by hand: run each gate command the plan names, read its checked count, then break the thing it guards and
run it again. Example found in this review: `cargo xtask trace --card V6-L7` → `trace (card, unit): 0 ids checked, 0 with gaps`, exit 0.

## 12. Prompts

All four assume the standing rules block of `PROMPTS_ui_parity_fix_loop.md` §0 is already in the session. They do not implement anything.

### 12.1 Generate a plan

```text
TASK: write the plan for <goal> in <path>. Do not implement anything.
INPUTS: the spec <files>; the repo at <commit>; the owner's rules (above).
FOLLOW the plan rules PR-1 … PR-15 of docs/plan/v6/PLAN_REVIEW_ui_parity_readiness.md §10. In this order, write:
 1. Header: goal, base commit, date, how to load this plan (PR-9, PR-10), evidence labels (PR-5).
 2. Step 0 preflight (PR-1): commands + expected output + STOP. Run them now and paste today's output.
 3. Decisions table (PR-3): scan your own draft for every "owner / decide / ask / if it fails" and list them with a recommendation.
 4. Baseline and known-red list (PR-8): run the checks now; list failing tests with cause and flaky/not.
 5. Gates (PR-2, PR-4): each with tool, hard limit, goal, noise, runs, and the output of one real run plus one deliberate break.
 6. Cards, each with: Task · Evidence · Spec (from the source of truth, with its file) · Test first (file::function, red reason) ·
    one-unit command and its pass line (PR-6) · Accept (numbers + tolerance) · shared-code sweep (PR-7) · Risk.
 7. Script/board: one row per step in execution order, one state per row (PR-13), STOP table, closed NOT VERIFIED list (PR-12).
 8. Resume protocol (PR-9).
THEN: run the lint prompt (12.2) on your own file and fix every FAIL. THEN dry-run the first step on one unit (PR-14) and correct the plan.
OUTPUT: the file, plus a table "rule → PASS/FAIL/NOT VERIFIED → evidence", plus the one message that asks the owner every open decision at once.
```

### 12.2 Lint a plan before anyone runs it (the reviewer prompt)

```text
TASK: decide whether <plan path> can be executed by an AI with no human until a listed STOP. Change nothing.
For each rule PR-1 … PR-15 (PLAN_REVIEW_ui_parity_readiness.md §10) run its check and report: PASS / FAIL / NOT VERIFIED, the command, the
verbatim output, and one line on why that output supports the verdict. In particular:
 - PR-1/PR-10: run the plan's preflight lines and the drift snippet (§11) today.
 - PR-2: run every gate command once and read its checked count; run one with a deliberate break (restore it; show `diff -q` silent).
 - PR-3: count decisions in the cards vs the table. PR-5: recount every N quoted in prose against its list.
 - PR-6: run the one-unit command of the first card. PR-8: run the baseline checks and compare with the plan's red list.
 - PR-11: list pairs of rules that disagree (plan vs task rules) and say which wins.
OUTPUT: (1) verdict in 5 lines, leading with what will stop the next AI; (2) the table rule × verdict × evidence; (3) blockers grouped by who
unblocks them (plan edit / owner decision / environment); (4) the exact edits that would remove each blocker; (5) what you did not check.
```

### 12.3 Refine a plan after a review (what was done to the v6 resource plan)

```text
TASK: apply the review <review path> to <plan path>. Refine, do not rewrite.
 1. Back up the plan outside the repo. Write the edits as a script of (anchor, replacement, expected count); abort if any count differs.
 2. Facts first: correct every number, count, path or command the review or today's checks show to be wrong; cite the evidence in an appendix.
 3. Contract additions (new rules, thresholds, tolerances) are allowed only as marked "Revision N", each with its reason and cost, and one
    owner decision to confirm them. Never edit a card's Spec, Test first or Accept lines without evidence from a run.
 4. Add what the review found missing: preflight lines, drift check, gate-validity line, decisions, flake rule, resume rule.
 5. Keep what already works; list it in the appendix so a later reader can see it was reviewed.
 6. Check: no stale copy of a corrected number remains (grep), tables keep their column counts, repo doc checkers pass, `git diff` removed lines are
    exactly the intended ones.
OUTPUT: the changed file, the appendix (facts / additions / kept / not verified), and the list of owner decisions that are now open.
```

### 12.4 Write a rules block (the standing rules for a task)

```text
TASK: write the rules block for <task> so an AI can follow it without asking. Max 25 rules.
Each rule has: id · trigger (when it applies) · check (the command or observable that shows it was followed) · failure action (what the AI does
if the check fails: stop, record BLOCKED, ask) · the incident or reason it exists. Refuse a rule that has no check.
 - Ban vague words ("appropriate", "if possible", "as needed", "clean"); replace each by a number, a command or a list.
 - Put precedence first: which source wins (spec > tests > code, old picture > plan number), and which rule wins when two disagree.
 - Say who edits files (direct, or TEST/IMPL/VERIFY agents) and who may stop the script (the STOP table only).
 - Say what "done" means as an output the AI can paste, and what it may never do to reach it (edit a test, lower a threshold, update a baseline).
 - End with: before the final answer re-read the task list and mark each item DONE, BLOCKED or NOT STARTED; never say "complete" unless all are DONE.
Then scan your own rules for pairs that contradict, list them, and ask the owner which wins.
OUTPUT: the rules block, the contradiction list, the questions for the owner.
```

## 13. Rules for the rules themselves (RR-1 … RR-7)

| # | Rule | Why |
|---|---|---|
| RR-1 | A rule has a trigger, a check and a failure action. A rule that cannot be checked is advice; keep it out of the block. | "Never say complete" held only because the board and the final re-read could be checked |
| RR-2 | Every rule cites the incident it came from and can be deleted when the cause is gone. | rules that outlive their cause (the 17-failure list, a display width) block runs |
| RR-3 | Rules carry numbers, commands or lists; no "appropriate", "if possible", "clean". | tolerance ±5 MB hid a harness fault behind a 40 MB gate |
| RR-4 | Precedence is written once: source of truth first, then tests, then code; a plan number never beats a measurement. | 12 plan values lost to the old picture or source (§4) |
| RR-5 | When two rule sources can disagree, the block says which wins and which question picks the mode. | agents-only role rule vs a direct run (D14) |
| RR-6 | What the AI may never do is a short closed list (edit a test or expected value to pass, lower a threshold, update a baseline unasked, toggle OS state against the real system, publish pictures of the real screen). | these were the only ways to turn a red green without fixing it |
| RR-7 | The stop list is closed. Anything not on it is recorded as BLOCKED with the command and its output and the script goes on. | the plan with a STOP table had no mid-run stalls it did not list |

## 14. Applied to the resource plan (Revision 4 of `PLAN_v6_improve_resource_consume.md`)

This review's rules were run against `PLAN_v6_improve_resource_consume.md` (1,588 lines, 209,552 bytes before; now with Appendix E) with
the lint of §12.2 and the edit procedure of §12.3. Result by rule (all evidence is in its Appendix E):

| Rule | Finding in the resource plan | Action |
|---|---|---|
| PR-1 | has a preflight (PF-1 … PF-16, STOP-0); re-run read-only today: PF-4 holds (2560×1440 + 1080×1920), system volume 122 GiB free, **repo volume 4.2 GiB free (96 %)**, no ShareX running | PF-5 reading clarified; today's values recorded; PF-4/5/13 re-read each session (rule 6) |
| PR-2 | `cargo xtask trace --card V6-L7` → `0 ids checked`, exit 0; used as a gate in §4 rule 7 and §12.1 (d) | EC12, PF-18, B-24; the gate is the card's `cargo test` line |
| PR-3 | D1-D11 listed, STOP table, closed owner list: good. Missing: the 9 MB emoji table's effect on T4a; agents vs direct mode | D12-D14 and one batch of questions (§0.6) |
| PR-4 | numeric hard gates, EC7 (nothing edited to pass); noise only by "median of 3" while first-run footprint spreads 47-61 MB | borderline rule (ten runs near a limit); the limit does not move |
| PR-5 | labels [M][C][D][E][NV] present; one slip: "13 `catch_unwind` sites" where its own list has 12 (grep agrees) | corrected in F13, Z2 (d), R9, D3; C-6 keeps its history with a note |
| PR-6, PR-8 | every §12.2 row has a real-run proof; P0 re-measures the red list, but it quotes 17 failures and the last run had 21 (18 + 3 flakes) | B-26: the counts are history; P0.1 re-measures |
| PR-7 | hot-file order (§7.2) exists; no cross-target check before X1 | EC11 |
| PR-8 flakes | only one control test has a flake rule (P0.6) | §12.1 rule 5 |
| PR-9 | §12 is the index; the file is 210 KB | §12.1 rule 6 (resume: read §0.4, §12.1, §12.3, §13 and only the current row and card) |
| PR-10 | base `e77f4460` is 119 commits old; 12 of 101 named paths changed; 10 cited lines are in 5 changed files; none inside a changed hunk (snippet of §11 on the Revision 3 text) | PF-17, B-23, R4-3; read by symbol |
| PR-11 | §4 rule 9 (TEST/IMPL/VERIFY agents, orchestrator edits no file) vs the direct mode used for the UI parity work | D14: the owner picks per run |
| PR-12 | §13.3 closed NOT VERIFIED list, STOP table | kept |
| PR-13 | board `todo` rows, one commit with the handoff | kept |
| PR-14 | the plan itself was dry-run in places (Appendix C, C-11 … C-16 came from real runs) | kept |

Also found by applying the rules and not predicted by the parity review: the **9 MB emoji table** (`features/domain/editor/data/emoji-noto.tsv`, `include_str!`) made
T4a's "43.7 MB today" stale; the harness check **±5 MB** against a 40 MB gate (tightened to ±1 MB, the state is flat from +30 s); and the base commit's
**control-bridge growth** (seven new methods) that card B5 does not name.

**What stays open for the owner** (all asked in one message by `PLAN_v6…` §0.6): D10, D11 (id list re-derived at P0.1), D12 (confirm the
Revision 4 rules), D13 (emoji table and the T4a gate), D14 (agents or direct).

**Not verified in this part:** a release build of today's tree (size, footprint, start-up are still the 2026-12-15 numbers); PF-3 and PF-6 … PF-12, PF-14 were
not re-run (they need a build or the app); that the emoji table is linked into the release binary is read from the `include_str!` declaration only; the
parity plan (`docs/plan/v6/ui-parity/`) itself was not edited: §8 lists its edits, they are still proposals.
