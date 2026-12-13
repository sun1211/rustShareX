# 04 Design kit implementation: result report

Date: 2026-12-14 · Branch `rust_migrate` (base `f1ae3a3c`) · macOS arm64, one 1080 px wide portrait display.
Source plan: `docs/plan/v4/03-design-kit-parity-audit.md` §8. Rule used for every decision: **follow the Electron app**
(`$TS` `6f1119d1`, read with `git show`), not the audit's alternatives. Implemented directly; no sub-agent was used.
**Nothing is committed.** 45 files changed (+2900 / −1112), 10 new paths (list in §9).

## 1. Verdict in one table

| Area | Status | Evidence |
|---|---|---|
| Font, weights, gradient, shadow, button / toggle / slider / progress looks | **Done, unit + integration tested** | §3 |
| One dialog model (`overlay_card`, `confirm_dialog`, `popup_dialog`) and its behaviour | **Done, 9 integration tests** | §3, §4 |
| All 19 D-4 call sites + 5 custom-uploader dialogs + toolbar dialog moved to it | **Done**; old `message_dialog` / `dialog()` **deleted** | §4 |
| S-3 (remove segmented arrow keys) | **Done** (red first) | §3 |
| Visual match with Electron / the design | **NOT VERIFIED** (no wide display, no Electron golden images) | §7 |
| Window dialogs (S-COM-01..05 …), focus halos, transitions, fields, tabs, menu, navrail, SF-1..19, lint, re-measure | **Not done** | §8 |

The audit is **not fully implemented**. The dialog / button / font core is. The rest of §8 is listed in §8, with sizes.

## 2. Decisions applied (all "follow Electron")

| Decision | Applied |
|---|---|
| F-0 font | Inter → Segoe UI Variable → system. Inter is not installed on this Mac, so Electron shows SF Pro. Rust loads `/System/Library/Fonts/SFNS.ttf` at run time on macOS; the bundled Inter variable font is used elsewhere and in tests. |
| S-3 | Segmented control has **no arrow keys** (Electron `.seg` buttons take Enter / Space). Radio groups keep them (native behaviour). |
| FD-4 select | egui list kept, labelled as a difference. Not touched. |
| §8.7 row 13 | Remote-storage delete copies `PromptModal` (`pencil` tile, Cancel + confirm). |
| MEGA two-factor (row 16) | Electron gives the `Dialog` **no `onCancel`**, so Escape and the scrim do nothing; only Cancel closes it. Rust now does the same (the audit table had said "Esc cancels"; the source wins). |
| T-5 transitions (120 ms) | Decision "yes" — **not implemented**. |

## 3. What was built, with the test that proves it

