# Reusable prompts: close the gap between the Electron app and the Rust app

How the UI parity work of `docs/plan/v6/ui-parity/` was done, as prompts you can paste again for the next screen, card or
whole stage. It is the loop that worked in `docs/plan/v6/ui-parity-fix/` (reports, logs, evidence), written down once so a new
session does not have to rediscover it.

**The loop, per screen or card:** A check → B diagnose → C tests first (red) → D implement → E verify (green, real app,
parity, break-it) → F regression sweep (only if a shared widget changed) → G report and commit. After the last card: H close-out.

**Where things are:** old pictures `docs/old_screenshot/<id>.<theme>.png` (never edit); old source
`git show 6f1119d1:<path>` (`$TS`; UI under `packages/ui-dom/src/...`; texts are `defaultValue`s in the TSX); old CSS extracted
from the same commit (`kit-css.ts`, `styles.ts`); Rust pictures `target/parity/rust/<id>.<theme>.png`; measurement
`target/parity/report.json`; side-by-side `python3 docs/plan/v6/ui-parity-fix/driver/compose.py <ids…>` →
`docs/plan/v6/ui-parity-fix/evidence/<id>.<theme>.jpg`.

---

## 0. The standing rules (paste this block first, every session)

```text
Work on /Users/<me>/…/shareX_Rust, branch rust_migrate. Read docs/convention.md, docs/architect.md and CLAUDE.md first.

RULES (they outrank anything else I say later in this session)
- The SPEC is the source of truth. It outranks the tests, and the tests outrank the code.
- Define behaviour and the interface before writing code. Change only what the task needs; smaller is better.
- Reuse existing code before writing new code. No new dependencies, layers or abstractions unless the spec requires them.
- No speculative features, no "future-proofing", no unrelated cleanup, do not touch unrelated code.
- Tests prove BEHAVIOUR, not lines of code. Test behaviour comes from the spec, never from the code.
- Never change a test, an expected value or a parity threshold to make something pass. Never edit docs/old_screenshot/.
  Never update a Rust-vs-Rust baseline to pass. Never mock the thing under test.
- Evidence is the real output of a real command, never your own claim. For each conclusion quote the output and say why it
  supports the conclusion. "cargo xtask is green" does not mean a screen is done: the real running app decides.
- When unsure, ask. Never invent behaviour. If a task is blocked or fails twice, write "BLOCKED: <reason>" and go on to the next.
- Do every listed task in the order given; never skip, merge or silently drop one.
- Before the final answer re-read the task list and mark each item DONE, BLOCKED or NOT STARTED. Never say "complete" while
  one is not DONE.
- Do it yourself, directly (no sub-agents) unless I say otherwise.
- Project rules: comment every step you write (guards, loops, matches, argv, formulas); no decisions inline in egui drawing code
  (an `if` arm or a `match` arm is one `render_*` call; `cargo xtask ui-rule`); OS access only through crates/platform;
  no feature crate imports another feature crate; non-UI logic stays below the UI layer.
- Safety: never toggle OS integrations against the real OS (use SHAREX_E2E_FAKE_INTEGRATION=1 or an own HOME); never commit a
  picture of my real screen (window captures of fixture screens only); stop only the processes you started; never run `git stash`;
  take a backup and `diff -q` it after every break-it experiment.
- Commits: one Conventional Commit per finished card/fix, `Refs: <card>`, no Co-Authored-By / AI trailer (CLAUDE.md rule 8).
- Answer style: lead with what can go wrong and what to do about it; short; no long background.
```

---

## A. Check: measure where the Rust app differs

