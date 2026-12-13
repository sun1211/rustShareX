# v4 · 02 · Review of the E2E tests and the layout check against Electron

Reviewed on `rust_migrate` @ `e03ed7dc`, macOS, 2026-12-13, against `$TS` = `6f1119d1` (`apps/desktop/e2e`, 182 files,
286 visual baselines). Question: are the Rust E2E tests and the layout check correct, and do they cover every function,
action, icon and layout of the Electron app? Fix these checks before trusting any "pass".

## 0. Answer

**No.** The ported cases that exist follow `$TS` correctly, but the checks miss whole kinds of defect:

1. **Rendering is never compared with Electron.** No E2E test draws a Line, Arrow, Freehand, Step, Blur, Pixelate,
   Highlight, Magnify or Spotlight. The tests that draw check the annotation list or count pure-colour pixels in the saved
   file. The only annotation golden is a picture the Rust code drew itself. A badly drawn line passes every check (E-1…E-3).
2. **Icons, colours and text are checked by nothing.** The layout tool compares only edges and row positions, by design.
   The visual tests compare Rust with 21 Rust pictures, not with the 286 Electron ones (E-4, E-7, L-2).
3. **About 40–50 % of the Electron E2E cases have no Rust test**, and the reports hide part of that: 27 Rust suites with
   0 tests count as "ported", and missing cases of a partly ported file are not listed (E-5).
4. **The coverage numbers say more than the tests prove.** A test that only checks empty option bars is tagged with 16
   feature ids, so `trace` counts the Line tool as covered (E-6).
5. **The layout check cannot fail a build.** The capture suite has no assertion, `cargo xtask parity` is not in
   `cargo xtask ci`, and only 66 of 143 states are captured (L-1, L-3).

## 1. Are the ported tests correct?

Spot check: the Rust test compared step by step with its `$TS` test.