| Piece | Change | Tests (real runs) |
|---|---|---|
| Font | `fonts.rs`: weight families 400/450/500/600/700 on one variable font; `Theme::apply` installs them | `apply_makes_the_weight_families_usable` (**red**: "weight 400 has no glyphs after Theme::apply", then green), `text_styles_carry_the_weight_of_their_token` |
| Gradient | `gradient.rs`: 135° `get_gradient_t`, per-vertex recolour of a tessellated rect | 4 unit tests; kit_parity: checkbox, progress, slider gradients |
| Shadows | `shadow.rs` + `ShadowToken` generated from the design CSS (negative spread folded into the blur: egui's spread is unsigned) | `shadows_match_the_design_file` + 3 unit tests |
| Buttons | variants Default/Primary/Ghost/Subtle/Danger (tinted)/DangerSolid/TaskCancel/TaskContinue/Toolbar; sizes sm/md/lg; padding 14; disabled 0.4 | 12 new widget tests. **Mutation:** `SPACE_14=12` + gradient off made 4 tests fail, restored → 142 pass |
| Toggles, radio, slider, progress | 34×20 switch, knob 7, gap 10; slider 4 px track + 14 px white thumb; progress track `control-pressed` + gradient | `switch_track_look`, `toggle_geometry_follows_the_kit`, `radio_ring_and_dot`, kit_parity slider / progress tests. No behavioural red run (API did not exist before) |
| Dialog model (D-1, D-2) | `overlay_card` (head / body / footer), `confirm_dialog`, `popup_dialog`, `option_cards`; card chrome = strong border + `shadow-lg`; popup = 12 px pad, `shadow-md`, outer width 380 (`box-sizing: border-box`) | `tests/dialog_parity.rs`: 9 tests (head + button geometry, Escape, dismiss-proof, scrim vs card press, focus on open, Enter on the focused button, Tab wraps both ways, card chrome, popup chrome). **Mutations:** cancel ignored / focus target forced off / `TILE_GAP=10` made 5 of 7 fail; plain border + no shadow made the chrome test fail; grid gap 10, padding 4 or tile 40 made `option_cards_follow_the_design_grid` fail |
| Tiles (SF-12) | `.tile` 44 → radius 8, glyph 22; `.tile.sm` 32 → radius 6, glyph 16 | `tiles_have_the_design_radius_and_glyph` |
| S-3 | arrow-key code removed from `segmented_tabs` | `a_segmented_control_ignores_the_arrow_keys`: **red** (`left: 1, right: 0` — ArrowRight moved the selection), green after the fix |
| Head geometry vs Electron | history overlays | `layout_history` 18/18 (these measure Electron's positions): it failed 7/18 when I centred the title with `ui.put`, passes after the fix |

## 4. Dialog call sites (§8.7 D-4), all on the new model

| # | Site | Now (Electron value) | Test run |
|---|---|---|---|
| 1 | debug log upload | 440, warning tile, Cancel / **Upload** (primary, icon) | `ui_debug_log` 4 pass |
| 2 | quick-task editor | 560, `zap` tile + subtitle, Cancel / **Save** | actions-toolbar suite pass |
| 3 | reset quick tasks | 420, warning, Cancel / **Reset** | same |
| 4 | emoji picker | `smile` tile, summary as subtitle, footer **Cancel only** | editor suite pass |
| 5 | insert image | **620**, `image-plus`, ghost close `x`, no footer, **3 option cards** (new kit widget) | same |
| 6 | operation dialogs | 560, **no head**, Apply / Cancel (both plain) | same |
| 7 | effect parameters | **`.popup`** 380 (not a card): small tile + name + description, Cancel / **Apply** right-aligned | same |
| 8 | exit confirmation | 480, warning, Cancel / No / **Yes**; Enter does nothing (card has focus) | same |
| 9 | new image | **420**, `image-plus`, footer Cancel / **OK** | same |
| 10 | package preset | **680**, `package`, footer Open folder (icon) / **Create** (icon) / Close | effects 12 pass |
| 11 | confirmation | 460, **`circle-help`**, **No, Yes** (order fixed) | same |
| 12 | remote-storage prompt | 460, `pencil`, Cancel / **OK**, box fills the body | remote-storage 30 pass |
| 13 | remote-storage delete | `PromptModal` look (see §2) | same |
| 14 | strip metadata | 480, warning, Cancel / **Strip** (danger, tinted) | tools-data suite pass |
| 15 | OCR services | **560**, `globe`, ghost close, New / Remove / Reset (small, icons), footer **Close** | same |
| 16 | MEGA two-factor | 420, `shield-check`, OK (disabled while empty) / Cancel, **not dismissable** | upload 81 pass |
| 17 | reset hotkeys | 440, warning, small muted text, Cancel / **Reset** (danger) | workflows 62 pass |
| 18 | task editors ×3 | 520, per-editor tile (`terminal`, `folder-search`, `bell`) + subtitle + close `x`, Cancel / **Save** | same |
| 19 | run-program approval | 480, warning, Cancel / **Allow**. **Rust-only addition** (no Electron source), kept and labelled | same |
| + | 5 custom-uploader dialogs | headless 560 cards, buttons in the footer (Electron has no head and no width there) | upload 81 pass |
| + | S-ED-08 toolbar customisation | 760, `pencil-ruler`, hint + small Reset, list, footer Cancel / **OK** | editor + workflows pass |

**D-5 evidence:** `git grep -n -E 'message_dialog|MessageDialogSpec|MessageKind|DialogButton' -- crates features apps` → `0`
lines; the kit's `dialog()` is deleted and no feature calls it.

**Labelled differences (kept on purpose, not hidden):**
- Row 10 heading text is the existing translation "Create package", Electron says "Package preset"; row 12 has no muted
  message line because Rust has no string for it. Text only.
- Row 16 accessible name is the prompt text; Electron names the dialog "ShareX - MEGA".
- Three new English strings (`wf-task-close`, `wf-task-program-subtitle`, `wf-task-watch-subtitle`) and one default
  (`editor-tbc-hint`, `editor-insert-subtitle`) were added from Electron's text; other languages fall back to English until imported.
  `cargo xtask i18n`: `ok (2 crate(s), 63 key(s))`.

## 5. Whole-project gates

| Command | Result (verbatim) |
|---|---|
| `cargo test --workspace --exclude sharex-desktop --no-fail-fast` | 555 binaries, **4572 passed, 0 failed, 8 ignored**, exit 0 |
| `cargo xtask comments` | `xtask comments: ok (1970 files, 0 baseline exceptions)` |
| `cargo xtask ci`: fmt, clippy `-D warnings`, `orig-check`, `layers`, `boundaries`, `contracts`, `duplicates`, `comments`, `ui-rule`, `i18n`, `deny` | all `ok` (`xtask ui-rule: ok (270 files)`) |
| `cargo xtask trace --enforce` (inside `ci`) | `trace (enforce, unit): 788 ids checked, 0 with gaps` |
| `cargo xtask trace` (report mode) | `788 ids checked, 36 with gaps`; all 36 are app-level `F-APP-*` / `FS-*` ids with no unit test, none in code I touched |
| `cargo xtask e2e` (inside `ci`) | 138 suites, 878 results, **20 failed**, 8 ignored → §6 |

## 6. E2E result and the baseline comparison

The same 7 failing suites were re-run on a **clean `f1ae3a3c` worktree on this machine**.

| Suite | Failed on my tree | Failed on clean HEAD | Class |
|---|---|---|---|
| `visual_editor` | 8 | 8 | known: display narrower than the 1200 pt window ("wrong data size, expected 2763216 got 2764800") |
| `layout_parity` | 1 (`s_ed_01`, same message) | 1 | same display failure; 66 of 67 pass |
| `app_lifecycle` | 4 | 4 | not caused by this work; causes not examined (one is the report's known RED bug) |
| `custom_uploader` | 1 (window 1080 wide for 1120) | 1 | display width |
| `history_image` | 2 | 2 | not caused by this work; cause not examined |
| `visual_capture` | 1 (`s_cap_01`) | 1 | not caused by this work |
| **`visual_shell`** | **3** (4.40 %, 4.40 %, 2.75 % of pixels differ) | **0** | **caused by this change** |

So **17 of 20 failures are identical on HEAD; 3 are new and expected**: the font is now SF Pro and the metrics follow the
design (shell rows sit about 7 px higher; heading weight changed). I compared the images by eye:
`apps/desktop/tests/e2e/visual/mac/s-shell-01.dark.png` (baseline) against `s-shell-01.dark.actual.png` (new, git-ignored).
**I did not regenerate the baselines**: that needs your review. Suites that drive the new dialogs through the
real app and pass in the same final run: `editor_start_and_dialogs` 16 (2 ignored), `pipeline_dialogs` 24, `interaction_dialogs` 3,
`destinations` 23 (includes the MEGA two-factor flow, row 16), `shell_quick_windows` 9 (quick-task editor, rows 2 and 3),
`custom_uploader` 16 of 17 (the one failure is the display-width case).
`E2E-REPORT.md` was updated (runner rows + a "Design-kit parity run" paragraph).

## 7. NOT VERIFIED (commands for you)

| What | Why | Command |
|---|---|---|
| The restyled dialogs look like the design / Electron | `visual_editor` needs a display ≥ 1200 px; no Electron golden images exist (audit P0 not done) | on a wide display: `caffeinate -d cargo xtask e2e --suite visual_editor --suite visual_capture --suite capture_overlay` |
| New `visual_shell` baselines | owner review | review the 3 pairs, then `cargo xtask e2e --suite visual_shell --update-baselines` |
| Per-row D-4 width / head / button-id assertions through the control channel | **not written**: only the shared card behaviour is tested (`dialog_parity`) plus each crate's existing UI tests | needs 19 table-driven E2E cases |
| Causes of the 17 failures that also fail on HEAD (except the display ones) | not examined | run each suite alone on an unlocked screen |
| `ocr_ui` flake `select_region_recognizes_again_and_cancel_changes_nothing` | pre-existing: **7 of 30** whole-file runs failed on clean HEAD (`pass=23 fail=7`); it passed in my final run | `cargo test -p sx-feature-tools-data --test ocr_ui` repeatedly |
| Windows / Linux fonts and rendering | only the macOS system face is implemented | — |

## 8. Not done (from §8 of the audit)

Window-level dialogs on `window_frame` (S-COM-01..05, `prompts_view`, settings backup / report / wizard, upload OAuth) and
removal of the `ui.heading` there · T-3 whole-control disabled dimming, T-4 focus halos, **T-5 transitions** · F-2 mono face,
F-3 line-height / tracking, F-5 migration + lint · B-9..B-15 (toolbar button sizes, caller migration) · FD (field inset, error
line, suffix, halos) · S-1 tabs, S-2 rest of segmented, S-4 menu, S-5 list rows, S-6 navrail · SF-1..11, 13, 15..19 · E-1..E-4 ·
R-1..R-3 · P0 (Chromium golden screenshots). Known approximations in what *was* done: the dialog shadow folds the spread into
the blur; `tabular-nums` has no egui equivalent; non-Latin fallback faces are static (no weights).

## 9. Tests I changed, and why (nothing was edited only to make it pass)

| Test | Change | Reason (spec) |
|---|---|---|
| `active_button_uses_accent_and_ignores_hover` → `active_button_is_the_accent_gradient` | replaced | design `.btn.primary:hover` uses accent-hover; the old test encoded the old look |
| `transparent_button_never_fills` → `ghost_buttons_fill_only_on_hover` | replaced | design `.btn.ghost:hover` |
| default / disabled button states | expected opacity 0.35 → 0.4 | `.btn[disabled]{opacity:.4}` |
| 2 `kit_parity` checkbox tests | look for the gradient mesh, no ring | design `.box.on` gradient |
| `kit_tests.rs` dialog tests | ported from `message_dialog` to `confirm_dialog`; Enter now presses the **focused** button | Electron has no global default button |
| `actions-toolbar/tests/ui.rs` `the_quick_editor_adds_edits_and_cancels` | the subtitle is found by its text, not by id `s-qt-choose` | the subtitle moved into the card head (`HeadContent`); same text asserted |
| `tools-data/tests/ocr_ui.rs` | `scroll_to_me(); h.run();` before 3 clicks; assertions unchanged | new font metrics made table rows ~3 px taller, so a button centre fell outside the 320 px scroll clip |
| `shell/tests/areas.rs`, 4 widget tests | call `theme.apply(ctx)` first | weight font families are installed by `Theme::apply`, as the shell always does |

New files: `crates/ui-kit/src/{gradient,shadow}.rs`, `widgets/confirm.rs`, `tests/dialog_parity.rs`, the Inter font + licence,
and the three `docs/plan/v4/0*` documents. `apps/desktop/thumb_Thumbnail.png` was already untracked before this work.