```text
TASK: measure the Rust screen(s) <ids> against the old pictures. Change nothing.
1. Capture (real app, one at a time, never two GUI runs together):
   cargo test --profile e2e -p sharex-desktop --features e2e --test layout_parity -- <s_xxx_01> <s_xxx_02> --test-threads=1
   (a state without an opener: write the opener in apps/desktop/tests/e2e/layout_parity.rs + set "capture": true in
   apps/desktop/tests/e2e/layout_parity/states.json, then capture.)
2. Measure:  cargo xtask parity --ids <id1>,<id2>
   read target/parity/report.json  entries[].rust.verdict.{size_ok, layout_ok, rows, rows_mean_offset, differences}
3. Compose and LOOK at the picture (the tool compares block boundaries only; it does not see icons, colours, weight, text):
   python3 docs/plan/v6/ui-parity-fix/driver/compose.py <ids>   then open evidence/<id>.light.jpg and .dark.jpg
4. Report per id and theme: size ok / layout ok / the first differences, and the differences you see by eye that the tool
   does not report. Say which differences are STATE (different fixture, masked digits, other build) and which are LOOK.
Done when: a table of id × theme × verdict with the cause of each difference. No code changed.
```

Reading the verdict: `size ok, layout ok` is the goal in both themes. Old pictures mask digits as `0`; a different count or
version is a state difference, not a bug. Thresholds (90 % boundary length, 6 px) are never lowered.

---

## B. Diagnose: turn each difference into a number from the old picture and the old source

```text
TASK: for each difference of <id>, find its cause and write the exact target. Change nothing yet.
1. Read the old source:  git show 6f1119d1:<tsx path>  (structure, ids, default texts, which kit primitive, which classes)
   and the CSS of the classes it uses (padding, gap, line-height, font weight). Old texts win over the Rust catalogue (decision D2).
2. Measure the OLD picture, not by eye: row bands (ink rows), bounding boxes of known colours (accent fill, borders), and the
   run-lengths of a pixel column/row (see "Measuring snippets"). Write each number with its source: "pills 22 high, 8 apart".
3. Read the current Rust drawing code and the kit widgets it can reuse (crates/ui-kit/src/widgets/*).
4. List per difference: old value (with how you measured it), Rust value, the smallest change that closes it, and whether
   it is a kit change (affects other screens) or local.
5. Anything the old picture does not show is NOT VERIFIED: say so, do not invent it.
Done when: a list "difference → target number → place in the code → kit or local".
```

---

## C. Tests first: write the test that fails

```text
TASK: write the test(s) for <id> BEFORE changing the screen. Run them and keep the failing output.
- Source of expectations: the old picture numbers (task B) and the old behaviour, never the current Rust output.
- Name them `UI-S-<stage>-<nn>` and tag `/// Covers: [UI-S-<stage>-<nn>][<screen id>]`. Put layout tests next to the screen's tests
  (kittest harness) and kit tests in crates/ui-kit/tests/kit_parity.rs.
- Assert positions and sizes against the old picture within 2 px (text-field nodes: see pitfalls), the order of the rows, the
  variant of the buttons (accent/danger by painted ink colour), the exact old texts, and any behaviour (click → action).
- Run each test against the OLD code first and paste the failing line. A test that is green before the change proves nothing:
  say so explicitly and keep it only as a guard.
Command:  cargo test -p <crate> --features ui --test <file> <test_name>
Done when: every new test is red for the stated reason.
```

---

## D. Implement: change the screen until the tests are green

```text
TASK: make the red tests green with the smallest change.
- Prefer kit widgets (tool_frame, tool_row, card_action, dialog_window, segmented_choice, badge*, flush/inset list boxes,
  text_area_short …). Add a kit widget only when a listed screen cannot be built without it, with its own kit test written first.
- Follow the house rules: a comment for every step; no inline decisions in drawing code (`cargo xtask ui-rule`); wildcard `_`
  arms on enums are forbidden by clippy; `ui.scope_id()` not `ui.id()`.
- Keep ids and accessibility labels that tests, e2e and the control channel use; add new ids with the `s-…` pattern.
- New texts go in the crate's i18n/en.ftl (old wording first). Then `cargo xtask i18n-import` regenerates the other languages
  for every crate: copy the `*.ftl` of the crates you touched aside, `git checkout -- '*.ftl'`, delete the files the importer
  created that were not tracked, copy yours back, so the commit holds only your crates' catalogues. `cargo xtask i18n` must be green.
