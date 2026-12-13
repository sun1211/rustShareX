# v4 · 03 · Design kit audit: design v2 ↔ Electron ↔ Rust

Reviewed on `rust_migrate` @ `9bd6704c`, macOS, 2026-12-13; fix plan (§8) added 2026-12-14. Compared three things:

- **Design**: `docs/design/v2/sharex-design.html`. It has the tokens (lines 9–221), the product UI kit CSS (lines 222–545),
  223 Lucide icons and 97 screen sections. The file is byte-identical on `rust_migrate`, `main` and `$TS` `6f1119d1`
  (md5 `3b3c5626…` for all three).
- **Electron** (`$TS` `6f1119d1`): `tools/sync-design.mjs` copies the tokens, the kit CSS and the icon paths **verbatim** from
  the design file into `packages/tokens/src/generated/design-tokens.ts`, `packages/ui-dom/src/theme/generated/kit-css.ts` and
  `primitives/generated/icon-paths.ts`. `pnpm check` fails when they are stale. The React primitives (`packages/ui-dom/src/primitives/*`)
  only add kit class names. So **Electron matches the design by construction**, except for the few rules in §5.
- **Rust**: `crates/ui-kit` (theme, fonts, icons, widgets) and the feature UIs that use it.

This report covers borders, padding, fonts, layout, structure, component models (spec structs/props), dialogs and reuse. It
does not repeat the screen-by-screen layout measurements (v3/07, v4/01 §4) or the E2E gaps (v4/02).

**Method.** I read the CSS rule of each kit class, then the Electron primitive that emits it, then the Rust widget that draws
it. I compared the numbers (`px`, colours, weights) one by one. Commands: `git show 6f1119d1:<path>`, `git grep` counts (quoted
in each row), and a font-table dump of `NotoSans.ttf`. **Not run:** the app, any test, `cargo xtask parity`. A row marked
❓ was not measured. A "Rust value" is what the code paints, read from the source, not from a screenshot.

Legend: ✅ same as the design · ⚠ present but differs (the difference is listed) · ❌ missing in Rust · ❓ not checked.

## 0. Answer

**The Rust app is not at design parity.** Its token layer is exact, but the drawn components differ in many small ways. Together,
these make every screen look different from Electron, even where the layout tool says "close".

1. **Tokens: ✅ exact.** All 30 colours per theme, the type sizes, spacing, radii, control heights, icon sizes and durations are
   generated from the design file (`crates/ui-kit/src/theme/generated.rs`, checked by the `generated_theme_is_up_to_date` test).
   **Missing:** the 4 shadow tokens, the 2 easing curves, and any use of the accent gradient (`accent.end` is computed but no
   code paints it).
2. **Fonts: ❌ the largest visible gap.** Electron draws the system UI font, because Inter is not bundled and the stack falls
   to `system-ui`, which is SF Pro on macOS. It uses real weights 400, 500, 600 and 700. Rust bundles a **static Noto Sans
   Regular** (one weight; checked: the font has no `fvar` table). So every medium, semibold and bold text renders regular:
   buttons, labels, headings, titles and dialog titles. `.strong()` (19 uses in 13 files) only changes the colour. The
   monospace font is egui's Hack, not SF Mono or JetBrains Mono. Line heights and letter-spacing tokens are not applied. This
   was already written down in `handoffs/R5-05.md:53` ("Font weights 500-700 render as Regular"), but no card was ever made for it.
3. **Components: of the 50 kit items, 6 match, 29 differ, 9 are missing and 6 were not checked** (§3). The main
   differences: no primary/ghost/subtle/tinted-danger/continue button variants; the active toolbar tool is drawn as a solid
   accent block instead of the subtle tint; the menu hover is a subtle tint instead of the accent fill; the radio dot is the
   wrong colour; the switch, slider and radio have the wrong size; field padding and the focus halo differ; there is no
   spinner, banner, badge, key-value list or tooltip widget.
4. **Dialogs: two kinds in Rust, only one matches.** `overlay_card` follows `.overlay-card` / `.dlg-head` / `.dlg-body` /
   `.dlg-foot` exactly, but only 2 screens use it. `dialog()` (11 call sites) and `message_dialog()` (8 call sites) do not:
   they have a plain border and no shadow, 20 px of padding all round, no head tile and no footer band, buttons on the left,
   and the main button not in the accent colour. Altogether 13 files use them. Several are also the **wrong dialog** for the
   question they ask:
   - Remote-storage delete shows a warning message box, where Electron uses its rename prompt.
   - S-FX-03 shows a warning icon where Electron shows a question icon, and its buttons are reversed (Yes, No instead of
     No, Yes).
   - 7 dialogs have a different width from Electron.

   The prompt windows S-COM-01…05 are laid out by hand (`prompts_view.rs`), not with the dialog head and footer. The full
   list is in §8.7.
5. **Reuse: partly.** No feature uses raw egui buttons, checkboxes or combo boxes (0 hits; good). But **16 local `Look`
   structs in 13 feature files** re-style controls (E2 in v4/01). Banners (3 files) and badges (4 files) are written per
   feature. 9 hard-coded colours sit outside the palette (§6).
6. **Screens: every one of the 97 design screens has Rust code** (each S-id is found in Rust `src`). Layout parity:
   **0 screens signed off**, and only S-UPL-04 and S-TOOL-28 measured "ok" (v4/01 L-7). The component gaps above explain part
   of the "layout differs" results: padding, row heights and control sizes move the rows that the parity tool measures.
7. **No check catches these gaps.** `crates/ui-kit/tests/kit_parity.rs` pins 8 controls (checkbox, text, number, select, card,
   tree, navigation icon). Nothing checks font weight, the gradient, shadows, the button variants, the menu look, the switch,
   radio or slider sizes, or the dialog structure. The layout tool cannot see them either (v4/02 L-2, L-4).

**What to do:** the plan in §8 lists every piece: source, current value, target, behaviour and test. In short:
(0) build a reference gallery so that each kit piece can be compared with the design's own specimens; (1) fix the fonts,
which changes every screen; (2) add the gradient, the shadows and the focus/disabled rules; (3) fix each kit widget, with a
`kit_parity` test that is red first; (4) replace `dialog`/`message_dialog` with one dialog model copied from Electron's
`Dialog`/`MessageBox`, and move all 19 call sites and the prompt windows to it, each with its own Electron head, buttons,
width and keys; (5) add the missing widgets and delete the per-feature copies; (6) only then re-measure layout parity,
because measuring before the kit is right repeats the work.

## 1. Tokens