| Rust suite | `$TS` file | Verdict |
|---|---|---|
| `editor_annotations.rs` | `editor-annotations.test.ts` | **Faithful**: same steps (rectangle, move, text, undo/redo, duplicate, Continue) and the same pixel check on the saved PNG |
| `editor_tools.rs` | `editor-tools.test.ts` | **Faithful** for case 1. Case 2 (toolbar customisation hides a tool) is listed "not run", no Rust test |
| `editor_tool_matrix.rs` | `editor-tool-matrix.test.ts` | **Incomplete**: the main case, `it.each(TOOL_CASES)` over 14 tools (each tool's options, each control changes the style, the drawn annotation carries it), is **not ported and not listed** in `E2E-REPORT.md` |
| `capture_kinds.rs` | `capture-kinds.test.ts` | **Incomplete**: `$TS` 16 cases, Rust 4. The two displays stitched, display under the cursor, ActiveWindow, CustomWindow, CustomRegion, delay, sound, transparent, Monitor and Window menus, toast auto-hide: no row in the report. Whether another Rust suite covers them is NOT VERIFIED |

Where a case is ported it follows `$TS`; no relaxed expected values were found. The problem is what is missing and what
`$TS` itself left to its pixel baselines, which Rust did not port.

## 2. E2E findings

| Id | What can go wrong | Evidence | Fix |
|---|---|---|---|
| E-1 | **9 editor tools are never drawn in any E2E test**, so a broken or badly drawn tool passes | `grep -l '"Line"'` (and `"Arrow"`, `"Freehand"`, `"Step"`, `"Blur"`, `"Pixelate"`, `"Highlight"`, `"Magnify"`, `"Spotlight"`) in `apps/desktop/tests/e2e/*.rs` → 0 files. `$TS` draws all 14 in `editor-tool-matrix.test.ts:96-111` | Port `TOOL_CASES` as 14 cases (P3) |
| E-2 | **No check of drawing quality against Electron.** Functional tests read the model (`probe`) or count exact `#FF0000` pixels (`> 200` in an area). A jagged, too thin or blurred stroke still passes | `editor_annotations.rs` `red_in`. Unit test `libs/annotations/tests/render.rs:221` checks 2 pixels of a 3 px line. The golden `fixtures/golden/annotations/shapes.png` (120×80) was made by the Rust code (`8dfa8e40`, spikes); `fixtures/golden/MANIFEST.md` lists **0** goldens from `$TS` | Golden renders from the `$TS` renderer (P2) |
| E-3 | **What the user sees is never checked.** The saved PNG is checked, the canvas on screen is not: it shows the rendered picture as a texture (`TextureOptions::NEAREST`, `features/domain/editor/src/ui/window.rs:26,125,136`) at the current zoom, with partial patches while drawing. A screen-only defect (scaling, filtering, seams of a patch) passes | no E2E test calls `ui.screenshot` on the editor canvas and compares it | Screenshot the canvas in the tool matrix at 100 % and at Fit (P3) |
| E-4 | **The visual tests compare Rust with Rust.** A wrong icon, colour or drawing that was in the app when the baseline was taken is locked in | `apps/desktop/tests/e2e/visual/mac`: 21 pictures, committed by Rust commits (`30c49062`, `c246ba19`); `$TS` has 286. Suites with 0 tests: `visual_common` (`$TS` 10), `visual_pipeline` (10), `visual_settings` (9); `visual_shell` 3 of 13, `visual_capture` 1 of 7 | Replace with the extended layout check (P4); delete the Rust-vs-Rust baselines once that check covers the state |
| E-5 | **Unported cases are hidden.** (a) 27 Rust suite files exist with **0 tests**, for 99 `$TS` cases; they are not in the "68 files not ported" count. (b) 32 files have fewer Rust tests than `$TS` cases (107 fewer; some may be merged into one Rust test, NOT VERIFIED). (c) `E2E-REPORT.md` lists only the Rust tests of a partly ported file, so its missing `$TS` cases vanish (E-1, `capture_kinds`) | count script in §5. Empty files: `checklist-page` 2, `common-dialogs` 2, `cov-c-onboarding` 5, `cov-c-toolbar` 3, `cov-d-dialogs` 10, `cov-d-empty-states` 9, `idle-release` 5, `import-wizard` 3, `login-launch` 3, `onboarding` 3, `overlay-crash-recovery` 1, `permission-toast` 3, `settings-appearance` 2, `settings-secrets` 1, `shell-toolbar-drop` 4, `startup-features` 2, `task-grid-pictures` 1, `task-tiles` 3, `visual-common` 10, `visual-pipeline` 10, `visual-settings` 9, `w3-int-hotkeys` 2, `w3-int-launch` 1, `w3-int-settings` 1, `w3-mac-permissions` 3, `window-host-release` 1, `settings-fanout` 0 | Report lists every `$TS` case (P1) |
| E-6 | **Coverage is overstated.** `trace` gives coverage to every id in a `/// Covers:` tag of a running test, whatever the test checks. The inventory has one row `F-ED-05..24` for 20 tools (`docs/review/sharex-functionality-inventory.md:444`); two tests tagged with 16 ids check only empty option bars and the shadow popup, so Line, Arrow, Blur… count as E2E-covered. 61 E2E tests carry no F-id at all | `grep '/// Covers:'` counts: 540 tests 1 id, 89 tests 2, … 2 tests 16 | Split the row per tool; a tag must name what the test checks (P1) |
| E-7 | **Icons and labels are never asserted.** `ui.inspect` returns node ids, frames and focus; no test reads which icon a control shows | `grep 'Icon::'` in `apps/desktop/tests/e2e` and `crates/e2e-client/src` → 0 | Icon names in the accessibility tree + per-screen check (P4) |
| E-8 | **The OS path is replaced by fakes.** The e2e build uses fake clipboard, launcher, sound, hotkeys, dialogs and printer (`apps/desktop/src/e2e.rs:134-146`) and, per test, fake capture, windows, scroll, update and integration (`SHAREX_E2E_FAKE_*`). Clicks and keys go into egui, not through macOS | as cited | Accepted, as in `$TS`. The OS side needs the native contract suites and the hand-trial list (v4/01 §3); keep that list current |
| E-9 | 8 `#[ignore]`d E2E tests, 6 with an outdated reason | v4/01 §5 T-1 | Write and enable (P6) |

## 3. Layout check findings (`layout_parity.rs` + `cargo xtask parity`)

| Id | What can go wrong | Evidence | Fix |
|---|---|---|---|
| L-1 | **It never fails a build.** The capture tests only take pictures; the measurement is a separate report | `layout_parity.rs:356` "a capture tool: no layout assertion"; `cargo xtask ci` (`xtask/src/main.rs`) runs `e2e` but never `parity` | Gate with an allow-list (P4.5) |
| L-2 | **Blind to icons, colours, text, pictures and drawn content.** It compares edges (straight runs ≥ 24 px) and the vertical place of text rows, "never its glyphs" | `xtask/src/parity_image.rs:1-14`. The missing radio dot (v4/01 L-2) and the wrong preview position were found by eye, not by the tool | Add icon, colour and text layers (P4) |
| L-3 | **Half of the states are not captured.** | `layout_parity/states.json`: 143 states, 66 with `capture: true` | Write the 77 openers (P5) |
| L-4 | **Small controls are not measured.** A boundary must be ≥ 24 px long; checkboxes, radios, icon buttons and swatches (16–20 px) never form one, so only their text row is checked. Tolerances: ±4 px edges, ±6 px rows, 90 % edge length | `Params::default()` in `parity_image.rs:44-57` | Icon layer (P4) checks small controls by position and identity |
| L-5 | **No owner sign-off yet**; only S-UPL-04 and S-TOOL-28 measure "ok" | v3/06 FU-1 | After P4, sheet per screen |

## 4. Fix plan (in order; each step: red first, then green)

| Step | Do | Done when |
|---|---|---|
| **P1** Honest reports | `cargo xtask e2e` writes one row per `$TS` case (`it`, `it.each` rows expanded, 1,199), each with *pass/fail*, *covered by `<rust test>`* or *missing*. A Rust suite with 0 tests counts as not ported. Split the inventory row `F-ED-05..24` into one id per tool (owner OK: it is the inventory). `trace` gives an E2E id only to a test whose name or body names that tool/state | the report shows 1,199 `$TS` rows and none is silently absent; `trace --side e2e` no longer counts Line, Arrow… as covered (expect the gap count to **rise** first) |
| **P2** Drawing oracle from Electron | In a `$TS` worktree add a generator (like `oracle-export-annotations.test.ts`) that renders each annotation kind × the main styles (width 1/3/10, dash, arrow heads, shadow, fill, curve) on a fixed picture with `$TS` `packages/canvaskit`, to `fixtures/golden/annotations/ts/*.png`. Rust `libs/annotations` test renders the same list and compares: per-channel tolerance and share of pixels, plus stroke width and edge smoothness measured on a cross-section. Remove the Rust-made `shapes.png` golden | each kind has a `$TS` golden; the test is red on any kind that draws differently (show the red run), green after the fix |
| **P3** Tool × option matrix, on screen | Port `TOOL_CASES` (14 tools) as `editor_tool_matrix` cases: options shown in order, each control changes the style, the annotation carries it. Each case also takes `ui.screenshot` of the canvas at 100 % and at Fit and compares the canvas crop with the P2 golden (100 %) and with the saved PNG scaled the same way (Fit) | 14 cases green; breaking the texture filter or the stroke renderer turns them red |
| **P4** Layout check sees icons, colours and text | 1) **Icons:** `ui-kit` icon widgets publish the icon name in the accessibility node; a manifest per state, extracted from the `$TS` component source (`packages/ui-dom/src`), lists the expected icon per control id; the capture suite compares. 2) **Colours:** for every matched region and band, compare the main fill and the accent colour (ΔE limit) with Electron. 3) **Text:** visible labels of the state (accessibility tree) against the `$TS` English strings of the same component. 4) **Picture areas:** where a state shows a picture (preview, canvas, thumbnails), compare that crop pixel by pixel with the Electron crop. 5) **Gate:** run `parity` in `cargo xtask ci`; a state fails on any difference not in `layout_parity/allowed.json`, where each entry names the owner's decision | a wrong icon, a missing radio dot, a changed label or a jagged line in a preview each turn one state red (break-it once per layer) |
| **P5** Coverage | Openers for the 77 missing states; port the 27 empty suites (99 cases) first, then the 68 unported files (323 cases), then check the 32 short files case by case | 143/143 states captured; every `$TS` row has a status other than *missing* |
| **P6** Ignored tests | v4/01 §5 T-1 | 2 `#[ignore]` left |