- After each edit: cargo fmt; cargo xtask comments; cargo xtask ui-rule; cargo clippy -p <crate> --features ui --all-targets -- -D warnings.
Done when: the new tests and all existing tests of the crate are green and the gates above are clean.
```

When an existing test fails because of the change: decide which side is wrong against the SPEC (old source/picture). If the test
encoded a Rust-only choice (window size, wording) change it to the spec value, and **list it in the report as "test changed to
match the spec"** so the owner can veto. If the test is right, fix the code.

---

## E. Verify again, with evidence

```text
TASK: prove <id> is fixed. Run, show real output, give a verdict PASS / FAIL / NOT VERIFIED per criterion.
1. Unit/UI tests:   cargo test -p <crate> --features ui     (counts: passed / failed)
2. Real app picture, both themes:  layout_parity -- <state>  →  cargo xtask parity --ids <id>  →  compose.py <id>  →  look.
   Read rows_mean_offset / rows_worst_offset and `differences`; then measure the Rust picture the same way as the old one
   (ink bands, bounding boxes) and compare numbers.
3. The real-app e2e suites of the window:  cargo test --profile e2e -p sharex-desktop --features e2e --test <suite>
4. Edge cases: empty, invalid, boundary, failure path (the states of the screen that the old picture does not show are
   NOT VERIFIED unless you drove them).
5. BREAK-IT, at least one per behaviour: change ONE thing in the product code that should break the behaviour (backup the file
   in the scratchpad first), run the named test, it must go RED, restore, `diff -q backup file` must print nothing.
   If the test stays green, the test is too weak: strengthen it (e.g. pin the missing position), repeat.
6. Update apps/desktop/tests/e2e/E2E-REPORT.md for the e2e cases you re-ran (date, pass/fail).
Never report "done" from step 1 alone. A parity row that turns `ok` can still be wrong: look at the picture.
```

If `size_ok` is false because the machine cannot give the size (this Mac: 1080 × 1920 display), the row is NOT VERIFIED here with the
command to run on a 2560 × 1440 display; do not shrink the old size.

If a difference is a 1 px antialias/threshold effect after two attempts, restore the measured values, record it with the
ink-band numbers of both pictures, and move on (rule: two tries, then record).

---

## F. Regression sweep after a SHARED change (kit widget, tool_frame, hint_label, i18n prefix)

```text
TASK: a shared widget changed. Prove nothing else got worse.
1. Save the last report:  cp target/parity/report.json <scratchpad>/report-before.json
2. cargo test -p sx-ui-kit ; every feature crate that draws with the widget (tools-*, settings, workflows, shell, history …):
   cargo test -p <crate> --features ui
3. Capture ALL states again:  cargo test --profile e2e -p sharex-desktop --features e2e --test layout_parity -- --test-threads=1
   cargo xtask parity
4. Diff the verdict of every (id, theme) against report-before.json; list every ok → not ok. Zero is the goal.
5. If a test or picture got worse, bisect the kit only:  git checkout <commit> -- crates/ui-kit ; run the one test ;
   repeat on the commits between green and red ; then ALWAYS  git checkout HEAD -- crates/ui-kit  and check `git status`.
   Confirm the cause by undoing only the suspected lines, then fix the cause (not the test).
```

Lesson from this work: a kit change made for one stage (the `hint_label` lift, S-10) silently broke two layout tests and 13 pictures
of another stage (S-04) that were not re-run. Tests of crates you did not touch are part of the check.

---

## G. Report and commit

```text
TASK: report <card> and commit it.
- docs/plan/v6/ui-parity-fix/REPORT.md section: Result (DONE / NOT DONE / BLOCKED, never "complete" unless all criteria met);
  a table id → verdict → why not ok; what changed per screen; kit changes that affect other screens; TESTS CHANGED TO MATCH THE SPEC
  (numbered, owner may veto); open items for the owner; tests that failed first (quote the failing line); break-it table
  (broken on purpose → test that went red); real-app runs with counts; NOT VERIFIED with the exact command.