| Token group | Design | Electron | Rust | Verdict |
|---|---|---|---|---|
| Colours, dark + light (30 each), `color-scheme` | `:root`, `[data-theme="light"]` | same CSS text (generated) | `generated.rs` `DARK`/`LIGHT` from the HTML | ✅ |
| Accent family: hover 88 %, subtle 15 %, subtle-hover 24 %, border 55 %, end ×0.9, readable ink | `--sx-accent-*` | same CSS (`color-mix`) | `theme/accent.rs` (computed per user accent) | ✅ values · ❌ **gradient never painted**: `git grep accent\.end` in `crates`/`features` → 0 painting uses. Flat `accent.start` is used everywhere the design uses `--sx-accent-gradient` (primary buttons, checked boxes, switches, sliders, progress bars, capsules, menu hover, `.tile.solid`) |
| Type scale (10 steps: size, line, weight, tracking) | `--sx-text-*` | CSS | `TEXT_TOKENS` | ✅ sizes · ⚠ **line height** not applied (egui uses the font's own metrics; `style.rs` builds only `FontId(size)`) · ❌ **tracking** not applied · ❌ **weight**: see §2 |
| Spacing 0–40, radii xs–pill, heights 28/34/40, icon xs–hero, titlebar 38, nav item 36, tile 44, sidebar 282, settings nav 240 | `--sx-*` | CSS | constants in `generated.rs` | ✅ (whether each widget uses them: §3) |
| Durations 120/180/240 ms | `--sx-duration-*` | CSS transitions | constants | ⚠ generated; egui hover and press changes are instant, so there are no transitions |
| Easing `standard`, `emphasized` | cubic-bezier | CSS | — | ❌ skipped by the generator (`generator.rs:162`) |
| Shadows xs / sm / md / lg, per theme | `--sx-shadow-*` | CSS | — | ❌ not generated. Only `overlay_card.rs:122` hand-writes `shadow-lg`. Menus and popups get egui's default shadow; `dialog()` has `Shadow::NONE`; the selected segment (shadow-xs), capsule bars (md) and toasts (lg) have none |
| Focus ring `0 0 0 2px bg-app, 0 0 0 4px accent` | token | CSS | `look::get_focus_stroke`: 2 px accent stroke at a 2 px offset | ✅ buttons, toggles · ⚠ fields: the design uses an accent border plus a **3 px accent-subtle halo** (`.input.focus`); Rust draws the same solid ring as on buttons |
| Disabled opacity | `.4` (`.btn`, `.check`, `.radio`, `.switch`, `.mi.dis`) | `.4` | `DISABLED_OPACITY = 0.35` (`look.rs`) | ⚠ |
| Icons: 223 Lucide, stroke 1.75 | `<symbol>` set | generated `ICON_PATHS` | `assets/icons` (224 files incl. licence) = `docs/design/v2/icons` (diff empty) | ✅ set · ❓ the per-size stroke (`.ic.xxl` 1.5, `.ic.hero` 1.25, tick 3) is set only for the tick (`TICK_STROKE`) |

## 2. Fonts

| Item | Design | Electron (macOS) | Rust | Verdict / fix |
|---|---|---|---|---|
| Sans family | `"Inter", "Segoe UI Variable", "Segoe UI", system-ui, -apple-system, "SF Pro Text", … "Noto Sans"` | No font files in `$TS` (`git ls-tree` finds no `.woff/.ttf`), no Google Fonts link in the app, so it gets **SF Pro** (system-ui); Windows gets Segoe UI Variable | **Noto Sans** first, then the Arabic/Hebrew/Thai/Devanagari Noto faces, then egui's fonts (`fonts.rs`, ADR 0013 chose Noto for shaping) | ❌ different face, wider glyphs, so every label is wider and the measured text rows move |
| Weights 500 / 600 / 700 | buttons and labels 500, headings, titles and `.semibold` 600, display 700, nav 450 | real weights | `NotoSans.ttf` is static (tables: no `fvar`), one Regular face; egui has no weight axis; `.strong()` only changes colour | ❌ every weight renders 400 |
| Mono | `"JetBrains Mono", "Cascadia Mono", "SF Mono", …` | SF Mono | egui default (Hack), then Noto | ❌ |
| Line height | per token (14–36 px) | CSS `line-height` | font metrics | ⚠ rows of text are a few px taller or shorter |
| `.caption` | 11 px, 600, `.06em`, UPPERCASE, tertiary | CSS | per caller (the strings are upper-cased in some features) | ❓ |

**Fix (needs an owner decision, record it in an ADR next to 0013):** bundle a family with the 4 weights. Two options: Inter
400/500/600/700, which is first in the design stack; or the platform UI font loaded at start-up (SF Pro on macOS, Segoe UI
Variable on Windows), which is what Electron actually shows. Keep Noto as the fallback for scripts. Then add one `FontFamily::Name`
per weight, map each text token to its weight, and replace `.strong()`. Add a test that draws "Save" at weight 400 and 600 and
expects different glyph widths (red today).

## 3. Kit components

"Rust" names the widget in `crates/ui-kit/src/widgets/`. "Uses" is the number of non-test files under `features`, `apps` and
`crates/shell` that call it.

### 3.1 Buttons (`.btn`)

| Kit item | Design values | Electron | Rust | Verdict / difference |
|---|---|---|---|---|
| `.btn` default | h 34, pad 0 14, gap 8, border 1 control-border, radius 6, 500 13 px; hover control-hover + border-hover; pressed control-pressed | `Button variant="default"` | `button()` / `button_ex()` (`ButtonVariant::Default`) | ⚠ **padding 12, not 14** (`mod.rs` `get_button_width`, `buttons.rs` `get_metrics`): every button is 4 px narrower. Weight 400 (§2) |
| `.btn.primary` | accent **gradient**, no border, accent-fg; hover accent-hover; active accent-pressed | `variant="primary"`, **65 uses** in `$TS` | no variant; callers pass `active = true` (`look.rs` `get_button_look`) | ⚠ flat accent, **with an `accent.border` stroke**, **no hover or press change** |
| `.btn.ghost` | transparent; hover control-hover | `ghost`, `picker`, `transparent` → `.ghost` (40 uses) | `Transparent` (never changes on hover), `Picker` (hover = `control_disabled`) | ⚠ wrong hover colour, or no hover at all |
| `.btn.subtle` | accent-subtle fill, accent text | `subtle` (1 use) | — | ❌ |
| `.btn.danger` (tinted) | error 14 % fill, error 45 % border, error text | `danger` (8 uses) | — | ❌ (Rust `Danger` is the solid kind below) |
| `.btn.danger.solid` / `.task-cancel` | `#DC2626`, white; hover `#EF4444` | `danger-solid`, `task-cancel` | `ButtonVariant::Danger` | ✅ |
| `.btn.task-continue` / `.success.solid` | `#10B981`, white; hover `#13DD9A` | `task-continue` (2 uses) | — (`git grep task_continue` in features → 0) | ❌ |
| Sizes `.sm` / `.lg` | sm 28 / pad 10 / 12 px / gap 6 · lg 40 / pad 18 / 14 px | `size` prop | `ButtonSpec.height` ≤ 28 → (12 px, 10, 6) | ✅ sm · ❌ lg |
| `.btn.icon` (square) | 34 / 28 / 40 | `iconOnly` | `icon_button`, `icon_button_sized` (19 uses) | ✅ |
| `.btn.tool` | 36 square, transparent, icon 18 text-secondary; hover control-hover + text; **active = accent-subtle fill + accent icon** | `variant="toolbar"` | `ButtonVariant::Toolbar` (21 uses, e.g. editor `bars_render.rs:80`) | ⚠ **active draws the solid accent fill with dark ink**, because the generic `active` rule in `get_button_look` wins. The icon is 16, not 18, and its colour is text, not text-secondary |
| `.btn.big` | auto height, pad 14 16, gap 14, title 600 14 + subtitle 12 secondary | `big` | `card_action` (2 uses) | ❓ |
| `.btn.split`, `.btn-group` | chevron segment with a left border; joined radii | kit CSS | — | ❌ (check which screens use them before building) |
| `.btn.refreshing` | spinning icon | `refreshing` (checklist) | — | ❌ (no spinner, see 3.4) |
| Disabled | opacity .4 | .4 | 0.35 | ⚠ |

**Component model.** Electron `ButtonProps` = `variant` (12 values), `active`, `size` (sm/md/lg), `iconOnly`, `block`, `big`,
`refreshing`. Rust `ButtonVariant` has 5 values (`Default`, `Toolbar`, `Picker`, `Transparent`, `Danger`); `ButtonSpec` adds
`icon`, `hint`, `height`. **Fix:** give `ButtonVariant` the Electron set (`Primary`, `Ghost`, `Subtle`, `Danger`, `DangerSolid`,
`TaskCancel`, `TaskContinue`, `Ratio`), remove the "active = primary" shortcut, and give `Toolbar` its own active look.

### 3.2 Fields

| Kit item | Design values | Electron | Rust | Verdict / difference |
|---|---|---|---|---|
| `.input` | min-h 34, **pad 0 10**, border 1, radius 6, 400 13/18; hover border-hover; focus accent border + 3 px accent-subtle halo; error error border + 3 px error 18 % halo; disabled control-disabled fill + text-disabled | `TextField` (label, hint, error, suffix, mono, leading, trailing, width xs–xl, row) | `text_field`, `text_field_icon` (34 uses); `TextFieldSpec` = id, label, hint, kind, invalid, enabled, width | ⚠ text inset **8** (`LINE_MARGIN`); focus ring instead of the halo; error has a border but no halo; disabled is an opacity fade, not the disabled colours · ❌ no `error` message line (`.err`), no `suffix`, no `mono` for single-line fields |
| `.select` | as `.input`; value at 10; chevron 14 tertiary | `Select` = native `<select>` (on macOS the list is the OS pop-up menu) | `select` (53 uses), egui pop-up | ⚠ value at 8, not 10. The open list is an egui pop-up, not the OS menu Electron shows (acceptable, but say so in the parity notes) |
| `.num` | as `.input`, spin column 22 inside the frame with dividers, arrows 10 tertiary; suffix ("ms", "times") | `NumberField` with `suffix` | `number_field` (21 uses) | ✅ frame and spin (pinned by `kit_parity.rs`) · ❌ **no suffix** (design S-CAP-03 shows "300 ms", "2 times") |
| `.textarea` | pad 8 10, min-h 80 | `TextArea` (`fillMinHeight`) | `text_area`, `text_area_filling` | ⚠ pad 4 8 (`AREA_MARGIN`) |
| `.field` label / hint / err | label 500 13 text; hint 12/16 tertiary; err 12 error with icon | built into each field | label is the accessible name only; `form_row` paints a row label | ⚠ weight · ❌ no `.err` line |
| `.check` | box 16, radius 4, **border 1.5 control-border-hover**, gap 10, line 18; on = gradient + tick 12/stroke 3 in accent-fg; description `.d` 12 secondary | `Checkbox` | `toggle(Checkbox)` (40 uses) | ✅ box, tick, row height (pinned) · ⚠ border 1 px in control-border; gap 8; flat accent; the box also changes on hover (the design's box does not) |
| `.radio` | box 16 round, border 1.5 border-hover, fill control-bg; on = accent ring + **8 px accent dot**; gap 10; line 18 | `Radio` | `radio`, `radio_group` (6 uses) | ⚠ circle 15 (r 7.5), fill `bg_inset`, border 1, gap 8, row 34 high · ❌ **dot is `accent.foreground`** (dark ink), so it is almost invisible on the dark theme (v4/01 L-2) |
| `.switch` | 34×20 pill, off fill control-pressed + border; knob 14 at inset 2, text-secondary; on = gradient, knob accent-fg | `Switch` | `toggle(Switch)` | ⚠ **32×18**, off fill control-bg, knob 12 at inset 3 |
| `.switch-row` | full width, pad 8 12, control-bg, border, radius 6; hover control-hover | `LabeledSwitchRow` | `labeled_switch_row` (**0 uses**; no frame painted) | ⚠ exists, unused, no frame |
| `.slider` | track 4 control-pressed, fill gradient; **thumb 14, white, 2 px accent border, shadow-xs**; value 12 secondary, min 36 | `Slider` | `slider` (11 uses) | ⚠ track colour `control_border`; **thumb 16, filled with the accent, 1 px border**; value column 56 |
| `.picker` + `.swatch` | picker h 34 pad 0 8 0 6; swatch 22, radius 5, checker 8 | `ColorInput` = `.picker` | `color_input` (6 uses): swatch **30** + hex text box; `SWATCH_SIZE` 20 in pickers | ⚠ different structure (Electron: swatch + text + chevron in one picker frame) |

### 3.3 Selection and navigation

| Kit item | Design values | Electron | Rust | Verdict / difference |
|---|---|---|---|---|
| `.seg` | inset fill, border, radius 6, pad 2, gap 2; segment h 28, pad 0 12, radius 4, 500; on = elevated + shadow-xs; hugs its content unless `.seg.full` | `Tabs variant="seg"` | `segmented_tabs` (1 use) | ⚠ always full width; segment radius 3; no shadow · ❌ `.seg.accent` |
| `.tabs` | gap 4, 1 px bottom border; tab pad 8 12, 500, secondary; hover text only; on = accent text + 2 px accent underline | `Tabs` | `tabs` (5 uses) | ⚠ **pad 16** each side (`collections.rs` tab), hover adds a control-hover fill |
| `.tree` | row 34, child 30 + 22 indent with a guide line, gap 1, radius 6, 500 secondary; on = subtle + accent | `Tree` | `tree`, `settings_navigation` | ✅ heights, indent and gap (pinned) · ⚠ weight |
| `.list` / `.li` | list: inset fill, border, radius 6, pad 4, gap 1; row min 34, pad 6 10, radius 5; hover control-hover; **on = subtle fill + 3 px accent bar on the left**, text unchanged | `ListBox` | `list_box` (10 uses) via `row()` | ⚠ **row 28** (`H_SM`), pad 8; hover is the accent tint; selected text turns accent · ❌ no left bar · ❓ list frame (drawn by callers) |
| `.menu` / `.mi` | frame: elevated, **border-strong**, radius **8**, **shadow-md**, pad 4, min-w 200; item h **30**, pad 0 10, radius 5; **hover = accent gradient + accent-fg**; icon accent; shortcut 12 tertiary, 24 left margin; separator 1 px, margin 4 6; header 11/600 uppercase | `Menu` (in-app menus); tray and Dock use native menus | `menu_list`, `context_menu` (13 uses) on an egui `Popup` | ⚠ item 28, pad 8, hover = subtle tint, icon colour secondary, separator `ui.separator()` (egui spacing), frame = egui defaults (radius 6, `border` not `border-strong`, egui shadow, no min width) · ❌ no menu header (`.mh`) |
| `.navrail` / `.ni` | 236 wide, pad 8, gap 1; row 31, pad 0 10, gap 12, weight 450; icon 16 secondary (accent on hover/on); on = subtle + accent | kit + `navigation.tsx` | `main-window/src/ui/render.rs` (`NAV_WIDTH` 236, `NAV_ROW_H` 32, `NavLook`) | ⚠ row 32; own `NavLook` instead of the kit |
| Settings shell `.shell` | nav 240, pad 12, panel bg, right border; page pad 20 24 28, gap 16; page title 18/600 + 20 accent icon | `settings-shell.tsx` | `settings_nav`, `settings_page`, `page_title` | ✅ sizes (`PAGE_MARGIN` 20/24/28, gap 16, 240) · ⚠ title weight |

### 3.4 Feedback, surfaces and content

| Kit item | Design values | Electron | Rust | Verdict / difference |
|---|---|---|---|---|
| `.card` + `.card-h` | card fill, border, radius 8, pad 16, gap 12; head 15/600 | `Card` | `card` (25 uses) | ✅ (pinned) · ⚠ head weight |
| `.row` (label + control) | grid 150–230 \| 1fr, gap 8 16; label 500 secondary; stacks under a 400 px card | `row` prop of each field | `form_row` (3 uses) | ✅ columns and gap · ❓ stacking in narrow cards |
| `.banner` (accent / warning / error / success) | pad 10 12, radius 6, `--c` 40 % border, 12 % fill, icon 18 | used in settings, onboarding, hotkeys | **no kit widget**; local copies in `permissions/ui/onboarding.rs`, `settings/ui/render.rs`, `workflows/ui/hotkey_render.rs` | ❌ kit · reuse gap |
| `.chip` / `.badge` (accent, success, warning, error, outline) | h 22, pad 0 9, pill, 12/500 | class names | `capsule` (accent only: **h 20, pad 8**, flat accent); local badges in `effects`, `history`, `main-window/grid.rs`, `tasks/ui/chrome.rs` | ⚠ capsule · ❌ badge variants · reuse gap |
| `.kbd` | h 20, pad 0 6, radius 4, 2 px bottom border, 11/500 | `Kbd` | `kbd` (1 use) | ❓ |
| `.progress` | h 6, radius 3, track control-pressed, fill gradient; `.thin` 3; success/error fills; indeterminate 35 % sweep | `ProgressBar` | `progress_bar` (11 uses) | ⚠ track `bg_inset`, flat fill · ❌ thin/success/error |
| `.spinner` | 16, 2 px ring control-pressed, accent top, 0.8 s | scrolling capture status, checklist refresh | — | ❌ |
| `.empty` | pad 32 16, gap 8; icon **36**, tertiary, stroke 1.25; title 14/600; text 12, max 360 | `EmptyBlock` | `empty_block` (7 uses) | ⚠ icon 40 · weight |
| `.kv` (key/value grid 180 \| 1fr) | dt secondary | used in metadata and about-type screens | — | ❌ |
| `.table` | header 11/600 uppercase tertiary on panel fill; cells pad 7 12, 60 % borders; hover / on rows | class names | `grid_list` (1 use) | ❓ |
| `.statusbar` | **h 32**, pad 0 14, gap 12, top border, toolbar fill, 12 secondary; leading status icon | `StatusBar` + `StatusIcon` | `status_bar` (2 uses): a row of 12 px labels with 34 px vertical separators | ⚠ no fixed height, fill or top border; separators that the design does not have |
| `.toolbar` | pad 6 10, gap 4, toolbar fill, bottom border | `Toolbar` | `toolbar` | ❓ |
| `.tile` (44, radius 8, glyph 22; `.sm` 32/16; tones) | — | `Tile` | `overlay_card` tile ✅; `icon_tile` (radius **12**, glyph 0.45 × size ≈ 20); `tile()` is a 60 px launcher tile | ⚠ `icon_tile` radius and glyph |
| `.preview` (checker 16 px cells, border, radius 6, min-h 120) | — | `preview-surface.tsx` | `image_canvas` (`CHECKER_CELL` 8) | ⚠ checker cell 8 vs the 16 px pattern period · ❓ rest (v4/01 L-1 position) |
| `.capsule-bar` / `.opt-bar` | elevated 92 % + blur, border-strong, radius 12, shadow-md, pad 4, gap 2 | editor, recorder, pin bars | `floating_bar` (1 use); capture toolbar uses its own `BAR` colour and a **fixed** `#09AAFF` accent (`capture/src/ui/toolbar.rs:12-14`) that ignores the user's accent | ⚠ |
| `.thumb` (188 wide, img 118, cap pad 7 10, on = accent border + 2 px subtle-hover ring) | — | `thumbnail-grid.tsx` (partly legacy `.sx-tile`, §5) | `main-window/ui/grid.rs`, `history` `TileLook` | ❓ (v4/01 L-5) |
| `.toast` | elevated, border-strong, radius 12, shadow-lg; body pad 12 14 (16 in screens); action strip 11 px, icon 16 accent, dividers | `toast.tsx` + `shell-styles.ts` | `crates/shell/src/toasts.rs`, `notifications/ui/render.rs` | ❓ (S-SHELL-08 / S-COM-10 not captured) |
| `.tooltip` / hover hint | elevated, border-strong, radius 6, shadow-sm, pad 5 9, 12 px; Electron shows it after **450 ms** with a mono shortcut chip | `hover-hint.tsx` | egui `on_hover_text` (immediate, egui frame) | ❌ (v4/01 E7) |

**Count** (50 rows in 3.1–3.4): ✅ 6 (`.btn.icon`, `.btn.danger.solid`, `.tree`, settings shell, `.card`, `.row`) · ⚠ 29 ·
❌ 9 · ❓ 6. Counting rules: a row whose only difference is the font weight counts as ✅, because §2 covers the weight; a row
that mixes ✅ with ⚠ or ❌ counts as ⚠.

## 4. Dialogs and window structure

| Item | Design | Electron | Rust | Verdict |
|---|---|---|---|---|
| Window chrome | `.titlebar` 38 px with Windows / macOS controls (a mock-up for the doc pages) | native OS frame for normal windows; `frame: false` only for overlays, toasts, pins, toolbars, the recorder, ruler and viewer | native frame; `with_decorations(false)` for the same kinds (capture, pin, recording, scrolling, tools-screen, viewer) | ✅ same split |
| In-window modal `.scrim` + `.overlay-card` | scrim token; card elevated, border-strong, radius 12, shadow-lg, w ≤ 560 (Electron min 360, max 90 vw/vh) | `Dialog` | `overlay_card` (2 uses): head 18/20/6 with a 44 tile and 22 glyph, title 18, body 12/20/16 gap 14, footer 12/20 with a top border and panel fill, shadow-lg | ✅ structure and numbers · ⚠ title weight |
| `.dlg-head` / `.dlg-body` / `.dlg-foot` in a dialog **window** | same classes inside `.win.dialog` | `WindowFrame` | `window_frame` (5 uses), `toolbar_dialog` (2) | ❓ not measured |
| Plain modal | — (the design has only the card above) | every in-window dialog is `Dialog` (card + optional head + footer) | `dialog()` (**11 call sites**): **20 px padding all round, `border` (not border-strong), `Shadow::NONE`**, contents and buttons laid out by the caller | ❌ does not follow the card |
| In-window confirmation | `Dialog` + `HeadContent` (tile by tone + title) + muted text + footer `Cancel` then the action (`primary` / `danger`), 420–480 wide | e.g. `hotkey-settings.tsx:54`, `editor/session/dialogs.tsx` `ExitConfirmation`, `metadata-window.tsx:145` | `message_dialog` (**8 call sites**): width **380**; head = 16 px status icon + egui `heading`; buttons in a left-aligned row; main button `Default`, the others `Picker` (transparent); no footer band; buttons cannot be `danger` or carry an icon | ❌ structure differs; 2 are the wrong dialog (§8.7) |
| Message box window (S-COM-01) | `.win.dialog` 480×220: head = tile by icon kind + **the message as the head title**, empty body, footer with the buttons on the **right**, default button `primary` and focused | `message-box.tsx` (`BUTTON_SETS`, `ICONS`, `escapeResult`) | `prompts_view.rs` `render_message_box`: `window_frame` + hand layout, `CONTENT_WIDTH` 440, every button `Default` | ❌ structure differs |
| Input / output / select / error boxes (S-COM-02…05), parser select (S-DEST-06) | head + body + foot; sizes 520×220, 900×650, 480×360, 760×560 | `dialogs/*.tsx` (each a windowed `Dialog`) | `prompts_view.rs` (hand layout, egui `heading` in the error window) | ❌ structure · ✅ window sizes (`upload/src/prompts.rs` `dialog_size` = Electron `DIALOG_SIZES`) |

**Fix:** see §8.7. Use one dialog model copied from Electron's `Dialog` and `MessageBox`, move every call site to it with the
values of its own Electron dialog, and then delete `dialog()` and `message_dialog()`.

## 5. Where Electron itself is not the design

These are the rules where Electron's output differs from the design file. Rust should copy **Electron**, because the visual
baselines are Electron's, but each one should be noted as a known difference:

- `packages/ui-dom/src/theme/styles.ts` adds ~285 lines of app rules: real `<input>` and `<select>` inside the kit frames, the
  hover hint (`.sx-hover-hint`: radius 6, `border` not border-strong, its own shadow `0 4px 14px rgba(0,0,0,.28)`), focus
  rings on tabs, lists and trees, and the indeterminate progress animation.
- **Legacy `.sx-*` classes are still used** in `main-window/navigation.tsx`, `main-window/thumbnail-grid.tsx` (`.sx-tile`,
  `.sx-grid`) and `primitives/collections.tsx` `SettingsNavigation` (`.sx-settings-nav`: pad 8, gap 2, `separator` border).
  In those places Electron is not the design.
- `.strength-input` uses `var(--sx-color-control)`, a token that does not exist, so its fill falls back to transparent (an
  Electron bug; do not copy it).
- On macOS, Electron's `<select>` list is the native OS menu.

## 6. Reuse and inline styling in Rust

| Check | Count | Where / what to do |
|---|---|---|
| Raw egui controls in features (`Button::new`, `ui.button`, `ui.checkbox`, `ComboBox`, `Slider::new`, `DragValue`, `egui::Window`) | **0** | ✅ every control goes through `ui-kit` |
| Local look structs (`struct Look` / `*Look`) | **16 in 13 files**: actions-toolbar, auto-capture, history (`TileLook`), main-window (`NavLook`), pin, print, recording, scrolling, tools-data (4), tools-image, tools-screen, tools-video, update | Each re-styles kit controls by hand: E2 "one form kit" (v4/01 §6). Fold them in after §3 is fixed, otherwise they copy the wrong values |
| Per-feature banners / badges | 3 / 4 files | Add `banner` and `badge` to the kit (§3.4) and delete the copies |
| `ui.heading(` | 19 in 15 files | egui's heading is the `heading` token at 15 px with no weight; replace it with a kit `title`/`heading` text that uses the semibold face from §2 |
| `.strong()` | 19 in 13 files | Has no effect on weight (§2) |
| Hard-coded colours that are not data | 9: `capture/ui/toolbar.rs` (`BAR`, fixed accent), `recording` and `scrolling` red border `#ff4d4d` ×3 (= design `.hl-red`, fine but make it a named constant), `recording` dot `#ff3b30`, `viewer` stage `#0A0A0C`, `tools-screen/ruler_render.rs` `#3E83F2` (= `$TS` ruler) | Fix only the capture toolbar accent (it must follow the user's accent); give the rest named constants that cite their source |
| `FontId::proportional(n)` with literal sizes | 25 in 13 files | Use the text tokens so that the weight fix in §2 reaches them |
| `Frame::new()` built by hand | 16 in 14 files | Check each against `.card` / `.list` / `.popup`; most should be `card()` |

## 7. Screens (structure only)

All **97** design screen sections (`<section class="screen">`) have their S-id in Rust `src`; the E2E suites name 1–13 files
per id. The layout of the 143 Electron states (two themes each) is measured by `cargo xtask parity`. The last committed
inventory (`v3/07`, 2026-12-12) says: 79 not captured, 36 "size differs, layout differs", 27 "size ok, layout differs",
1 "close". v4/01 §4 (2026-12-13) updates this to 72 states with an opener, 2 measured "ok" and 0 signed off. I did not re-run it.

These component gaps change the measured rows on many screens. Fix them before re-measuring:

| Gap | Screens it moves |
|---|---|
| Font face and weight (§2) | all of them |
| Button padding 12 vs 14, missing primary look | every dialog footer, toolbar and settings page |
| List / menu row 28 vs 34 / 30 | S-SHELL-02/03/12, S-SET-*, S-DEST-01, S-CU-01, S-HIST-*, S-FX-01, every context menu |
| Tab padding 16 vs 12 | S-SET-01/02, S-ED-07, S-DEST-*, S-TOOL-* with tabs |
| Radio size, gap, row height 34 vs 18 | S-PIPE-04, S-SET-02, S-REC-03, S-TOOL-* option panels |
| `message_dialog` structure | S-COM-01, S-ED-04, S-FX-03, S-SHELL-08 delete confirmation, every confirm prompt |
| Status bar | S-CAP-03, S-FX-01, S-TOOL-* with a status line |

## 8. Plan: fix every mismatch, piece by piece

### 8.0 Rules for every piece

1. **One piece = one commit** (`fix(ui-kit): …`, `Refs: KP-<id>`). A piece names its sources: the design CSS line
   (`sharex-design.html:<line>`) and the Electron file that emits it (`$TS` `packages/ui-dom/src/…`). If Electron differs from
   the design (§5), **Electron wins**, because the baselines are Electron's, and the commit says so.
2. **Red test first.** Write the `kit_parity` case (`crates/ui-kit/tests/kit_parity.rs`) or the behaviour case (`kit_tests.rs`)
   with the design value, run it, and show it fail with the real output. Then fix it and show it pass. Never change an expected
   value to make a test pass. Never compare Rust with a picture Rust made.
3. **Measure what is painted.** Geometry comes from the AccessKit node. Colours, strokes, radii and text come from the
   frame's shapes (the `Seen` harness of `kit_parity.rs`). Gradients and shadows come from the mesh vertices. "The code sets
   14" is not evidence.
4. **Common behaviour is part of the piece.** Each piece lists its states and keys (hover, pressed, keyboard focus,
   disabled, Enter/Space/Esc/arrows). A piece is done only when each listed state and key has a test.
5. **No dummy or wrong dialog.** Every dialog copies its own Electron dialog: window or card, width, head (icon, tone, title,
   subtitle, close button), body text (the `$TS` English string, via i18n), and the buttons (labels, order, variant, icon,
   enabled rule). It also copies which answer Esc and a scrim press give, and which control gets the focus. No generic "Are
   you sure?" box, no placeholder text, and no reuse of a dialog meant for a different question (§8.7).
6. **No unlabelled additions.** A Rust behaviour that Electron does not have (for example, the arrow keys in segmented tabs,
   §8.5 S-3) is either removed or written in the parity notes as a labelled difference that the owner has approved.
7. **Then re-capture.** After a piece, re-run the screens that use the widget: `cargo xtask e2e --suite layout_parity` plus
   `cargo xtask parity`. Update `apps/desktop/tests/e2e/E2E-REPORT.md` for every E2E or visual case that was re-run.
8. **Gates before handoff:** `cargo xtask ci`, `cargo xtask trace --card <id>`, and the convention §17.2 report.

### 8.1 Phase P0: reference and harness (do first)

| Id | Piece | Do | Done when |
|---|---|---|---|
| P0-1 | Kit reference pictures | In a `$TS` worktree, take an element screenshot (device scale 1, dark and light, `data-os="mac"`) of each specimen block in the design's doc sections: `#buttons`, `#forms`, `#feedback`, `#dialogs`, `#surfaces`, `#capsules`, `#pickers`, `#menus`, `#data`, `#shell-components`. Save them to `fixtures/golden/kit/<section>.<theme>.png` with a manifest (source line and commit) | a picture for every section, made by Chromium, not by Rust |
| P0-2 | Kit gallery (e2e build only) | A window behind the `e2e` feature that draws the same specimens with `ui-kit`, in the same order and at the same sizes. It is opened by `ui.open kit-gallery`. It is not a product screen; label it in the parity notes | every specimen of P0-1 has a Rust twin with the same id |
| P0-3 | Compare | Add the kit pairs to `cargo xtask parity`, using the icon, colour and text layers of v4/02 P4 | `report.json` lists one verdict per specimen; a break-it run (padding 12 → 20) turns its specimen red |
| P0-4 | Shape helpers | Extend `kit_parity.rs` with: the fill and stroke of a named rect; mesh vertex colours (gradient); the shadow shape behind a rect; galley font family and size; the text left inset | helper unit tests green |

### 8.2 Phase F: fonts (owner decision F-0 first)

| Id | Piece | Now | Target / how | Test (red first) |
|---|---|---|---|---|
| F-0 | Choice of face | Noto Sans Regular only | **Owner decides.** (a) Inter 400/500/600/700, OFL, the first name in the design stack, can be bundled. (b) What Electron on macOS really shows (SF Pro if Inter is not installed). SF Pro cannot be bundled (Apple licence); it can only be loaded from `/System/Library/Fonts` at start-up, and it is a variable font that egui may not read. Record the choice in a new ADR that extends 0013. Keep the Noto faces as script fallbacks | — |
| F-1 | Faces per weight | one face | register `sx-400`, `sx-500`, `sx-600`, `sx-700` as `FontFamily::Name(..)`, each a static face followed by the Noto fallbacks (`fonts.rs` `definitions`) | `"Save"` at `sx-400` and `sx-600` gives different galley widths |
| F-2 | Mono face | egui Hack | bundle JetBrains Mono 400/500 (OFL) as `sx-mono` (`--sx-font-mono`, first bundleable name) | the mono galley uses `sx-mono` |
| F-3 | Text helper | `FontId::proportional(n)` (25 sites), `ui.heading` (19), `.strong()` (19), `RichText…size(` (4) | `ui_kit::text(ui, Token::Label, str)` builds a `LayoutJob` with the token's family by weight, size, `line_height` (`TextFormat::line_height`) and tracking (`TextFormat::extra_letter_spacing` = tracking × size). Add the class styles the kit uses: `.caption` (11/600/.06em/uppercase/tertiary), `.title` 18/600, `.heading` 15/600, `.medium` 500, `.semibold` 600, `.small` 12/16, `.mono` 12 | one case per token: family, size and row height = line |
| F-4 | Widget labels | all labels 400 13 | button 500 13 (`.btn` `font: 500 13px/1`), sm 12, lg 14; field label 500; tab and segment 500; tree row 500; nav row 450 → 500 (nearest static weight; labelled difference); dialog title 18/600; card head 15/600; page title 18/600 | per widget: the family is `sx-500`, `sx-600`, … |
| F-5 | Migrate callers | — | replace the 19 `ui.heading`, the 19 `.strong()`, the 25 `FontId::proportional(n)` and the 4 `RichText…size(` with F-3 tokens; add a `cargo xtask comments`-style lint that fails on new `ui.heading(` / `.strong()` in `features/*/src/ui` | `git grep` → 0 |

### 8.3 Phase T: shared look rules

| Id | Piece | Now | Target / how | Test (red first) |
|---|---|---|---|---|
| T-1 | Accent gradient | flat `accent.start` | `paint_gradient_rect(painter, rect, radius, start, end)`: tessellate the rounded rect (`epaint::Tessellator`) and colour each vertex `lerp(start, end, ((x - x0) + (y - y0)) / (w + h))`. This is exactly CSS `linear-gradient(135deg, …)`: the gradient is linear, so per-vertex colours are exact. Use it for every `--sx-accent-gradient` user: `.btn.primary/.active`, `.check.on .box`, `.switch.on`, `.slider .track i`, `.progress i`, `.capsule`, `.badge.accent`, `.seg.accent .on`, `.menu .mi:hover`, `.tile.solid`, `.compare .handle::after` | the top-left vertex = `start`, bottom-right = `end` (±1 per channel) on a primary button |
| T-2 | Shadow tokens | not generated | extend `theme/generator.rs` to parse `--sx-shadow-xs/sm/md/lg` per theme into `egui::Shadow` (offset y, blur, colour). CSS `md`/`lg` use a negative spread (`-4px`, `-8px`); egui's `spread` is unsigned (check in egui 0.37), so add the nearest match (spread 0, blur cut by the negative spread) and measure the visible edge against the P0 picture | `generated_theme_is_up_to_date` includes the 8 shadows; the overlay card's shadow shape equals the generated `SHADOW_LG` |
| T-3 | Disabled | opacity 0.35 on colours | `.4` on the **whole control** (box, label and icon), no hover, no focus, not reachable by Tab (Electron: `opacity .4; pointer-events: none`, `disabled` attr) | a disabled button's fill alpha = 40 %; Tab skips it |
| T-4 | Focus ring | ring on any focus | ring only for **keyboard** focus (CSS `:focus-visible`): a click must not show it. Fields: accent border + 3 px `accent-subtle` halo (`sharex-design.html:312`); error field: error border + 3 px error 18 % halo (`:321`) | click → no ring; Tab → ring; focused field → halo shape 3 px outside, colour `accent.subtle` |
| T-5 | Hover/press transitions | instant | 120 ms colour fade (`--sx-duration-fast`, `ease-standard`) via `ctx.animate_value_with_time`. **Optional**: owner decides; the layout result is the same either way | colour at t = 60 ms lies between the two states |

### 8.4 Phase B: buttons (`buttons.rs`, `look.rs`, `mod.rs`)

| Id | Piece | Design / Electron | Now | Target | Behaviour + test |
|---|---|---|---|---|---|
| B-1 | Variant model | `ButtonVariant` (12 values) in `primitives/button.tsx:5` | 5 values; "primary" = `active: true` | enum `Default, Primary, Ghost, Subtle, Danger, DangerSolid, TaskCancel, TaskContinue, Toolbar, Ratio`; `Picker` and `Transparent` map to `Ghost` (as `VARIANT_CLASS` does); `active` keeps only the `.active` meaning (`:275`) | the compiler shows every caller; one case per variant |
| B-2 | Padding | `.btn` pad 0 14 (`:267`) | 12 | 14 (md), 10 (sm), 18 (lg); gap 8 / 6 / 8 | label left inset = 14 at md |
| B-3 | Primary | gradient, no border, accent-fg; hover `accent-hover`; press `accent-pressed` (`:275-277`) | flat accent + `accent.border` stroke, no hover | T-1 gradient; hover flat `accent.hover`; press `accent.end`; border transparent | three states: vertex colours |
| B-4 | Ghost | transparent, hover control-hover (`:278-279`) | `Transparent` no hover; `Picker` hover `control_disabled` | as the design | hover fill = `control_hover` |
| B-5 | Subtle | `accent-subtle`, accent text; hover `subtle-hover` (`:280-281`); used in S-SET-01 | — | add | fill/text per state |
| B-6 | Danger (tinted) | error 14 % fill, 45 % border, error text; hover 24 % (`:282-283`); Electron: 8 uses (metadata strip, hotkeys reset, …) | — | add | colours per state |
| B-7 | Danger solid / task-cancel / task-continue | `#DC2626` → hover `#EF4444`; `#10B981` → hover `#13DD9A`; white text (`:284-289`) | only task-cancel | add `TaskContinue`, `DangerSolid` | colours per state |
| B-8 | Sizes | sm 28/12 px, md 34/13, lg 40/14 (`:290`); `.icon` square | sm and md | add `lg`; size is an enum (`Sm, Md, Lg`), not a free `height` | sizes per variant |
| B-9 | Toolbar tool | 36 square, transparent, icon **18** `text-secondary`; hover control-hover + text; **active = accent-subtle + accent icon**, hover subtle-hover (`:295-299`) | active = solid accent with dark ink; icon 16 in text colour | own branch in `get_button_look`; icon 18 | editor tool bar (`bars_render.rs:80`): the active tool fill = `accent.subtle` |
| B-10 | Big button | `.btn.big` (`:300-301`): pad 14 16, gap 14, `.tile` inside, title 600 14, subtitle 12 secondary, top-aligned; primary variant puts a white 22 % tile (`sharex-design.html:511`) | `card_action` (❓) | measure against P0 `#buttons`, then fix; used by S-SHELL-05, S-ED-02, S-PIPE-01 | geometry case |
| B-11 | Split / group | `.btn.split` (`:302`), `.btn-group` (`:303`); split used by S-REC-02 | — | add `split_button` (main area + chevron segment with a left border; the chevron opens a menu) and `button_group` (joined radii, −1 px overlap). Build only after checking where S-REC-02 needs them | geometry + the chevron opens its menu |
| B-12 | Refreshing | `.btn.refreshing .ic` spins 0.8 s; a still icon at 0.6 opacity when reduced motion is on (`:368-369`) | — | `refreshing: bool` on `ButtonSpec`; uses SF-4 | icon rotation changes between frames |
| B-13 | Disabled | `.4`, no events (`:293`) | 0.35 | T-3 | see T-3 |
| B-14 | Keys | Enter and Space activate; Tab order; default button of a dialog has the focus on open (Electron `autoFocus`) | Space/Enter via egui | keep; add cases | Space on a focused button = click |
| B-15 | Migrate callers | — | — | every `active: true` that means the main action → `Primary`; `Picker`/`Transparent` → `Ghost`; dialog footers per §8.7; editor tool bar → `Toolbar` | `git grep 'ButtonVariant::Default, true'` → 0 |

### 8.5 Phase FD: fields and toggles (`fields.rs`, `mod.rs`, `surfaces.rs`)

| Id | Piece | Design (line) | Now | Target | Behaviour + test |
|---|---|---|---|---|---|
| FD-1 | Text field inset | `.input` pad 0 10 (`:306`) | 8 (`LINE_MARGIN`) | 10; with an icon: 10 + icon 16 + gap 6 | text left = frame + 1 + 10 |
| FD-2 | Field model | `TextFieldProps` + `FieldProps`: label, hint, **error**, disabled, width xs/sm/md/lg/xl (72/110/170/260/360), row, placeholder, password, mono, **suffix**, invalid, leading, trailing, onEnter, autoFocus | id, label, hint, kind, invalid, enabled, width | add `error: Option<&str>` (draws `.err`: 12 px error text + `circle-alert` icon, gap 6, under the field), `suffix`, `mono`, `leading`/`trailing` slots, `width: Width` preset enum, `on_enter` result, `auto_focus` | the error line is drawn and named; Enter reports submit |
| FD-3 | Focus / error / disabled look | `:312`, `:321`, `:320` | ring, border only, fade | T-4 halos; disabled = `control_disabled` fill + `text_disabled` text (not an opacity) | per state |
| FD-4 | Select | value at 10, chevron 14 tertiary at the right (`:317`) | value at 8 | 10; the pop-up list uses the **menu** look of S-4 (Electron shows the native OS list on macOS; record the egui list as a labelled difference); max height + scroll (owner rule 2026-12-03); type-ahead (`find_by_prefix`); Esc closes and keeps the value | keys: Space/Enter/Alt+Down open, arrows move, Enter picks, Esc keeps |
| FD-5 | Number field suffix | `.num .suffix` 12 tertiary (`:316`); S-CAP-03 "300 ms", "2 times" | none | `suffix` on `NumberFieldSpec`, drawn before the spin column | suffix galley right edge = spin left − 6 |
| FD-6 | Number keys | Electron `<input type=number>`: Up/Down step, value clamped on change (`clampNumber`) | steps + clamp on blur | Up/Down step and clamp at once; typing is kept until blur (as now) | arrow at max stays at max |
| FD-7 | Text area | pad 8 10, min-h 80 (`:319`) | pad 4 8 | 8 10 | text left/top inset |
| FD-8 | Checkbox | box 16, r 4, **border 1.5 control-border-hover**, gap 10, line 18; on = gradient + tick 12/3 accent-fg (`:326-329`); `.d` description 12 secondary, margin-top 2 | border 1 control-border, gap 8, flat, box changes on hover | as the design; no hover change on the box (Electron has none); the label click toggles; optional `description` | Space toggles; label click toggles; disabled .4 |
| FD-9 | Radio | box 16 round, border 1.5 border-hover, fill control-bg; on = accent border + **8 px accent dot** (`:331`); gap 10; line 18 | r 7.5, `bg_inset`, border 1, **dot = accent-fg**, gap 8, row 34 | as the design (closes v4/01 L-2) | arrows move the choice inside a group (browser radio group); Tab enters the group once |
| FD-10 | Switch | 34×20, off `control-pressed` + border, knob 14 at 2 px, `text-secondary`; on gradient, knob accent-fg at left 16 (`:334-336`) | 32×18, off `control_bg`, knob 12 at 3 | as the design | Space toggles; knob x per state |
| FD-11 | Switch row | full width, pad 8 12, control-bg, border, r 6; hover control-hover (`:337-338`) | `labeled_switch_row` has no frame, 0 users | draw the frame; check `$TS` for its users (`LabeledSwitchRow`) and move the matching Rust screens to it | frame shapes; click anywhere toggles |
| FD-12 | Slider | track 4 `control-pressed`, fill gradient, **thumb 14 white + 2 px accent border + shadow-xs**, value `.out` 12 secondary min 36, gap 10 (`:339-343`) | track `control_border`, thumb 16 accent, value 56 | as the design; Electron's option-bar strength slider (`styles.ts` `.strength-slider`) is a separate piece used by the editor | arrows step, PageUp/Down, Home/End; drag |
| FD-13 | Colour input | `.picker` h 34, pad 0 8 0 6, gap 8, `.swatch` 22 r 5 with checker 8, hex text, chevron 12 tertiary (`:381-384`); Electron `ColorInput` = that picker | swatch 30 + hex text box | the `.picker` structure; the click opens the colour dialog (S-COM-06) the way Electron does | geometry; click opens S-COM-06 |
| FD-14 | Field label / hint | `.field` column gap 6; label 500 13; hint 12/16 tertiary (`:377-379`) | label only as the accessible name | `field()` wrapper with label, control, hint and error, used when `row = false`; `form_row` when `row = true` | geometry |

### 8.6 Phase S: selection and navigation (`collections.rs`, `segmented.rs`, `main-window`)

| Id | Piece | Design (line) | Now | Target | Behaviour + test |
|---|---|---|---|---|---|
| S-1 | Tabs | gap 4, bottom border 1; tab pad 8 12, 500, secondary; hover = text colour only; on = accent + 2 px underline at −1 (`:349-351`) | pad 16, hover fill | as the design; draw the strip's bottom border | **Electron keys:** Tab moves between tabs, Enter/Space selects (`collections.tsx` `handleTabKey`); no arrow keys |
| S-2 | Segmented | `.seg` hugs its content (pad 2, gap 2, inset, border, r 6); segment 28, pad 0 12, r **4**, 500; on = elevated + **shadow-xs**; `.seg.full` = equal widths; `.seg.accent` on = gradient (`:344-348`) | always full width, r 3, no shadow | `SegmentSpec { full: bool, accent: bool }` | geometry per mode |
| S-3 | Segmented keys | as S-1 (Enter/Space) | Left/Right with wrap | remove the arrow keys, or keep them as a labelled difference (owner) | — |
| S-4 | Menu | frame elevated, **border-strong**, r **8**, **shadow-md**, pad 4, min-w 200, gap 1; item **30**, pad 0 10, r 5, gap 10; hover = **gradient + accent-fg** (shortcut text inherits at .8); icon **accent** (hover inherits); shortcut 12 tertiary, margin-left 24; check column 16; disabled .4; bold; danger icon error; separator 1 px, margin 4 6; header `.mh` 11/600 uppercase tertiary, pad 6 10 2 (`:417-423`) | egui popup frame; row 28, pad 8, subtle hover, secondary icon, `ui.separator()`, no header | own frame (not egui's default); `MenuEntry::Header`; all values as the design; max height + scroll (owner rule) | arrows move over enabled items (wrap), Enter picks, Esc closes, hover moves the highlight |
| S-5 | List box | `.list` inset, border, r 6, pad 4, gap 1; `.li` min 34, pad 6 10, r 5, gap 10; hover control-hover; **on = subtle + 3 px accent bar** at left 0, top/bottom 7; secondary `.s` 12, mono `.m` 11 tertiary; group header `.li.group` 11/600 uppercase, 26 (`:403-407`) | row 28, pad 8, accent tint on hover, accent text when selected, no bar, no frame | draw the frame in `list_box`; row as the design; `ListItem { secondary, mono, group }` | **Electron keys:** Up/Down clamp (no wrap), Home/End (`nextIndex`); double click opens |
| S-6 | Tree | ✅ heights; `.ti` 500 secondary, on accent; child guide line at −12 (`:411-414`) | ✅ (pinned) | only check the guide line and the weight (F-4) | — |
| S-7 | Main navigation | `.navrail` 236, pad 8, gap 1; `.ni` **31**, pad 0 10, gap 12, 450; icon 16 secondary, accent on hover and on; chevron 13 tertiary; separator margin 5 6 (`:514-518`) | `NAV_ROW_H` 32, own `NavLook` | kit `nav_rail` / `nav_item` widgets, used by `main-window` | row 31 + gap 1 |
| S-8 | Settings shell | ✅ (`:448-452`) | ✅ | Electron's `SettingsNavigation` uses legacy `.sx-settings-nav` (pad 8, gap 2, §5); follow the **Electron** picture where they differ, and record which one | — |

### 8.7 Phase D: dialogs, one model, every call site

**D-1 Kit model.** Replace `DialogSpec` / `MessageDialogSpec` / `dialog()` / `message_dialog()` with the Electron model:

- `DialogSpec { id, title, width: Option<f32>, head: Option<Head>, footer: Vec<FooterButton>, cancel: Option<Answer>, windowed: bool, role }`
- `Head { icon, tone: Accent|Success|Warning|Error|Neutral, title, subtitle, close: Option<id> }`
- `FooterButton { id, label, variant, icon, enabled, auto_focus }`

Draw it with the `overlay_card` code. Card: elevated, border-strong, r 12, shadow-lg, `width` or `min(560, window)`, min 360,
max 90 %. Head: 18 20 6, tile 44, gap 14, title 18/600. Body: 12 20 16, gap 14, scrolls. Footer: 12 20, top border, panel
fill, buttons on the right with gap 8, optional left slot. `windowed: true` draws the same parts filling the window
(`WindowFrame`) with no scrim (`sharex-design.html:455-462`, `primitives/dialog.tsx`).

**D-2 Behaviour** (`primitives/dialog.tsx` `useDialogSurface`, `trapFocus`):

- On open, the focus goes to the `auto_focus` control if there is one, otherwise to the card itself.
- Tab and Shift+Tab wrap inside the dialog.
- Esc answers `cancel` only when it is `Some`; otherwise the dialog cannot be dismissed.
- A press on the scrim (not on the card) also answers `cancel`.
- Enter activates the **focused** button (Electron has no global "default" Enter).

Tests: one each for focus on open, Tab wrap both ways, Esc with and without `cancel`, scrim press vs card press, and Enter on
the focused button.

**D-3 Message box window (S-COM-01)** (`dialogs/message-box.tsx`):

- `buttons` comes from `BUTTON_SETS` (OK, OKCancel, AbortRetryIgnore, YesNoCancel, YesNo, RetryCancel, CancelTryContinue),
  in that order, left to right.
- The `defaultButton` is clamped to the set, is `Primary` and has `auto_focus`; the others are `Default`.
- Esc follows `escapeResult`: Cancel, else No, else the lone OK, else nothing.
- The head is the icon tile from `ICONS` (error `circle-x`/error, warning `triangle-alert`/warning, question
  `circle-help`/accent, information `info`/accent; no tile for `none`) plus **the message as the head title**: selectable,
  line breaks kept.
- The body is empty. The window title is `caption`, or "ShareX".
- Size: 480×220 (`dialog_size`).

Rebuild `prompts_view.rs` `render_message_box` on D-1 `windowed`. Then do the same for input (S-COM-02), output (S-COM-03),
error (S-COM-04), select (S-COM-05) and parser select (S-DEST-06), each read from its `$TS` `dialogs/*.tsx`. Remove the egui
`ui.heading` from the error window.

**D-4 Call sites.** Each row moves to D-1 with the Electron values shown. "Now" is what Rust does today.

| # | Rust site | Question | Electron source | Electron: width · head · footer (left→right) · Esc | Rust now: what is wrong |
|---|---|---|---|---|---|
| 1 | `logs/ui/debug_log.rs:176` | Upload debug log? | `app-windows/debug-log.tsx` `renderUploadConfirm` | 440 · `triangle-alert` warning, "Upload debug log?" · Cancel, **Upload** (primary, `cloud-upload` icon) · Cancel | message box 380; no tile; no icon; main button not accent |
| 2 | `actions-toolbar/ui/quick_render.rs:190` | quick-task item editor (S-SHELL-13) | `actions-toolbar/quick-task-editor.tsx:103` | 560 · per draft · its footer | `dialog()`: no head or footer band (width ✅) |
| 3 | `actions-toolbar/ui/quick_render.rs:220` | Reset Quick Tasks? | `quick-task-editor.tsx:131` | 420 · `triangle-alert` warning · Cancel, **Reset** (primary) · Cancel | message box 380 |
| 4 | `editor/ui/bars_render.rs:633` | S-ED-06 emoji picker | `editor/pickers/emoji-picker.tsx:45` | default (560) · `smile`, title + subtitle (count) · **Cancel only** · Cancel | no head; search + group row per design |
| 5 | `editor/ui/bars_render.rs:769` | S-ED-05 insert image | `editor/pickers/insert-image.tsx:50` | **620** · `image-plus`, title + subtitle, ghost close `x` · its footer | width **460**; no head or close |
| 6 | `editor/ui/panels_render.rs:192` | resize image / canvas, rotate, auto crop | `editor/operations/operation-dialogs.tsx` `Shell` | default width · **no head** · **Apply, Cancel** (both default) · Cancel | width **380** |
| 7 | `editor/ui/panels_render.rs:401` | S-ED-07 effect parameters | `editor/effects/effects-browser.tsx:65` | **`.popup` 380** (not a card) · title · Cancel, **Apply** (primary) · Esc cancels | drawn as a 420 card; use the `.popup` surface (SF-14) |
| 8 | `editor/ui/render.rs:247` | S-ED-04 exit with unsaved changes | `editor/session/dialogs.tsx` `ExitConfirmation` | **480** · `triangle-alert` warning, "Exit Confirmation" · Cancel, No, **Yes** (primary) · Cancel; body muted 14 px | message box 380; Rust focuses Yes on open, Electron focuses the card (Enter does nothing) |
| 9 | `editor/ui/start_render.rs:203` | S-ED-03 new image | `editor/session/dialogs.tsx:26` | **420** · `image-plus`, "New Image" · its footer · Cancel | width **380**; no head |
| 10 | `effects/ui/render.rs:1013` | S-FX-02 package preset | `image-effects/packager-dialog.tsx` | **680** · `package`, "Package preset" · open folder, **Create** (primary) | width **520**; no head |
| 11 | `effects/ui/render.rs:1202` | S-FX-03 confirmation | `packager-dialog.tsx` `ConfirmDialog` | 460 · **`circle-help` accent**, title "Continue?" (window "ShareX - Confirmation") · **No, Yes** (primary) · No; body small muted | **wrong icon** (warning); **buttons reversed** (Yes, No); width 380 |
| 12 | `remote-storage/ui/render.rs:419` | new folder / rename | `history/modals.tsx` `PromptModal` | 460 · `pencil` accent, title · Cancel, **confirm** (primary) · Cancel; muted message + text field (auto focus, Enter confirms) | width 420; no head |
| 13 | `remote-storage/ui/render.rs:483` | delete | `PromptModal` (no text box), confirm "Delete" | 460 · `pencil` accent · Cancel, **Delete** (primary) · Cancel | **wrong dialog**: a warning message box; copy `PromptModal` (do not add a new warning look; if the owner wants a warning here, that is a labelled change) |
| 14 | `tools-data/metadata/ui/render.rs:134` | Strip all metadata? | `tools/metadata/metadata-window.tsx:145` | 480 · `triangle-alert` warning · Cancel, **Strip** (**danger**, tinted) · Cancel | message box 380; no danger variant |
| 15 | `tools-data/ocr/ui/render.rs:401` | OCR services editor | `tools/ocr/ocr-window.tsx:185` | **560** · `globe`, title, ghost close · New, Remove, Reset, Close | width **520**; no head |
| 16 | `upload/ui/render_service.rs:531` | MEGA two-factor code | `settings/destinations/service-cards.tsx:249` | 420 · `shield-check`, "Enter current two-factor authentication code" · **OK** (disabled while empty), Cancel · Cancel; field auto focus, Enter submits | no head; check the OK enable rule (width ✅) |
| 17 | `workflows/ui/hotkey_render.rs:328` | Reset hotkeys? | `settings/workflows/hotkey-settings.tsx:54` | 440 · `triangle-alert` warning · Cancel, **Reset** (**danger**) · Cancel; body small muted | message box 380; no danger variant |
| 18 | `workflows/ui/task_editors.rs:811` | S-SET-02a/b/c editors | `settings/task/editors.tsx:169/292/364` | 520 · per editor · Cancel, **Save** (primary) | `dialog()`: no footer band (width ✅) |
| 19 | `workflows/ui/task_editors.rs:1214` | RF-24 "Run this program?" | **Rust only** (labelled in `handoffs/R5-14.md`) | use the confirmation pattern: 480 · `triangle-alert` warning · Cancel, **Allow** (primary) · Cancel | keep, but on D-1; list it as a labelled addition in the parity notes |

Each row is its own piece (`D-4.<n>`). The test opens the dialog through the control channel and asserts: the card width;
head icon, tone and title text; the button ids, labels, order and variants; the focused control; the answer to Esc and to a
scrim press. **D-5:** delete `dialog()` and `message_dialog()` when row 19 is done (`git grep` → 0), so no dummy path is left.

### 8.8 Phase SF: surfaces, feedback, missing widgets

| Id | Piece | Design (line) / where used | Now | Target | Test |
|---|---|---|---|---|---|
| SF-1 | Banner | `.banner` (`:395-396`): pad 10 12, r 6, `--c` 40 % border, 12 % fill, icon 18 in `--c`; tones accent/warning/error/success; `.banner.bar` (Electron `styles.ts`: no radius, top border only) | 3 local copies | `banner(ui, tone, icon, text, action)`; delete the copies in `permissions/ui/onboarding.rs`, `settings/ui/render.rs`, `workflows/ui/hotkey_render.rs` | shapes per tone |
| SF-2 | Chip / badge / capsule | `:352-357`: h 22, pad 0 9, pill, 12/500, gap 6; neutral `control-pressed` + secondary; accent/capsule gradient; success/warning/error 16 %; outline | capsule only (h 20, pad 8, flat); 4 local badges | `badge(ui, tone, icon, text)`; capsule = accent badge; delete the copies in `effects`, `history`, `main-window/ui/grid.rs`, `tasks/ui/chrome.rs` | geometry + fill per tone |
| SF-3 | Kbd | `:370`: h 20, pad 0 6, r 4, border + **2 px bottom border**, control-bg, 500 11 secondary | `kbd` (❓) | measure against P0, fix | shapes |
| SF-4 | Spinner | `:375-376`: 16, 2 px ring `control-pressed`, accent top arc, 0.8 s linear; S-CAP-03, S-REC-01, S-ED-06, S-HIST-02, S-TOOL-17 | — | `spinner(ui)` (repaints while shown; still at 0.6 under reduced motion) | arc angle changes between frames |
| SF-5 | Progress | `:371-374`: 6, r 3, track `control-pressed`, gradient fill; `.thin` 3; success/error fills; indeterminate 35 % sweep 1.2 s (`styles.ts`) | track `bg_inset`, flat; no thin or tone | `ProgressSpec { thin, tone }`; S-SHELL-01 tiles use `thin` | track colour; thin height 3 |
| SF-6 | Empty state | `:397-398`: pad 32 16, gap 8; icon **36** tertiary stroke 1.25; title 600 14; text 12 secondary max 360 | icon 40 | as the design | geometry |
| SF-7 | Key-value grid | `.kv` (`:399`): 180 \| 1fr, gap 6 14, baseline; dt secondary; dd breaks long words; S-TOOL-12, S-COM-08, S-COM-09 | — | `kv_grid(ui, rows)` | column x = 180 + 14 |
| SF-8 | Table | `.table` (`:408-410`): header 11/600 .05em uppercase tertiary on panel fill, pad 8 12, sticky; cells pad 7 12, border 60 %, ellipsis, max 360; hover / `.on` rows; mono cells 12; S-DEST-07, S-HIST-01, S-TOOL-28 | `grid_list` (❓) | measure, then fix | header and cell geometry |
| SF-9 | Status bar | `.statusbar` (`:441`): **h 32**, pad 0 14, gap 12, top border, toolbar fill, 12 secondary, leading `StatusIcon` 16, optional right mono value | plain labels + 34 px separators | `status_bar(ui, StatusSpec { icon, text, right })`, with no separators | height 32; fill; border |
| SF-10 | Toolbar | `.toolbar` (`:442`): pad 6 10, gap 4, toolbar fill, bottom border, wraps; `.docked` radius | `toolbar` (❓) | measure, then fix | geometry |
| SF-11 | Footer | `.footer` (`:444`): pad 12 16, gap 8, top border, panel fill, `.spacer` | per window | `footer(ui, left, right)` | geometry |
| SF-12 | Tile | `.tile` (`:240-246`) 44, r **8**, glyph **22**; `.sm` 32/r 6/16; tones accent/success/warning/error/neutral/solid | `icon_tile` r 12, glyph 0.45 × size | one `tile(ui, Tone, Size, icon)` shared by `overlay_card`, D-1, the checklist and the start screen | radius and glyph per size |
| SF-13 | Card head | `.card > .card-h` 15/600, gap 8, icon, action at the right (`:389`); `.card.flat`, `.card.inset`, `.card.disabled` .45 | `card` without a head API | `CardSpec { title, icon, action, kind }` like Electron `Card` | geometry |
| SF-14 | Popup / tooltip surface | `.popup` (`:424`): elevated, border-strong, r 12, shadow-md, pad 12. `.tooltip` (`:425`) | egui defaults | `popup_frame()`, used by row 7 of §8.7, colour pickers, option pop-ups | shapes |
| SF-15 | Hover hint (E7) | Electron `hover-hint.tsx`: 450 ms delay; placed with gap 8 and edge 4 (`placeHint`); text + mono shortcut chip split from "Label (Ctrl+X)"; hidden on pointer down, key, wheel, scroll, context menu, leaving the window or window blur; look `.sx-hover-hint` (r 6, `border`, shadow `0 4px 14px rgba(0,0,0,.28)`, pad 5 9, 12/16, max 320) | egui `on_hover_text` (immediate); the logic exists unused (`logic.rs` `split_hint`, `place_hint`, `get_hint_text`) | `hover_hint` layer in `ui-kit`, installed once per window; replace every `on_hover_text` | the hint shows at 450 ms, not at 400; a key press hides it |
| SF-16 | Capsule bar / option bar | `.capsule-bar` (`:474-475`), `.opt-bar` (`:525-526`): elevated 92 %, border-strong, r 12, shadow-md, pad 4, gap 2/4; `vsep` 20 high, margin 6 4; option-bar pickers 32 high and transparent | `floating_bar` (1 use); capture toolbar with its own `BAR` and a **fixed** `#09AAFF` | one `capsule_bar` for the editor, region capture, recorder and pin bars; the accent follows the user's setting (fix `capture/src/ui/toolbar.rs:12-14`) | fill alpha; the accent changes with the setting |
| SF-17 | Preview | `.preview` (`:465-468`): checker 16 px period (8 px cells), border, r 6, centred content, min-h 120; `.size` badge at the bottom right 10/10; `.noimg` inset | `image_canvas` checker 8 | match the pattern period; centring (v4/01 L-1) | the picture centre = the frame centre |
| SF-18 | Thumb tile | `.thumb`: 188 wide, img 118, cap pad 7 10, r 8, hover border-hover, `.on` accent border + 2 px subtle-hover ring, badges top-left/right 6, play button 34, thin progress at the bottom (`:478-485`). Electron main window still uses legacy `.sx-tile` (§5), so follow the Electron picture | `main-window/ui/grid.rs`, `history` `TileLook` | one kit `thumb_tile`, measured against S-SHELL-01 and S-HIST-02 Electron pictures | geometry |
| SF-19 | Toast | `.toast` (`:488-489`) + `shell-styles.ts:60-67`: r 12, border-strong, shadow-lg; image variant 210 px picture with a gradient caption; body pad 16; action strip 11 px, icon 16 accent, dividers; owner rule: fixed size, overflow → red notice in the main window | `shell/src/toasts.rs`, `notifications/ui/render.rs` (❓) | measure against S-SHELL-08 / S-COM-10, then fix | geometry; the size never grows |

### 8.9 Phase E: one form kit and inline styling

| Id | Piece | Do | Done when |
|---|---|---|---|
| E-1 | Local `Look` structs (16 in 13 files, §6) | after B, FD, S and SF: replace each with kit widgets, one feature per commit, re-capturing that feature's screens | `git grep "struct [A-Za-z]*Look"` in `features/*/src` → 0 |
| E-2 | Hand-built frames (`Frame::new()` 16 in 14 files) | each becomes `card`, `list`, `popup_frame`, `capsule_bar` or `footer` | `git grep 'Frame::new()'` in `features/*/src/ui` lists only canvases and overlays, each with a comment naming its design class |
| E-3 | Hard-coded colours (§6) | capture toolbar → theme accent; the rest → named constants citing their source | no `Color32::from_rgb(` literal without a source comment |
| E-4 | Lint | `cargo xtask` check: no `ui.heading(`, `.strong()`, `FontId::proportional(<literal>)`, `on_hover_text(` or `egui::Popup` default frames in `features/*/src/ui` | `cargo xtask ci` fails on a new one (break-it once) |

### 8.10 Phase R: re-measure and sign off

| Id | Do | Done when |
|---|---|---|
| R-1 | Full `cargo xtask e2e --suite layout_parity` + `cargo xtask parity` on an unlocked screen with a display ≥ 1200 px | the report is committed; every "layout differs" row has a cause named in it |
| R-2 | Openers for the missing states (v4/01 L-6) | 143 / 143 captured |
| R-3 | Owner sign-off, screen by screen (v4/01 L-7) | sheet signed |

### 8.11 Order and size

| Order | Phase | Pieces | Why this order |
|---|---|---|---|
| 1 | P0 | 4 | without the reference every later "done" is a guess |
| 2 | F (after F-0 decision) | 6 | changes the width of every label, so it changes every later measurement |
| 3 | T | 5 | gradient, shadows, focus and disabled are shared by B, FD, S and SF |
| 4 | B | 15 | dialogs (D) need the variants |
| 5 | FD, S | 14 + 8 | independent of each other; one TEST + one IMPL agent each |
| 6 | D | 1 model + behaviour + S-COM windows + 19 call sites + delete | needs B (variants), SF-12 (tile), T-2 (shadow) |
| 7 | SF | 19 | SF-12 and SF-14 can move before D if D starts early |
| 8 | E | 4 | only after the kit is right, otherwise the copies are moved to wrong values |
| 9 | R | 3 | last |

Owner decisions needed before the pieces they block: **F-0** (font face), **T-5** (transitions yes/no), **S-3** (keep the
segment arrow keys?), **FD-4** (egui select list instead of the native list: accept as a labelled difference?), and **§8.7
row 13** (remote-storage delete: Electron's prompt look, or a warning look as a labelled change).

## 9. Not verified

- Nothing was rendered. Every Rust value is read from the source. Command for the kit cases that exist:
  `cargo test -p sx-ui-kit --test kit_parity`.
- The ❓ rows in §3 and §4 (big button, kbd, table, toolbar, thumb tiles, toast, window dialogs, preview).
- Whether Electron on the owner's Mac has Inter installed. If it does, Electron shows Inter, not SF Pro. Check with
  `fc-list | grep -i inter` or Font Book; this decides F-0.
- Windows and Linux rendering of either app.
- §8.7 was read from the `$TS` sources (widths, heads, buttons, Esc), not from running Electron. The footers of rows 2, 5,
  9, 10 and 15 were not read in full: read them again when that row is started.
- The egui API points in §8 (`TextFormat::line_height` / `extra_letter_spacing`, the unsigned `Shadow.spread`, the
  per-vertex colours of a tessellated mesh) are from memory of egui. Check them against egui 0.37 before T-1, T-2 and F-3.