P1 first because it changes the numbers every later step is measured by. P2 and P3 next because the editor is where the
user already sees a defect that every check passes.

## 5. Numbers and how they were measured

| Measure | Value | Command / source |
|---|---|---|
| `$TS` E2E cases | 1,019 `it`/`test` calls (1,199 with `.each` rows expanded) | `E2E-REPORT.md` summary; recount: 692 + 4 `.each` in the 114 files with a Rust suite, 323 in the 68 without |
| Rust E2E tests | 717 `#[test]` | `grep -c '#\[test\]' apps/desktop/tests/e2e/*.rs` |
| `$TS` files with no same-named Rust suite | 68 (323 cases) | `git ls-tree 6f1119d1 apps/desktop/e2e` vs `ls apps/desktop/tests/e2e` |
| Rust suites with 0 tests | 27 (99 `$TS` cases) | per-file count, list in E-5 |
| Rust suites with fewer tests than `$TS` cases | 32 (107 fewer) | same count |
| Visual baselines | `$TS` 286 Electron; Rust 21 Rust-made | `git ls-tree`, `ls apps/desktop/tests/e2e/visual/mac` |
| Layout states captured | 66 of 143 | `states.json` |
| `trace --side e2e` gaps | 274 of 788 (overstated coverage, E-6) | `cargo xtask trace --side e2e` |

**Not verified in this review:** no E2E suite, `cargo xtask parity` or the app was run; whether the 107 "fewer" cases are
covered inside other Rust tests; whether the 12 missing `capture-kinds` cases live in another suite. The counts use a
line pattern (`it(`, `it.each`, `#[test]`), so a case written on an unusual line could be missed by one or two.