- STATUS.md: one row per plan item: DONE / BLOCKED: reason / NOT STARTED / PARTIAL (what is and is not done).
- logs/<card>-*.txt: the real command output (parity table, break-it, crate counts). evidence/: composed pictures.
- Commit (one per card or fix), message: `feat(<crate>): draw <window> as the old one` or `fix(...)`, body says what and why,
  `Refs: UI-S-<stage>`. Separate commits for separate tasks (a regression fix is its own commit). No trailer.
- Then `git status --short` must be empty (also untracked: evidence, logs).
```

---

## H. Close-out (the whole stretch)

```text
TASK: sign-off run. Clean worktree at a named commit, an unlocked screen, no other windows, one GUI run at a time.
1. cargo xtask e2e                      (all suites, ~70 min; run in the background, wait on its "exit:" line)
2. cargo xtask parity ; cargo xtask parity inventory     (regenerates docs/plan/v3/07-layout-audit.md)
3. every id, both themes: size ok + layout ok? List each id that is not, with the first difference and the reason.
4. the parts of `cargo xtask ci` ONE BY ONE with their exit codes (ci stops at its first failing step):
   cargo fmt --all -- --check ; cargo clippy --workspace --all-targets -- -D warnings ;
   cargo xtask {orig-check,layers,boundaries,contracts,duplicates,comments,ui-rule,settings-readers,i18n,deny} ;
   cargo xtask trace --check-ports ; trace --enforce ; status --check ; fixtures --check ; fixtures --check-oracle ;
   cargo test --workspace --no-fail-fast
5. Every failure: re-run alone and stress-run (alone and with its file, 20–50 times). A test that fails once and passes
   50 times is a flaky test: report it, do not change it. A failure that repeats is a bug: find the cause.
6. The owner signs the side-by-side sheet (target/parity/sheet.html). The tool never signs.
7. Final report: per-task table (PASS / FAIL / NOT VERIFIED), failures and fixes, full-suite counts, NOT VERIFIED with commands,
   open owner decisions, and the original task list re-read with DONE / BLOCKED / NOT STARTED.
```

---

## Measuring snippets (Python, Pillow; run with the repo's scratchpad, not inside an untrusted folder)

```python
from PIL import Image
im = Image.open('docs/old_screenshot/<id>.light.png').convert('RGB'); W, H = im.size

def runs(vals, off=0):                      # run-lengths of equal values along a column or row
    out, prev, start = [], None, 0
    for i, v in enumerate(vals):
        if v != prev:
            if prev is not None: out.append((start + off, i - 1 + off, prev))
            start, prev = i, v
    out.append((start + off, len(vals) - 1 + off, prev)); return out

# card borders, bands and rows down one column:
for a, b, c in runs(['%02x%02x%02x' % im.getpixel((300, y)) for y in range(H)]): print(a, b, c)

def bbox(x0, y0, x1, y1, pred):             # bounding box of the pixels that satisfy `pred`
    xs, ys = [], []
    for y in range(y0, y1):
        for x in range(x0, x1):
            if pred(im.getpixel((x, y))): xs.append(x); ys.append(y)
    return (min(xs), min(ys), max(xs), max(ys)) if xs else None

