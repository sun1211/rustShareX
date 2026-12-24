# UI parity: how we compare the old app with the Rust app, and close the gaps

"Old app" = the Electron app (`$TS`, commit `6f1119d1`). Records: `docs/plan/v6/ui-parity/` (the report and plan),
`docs/plan/v6/ui-parity-fix/` (fix reports, logs, evidence), `docs/plan/v6/PROMPTS_ui_parity_fix_loop.md` (reusable prompts).
Numbers below are from those records (2026-12-15/16); they were **not** re-measured for this note.

## 1. Sources of truth

| Question | Source |
|---|---|
| What must a screen look like? | `docs/old_screenshot/<id>.<theme>.png`: 143 screens × dark/light = 286 pictures. Never edited |
| Sizes, spacing, texts, behaviour | old source: `git show 6f1119d1:<path>` (TSX, CSS, `defaultValue` texts) |
| Design rules | `docs/design/v2/sharex-design.html` |
| Not a source | `docs/screenshot/` (stale captures), Rust-vs-Rust baselines, the current Rust output |

132 of the 286 old pictures differ from the baselines pinned in git; the folder wins. Digits in them are masked as `0`.

## 2. How old and new are compared

**Step 1: put the Rust app in the same state.** Each screen has an opener in `apps/desktop/tests/e2e/layout_parity.rs`
(listed in `layout_parity/states.json`) that drives the real app over the control channel with fixture data and fake
platform switches (`SHAREX_E2E_FAKE_*`).

**Step 2: photograph one window.** `app.windowshot` takes the app's own window from the macOS window server, so other
windows and the wallpaper cannot get in. Dialog cards are cropped to the card. The capture scale is written beside the
picture, never guessed. Output: `target/parity/rust/<id>.<theme>.png`.

```sh
cargo xtask e2e --suite layout_parity      # capture all states (about 10 min)
cargo xtask parity [--ids s-com-01,...]    # measure: target/parity/report.json and sheet.html
```

**Step 3: measure by tool** (`xtask/src/parity.rs`):

| Check | Passes when |
|---|---|
| Size | within 2 px |
| Long colour boundaries (cards, bands, borders) | match within 4 px, recall and precision ≥ 90 % |
| Content rows | within 6 px, no unpaired row |

Verdicts: `layout ok`, `close`, `differs`, `size differs`, `not captured`.

**Step 4: look.** The tool does not see icons, colours, font weight or wording. Compose old (left) and new (right) and
read the pair in both themes:

```sh
python3 docs/plan/v6/ui-parity-fix/driver/compose.py <ids>   # evidence/<id>.<theme>.jpg
```

**Step 5: separate state from look.** A different fixture, count, path or version is a *state* difference, not a bug.
Fix the opener, not the screen.

**Step 6: measure pixels when the number matters.** With Pillow: run-lengths down a column (rows, gaps, borders) and the
bounding box of a known colour (accent fill, text ink), on both pictures.

**Severity used to plan:** S0 layout same · S1 styling · S2 controls differ · S3 different layout · S4 missing.

## 3. How a gap is fixed (one screen or card at a time)

| Step | What | Done when |
|---|---|---|
| A Check | capture, measure, compose, look | table: screen × theme × verdict × cause; no code changed |
| B Diagnose | turn each difference into a number from the old picture and old source; kit or local change | list: difference → target → place |
| C Test first | UI test from those numbers (kittest): positions within 2 px, order, exact texts, click → action | red, failing line kept |
| D Implement | smallest change, shared `crates/ui-kit` widget first | tests green; `comments`, `ui-rule`, clippy clean |
| E Verify | real app picture in both themes, the window's e2e suites, edge cases, **break-it** (break the code, the test must go red, restore) | PASS / FAIL / NOT VERIFIED per criterion |
| F Regression | after a shared widget changes: re-capture **all** states and compare verdicts with the saved report | no screen went from ok to not ok |
| G Report, commit | report section, status row, logs, evidence; one commit per card | |

Close-out: full e2e, full parity, all gates, then the owner signs the side-by-side sheet. The tool never signs.

Behaviour is checked separately from looks: an e2e or unit test per missing or wrong function (for example a button that
did nothing). A green layout row never proves behaviour.

## 4. What was done and what it reached

| Stage | Content |
|---|---|
| Report (2026-12-15) | ran the Rust app, compared all 143 screens: tool `ok` 3 dark / 4 light; by eye 10 close, 35 style, 63 structure, 29 rebuild, 6 missing |
| P-1 … P-5 | fixed the measuring itself first: right reference folder and scale, window pictures, same state, window sizes, hooks to reach states |
| K-1 … K-7 | shared widgets: dialog frame, buttons, fields, cards, lists, type and scroll bars, emoji |
| F-1 … F-14 | missing behaviour: select dialog, error window, print button, flyout rows, import report, editor start screen, ... |
| S-01 … S-12 | screen groups rebuilt against the pictures |
| S-13 | **90 of 143 screens `ok` in both themes**, 52 layout differs, 1 no picture, 0 wrong size. **Not signed by the owner** |

Item-by-item status: `docs/plan/v6/ui-parity-fix/STATUS.md` (many groups are PARTIAL or NOT DONE, some BLOCKED on an owner
decision: tool glyphs, history thumbnails, pin placement).

## 5. Traps (each one happened)

- A screen-crop capture returned the wallpaper or another app's window. Capture by window.
- A Rust-vs-Rust visual test proves "unchanged", not "same as the old app".
- The tool read the wrong reference pictures and guessed a 2× scale on a 1× Mac: check the instrument first.
- Same window, different state: a pixel match of the wrong state means nothing.
- A change to a shared widget silently broke 13 pictures of a stage that was not re-run.
- On a 1080-wide display, wide windows cannot reach their size: mark NOT VERIFIED, do not shrink the old size.
- A 1 px anti-alias difference after two attempts: record the numbers and move on. Never lower a threshold.

## 6. Current limits (read before the next round)

- The app now runs on its own frame loop (`eframe` removed, 2026-12-24). **Parity has not been re-measured since**; e2e
  suites passing does not show it. Re-run section 2 on the new build before trusting the 90 / 143 figure.
- Light theme was mostly judged by the tool, not by eye.
- Windows and Linux looks: never compared.
- Next step for a new round: capture all, `cargo xtask parity`, diff against the S-13 report, then work the list of
  screens that are not `ok` with the loop in section 3.