accent = lambda p: p[2] > 230 and p[0] < 40 and p[1] > 140      # accent fill (buttons, checked boxes)
dark   = lambda p: sum(p) < 450                                   # text ink on a light theme
```

Typical findings from these: padding and gaps (`.card` 16/12, `.dlg-body` 12/20/16 gap 14, `.dlg-head` 18/20/6, `.footer` 1 + 12 + 34 + 12),
`.list` padding 4 or 0 (inline style can override), a `<dl>` has 13 px of margin above and below, `<p>` margins may be reset,
row pitch = line + gap, button heights 28 (small) / 34, pills 22 high.

---

## Pitfalls learned (check these before blaming the design)

| Symptom | Cause and remedy |
|---|---|
| kittest positions are 8 px off | `build_ui_state` keeps an 8 px margin: set the harness size to window + 16 and add 8 to old coordinates |
| a text field's or select's node rect is 9 px narrower | the node is the inner edit; compare buttons, or add the inset (≈ 9 px sides, 1–3 px top/bottom), or measure the painted frame |
| a centred label seems to start at the middle | `Shape::Text.pos` is the anchor of centred text: use `galley.rect.translate(pos.to_vec2())` |
| a node has no rect (`Every egui node should have a rect`) | nodes made by `annotate` alone have none: add `response.widget_info(...)`, or measure the painted shape |
| a progress bar has no node bounds | find its painted track (a rect 6 high) in `output().shapes` |
| `ui.horizontal` rows are 34 high | the row is at least `interact_size.y`: set `ui.spacing_mut().interact_size.y = <row height>` in a scope |
| a `ui.vertical` column in a horizontal row sits at the top | egui cannot centre it: `set_min_height(row)` and `add_space((row - column) / 2)` |
| `allocate_ui_with_layout(vec2(w, h))` shrinks to its content | `ui.set_min_width(w)` inside |
| a table cell wraps | old `td { white-space: nowrap }`: `Label::extend()` |
| moving the cursor to nudge a glyph changes spacing round it | paint the galley at an offset inside its own rect; never `add_space(-n)` around a widget |
| a body scroll bar appears from nowhere | content 1–6 px taller than the room (a trailing gap after the last item); remove the overflow, do not hide the bar |
| `$VAR` with several words is one argument in zsh | use `${=VAR}` or `bash -c` (a test filter or id list silently matched nothing) |
| `python edit()` helper aborts on a missing `old` | `cargo fmt` reformats multi-line code: read the formatted text first |
| a break-it stayed green | the test did not pin that value: add the assertion from the old picture, repeat |
| `cargo test --workspace` stops at the first red binary | use `--no-fail-fast` for counts |
| link error "No space left" | build output: remove only `target/debug/incremental` (regenerates), check `df` |
| an old window shows a horizontal bar or a shadow the new one lacks | check the old CSS first (a fixed 680 px body in a 560 px card is an artefact): record as an owner decision, do not copy blindly |
| 1 px differences the tool flags (rows joined/split) | measure ink bands of both pictures; if equal within 1 px record it, after two tries stop |
| wide windows (1300, 2560) cannot reach their size on a 1080-wide display | NOT VERIFIED here; give the command for a big display |
| full e2e needs the display for 70 min | run it alone in the background, watch for the `exit:` line, do not start another GUI command |
| `cargo xtask e2e` rewrites `E2E-REPORT.md` | flaky rows that pass alone are corrected by hand and labelled in the report |

---

## Short prompt versions (when the context already holds the rules)

**Check:** "Measure `<ids>` in both themes (capture, `cargo xtask parity`, compose, look). Table of verdicts with the cause of every
difference, state vs look. Change nothing."

**Diagnose:** "For each difference of `<id>` read the old TSX and CSS and measure the old picture's pixels. Give old value, Rust
value, smallest change, kit or local. Mark what the picture does not show NOT VERIFIED."

**Tests first:** "Write the tests for `<id>` from the old picture's numbers and show them failing on the current code."

**Implement:** "Make those tests green with the smallest change, kit widgets first, house rules and gates clean."

**Verify:** "Show real output: crate tests, real-app picture in both themes and its numbers, the window's e2e suites, edge cases,
and one break-it per behaviour (red, restore, `diff -q`). Verdict PASS / FAIL / NOT VERIFIED per criterion."

**Regression:** "A shared widget changed. Re-capture all states, diff every verdict against the saved report, bisect the kit for any
ok → not ok, fix the cause."

**Report and commit:** "Write the report section and the status row, save the logs, compose the evidence, commit per card with
`Refs:`, leave `git status` empty."
